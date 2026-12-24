//! Host caches and tool state every stage must be able to WRITE: Rust's package
//! managers, and Dart and Flutter.
//!
//! `cargo add` / `cargo fetch` inside a worktree session die with `EROFS` /
//! `Read-only file system` because the sandbox's write set is the worktree, the
//! session temp dir and whatever the plan lists, never the manager's per-user
//! cache. The stage then fails at its very first dependency install, before
//! any of its own code runs.
//!
//! Every other ecosystem (bun, npm, pnpm, yarn, deno, uv, pip, go, ccache,
//! sccache, gradle, maven) writes the stage's own cache root instead
//! ([`crate::stage_cache::session::apply_session_grant`]), with the host caches
//! as read-only seeds. Cargo and rustup stay here: their homes also hold the
//! toolchains and credentials of the operator's other work, so they cannot move
//! under the root. Dart and Flutter each keep one state path that no variable
//! moves ([`tool_state`]).
//!
//! Emitted as `sandbox.filesystem.allowWrite`: additive, tilde-expanded,
//! OS-enforced for child processes.
//!
//! **Policy: CACHE DIRECTORIES ONLY, never a credential-bearing parent.**
//! `~/.cargo` as a whole is NOT granted (`~/.cargo/credentials.toml` lives
//! there); `~/.m2`, `~/.gradle`, `~/.config` are not on the list at all.
//! Claude Code's sandbox SKIPS a listed path that does not exist
//! (`[Sandbox Linux] Skipping non-existent write path`), and a session cannot
//! create the directory itself. [`ensure_cargo_cache_dirs`] therefore creates the
//! ones the tools cannot run without before the capsule names them, on a host
//! that uses the tool; an entry for a tool the user never installed costs nothing.
//!
//! **Relocated homes.** `CARGO_HOME` and `RUSTUP_HOME` move these caches.
//! [`relocated_homes`] reads them once per launch; an accepted one gets the same
//! entries granted, the same credential files denied, and its variable exported to
//! the session, which otherwise falls back to the default home. A value that is
//! not absolute, names a configuration or credential directory, or would widen the
//! session's writes to the repository, the home directory or a control surface, is
//! refused, and `loom run` keeps it out of the daemon ([`refused_homes`]). An entry that is itself a symlink
//! is not granted below a relocated home: the plan's
//! `sandbox.filesystem.allow_write` grants its target.

use anyhow::{Context, Result};
use shell_escape::escape;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::control_surfaces::ControlSurfaces;
use super::MergedSandboxConfig;
use crate::fs::permissions::state_root::{
    CREDENTIAL_DENY_READ_PATHS, CREDENTIAL_FILE_DENY_READ_PATHS,
};

/// Per-user caches and tool state, tilde form, granted to EVERY stage.
///
/// Owner decision 11: `~/.rustup/toolchains` is dropped entirely, an
/// executable install directory and not a cache; the operator preinstalls
/// toolchains instead.
pub const PACKAGE_MANAGER_CACHE_WRITE_PATHS: [&str; 10] = [
    // cargo: registry + git checkouts, plus the lock/tracking files cargo opens
    // read-write at the top of CARGO_HOME. NOT `~/.cargo` itself: credentials.toml.
    "~/.cargo/registry",
    "~/.cargo/git",
    "~/.cargo/.package-cache",
    "~/.cargo/.package-cache-mutate",
    "~/.cargo/.global-cache",
    // rustup: download/tracking files only. NOT `~/.rustup/toolchains`: see
    // the module doc.
    "~/.rustup/downloads",
    "~/.rustup/tmp",
    "~/.rustup/update-hashes",
    // Dart and Flutter: see [`tool_state`].
    tool_state::DART_TELEMETRY,
    tool_state::FLUTTER_STATE,
];

/// A tool whose home directory holds caches from [`PACKAGE_MANAGER_CACHE_WRITE_PATHS`].
#[derive(Debug)]
struct ToolHome {
    /// The variable that moves the home.
    variable: &'static str,
    /// The home without the variable, tilde form with a trailing slash.
    default_home: &'static str,
    /// The executable whose presence means the host uses the tool.
    program: &'static str,
    /// The granted directories the tool fails without, relative to its home.
    needed_dirs: [&'static str; 2],
}

/// What the tools need, observed with the home read-only:
/// - cargo stores downloads and git checkouts in `registry` and `git`. Its other
///   entries are files: it runs without them when it cannot create them, and
///   creating a directory in their place would break it.
/// - rustup's `cargo` and `rustc` proxies fail on every call when they cannot
///   create `update-hashes`, and `rustup check` when it cannot create `tmp`.
///   Only a toolchain install uses `downloads`, and it fails on the read-only
///   `toolchains` with or without it, so that one is not created.
const TOOL_HOMES: [ToolHome; 2] = [
    ToolHome {
        variable: "CARGO_HOME",
        default_home: "~/.cargo/",
        program: "cargo",
        needed_dirs: ["registry", "git"],
    },
    ToolHome {
        variable: "RUSTUP_HOME",
        default_home: "~/.rustup/",
        program: "rustup",
        needed_dirs: ["update-hashes", "tmp"],
    },
];

impl ToolHome {
    fn default_under(&self, home: &Path) -> PathBuf {
        home.join(
            self.default_home
                .trim_start_matches("~/")
                .trim_end_matches('/'),
        )
    }

