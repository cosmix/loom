use super::*;
use crate::planning::watch::Batch;
use std::collections::HashSet;
use std::time::{Duration, Instant};

impl DiskMerger {
    /// Tests feed document-relative paths directly. The worker strips the watcher's doc/ prefix.
    pub fn on_batch(&self, batch: &Batch) {
        use std::panic::{catch_unwind, AssertUnwindSafe};
        if catch_unwind(AssertUnwindSafe(|| self.process_batch(batch))).is_err() {
            tracing::error!("live disk batch panicked");
        }
    }

    fn process_batch(&self, batch: &Batch) {
        let deadline = Instant::now() + Duration::from_secs(1);
        let ambiguous = self.ambiguous_moves(batch);
        for from in &batch.removed {
            self.remove(from, None);
        }
        let mut removed = HashSet::new();
        for (from, to) in &batch.renamed {
            if removed.insert(from) {
                let destination = (!ambiguous.contains(from)).then_some(to.as_path());
                self.remove(from, destination);
            }
        }
        for path in batch
            .added
            .iter()
            .chain(batch.renamed.iter().map(|(_, to)| to))
        {
            if !batch.changed.contains(path) && self.docs.discovered_disk_path(path) {
                self.docs.with_disk_lock(path, || {
                    if let Ok(text) = self.docs.read_disk_change(path) {
                        self.docs.retire_removed(path);
                        self.previous().insert(path.clone(), text.into());
                    }
                });
            }
        }
        for path in &batch.changed {
            if !self.docs.discovered_disk_path(path) {
                continue;
            }
            let author = self
                .turns
                .wait_for(path, deadline.saturating_duration_since(Instant::now()));
            if let Err(error) = self.merge(path, author) {
                tracing::warn!(%error, path = %path.display(), "could not merge disk change");
            }
        }
    }

    // The watcher pairs same-hash removes/adds in sort order. Its remaining additions
    // and its other pairs can therefore invalidate a seemingly unique destination.
    fn ambiguous_moves(&self, batch: &Batch) -> HashSet<PathBuf> {
        let mut ambiguous = HashSet::new();
        if batch.renamed.is_empty() || batch.renamed.len() + batch.added.len() < 2 {
            return ambiguous;
        }
        let mut targets = HashMap::<String, HashSet<&Path>>::new();
        let mut pairs = HashMap::new();
        for (from, to) in &batch.renamed {
            let before = self.previous().get(from).cloned();
            let hash = before.map(|text| normalized_hash(&text)).or_else(|| {
                self.docs
                    .read_disk_change(to)
                    .ok()
                    .map(|text| normalized_hash(&text))
            });
            if pairs.insert(from, hash.clone()).is_some() {
                ambiguous.insert(from.clone());
            }
            if let Some(hash) = hash {
                targets.entry(hash).or_default().insert(to);
            }
        }
        for to in &batch.added {
            if !self.docs.discovered_disk_path(to) {
                continue;
            }
            if let Ok(text) = self.docs.read_disk_change(to) {
                targets
                    .entry(normalized_hash(&text))
                    .or_default()
                    .insert(to);
            }
        }
        for (from, hash) in pairs {
            if hash
                .and_then(|h| targets.get(&h))
                .is_some_and(|paths| paths.len() > 1)
            {
                ambiguous.insert(from.clone());
            }
        }
        ambiguous
    }

    fn remove(&self, path: &Path, destination: Option<&Path>) {
        if !crate::plan_server::files::doc::is_markdown(path) {
            return;
        }
        self.docs.with_disk_lock(path, || {
            let old = self.previous().remove(path);
            if let (Some(to), Some(text)) = (destination, &old) {
                if self.docs.discovered_disk_path(to) {
                    // A watcher rename can also list the destination as changed.
                    self.previous().insert(to.into(), text.clone());
                }
            }
            self.docs.forget_written_hash(path);
            let last = self.docs.mark_removed(path);
            let (last_text, spans) = match (last, old) {
                (Some(last), _) => {
                    notices::removed(&self.docs, path, destination);
                    last
                }
                (None, Some(text)) => {
                    let spans = one_span(&text, Author::Repository);
                    (text, spans)
                }
                (None, None) => return,
            };
            let events = self.docs.disk_events();
            events.emit(LiveEvent::Removed {
                path: path.into(),
                last_text,
                spans,
            });
            if let Some(to) = destination {
                events.emit(LiveEvent::Moved {
                    from: path.into(),
                    to: to.into(),
                });
            }
        });
    }
}
