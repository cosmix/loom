//! The check an amend runs again, on the daemon's scheduler thread: bounded in
//! time, and with a panic contained. Either ends it as unchecked.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

use anyhow::{anyhow, ensure, Result};

use crate::models::stage::{Stage, UnitSpec};
use crate::orchestrator::core::unit_claims_check::{
    all_unchecked, check_units, CheckFns, PlanContext,
};
use crate::plan::claims::{ClaimText, TreeView};
use crate::unit_claims::UnitClaims;

/// [`check_units`] over a tree that stops answering once `budget` has passed.
/// The record is written only under the admission lock this thread holds, so
/// the check stays on it; one call of the tree can still overrun the budget.
pub(super) fn bounded_check(
    tree: &dyn TreeView,
    plan: &PlanContext,
    stage: &Stage,
    units: &[UnitSpec],
    texts: &[ClaimText],
    check: CheckFns,
    budget: Duration,
) -> UnitClaims {
    let tree = DeadlineTree {
        tree,
        started: Instant::now(),
        budget,
    };
    let checked = catch_unwind(AssertUnwindSafe(|| {
        check_units(&tree, plan, stage, units, texts, check)
    }));
    checked
        .unwrap_or_else(|_| all_unchecked(stage, units, &anyhow!("the unit claim check panicked")))
}

struct DeadlineTree<'a> {
    tree: &'a dyn TreeView,
    started: Instant,
    budget: Duration,
}

impl DeadlineTree<'_> {
    fn in_time(&self) -> Result<()> {
        ensure!(
            self.started.elapsed() < self.budget,
            "unit claim check timed out after {} s",
            self.budget.as_secs()
        );
        Ok(())
    }
}

impl TreeView for DeadlineTree<'_> {
    fn tracked_files(&self) -> Result<Vec<String>> {
        self.in_time()?;
        self.tree.tracked_files()
    }

    fn files_holding_word(&self, word: &str) -> Result<Vec<String>> {
        self.in_time()?;
        self.tree.files_holding_word(word)
    }

    fn exists(&self, path: &str) -> Result<bool> {
        self.in_time()?;
        self.tree.exists(path)
    }
}
