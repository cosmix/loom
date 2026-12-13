//! Full-change review rounds since the last operator release.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use std::path::Path;

use super::store::{self, Carried, ReviewRound, Rulings};

pub const MAX_COUNTED_REVIEW_ROUNDS: u32 = 4;

#[derive(Debug)]
pub struct ReviewChurn {
    pub counted: u32,
    pub open: usize,
    pub rounds: Vec<u32>,
}

impl ReviewChurn {
    pub fn exhausted(&self) -> bool {
        self.counted >= MAX_COUNTED_REVIEW_ROUNDS && self.open > 0
    }

    pub fn budget_line(&self) -> String {
        let mut line = format!(
            "Review budget: {} of {MAX_COUNTED_REVIEW_ROUNDS} full-change review rounds used \
             since the last release ({} findings open); scoped rounds do not count.",
            self.counted, self.open
        );
        if self.counted == MAX_COUNTED_REVIEW_ROUNDS - 1 {
            line.push_str(
                " The next full-change round that leaves a finding open parks the stage \
                 for an operator.",
            );
        }
        line
    }

    pub fn park_reason(&self, stage_id: &str) -> String {
        let list = self
            .rounds
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "review round cap: {} full-change review rounds since the last release \
             (rounds {list}) still leave {} findings open; scoped rounds do not count. \
             Read loom stage review status {stage_id}, then approve (fresh session; \
             failed-run, review and dispute budgets released), force-complete or reject the review",
            self.counted, self.open
        )
    }
}

/// A release resets the budget. The gate still sees earlier findings and scoped resolutions.
pub fn review_churn(
    rounds: &[ReviewRound],
    rulings: &Rulings,
    carried: &Carried,
    released_at: Option<DateTime<Utc>>,
) -> ReviewChurn {
    let mut counted_rounds: Vec<_> = rounds
        .iter()
        .filter(|round| round.counts_for_gate())
        .filter(|round| released_at.is_none_or(|at| round.harvested_at > at))
        .map(|round| round.round)
        .collect();
    counted_rounds.sort_unstable();
    ReviewChurn {
        counted: u32::try_from(counted_rounds.len()).unwrap_or(u32::MAX),
        open: store::open_among(rounds, rulings, carried).len(),
        rounds: counted_rounds,
    }
}

pub fn load_review_churn(
    work_dir: &Path,
    stage_id: &str,
    released_at: Option<DateTime<Utc>>,
) -> Result<ReviewChurn> {
    let rounds = store::load_rounds(work_dir, stage_id)
        .with_context(|| format!("loading review rounds for stage '{stage_id}'"))?;
    let rulings = store::load_rulings(work_dir, stage_id)
        .with_context(|| format!("loading review rulings for stage '{stage_id}'"))?;
    let carried = store::load_carried(work_dir, stage_id)
        .with_context(|| format!("loading carried findings for stage '{stage_id}'"))?;
    Ok(review_churn(&rounds, &rulings, &carried, released_at))
}

#[cfg(test)]
#[path = "churn_tests.rs"]
mod tests;
