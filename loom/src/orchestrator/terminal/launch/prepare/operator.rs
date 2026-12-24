//! The session capsule for a `claude` the operator starts in the foreground,
//! outside any stage: the same settings, isolation flags and minimal
//! environment a daemon session gets, returned as arguments and variables
//! instead of a wrapper script.

use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::super::session_settings::{cleanup_session_settings, write_capsule_file};
use super::command::CapsuleLaunch;
use super::host::LaunchHost;
use crate::claude::{commands_may_read, provider_environment};
use crate::fs::safe_read::read_to_string_bounded;
use crate::models::session::{Session, SessionType};
use crate::models::stage::{Stage, StageType};
use crate::plan::schema::{SandboxConfig, StageSandboxConfig};
use crate::process::sign_in::{self, SignInEnv};
use crate::sandbox::settings::policy::add_api_key_helper;
use crate::sandbox::MergedSandboxConfig;

mod denies;

use denies::{config_dir, deny_moved_surfaces, operator_read_denies, push_entry};

/// The id of the synthetic knowledge stage the capsule is written for.
const STAGE_ID: &str = "knowledge-bootstrap";

/// Names the capsule file to `credential-guard.sh`, which holds the file tools
/// to its `denyRead` list.
const CAPSULE_ENV: &str = "LOOM_OPERATOR_CAPSULE";

/// A larger settings file is read as naming no API key helper.
const MAX_SETTINGS_BYTES: usize = 1 << 20;

type Environment = Vec<(OsString, OsString)>;

/// What a foreground `claude` needs to run confined. `env` holds the sign-in
/// secrets, so the type has no `Debug`.
pub(crate) struct OperatorCapsule {
    /// Names the capsule file and the scratch directory.
    pub session_id: String,
    /// The capsule settings file, absolute.
    pub settings_path: String,
    /// The one directory outside the checkout made for the session to write.
    pub scratch_dir: PathBuf,
    /// The flags that pin `claude` to the capsule; pass them all.
    pub args: Vec<String>,
    /// The session's whole environment, for `claude::run_foreground_isolated`.
    pub env: Vec<(OsString, OsString)>,
}

/// Prepare a capsule for a knowledge session started by the operator at
/// `repo_root`. An error means the session cannot be confined: start nothing.
/// The caller removes the settings file and the scratch directory afterwards.
pub(crate) fn prepare_operator_capsule(repo_root: &Path) -> Result<OperatorCapsule> {
    let host = LaunchHost::from_env(&state_root(repo_root), repo_root)?;
    prepare_with(&host, repo_root)
}

fn prepare_with(host: &LaunchHost, repo_root: &Path) -> Result<OperatorCapsule> {
    require_host(host, host_sandbox_problem)?;
    let source: Environment = std::env::vars_os().collect();
    let config_dir = config_dir(repo_root, &source);
    let held = beside_operator_helper(repo_root, &source, sign_in::current());
    let sign_in = operator_sign_in(held, || {
        crate::claude::auth::sign_in_for_config_dir(config_dir.as_deref())
    });
    prepare_confined(host, repo_root, source, &sign_in)
}

/// The sign-in variables the session gets, out of all the ones `held`. A
/// gateway's URL keeps every one of them. Otherwise `probed` decides, and it
/// returns nothing when a login works: custom headers are no credential for
/// the login to replace, so they pass alone.
fn operator_sign_in(held: SignInEnv, probed: impl FnOnce() -> SignInEnv) -> SignInEnv {
    let pairs = held.pairs();
    if pairs.iter().any(|(name, _)| *name == "ANTHROPIC_BASE_URL") {
        return held;
    }
    let chosen = probed();
    if !chosen.is_empty() {
        return chosen;
    }
    let headers = pairs
        .into_iter()
        .filter(|(name, _)| *name == "ANTHROPIC_CUSTOM_HEADERS");
    SignInEnv::from_source(headers)
}

