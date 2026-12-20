//! The host facts a launch resolves from the daemon's own environment before
//! anything is written: where claude is and which capsule flags it takes, the
//! project root, the verified loom hooks directory, the session scratch root,
//! and the daemon's own accepted binary and filtered PATH, which the wrapper
//! exports as `LOOM_BIN` and `LOOM_HOOK_PATH`.
//!
//! [`LaunchHost::from_env`] and `run_host_facts` resolve these facts for
//! spawning and preflight. Wrapper, build-cache and host-socket code also
//! reads process environment for its own inputs.

use anyhow::{bail, Context, Result};
use std::ffi::OsStr;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::super::capsule::{probed_capsule_support, CapsuleSupport};
use super::super::session_settings::{write_session_capsule, CapsuleRequest};
use super::super::wrapper::{
    absolute, accepted_loom_bin, operator_executable_dirs, WrapperHostEnv,
};
use super::command::CapsuleLaunch;
use crate::fs::docs_root::DocsRoot;
use crate::relay::{ensure_dir_0700, session_dir};
use crate::sandbox::control_surfaces::{
    session_writable_roots, ControlSurfaces, WritableRootInputs,
};
use crate::sandbox::preflight::{
    find_executable, python_hook_scripts, HostFacts, SandboxPreflightRefusal,
};
use crate::stage_cache::StageCache;

/// Everything a launch needs from the host, resolved once.
pub(super) struct LaunchHost {
    pub(super) claude_path: PathBuf,
    pub(super) capsule_support: CapsuleSupport,
    /// The repository the work dir belongs to.
    pub(super) repo_root: PathBuf,
    /// The verified hooks directory and accepted loom binary, the filtered PATH,
    /// and the session-writable roots the sandbox preflight checks them against.
    pub(super) facts: HostFacts,
    pub(super) scratch_root: PathBuf,
    /// The operator's uid, which every verified path must be owned by.
    pub(super) uid: u32,
    pub(super) home: Option<PathBuf>,
}

impl LaunchHost {
    /// Resolve every host fact from the daemon's process. Unresolvable install
    /// roots, a missing claude, an unresolvable scratch root, or a loom binary
    /// `accepted_loom_bin` refuses fails the spawn.
    pub(super) fn from_env(work_dir: &Path, cwd: &Path) -> Result<Self> {
        require_default_roots()?;
        let home = dirs::home_dir();
        let claude_path = crate::claude::find_claude_path()?;
        let uid = current_uid();
        let repo_root = project_root(work_dir).unwrap_or_else(|| absolute(cwd));
        let scratch_root = host_scratch_root(work_dir)?;
        let facts = host_facts(work_dir, &repo_root, &scratch_root, uid, home.as_deref())?;
        Ok(Self {
            capsule_support: probed_capsule_support(&claude_path)?,
            claude_path,
            repo_root,
            facts,
            scratch_root,
            uid,
            home,
        })
    }

    /// Create the scratch root and this session's `<root>/<session-id>`, both
    /// 0700 and owned by the operator. An unusable root fails the spawn.
    pub(super) fn prepare_scratch(&self, session_id: &str) -> Result<PathBuf> {
        ensure_dir_0700(&self.scratch_root, self.uid).with_context(|| {
            format!(
                "the session scratch root {} is unusable; refusing to spawn",
                self.scratch_root.display()
            )
        })?;
        let dir = session_dir(&self.scratch_root, session_id)?;
        ensure_dir_0700(&dir, self.uid).with_context(|| {
            format!(
                "cannot prepare the session scratch directory {}",
                dir.display()
            )
        })?;
        Ok(dir)
    }

    /// What the approved-permissions list rendered into this launch's capsule
    /// may never grant, and what the capsule denies writing: among the
    /// directories, the hooks directory, `dirname(LOOM_BIN)` and the
    /// operator-owned `LOOM_HOOK_PATH` entries.
    pub(super) fn control_surfaces(&self, work_dir: &Path) -> ControlSurfaces {
        let mut hooks_dirs: Vec<PathBuf> = self.facts.hooks_dir.iter().cloned().collect();
        hooks_dirs.extend(operator_executable_dirs(
            &self.facts.loom_bin,
            &self.facts.hook_path,
            self.uid,
        ));
        ControlSurfaces::new(
            &absolute(work_dir),
            Some(&self.scratch_root),
            &hooks_dirs,
            self.home.as_deref(),
        )
    }

