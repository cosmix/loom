//! The provider half of a Linux plan: the home, the package and the worktree
//! binds of a Codex or an agy launch, and the checks of an agy plan.
//!
//! An agy launch makes these mounts beyond the shared ones (system and
//! toolchain read roots at their own paths, read only; the stage cache; Git
//! metadata and map stores, read only; the launcher and the proxy socket
//! directory, read only), each with what a worker reaches through it:
//! - the worktree, `--bind` when the launch is writable, else `--ro-bind`:
//!   the project, read and (writable) written;
//! - `W/.loom` (state root hidden) and `W/.git`, `--ro-bind`: read only. On
//!   a writable launch an absent one is first created as an empty directory;
//! - each protected name (`.claude`, `.codex`, `.agents`, `.gemini`),
//!   `--ro-bind`: read only. On a writable launch an absent one is first
//!   created as an empty directory, so a worker cannot create hooks, rules or
//!   settings there for the next run to load;
//! - `<run dir>/.gemini` at `<HOME>/.gemini`, `--bind`: this run's agy state
//!   (the token copy, the rules file, conversations and logs), read and
//!   written. It is the only path under the agy root a boundary reaches:
//!   every other bind source that is, contains or lies inside the agy root
//!   is refused, so the login home, the other runs and the leases stay out;
//! - the agy executable, `--ro-bind` at its own path unless a read root
//!   already holds it: read and run;
//! - `/dev/null`, `--ro-bind` over each sensitive file of the worktree, after
//!   every other mount (`sensitive_mask`): no read, no write;
//! - the private Cargo home at [`AGY_CARGO_HOME`], `--bind`: an empty scratch
//!   directory removed with the boundary, read and written, with the host's
//!   Cargo `registry` and `git`, `--ro-bind`, over it: read only.
//!
//! `HOME` keeps the host's value. Below it the boundary mounts the run's
//! `.gemini` and nothing else of its own; a read root below it (`~/.rustup`,
//! `~/.cargo/bin`) is bound read-only at its own path, as for Codex.
use std::ffi::OsString;
use std::fs::OpenOptions;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};
use nix::errno::Errno;
use nix::sys::stat::{mkdirat, Mode};

use super::super::environment::{self, host_cargo_home, lookup};
use super::super::mounts::{self, codex_package, executable_package, CodexPackage};
use super::super::{tmpdir, HomeKind, PackageKind, ProviderLaunch};
use super::Plan;
use crate::os_confine::bwrap;
use crate::os_confine::roots::{self, ReadRoots};

/// Where an agy boundary mounts its private Cargo home: on the read-only
/// root, outside HOME, below which only the run's `.gemini` is mounted.
const AGY_CARGO_HOME: &str = "/loom-cargo";

/// The provider home a plan mounts.
pub(super) enum PlanHome {
    /// Host `~/.codex`: a private tmpfs with `sessions/`, the auth files and
    /// `AGENTS.md` bound onto it, and `W/.claude` required read-only.
    Codex(PathBuf),
    /// The agy run's state directory, bound at `<HOME>/.gemini`.
    Agy(AgyHome),
}

/// What an agy plan binds and keeps out.
pub(super) struct AgyHome {
    /// Canonical `<run dir>/.gemini`.
    state: PathBuf,
    /// `<HOME>/.gemini`, HOME from the host environment.
    target: PathBuf,
    /// The agy root, the run directory's grandparent.
    root: PathBuf,
    protected: Vec<String>,
    writable: bool,
}

impl PlanHome {
    /// The host directory the home exposes.
    pub(super) fn source(&self) -> &PathBuf {
        match self {
            Self::Codex(codex_home) => codex_home,
            Self::Agy(agy) => &agy.state,
        }
    }

    /// The home as `refuse_exposed_tmpdir` names it, with its host directory.
    pub(super) fn named(&self) -> (&'static str, &Path) {
        match self {
            Self::Codex(codex_home) => ("the Codex home", codex_home),
            Self::Agy(agy) => ("the agy state directory", &agy.state),
        }
    }
}

