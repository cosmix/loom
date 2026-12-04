use std::ops::Range;

use anyhow::{ensure, Context, Result};
use yrs::sync::SyncMessage;
use yrs::updates::encoder::Encode;
use yrs::Text;

use super::*;
use crate::plan_server::live::{frame::Kind, text::diff};

pub(super) fn diff_text(before: &str, after: &str) -> Vec<HunkText> {
    diff::hunks(before, after)
        .into_iter()
        .map(|h| HunkText {
            removed: before[h.old.clone()].into(),
            inserted: after[h.new.clone()].into(),
            old: h.old,
            new: h.new,
        })
        .collect()
}

// The listener sees word-level replacements for anchor mapping. Keep equal
// characters at their edges in the CRDT so they retain identity and authorship.
pub(super) fn trim_edges(hunks: &[HunkText]) -> Vec<HunkText> {
    hunks
        .iter()
        .filter_map(|h| {
            let prefix: usize = h
                .removed
                .chars()
                .zip(h.inserted.chars())
                .take_while(|(a, b)| a == b)
                .map(|(c, _)| c.len_utf8())
                .sum();
            let suffix: usize = h.removed[prefix..]
                .chars()
                .rev()
                .zip(h.inserted[prefix..].chars().rev())
                .take_while(|(a, b)| a == b)
                .map(|(c, _)| c.len_utf8())
                .sum();
            let old = h.old.start + prefix..h.old.end - suffix;
            let new = h.new.start + prefix..h.new.end - suffix;
            (!old.is_empty() || !new.is_empty()).then(|| HunkText {
                removed: h.removed[prefix..h.removed.len() - suffix].into(),
                inserted: h.inserted[prefix..h.inserted.len() - suffix].into(),
                old,
                new,
            })
        })
        .collect()
}

enum Change<'a> {
    Whole(&'a str),
    Save(&'a str, &'a str),
    Range(Range<usize>, &'a str, &'a str),
}

struct Prepared {
    after: String,
    hunks: Vec<HunkText>,
    edits: Vec<HunkText>,
}

impl Change<'_> {
    fn prepare(&self, before: &str) -> Result<Option<Prepared>> {
        let (after, range) = match self {
            Self::Save(expected, _) if normalized_hash(before) != *expected => return Ok(None),
            Self::Whole(text) | Self::Save(_, text) => (disk_io::normalize(text), None),
            Self::Range(range, expected, replacement) => {
                if before.get(range.clone()) != Some(*expected) {
                    return Ok(None);
                }
                let inserted = disk_io::normalize(replacement);
                let mut after = before.to_owned();
                after.replace_range(range.clone(), &inserted);
                let hunk = HunkText {
                    old: range.clone(),
                    new: range.start..range.start + inserted.len(),
                    removed: expected.to_string(),
                    inserted,
                };
                (after, Some(hunk))
            }
        };
        ensure!(after.len() <= doc::MAX_EDIT_BYTES, "too_large");
        let (hunks, edits) = if let Some(h) = range {
            (vec![h.clone()], vec![h])
        } else {
            let hunks = diff_text(before, &after);
            let edits = trim_edges(&hunks);
            (hunks, edits)
        };
        Ok(Some(Prepared {
            after,
            hunks,
            edits,
        }))
    }
}

struct Applied {
    batch: EditBatch,
    hash: String,
    output: Output,
}

enum Output {
    Live(Vec<(ConnId, u16)>, Vec<u8>),
    Written(LiveEvent),
}

type Checked = Result<Applied, String>;

fn transact(entry: &Entry, before: &str, edits: &[HunkText], author: &Author) -> Result<Vec<u8>> {
    let origin = format!("{author:?}");
    let mut txn = entry
        .doc
        .try_transact_mut_with(origin.as_str())
        .context("edit live document")?;
    let root = txn.get_text("text").context("missing live text")?;
    let mut end = before.len();
    let mut units = before.encode_utf16().count() as u32;
    for h in edits.iter().rev() {
        let removed = h.removed.encode_utf16().count() as u32;
        units -= before[h.old.end..end].encode_utf16().count() as u32 + removed;
        if removed != 0 {
            root.remove_range(&mut txn, units, removed);
        }
        if !h.inserted.is_empty() {
            root.insert(&mut txn, units, &h.inserted);
        }
        end = h.old.start;
    }
    Ok(txn.encode_update_v1())
}