    /// The session's settings capsule, written from this host's resolved facts.
    pub(super) fn write_capsule(&self, launch: &CapsuleLaunch<'_>) -> Result<String> {
        // The OS sandbox denies only paths that exist when the session starts, so the agy roots
        // are created first; a failure never blocks the session.
        if let Err(error) = crate::agy::home::ensure_agy_roots(
            dirs::home_dir().as_deref(),
            crate::user_config::loom_user_dir().ok().as_deref(),
        ) {
            tracing::warn!(%error, "could not create the agy roots that sessions deny");
        }
        write_session_capsule(&CapsuleRequest {
            kind: launch.kind,
            session_id: launch.session_id,
            sandbox: launch.sandbox,
            cwd: launch.cwd,
            work_dir: launch.work_dir,
            repo_root: &self.repo_root,
            hooks_dir: self.facts.hooks_dir.as_deref(),
            loom_bin: &self.facts.loom_bin,
            scratch_dir: launch.scratch_dir,
            surfaces: &self.control_surfaces(launch.work_dir),
            writable_roots: &self.facts.writable_roots,
            python3: self.facts.python3.as_deref(),
            python_hooks: &self.facts.python_hooks,
            socket_scan_root: Path::new(crate::sandbox::HOST_TMP_ROOT),
            workflow_licensed: super::workflow_licensed(launch.kind, launch.stage),
        })
    }

    /// The stage's cache root, the one its host jobs use, created before the
    /// capsule names it: Claude Code skips an `allowWrite` path that does not exist.
    pub(super) fn stage_cache(&self, work_dir: &Path, stage_id: &str) -> Result<StageCache> {
        let cache = resolve_stage_cache(work_dir, &self.repo_root, stage_id)?;
        cache.ensure()?;
        Ok(cache)
    }

    /// The wrapper's `LOOM_SCRATCH_DIR`, `LOOM_BIN`, `LOOM_HOOK_PATH` and
    /// `LOOM_BOOT_ID`, and the stage cache exports for `cwd` (sccache socket in the scratch dir).
    pub(super) fn wrapper_env(
        &self,
        scratch_dir: PathBuf,
        cache: &StageCache,
        cwd: &Path,
    ) -> Result<WrapperHostEnv> {
        let host_env = crate::stage_cache::host_env_from_process();
        let cache = cache.clone().with_socket_dir(&scratch_dir);
        Ok(WrapperHostEnv {
            cache_exports: crate::stage_cache::session::wrapper_exports(&cache, cwd, &host_env),
            scratch_dir: Some(scratch_dir),
            docs_root: Some(
                crate::fs::docs_root::docs_root_for(&self.repo_root)?
                    .name()
                    .to_owned(),
            ),
            loom_bin: Some(self.facts.loom_bin.clone()),
            hook_path: self.facts.hook_path.clone(),
            // The daemon reads the boot ID unsandboxed; a session's sandbox can deny it.
            boot_id: crate::process::boot_id::os_boot_id().ok(),
            session_effort: None,
        })
    }
}

/// The facts a spawn from `work_dir` checks, resolved before any session
/// exists, so `loom run` refuses on exactly what a spawn would.
pub(crate) fn run_host_facts(work_dir: &Path) -> Result<HostFacts> {
    require_default_roots()?;
    let home = dirs::home_dir();
    let repo_root =
        project_root(work_dir).context("cannot resolve the project root of the state directory")?;
    let scratch_root = host_scratch_root(work_dir)?;
    host_facts(
        work_dir,
        &repo_root,
        &scratch_root,
        current_uid(),
        home.as_deref(),
    )
}

/// A sandbox preflight refusal carrying why `~/.claude` and `~/.codex` do not
/// resolve (no home directory, or a relative one,
/// `assets::install::default_paths`): the control surfaces under them could
/// not be checked, whatever hooks directory `LOOM_HOOKS_DIR` supplies.
fn require_default_roots() -> Result<()> {
    crate::assets::install::default_paths()
        .map(|_| ())
        .map_err(|error| {
            SandboxPreflightRefusal::new(vec![format!(
                "the Claude and Codex install roots do not resolve, so their control \
                 surfaces cannot be denied: {error:#}"
            )])
            .into()
        })
}

