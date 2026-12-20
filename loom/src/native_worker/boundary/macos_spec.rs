//! What one macOS boundary exposes: the Seatbelt spec, the binaries it runs
//! and its environment, derived from the supervisor's `BoundarySpec` and the
//! launch's private state (`MacPrivate`).
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};

use super::environment::{agy_seatbelt_environment, host_cargo_home, lookup, seatbelt_environment};
use super::mounts::{self, codex_package, executable_package, SYSTEM_CODEX_CONFIG};
use super::private_root::{self, PrivateRoot};
use super::seatbelt_profile::{agy_seatbelt_home, HostFiles, SeatbeltBoundarySpec, SeatbeltHome};
use super::BoundarySpec;
use crate::os_confine::roots::read_roots;
use crate::verify::criteria::{git_dirs, NetworkAccess};

/// The worktree entries no write may reach for every launch: Git metadata,
/// loom state and agent configuration, which later trusted readers follow.
/// The launch's own protected names follow them.
const PROTECTED: [&str; 3] = [".git", ".loom", ".claude"];

/// Where one launch keeps its private state.
pub(super) enum MacPrivate {
    /// The private invocation root below the stage cache, and the host Codex
    /// home its auth files were copied from.
    Codex {
        root: PrivateRoot,
        codex_home: PathBuf,
    },
    /// The canonical agy run directory, created and owned by its `RunHome`.
    Agy { run_dir: PathBuf },
}

impl MacPrivate {
    /// The root reclaimed after a proven release (`MacIdentity.scratch_root`).
    pub(super) fn root(&self) -> &Path {
        match self {
            Self::Codex { root, .. } => &root.root,
            Self::Agy { run_dir } => run_dir,
        }
    }

    /// Undoes a launch that started no process: a Codex invocation root is
    /// removed; an agy run directory is left to its owner.
    pub(super) fn discard(&self, invocation: &str) {
        let Self::Codex { root, .. } = self else {
            return;
        };
        if let Err(cleanup) = private_root::remove(&root.root, invocation) {
            tracing::warn!(error = %cleanup, "cannot remove an unused private root");
        }
    }
}

/// One macOS launch: the profile's spec and the host toolchain files it
/// reaches, the canonical loom and provider executables, and the whole
/// environment.
pub(super) struct MacPlan {
    pub(super) seatbelt: SeatbeltBoundarySpec,
    pub(super) host_files: HostFiles,
    pub(super) loom: PathBuf,
    pub(super) program: PathBuf,
    pub(super) env: Vec<(OsString, OsString)>,
}

/// The provider half of a plan.
pub(super) struct ProviderPlan {
    /// The canonical provider executable.
    pub(super) program: PathBuf,
    /// The package's read root: a Codex release directory or the executable.
    pub(super) package_root: PathBuf,
    /// The environment before the launch's own variables.
    pub(super) env: Vec<(OsString, OsString)>,
    pub(super) tmp: PathBuf,
    pub(super) home: SeatbeltHome,
    pub(super) hidden: Vec<PathBuf>,
}

/// What both provider halves start from: the canonical worktree and loom
/// binary, the host `HOME` and the supervisor's environment.
pub(super) struct PlanBase<'a> {
    pub(super) spec: &'a BoundarySpec,
    pub(super) worktree: PathBuf,
    pub(super) loom: PathBuf,
    pub(super) home: Option<PathBuf>,
    pub(super) host: &'a [(OsString, OsString)],
}

/// The plan for `spec` running in `private`, with the bridge serving
/// `port`. Read roots are the installation and toolchain roots of the
/// boundary's own environment, the canonical loom binary, the provider's
/// package and the Git metadata outside the worktree. The state root
/// (`.loom/work`), the real Codex home and the system Codex configuration
/// are hidden, even below a read root; an agy home denies more
/// (`agy_seatbelt_home`).
pub(super) fn plan(
    spec: &BoundarySpec,
    private: &MacPrivate,
    port: u16,
    host: &[(OsString, OsString)],
) -> Result<MacPlan> {
    let base = PlanBase::new(spec, host)?;
    let mut provider = match private {
        MacPrivate::Codex { root, codex_home } => codex_plan(&base, root, codex_home)?,
        MacPrivate::Agy { run_dir } => agy_plan(&base, run_dir)?,
    };
    let extra = spec.launch.extra_env.iter();
    provider
        .env
        .extend(extra.map(|(name, value)| (name.into(), value.into())));
    let read_roots = boundary_read_roots(&provider, &base.worktree);
    let seatbelt = SeatbeltBoundarySpec {
        protected: protected(&base.worktree, &spec.launch.protected),
        hidden: provider.hidden,
        worktree: base.worktree,
        tmp: provider.tmp,
        home: provider.home,
        read_roots,
        proxy_socket: spec.proxy_socket.clone(),
        bridge_port: port,
        worktree_writable: spec.launch.worktree_writable,
    };
    let host_files = HostFiles {
        cargo_home: host_cargo_home(host),
        home: base.home,
    };
    Ok(MacPlan {
        seatbelt,
        host_files,
        loom: base.loom,
        program: provider.program,
        env: provider.env,
    })
}

