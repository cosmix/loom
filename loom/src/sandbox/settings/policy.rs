//! Security policy helpers for Claude settings generation.

use crate::fs::docs_root::names_knowledge_dir;
use crate::fs::permissions::state_root::{
    CODEX_AUTH_DENY_READ_PATH, CREDENTIAL_DENY_READ_PATHS, CREDENTIAL_FILE_DENY_READ_PATHS,
};
use crate::process::sign_in::{self, SignInEnv};
use crate::sandbox::{MergedSandboxConfig, PACKAGE_MANAGER_CACHE_WRITE_PATHS};
use anyhow::{bail, Result};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

// `sandbox::package_caches` is private to `sandbox`; launches reach it from here.
#[cfg(test)]
pub(crate) use crate::sandbox::package_caches::tests::HostVariables;
pub(crate) use crate::sandbox::package_caches::{refused_homes, relocated_homes, RelocatedHomes};

/// Credential paths every session must deny, including the host Codex credential.
pub(crate) fn mandatory_deny_read() -> Vec<&'static str> {
    CREDENTIAL_DENY_READ_PATHS
        .into_iter()
        .chain(CREDENTIAL_FILE_DENY_READ_PATHS)
        .chain([CODEX_AUTH_DENY_READ_PATH])
        .collect()
}

/// The default agy root every session denies: the loom login, every run's token copy and every
/// lease live below it. It is a plain directory, never a glob: a denyRead glob expands to one
/// mount per existing match at session start, a plain directory is denied with everything
/// created under it later.
pub(crate) const AGY_DEFAULT_ROOT_DENY: &str = "~/.loom/agy";

/// The agy root under `loom_user_dir`, spelled the way it resolves (`resolve_agy_root`).
fn resolved_agy_root(loom_user_dir: &Path) -> PathBuf {
    crate::agy::home::resolve_agy_root(&crate::agy::home::agy_root_of(loom_user_dir))
}

/// The agy roots every session denies: the default root, then the effective root (`<loom user
/// dir>/agy`, in the `//abs` form `token_deny_paths` uses) when `LOOM_HOME` moves it elsewhere.
pub(crate) fn agy_root_denies(home: Option<&Path>, loom_user_dir: Option<&Path>) -> Vec<String> {
    let mut denies = vec![AGY_DEFAULT_ROOT_DENY.to_string()];
    if let Some(effective) = loom_user_dir.map(resolved_agy_root) {
        let default = home.map(|home| resolved_agy_root(&home.join(".loom")));
        if default.as_deref() != Some(effective.as_path()) {
            denies.push(format!("/{}", effective.display()));
        }
    }
    denies
}

/// The effective agy root as the current process sees it, for [`validate_emittable`].
fn current_effective_agy_root() -> Option<PathBuf> {
    let dir = crate::user_config::loom_user_dir().ok()?;
    Some(resolved_agy_root(&dir))
}

/// Reject policy that cannot be represented without a sandbox escape.
pub(crate) fn validate_emittable(config: &MergedSandboxConfig) -> Result<()> {
    if !config.excluded_commands.is_empty() {
        bail!(
            "sandbox.excluded_commands is not supported: command-prefix exclusions run outside \
             the host sandbox and cannot safely authorize extensible executors, VCS, build tools, \
             package managers, or the loom CLI"
        );
    }

    if config.enabled && !deny_read_patterns(config).is_empty() && !host_supports_deny_read() {
        bail!(
            "sandbox.filesystem.deny_read cannot be enforced on this host platform; refusing to \
             generate settings that claim an unenforceable read boundary"
        );
    }

    if let Some(root) = current_effective_agy_root().filter(|root| root.to_str().is_none()) {
        bail!(
            "the agy root {} is not valid UTF-8; loom cannot deny it to sessions",
            root.display()
        );
    }

    Ok(())
}

/// Effective OS-level read denials. Parent traversal is handled by worktree
/// confinement; emitting it here can resolve against the user's home directory.
pub(super) fn deny_read_patterns(config: &MergedSandboxConfig) -> Vec<String> {
    let mut seen = HashSet::new();
    let agy_denies = agy_root_denies(
        dirs::home_dir().as_deref(),
        crate::user_config::loom_user_dir().ok().as_deref(),
    );
    config
        .filesystem
        .deny_read
        .iter()
        .map(String::as_str)
        .chain(mandatory_deny_read())
        .chain(agy_denies.iter().map(String::as_str))
        .map(str::trim)
        .filter(|path| !path.is_empty() && !path.contains("../"))
        .filter(|path| seen.insert((*path).to_string()))
        .map(str::to_string)
        .collect()
}

