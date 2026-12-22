//! Review rounds since the last operator release, counted per file.

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::utils::text::single_line;

use super::store::{self, Carried, ReviewRound, Rulings};

pub const MAX_COUNTED_REVIEW_ROUNDS: u32 = 4;

/// Counted review rounds since the last operator release for the most-reviewed
/// file (or the whole change when no scoped round is counted), plus open
/// findings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewChurn {
    pub counted: u32,
    pub open: usize,
    pub rounds: Vec<u32>,
    pub file: Option<String>,
}

impl ReviewChurn {
    pub fn exhausted(&self) -> bool {
        self.counted >= MAX_COUNTED_REVIEW_ROUNDS && self.open > 0
    }

    fn subject(&self) -> String {
        match &self.file {
            Some(path) => single_line(path),
            None => "the whole change".to_string(),
        }
    }

    pub fn budget_line(&self) -> String {
        let who = self.subject();
        let mut line = format!(
            "Review budget: {} of {MAX_COUNTED_REVIEW_ROUNDS} review rounds since the last \
             release reviewed {who} ({} findings open).",
            self.counted, self.open
        );
        if self.counted == MAX_COUNTED_REVIEW_ROUNDS - 1 {
            line.push_str(&format!(
                " The next round that brings a file to {MAX_COUNTED_REVIEW_ROUNDS} and leaves a \
                 finding open parks the stage for an operator."
            ));
        }
        line
    }

    pub fn park_reason(&self, stage_id: &str) -> String {
        let who = self.subject();
        let list = self
            .rounds
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        format!(
            "review round cap: {} review rounds since the last release (rounds {list}) \
             reviewed {who} and still leave {} findings open. Read loom stage review status \
             {stage_id}, then approve (fresh session; failed-run, review and dispute budgets \
             released), force-complete or reject the review",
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
    let mut full = Vec::new();
    let mut scoped: BTreeMap<&str, Vec<u32>> = BTreeMap::new();
    for round in rounds
        .iter()
        .filter(|round| round.is_well_formed())
        .filter(|round| released_at.is_none_or(|at| round.harvested_at > at))
    {
        match &round.scope {
            None => full.push(round.round),
            Some(paths) => {
                let mut seen = BTreeSet::new();
                for path in paths {
                    if seen.insert(path.as_str()) {
                        scoped.entry(path.as_str()).or_default().push(round.round);
                    }
                }
            }
        }
    }

    let mut best: Option<(&str, Vec<u32>)> = None;
    for (path, numbers) in scoped {
        if best
            .as_ref()
            .is_none_or(|(_, top)| numbers.len() > top.len())
        {
            best = Some((path, numbers));
        }
    }

    let (file, extra) = match best {
        Some((path, numbers)) => (Some(path.to_string()), numbers),
        None => (None, Vec::new()),
    };
    full.extend(extra);
    full.sort_unstable();
    ReviewChurn {
        counted: u32::try_from(full.len()).unwrap_or(u32::MAX),
        open: store::open_among(rounds, rulings, carried).len(),
        rounds: full,
        file,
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
