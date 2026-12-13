use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Utc};

use crate::models::stage::Stage;
use crate::verify::review::churn::{load_review_churn, ReviewChurn};
use crate::verify::review::store;

type ChurnKey = (u32, Option<DateTime<Utc>>);
// A missing round number identifies a failure to read the key itself.
type WarningKey = (String, Option<u32>, Option<DateTime<Utc>>);

#[derive(Default)]
pub(super) struct ReviewChurnWatch {
    cached: HashMap<String, (ChurnKey, ReviewChurn)>,
    warned: HashSet<WarningKey>,
}

impl ReviewChurnWatch {
    /// Cached churn, recomputed when (next_round, review_release_at) changes.
    /// An exhausted result is recomputed every time: a ruling closes findings
    /// without changing that key.
    pub(super) fn churn(&mut self, stage: &Stage, work_dir: &Path) -> Option<ReviewChurn> {
        let next_round = store::next_round(work_dir, &stage.id)
            .inspect_err(|error| self.warn_once(stage, None, error))
            .ok()?;
        let key = (next_round, stage.retry.review_release_at);
        let stale = |(old, churn): &(ChurnKey, ReviewChurn)| *old != key || churn.exhausted();
        if self.cached.get(&stage.id).is_none_or(stale) {
            let churn = load_review_churn(work_dir, &stage.id, stage.retry.review_release_at)
                .inspect_err(|error| self.warn_once(stage, Some(next_round), error))
                .ok()?;
            self.cached.insert(stage.id.clone(), (key, churn));
        }

        let (_, churn) = self.cached.get(&stage.id)?;
        Some(ReviewChurn {
            rounds: churn.rounds.clone(),
            ..*churn
        })
    }

    fn warn_once(&mut self, stage: &Stage, next_round: Option<u32>, error: &anyhow::Error) {
        let released_at = stage.retry.review_release_at;
        let key = (stage.id.clone(), next_round, released_at);
        if self.warned.insert(key) {
            tracing::warn!(
                stage_id = %stage.id,
                ?next_round,
                ?released_at,
                error = %error,
                "Could not read review churn"
            );
        }
    }

    pub(super) fn retain(&mut self, retained: &HashSet<String>) {
        self.cached.retain(|id, _| retained.contains(id));
        self.warned.retain(|(id, _, _)| retained.contains(id));
    }
}