/// `held` without the API key when a gateway is named and the operator's own
/// settings, in a scope the session loads (user or project), configure an
/// `apiKeyHelper`: loom's helper for the key would replace theirs.
fn beside_operator_helper(repo_root: &Path, source: &Environment, held: SignInEnv) -> SignInEnv {
    let pairs = held.pairs();
    if !pairs.iter().any(|(name, _)| *name == "ANTHROPIC_BASE_URL") {
        return held;
    }
    let home = source.iter().find(|(name, _)| name == "HOME");
    let user = config_dir(repo_root, source)
        .or_else(|| home.map(|(_, home)| Path::new(home).join(".claude")));
    let mut scopes = user.into_iter().chain([repo_root.join(".claude")]);
    if !scopes.any(|dir| configures_api_key_helper(&dir)) {
        return held;
    }
    let others = pairs
        .into_iter()
        .filter(|(name, _)| *name != "ANTHROPIC_API_KEY");
    SignInEnv::from_source(others)
}

/// Whether `dir/settings.json` names an `apiKeyHelper`. An absent, unreadable
/// or malformed file names none. A symlinked file is followed, as `claude`
/// follows it.
fn configures_api_key_helper(dir: &Path) -> bool {
    let Ok(path) = dir.join("settings.json").canonicalize() else {
        return false;
    };
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return false;
    };
    read_to_string_bounded(parent, Path::new(name), MAX_SETTINGS_BYTES)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|settings| settings["apiKeyHelper"].is_string())
}

fn state_root(repo_root: &Path) -> PathBuf {
    repo_root.join(".loom").join("work")
}

/// Refuse a host that cannot confine the session, before anything is written.
fn require_host(host: &LaunchHost, sandbox_problem: impl FnOnce() -> Option<String>) -> Result<()> {
    host.capsule_support.require_isolation()?;
    crate::sandbox::preflight::require_confined_host(&host.facts)?;
    if let Some(problem) = sandbox_problem() {
        bail!("{problem}");
    }
    Ok(())
}

/// Why this host cannot run Claude Code's sandbox. Reads no plan snapshot: one
/// left by an earlier plan with its sandbox off must not waive the check.
fn host_sandbox_problem() -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    crate::sandbox::prerequisites::sandbox_prerequisite_problem(
        std::fs::read_to_string("/proc/version").ok().as_deref(),
        which::which("bwrap").is_ok(),
        which::which("socat").is_ok(),
    )
}

/// [`prepare_with`] for a host that passed its checks, over the operator's
/// environment `source` and the variables `sign_in` holds. A failure leaves
/// neither a capsule file nor a scratch directory.
fn prepare_confined(
    host: &LaunchHost,
    repo_root: &Path,
    source: Environment,
    sign_in: &SignInEnv,
) -> Result<OperatorCapsule> {
    let work_dir = state_root(repo_root);
    create_denied_dirs(repo_root, &work_dir)?;
    let provider = provider_environment(&source);
    let session_id = Session::new_knowledge(STAGE_ID).id;
    let scratch_dir = host.prepare_scratch(&session_id)?;
    let written = operator_sandbox(host, repo_root, &source).and_then(|sandbox| {
        let launch = CapsuleLaunch {
            work_dir: &work_dir,
            kind: SessionType::Knowledge,
            stage: &knowledge_stage(),
            session_id: &session_id,
            sandbox: &sandbox,
            cwd: repo_root,
            scratch_dir: &scratch_dir,
        };
        let settings_path = write_operator_settings(host, &launch, &provider, sign_in)?;
        let args = capsule_args(host, &settings_path)?;
        let env = session_environment(host, source, provider, sign_in, &settings_path)?;
        Ok((settings_path, args, env))
    });
    match written {
        Ok((settings_path, args, env)) => Ok(OperatorCapsule {
            session_id,
            settings_path,
            scratch_dir,
            args,
            env,
        }),
        Err(error) => {
            cleanup_session_settings(&work_dir, &session_id);
            if let Err(cleanup) = std::fs::remove_dir_all(&scratch_dir) {
                tracing::warn!(dir = %scratch_dir.display(), error = %cleanup, "could not remove an unused session scratch directory");
            }
            Err(error)
        }
    }
}

/// Create the directories the capsule denies writing: a deny on an absent path
/// leaves a placeholder on the host.
fn create_denied_dirs(repo_root: &Path, work_dir: &Path) -> Result<()> {
    let (worktrees, claude) = (repo_root.join(".worktrees"), repo_root.join(".claude"));
    for dir in [work_dir, &worktrees, &claude] {
        std::fs::create_dir_all(dir)
            .with_context(|| format!("failed to create {}", dir.display()))?;
    }
    Ok(())
}