impl LiveDocs {
    fn change_open(
        &self,
        path: &Path,
        entry: &mut Entry,
        author: Author,
        change: Change,
    ) -> Result<Checked> {
        ensure!(!entry.removed, "removed");
        let before = entry.text();
        let Some(p) = change.prepare(&before)? else {
            return Ok(Err(before));
        };
        let update = transact(entry, &before, &p.edits, &author)?;
        entry.mirror(&update);
        let update = SyncMessage::Update(update).encode_v1();
        let mut batch = self.record_edit(entry, path, author, p.edits, before.len(), p.after.len());
        batch.hunks = p.hunks;
        Ok(Ok(Applied {
            batch,
            hash: normalized_hash(&p.after),
            output: Output::Live(entry.recipients(), update),
        }))
    }

    fn change_closed(&self, path: &Path, author: Author, change: Change) -> Result<Checked> {
        let (before, _) = disk_io::read_text(&self.root, path)?;
        let Some(p) = change.prepare(&before)? else {
            return Ok(Err(before));
        };
        self.write_file(path, &p.after, Some(&disk_io::revision(&before)))?;
        let hash = normalized_hash(&p.after);
        let mut spans = vec![AuthorSpan {
            len: before.len(),
            author: Author::Repository,
        }];
        authorship::apply(&mut spans, &p.edits, &author);
        let batch = EditBatch {
            path: path.into(),
            seq: self.next_edit_seq(path),
            author,
            hunks: p.hunks,
            before_len: before.len(),
            after_len: p.after.len(),
        };
        let event = LiveEvent::Written {
            path: path.into(),
            text: p.after.into(),
            spans,
            reason: WriteReason::CtrlS,
        };
        Ok(Ok(Applied {
            batch,
            hash,
            output: Output::Written(event),
        }))
    }

    fn change(&self, path: &Path, author: Author, change: Change) -> Result<Checked> {
        let rel = disk_io::checked_path(&self.root, path)?;
        ensure!(
            doc::is_markdown(&rel) && (self.discovered)(&rel),
            "not discovered"
        );
        ensure!((self.editable)(&rel), "locked");
        let slot = self.path_slot(path);
        let _reservation = lock(&slot.reservation);
        let registry = self.registry();
        if let Some(entry) = registry.entries.get(path) {
            return self.change_open(path, &mut lock(entry), author, change);
        }
        drop(registry);
        self.change_closed(path, author, change)
    }

    fn publish(&self, applied: Applied) -> (EditBatch, String, bool) {
        let open = matches!(applied.output, Output::Live(..));
        if let Output::Live(recipients, payload) = &applied.output {
            self.outbound.fanout(recipients, Kind::Sync, payload);
        }
        self.deliver(&applied.batch);
        match applied.output {
            Output::Live(..) => self.edited(&applied.batch.path),
            Output::Written(event) => self.events.emit(event),
        }
        (applied.batch, applied.hash, open)
    }

    pub fn apply_as(&self, path: &Path, author: Author, new_text: &str) -> Result<EditBatch> {
        let applied = self
            .change(path, author, Change::Whole(new_text))?
            .ok()
            .context("unconditional edit failed")?;
        Ok(self.publish(applied).0)
    }

    pub fn replace_as(
        &self,
        path: &Path,
        author: Author,
        range: Range<usize>,
        expected: &str,
        replacement: &str,
    ) -> Result<Option<EditBatch>> {
        let result = self.change(path, author, Change::Range(range, expected, replacement))?;
        Ok(result.ok().map(|applied| self.publish(applied).0))
    }

    pub fn save_as(
        &self,
        path: &Path,
        author: Author,
        expected_hash: &str,
        text: &str,
    ) -> Result<SaveAs> {
        match self.change(path, author, Change::Save(expected_hash, text))? {
            Ok(applied) => {
                let (_, hash, open) = self.publish(applied);
                if open {
                    if let WriteOutcome::Failed { reason } =
                        self.write_now(path, WriteReason::CtrlS)?
                    {
                        anyhow::bail!("write live document: {reason}");
                    }
                }
                Ok(SaveAs::Saved { hash })
            }
            Err(current_text) => Ok(SaveAs::Conflict {
                current_hash: normalized_hash(&current_text),
                current_text,
            }),
        }
    }
}
