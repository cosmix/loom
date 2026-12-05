use std::ops::Range;

use anyhow::{ensure, Context, Result};
use yrs::sync::SyncMessage;
use yrs::updates::encoder::Encode;

use super::*;
use crate::plan_server::live::frame::Kind;

pub struct Merged {
    pub before: Arc<str>,
    pub after: Arc<str>,
    pub spans: Vec<AuthorSpan>,
    pub collisions: Vec<(Range<usize>, Vec<PersonId>)>,
}

fn people(spans: &[AuthorSpan], range: &Range<usize>, people: &mut Vec<PersonId>) {
    let mut offset = 0;
    for span in spans {
        let end = offset + span.len;
        let overlaps = if span.len == 0 {
            range.contains(&offset) || *range == (offset..offset)
        } else {
            offset < range.end && range.start < end
        };
        if overlaps {
            match &span.author {
                Author::Person(id) => people.push(id.clone()),
                Author::Suggestion { suggester, .. } => people.push(suggester.clone()),
                _ => {}
            }
        }
        offset = end;
    }
}

// yrs cannot roll a transaction back, so the merge runs on the preview replica
// first: a result over the edit limit never reaches the live document, and the
// caller's error leaves both the live text and the disk change in place.
fn preview_merge(state: &mut Entry, disk: &str) -> Result<merge::DiskMerge> {
    let client = uuid::Uuid::new_v4().as_u128() as u64 & ((1 << 53) - 1);
    let replica = match state.replica.take() {
        Some(doc) => doc,
        None => sync_update::replica_of(&state.doc.try_transact().context("busy")?)?,
    };
    let merge = merge::merge_disk(&replica, &state.base, disk, client)
        .context("merge external document change")?;
    let merged = {
        let txn = replica.transact();
        txn.get_text("text")
            .map_or(0, |text| text.get_string(&txn).len())
    };
    ensure!(merged <= doc::MAX_EDIT_BYTES, "too_large");
    sync_update::integrate(&state.doc, &merge.update).context("apply merged disk change")?;
    state.replica = Some(replica);
    Ok(merge)
}

fn merge_locked(state: &mut Entry, disk_text: &str, author: &Author) -> Result<(Merged, Vec<u8>)> {
    ensure!(!state.removed, "removed");
    let before: Arc<str> = state.text().into();
    let disk = disk_io::normalize(disk_text);
    let merge = preview_merge(state, &disk)?;
    let after: Arc<str> = state.text().into();
    // The disk rewrite can join surviving typing to a new word. Read the
    // typist's authorship before the post-merge diff replaces that word.
    let collisions = merge
        .collisions
        .into_iter()
        .zip(merge.live_edits)
        .map(|(collision, live_edits)| {
            let mut recipients = Vec::new();
            for range in &live_edits {
                people(&state.spans, range, &mut recipients);
            }
            recipients.sort();
            recipients.dedup();
            (collision, recipients)
        })
        .collect();
    let hunks = apply::trim_edges(&apply::diff_text(&before, &after));
    authorship::apply(&mut state.spans, &hunks, author);
    let spans = state.spans.clone();
    state.base = merge.disk_base;
    state.base_gen += 1;
    state.synced_hash = disk_io::revision(&disk);
    state.last_edit = Instant::now();
    state.dirty = *after != disk;
    Ok((
        Merged {
            before,
            after,
            spans,
            collisions,
        },
        merge.update,
    ))
}

impl LiveDocs {
    pub fn merge_from_disk(
        &self,
        path: &Path,
        disk_text: &str,
        author: Author,
    ) -> Result<Option<Merged>> {
        let registry = self.registry();
        let Some(entry) = registry.entries.get(path).cloned() else {
            return Ok(None);
        };
        let mut state = lock(&entry);
        drop(registry);
        ensure!(disk_text.len() <= doc::MAX_EDIT_BYTES, "too_large");
        let old_spans = state.spans.clone();
        let (merged, update) = merge_locked(&mut state, disk_text, &author)?;
        let dirty = state.dirty;
        let recipients = state.recipients();
        drop(state);
        self.events.emit(LiveEvent::BeforeMerge {
            path: path.into(),
            text: merged.before.clone(),
            spans: old_spans,
        });
        self.outbound.fanout(
            &recipients,
            Kind::Sync,
            &SyncMessage::Update(update).encode_v1(),
        );
        self.events.emit(LiveEvent::Merged {
            path: path.into(),
            author,
            text: merged.after.clone(),
            spans: merged.spans.clone(),
        });
        if dirty {
            self.edited(path);
        } else {
            self.drop_if_written(path, &entry);
        }
        Ok(Some(merged))
    }
}

impl LiveDocs {
    pub(in crate::plan_server::live) fn disk_root(&self) -> &Path {
        &self.root
    }

    pub(in crate::plan_server::live) fn disk_events(&self) -> &LiveEvents {
        &self.events
    }

    pub(in crate::plan_server::live) fn discovered_disk_path(&self, path: &Path) -> bool {
        disk_io::checked_path(&self.root, path)
            .is_ok_and(|rel| doc::is_markdown(&rel) && (self.discovered)(&rel))
    }

    pub(in crate::plan_server::live) fn read_disk_change(&self, path: &Path) -> Result<String> {
        use crate::fs::safe_read::read_bounded;
        use crate::planning::discover::MAX_DOC_BYTES;
        let rel = disk_io::checked_path(&self.root, path)?;
        // Reject even a symlink swapped in between validation and open.
        let bytes = read_bounded(&self.root, &rel, MAX_DOC_BYTES)?;
        Ok(disk_io::normalize(std::str::from_utf8(&bytes)?))
    }

    pub(in crate::plan_server::live) fn disk_reader(&self, person: &PersonId, path: &Path) -> bool {
        (self.roles)(person, path).is_some()
    }

    pub(in crate::plan_server::live) fn disk_synced(&self, path: &Path, hash: &str) -> bool {
        self.entry(path)
            .is_some_and(|entry| lock(&entry).synced_hash == hash)
    }

    // Once the watcher sees another revision, a future return to the last
    // planner-written hash is itself an external edit.
    pub(in crate::plan_server::live) fn forget_written_hash(&self, path: &Path) {
        lock(&self.written_hashes).remove(path);
    }

    pub(in crate::plan_server::live) fn written_hash(&self, path: &Path) -> Option<String> {
        let slot = lock(&self.slots).get(path).cloned();
        let _reservation = slot.as_ref().map(|slot| lock(&slot.reservation));
        lock(&self.written_hashes).get(path).cloned()
    }

    /// Forgets the planner's last write only while it is still the one `seen`
    /// before the disk read: a closed-document write recorded since then stays.
    pub(in crate::plan_server::live) fn forget_written_hash_if(
        &self,
        path: &Path,
        seen: Option<&str>,
    ) {
        let mut hashes = lock(&self.written_hashes);
        if hashes.get(path).map(String::as_str) == seen {
            hashes.remove(path);
        }
    }

    pub(in crate::plan_server::live) fn retire_removed(&self, path: &Path) {
        let mut registry = self.registry_mut();
        if let Some(entry) = registry.entries.get(path).cloned() {
            if lock(&entry).removed {
                registry.entries.remove(path);
                lock(&self.awareness).remove(path);
            }
        }
    }
}
