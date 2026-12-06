//! Document discovery under the docs root (`doc/` unless the project says otherwise).
//!
//! The walk lists directories from a dirfd without following symlinks, because sessions can
//! write the docs root. A symlink is kept only when it resolves to a regular file inside the
//! canonical docs root and outside the summary store.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::Metadata;
use std::os::fd::OwnedFd;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::fs::docs_root::{docs_root_for, DocsRoot, DocsRootError};
use crate::fs::safe_fs::safe_open_dirfd;
use crate::fs::safe_read::{list_dir_no_follow, read_bounded, EntryKind};
use crate::planning::kinds::{classify, doc_id, is_feature_name, DocId, DocKind};
use crate::planning::slug::{resolve_plans, PlanEntry};

/// Largest document `read_doc` returns.
pub const MAX_DOC_BYTES: usize = 8 * 1024 * 1024;
/// Deepest directory level below the docs root the walk descends into.
const MAX_DEPTH: usize = 16;
/// Most directory entries the walk lists before it gives up.
const MAX_ENTRIES: usize = 20_000;

/// One file under the docs root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    /// Repo-relative path, starting with the docs root.
    pub path: PathBuf,
    /// The role inferred from the path.
    pub kind: DocKind,
    /// Stable identity of the document.
    pub id: DocId,
    /// Size in bytes (the target's, for a symlink).
    pub size: u64,
    /// True when the path is a symlink to a file inside the docs root.
    pub via_symlink: bool,
}

/// Whether the docs root could be walked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocDirState {
    /// The docs root is a real directory.
    Present,
    /// The docs root does not exist (or is not a directory).
    Missing,
    /// The docs root is a symlink and is treated as missing.
    Symlinked,
}

/// Every document under the docs root, including feature documents and standalone plans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocTree {
    /// All documents, sorted by path.
    pub docs: Vec<Document>,
    /// Plans by repository-wide slug, with winning copies, same-home strays and home conflicts.
    pub plans: BTreeMap<String, PlanEntry>,
    /// State of the docs root directory itself.
    pub doc_dir: DocDirState,
    /// The docs root this tree was walked under.
    pub docs_root: DocsRoot,
}

impl DocTree {
    /// The document at repo-relative `rel`.
    pub fn get(&self, rel: &Path) -> Option<&Document> {
        let index = self
            .docs
            .binary_search_by(|d| d.path.as_path().cmp(rel))
            .ok()?;
        self.docs.get(index)
    }

    /// The document with the stored id, such as `product/foo/index` or
    /// `product/foo/section_01`. A `plan/<slug>` id resolves to the winning copy in
    /// `plans`, whether its home is standalone or inside a feature.
    pub fn by_id(&self, id: &str) -> Option<&Document> {
        let winner = id
            .strip_prefix("plan/")
            .and_then(|slug| self.plans.get(slug))
            .and_then(|entry| self.get(&entry.path));
        winner.or_else(|| self.docs.iter().find(|d| d.id.0 == id))
    }

    /// Whether at least one document lies under the directory `rel`. Documents are sorted by
    /// path, component-wise, so the ones under `rel` follow the first path not below it.
    pub(crate) fn has_dir(&self, rel: &Path) -> bool {
        let first = self.docs.partition_point(|d| d.path.as_path() < rel);
        self.docs
            .get(first)
            .is_some_and(|d| d.path.starts_with(rel) && d.path != rel)
    }

    /// The plan with the given slug.
    pub fn plan(&self, slug: &str) -> Option<&PlanEntry> {
        self.plans.get(slug)
    }

    /// The valid feature names found in the tree: every name that some document's kind carries.
    pub fn feature_names(&self) -> BTreeSet<String> {
        self.docs
            .iter()
            .filter_map(|doc| doc.kind.feature())
            .filter(|name| is_feature_name(name))
            .map(str::to_owned)
            .collect()
    }

    /// Documents belonging to `feature`, sorted by path: its vision, sections, notes,
    /// metaplans and plans, including all plan copies.
    pub fn feature_docs<'a>(&'a self, feature: &'a str) -> impl Iterator<Item = &'a Document> + 'a {
        self.docs
            .iter()
            .filter(move |doc| doc.kind.feature() == Some(feature))
    }
}

/// Which skip rules the walk applies to the summary store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WalkScope {
    /// Skip `<root>/loom/summaries/` (discovery).
    Documents,
    /// Walk it too (the watcher); every other skip rule is unchanged.
    IncludeSummaries,
}