fn knowledge_stage() -> Stage {
    Stage {
        id: STAGE_ID.to_owned(),
        name: STAGE_ID.to_owned(),
        stage_type: StageType::Knowledge,
        ..Stage::default()
    }
}

/// The default sandbox of a knowledge session, with the read denies for the
/// secrets the operator's environment `source` names. Never
/// `stage_sandbox_for`, which reads the plan snapshot: one left behind could
/// widen the grants.
fn operator_sandbox(
    host: &LaunchHost,
    repo_root: &Path,
    source: &Environment,
) -> Result<MergedSandboxConfig> {
    let docs_root = crate::fs::docs_root::docs_root_for(&host.repo_root)?;
    let mut sandbox = crate::sandbox::merge_config_for(
        &SandboxConfig::default(),
        &StageSandboxConfig::default(),
        StageType::Knowledge,
        SessionType::Knowledge,
        &docs_root,
    );
    crate::sandbox::expand_paths(&mut sandbox);
    sandbox
        .filesystem
        .deny_read
        .extend(operator_read_denies(repo_root, source)?);
    Ok(sandbox)
}

/// Write the session's capsule, then deny the agent's commands every provider
/// variable that is no location, keep the API key helper only if `sign_in`
/// needs it and deny writing the control surfaces of a moved config directory.
fn write_operator_settings(
    host: &LaunchHost,
    launch: &CapsuleLaunch<'_>,
    provider: &Environment,
    sign_in: &SignInEnv,
) -> Result<String> {
    let path = host.write_capsule(launch)?;
    let text = std::fs::read_to_string(&path).with_context(|| format!("failed to read {path}"))?;
    let mut settings: Value =
        serde_json::from_str(&text).with_context(|| format!("failed to parse {path}"))?;
    for name in provider.iter().filter_map(|(name, _)| name.to_str()) {
        if !commands_may_read(name) {
            let entry = json!({ "name": name, "mode": "deny" });
            push_entry(&mut settings, "/sandbox/credentials/envVars", entry)?;
        }
    }
    if let Some(dir) = config_dir(launch.cwd, provider) {
        deny_moved_surfaces(&mut settings, &dir)?;
    }
    set_api_key_helper(&mut settings, sign_in);
    write_capsule_file(launch.work_dir, launch.session_id, &settings)?;
    Ok(path)
}

/// Replace the helper the capsule was written with, which follows the login
/// outside a moved config directory, by the one `sign_in` needs, if any.
fn set_api_key_helper(settings: &mut Value, sign_in: &SignInEnv) {
    if let Some(settings) = settings.as_object_mut() {
        settings.remove("apiKeyHelper");
    }
    add_api_key_helper(settings, sign_in);
}

fn capsule_args(host: &LaunchHost, settings_path: &str) -> Result<Vec<String>> {
    super::super::session_capsule(host.capsule_support, Some(settings_path.to_owned()), None)
        .require_isolation(settings_path)?;
    let args = [
        "--settings",
        settings_path,
        "--setting-sources",
        "user,project",
        "--strict-mcp-config",
    ];
    Ok(args.map(str::to_owned).to_vec())
}

/// The minimal session environment, the host facts loom's hooks read, the
/// capsule's path, the provider and the sign-in variables. No `LOOM_STAGE_ID`,
/// `LOOM_SESSION_ID` or `LOOM_WORK_DIR`: with them the stage hooks would treat
/// the session as a stage's.
fn session_environment(
    host: &LaunchHost,
    source: Environment,
    provider: Environment,
    sign_in: &SignInEnv,
    settings_path: &str,
) -> Result<Environment> {
    let docs_root = crate::fs::docs_root::docs_root_for(&host.repo_root)?;
    let hook_path = std::env::join_paths(&host.facts.hook_path)
        .context("a hook PATH entry holds a path separator")?;
    let mut env = crate::process::agent_session_environment_from(source);
    env.push(("LOOM_BIN".into(), host.facts.loom_bin.clone().into()));
    if !hook_path.is_empty() {
        env.push(("LOOM_HOOK_PATH".into(), hook_path));
    }
    env.push(("LOOM_DOCS_ROOT".into(), docs_root.name().into()));
    env.push((CAPSULE_ENV.into(), settings_path.into()));
    env.extend(provider);
    let sign_in = sign_in.session_pairs().into_iter();
    env.extend(sign_in.map(|(name, value)| (name.into(), value)));
    Ok(env)
}

#[cfg(test)]
mod tests;
