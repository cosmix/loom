//! Creates the directories a plan's `allow_write` grants name, before the
//! session that needs them starts: the session sandbox skips a write path that
//! does not exist, and nothing inside the session can add it afterwards.

use nix::errno::Errno;
use nix::unistd::{access, AccessFlags};
use std::path::{Path, PathBuf};

use super::config::{detect_path_escape, MergedSandboxConfig, PathEscapeAttempt};
use super::control_surfaces::ControlSurfaces;
use super::grant_paths::{is_inside_cwd, resolve_grant_path, resolve_through_symlinks};

/// Names without an extension that tools use for a file. [`reads_as_file`] itself
/// recognises `id_*`, and names ending in `history`, `token` and the like.
const EXTENSIONLESS_FILES: [&str; 27] = [
    ".Xauthority",
    ".bash_login",
    ".bash_logout",
    ".bash_profile",
    ".env",
    ".git-credentials",
    ".gitattributes",
    ".gitconfig",
    ".gitignore",
    ".global-cache",
    ".htpasswd",
    ".package-cache",
    ".package-cache-mutate",
    ".pgpass",
    ".profile",
    ".tool-versions",
    ".zlogin",
    ".zlogout",
    ".zprofile",
    ".zshenv",
    "authorized_keys",
    "config",
    "credentials",
    "history",
    "known_hosts",
    "lock",
    "token",
];

const FILE_SUFFIXES: [&str; 4] = ["_history", "-history", "_token", "-token"];

/// The hidden names tools are known to use for a directory in the home. Any other
/// may be a file (`~/.lesshst`), so its grant has to say it is a directory.
const HOME_DIRECTORIES: [&str; 73] = [
    ".android",
    ".ansible",
    ".asdf",
    ".aspnet",
    ".bun",
    ".bundle",
    ".cabal",
    ".cache",
    ".cargo",
    ".ccache",
    ".cocoapods",
    ".composer",
    ".conan",
    ".conan2",
    ".conda",
    ".config",
    ".cpan",
    ".cpanm",
    ".dart-tool",
    ".deno",
    ".docker",
    ".dotnet",
    ".elan",
    ".electron",
    ".elm",
    ".expo",
    ".foundry",
    ".gem",
    ".ghcup",
    ".gradle",
    ".hex",
    ".ipython",
    ".ivy2",
    ".jbang",
    ".jdks",
    ".julia",
    ".jupyter",
    ".keras",
    ".konan",
    ".kube",
    ".lein",
    ".local",
    ".m2",
    ".matplotlib",
    ".minikube",
    ".mix",
    ".node-gyp",
    ".npm",
    ".npm-global",
    ".nuget",
    ".nvm",
    ".ollama",
    ".opam",
    ".pnpm-store",
    ".pub-cache",
    ".pyenv",
    ".rbenv",
    ".rustup",
    ".rvm",
    ".sbt",
    ".sdkman",
    ".spack",
    ".stack",
    ".swiftpm",
    ".terminfo",
    ".torch",
    ".unison",
    ".virtualenvs",
    ".volta",
    ".vscode",
    ".wasmer",
    ".wasmtime",
    ".yarn",
];

/// Where a stage's session runs, for judging the paths its grants name.
pub(crate) struct GrantSite<'a> {
    /// The session's working directory, writable without a grant.
    pub cwd: &'a Path,
    /// The project's state directory.
    pub work_dir: &'a Path,
    /// The operator's home directory, for `~/` entries.
    pub home: Option<&'a Path>,
}

/// The directories `config`'s `allow_write` entries name that are absent on
/// this host and that loom may create, in input order, deduped.
///
/// `X/` and `X/**` name the directory X; a plain entry names one unless it
/// [reads as a file](reads_as_file) or [may be one](is_unfamiliar_dotname). Left out: relative entries and those inside
/// `site.cwd`, other globs, entries with a `..` component or an unset variable,
/// and control surfaces, which every session is denied anyway.
pub(crate) fn absent_grant_dirs(
    config: &MergedSandboxConfig,
    site: &GrantSite<'_>,
) -> Vec<PathBuf> {
    let surfaces = ControlSurfaces::new(site.work_dir, None, &[], site.home);
    let mut dirs = Vec::new();
    for entry in config.filesystem.allow_write.iter().map(|e| e.trim()) {
        let named = named_directory(entry, site.home).filter(|dir| !is_inside_cwd(dir, site.cwd));
        let Some(path) = named.and_then(|dir| grantable_dir(dir, site.home, &surfaces)) else {
            continue;
        };
        if !path.exists() && !dirs.contains(&path) {
            dirs.push(path);
        }
    }
    dirs
}