    /// The `paths` below the default home, moved below `root`.
    fn moved(&self, paths: &[&str], root: &Path) -> Vec<PathBuf> {
        paths
            .iter()
            .filter_map(|path| path.strip_prefix(self.default_home))
            .map(|entry| root.join(entry))
            .collect()
    }
}

/// A tool home its variable moved, accepted by [`relocated_homes`].
#[derive(Debug)]
struct RelocatedHome {
    tool: &'static ToolHome,
    /// The variable's value as the host spells it.
    value: String,
    /// The value with symlinks resolved.
    root: PathBuf,
}

/// The tool homes `CARGO_HOME` and `RUSTUP_HOME` move, for one launch.
#[derive(Debug, Default)]
pub(crate) struct RelocatedHomes {
    accepted: Vec<RelocatedHome>,
    /// The variables whose value is refused; neither granted nor exported.
    pub(crate) refused: Vec<&'static str>,
}

impl RelocatedHomes {
    /// The cache entries sessions may write, absolute.
    pub(crate) fn allow_write(&self) -> Vec<String> {
        self.accepted
            .iter()
            .flat_map(|home| {
                home.tool
                    .moved(&PACKAGE_MANAGER_CACHE_WRITE_PATHS, &home.root)
            })
            .filter(|entry| !entry.is_symlink())
            .map(|entry| entry.display().to_string())
            .collect()
    }

    /// Grant the cache entries in `config` and deny reading the credential files
    /// beside them, in the `//abs` form read denies take.
    pub(crate) fn apply(&self, config: &mut MergedSandboxConfig) {
        config.filesystem.allow_write.extend(self.allow_write());
        let credentials = self
            .accepted
            .iter()
            .flat_map(|home| {
                home.tool
                    .moved(&CREDENTIAL_FILE_DENY_READ_PATHS, &home.root)
            })
            .map(|file| format!("/{}", file.display()));
        config.filesystem.deny_read.extend(credentials);
    }

    /// The variables as shell-escaped `NAME=value \` continuation lines for the
    /// session wrapper's `exec env -i` invocation.
    pub(crate) fn wrapper_exports(&self) -> String {
        self.exports()
            .map(|(name, value)| format!("    {} \\\n", escape(format!("{name}={value}").into())))
            .collect()
    }

