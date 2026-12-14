//! The files a confirmed kickoff's grant created, and their deletion.
//!
//! Every path derives from the draft's stored target, and only once that target is exactly
//! what [`kickoff_target`] makes of its own size and name. The draft file lives in the runtime
//! directory, where anyone with access can edit it, so the check is byte for byte and never
//! widened. Every filesystem access is anchored at a no-follow descriptor of the project root
//! through `safe_fs`: a symlinked directory on the way is refused, a symlink at a removed name is
//! unlinked as a link, and neither is followed.

use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use nix::errno::Errno;
use nix::fcntl::AtFlags;
use nix::sys::stat::fstatat;

use super::store::locked_spellings;
use crate::fs::docs_root::{docs_root_for, DocsRoot};
use crate::fs::safe_fs::{
    open_safely, safe_open_dirfd, safe_remove_empty_dir_in_workdir, safe_remove_in_workdir,
    safe_remove_tree_in_workdir,
};
use crate::fs::safe_read::is_not_found;
use crate::git::runner::run_git;
use crate::plan_session::scope::{kickoff_target, KickoffGrant, KickoffSize};
use crate::planning::kinds::is_feature_name;

const PLAN_SUFFIX: &str = ".md";
const FEATURE_SUFFIX: &str = "/index.md";

/// The files a confirmed kickoff's grant created that exist now, document first, and whether
/// HEAD holds any of them.
pub(in crate::plan_server::chat) struct Written {
    /// The grant the target names, as a kickoff session holds it.
    pub grant: KickoffGrant,
    pub paths: Vec<String>,
    pub committed: bool,
}

/// A stored target that passed [`grant_of`]: the grant's document and, for a plan, its bundle.
struct Grant {
    size: KickoffSize,
    name: String,
    document: PathBuf,
    bundle: Option<PathBuf>,
    /// `<root>/product/<name>`, the directory a feature grant creates.
    feature_dir: PathBuf,
}

/// Derive the grant's files from `target` (the draft's stored confirmed document) and report
/// those that exist. Err when `target` is not exactly a kickoff target.
pub(in crate::plan_server::chat) fn written(root: &Path, target: &str) -> Result<Written, String> {
    let grant = grant_of(target, &docs_root_of(root)?)?;
    let dirfd = open_root(root)?;
    let paths = existing(&dirfd, &grant)?;
    let committed = committed_of(root, &paths)?.is_some();
    let granted = KickoffGrant {
        size: grant.size,
        name: grant.name,
    };
    Ok(Written {
        grant: granted,
        paths,
        committed,
    })
}

/// Delete exactly the grant's files of `target`; returns the removed paths.
pub(in crate::plan_server::chat) fn remove_written(
    root: &Path,
    target: &str,
) -> Result<Vec<String>, String> {
    let grant = grant_of(target, &docs_root_of(root)?)?;
    let dirfd = open_root(root)?;
    refuse_locked(&dirfd, &grant)?;
    // Every path is looked up before anything goes, so a symlinked directory refuses the whole
    // delete instead of stopping it halfway.
    let found = existing(&dirfd, &grant)?;
    refuse_committed(root, &found)?;
    let feature_dir_present =
        grant.size == KickoffSize::Feature && present(&dirfd, &grant.feature_dir)?;
    let fd = dirfd.as_raw_fd();
    let mut removed = Vec::new();
    if found.contains(&display(&grant.document)) {
        safe_remove_in_workdir(fd, &grant.document).map_err(|e| refusal(&grant.document, e))?;
        removed.push(display(&grant.document));
    }
    if let Some(bundle) = grant
        .bundle
        .as_ref()
        .filter(|b| found.contains(&display(b)))
    {
        remove_bundle(&dirfd, &grant, bundle, !removed.is_empty())?;
        removed.push(display(bundle));
    }
    if feature_dir_present {
        let dir = grant.feature_dir.clone();
        let gone = safe_remove_empty_dir_in_workdir(fd, &dir).map_err(|e| refusal(&dir, e))?;
        if gone {
            removed.push(display(&dir));
        }
    }
    Ok(removed)
}