/// Whether a spawn creates the absent directory that the `allow_write` entry
/// `entry` names, so a plan may name it before it exists. False for whatever
/// [`absent_grant_dirs`] leaves out, and where the operator may not create it.
pub(crate) fn spawn_creates_grant(entry: &str, home: Option<&Path>) -> bool {
    // Any state root is a control surface by its `.loom` component.
    let surfaces = ControlSurfaces::new(Path::new(".loom/work"), None, &[], home);
    named_directory(entry.trim(), home)
        .and_then(|dir| grantable_dir(dir, home, &surfaces))
        .is_some_and(|path| may_create(&path))
}

/// `dir` as an absolute path, unless it is or leads into a control surface.
fn grantable_dir(dir: &str, home: Option<&Path>, surfaces: &ControlSurfaces) -> Option<PathBuf> {
    resolve_grant_path(dir, home).filter(|path| leads_to_no_control(path, surfaces))
}

/// Whether neither `path` nor its target, which a link may move, is a control
/// surface.
fn leads_to_no_control(path: &Path, surfaces: &ControlSurfaces) -> bool {
    let is_control = |path: &Path| surfaces.names(&format!("Edit({})", path.display()));
    !is_control(path) && resolve_through_symlinks(path).is_some_and(|target| !is_control(&target))
}

/// Whether the nearest existing part of `path` is a directory this user may
/// write. Only a permission refusal counts: a sandbox that shows the host
/// read-only says nothing about the daemon, which creates the directory.
fn may_create(path: &Path) -> bool {
    let existing = path.ancestors().find(|p| p.symlink_metadata().is_ok());
    let writable = AccessFlags::W_OK | AccessFlags::X_OK;
    existing.is_some_and(|dir| dir.is_dir() && access(dir, writable) != Err(Errno::EACCES))
}

/// Create each of `dirs` with its parents, under the operator's umask. The target
/// is judged again right before: a link may have been put on the way since
/// [`absent_grant_dirs`] listed it. A dangling symlink on the way is an error,
/// never followed. A failure is a warning: the session starts without that grant.
pub(crate) fn create_grant_dirs(dirs: &[PathBuf], site: &GrantSite<'_>, stage_id: &str) {
    let surfaces = ControlSurfaces::new(site.work_dir, None, &[], site.home);
    for dir in dirs {
        if !leads_to_no_control(dir, &surfaces) {
            tracing::warn!(
                stage_id = %stage_id,
                path = %dir.display(),
                "a directory that sandbox.filesystem.allow_write names leads into a control \
                 surface; loom does not create it"
            );
            continue;
        }
        match std::fs::create_dir_all(dir) {
            Ok(()) => tracing::info!(
                stage_id = %stage_id,
                path = %dir.display(),
                "created a directory that sandbox.filesystem.allow_write names"
            ),
            Err(error) => tracing::warn!(
                stage_id = %stage_id,
                path = %dir.display(),
                %error,
                "could not create a directory that sandbox.filesystem.allow_write names; \
                 the stage's session cannot write there"
            ),
        }
    }
}

/// The part of `entry` that names a directory, or `None` when it names a file,
/// may name one, or is refused by settings emission. A `$` left after expansion
/// is an unset variable.
fn named_directory<'a>(entry: &'a str, home: Option<&Path>) -> Option<&'a str> {
    if entry.contains('$') || detect_path_escape(entry) != PathEscapeAttempt::Safe {
        return None;
    }
    if let Some(dir) = entry.strip_suffix("/**") {
        return Some(dir);
    }
    let is_dir = entry.ends_with('/')
        || !(reads_as_file(Path::new(entry)) || is_unfamiliar_dotname(entry, home));
    is_dir.then_some(entry)
}

/// Whether `entry` is a hidden name directly in `home` that is none of
/// [`HOME_DIRECTORIES`].
fn is_unfamiliar_dotname(entry: &str, home: Option<&Path>) -> bool {
    let path = resolve_grant_path(entry, home);
    path.filter(|path| path.parent() == home)
        .and_then(|path| Some(path.file_name()?.to_str()?.to_owned()))
        .is_some_and(|name| name.starts_with('.') && !HOME_DIRECTORIES.contains(&name.as_str()))
}

/// Whether the last component of `path` looks like a file's name: one of
/// [`EXTENSIONLESS_FILES`], a history, a token, an SSH key (`id_*`), a hidden
/// `...rc` or `...info` (`.viminfo`, not the directory `.terminfo`), or any
/// extension that is not a version number (`python3.12` is a directory).
fn reads_as_file(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let versioned = |ext: &str| ext.chars().all(|c| c.is_ascii_digit());
    let hidden = |suffix: &str| name.starts_with('.') && name.ends_with(suffix);
    EXTENSIONLESS_FILES.contains(&name)
        || FILE_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
        || name.starts_with("id_")
        || hidden("rc")
        || (hidden("info") && name != ".terminfo")
        || path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| !versioned(ext))
}

#[cfg(test)]
#[path = "tests_grant_create.rs"]
mod tests;