    /// Each accepted variable with its value, for a session's environment.
    pub(crate) fn exports(&self) -> impl Iterator<Item = (&'static str, &str)> + '_ {
        self.accepted
            .iter()
            .map(|home| (home.tool.variable, home.value.as_str()))
    }

    fn root_of(&self, tool: &ToolHome) -> Option<PathBuf> {
        self.accepted
            .iter()
            .find(|home| home.tool.variable == tool.variable)
            .map(|home| home.root.clone())
    }
}

/// The tool homes this process's environment moves away from `home`. A value
/// naming the default home moves nothing.
pub(crate) fn relocated_homes(
    home: &Path,
    repo_root: &Path,
    scratch_root: &Path,
) -> RelocatedHomes {
    relocated_homes_of(host_variable, home, repo_root, scratch_root)
}

/// The variables of the environment `variable` reads whose value
/// [`relocated_homes`] refuses or that are empty; without a home directory or a
/// scratch root to judge by, every variable set.
pub(crate) fn refused_homes(
    variable: impl Fn(&str) -> Option<OsString>,
    home: Option<&Path>,
    repo_root: &Path,
    scratch_root: Option<&Path>,
) -> Vec<&'static str> {
    let set = TOOL_HOMES
        .iter()
        .map(|tool| tool.variable)
        .filter(|name| variable(name).is_some());
    let (Some(home), Some(scratch_root)) = (home, scratch_root) else {
        return set.collect();
    };
    let homes = relocated_homes_of(&variable, home, repo_root, scratch_root);
    set.filter(|name| {
        homes.refused.contains(name) || variable(name).is_some_and(|value| value.is_empty())
    })
    .collect()
}

fn relocated_homes_of(
    variable: impl Fn(&str) -> Option<OsString>,
    home: &Path,
    repo_root: &Path,
    scratch_root: &Path,
) -> RelocatedHomes {
    let home = resolved(home);
    let config_home = variable("XDG_CONFIG_HOME").map(PathBuf::from);
    // The repository stands in for the state root, which lies inside it.
    let surfaces = ControlSurfaces::new(
        &resolved(repo_root),
        Some(&resolved(scratch_root)),
        &[],
        Some(&home),
    );
    let mut homes = RelocatedHomes::default();
    for tool in &TOOL_HOMES {
        let Some(value) = variable(tool.variable).filter(|value| !value.is_empty()) else {
            continue;
        };
        let root = resolved(Path::new(&value));
        if root == resolved(&tool.default_under(&home)) {
            continue;
        }
        match value.into_string() {
            Ok(value)
                if may_grant_below(tool, &value, &root, &home, &surfaces)
                    && !holds_configuration(&root, &home, config_home.as_deref()) =>
            {
                homes.accepted.push(RelocatedHome { tool, value, root });
            }
            _ => homes.refused.push(tool.variable),
        }
    }
    homes
}

/// Whether `tool`'s cache entries below `root`, the resolved `value`, may be
/// granted: an absolute, literal path that is no ancestor of `home` or `home`
/// itself, and entries that neither lie in nor hold a control surface.
fn may_grant_below(
    tool: &ToolHome,
    value: &str,
    root: &Path,
    home: &Path,
    surfaces: &ControlSurfaces,
) -> bool {
    let literal = root
        .to_str()
        .is_some_and(|text| !text.contains(['*', '?', '[', ']', '{', '}']));
    Path::new(value).is_absolute()
        && literal
        && !home.starts_with(root)
        && !tool
            .moved(&PACKAGE_MANAGER_CACHE_WRITE_PATHS, root)
            .iter()
            .any(|entry| surfaces.names(&format!("Edit(/{}/**)", entry.display())))
}

/// Whether `root` is a configuration directory, lies in git's (`~/.config/git`,
/// which the `git` cache entry would name), or holds or lies in a credential
/// path: confined commands may read everything below a `RUSTUP_HOME`.
fn holds_configuration(root: &Path, home: &Path, config_home: Option<&Path>) -> bool {
    let default = home.join(".config");
    let configuration = [Some(default.as_path()), config_home]
        .into_iter()
        .flatten()
        .map(resolved)
        .any(|dir| root == dir || root.starts_with(dir.join("git")));
    configuration
        || CREDENTIAL_DENY_READ_PATHS
            .iter()
            .chain(&CREDENTIAL_FILE_DENY_READ_PATHS)
            .map(|path| path.trim_start_matches("~/").trim_end_matches("/**"))
            .map(|path| resolved(&home.join(path)))
            .any(|path| path.starts_with(root) || root.starts_with(path))
}

/// `path` with the symlinks of its longest existing part resolved.
fn resolved(path: &Path) -> PathBuf {
    path.ancestors()
        .find_map(|existing| {
            let rest = path.strip_prefix(existing).ok()?;
            let canonical = existing.canonicalize().ok()?;
            Some(canonical.components().chain(rest.components()).collect())
        })
        .unwrap_or_else(|| path.to_path_buf())
}

#[cfg(not(test))]
fn host_variable(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// Test builds see only the variables a test sets with [`tests::HostVariables`]:
/// rustup's proxies export the real homes to every test binary they run.
#[cfg(test)]
fn host_variable(name: &str) -> Option<OsString> {
    tests::HostVariables::get(name)
}

/// Create the cache directories cargo and rustup cannot run without, for each
/// tool the host uses: one whose home exists, or that is `installed`. Any other
/// home is left alone. Then the state of the other `installed` tools
/// ([`tool_state::ensure`]). Returns what could not be created.
pub(crate) fn ensure_cargo_cache_dirs(
    home: &Path,
    relocated: &RelocatedHomes,
    installed: impl Fn(&str) -> bool,
) -> Vec<anyhow::Error> {
    let mut errors = Vec::new();
    for tool in &TOOL_HOMES {
        let root = relocated
            .root_of(tool)
            .unwrap_or_else(|| tool.default_under(home));
        if root.is_dir() || installed(tool.program) {
            let dirs = tool.needed_dirs.iter().map(|dir| root.join(dir));
            errors.extend(dirs.filter_map(|dir| create_dir(&dir).err()));
        }
    }
    errors.extend(tool_state::ensure(home, installed));
    errors
}

fn create_dir(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))
}

mod tool_state;

#[cfg(test)]
pub(crate) mod tests;
