//! Naming the summaries a chat turn rebuilt (plan 10): the ids are stored on the turn in the
//! transcript mapper and published as a `turn_updated` delta carrying `Turn.summaries_rebuilding`.

use super::Bridge;

impl Bridge {
    /// Store `ids` as the summaries `turn` (`(session, turn)`) rebuilt and publish them on that
    /// session's stream. A rebuild belongs to the session whose turn briefed it, never to
    /// whichever chat is shown: `None`, an unknown session or an unknown turn changes nothing.
    /// A snapshot and later updates of the same turn keep the ids.
    pub fn set_rebuilding(&self, turn: Option<(&str, &str)>, ids: Vec<String>) {
        let Some((session, turn)) = turn else {
            return;
        };
        self.with_session(session, |session, step| {
            let turns = session.turns();
            let Some(turn_id) = turns.iter().find(|found| found.id == turn) else {
                return;
            };
            let turn_id = turn_id.id.clone();
            let deltas = session.mapper.set_summaries_rebuilding(&turn_id, ids);
            session.emit(deltas, step);
        });
        self.flush();
    }
}
