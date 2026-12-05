use anyhow::{ensure, Context, Result};
use yrs::sync::SyncMessage;
use yrs::updates::encoder::Encode;
use yrs::Text;

use super::*;
use crate::plan_server::live::frame::Kind;
use crate::plan_server::live::text::merge3::{merge3, Merge3};
use crate::plan_server::wire::live_writing::unix_ms_now;

struct OfflineEdit {
    merged: Merge3,
    before: LiveEvent,
    batch: EditBatch,
    output: Output,
}

enum Output {
    Open(Vec<(ConnId, u16)>, Vec<u8>),
    Closed(LiveEvent),
}

impl LiveDocs {
    /// Returns the merge and the Unix milliseconds taken right after `BeforeMerge` was emitted,
    /// so the version before this merge is the newest `before_merge` one made at or before it.
    pub fn merge_offline(
        &self,
        path: &Path,
        author: Author,
        base_text: &str,
        mine: &str,
    ) -> Result<(Merge3, u64)> {
        let rel = disk_io::checked_path(&self.root, path)?;
        ensure!(
            doc::is_markdown(&rel) && (self.discovered)(&rel),
            "not discovered"
        );
        ensure!((self.editable)(&rel), "locked");
        let base = disk_io::normalize(base_text);
        let mine = disk_io::normalize(mine);
        let edit = self.with_disk_lock(path, || {
            let slot = self.path_slot(path);
            let _reservation = lock(&slot.reservation);
            let registry = self.registry();
            if let Some(entry) = registry.entries.get(path).cloned() {
                let mut state = lock(&entry);
                drop(registry);
                return self.offline_open(path, &mut state, author, &base, &mine);
            }
            drop(registry);
            self.offline_closed(path, author, &base, &mine)
        })?;
        self.events.emit(edit.before);
        let merged_at_ms = unix_ms_now();
        if let Output::Open(recipients, payload) = &edit.output {
            self.outbound.fanout(recipients, Kind::Sync, payload);
        }
        self.deliver(&edit.batch);
        match edit.output {
            Output::Open(..) => self.edited(path),
            Output::Closed(event) => self.events.emit(event),
        }
        Ok((edit.merged, merged_at_ms))
    }

    fn offline_open(
        &self,
        path: &Path,
        entry: &mut Entry,
        author: Author,
        base: &str,
        mine: &str,
    ) -> Result<OfflineEdit> {
        ensure!(!entry.removed, "removed");
        let before = entry.text();
        let merged = checked_merge(base, mine, &before)?;
        let hunks = apply::diff_text(&before, &merged.text);
        let edits = apply::trim_edges(&hunks);
        let update = apply_hunks(entry, &before, &edits, &author)?;
        entry.mirror(&update);
        let before_len = before.len();
        let before = LiveEvent::BeforeMerge {
            path: path.into(),
            text: before.into(),
            spans: entry.spans.clone(),
        };
        let mut batch = self.record_edit(entry, path, author, edits, before_len, merged.text.len());
        batch.hunks = hunks;
        let payload = SyncMessage::Update(update).encode_v1();
        Ok(OfflineEdit {
            merged,
            before,
            batch,
            output: Output::Open(entry.recipients(), payload),
        })
    }

    fn offline_closed(
        &self,
        path: &Path,
        author: Author,
        base: &str,
        mine: &str,
    ) -> Result<OfflineEdit> {
        let (before, _) = disk_io::read_text(&self.root, path)?;
        let merged = checked_merge(base, mine, &before)?;
        let hunks = apply::diff_text(&before, &merged.text);
        self.write_file(path, &merged.text, Some(&disk_io::revision(&before)))?;
        let mut spans = vec![AuthorSpan {
            len: before.len(),
            author: Author::Repository,
        }];
        let before_len = before.len();
        let before = LiveEvent::BeforeMerge {
            path: path.into(),
            text: before.into(),
            spans: spans.clone(),
        };
        authorship::apply(&mut spans, &apply::trim_edges(&hunks), &author);
        let batch = EditBatch {
            path: path.into(),
            seq: self.next_edit_seq(path),
            author,
            hunks,
            before_len,
            after_len: merged.text.len(),
        };
        let event = LiveEvent::Written {
            path: path.into(),
            text: merged.text.as_str().into(),
            spans,
            reason: WriteReason::CtrlS,
        };
        Ok(OfflineEdit {
            merged,
            before,
            batch,
            output: Output::Closed(event),
        })
    }
}

fn checked_merge(base: &str, mine: &str, before: &str) -> Result<Merge3> {
    let merged = merge3(base, mine, before);
    ensure!(merged.text.len() <= doc::MAX_EDIT_BYTES, "too_large");
    Ok(merged)
}

fn apply_hunks(
    entry: &Entry,
    before: &str,
    edits: &[HunkText],
    author: &Author,
) -> Result<Vec<u8>> {
    let origin = format!("{author:?}");
    let mut txn = entry
        .doc
        .try_transact_mut_with(origin.as_str())
        .context("edit live document")?;
    let text = txn.get_text("text").context("missing live text")?;
    let mut byte = before.len();
    let mut index = before.encode_utf16().count() as u32;
    for edit in edits.iter().rev() {
        let removed = edit.removed.encode_utf16().count() as u32;
        index -= before[edit.old.end..byte].encode_utf16().count() as u32 + removed;
        if removed > 0 {
            text.remove_range(&mut txn, index, removed);
        }
        if !edit.inserted.is_empty() {
            text.insert(&mut txn, index, &edit.inserted);
        }
        byte = edit.old.start;
    }
    Ok(txn.encode_update_v1())
}