/// The verified hooks directory and accepted loom binary, every
/// session-writable root, and the daemon's PATH minus those roots. A binary
/// `accepted_loom_bin` refuses is a sandbox preflight refusal, so a spawn
/// records it as a sandbox setup failure.
fn host_facts(
    work_dir: &Path,
    repo_root: &Path,
    scratch_root: &Path,
    uid: u32,
    home: Option<&Path>,
) -> Result<HostFacts> {
    #[cfg(test)]
    let recorded = crate::orchestrator::terminal::launch::TEST_LOOM_BIN
        .lock()
        .unwrap()
        .clone()
        .or_else(|| DAEMON_BINARY.get().cloned());
    #[cfg(not(test))]
    let recorded = DAEMON_BINARY.get().cloned();
    let exe = binary_to_accept(recorded.as_deref())?;
    let docs_root = crate::fs::docs_root::docs_root_for(repo_root)?;
    let roots = writable_roots(work_dir, repo_root, scratch_root, home, &docs_root);
    let path_var = std::env::var_os("PATH").unwrap_or_default();
    let loom_bin = accepted_loom_bin(&exe, uid, &roots)
        .map_err(|error| SandboxPreflightRefusal::new(vec![format!("{error:#}")]))?;
    let hook_path = hook_path_entries(&path_var, &roots);
    let hooks_dir = verified_hooks_dir(uid);
    Ok(HostFacts {
        python3: find_executable("python3", &hook_path),
        python_hooks: python_hook_scripts(hooks_dir.as_deref()),
        hooks_dir,
        loom_bin,
        hook_path,
        writable_roots: roots,
    })
}

/// The daemon's own binary path, canonicalized when the daemon started.
static DAEMON_BINARY: OnceLock<PathBuf> = OnceLock::new();

/// Record the running binary's canonical path, once per process. A binary
/// replaced by `loom update` leaves `/proc/self/exe` naming a deleted backup,
/// so a long-lived daemon spawns from the path recorded at its start, which
/// then names the installed replacement. Later calls and an unresolvable
/// executable path leave the first recording, or none, in place.
pub(crate) fn record_daemon_binary() {
    if let Some(path) = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.canonicalize().ok())
    {
        let _ = DAEMON_BINARY.set(path);
    }
}

/// The binary a spawn hands to `accepted_loom_bin`: the recorded path when
/// the daemon recorded one, else the running executable.
fn binary_to_accept(recorded: Option<&Path>) -> Result<PathBuf> {
    match recorded {
        Some(path) => Ok(path.to_path_buf()),
        None => std::env::current_exe().context("cannot locate the running loom binary"),
    }
}

fn current_uid() -> u32 {
    // SAFETY: `getuid` has no preconditions and cannot fail.
    unsafe { libc::getuid() }
}

/// The project root of `work_dir`, layout-aware (`WorkDir::project_root`).
fn project_root(work_dir: &Path) -> Option<PathBuf> {
    let work_dir = crate::fs::work_dir::WorkDir::new(absolute(work_dir)).ok()?;
    work_dir.project_root().map(Path::to_path_buf)
}

/// Where session scratch directories live.
///
/// Test builds keep them inside the test's own work dir, so no unit test that
/// drives a real launch creates directories in the operator's runtime or
/// cache directory; every other build takes the relay contract's root.
fn host_scratch_root(work_dir: &Path) -> Result<PathBuf> {
    if cfg!(test) {
        return Ok(absolute(work_dir).join("scratch"));
    }
    crate::relay::scratch_root_from_env().context("cannot resolve the session scratch root")
}

/// The scratch directory a launch gives `session_id` as `LOOM_SCRATCH_DIR`.
pub(crate) fn session_scratch_dir(work_dir: &Path, session_id: &str) -> Result<PathBuf> {
    crate::relay::session_dir(&host_scratch_root(work_dir)?, session_id)
}

