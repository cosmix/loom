//! The `shared` mark: a turn's changes are a diff of the whole project, so two turns that were
//! open together both list a file only one of them may have written.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::{changes, TextStore, TurnId, TurnTexts, Turns};

/// What a turn keeps about the turns that ran beside it.
#[derive(Default)]
pub(super) struct Overlap {
    /// The turns that were open at any moment while this one was.
    concurrent: HashSet<TurnId>,
    /// The changed paths of each concurrent turn that ended while this one was open, copied at
    /// that end: the turn itself may fall out of the kept turns before this one ends.
    ended_peers: HashMap<TurnId, BTreeSet<PathBuf>>,
    /// The changed paths of this turn that one of those turns changed too.
    shared: BTreeSet<PathBuf>,
}

impl Turns {
    /// Record that `turn`, just begun, and every open turn run at the same time.
    pub(super) fn overlap_open(&mut self, turn: &TurnId) {
        let open: Vec<TurnId> = self
            .by_id
            .iter()
            .filter(|(id, texts)| *id != turn && !texts.ended)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &open {
            if let Some(texts) = self.by_id.get_mut(id) {
                texts.overlap.concurrent.insert(turn.clone());
            }
        }
        if let Some(texts) = self.by_id.get_mut(turn) {
            texts.overlap.concurrent.extend(open);
        }
    }

    /// `turn` has ended. Every concurrent turn that ended before it did so while `turn` was
    /// open, and left its changed paths in `ended_peers`: mark on both sides what the two
    /// changed (a peer no longer kept keeps no marks). Every concurrent turn still open gets
    /// `turn`'s changed paths to compare against when it ends.
    pub(super) fn mark_shared(&mut self, turn: &TurnId) {
        let Some(texts) = self.by_id.get_mut(turn) else {
            return;
        };
        let mine = changed_paths(texts);
        let peers = std::mem::take(&mut texts.overlap.ended_peers);
        let concurrent: Vec<TurnId> = texts.overlap.concurrent.iter().cloned().collect();
        for (peer, theirs) in peers {
            let both: Vec<PathBuf> = theirs.intersection(&mine).cloned().collect();
            for id in [turn, &peer] {
                if let Some(texts) = self.by_id.get_mut(id) {
                    texts.overlap.shared.extend(both.iter().cloned());
                }
            }
        }
        for id in concurrent {
            if let Some(open) = self.by_id.get_mut(&id).filter(|open| !open.ended) {
                open.overlap.ended_peers.insert(turn.clone(), mine.clone());
            }
        }
    }
}

fn changed_paths(texts: &TurnTexts) -> BTreeSet<PathBuf> {
    let changed = changes(&texts.pins, &texts.end);
    changed.into_iter().map(|change| change.path).collect()
}

impl TextStore {
    /// Whether a turn that ran beside `turn` changed `rel` too.
    pub fn turn_shared(&self, turn: &TurnId, rel: &Path) -> bool {
        self.turns()
            .by_id
            .get(turn)
            .is_some_and(|texts| texts.overlap.shared.contains(rel))
    }
}
