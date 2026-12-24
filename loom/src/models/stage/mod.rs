mod checks;
mod defaults;
pub mod dispute_budgets;
mod implementers;
mod issue_history;
mod kinds;
mod lifecycle;
mod merge_block;
mod methods;
mod persisted;
pub mod phases;
pub mod retry_bounds;
mod sandbox_config;
pub(crate) mod shared_fields;
mod status;
mod status_display;
mod transitions;
mod types;
pub mod units;
mod verdict_completion;
mod verdict_resume;
mod verification_status;
mod web_tools;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod exclusive_contract_tests;
#[cfg(test)]
mod held_block_contract_tests;
#[cfg(test)]
mod phases_contract_tests;

// The frozen contract builds its stage by assigning `status` to `Stage::default()`.
#[cfg(test)]
#[allow(clippy::field_reassign_with_default)]
mod adjudication_reason_contract_tests;

#[cfg(test)]
mod phases_tests;

#[cfg(test)]
mod units_tests;

pub use checks::{AcceptanceCriterion, PlanIdentity, TruthCheck, WiringCheck};
pub use dispute_budgets::DisputeTally;
pub use implementers::{Implementer, Implementers};
pub use issue_history::{disposition_of_ending, IssueDisposition, IssueKind, StageIssue};
pub use kinds::{
    DeadCodeCheck, ExecutionMode, PermissionMode, RegressionTest, StageOutput, StageType,
    SuccessCriteria, WiringTest, ALLOWED_REASONING_EFFORTS,
};
pub use merge_block::MergeRecord;
pub use retry_bounds::{RetryBounds, RunKind, MAX_FAILED_RUNS};
pub use sandbox_config::{
    CommandConfinement, FilesystemConfig, LinuxConfig, NetworkConfig, StageSandboxConfig,
};
pub use status::{StageStatus, StatusBucket};
pub use types::Stage;
pub use units::{Lane, RiskClass, UnitFacts, UnitRecord, UnitSpec, WaivedPath};

/// Default timeout before a stage session is considered hung.
pub const DEFAULT_HUNG_TIMEOUT_SECS: u64 = 300;