/// The `sandbox` settings block. An enabled sandbox denies every secret sign-in
/// variable to the commands it wraps, whether or not one is set. With the
/// sandbox off, and in commands that run outside it, the agent's shell can read
/// them, as in any Claude Code session started with a key.
pub(super) fn sandbox_settings(config: &MergedSandboxConfig) -> Value {
    let mut sandbox = json!({ "enabled": config.enabled });
    if config.enabled {
        sandbox["failIfUnavailable"] = json!(true);
        sandbox["credentials"] = sign_in::credential_denies();
    }
    // Emitting literal false makes the policy auditable in generated settings;
    // an absent key is indistinguishable from a key the reader has not looked for.
    sandbox["autoAllowBashIfSandboxed"] = json!(config.auto_allow);
    sandbox["allowUnsandboxedCommands"] = json!(config.allow_unsandboxed_escape);
    if let Some(network) = network_settings(config) {
        sandbox["network"] = network;
    }
    if let Some(filesystem) = filesystem_settings(config) {
        sandbox["filesystem"] = filesystem;
    }
    if config.linux.enable_weaker_nested {
        sandbox["enableWeakerNestedSandbox"] = json!(true);
    }
    sandbox
}

/// Set the top-level `apiKeyHelper` a session signed in by `sign_in` needs. It
/// holds the helper command, never the key. Without a key `settings` is left as
/// it is, so a helper the operator configured stays in effect.
pub(crate) fn add_api_key_helper(settings: &mut Value, sign_in: &SignInEnv) {
    if let Some(helper) = sign_in.api_key_helper() {
        settings["apiKeyHelper"] = json!(helper);
    }
}

fn network_settings(config: &MergedSandboxConfig) -> Option<Value> {
    let mut network = json!({});
    let mut domains = config.network.allowed_domains.clone();
    domains.extend(config.network.additional_domains.clone());
    if !domains.is_empty() {
        network["allowedDomains"] = json!(domains);
    }
    if config.network.allow_local_binding {
        network["allowLocalBinding"] = json!(true);
    }
    if !config.network.allow_unix_sockets.is_empty() {
        network["allowUnixSockets"] = json!(config.network.allow_unix_sockets);
    }
    if config.network.allow_all_unix_sockets {
        network["allowAllUnixSockets"] = json!(true);
    }
    if config.enabled {
        network["strictAllowlist"] = json!(true);
    }
    if config.enabled {
        return Some(network);
    }
    network
        .as_object()
        .is_some_and(|value| !value.is_empty())
        .then_some(network)
}

/// Push `path` onto `into` unless it is already present (dedup, keeps order).
fn push_unique(into: &mut Vec<String>, path: &str) {
    if !into.iter().any(|existing| existing == path) {
        into.push(path.to_string());
    }
}

/// Plan write grants followed by the package-manager caches every stage can use.
/// Caches below a relocated home are in the config already ([`RelocatedHomes::apply`]).
fn allow_write_settings(config: &MergedSandboxConfig) -> Vec<String> {
    let mut allow_write: Vec<String> = Vec::new();
    for path in config
        .filesystem
        .allow_write
        .iter()
        .map(|p| p.trim())
        .filter(|p| {
            !p.is_empty()
                && super::super::config::detect_path_escape(p)
                    == super::super::config::PathEscapeAttempt::Safe
        })
    {
        push_unique(&mut allow_write, path);
    }
    for path in PACKAGE_MANAGER_CACHE_WRITE_PATHS {
        push_unique(&mut allow_write, path);
    }
    allow_write
}

fn filesystem_settings(config: &MergedSandboxConfig) -> Option<Value> {
    let mut filesystem = json!({});
    let deny_read = deny_read_patterns(config);
    if !deny_read.is_empty() {
        filesystem["denyRead"] = json!(deny_read);
    }
    // Contradiction guard: a knowledge-directory deny is dropped only when
    // the config also grants the directory (`grants_knowledge_write`), since
    // deny would win over the grant. A read-only session keeps the deny that
    // `merge_config_for` (`sandbox/config.rs`) put there, as written.
    let knowledge_granted = crate::sandbox::config::grants_knowledge_write(config);
    let deny_write: Vec<&str> = config
        .filesystem
        .deny_write
        .iter()
        .filter(|path| !path.contains("../"))
        .filter(|path| !(knowledge_granted && names_knowledge_dir(path.trim())))
        .map(String::as_str)
        .collect();
    if !deny_write.is_empty() {
        filesystem["denyWrite"] = json!(deny_write);
    }
    let allow_write = allow_write_settings(config);
    if !allow_write.is_empty() {
        filesystem["allowWrite"] = json!(allow_write);
    }
    filesystem
        .as_object()
        .is_some_and(|value| !value.is_empty())
        .then_some(filesystem)
}

const fn host_supports_deny_read() -> bool {
    cfg!(any(target_os = "macos", target_os = "linux"))
}

#[cfg(test)]
mod tests;
