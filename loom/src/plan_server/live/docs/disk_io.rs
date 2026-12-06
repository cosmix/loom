use anyhow::{ensure, Context, Result};
use std::path::{Path, PathBuf};

use crate::context::source_graph::body_hash;
use crate::fs::docs_root::docs_root_for;
use crate::fs::safe_read::read_bounded;
use crate::fs::safe_replace::replace_no_follow;
use crate::plan_server::files::{doc::MAX_EDIT_BYTES, texts::TextStore};
use crate::planning::paths::{check_relpath_syntax, symlink_component};

use std::sync::{Arc, Mutex};

use super::WriteTake;
use super::{lock, Entry, LineBreak, LiveDocs, LiveEvent, WriteOutcome, WriteReason};

pub(super) fn checked_path(root: &Path, path: &Path) -> Result<PathBuf> {
    let rel = check_relpath_syntax(
        path.to_str().context("invalid document path")?,
        &docs_root_for(root)?,
    )
    .context("invalid document path")?;
    ensure!(
        symlink_component(root, &rel)?.is_none(),
        "symlink in document path"
    );
    Ok(rel)
}

pub(super) fn read_text(root: &Path, path: &Path) -> Result<(String, LineBreak)> {
    let raw = read_raw(root, path)?;
    Ok((normalize(&raw), line_break(&raw)))
}

fn read_raw(root: &Path, path: &Path) -> Result<String> {
    let rel = checked_path(root, path)?;
    let meta = std::fs::symlink_metadata(root.join(&rel)).context("stat live document")?;
    ensure!(meta.is_file(), "not a regular document");
    ensure!(meta.len() <= MAX_EDIT_BYTES as u64, "too_large");
    let bytes = read_bounded(root, &rel, MAX_EDIT_BYTES).context("read live document")?;
    String::from_utf8(bytes).context("invalid UTF-8 in document")
}

pub fn normalize(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Revision of live text, whose line breaks have already been normalized to LF.
pub(in crate::plan_server::live) fn revision(lf_text: &str) -> String {
    body_hash(lf_text.as_bytes())
}

fn line_break(text: &str) -> LineBreak {
    if !text.contains('\r') {
        return LineBreak::Lf;
    }
    if !text.contains('\n') {
        return LineBreak::Cr;
    }
    if text.replace("\r\n", "").contains(['\r', '\n']) {
        LineBreak::Lf
    } else {
        LineBreak::CrLf
    }
}

pub fn write_text(root: &Path, path: &Path, text: &str) -> Result<String> {
    write_checked(root, path, text, None, None)
}

/// The direct writer checks for a concurrent disk edit before replacing the file.
pub(super) fn write_checked(
    root: &Path,
    path: &Path,
    text: &str,
    expected: Option<&str>,
    store: Option<&TextStore>,
) -> Result<String> {
    let disk = read_raw(root, path)?;
    if let Some(hash) = expected {
        ensure!(
            revision(&normalize(&disk)) == hash,
            "document changed on disk"
        );
    }
    replace_text(root, path, text, line_break(&disk), store)
}

fn replace_text(
    root: &Path,
    path: &Path,
    text: &str,
    style: LineBreak,
    store: Option<&TextStore>,
) -> Result<String> {
    ensure!(text.len() <= MAX_EDIT_BYTES, "too_large");
    let text = normalize(text);
    let hash = revision(&text);
    let bytes = match style {
        LineBreak::Lf => text,
        LineBreak::CrLf => text.replace('\n', "\r\n"),
        LineBreak::Cr => text.replace('\n', "\r"),
    };
    ensure!(bytes.len() <= MAX_EDIT_BYTES, "too_large");
    let rel = checked_path(root, path)?;
    // A competing file replacement can still land between the revision check
    // and this rename. The no-follow replace keeps the target under the root.
    replace_no_follow(root, &rel, bytes.as_bytes()).context("write live document")?;
    if let Some(store) = store {
        store.refresh_path(root, &rel);
    }
    Ok(hash)
}

impl LiveDocs {
    /// None asks the caller to release the disk lock and merge before taking again.
    pub(in crate::plan_server::live) fn replace_taken(
        &self,
        path: &Path,
        take: &WriteTake,
    ) -> Result<Option<String>> {
        let disk = read_raw(&self.root, path)?;
        let hash = revision(&normalize(&disk));
        if hash != take.synced_hash && !self.is_written_hash(path, &hash) {
            return Ok(None);
        }
        replace_text(
            &self.root,
            path,
            &take.text,
            line_break(&disk),
            self.store.as_deref(),
        )
        .map(Some)
    }

    pub(super) fn write_file(
        &self,
        path: &Path,
        text: &str,
        expected: Option<&str>,
    ) -> Result<String> {
        let hash = write_checked(&self.root, path, text, expected, self.store.as_deref())?;
        lock(&self.written_hashes).insert(path.to_owned(), hash.clone());
        Ok(hash)
    }

    pub(super) fn write_direct(
        &self,
        path: &Path,
        entry: &Arc<Mutex<Entry>>,
        reason: WriteReason,
    ) -> Result<WriteOutcome> {
        let take = {
            let mut state = lock(entry);
            if !state.dirty || state.removed {
                return Ok(WriteOutcome::Unchanged);
            }
            ensure!(!state.writing, "document write in progress");
            let take = WriteTake::capture(&state);
            state.writing = true;
            take
        };
        let hash = {
            let slot = self.path_slot(path);
            let _reservation = lock(&slot.reservation);
            let result = self.write_file(path, &take.text, Some(&take.synced_hash));
            let mut state = lock(entry);
            state.writing = false;
            let hash = result?;
            take.written(&mut state, hash.clone());
            hash
        };
        self.events.emit(LiveEvent::Written {
            path: path.into(),
            text: take.text,
            spans: take.spans,
            reason,
        });
        self.drop_if_written(path, entry);
        Ok(WriteOutcome::Written { hash })
    }

    /// A concurrent last close can leave a subscriber-free entry while a write
    /// is in flight. Its completion may retire only that very incarnation.
    pub(super) fn drop_if_written(&self, path: &Path, entry: &Arc<Mutex<Entry>>) {
        let mut registry = self.registry_mut();
        if registry
            .entries
            .get(path)
            .is_some_and(|current| Arc::ptr_eq(current, entry))
        {
            let state = lock(entry);
            if state.subscribers.is_empty() && !state.dirty && !state.writing {
                registry.entries.remove(path);
            }
        }
    }
}
