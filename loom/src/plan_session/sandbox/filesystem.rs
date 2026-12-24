//! Layer 1 write lists of a planning session: `sandbox.filesystem.denyWrite` and `allowWrite`.
//!
//! Every entry is an existing path listed at build time without following a symlink: a symlink
//! is denied by its own path like any other entry, and a kept name of the wrong kind (a symlink
//! where a directory is expected) is denied too, so nothing is ever listed through a link. No
//! entry lies beneath another: bubblewrap refuses a deny mount inside a read-only bind
//! (`architecture/execution-containment.md`).

use std::ffi::OsString;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use super::{Build, Target};
use crate::fs::docs_root::DocsRoot;
use crate::fs::locking::plan_lock_dir;
use crate::fs::safe_fs::safe_open_dirfd;
use crate::fs::safe_read::{is_not_found, list_dir_no_follow, EntryKind};
use crate::planning::kinds::is_feature_name;
use crate::planning::paths::{symlink_component, LockReason};
use crate::sandbox::control_surfaces::ensure_dir_below;

const LOOM: &str = "loom";
const SUMMARIES: &str = "summaries";
const PLANS: &str = "plans";
const BRIEFS: &str = "briefs";
/// A pressure session's notes file at the project root.
pub(crate) const OMISSIONS: &str = "planning-omissions.md";

/// The project tree, listed through one no-follow descriptor of its root.
pub(super) struct Tree {
    root: PathBuf,
    fd: OwnedFd,
    docs: DocsRoot,
}

impl Tree {
    pub(super) fn open(root: &Path, docs: DocsRoot) -> Result<Tree> {
        let fd = safe_open_dirfd(root)
            .with_context(|| format!("cannot open the project root {}", root.display()))?;
        Ok(Tree {
            root: root.to_path_buf(),
            fd,
            docs,
        })
    }

    /// The docs root this tree was opened for.
    pub(super) fn docs(&self) -> &DocsRoot {
        &self.docs
    }

    /// The entries of the repo-relative directory `dir`; an absent directory has none.
    fn entries(&self, dir: &Path) -> Result<Vec<(OsString, EntryKind)>> {
        match list_dir_no_follow(&self.fd, dir) {
            Ok(entries) => Ok(entries),
            Err(error) if is_not_found(&error) => Ok(Vec::new()),
            Err(error) => Err(error.context(format!("cannot list {}", dir.display()))),
        }
    }

    /// Push `dir/<e>` onto `deny` for every entry of `dir` except the names in `keep` that have
    /// the kind beside them; return the kept names present.
    fn confine(
        &self,
        dir: &Path,
        keep: &[(&str, EntryKind)],
        deny: &mut Vec<PathBuf>,
    ) -> Result<Vec<String>> {
        let mut kept = Vec::new();
        for (name, kind) in self.entries(dir)? {
            let wanted = name.to_str().filter(|name| keep.contains(&(*name, kind)));
            match wanted {
                Some(name) => kept.push(name.to_owned()),
                None => deny.push(dir.join(name)),
            }
        }
        Ok(kept)
    }

    /// The entries of `dir` when it is a directory reached without a symlink, else none.
    pub(super) fn real_dir_entries(&self, dir: &Path) -> Result<Vec<(OsString, EntryKind)>> {
        if symlink_component(&self.root, dir)?.is_some() {
            return Ok(Vec::new());
        }
        let real = std::fs::symlink_metadata(self.root.join(dir)).is_ok_and(|meta| meta.is_dir());
        if real {
            self.entries(dir)
        } else {
            Ok(Vec::new())
        }
    }

    /// Snapshot the standalone home and existing direct feature directories, without links.
    pub(super) fn plan_homes(&self) -> Result<Vec<PathBuf>> {
        let plans = self.docs.plans();
        let mut homes = vec![plans.clone()];
        for (name, kind) in self.real_dir_entries(&plans)? {
            if kind == EntryKind::Directory && name.to_str().is_some_and(is_feature_name) {
                homes.push(plans.join(name));
            }
        }
        homes.sort();
        Ok(homes)
    }
}

