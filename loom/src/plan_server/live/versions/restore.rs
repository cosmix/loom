//! Restore an owned snapshot or revert one passage from a comparison.

use std::fmt;
use std::ops::Range;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::{BlockRef, Side, VersionId, VersionKind, Versions};
use crate::fs::safe_fs::safe_create_dir_all;
use crate::fs::safe_read::{is_not_found, read_to_string_bounded, OverLimit};
use crate::fs::safe_replace::restore_no_follow;
use crate::plan_server::files::doc::{self, MAX_EDIT_BYTES};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::live::author::Author;
use crate::plan_server::live::docs::{disk_io, AuthorSpan, LiveDocs};
use crate::plan_server::live::text::position::{map_range, MappedRange};
use crate::planning::paths::{check_relpath_syntax, symlink_component};
use crate::planning::project::Project;
use crate::planning::trace::settle;

#[derive(Debug)]
pub(super) enum RestoreRefusal {
    BadPath(String),
    NoVersion,
    NoBlock,
    Locked(String),
    PassageChanged,
    DocumentChanged,
    TooLarge,
    InvalidPlan,
}

impl fmt::Display for RestoreRefusal {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadPath(reason) => out.write_str(reason),
            Self::NoVersion => out.write_str("No such version."),
            Self::NoBlock => out.write_str("No such block."),
            Self::Locked(reason) if reason.is_empty() => out.write_str("This document is locked."),
            Self::Locked(reason) => write!(out, "This document is locked. {reason}"),
            Self::PassageChanged => out.write_str("This passage changed since the comparison."),
            Self::DocumentChanged => out.write_str("This document changed during the restore."),
            Self::TooLarge => out.write_str("This document is over 1 MiB."),
            Self::InvalidPlan => out.write_str("This plan has validation errors."),
        }
    }
}

impl std::error::Error for RestoreRefusal {}

struct Current {
    disk_exists: bool,
    live: bool,
    text: String,
}

struct Replacement {
    range: Range<usize>,
    text: String,
}

impl Versions {
    pub fn restore(
        &self,
        docs: &LiveDocs,
        by: &PersonId,
        path: &Path,
        from: VersionId,
        block: Option<BlockRef>,
    ) -> Result<VersionId> {
        self.restore_validated(docs, by, path, from, block.map(|b| (b, None)), |_| Ok(()))
    }

    pub(super) fn restore_validated(
        &self,
        docs: &LiveDocs,
        by: &PersonId,
        path: &Path,
        from: VersionId,
        block: Option<(BlockRef, Option<String>)>,
        validate: impl FnOnce(&str) -> Result<()>,
    ) -> Result<VersionId> {
        let root = docs.disk_root();
        let rel = restore_path(root, path)?;
        self.check_restore_ids(path, &from, block.as_ref().map(|(b, _)| b))?;
        let kind = VersionKind::Restore {
            by: by.clone(),
            from: from.clone(),
            block: block.as_ref().map(|(block, _)| block.before.clone()),
        };
        let author = Author::Person(by.clone());
        docs.with_disk_lock(path, || {
            let project = Project::load(root)?;
            check_unlocked(&project, &rel)?;
            let scope = if project.tree.get(&rel).is_some() {
                super::scope_of(&project, path)
            } else {
                self.resolve_scope(path, &rel, true)?
            }
            .ok_or(RestoreRefusal::NoVersion)?;
            super::git::ref_for(root, &scope)?;
            let current = Current::read(docs, path, &rel)?;
            let edit = self.restore_edit(path, &from, block, &current.text)?;
            let mut restored = current.text.clone();
            restored.replace_range(edit.range.clone(), &edit.text);
            check_size(&restored)?;
            validate(&restored)?;
            if current.disk_exists && restored == current.text {
                return self
                    .latest(path)?
                    .context("no latest version for unchanged restore");
            }
            apply_restore(docs, path, &rel, &current, edit, &restored, &author)?;
            let spans = restored_spans(docs, path, &restored, author);
            if let Some(id) = self.make_from(path, kind, restored.into(), spans)? {
                return Ok(id);
            }
            self.latest(path)?
                .context("restore did not produce a version")
        })
    }

    fn check_restore_ids(
        &self,
        path: &Path,
        from: &VersionId,
        block: Option<&BlockRef>,
    ) -> Result<()> {
        if !self.owns(path, from)? {
            return Err(RestoreRefusal::NoVersion.into());
        }
        if let Some(Side::Version(to)) = block.map(|block| &block.to) {
            if !self.owns(path, to)? {
                return Err(RestoreRefusal::NoVersion.into());
            }
        }
        Ok(())
    }

    fn restore_edit(
        &self,
        path: &Path,
        from: &VersionId,
        block: Option<(BlockRef, Option<String>)>,
        current: &str,
    ) -> Result<Replacement> {
        let Some((block, expected)) = block else {
            let old = disk_io::normalize(&self.text_at(path, from)?);
            check_size(&old)?;
            return Ok(Replacement {
                range: 0..current.len(),
                text: keep_settled(&old, current),
            });
        };
        let expected = expected.filter(|_| block.to == Side::Current);
        let compared = self.compare(path, from, block.to)?;
        check_size(&compared.before)?;
        check_size(&compared.after)?;
        let after = passage_range(&compared, &block.before, &block.after, expected.as_deref())?;
        let text = compared
            .before
            .get(block.before)
            .ok_or(RestoreRefusal::NoBlock)?;
        let range = match map_range(&compared.after, current, after) {
            MappedRange::Kept(range) | MappedRange::Moved(range) => range,
            MappedRange::Removed => return Err(RestoreRefusal::PassageChanged.into()),
        };
        if expected
            .as_ref()
            .is_some_and(|s| current.get(range.clone()) != Some(s.as_str()))
        {
            return Err(RestoreRefusal::PassageChanged.into());
        }
        Ok(Replacement {
            range,
            text: text.to_owned(),
        })
    }
}

