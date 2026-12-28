//! `loom hook` — deterministic entry points for loom's shell hooks.
//!
//! The shell side of a hook decides *when* to ask; everything it asks is
//! answered here, from the filesystem alone. No subcommand under this module
//! may make a model call or a network call.

pub mod agy;
pub mod blocks;
pub mod context_ceilings;
pub mod idle_stop;
mod idle_stop_units;
pub mod pre_compact;
pub mod pressure_marker;
pub mod project_types;
pub mod reconcile_graph;
pub mod relay;
pub mod review_harvest;
pub mod review_start;
mod review_transcript;
pub mod reviewer_brief;
mod reviewer_brief_plan;
pub mod reviewer_model;
pub mod run;
pub mod unit_claim;
pub mod user_prompt;
pub mod worker_brief;

#[cfg(test)]
mod dropped_scope_contract_tests;
#[cfg(test)]
mod idle_stop_contract_tests;
#[cfg(test)]
mod idle_stop_dispute_contract_tests;
#[cfg(test)]
mod idle_stop_units_contract_tests;
#[cfg(test)]
mod review_harvest_scoped_contract_tests;
#[cfg(test)]
mod review_harvest_sweep_contract_tests;
#[cfg(test)]
mod reviewer_brief_contract_tests;
#[cfg(test)]
mod tests_blocks;
#[cfg(test)]
mod tests_blocks_files;
#[cfg(test)]
mod tests_cli_surface;
#[cfg(test)]
mod unit_claim_contract_tests;