/// `find_hooks_dir()`'s answer when it canonicalizes to a directory the
/// operator owns; `None`, with a warning, otherwise.
fn verified_hooks_dir(uid: u32) -> Option<PathBuf> {
    let dir = crate::hooks::find_hooks_dir()?;
    match owned_dir(&dir, uid) {
        Ok(verified) => Some(verified),
        Err(error) => {
            tracing::warn!(dir = %dir.display(), %error, "ignoring an unverifiable loom hooks directory");
            None
        }
    }
}

/// `path` canonicalized and required to be a directory owned by `uid`.
fn owned_dir(path: &Path, uid: u32) -> Result<PathBuf> {
    let canonical = path
        .canonicalize()
        .with_context(|| format!("cannot resolve {}", path.display()))?;
    let metadata = std::fs::metadata(&canonical)
        .with_context(|| format!("cannot stat {}", canonical.display()))?;
    if !metadata.is_dir() {
        bail!("{} is not a directory", canonical.display());
    }
    if metadata.uid() != uid {
        bail!(
            "{} is owned by uid {}, not the operator (uid {uid})",
            canonical.display(),
            metadata.uid()
        );
    }
    Ok(canonical)
}

/// The stage's cache root, not yet created. Test builds keep it inside the
/// test's own work dir, as scratch directories are, so no launch test writes
/// the operator's cache.
fn resolve_stage_cache(work_dir: &Path, repo_root: &Path, stage_id: &str) -> Result<StageCache> {
    if cfg!(test) {
        let home = absolute(work_dir).join("cache-home");
        StageCache::resolve(repo_root, stage_id, &home, None)
    } else {
        crate::verify::criteria::stage_cache_for(work_dir, stage_id)
    }
}

/// Every root a session could write, over every stage in the plan (their
/// merged `allowWrite` entries and each stage's cache root).
fn writable_roots(
    work_dir: &Path,
    repo_root: &Path,
    scratch_root: &Path,
    home: Option<&Path>,
    docs_root: &DocsRoot,
) -> Vec<PathBuf> {
    let plan = crate::fs::work_dir::read_plan_sandbox(work_dir)
        .ok()
        .flatten()
        .unwrap_or_default();
    let mut allow_write = Vec::new();
    let mut cache_roots = Vec::new();
    for stage in crate::fs::stage_store::list_all_stages(work_dir).unwrap_or_default() {
        if let Ok(cache) = resolve_stage_cache(work_dir, repo_root, &stage.id) {
            cache_roots.push(cache.root().to_path_buf());
        }
        let mut merged =
            crate::sandbox::merge_config(&plan, &stage.sandbox, stage.stage_type, docs_root);
        crate::sandbox::expand_paths(&mut merged);
        allow_write.extend(merged.filesystem.allow_write);
    }
    let tmpdir = std::env::var_os("TMPDIR").map(PathBuf::from);
    let mut roots = session_writable_roots(&WritableRootInputs {
        repo_root,
        allow_write: &allow_write,
        scratch_root,
        home,
        tmpdir: tmpdir.as_deref(),
    });
    roots.extend(cache_roots);
    roots
}

/// `path_var`'s entries that are absolute, exist as directories, and
/// canonicalize outside every one of `writable_roots`, each kept in canonical
/// form, first occurrence winning. An entry that cannot be written back into a
/// PATH (non-UTF-8, or holding `:`) is dropped too.
pub(super) fn hook_path_entries(path_var: &OsStr, writable_roots: &[PathBuf]) -> Vec<PathBuf> {
    let roots: Vec<PathBuf> = writable_roots.iter().map(|root| absolute(root)).collect();
    let mut kept: Vec<PathBuf> = Vec::new();
    for entry in std::env::split_paths(path_var).filter(|entry| entry.is_absolute()) {
        let Ok(canonical) = entry.canonicalize() else {
            continue;
        };
        let representable = canonical.to_str().is_some_and(|text| !text.contains(':'));
        let writable = roots.iter().any(|root| canonical.starts_with(root));
        if canonical.is_dir() && representable && !writable && !kept.contains(&canonical) {
            kept.push(canonical);
        }
    }
    kept
}

#[cfg(test)]
#[path = "tests_host.rs"]
mod tests;
