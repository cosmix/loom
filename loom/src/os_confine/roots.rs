//! The read-only roots of a confined command, from its own environment:
//! system and runtime installation directories, Cargo and rustup state, and
//! the host build-cache seeds and home-installed toolchains a stage cache
//! layers over (`crate::stage_cache`).

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::stage_cache::{seed_read_roots, toolchain_read_roots};

#[cfg(test)]
thread_local! {
    static DISCOVERIES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many root discoveries (`ReadRoots::for_command`, `ReadRoots::beside`)
/// the calling thread has run; per thread so parallel tests stay apart. Its
/// only reader is Linux-only.
#[cfg(all(test, target_os = "linux"))]
pub(crate) fn discoveries() -> usize {
    DISCOVERIES.with(std::cell::Cell::get)
}

pub(crate) fn environment_path(command: &Command, key: &str) -> Option<PathBuf> {
    command
        .get_envs()
        .find_map(|(name, value)| (name == key).then_some(value).flatten().map(PathBuf::from))
}

pub(crate) fn cargo_home(command: &Command) -> Option<PathBuf> {
    environment_path(command, "CARGO_HOME")
        .or_else(|| environment_path(command, "HOME").map(|home| home.join(".cargo")))
}

/// The variables `command` sets, by name; removed and non-UTF-8 names are skipped.
pub(crate) fn command_environment(command: &Command) -> BTreeMap<String, OsString> {
    command
        .get_envs()
        .filter_map(|(name, value)| Some((name.to_str()?.to_string(), value?.to_os_string())))
        .collect()
}

/// Whether `a` and `b` are the same path or one lies inside the other, after
/// each resolves through its longest existing ancestor: a root named through
/// a symlink, or a path below it not yet created, still meets its target. A
/// path with no existing ancestor is compared as given.
pub(crate) fn overlaps(a: &Path, b: &Path) -> bool {
    let (a, b) = (resolved(a), resolved(b));
    a.starts_with(&b) || b.starts_with(&a)
}

fn resolved(path: &Path) -> PathBuf {
    for ancestor in path.ancestors() {
        let Ok(canonical) = ancestor.canonicalize() else {
            continue;
        };
        return match path.strip_prefix(ancestor) {
            Ok(rest) if !rest.as_os_str().is_empty() => canonical.join(rest),
            _ => canonical,
        };
    }
    path.to_path_buf()
}

/// The variables of a confined command that place its installation roots.
#[derive(Debug, Default, Clone)]
pub(crate) struct EnvView {
    pub home: Option<PathBuf>,
    /// `CARGO_HOME`, else `HOME/.cargo`.
    pub cargo_home: Option<PathBuf>,
    pub rustup_home: Option<PathBuf>,
    /// The running loom binary, which the preparer names.
    pub loom_bin: Option<PathBuf>,
}

impl EnvView {
    pub(crate) fn from_command(command: &Command) -> Self {
        Self::from_map(&command_environment(command))
    }

    fn from_map(environment: &BTreeMap<String, OsString>) -> Self {
        let path = |key: &str| environment.get(key).map(PathBuf::from);
        let home = path("HOME");
        Self {
            cargo_home: path("CARGO_HOME").or_else(|| home.as_ref().map(|h| h.join(".cargo"))),
            rustup_home: path("RUSTUP_HOME"),
            loom_bin: path("LOOM_BIN"),
            home,
        }
    }
}

/// The existing read-only roots of one confined command, discovered once.
pub(crate) struct ReadRoots {
    roots: Vec<PathBuf>,
}

impl ReadRoots {
    /// The existing installation roots of `env`, without the host seeds and
    /// toolchain roots `ReadRoots::beside` adds: a native worker's boundary
    /// binds these beside writable roots it chooses itself (Linux binds them
    /// read-only, the macOS Seatbelt profile allows reading below them).
    pub(crate) fn for_command(env: &EnvView) -> ReadRoots {
        #[cfg(test)]
        DISCOVERIES.with(|count| count.set(count.get() + 1));
        ReadRoots {
            roots: existing(installation_roots(env)),
        }
    }

    /// The existing read-only roots of a confined command with `environment`:
    /// its installation roots, then the host seeds and toolchain roots its
    /// environment names, less any that is, contains or lies inside one of the
    /// canonical `writable` roots. A launcher applies read-only roots after the
    /// writable ones, so such a root would make part of the tree, or all of
    /// it, read-only. Seeds resolve from `seed_env`, loom's own host
    /// environment, when a stage cache names them from it, else from the
    /// command's environment; toolchain roots always come from the command's
    /// own `PATH`. Neither keeps a seed path, `PATH` entry or symlink that
    /// reaches a writable root, as named or at any hop: the command could
    /// plant a link there (`stage_cache::Writable`).
    pub(crate) fn beside(
        environment: &BTreeMap<String, OsString>,
        writable: &[&Path],
        seed_env: Option<&BTreeMap<String, OsString>>,
    ) -> ReadRoots {
        #[cfg(test)]
        DISCOVERIES.with(|count| count.set(count.get() + 1));
        let mut roots = installation_roots(&EnvView::from_map(environment));
        let mut environment = environment.clone();
        drop_loom_directory(&mut environment);
        let host_roots = seed_read_roots(seed_env.unwrap_or(&environment), writable)
            .into_iter()
            .chain(toolchain_read_roots(&environment, writable));
        for root in host_roots {
            let canonical = root.canonicalize().unwrap_or_else(|_| root.clone());
            let covered = writable
                .iter()
                .any(|writable| overlaps(&canonical, writable));
            if !covered && !roots.contains(&root) {
                roots.push(root);
            }
        }
        ReadRoots {
            roots: existing(roots),
        }
    }

    pub(crate) fn roots(&self) -> &[PathBuf] {
        &self.roots
    }
}

/// The existing installation roots of `command`, for a caller that needs the
/// list in one step; a launcher that needs it in several builds one
/// `ReadRoots` instead.
pub(crate) fn read_roots(command: &Command) -> Vec<PathBuf> {
    ReadRoots::for_command(&EnvView::from_command(command))
        .roots()
        .to_vec()
}

/// Removes the running loom's directory from `PATH`. The preparer puts it
/// first so `loom ...` criteria resolve, but only the binary itself
/// (`LOOM_BIN`) is a read root: the directory it was built or installed in can
/// hold unrelated user files.
fn drop_loom_directory(environment: &mut BTreeMap<String, OsString>) {
    let directory = environment
        .get("LOOM_BIN")
        .and_then(|bin| Path::new(bin).parent().map(Path::to_path_buf));
    let (Some(directory), Some(path)) = (directory, environment.get("PATH")) else {
        return;
    };
    let kept = std::env::split_paths(path).filter(|entry| *entry != directory);
    // The entries came from one PATH, so they contain no separator.
    let path = std::env::join_paths(kept).unwrap_or_default();
    environment.insert("PATH".to_string(), path);
}

fn existing(roots: Vec<PathBuf>) -> Vec<PathBuf> {
    roots.into_iter().filter(|p| p.exists()).collect()
}

fn installation_roots(env: &EnvView) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = [
        "/usr",
        "/bin",
        "/sbin",
        "/lib",
        "/lib64",
        "/etc",
        "/System",
        "/Library",
        "/dev",
        "/opt/homebrew",
        "/private/var/db/timezone",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    if let Some(home) = &env.home {
        roots.extend([
            home.join(".rustup"),
            home.join(".bun/bin"),
            home.join(".bun/install/cache"),
            home.join(".cache/uv"),
            home.join("Library/Caches/uv"),
            home.join(".local/share/uv/python"),
        ]);
    }
    roots.extend(env.rustup_home.clone());
    if let Some(cargo) = &env.cargo_home {
        roots.extend([cargo.join("bin"), cargo.join("registry"), cargo.join("git")]);
    }
    // Expose only the running binary, not its installation directory (which
    // can contain unrelated user files). The preparer owns this environment entry.
    roots.extend(env.loom_bin.clone());
    #[cfg(target_os = "macos")]
    roots.extend(crate::os_confine::developer_tools::developer_tools());
    roots
}