/// `(denyWrite, allowWrite)` of the session, absolute and sorted.
pub(super) fn write_lists(build: &Build<'_>) -> Result<(Vec<String>, Vec<String>)> {
    let deny = match &build.target {
        Target::Authoring => authoring(build)?,
        Target::Summary => summary(&build.tree)?,
        Target::FindingsSort => findings_sort(&build.tree)?,
        Target::Pressure { plan, bundle } => pressure(&build.tree, plan, bundle)?,
    };
    let allow = allow_write(build)?;
    let root = build.inputs.project_root;
    let deny = collapse(deny)
        .iter()
        .map(|rel| text(&root.join(rel)))
        .collect::<Result<Vec<String>>>()?;
    Ok((
        sorted(deny),
        sorted(text_all(allow.iter().map(PathBuf::as_path))?),
    ))
}

/// The session's own directory alone (a pressure session's `done/`, a findings sort's result
/// directory), else the runtime grants. A solo authoring session also takes the plan lock
/// directory, which `loom plan findings set` and `add` lock the ledger in.
fn allow_write(build: &Build<'_>) -> Result<Vec<PathBuf>> {
    if let Some(own) = &build.own {
        return Ok(vec![own.clone()]);
    }
    let rt = build.inputs.runtime;
    let mut allow = vec![
        rt.drafts.clone(),
        rt.claims.clone(),
        rt.summaries_lock.clone(),
    ];
    // A lock directory that cannot be created must not stop the chat from starting: without
    // the grant, `loom plan findings set|add` fail with their own lock error instead.
    if matches!(build.target, Target::Authoring) && !build.hosted {
        allow.extend(plan_lock_dir().ok());
    }
    Ok(allow)
}

/// Create the denied directory `rel` and its missing parents. The OS sandbox holds an absent
/// one with a mount point it makes on the host: a file where the project needs a directory, a
/// read-only directory at the first missing parent, or a failed command below another deny. A
/// failure is logged and the session starts. Without the OS sandbox nothing is created.
pub(super) fn ensure_denied(build: &Build<'_>, rel: &Path) {
    if !build.inputs.sandbox {
        return;
    }
    if let Err(error) = ensure_dir_below(build.inputs.project_root, rel) {
        tracing::warn!(error = %format!("{error:#}"), "could not create a directory that the session is denied");
    }
}

/// Every top-level entry but the docs root, then the existing locked set collapsed to
/// directories. A hosted session denies the docs root too, created first when absent; the file
/// tools are outside the OS sandbox, so the guard alone decides their document writes.
fn authoring(build: &Build<'_>) -> Result<Vec<PathBuf>> {
    let mut deny = Vec::new();
    let docs = build.tree.docs();
    build.tree.confine(
        Path::new(""),
        &[(docs.name(), EntryKind::Directory)],
        &mut deny,
    )?;
    if build.hosted {
        ensure_denied(build, docs.path());
        deny.push(docs.path().to_path_buf());
    }
    deny.extend(build.locked.locked_paths());
    deny.extend(locked_bundles(build)?.into_iter().map(|(dir, _)| dir));
    Ok(deny)
}

/// Every top-level entry: a sort writes nothing in the project.
fn findings_sort(tree: &Tree) -> Result<Vec<PathBuf>> {
    let mut deny = Vec::new();
    tree.confine(Path::new(""), &[], &mut deny)?;
    Ok(deny)
}

