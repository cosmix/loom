use std::sync::mpsc;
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
        state.dirty = if state.base_gen == self.base_gen {
            state.seq != self.seq
        } else {
            state.text().as_str() != self.text.as_ref()
        };
        // This take reached the file. Its CRDT history is still in this incarnation.
        state.base = self.base.clone();
        state.base_gen += 1;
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
        self.write_paths(self.open_paths(feature), reason)
    }

    pub fn write_all(&self, reason: WriteReason) -> Vec<(PathBuf, WriteOutcome)> {
        let paths = self.registry().entries.keys().cloned().collect();
        self.write_paths(paths, reason)
    }

    fn write_paths(
        &self,
        paths: Vec<PathBuf>,
        reason: WriteReason,
    ) -> Vec<(PathBuf, WriteOutcome)> {
        let deadline = Instant::now() + Duration::from_secs(2);
        let writer = self
            .writer
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(writer) = writer else {
            return paths
                .into_iter()
                .map(|path| {
                    let outcome =
                        self.write_now(&path, reason)
                            .unwrap_or_else(|e| WriteOutcome::Failed {
                                reason: e.to_string(),
                            });
                    (path, outcome)
                })
                .collect();
        };
        if paths.is_empty() {
            return Vec::new();
        }
        let (send, recv) = mpsc::channel();
        let batch = paths.clone();
        let spawned = std::thread::Builder::new()
            .name("loom-plan-live-write-batch".into())
            .spawn(move || {
                for path in batch {
                    let result = writer.write_now(&path, reason);
                    let _ = send.send(result);
                }
            });
        collect_writes(paths, recv, spawned.err(), deadline)
    }

    pub(in crate::plan_server::live) fn write_state(&self, path: &Path) -> Option<bool> {
        let entry = self.entry(path)?;
        let state = lock(&entry);
        (!state.removed).then_some(state.dirty)
    }

    pub(in crate::plan_server::live) fn clear_writer(&self) {
        self.writer
            .write()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
    }

    pub fn mark_removed(&self, path: &Path) -> Option<(Arc<str>, Vec<AuthorSpan>)> {
        let removed = {
            let mut registry = self.registry_mut();
            registry.entries.get(path).cloned().map(|entry| {
                let mut state = lock(&entry);
                state.removed = true;
                state.dirty = false;
                state.base_gen += 1;
                if state.subscribers.is_empty() {
                    registry.entries.remove(path);
                }
                (state.text().into(), state.spans.clone())
            })
        };
        let writer = self
            .writer
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(writer) = writer {
            writer.forget(path);
        }
        removed
    }

    /// Runs `rebuild_if_large` on every open document, one at a time, with no
    /// registry lock held across a write.
    pub fn rebuild_all_large(&self, max_state: usize, idle: Duration) {
        let paths: Vec<PathBuf> = self.registry().entries.keys().cloned().collect();
        for path in paths {
            self.rebuild_if_large(&path, max_state, idle);
        }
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

fn collect_writes(
    paths: Vec<PathBuf>,
    recv: mpsc::Receiver<WriteOutcome>,
    spawn_error: Option<std::io::Error>,
    deadline: Instant,
) -> Vec<(PathBuf, WriteOutcome)> {
    let mut results = Vec::with_capacity(paths.len());
    let error = match spawn_error {
        None => {
            for path in &paths {
                let left = deadline.saturating_duration_since(Instant::now());
                let Ok(outcome) = recv.recv_timeout(left) else {
                    break;
                };
                results.push((path.clone(), outcome));
            }
            "timed out".to_owned()
        }
        Some(error) => error.to_string(),
    };
    let remaining = paths.into_iter().skip(results.len());
    results.extend(remaining.map(|p| {
        (
            p,
            WriteOutcome::Failed {
                reason: error.clone(),
            },
        )
    }));
    results
}
