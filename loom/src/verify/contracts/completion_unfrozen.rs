//! A full check of a stage whose contracts are not frozen.

use std::path::Path;

use anyhow::Result;

use super::report::ContractCheck;
use super::store;
use crate::models::dispute::strip_control;
use crate::models::stage::{Stage, StageType};

/// Why a completion or contracts check refuses a stage whose contracts have
/// not been frozen yet.
pub(crate) const UNFROZEN_COMPLETION: &str = "contracts were never frozen: the contract writer is \
    still working beside you; keep working, and run `loom stage complete` again after the \
    writer's freeze. The stage session never freezes or edits contracts itself.";

/// The failing result of a full check of a standard stage whose contracts are
/// not frozen; `None` when the stage has no contracts, is not standard, or has
/// a freeze record.
pub fn unfrozen_check(stage: &Stage, work_dir: &Path) -> Result<Option<ContractCheck>> {
    if stage.stage_type != StageType::Standard || stage.contracts.is_empty() {
        return Ok(None);
    }
    if store::load_freeze(work_dir, &stage.id)?.is_some() {
        return Ok(None);
    }
    let message = unfrozen_message(&stage.id, stage.contracts.len());
    Ok(Some(ContractCheck {
        drift: vec![message],
        contracts: Vec::new(),
    }))
}

/// Format the unfrozen-contracts finding with control characters stripped from
/// the untrusted plan stage id.
fn unfrozen_message(stage_id: &str, count: usize) -> String {
    let id = strip_control(stage_id, &[]);
    format!(
        "contracts are not frozen: {count} contract(s) of stage {id} wait for the writer's freeze"
    )
}

#[cfg(test)]
#[path = "completion_unfrozen_tests.rs"]
mod tests;
