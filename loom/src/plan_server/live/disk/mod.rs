//! Merge changes from the document watcher and the writer's pre-write check.
mod attribution;
mod batch;
mod install;
mod notices;
pub(in crate::plan_server) mod receipts;

#[cfg(test)]
mod contract_tests;
#[cfg(test)]
mod tests;

use anyhow::{ensure, Result};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use super::{
    author::Author,
    docs::{AuthorSpan, LiveDocs, LiveEvent},
};
#[cfg(test)]
use crate::planning::discover::discover;
use crate::planning::sections::normalized_hash;

pub use attribution::TurnFiles;
pub(super) use install::install_disk_merger;
#[cfg(test)]
pub(crate) use install::subscribe_chat;

type Texts = HashMap<PathBuf, Arc<str>>;

pub struct DiskMerger {
    docs: Arc<LiveDocs>,
    turns: Arc<TurnFiles>,
    previous: Mutex<Texts>,
}

impl DiskMerger {
    #[cfg(test)]
    pub fn for_tests(docs: Arc<LiveDocs>, turns: Arc<TurnFiles>) -> Arc<Self> {
        let mut previous = Texts::new();
        if let Ok(tree) = discover(docs.disk_root()) {
            for doc in tree.docs.iter().filter(|d| !d.via_symlink) {
                let Ok(path) = doc.path.strip_prefix(tree.docs_root.path()) else {
                    continue;
                };
                if crate::plan_server::files::doc::is_markdown(path) {
                    if let Ok(text) = docs.read_disk_change(path) {
                        previous.insert(path.into(), text.into());
                    }
                }
            }
        }
        Self::new(docs, turns, previous)
    }

    fn new(docs: Arc<LiveDocs>, turns: Arc<TurnFiles>, previous: Texts) -> Arc<Self> {
        let merger = Arc::new(Self {
            docs,
            turns,
            previous: Mutex::new(previous),
        });
        let weak = Arc::downgrade(&merger);
        merger.docs.disk_events().subscribe(Box::new(move |event| {
            let Some(merger) = weak.upgrade() else { return };
            match event {
                LiveEvent::Written { path, text, .. } => {
                    merger.previous().insert(path.clone(), text.clone());
                }
                LiveEvent::TurnStarted {
                    turn, chat, asker, ..
                } => merger.turns.begin(turn, chat, asker.clone()),
                LiveEvent::TurnEnded { turn, .. } => merger.turns.end(turn),
                _ => {}
            }
        }));
        merger
    }

    fn previous(&self) -> MutexGuard<'_, Texts> {
        self.previous.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn merge_now(&self, path: &Path) -> Result<()> {
        self.merge(path, self.turns.author_for(path))
    }

    fn merge(&self, path: &Path, author: Author) -> Result<()> {
        self.docs.with_disk_lock(path, || {
            ensure!(
                self.docs.discovered_disk_path(path),
                "not a discovered document"
            );
            // A closed-document write holds only the path reservation, so it can
            // record a newer hash after this read; forgetting must spare it.
            let seen = self.docs.written_hash(path);
            let disk = self.docs.read_disk_change(path)?;
            let hash = super::docs::disk_io::revision(&disk);
            self.docs.retire_removed(path);
            let own_write = self.docs.is_written_hash(path, &hash);
            if !own_write {
                self.docs.forget_written_hash_if(path, seen.as_deref());
            }
            if own_write || self.docs.disk_synced(path, &hash) {
                self.previous().insert(path.into(), disk.into());
                return Ok(());
            }
            match self.docs.merge_from_disk(path, &disk, author.clone())? {
                Some(merged) => notices::changed(&self.docs, path, merged, &author),
                None => self.closed_change(path, &disk, &author),
            }
            self.previous().insert(path.into(), disk.into());
            Ok(())
        })
    }

    fn closed_change(&self, path: &Path, disk: &str, author: &Author) {
        let before = self.previous().get(path).cloned().unwrap_or_default();
        if before.as_ref() == disk {
            return;
        }
        self.docs.disk_events().emit(LiveEvent::BeforeMerge {
            path: path.into(),
            spans: one_span(&before, Author::Repository),
            text: before,
        });
        self.docs.disk_events().emit(LiveEvent::Merged {
            path: path.into(),
            spans: one_span(disk, author.clone()),
            text: disk.into(),
            author: author.clone(),
        });
    }
}

fn one_span(text: &str, author: Author) -> Vec<AuthorSpan> {
    vec![AuthorSpan {
        len: text.len(),
        author,
    }]
}