/// Refuse when HEAD holds any of the grant's existing paths, the document or the bundle:
/// "Delete for good" never unlinks committed work, nor work git cannot vouch for.
fn refuse_committed(root: &Path, found: &[String]) -> Result<(), String> {
    match committed_of(root, found)? {
        Some(path) => Err(format!("{path} is committed; it cannot be deleted here.")),
        None => Ok(()),
    }
}

/// The first of `paths` HEAD holds. Err when git cannot tell for one of them.
fn committed_of<'a>(root: &Path, paths: &'a [String]) -> Result<Option<&'a String>, String> {
    for path in paths {
        match held_by_head(root, Path::new(path)) {
            Ok(true) => return Ok(Some(path)),
            Ok(false) => {}
            Err(error) => {
                tracing::warn!("cannot tell whether {path} is committed: {error:#}");
                return Err(format!(
                    "Cannot tell whether {path} is committed; it cannot be deleted here."
                ));
            }
        }
    }
    Ok(None)
}

/// Remove the plan's bundle. A `loom run` that renamed the document between the lookup and its
/// unlink makes that unlink a no-op (ENOENT reads as removed), so the locked spellings are looked
/// up again first: the bundle of an executing plan stays.
fn remove_bundle(
    dirfd: &OwnedFd,
    grant: &Grant,
    bundle: &Path,
    document_gone: bool,
) -> Result<(), String> {
    // A locked spelling means the document moved, not that it was deleted: the plain refusal.
    refuse_locked(dirfd, grant)?;
    safe_remove_tree_in_workdir(dirfd.as_raw_fd(), bundle).map_err(|error| {
        let refused = refusal(bundle, error);
        match document_gone {
            true => format!(
                "{refused}; {} is already deleted.",
                grant.document.display()
            ),
            false => refused,
        }
    })
}

/// Refuse when a locked spelling of the grant's document exists: the plan went into execution.
fn refuse_locked(dirfd: &OwnedFd, grant: &Grant) -> Result<(), String> {
    match locked_spelling(dirfd, grant)? {
        Some(locked) => Err(format!(
            "{} has gone into execution; it cannot be deleted here.",
            locked.display()
        )),
        None => Ok(()),
    }
}

/// The size `target` names, once it passed the same check as [`written`]. Err when `target` is
/// not exactly a kickoff target.
pub(in crate::plan_server::chat) fn target_size(
    target: &str,
    root: &DocsRoot,
) -> Result<KickoffSize, String> {
    grant_of(target, root).map(|grant| grant.size)
}

fn docs_root_of(root: &Path) -> Result<DocsRoot, String> {
    docs_root_for(root).map_err(|error| format!("{error:#}"))
}

/// The grant `target` names, when `target` is byte for byte `kickoff_target(size, name)`'s
/// document for a size and a name `is_feature_name` accepts.
fn grant_of(target: &str, root: &DocsRoot) -> Result<Grant, String> {
    let plan_prefix = format!("{}/PLAN-", root.plans().display());
    let feature_prefix = root.product().display().to_string() + "/";
    let parsed = if let Some(rest) = target.strip_prefix(&plan_prefix) {
        rest.strip_suffix(PLAN_SUFFIX)
            .map(|name| (KickoffSize::Plan, name))
    } else if let Some(rest) = target.strip_prefix(&feature_prefix) {
        rest.strip_suffix(FEATURE_SUFFIX)
            .map(|name| (KickoffSize::Feature, name))
    } else {
        None
    };
    let refused = || format!("{target} is not a kickoff target; nothing was deleted.");
    let (size, name) = parsed
        .filter(|(_, name)| is_feature_name(name))
        .ok_or_else(refused)?;
    let armed = kickoff_target(size, name, root);
    if armed.document.as_os_str().as_bytes() != target.as_bytes() {
        return Err(refused());
    }
    Ok(Grant {
        size,
        name: name.to_owned(),
        document: armed.document,
        bundle: armed.bundle,
        feature_dir: root.product().join(name),
    })
}

fn open_root(root: &Path) -> Result<OwnedFd, String> {
    safe_open_dirfd(root).map_err(|error| format!("Cannot open the project: {error:#}"))
}

