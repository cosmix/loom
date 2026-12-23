//! Which entries a placement asks about, in what order, and how its answers
//! are read.

use super::{Queues, WaitReasons};
use crate::models::stage::{Implementer, Stage};
use crate::units::decide::ready::ready_waiting;
use crate::units::place::{PlaceView, Placement};
use crate::units::queue::{QueueEntry, UnitState};

/// A ready entry of the stage at `stage` in the tick's list.
pub(super) struct Candidate<'a> {
    pub(super) stage: usize,
    pub(super) entry: &'a QueueEntry,
}

/// Every ready entry: those with no standing refusal first, so that a start
/// refused on every tick takes no slot another could use; then the longest
/// waiting, then those that start to wait now; ties by stage id, then queue order.
pub(super) fn ready_entries<'a>(
    stages: &[(Stage, String)],
    queues: &'a Queues,
) -> Vec<Candidate<'a>> {
    let mut found = Vec::new();
    for (index, (stage, _)) in stages.iter().enumerate() {
        let Some(queue) = queues.get(&stage.id) else {
            continue;
        };
        let ready = ready_waiting(queue).into_iter();
        found.extend(ready.map(|at| Candidate {
            stage: index,
            entry: &queue.units[at],
        }));
    }
    // A stable sort: the entries of one stage keep their queue order.
    found.sort_by_key(|candidate| {
        let refused = candidate.entry.refused.is_some();
        let since = candidate.entry.ready_since;
        let stage_id = &stages[candidate.stage].0.id;
        (refused, since.is_none(), since, stage_id)
    });
    found
}

/// The entry `(stage id, unit id)` names, while it waits.
pub(super) fn waiting_entry<'a>(
    queues: &'a Queues,
    (stage_id, unit_id): &(String, String),
) -> Option<&'a QueueEntry> {
    let entries = queues.get(stage_id).map(|queue| &queue.units);
    let entry = entries.into_iter().flatten().find(|e| e.id == *unit_id);
    entry.filter(|entry| entry.state == UnitState::Waiting)
}

/// The provider of each entry the previous tick left waiting for room.
pub(super) fn waited_on<'a>(
    queues: &'a Queues,
    previous: &'a WaitReasons,
) -> impl Iterator<Item = Implementer> + 'a {
    let still = previous
        .iter()
        .filter(|(key, _)| waiting_entry(queues, key).is_some());
    still.map(|(_, (_, bound))| *bound)
}

/// The provider whose bound a waiting entry of `own` waits on: its own, or
/// Claude, where an entry whose own lane is unavailable runs (AD4).
pub(super) fn bound_on(view: &PlaceView, own: Implementer) -> Implementer {
    if view.of(own).lane_available {
        own
    } else {
        Implementer::Claude
    }
}

/// `ask`'s answer, asked a second time when it moves the entry onto one of
/// `refused`, the native providers whose shifted start of it was refused: the
/// second view has all of them unavailable. When that leaves the entry waiting,
/// the refused move is tried again.
pub(super) fn past_refused_shift(
    refused: &[Implementer],
    view: &PlaceView,
    ask: impl Fn(&PlaceView) -> Placement,
) -> Placement {
    let answer = ask(view);
    match answer {
        Placement::Admit {
            lane,
            shift: Some(_),
        } if refused.contains(&lane.provider()) => {
            let mut without = view.clone();
            for &provider in refused {
                without.of_mut(provider).lane_available = false;
            }
            match ask(&without) {
                Placement::Wait(_) => answer,
                other => other,
            }
        }
        _ => answer,
    }
}
