use std::time::Duration;

use anyhow::Result;

use super::*;

#[derive(Clone)]
pub struct WriteTake {
    pub text: Arc<str>,
    pub spans: Vec<AuthorSpan>,
    pub base: merge::Base,
    pub base_gen: u64,
    pub line_break: LineBreak,
    pub synced_hash: String,
    pub taken_at: Instant,
    incarnation: String,
    seq: u64,
}

impl WriteTake {
    pub(super) fn capture(state: &Entry) -> Self {
        Self {
            text: state.text().into(),
            spans: state.spans.clone(),
            base: merge::Base::capture(&state.doc),
            base_gen: state.base_gen,
            line_break: state.line_break,
            synced_hash: state.synced_hash.clone(),
            taken_at: Instant::now(),
            incarnation: state.incarnation.clone(),
            seq: state.seq,
        }
    }

    pub(super) fn written(&self, state: &mut Entry, hash: String) {
        if state.incarnation != self.incarnation || state.removed {
            return;
        }
        state.synced_hash = hash;
        if state.base_gen == self.base_gen {
            state.base = self.base.clone();
            state.base_gen += 1;
            state.dirty = state.seq != self.seq;
        } else {
            // A merge during I/O may have introduced unwritten text.
            state.dirty = state.text().as_str() != self.text.as_ref();
        }
    }
}

impl LiveDocs {
    pub fn take_for_write(&self, path: &Path) -> Option<WriteTake> {
        let entry = self.entry(path)?;
        let state = lock(&entry);
        (!state.removed && state.dirty).then(|| WriteTake::capture(&state))
    }

    pub fn finish_write(&self, path: &Path, take: &WriteTake, written_hash: Option<String>) {
        let Some(hash) = written_hash else { return };
        lock(&self.written_hashes).insert(path.into(), hash.clone());
        let Some(entry) = self.entry(path) else {
            return;
        };
        take.written(&mut lock(&entry), hash);
        self.drop_if_written(path, &entry);
    }

    pub fn write_now(&self, path: &Path, reason: WriteReason) -> Result<WriteOutcome> {
        let Some(entry) = self.entry(path) else {
            return Ok(WriteOutcome::NotOpen);
        };
        let writer = self
            .writer
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match writer {
            Some(writer) => Ok(writer.write_now(path, reason)),
            None => self.write_direct(path, &entry, reason),
        }
    }

    pub fn write_feature(
        &self,
        feature: &str,
        reason: WriteReason,
    ) -> Vec<(PathBuf, WriteOutcome)> {
        self.open_paths(feature)
            .into_iter()
            .map(|path| {
                let outcome =
                    self.write_now(&path, reason)
                        .unwrap_or_else(|e| WriteOutcome::Failed {
                            reason: e.to_string(),
                        });
                (path, outcome)
            })
            .collect()
    }

    pub fn mark_removed(&self, path: &Path) -> Option<(Arc<str>, Vec<AuthorSpan>)> {
        let mut registry = self.registry_mut();
        let entry = registry.entries.get(path)?.clone();
        let mut state = lock(&entry);
        state.removed = true;
        state.dirty = false;
        state.base_gen += 1;
        if state.subscribers.is_empty() {
            registry.entries.remove(path);
        }
        Some((state.text().into(), state.spans.clone()))
    }

    pub fn rebuild_if_large(&self, path: &Path, max_state: usize, idle: Duration) -> bool {
        let Some(entry) = self.entry(path) else {
            return false;
        };
        let last_edit = {
            let state = lock(&entry);
            if state.removed || state.last_edit.elapsed() < idle {
                return false;
            }
            let size = state
                .doc
                .transact()
                .encode_state_as_update_v1(&Default::default())
                .len();
            if size <= max_state {
                return false;
            }
            state.last_edit
        };
        if !matches!(
            self.write_now(path, WriteReason::Interval),
            Ok(WriteOutcome::Written { .. } | WriteOutcome::Unchanged)
        ) {
            return false;
        }
        let Some(recipients) = self.retire_idle(path, &entry, last_edit) else {
            return false;
        };
        // Old channels must never apply a transaction to the rebuilt history.
        // Each tab rejoins through open and gets the new disk-backed incarnation.
        self.refuse_retired(&recipients);
        true
    }

    fn retire_idle(
        &self,
        path: &Path,
        entry: &Arc<Mutex<Entry>>,
        last_edit: Instant,
    ) -> Option<Vec<(ConnId, u16)>> {
        let mut registry = self.registry_mut();
        if !registry
            .entries
            .get(path)
            .is_some_and(|current| Arc::ptr_eq(current, entry))
        {
            return None;
        }
        let mut state = lock(entry);
        if state.dirty
            || state.writing
            || state.removed
            || state.last_edit != last_edit
            || state.subscribers.iter().any(|s| !s.ready)
        {
            return None;
        }
        Some(self.retire(&mut registry, path, &mut state))
    }
}