fn passage_range(
    compared: &super::Comparison,
    before: &Range<usize>,
    after: &Range<usize>,
    expected: Option<&str>,
) -> Result<Range<usize>> {
    Ok(compared
        .passages
        .iter()
        .find(|passage| {
            passage.before == *before
                && match expected {
                    Some(text) => compared.after.get(passage.after.clone()) == Some(text),
                    None => passage.after == *after,
                }
        })
        .ok_or(if expected.is_some() {
            RestoreRefusal::PassageChanged
        } else {
            RestoreRefusal::NoBlock
        })?
        .after
        .clone())
}

pub(super) fn check_unlocked(project: &Project, rel: &Path) -> Result<()> {
    if doc::editable(project, rel) {
        return Ok(());
    }
    let notice = doc::lock_view(project, rel).map_or_else(
        || "Only editable Markdown documents can be restored.".into(),
        |lock| lock.notice,
    );
    Err(RestoreRefusal::Locked(notice).into())
}

fn restore_path(root: &Path, path: &Path) -> Result<PathBuf> {
    let raw = path
        .to_str()
        .ok_or_else(|| RestoreRefusal::BadPath("Invalid document path.".into()))?;
    let rel =
        check_relpath_syntax(raw).map_err(|error| RestoreRefusal::BadPath(error.to_string()))?;
    if symlink_component(root, &rel)?.is_some() {
        return Err(RestoreRefusal::BadPath("A symlink is in the document path.".into()).into());
    }
    Ok(rel)
}

impl Current {
    fn read(docs: &LiveDocs, path: &Path, rel: &Path) -> Result<Self> {
        let disk = read_disk(docs.disk_root(), rel)?;
        let live = docs.write_state(path).is_some();
        let text = live
            .then(|| docs.text(path))
            .flatten()
            .or_else(|| disk.as_deref().map(disk_io::normalize))
            .unwrap_or_default();
        check_size(&text)?;
        Ok(Self {
            disk_exists: disk.is_some(),
            live,
            text,
        })
    }
}

fn read_disk(root: &Path, rel: &Path) -> Result<Option<String>> {
    match read_to_string_bounded(root, rel, MAX_EDIT_BYTES) {
        Ok(text) => Ok(Some(text)),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

fn apply_restore(
    docs: &LiveDocs,
    path: &Path,
    rel: &Path,
    current: &Current,
    edit: Replacement,
    restored: &str,
    author: &Author,
) -> Result<()> {
    if !current.disk_exists {
        let root = docs.disk_root();
        let parent = rel.parent().context("missing document parent")?;
        safe_create_dir_all(root, parent, 0o755)?;
        if read_disk(root, rel)?.is_some() {
            return Err(RestoreRefusal::DocumentChanged.into());
        }
        restore_no_follow(root, rel, restored.as_bytes(), 0o644)?;
        if !current.live {
            docs.retire_removed(path);
            return Ok(());
        }
    }

    // replace_as holds the same reservation as open. For a closed file its disk
    // write uses replace_no_follow and verifies the revision before replacement.
    let expected = current
        .text
        .get(edit.range.clone())
        .ok_or(RestoreRefusal::PassageChanged)?;
    let changed = docs
        .replace_as(path, author.clone(), edit.range, expected, &edit.text)
        .map_err(|error| match error.to_string().as_str() {
            "document changed on disk" | "removed" => RestoreRefusal::DocumentChanged.into(),
            "locked" => RestoreRefusal::Locked(String::new()).into(),
            _ => error,
        })?;
    if changed.is_none() {
        return Err(RestoreRefusal::PassageChanged.into());
    }
    Ok(())
}

fn restored_spans(docs: &LiveDocs, path: &Path, restored: &str, author: Author) -> Vec<AuthorSpan> {
    // Capture text and spans together. If typing has already moved on, version
    // the restore's result rather than pulling later edits into this version.
    if let Some(take) = docs
        .take_for_write(path)
        .filter(|take| &*take.text == restored)
    {
        return take.spans;
    }
    vec![AuthorSpan {
        len: restored.len(),
        author,
    }]
}

fn keep_settled(old: &str, current: &str) -> String {
    if old == current {
        return old.to_owned();
    }
    let body = settle::clear(old);
    let mut lines: Vec<_> = body.split_inclusive('\n').collect();
    let marks = settle::settled_marks(current);
    let mut current_lines = current.split_inclusive('\n').enumerate();
    for mark in marks {
        if let Some((_, line)) = current_lines.find(|(index, _)| *index == mark.line) {
            let at = mark.line.min(lines.len());
            lines.insert(at, line);
            // Clearing a settled mark takes one adjacent blank with it. Supply
            // that blank so the restored body's settled hash stays stable.
            if at + 1 < lines.len() {
                lines.insert(at + 1, "\n");
            }
        }
    }
    let mut restored = String::new();
    for line in lines {
        if !restored.is_empty() && !restored.ends_with('\n') {
            restored.push('\n');
        }
        restored.push_str(line);
    }
    restored
}

fn check_size(text: &str) -> Result<()> {
    if text.len() > MAX_EDIT_BYTES {
        return Err(RestoreRefusal::TooLarge.into());
    }
    Ok(())
}

pub(super) fn too_large(error: &anyhow::Error) -> bool {
    error.downcast_ref::<OverLimit>().is_some()
        || error.chain().any(|cause| {
            matches!(
                cause.to_string().as_str(),
                "too_large" | "document exceeds 1 MiB" | "document exceeds edit limit"
            )
        })
}