impl AgyHome {
    /// Refuse `source` when it is, contains or lies inside the agy root,
    /// comparing resolved paths so a symlinked alias is caught.
    fn refuse_overlap(&self, source: &Path) -> Result<()> {
        if roots::overlaps(source, &self.root) {
            bail!(
                "agy boundary source {} overlaps the agy root {}",
                source.display(),
                self.root.display()
            );
        }
        Ok(())
    }
}

/// The home of `launch` for the canonical `worktree`. An agy home needs an
/// absolute host `HOME`, a real run directory with a real `.gemini`, plain
/// protected names and a worktree clear of the agy root.
pub(super) fn plan_home(
    launch: &ProviderLaunch,
    host: &[(OsString, OsString)],
    worktree: &Path,
) -> Result<PlanHome> {
    let run_dir = match &launch.home {
        HomeKind::Codex { codex_home } => return Ok(PlanHome::Codex(codex_home.clone())),
        HomeKind::Agy { run_dir } => run_dir,
    };
    let home = lookup(host, "HOME")
        .map(Path::new)
        .filter(|home| home.is_absolute())
        .context("an agy boundary needs an absolute HOME in the host environment")?;
    let root = run_dir.parent().and_then(Path::parent).with_context(|| {
        format!(
            "the agy run directory {} has no agy root",
            run_dir.display()
        )
    })?;
    if let Some(name) = launch.protected.iter().find(|name| !plain_name(name)) {
        bail!("the protected worktree entry {name:?} is not a plain name");
    }
    mounts::require_dir(run_dir)?;
    let state = run_dir.join(".gemini");
    mounts::require_dir(&state)?;
    let agy = AgyHome {
        state: state
            .canonicalize()
            .with_context(|| format!("resolve {}", state.display()))?,
        target: home.join(".gemini"),
        root: root.to_path_buf(),
        protected: launch.protected.clone(),
        writable: launch.worktree_writable,
    };
    agy.refuse_overlap(worktree)?;
    Ok(PlanHome::Agy(agy))
}

/// Whether `name` is one worktree entry: no separator, no `.` or `..`.
fn plain_name(name: &str) -> bool {
    let mut components = Path::new(name).components();
    matches!(components.next(), Some(Component::Normal(_))) && components.next().is_none()
}

/// The package `launch` runs.
pub(super) fn package(launch: &ProviderLaunch) -> Result<CodexPackage> {
    match launch.package {
        PackageKind::CodexRelease => codex_package(&launch.program),
        PackageKind::Executable => executable_package(&launch.program),
    }
}

/// The launch's extra variables, appended to the boundary environment.
pub(super) fn extra_env(launch: &ProviderLaunch) -> Vec<(OsString, OsString)> {
    launch
        .extra_env
        .iter()
        .map(|(name, value)| (name.into(), value.into()))
        .collect()
}

/// The command `CargoScratch::prepare_private` reads the Cargo home from: an
/// agy plan names [`AGY_CARGO_HOME`], so the private Cargo home is mounted
/// there instead of at the host's Cargo home below HOME.
pub(super) fn scratch_probe(
    plan: &Plan,
    env: &[(OsString, OsString)],
    host: &[(OsString, OsString)],
) -> Command {
    let mut probe = environment::scratch_probe(&plan.program, env, host);
    if let Some(PlanHome::Agy(_)) = &plan.home {
        probe.env("CARGO_HOME", AGY_CARGO_HOME);
    }
    probe
}

/// The worktree, then the provider home and package. Codex and a plain
/// payload keep the Codex worktree policy (`mounts::worktree`); an agy plan
/// prepares its protected names on a writable worktree, then binds them.
pub(super) fn bind_provider(
    command: &mut Command,
    plan: &Plan,
    roots: &ReadRoots,
    host: &[(OsString, OsString)],
) -> Result<()> {
    match &plan.home {
        Some(PlanHome::Agy(agy)) => {
            bind_agy(command, plan, agy, roots)?;
            bind_agy_cargo_sources(command, host);
            Ok(())
        }
        Some(PlanHome::Codex(codex_home)) => {
            mounts::worktree(command, &plan.worktree, true)?;
            mounts::codex_home(command, codex_home, unbound_package(plan, roots))
        }
        None => mounts::worktree(command, &plan.worktree, false),
    }
}

