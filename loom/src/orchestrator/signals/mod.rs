mod adjudication;
mod cache;
mod contract;
mod crud;
mod format;
mod generate;
mod handoffs;
mod helpers;
mod knowledge;
mod merge;
mod merge_discovery;
mod merge_launch;
#[cfg(test)]
pub(crate) use merge_launch::test_backend as merge_test_backend;
mod parse;
mod recovery;
mod recovery_format;
mod recovery_parsing;
mod recovery_sections;
mod recovery_types;
mod retrieval;
mod section_formatters;
mod types;
pub(crate) mod units_section;
mod v2_section;
mod wrap;

#[cfg(test)]
mod agy_doctrine_contract_tests;
#[cfg(test)]
mod agy_lane_contract_tests;
#[cfg(test)]
mod allocation_contract_tests;
#[cfg(test)]
mod compiled_plans_doctrine_contract_tests;
#[cfg(test)]
mod delegation_doctrine_contract_tests;
#[cfg(test)]
mod exit_doctrine_contract_tests;
#[cfg(test)]
mod recovery_signal_contract_tests;

#[cfg(test)]
mod budget_contract_tests;
#[cfg(test)]
mod budget_hold_contract_tests;

#[cfg(test)]
mod exploration_doctrine_contract_tests;
#[cfg(test)]
mod handoffs_contract_tests;

#[cfg(test)]
mod native_doctrine_contract_tests;
#[cfg(test)]
mod native_units_doctrine_contract_tests;

#[cfg(test)]
mod effort_doctrine_contract_tests;
#[cfg(test)]
mod logic_review_contract_tests;
#[cfg(test)]
mod retrieval_guidance_contract_tests;
#[cfg(test)]
mod routing_signal_contract_tests;
#[cfg(test)]
mod session_start_doctrine_contract_tests;
#[cfg(test)]
mod tail_shape_doctrine_contract_tests;
#[cfg(test)]
mod verdict_doctrine_contract_tests;
#[cfg(test)]
mod verification_core_doctrine_contract_tests;

#[cfg(test)]
mod test_prose;

#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "tests_model_budget.rs"]
mod tests_model_budget;

#[cfg(test)]
#[path = "tests_dependency_harness.rs"]
mod tests_dependency_harness;
#[cfg(test)]
#[path = "tests_size.rs"]
mod tests_size;

#[cfg(test)]
#[path = "tests_doctrine.rs"]
mod tests_doctrine;
#[cfg(test)]
#[path = "tests_doctrine_commands.rs"]
mod tests_doctrine_commands;
#[cfg(test)]
#[path = "tests_doctrine_gate.rs"]
mod tests_doctrine_gate;
#[cfg(test)]
#[path = "tests_doctrine_prefixes.rs"]
mod tests_doctrine_prefixes;
#[cfg(test)]
#[path = "tests_doctrine_v2.rs"]
mod tests_doctrine_v2;
#[cfg(test)]
#[path = "tests_doctrine_waiting.rs"]
mod tests_doctrine_waiting;
#[cfg(test)]
#[path = "tests_guidance_manifest.rs"]
mod tests_guidance_manifest;

// Re-export public types
pub use cache::SignalMetrics;
pub use recovery::generate_recovery_signal;
pub use recovery_parsing::read_recovery_signal;
pub use recovery_types::{LastHeartbeatInfo, RecoveryReason, RecoverySignalContent};
pub use types::{
    DependencyStatus, EmbeddedContext, MergeSignalContent, SignalContent, SignalInputs,
    SignalUpdates,
};

// Re-export public functions
pub use cache::compute_hash;
pub use crud::{list_signals, read_signal, remove_signal, update_signal};
pub use format::{
    format_dependency_table, format_signal_with_metrics, format_skill_recommendations,
    FormattedSignal,
};
// Internal exports share prefix and brief formatting with their consumers.
pub use adjudication::generate_adjudication_signal;
pub(crate) use cache::stable_prefix_for;
pub use contract::generate_contract_signal;
pub(crate) use contract::scaffold_line;
pub(crate) use format::budget::current_model_budget;
pub(crate) use format::{format_knowledge_brief, format_knowledge_brief_with, PullFooter};
pub use generate::{
    build_embedded_context_with_stage, generate_signal, generate_signal_with_metrics,
    generate_signal_with_skills, DEFAULT_MAX_SKILL_RECOMMENDATIONS,
};
pub(crate) use handoffs::{handoff_line, plan_amendments, stage_handoffs};
pub use knowledge::generate_knowledge_signal;
pub use merge::{generate_merge_signal, read_merge_signal};
pub use merge_discovery::find_live_merge_session_for_stage;
pub(crate) use merge_discovery::find_live_merge_session_for_stage_unlocked;
mod merge_snapshot;
pub(crate) use merge::generate_merge_snapshot_signal;
pub(crate) use merge_launch::with_merge_resolver_lock;
pub(crate) use merge_launch::{publish_merge_session, write_ahead_merge_session};
pub(crate) use merge_snapshot::{load_merge_snapshot, publish_merge_snapshot};
