//! Loom's own agy login home and the private run homes cut from it.
//!
//! Layout under the agy root, `<loom user dir>/agy`: `home/` is the login
//! home `loom agy login` signs in; `runs/<id>/` is one run's private home,
//! whose `.gemini` is agy's state directory inside the boundary; and
//! `leases/<id>/` records who owns the run (`owner`), whether its boundary
//! began to spawn (`spawn`) and the boundary's identity (`boundary.json`). No
//! boundary binds or allows anything under `home/` or `leases/`, so a
//! model-driven process can neither read the login nor edit a lease. Only the
//! two token files are copied into a run; nothing is ever copied back.
use std::ffi::OsStr;
use std::io::Write;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

use anyhow::{bail, ensure, Context, Result};
use nix::errno::Errno;
use nix::fcntl::{openat, AtFlags, OFlag};
use nix::sys::stat::{fchmod, fstatat, Mode, SFlag};
use nix::unistd::{unlinkat, UnlinkatFlags};

use super::AGY_NOT_SIGNED_IN;
use crate::fs::no_follow_tree::kind;
use crate::native_worker::boundary::private_fs::{
    copy_private_at, owned_dir, walk, walk_or_create,
};
use crate::native_worker::boundary::{private_root, Quiescence};
use crate::native_worker::model::BoundaryIdentity;

#[path = "home_sweep.rs"]
mod sweep;

use sweep::spawn_unmarked;
pub(crate) use sweep::sweep_runs_in;

const UNIFIED_TOKEN: &str = "antigravity-oauth-token-unified";
/// Legacy login token.
pub const TOKEN_FILE: &str = "antigravity-oauth-token";
/// The account marker agy keeps beside the token file.
pub const SESSION_FILE: &str = "antigravity-oauth-token-unified-session";

/// The agy state directory below a home, and its CLI directory below that.
const GEMINI_DIR: &str = ".gemini";
const CLI_DIR: &str = "antigravity-cli";
/// The user rules file agy reads from its state directory.
const RULES_FILE: &str = "GEMINI.md";
/// agy reads no more than this many bytes of a rules file.
const RULES_MAX_BYTES: usize = 24_000;
/// Directory names under the agy root.
const AGY_DIR: &str = "agy";
const HOME_DIR: &str = "home";
const RUNS_DIR: &str = "runs";
const LEASES_DIR: &str = "leases";
/// The run's private temp directory.
const TMP_DIR: &str = "tmp";
/// The files of a lease.
const OWNER_FILE: &str = "owner";
const SPAWN_FILE: &str = "spawn";
const BOUNDARY_FILE: &str = "boundary.json";
const LEASE_FILES: [&str; 3] = [OWNER_FILE, SPAWN_FILE, BOUNDARY_FILE];
/// A value the owner line records as unavailable.
const UNKNOWN: &str = "-";

/// `<loom user dir>/agy/home`, absolute; creates nothing.
pub fn login_home() -> Result<PathBuf> {
    let user = crate::user_config::loom_user_dir()?;
    let user = std::path::absolute(&user)
        .with_context(|| format!("resolve the loom user directory {}", user.display()))?;
    Ok(agy_root_of(&user).join(HOME_DIR))
}

/// The agy root of a loom user directory: `<loom_user_dir>/agy`.
pub fn agy_root_of(loom_user_dir: &Path) -> PathBuf {
    loom_user_dir.join(AGY_DIR)
}

/// `agy_root` as a session deny names it: with every link resolved when it
/// exists, else its longest existing ancestor resolved and the rest appended,
/// so a root not created yet is spelled the way it will resolve.
pub fn resolve_agy_root(agy_root: &Path) -> PathBuf {
    if let Ok(canonical) = agy_root.canonicalize() {
        return canonical;
    }
    match (agy_root.parent(), agy_root.file_name()) {
        (Some(parent), Some(name)) if !parent.as_os_str().is_empty() => {
            resolve_agy_root(parent).join(name)
        }
        _ => agy_root.to_path_buf(),
    }
}