fn bind_agy(command: &mut Command, plan: &Plan, agy: &AgyHome, roots: &ReadRoots) -> Result<()> {
    if agy.writable {
        prepare_protected(&plan.worktree, &agy.protected)?;
    }
    let w = &plan.worktree;
    mounts::worktree_with(command, w, &agy.protected, false, agy.writable)?;
    command.arg("--bind").arg(&agy.state).arg(&agy.target);
    if let Some(root) = unbound_package(plan, roots) {
        bwrap::ro_bind(command, root);
    }
    Ok(())
}

/// The host's Cargo `registry` and `git`, read-only over the private Cargo
/// home at [`AGY_CARGO_HOME`], and `CARGO_HOME` naming it.
fn bind_agy_cargo_sources(command: &mut Command, host: &[(OsString, OsString)]) {
    let cargo = host_cargo_home(host);
    for name in ["registry", "git"] {
        let source = cargo.as_ref().map(|cargo| cargo.join(name));
        if let Some(source) = source.filter(|source| source.is_dir()) {
            let target = Path::new(AGY_CARGO_HOME).join(name);
            command.arg("--ro-bind").arg(source).arg(target);
        }
    }
    command.env("CARGO_HOME", AGY_CARGO_HOME);
}

/// The package root to bind, unless a read root already exposes the program.
fn unbound_package<'a>(plan: &'a Plan, roots: &ReadRoots) -> Option<&'a Path> {
    let roots = roots.roots();
    plan.package
        .as_ref()
        .filter(|package| !roots.iter().any(|root| package.program.starts_with(root)))
        .map(|package| package.root.as_path())
}

/// Worktree entries `mounts::worktree_with` binds read-only when present.
/// A writable agy launch creates an absent one as an empty directory first,
/// so a worker cannot create one, as the macOS profile denies writes to them
/// whether or not they exist. An existing one keeps its kind: `.git` is a
/// file in a linked worktree. Git skips an empty `.git` directory while it
/// searches for a repository.
const AGY_READ_ONLY: [&str; 2] = [".git", ".loom"];

/// Create each absent [`AGY_READ_ONLY`] and `protected` entry of the
/// worktree `w` as an empty directory, relative to a descriptor of `w`
/// opened without following a link, so the read-only bind of each covers
/// it. An existing protected entry must be a real directory.
fn prepare_protected(w: &Path, protected: &[String]) -> Result<()> {
    let dir = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(w)
        .with_context(|| format!("open the worktree {}", w.display()))?;
    for name in AGY_READ_ONLY {
        create_absent(dir.as_fd(), w, name)?;
    }
    for name in protected {
        create_absent(dir.as_fd(), w, name)?;
        mounts::require_dir(&w.join(name))?;
    }
    Ok(())
}

/// Creates `name` in the worktree `dir` (`w`) as an empty 0755 directory
/// unless an entry of that name exists.
fn create_absent(dir: BorrowedFd<'_>, w: &Path, name: &str) -> Result<()> {
    match mkdirat(dir, name, Mode::from_bits_truncate(0o755)) {
        Ok(()) | Err(Errno::EEXIST) => Ok(()),
        Err(error) => Err(error).with_context(|| format!("create {}", w.join(name).display())),
    }
}

/// Refuse an agy plan's `command` when a bind source other than the home
/// bind is, contains or lies inside the agy root. Codex plans pass.
pub(super) fn refuse_agy_overlap(plan: &Plan, command: &Command) -> Result<()> {
    let Some(PlanHome::Agy(agy)) = &plan.home else {
        return Ok(());
    };
    for source in tmpdir::bind_sources(command)? {
        if source != agy.state {
            agy.refuse_overlap(source)?;
        }
    }
    Ok(())
}