/// The grant's paths that exist, document first, then the bundle directory.
fn existing(dirfd: &OwnedFd, grant: &Grant) -> Result<Vec<String>, String> {
    let candidates = std::iter::once(&grant.document).chain(grant.bundle.as_ref());
    let mut found = Vec::new();
    for path in candidates {
        if present(dirfd, path)? {
            found.push(display(path));
        }
    }
    Ok(found)
}

/// The first locked spelling of the grant's document that exists (see [`locked_spellings`]).
fn locked_spelling(dirfd: &OwnedFd, grant: &Grant) -> Result<Option<PathBuf>, String> {
    for spelling in locked_spellings(&grant.document) {
        if present(dirfd, &spelling)? {
            return Ok(Some(spelling));
        }
    }
    Ok(None)
}

/// Whether `relpath` names an entry under `dirfd`, a symlink counting as itself. Its parent is
/// opened refusing a symlink at every component; an absent parent reads as absent.
fn present(dirfd: &OwnedFd, relpath: &Path) -> Result<bool, String> {
    let (Some(parent), Some(name)) = (relpath.parent(), relpath.file_name()) else {
        return Err(format!("{} names no entry", relpath.display()));
    };
    let flags = libc::O_DIRECTORY | libc::O_RDONLY | libc::O_NONBLOCK;
    let parent_fd = match open_safely(dirfd.as_raw_fd(), parent, flags, 0) {
        Ok(fd) => fd,
        Err(error) if is_not_found(&error) => return Ok(false),
        Err(error) => return Err(refusal(relpath, error)),
    };
    match fstatat(&parent_fd, name, AtFlags::AT_SYMLINK_NOFOLLOW) {
        Ok(_) => Ok(true),
        Err(Errno::ENOENT) => Ok(false),
        Err(error) => Err(refusal(relpath, error.into())),
    }
}

/// Whether HEAD holds `path`, relative to the repository root `root`. A root with no repository
/// entry at or above it (see [`names_a_repository`]) is in no repository and an unborn HEAD holds
/// nothing: both answer `false`. A git that cannot run or cannot read the repository is an error,
/// which a caller guarding committed work refuses on. The tree entry is resolved without reading
/// the blob, so a pruned object still reads as held.
pub(in crate::plan_server) fn held_by_head(root: &Path, path: &Path) -> anyhow::Result<bool> {
    if !root
        .ancestors()
        .any(|dir| names_a_repository(&dir.join(".git")))
    {
        return Ok(false);
    }
    let spec = format!("HEAD:./{}", path.display());
    let output = run_git(&["rev-parse", "--verify", "--quiet", &spec], root)?;
    match output.status.code() {
        Some(0) => Ok(true),
        // `--verify --quiet` exits 1, silently, for a name that does not resolve: no such entry
        // in HEAD's tree, or no HEAD yet. A fatal error exits 128.
        Some(1) => Ok(false),
        _ => anyhow::bail!(
            "git cannot read HEAD in {}: {}",
            root.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ),
    }
}

/// Whether the `.git` entry `dot_git` might be a repository, so git has to be asked. Git's own
/// discovery also wants `objects/`, `refs/` and a valid `HEAD`; this test is deliberately looser,
/// so anything git might open is handed to git. A mismatch either ends in an error, which refuses,
/// or leaves git to answer from the repository it actually finds. Only an absent entry, or a
/// `.git` directory with no `HEAD` (another program's empty `/tmp/.git` above a scratch root, which
/// git walks past), is ruled out without asking git. A stat that fails for any reason other than
/// absence counts as a repository: git decides.
pub(super) fn names_a_repository(dot_git: &Path) -> bool {
    match dot_git.symlink_metadata() {
        // A gitfile or a link: git resolves it. `<file>/HEAD` is never statted.
        Ok(meta) if !meta.is_dir() => true,
        Ok(_) => present_unless_absent(&dot_git.join("HEAD")),
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

/// Whether `path` exists, an error other than its absence counting as present.
fn present_unless_absent(path: &Path) -> bool {
    match path.symlink_metadata() {
        Ok(_) => true,
        Err(error) => error.kind() != std::io::ErrorKind::NotFound,
    }
}

fn refusal(path: &Path, error: anyhow::Error) -> String {
    format!("Cannot delete {}: {error:#}", path.display())
}

/// A path built from validated ASCII components, as the repository-relative string it is.
fn display(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}
