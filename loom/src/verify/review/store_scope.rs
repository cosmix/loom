//! Scoped rounds: a review of part of the change records its files as
//! [`ReviewRound::scope`] and never counts as a review of the whole change.

use anyhow::Result;
use std::path::Path;

use super::{load_rounds, ReviewRound};

impl ReviewRound {
    pub fn is_scoped(&self) -> bool {
        self.scope.is_some()
    }

    /// Well-formed and covering the whole change: the only kind the review gate
    /// and `verify_timing` count.
    pub fn counts_for_gate(&self) -> bool {
        self.is_well_formed() && !self.is_scoped()
    }
}

/// True when a recorded round of `stage_id` is well-formed and has no `scope`.
pub fn has_unscoped_round(work_dir: &Path, stage_id: &str) -> Result<bool> {
    Ok(load_rounds(work_dir, stage_id)?
        .iter()
        .any(ReviewRound::counts_for_gate))
}