/// Creates `<home>/.loom/agy` and `<loom_user_dir>/agy` (0700), each only
/// when its parent is an existing directory, so a session's OS deny has a
/// directory to cover. An existing agy directory keeps its mode; no parent is
/// created.
pub fn ensure_agy_roots(home: Option<&Path>, loom_user_dir: Option<&Path>) -> Result<()> {
    let default = home.map(|home| home.join(".loom"));
    for parent in [default.as_deref(), loom_user_dir].into_iter().flatten() {
        if !parent.is_dir() {
            continue;
        }
        let root = agy_root_of(parent);
        match std::fs::DirBuilder::new().mode(0o700).create(&root) {
            Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
                return Err(error).with_context(|| format!("create {}", root.display()));
            }
            _ => {}
        }
    }
    Ok(())
}

// Prefer the current account. Only an absent unified token permits legacy fallback.
fn token_name(cli: BorrowedFd<'_>) -> &'static str {
    match fstatat(cli, UNIFIED_TOKEN, AtFlags::AT_SYMLINK_NOFOLLOW) {
        Err(Errno::ENOENT) => TOKEN_FILE,
        _ => UNIFIED_TOKEN,
    }
}

/// Require a regular non-empty token without following links.
pub fn signed_in(login_home: &Path) -> bool {
    let Ok(cli) = walk(&login_home.join(GEMINI_DIR).join(CLI_DIR)) else {
        return false;
    };
    fstatat(&cli, token_name(cli.as_fd()), AtFlags::AT_SYMLINK_NOFOLLOW)
        .is_ok_and(|status| kind(status.st_mode) == SFlag::S_IFREG && status.st_size > 0)
}

/// `sweep_runs_in` over the agy root of [`login_home`].
pub fn sweep_run_homes() -> Result<usize> {
    let login = login_home()?;
    let root = login.parent().context("the agy login home has no parent")?;
    sweep_runs_in(root)
}

/// One run's private home `<agy root>/runs/<run id>` and its lease
/// `<agy root>/leases/<run id>`. Dropping it keeps both for the sweep.
#[derive(Debug)]
pub struct RunHome {
    agy_root: PathBuf,
    root: PathBuf,
    state_dir: PathBuf,
    run_id: String,
}

impl RunHome {
    /// Sweeps stale runs, then writes the lease and its owner, then the run
    /// directory with `.gemini/antigravity-cli` holding copies of the two
    /// token files (the session file only when present), `tmp/`, and the
    /// rules as `.gemini/GEMINI.md`. A failure after the lease exists removes
    /// what this call made.
    pub fn create(login_home: &Path, run_id: &str, rules: Option<&str>) -> Result<RunHome> {
        let agy_root = checked_agy_root(login_home, run_id, rules)?;
        if let Err(error) = sweep_runs_in(&agy_root) {
            tracing::warn!("agy run sweep of {} failed: {error:#}", agy_root.display());
        }
        let source = token_source(login_home)?;
        let parent = agy_root.parent().context("the agy root has no parent")?;
        let parent = walk_or_create(parent)?;
        let agy = owned_dir(parent.as_fd(), AGY_DIR, false)?;
        let leases = owned_dir(agy.as_fd(), LEASES_DIR, false)?;
        let lease = owned_dir(leases.as_fd(), run_id, true)
            .with_context(|| format!("create the lease of agy run {run_id}"))?;
        let root = agy_root.join(RUNS_DIR).join(run_id);
        let run = RunHome {
            state_dir: root.join(GEMINI_DIR),
            root,
            agy_root,
            run_id: run_id.to_string(),
        };
        if let Err(error) = write_new(lease.as_fd(), OWNER_FILE, owner_line().as_bytes()) {
            run.abandon(false);
            return Err(error);
        }
        let run_dir = match owned_dir(agy.as_fd(), RUNS_DIR, false)
            .and_then(|runs| owned_dir(runs.as_fd(), run_id, true))
        {
            Ok(run_dir) => run_dir,
            Err(error) => {
                run.abandon(false);
                return Err(error.context(format!("create the agy run directory {run_id}")));
            }
        };
        match fill(run_dir.as_fd(), source.as_fd(), rules) {
            Ok(()) => Ok(run),
            Err(error) => {
                run.abandon(true);
                Err(error)
            }
        }
    }

    /// `<agy root>/runs/<run id>`.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// `root()/.gemini`, agy's state directory.
    pub fn state_dir(&self) -> &Path {
        &self.state_dir
    }

    /// The run's invocation id.
    pub fn run_id(&self) -> &str {
        &self.run_id
    }

    /// Writes the lease's spawn marker; call it immediately before the
    /// boundary spawns.
    pub fn mark_spawn_begun(&self) -> Result<()> {
        let lease = walk(&self.lease_dir()).context("open the agy run lease")?;
        write_new(lease.as_fd(), SPAWN_FILE, b"")
    }

    /// Writes the boundary's identity into the lease; call it as soon as the
    /// identity is known.
    pub fn record_boundary(&self, identity: &BoundaryIdentity) -> Result<()> {
        let lease = walk(&self.lease_dir()).context("open the agy run lease")?;
        let json = serde_json::to_vec(identity).context("serialize the boundary identity")?;
        write_new(lease.as_fd(), BOUNDARY_FILE, &json)
    }

    /// After the boundary stopped: `Released` removes the run directory and
    /// then the lease (`Ok(true)`); `Unverified` keeps both for the sweep
    /// (`Ok(false)`).
    pub fn finish(self, quiescence: &Quiescence) -> Result<bool> {
        match quiescence {
            Quiescence::Released => discard(&self.agy_root, &self.run_id).map(|()| true),
            Quiescence::Unverified(reason) => {
                tracing::warn!(
                    "agy run {} kept for the sweep: its boundary is not proven stopped ({reason})",
                    self.run_id
                );
                Ok(false)
            }
        }
    }

    /// Removes a run that never reached spawn: the run directory, then the
    /// lease. Already gone is `Ok`; refused once the spawn began, or when an
    /// unreadable lease leaves that unknown.
    pub fn remove(self) -> Result<()> {
        let began = match walk(&self.lease_dir()) {
            Ok(lease) => !spawn_unmarked(lease.as_fd()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
            Err(error) => return Err(error).context("open the agy run lease"),
        };
        ensure!(
            !began,
            "agy run {} cannot be removed: its spawn began or cannot be ruled out, so only a \
             proven release or the sweep may remove it",
            self.run_id
        );
        discard(&self.agy_root, &self.run_id)
    }

    fn lease_dir(&self) -> PathBuf {
        self.agy_root.join(LEASES_DIR).join(&self.run_id)
    }

    /// Removes what a failed create made (the run directory when `run_made`,
    /// then the lease), logging a removal that fails.
    fn abandon(&self, run_made: bool) {
        let removed = if run_made {
            discard(&self.agy_root, &self.run_id)
        } else {
            remove_lease(&self.agy_root, &self.run_id)
        };
        if let Err(error) = removed {
            tracing::warn!("cannot clean up agy run {}: {error:#}", self.run_id);
        }
    }
}

/// The agy root of `login_home` after checking the create arguments.
fn checked_agy_root(login_home: &Path, run_id: &str, rules: Option<&str>) -> Result<PathBuf> {
    let agy_root = login_home
        .parent()
        .filter(|root| root.file_name() == Some(OsStr::new(AGY_DIR)));
    let Some(agy_root) = agy_root.filter(|_| {
        login_home.is_absolute() && login_home.file_name() == Some(OsStr::new(HOME_DIR))
    }) else {
        bail!(
            "{} is not an agy login home (an absolute <loom user dir>/agy/home)",
            login_home.display()
        );
    };
    crate::native_worker::ids::validate_invocation_id(run_id)
        .map_err(|error| anyhow::anyhow!("agy run id {run_id:?} is invalid: {error}"))?;
    if let Some(rules) = rules {
        ensure!(
            rules.len() <= RULES_MAX_BYTES,
            "agy rules are {} bytes; agy reads at most {RULES_MAX_BYTES}",
            rules.len()
        );
    }
    Ok(agy_root.to_path_buf())
}

/// The login home's `.gemini/antigravity-cli`, opened with no link at any
/// component; a missing one means not signed in.
fn token_source(login_home: &Path) -> Result<OwnedFd> {
    let path = login_home.join(GEMINI_DIR).join(CLI_DIR);
    match walk(&path) {
        Ok(source) => Ok(source),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => bail!(AGY_NOT_SIGNED_IN),
        Err(error) => Err(error).with_context(|| format!("open the agy login {}", path.display())),
    }
}

/// Fills a fresh run directory: the state directory with the token copies
/// and the rules, and `tmp/`.
fn fill(run: BorrowedFd<'_>, source: BorrowedFd<'_>, rules: Option<&str>) -> Result<()> {
    let gemini = owned_dir(run, GEMINI_DIR, true)?;
    let cli = owned_dir(gemini.as_fd(), CLI_DIR, true)?;
    owned_dir(run, TMP_DIR, true)?;
    let token = token_name(source);
    copy_private_at(source, token, cli.as_fd())?;
    let copied = fstatat(&cli, token, AtFlags::AT_SYMLINK_NOFOLLOW);
    ensure!(copied.is_ok_and(|s| s.st_size > 0), AGY_NOT_SIGNED_IN);
    copy_private_at(source, SESSION_FILE, cli.as_fd())?;
    if let Some(rules) = rules {
        write_new(gemini.as_fd(), RULES_FILE, rules.as_bytes())?;
    }
    Ok(())
}

/// Creates the new 0600 file `name` in `dir` (never through a link, never
/// over an existing entry) holding `contents`.
fn write_new(dir: BorrowedFd<'_>, name: &str, contents: &[u8]) -> Result<()> {
    let flags = OFlag::O_WRONLY | OFlag::O_CREAT | OFlag::O_EXCL | OFlag::O_NOFOLLOW;
    let private = Mode::S_IRUSR | Mode::S_IWUSR;
    let file = openat(dir, name, flags | OFlag::O_CLOEXEC, private)
        .with_context(|| format!("create {name}"))?;
    fchmod(&file, private).with_context(|| format!("close {name} to others"))?;
    std::fs::File::from(file)
        .write_all(contents)
        .with_context(|| format!("write {name}"))
}

/// This process's owner line: `<pid> <start> <pidns> <boot id>`, each
/// unavailable value `-`.
fn owner_line() -> String {
    let pid = std::process::id();
    let start = crate::process::process_start_time(pid)
        .map_or_else(|| UNKNOWN.to_string(), |start| start.to_string());
    let boot = crate::process::boot_id::os_boot_id().unwrap_or_else(|_| UNKNOWN.to_string());
    format!("{pid} {start} {} {boot}", own_pid_namespace())
}

/// The link target of `/proc/self/ns/pid` (Linux), else `-`.
fn own_pid_namespace() -> String {
    #[cfg(target_os = "linux")]
    if let Ok(link) = std::fs::read_link("/proc/self/ns/pid") {
        return link.to_string_lossy().into_owned();
    }
    UNKNOWN.to_string()
}

/// Removes the run directory of `run_id`, then its lease. Already gone is
/// `Ok`; the lease outlives a run directory that could not be removed.
fn discard(agy_root: &Path, run_id: &str) -> Result<()> {
    let run = agy_root.join(RUNS_DIR).join(run_id);
    private_root::remove(&run, run_id).with_context(|| format!("remove {}", run.display()))?;
    remove_lease(agy_root, run_id)
}

/// Unlinks the lease files of `run_id` and then the lease directory, never
/// following a link. Already gone is `Ok`.
fn remove_lease(agy_root: &Path, run_id: &str) -> Result<()> {
    let leases_path = agy_root.join(LEASES_DIR);
    let leases = match walk(&leases_path) {
        Ok(leases) => leases,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error).with_context(|| format!("open {}", leases_path.display())),
    };
    let flags = OFlag::O_RDONLY | OFlag::O_DIRECTORY | OFlag::O_NOFOLLOW | OFlag::O_CLOEXEC;
    let lease = match openat(&leases, run_id, flags, Mode::empty()) {
        Ok(lease) => lease,
        Err(Errno::ENOENT) => return Ok(()),
        Err(error) => return Err(error).with_context(|| format!("open the lease {run_id}")),
    };
    for name in LEASE_FILES {
        match unlinkat(&lease, name, UnlinkatFlags::NoRemoveDir) {
            Ok(()) | Err(Errno::ENOENT) => {}
            Err(error) => return Err(error).with_context(|| format!("remove lease {name}")),
        }
    }
    match unlinkat(&leases, run_id, UnlinkatFlags::RemoveDir) {
        Ok(()) | Err(Errno::ENOENT) => Ok(()),
        Err(error) => Err(error).with_context(|| format!("remove the lease {run_id}")),
    }
}

/// `pub(crate)` so the `loom agy` command tests share its `EnvGuard`.
#[cfg(test)]
#[path = "home_tests.rs"]
pub(crate) mod tests;
