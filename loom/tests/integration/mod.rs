//! Integration tests for loom orchestration features
//!
//! These tests verify end-to-end behavior of loom's orchestration features
//! including dependency inheritance, worktree management, and conflict resolution.

pub mod agy_hooks;
pub mod binary_spawn_guard;
pub mod capsule;
pub mod confined_loom_runtime;
pub mod confinement_status;
pub mod context_catalog;
pub mod daemon_child_readiness;
pub mod dependency_cleanup;
pub mod dependency_conflict;
pub mod dependency_multi;
pub mod dependency_simple;
pub mod helpers;
pub mod home_isolation;
pub mod hooks_commit_filter;
pub mod hooks_git_add_guard;
pub mod hooks_no_preexisting_failures;
pub mod hooks_poll_guard;
pub mod hooks_read_guard;
pub mod hooks_skill_project;
pub mod hooks_skill_trigger;
pub mod hooks_spawn_guard;
#[cfg(test)]
mod hooks_spawn_guard_units_contract_tests;
pub mod implementer_defaults;
pub mod install_assets;
pub mod knowledge_bootstrap;
pub mod knowledge_bootstrap_support;
pub mod merge_conflict_recovery;
pub mod plan_verify;
pub mod plan_verify_declared_skills;
pub mod project_detect;
pub mod relay_commit_e2e;
pub mod relay_control_e2e;
pub mod relay_dispute_replacement_e2e;
pub mod relay_e2e;
pub mod relay_scratch;
pub mod source_graph_fixtures;
pub mod stand_in_signal_guard;
pub mod subagents_dispatch_e2e;
pub mod update_notice;
