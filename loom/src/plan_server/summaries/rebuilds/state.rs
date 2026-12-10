//! What the facade's locked state answers and records about itself.

use chrono::{SecondsFormat, Utc};

use super::{evaluation, State, PENDING};

impl State {
    /// Every id the latest evaluation finds stale or missing ([`evaluation::to_rebuild`]).
    pub(super) fn to_rebuild(&self) -> Vec<String> {
        self.latest
            .as_deref()
            .map(evaluation::to_rebuild)
            .unwrap_or_default()
    }

    /// The running session once its start settled.
    pub(super) fn running_session(&self) -> Option<String> {
        let session = self.scheduler.running_session();
        session
            .filter(|session| *session != PENDING)
            .map(str::to_owned)
    }

    /// A start settled: take the files of its ids as the seal baselines.
    pub(super) fn begin_session(&mut self) {
        self.started_at = Some(Utc::now().to_rfc3339_opts(SecondsFormat::Secs, true));
        self.tick_claims = None;
        self.baselines.clear();
        let (Some(latest), Some((_, ids))) = (&self.latest, self.scheduler.panel_state().running)
        else {
            return;
        };
        for id in ids {
            let file = latest.summaries.get(&id).and_then(|eval| eval.file.clone());
            self.baselines.insert(id, file);
        }
    }

    /// Closing the turns `closes` matches would end the last open authoring turn.
    pub(super) fn releases_turns(&self, closes: impl Fn(&(String, String)) -> bool) -> bool {
        !self.open_turns.is_empty() && self.open_turns.iter().all(closes)
    }
}