impl<'a> PlanBase<'a> {
    fn new(spec: &'a BoundarySpec, host: &'a [(OsString, OsString)]) -> Result<Self> {
        let worktree = spec
            .worktree
            .canonicalize()
            .with_context(|| format!("resolve the worktree {}", spec.worktree.display()))?;
        let loom = spec
            .loom_program
            .canonicalize()
            .with_context(|| format!("resolve the loom binary {}", spec.loom_program.display()))?;
        Ok(Self {
            spec,
            worktree,
            loom,
            home: lookup(host, "HOME").map(PathBuf::from),
            host,
        })
    }
}

/// The Codex half: the codex package (refused when its directory holds the
/// worktree, the host Codex home, the private root or `HOME`), the
/// environment naming the private temp directory and Codex home copy, and
/// the real Codex homes hidden.
fn codex_plan(base: &PlanBase, root: &PrivateRoot, codex_home: &Path) -> Result<ProviderPlan> {
    let package = codex_package(&base.spec.launch.program)?;
    let exposed = [&base.worktree, &codex_home.to_path_buf(), &root.root];
    mounts::refuse_wide_package(&package.root, exposed.into_iter().chain(base.home.as_ref()))?;
    let env = seatbelt_environment(
        base.host,
        &base.loom,
        (&root.tmp, &root.codex_home),
        &base.spec.invocation,
        package.helper_dir.as_deref(),
    );
    Ok(ProviderPlan {
        program: package.program,
        package_root: package.root,
        env,
        tmp: root.tmp.clone(),
        home: SeatbeltHome::Codex(root.codex_home.clone()),
        hidden: hidden(&base.worktree, codex_home, base.home.as_deref()),
    })
}

/// The agy half of a plan for the canonical `run_dir`: the executable
/// alone (a script is refused), the environment homed in the run directory,
/// and the agy home with its denied paths. Needs an absolute host `HOME`:
/// without it the operator's own agy state could not be denied.
fn agy_plan(base: &PlanBase, run_dir: &Path) -> Result<ProviderPlan> {
    let home = base
        .home
        .as_deref()
        .filter(|home| home.is_absolute())
        .context("an agy boundary needs an absolute HOME in the host environment")?;
    let agy_root = run_dir.parent().and_then(Path::parent).with_context(|| {
        format!(
            "the agy run directory {} has no agy root",
            run_dir.display()
        )
    })?;
    let package = executable_package(&base.spec.launch.program)?;
    let env = agy_seatbelt_environment(base.host, &base.loom, run_dir, &base.spec.invocation);
    Ok(ProviderPlan {
        program: package.program,
        package_root: package.root,
        env,
        tmp: run_dir.join("tmp"),
        home: agy_seatbelt_home(run_dir, Some(home), agy_root),
        hidden: vec![
            base.worktree.join(".loom/work"),
            PathBuf::from(SYSTEM_CODEX_CONFIG),
            home.join(".codex"),
        ],
    })
}

/// [`PROTECTED`], then each of `launch` not already listed, below
/// `worktree`. A Codex launch protects `.codex`, giving
/// `.git`, `.loom`, `.claude`, `.codex`.
fn protected(worktree: &Path, launch: &[String]) -> Vec<PathBuf> {
    let mut names: Vec<&str> = PROTECTED.to_vec();
    for name in launch {
        if !names.contains(&name.as_str()) {
            names.push(name);
        }
    }
    names.iter().map(|name| worktree.join(name)).collect()
}

/// The installation and toolchain roots of the provider's environment
/// (probed with its program), its package root and the Git metadata of
/// `worktree`.
fn boundary_read_roots(provider: &ProviderPlan, worktree: &Path) -> Vec<PathBuf> {
    let mut probe = Command::new(&provider.program);
    probe
        .env_clear()
        .envs(provider.env.iter().map(|(k, v)| (k, v)));
    let mut roots = read_roots(&probe);
    roots.push(provider.package_root.clone());
    let git = git_dirs(worktree, NetworkAccess::Denied).map(|dirs| dirs.roots);
    roots.extend(git.unwrap_or_default());
    roots.dedup();
    roots
}

/// The state root of `worktree`, the real Codex home `codex_home` (and
/// `$HOME/.codex` when that differs) and the system Codex configuration.
/// The profile hides each at its own path and its target, then re-allows
/// reads of the map stores below the state root.
fn hidden(worktree: &Path, codex_home: &Path, home: Option<&Path>) -> Vec<PathBuf> {
    let mut hidden = vec![
        worktree.join(".loom/work"),
        codex_home.to_path_buf(),
        PathBuf::from(SYSTEM_CODEX_CONFIG),
    ];
    let default_home = home.map(|home| home.join(".codex"));
    hidden.extend(default_home.filter(|path| path != codex_home));
    hidden
}
