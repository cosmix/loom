//! The `shared` mark: a turn's changes are a diff of the whole project, so two turns that were
//! open together both list a file only one of them may have written.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};

use super::{changes, TextStore, TurnId, TurnTexts, Turns};

/// What a turn keeps about the turns that ran beside it.
#[derive(Default)]
pub(super) struct Overlap {
    /// The turns that were open at any moment while this one was.
    concurrent: HashSet<TurnId>,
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

    /// `turn` has ended: mark on both sides what it and an ended concurrent turn changed. A
    /// concurrent turn still open is compared when it ends; one no longer kept is skipped.
    pub(super) fn mark_shared(&mut self, turn: &TurnId) {
        let Some(texts) = self.by_id.get(turn) else {
            return;
        };
        let mine = changed_paths(texts);
        let marks: Vec<(TurnId, Vec<PathBuf>)> = texts
            .overlap
            .concurrent
            .iter()
            .filter_map(|id| {
                let other = self.by_id.get(id).filter(|other| other.ended)?;
                let both = changed_paths(other).intersection(&mine).cloned().collect();
                Some((id.clone(), both))
            })
            .collect();
        for (other, paths) in marks {
            for id in [turn, &other] {
                if let Some(texts) = self.by_id.get_mut(id) {
                    texts.overlap.shared.extend(paths.iter().cloned());
                }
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