/// One file the walk found, with the metadata the watcher compares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WalkEntry {
    pub rel: PathBuf,
    pub size: u64,
    pub mtime_ns: i128,
    pub inode: u64,
    pub via_symlink: bool,
}

/// A file or directory name the walk skips: dot-names and editor temporaries. Request paths
/// that read outside discovery (git reads at a commit) apply it to every component.
pub(crate) fn is_editor_temporary(name: &str) -> bool {
    name.starts_with('.') || name.ends_with('~') || name.ends_with(".swp")
}

fn doc_dir_state(root: &Path, docs_root: &DocsRoot) -> DocDirState {
    match std::fs::symlink_metadata(root.join(docs_root.path())) {
        Ok(meta) if meta.file_type().is_symlink() => DocDirState::Symlinked,
        Ok(meta) if meta.is_dir() => DocDirState::Present,
        _ => DocDirState::Missing,
    }
}

/// The metadata of the canonical target of `path` when it is a regular file inside the docs
/// root and outside the summary store; the target's path with it. Both are derived from
/// `canon_root`, never canonicalized on their own: a docs root swapped for a link to the root
/// after the caller's check must not widen "inside the docs root" to the repo.
fn allowed_link_target(
    canon_root: &Path,
    docs_root: &DocsRoot,
    path: &Path,
) -> Option<(PathBuf, Metadata)> {
    let target = std::fs::canonicalize(path).ok()?;
    let meta = std::fs::symlink_metadata(&target).ok()?;
    let inside = target.starts_with(canon_root.join(docs_root.path()))
        && !target.starts_with(canon_root.join(docs_root.summaries()));
    (meta.is_file() && inside).then_some((target, meta))
}

fn entry_of(rel: PathBuf, meta: &Metadata, via_symlink: bool) -> WalkEntry {
    let mtime_ns = i128::from(meta.mtime()) * 1_000_000_000 + i128::from(meta.mtime_nsec());
    WalkEntry {
        rel,
        size: meta.len(),
        mtime_ns,
        inode: meta.ino(),
        via_symlink,
    }
}

/// The entry of a regular file or an allowed symlink; `None` when it vanished or the link is
/// not allowed.
fn file_entry(
    root: &Path,
    (canon_root, docs_root): (&Path, &DocsRoot),
    rel: PathBuf,
    kind: EntryKind,
) -> Option<WalkEntry> {
    if kind == EntryKind::Symlink {
        let (_, meta) = allowed_link_target(canon_root, docs_root, &root.join(&rel))?;
        return Some(entry_of(rel, &meta, true));
    }
    let meta = std::fs::symlink_metadata(root.join(&rel)).ok()?;
    Some(entry_of(rel, &meta, false))
}

/// The entries of `dir` at `depth`, after checking the walk's depth limit and adding the
/// entries to the running `listed` count against its entry limit.
fn list_bounded(
    fd: &OwnedFd,
    docs_root: &DocsRoot,
    dir: &Path,
    depth: usize,
    listed: &mut usize,
) -> Result<Vec<(OsString, EntryKind)>> {
    let name = docs_root.name();
    if depth > MAX_DEPTH {
        bail!(
            "{name}/ nests deeper than {MAX_DEPTH} directory levels at {}",
            dir.display()
        );
    }
    let entries = list_dir_no_follow(fd, dir)?;
    *listed += entries.len();
    if *listed > MAX_ENTRIES {
        bail!("{name}/ holds more than {MAX_ENTRIES} entries");
    }
    Ok(entries)
}

/// Walk the docs root without following symlinks. A missing or symlinked root yields no
/// entries. The caller resolves `docs_root` once and classifies the entries under it too.
pub(crate) fn walk_doc(
    root: &Path,
    docs_root: &DocsRoot,
    scope: WalkScope,
) -> Result<(DocDirState, Vec<WalkEntry>)> {
    let state = doc_dir_state(root, docs_root);
    if state != DocDirState::Present {
        return Ok((state, Vec::new()));
    }
    // The docs root is derived from the canonical root, not canonicalized on its own: one
    // swapped for a link to the root after the check above must not widen "inside the docs
    // root" to the repo.
    let canon_root = std::fs::canonicalize(root).context("cannot resolve the root")?;
    let fd = safe_open_dirfd(root)?;
    let summaries = docs_root.summaries();
    let mut found = Vec::new();
    let mut listed = 0usize;
    let mut pending = vec![(docs_root.path().to_path_buf(), 0usize)];
    while let Some((dir, depth)) = pending.pop() {
        let entries = list_bounded(&fd, docs_root, &dir, depth, &mut listed)?;
        for (entry, kind) in entries {
            let Some(entry) = entry.to_str().filter(|n| !is_editor_temporary(n)) else {
                continue;
            };
            let rel = dir.join(entry);
            match kind {
                EntryKind::Directory => {
                    if scope == WalkScope::Documents && rel == summaries {
                        continue;
                    }
                    pending.push((rel, depth + 1));
                }
                EntryKind::File | EntryKind::Symlink => {
                    found.extend(file_entry(root, (&canon_root, docs_root), rel, kind));
                }
                EntryKind::Special => {}
            }
        }
    }
    found.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok((state, found))
}

