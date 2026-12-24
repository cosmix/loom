//! Stage application services shared by RPC and durable spool adapters.
pub(crate) mod contracts;
mod contracts_check;
mod control_block;
mod dispute;
#[cfg(test)]
mod dispute_filing_tests;
mod dispute_kinds;
mod dispute_owners;
#[cfg(test)]
mod dispute_owners_contract_tests;
#[cfg(test)]
mod dispute_race_tests;
mod dispute_store;
pub(crate) mod merge_outcome;
#[cfg(test)]
pub(crate) mod merge_test_fixtures;
pub(crate) mod observer;
pub(crate) mod ownership;
#[cfg(test)]
mod reachable_route_contract_tests;
mod receipts;
mod types;
pub(crate) use contracts::{handle_freeze_contracts, FREEZE_BUSY};
pub(crate) use control_block::{apply_block, handle_agent_block_for_session, handle_block_stage};
pub use dispute::handle_dispute_criteria;
pub(crate) use dispute::handle_dispute_criteria_for_session;
#[cfg(test)]
pub(crate) use dispute_kinds::handle_file_dispute;
pub(crate) use dispute_kinds::handle_file_dispute_for_session;
pub(crate) use dispute_kinds::{escalate_freeze_refusal, file_freeze_refusal, FreezeRefusalFiling};
pub(crate) use receipts::is_orphaned as dispute_is_orphaned;
use serde::{Deserialize, Serialize};
pub use types::{QueuedRequest, StageRequest};
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Response {
    Ok,
    Error { message: String },
    DisputeCreated { id: u32 },
    ContractsFrozen { files: usize },
}

/// How one contract test ran in the host contract run that froze it.
///
/// `outcome` is `failed`, `build_failed` or `exit_nonzero_unverified`: a
/// contract is frozen only while it fails. `build_failed` is a red outcome only
/// for a stage with no standard-stage dependency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContractRunReport {
    pub contract_id: String,
    pub adapter: Option<String>,
    pub outcome: String,
    pub exit_code: Option<i32>,
}