/// Every entry but the path down to `<docs>/loom/summaries`.
fn summary(tree: &Tree) -> Result<Vec<PathBuf>> {
    let mut deny = Vec::new();
    let dir = EntryKind::Directory;
    let docs = tree.docs();
    if !tree
        .confine(Path::new(""), &[(docs.name(), dir)], &mut deny)?
        .is_empty()
        && !tree
            .confine(docs.path(), &[(LOOM, dir)], &mut deny)?
            .is_empty()
    {
        let loom = docs.path().join(LOOM);
        tree.confine(&loom, &[(SUMMARIES, dir)], &mut deny)?;
    }
    Ok(deny)
}

/// Every entry but `planning-omissions.md` and the path down to the plan and its bundle.
fn pressure(tree: &Tree, plan: &Path, bundle: &Path) -> Result<Vec<PathBuf>> {
    let (dir, file) = (EntryKind::Directory, EntryKind::File);
    let plan_name = utf8_name(plan)?;
    let slug = utf8_name(bundle)?;
    let docs = tree.docs();
    let plans = docs.plans();
    let home = plan.parent().context("pressure plan has no home")?;
    let mut deny = Vec::new();
    let top = tree.confine(
        Path::new(""),
        &[(docs.name(), dir), (OMISSIONS, file)],
        &mut deny,
    )?;
    if !top.iter().any(|name| name == docs.name())
        || tree
            .confine(docs.path(), &[(PLANS, dir)], &mut deny)?
            .is_empty()
    {
        return Ok(deny);
    }
    if home != plans {
        let feature = utf8_name(home)?;
        if tree
            .confine(&plans, &[(feature, dir)], &mut deny)?
            .is_empty()
        {
            return Ok(deny);
        }
    }
    let kept = tree.confine(home, &[(plan_name, file), (BRIEFS, dir)], &mut deny)?;
    if kept.iter().any(|name| name == BRIEFS) {
        tree.confine(&home.join(BRIEFS), &[(slug, dir)], &mut deny)?;
    }
    Ok(deny)
}

/// The existing real bundle directories of locked plans, `<home>/briefs/<dir>`, each with
/// the locked plan's slug. A bundle directory is locked when the locked set locks the
/// directory path itself, which it does by the bundle prefix of a locked plan.
pub(super) fn locked_bundles(build: &Build<'_>) -> Result<Vec<(PathBuf, String)>> {
    let mut bundles = Vec::new();
    for home in build.tree.plan_homes()? {
        let briefs = home.join(BRIEFS);
        for (name, kind) in build.tree.real_dir_entries(&briefs)? {
            if kind != EntryKind::Directory {
                continue;
            }
            let rel = briefs.join(name);
            if let Some(LockReason::BriefOfLockedPlan { slug }) = build.locked.lock_reason(&rel) {
                bundles.push((rel, slug));
            }
        }
    }
    Ok(bundles)
}

/// Sort `paths` and drop every path that has a kept path as an ancestor (or equals one).
fn collapse(mut paths: Vec<PathBuf>) -> Vec<PathBuf> {
    paths.sort();
    let mut kept: Vec<PathBuf> = Vec::new();
    for path in paths {
        if !kept.iter().any(|outer| path.starts_with(outer)) {
            kept.push(path);
        }
    }
    kept
}

fn utf8_name(path: &Path) -> Result<&str> {
    match path.file_name().and_then(|name| name.to_str()) {
        Some(name) => Ok(name),
        None => bail!("{} has no UTF-8 file name", path.display()),
    }
}

/// The settings text of `path`; a path JSON cannot carry exactly is refused, never mangled.
pub(super) fn text(path: &Path) -> Result<String> {
    match path.to_str() {
        Some(text) => Ok(text.to_owned()),
        None => bail!(
            "the planning sandbox cannot name {} in its settings: the path is not valid UTF-8; \
             rename it to a UTF-8 name",
            path.display()
        ),
    }
}

fn text_all<'p>(paths: impl IntoIterator<Item = &'p Path>) -> Result<Vec<String>> {
    paths.into_iter().map(text).collect()
}

fn sorted(mut list: Vec<String>) -> Vec<String> {
    list.sort();
    list
}