/// The docs root of `root` for a read-only walk. A root that is a symlink (or a file) has no
/// documents rather than no answer: the walk reports it as [`DocDirState::Symlinked`] or
/// [`DocDirState::Missing`], so only the writers that refuse to follow it fail.
pub(crate) fn docs_root_for_walk(root: &Path) -> Result<DocsRoot> {
    let error = match docs_root_for(root) {
        Ok(docs_root) => return Ok(docs_root),
        Err(error) => error,
    };
    let named = match error.downcast_ref::<DocsRootError>() {
        Some(DocsRootError::Unsafe { path }) => path
            .strip_prefix(root)
            .ok()
            .and_then(|rel| rel.components().next())
            .and_then(|part| part.as_os_str().to_str())
            .and_then(|name| DocsRoot::parse(name).ok()),
        _ => None,
    };
    named.ok_or(error)
}

/// Walk the docs root and classify every document.
pub fn discover(root: &Path) -> Result<DocTree> {
    discover_under(root, docs_root_for_walk(root)?)
}

/// [`discover`] under a docs root the caller already resolved, so a caller that classifies
/// paths with that root walks the same one.
pub fn discover_under(root: &Path, docs_root: DocsRoot) -> Result<DocTree> {
    let (doc_dir, entries) = walk_doc(root, &docs_root, WalkScope::Documents)?;
    let docs: Vec<Document> = entries
        .into_iter()
        .map(|e| {
            let kind = classify(&e.rel, &docs_root);
            let id = doc_id(&e.rel, &kind, &docs_root);
            Document {
                path: e.rel,
                kind,
                id,
                size: e.size,
                via_symlink: e.via_symlink,
            }
        })
        .collect();
    let plan_paths = docs
        .iter()
        .filter(|d| matches!(d.kind, DocKind::Plan { .. }))
        .map(|d| d.path.clone());
    let plans = resolve_plans(plan_paths, &docs_root);
    Ok(DocTree {
        docs,
        plans,
        doc_dir,
        docs_root,
    })
}

/// Read a document as UTF-8; see `read_doc_bytes`. Invalid UTF-8 is an error naming the path.
pub fn read_doc(root: &Path, rel: &Path) -> Result<String> {
    String::from_utf8(read_doc_bytes(root, rel)?)
        .with_context(|| format!("{} is not valid UTF-8", rel.display()))
}

/// Read a document's bytes, no-follow and bounded by [`MAX_DOC_BYTES`]. An allowed symlink
/// is re-resolved and its target opened no-follow from the canonical root, so a swap
/// between the check and the open fails the open. The docs root is resolved once per call.
pub(crate) fn read_doc_bytes(root: &Path, rel: &Path) -> Result<Vec<u8>> {
    let docs_root = docs_root_for_walk(root)?;
    if !rel.starts_with(docs_root.path())
        || rel.components().any(|c| !matches!(c, Component::Normal(_)))
    {
        bail!(
            "{} is not a path under {}/",
            rel.display(),
            docs_root.name()
        );
    }
    let meta = std::fs::symlink_metadata(root.join(rel))
        .with_context(|| format!("cannot stat {}", rel.display()))?;
    if !meta.file_type().is_symlink() {
        return read_bounded(root, rel, MAX_DOC_BYTES);
    }
    if doc_dir_state(root, &docs_root) != DocDirState::Present {
        bail!("{}/ is not a real directory", docs_root.name());
    }
    let canon_root = std::fs::canonicalize(root)?;
    let Some((target, _)) = allowed_link_target(&canon_root, &docs_root, &root.join(rel)) else {
        bail!(
            "{} is a symlink that does not resolve to a file inside {}/",
            rel.display(),
            docs_root.name()
        );
    };
    let within = target
        .strip_prefix(&canon_root)
        .context("symlink target is outside the root")?;
    read_bounded(&canon_root, within, MAX_DOC_BYTES)
}
