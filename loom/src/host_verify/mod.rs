//! Host verification jobs: a session relays a request, the daemon runs the
//! job as a child process on the host under loom's own confinement, and the
//! session follows its progress and result through the state directory.
//!
//! The records below are the shared vocabulary: `store` persists them under
//! `<state root>/verification/<stage>/`, `submit` queues, joins and cancels
//! jobs, `runner` starts and reaps the daemon's children, `child` is the
//! `loom stage verify-host` process, `digest` fingerprints the tree a request
//! saw, `wait` is the session side, and `apply` is what the daemon does with a
//! finished job: complete the stage, record a checkpoint, or freeze contracts
//! (`freeze`). `verdict_complete` submits and applies the completion the
//! daemon runs for a stage a verdict left held, or completes it from the
//! stored run that already passed (`verdict_reuse`). `gates` is the cheap
//! completion-gate refusal every completion path checks before it queues a run.
//! `history` keeps one line per ended gate job for the plan's statistics.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::verify::criteria::CachePolicy;

pub mod apply;
mod apply_binding;
mod apply_rejection;
pub(crate) mod apply_retry;
pub mod child;
mod child_base;
mod child_complete;
mod child_contracts;
pub(crate) mod child_policy;
mod child_progress;
mod child_results;
mod child_test;
mod child_watchdog;
pub mod digest;
pub mod excerpt;
pub mod freeze;
mod freeze_base;
mod freeze_base_lay;
mod freeze_memo;
mod freeze_prepare;
mod freeze_refuse;
mod freeze_run;
pub(crate) mod gates;
pub mod history;
pub(crate) mod pending;
pub(crate) mod results;
mod run_fingerprint;
pub mod runner;
mod runner_records;
mod signals;
pub mod slot_wait;
mod spawn;
pub mod store;
pub(crate) mod store_fs;
pub mod submit;
pub mod test_jobs;
pub(crate) mod verdict_complete;
mod verdict_reuse;
pub mod wait;
mod wait_report;
mod wait_state;

#[cfg(test)]
mod apply_retry_contract_tests;
#[cfg(test)]
mod child_cache_tests;
#[cfg(test)]
mod child_results_tests;
#[cfg(test)]
mod concurrency_contract_tests;
#[cfg(test)]
mod contract_hold_contract_tests;
#[cfg(test)]
mod history_contract_tests;
#[cfg(test)]
mod rerun_rules_tests;
#[cfg(test)]
mod results_contract_tests;
#[cfg(test)]
mod runner_orphan_contract_tests;
#[cfg(test)]
mod skeleton_contract_tests;
#[cfg(test)]
mod submit_quiet_units_contract_tests;
#[cfg(test)]
mod tests_apply;
#[cfg(test)]
mod tests_apply_gate_lock;
#[cfg(test)]
mod tests_apply_recovery;
#[cfg(test)]
mod tests_child;
#[cfg(test)]
mod tests_child_base;
#[cfg(test)]
mod tests_child_complete;
#[cfg(test)]
mod tests_child_complete_static;
#[cfg(test)]
mod tests_child_complete_static_clean;
#[cfg(test)]
mod tests_child_contracts;
#[cfg(test)]
mod tests_child_impact;
#[cfg(test)]
mod tests_child_overlay_undo;
#[cfg(test)]
mod tests_child_reuse;
#[cfg(test)]
mod tests_child_state_root;
#[cfg(test)]
pub(crate) mod tests_complete_support;
#[cfg(test)]
mod tests_digest;
#[cfg(test)]
mod tests_digest_pinned;
#[cfg(test)]
mod tests_freeze;
#[cfg(test)]
mod tests_freeze_base;
#[cfg(test)]
mod tests_freeze_memo;
#[cfg(test)]
mod tests_freeze_refusal;
#[cfg(test)]
mod tests_goal_gaps;
#[cfg(test)]
mod tests_history;
#[cfg(test)]
mod tests_live_log;
#[cfg(test)]
mod tests_outcome_facts;
#[cfg(test)]
mod tests_runner;
#[cfg(test)]
mod tests_runner_group;
#[cfg(test)]
mod tests_runner_pending;
#[cfg(test)]
mod tests_runner_recovery;
#[cfg(test)]
mod tests_store;
#[cfg(test)]
mod tests_submit;
#[cfg(test)]
mod tests_submit_contracts;
#[cfg(test)]
mod tests_submit_pending;
#[cfg(test)]
mod tests_test_routing;
#[cfg(test)]
mod tests_wait;
#[cfg(test)]
mod tests_wait_criteria;
#[cfg(test)]
mod tests_wait_live_log;
#[cfg(test)]
mod tests_wait_refusal;
#[cfg(test)]
mod trial_follow_contract_tests;
#[cfg(test)]
mod verdict_complete_contract_tests;
#[cfg(test)]
mod verdict_history_contract_tests;

/// Most bytes a record's `detail` keeps.
pub(crate) const DETAIL_MAX_BYTES: usize = 512;

/// The daemon's policy identity for the deadline it computed before spawn.
pub(crate) const BUDGET_POLICY_ENV: &str = "LOOM_VERIFY_BUDGET_POLICY";

/// What a job runs: the stage's gate (`loom check`), the completion run
/// whose pass lets the daemon complete the stage, the contract run that
/// freezes a stage's contracts, or the completion the daemon runs for a
/// stage a verdict left held, or a confined test command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    Check,
    Complete,
    Freeze,
    VerdictComplete,
    /// The confined command of `loom test`.
    Test,
}

impl JobKind {
    /// The serialized kind name, including `test` for a confined test command.
    pub fn name(self) -> &'static str {
        match self {
            Self::Check => "check",
            Self::Complete => "complete",
            Self::VerdictComplete => "verdict_complete",
            Self::Freeze => "freeze",
            Self::Test => "test",
        }
    }
}

/// Where a job is in its life. `Queued` and `Running` are the only states a
/// job leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobState {
    Queued,
    Running,
    Passed,
    Failed,
    Cancelled,
    Interrupted,
}

impl JobState {
    /// Whether the job has ended and will never change state again.
    pub fn is_terminal(self) -> bool {
        matches!(
            self,
            Self::Passed | Self::Failed | Self::Cancelled | Self::Interrupted
        )
    }
}

/// A fresh job id: a v4 uuid in its simple form, 32 lowercase hex digits.
pub fn new_job_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

/// One job of one stage; `verification/<stage>/current.json` holds the
/// stage's current one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobRecord {
    pub id: String,
    /// Monotonic within this stage; zero means a record from before ordering.
    #[serde(default)]
    pub submission_order: u64,
    pub stage_id: String,
    /// The session whose request created the job.
    pub session_id: String,
    pub kind: JobKind,
    /// The HEAD the request named.
    pub head: String,
    /// Digest of the tree the request saw (`digest::tree_digest`).
    pub tree_digest: String,
    pub cache: CachePolicy,
    /// The 0-based acceptance criteria a check runs (`loom check
    /// --criterion`); `None` runs every one. Only a check carries one.
    pub criteria: Option<Vec<usize>>,
    /// A check of the stage's frozen contracts (`loom check --contracts`)
    /// instead of its acceptance criteria; a trial's replacement files are
    /// the job's `replacements.json` file. Only a check sets it.
    #[serde(default)]
    pub contracts: bool,
    /// A check of `criteria` against a checkout of the stage's base commit
    /// (`loom check --at-base`), recorded as base evidence. Only a check sets it.
    #[serde(default)]
    pub at_base: bool,
    pub state: JobState,
    /// Relay request ids joined to this job, the last 16 kept.
    pub requests: Vec<String>,
    pub queued_at: DateTime<Utc>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub pid: Option<u32>,
    /// Why the job was cancelled, interrupted or failed without a result;
    /// at most 512 bytes, cut on a char boundary.
    pub detail: Option<String>,
}

/// Where an acceptance outcome's result came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RunOrigin {
    /// The command ran in this job.
    Ran,
    /// A pass on an unchanged tree was read from the pass cache.
    Cached,
    /// A passing result recorded by an earlier job of the stage was held and not run again.
    Kept,
}

/// The outcome of one criterion or check of a job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CriterionOutcome {
    /// `acceptance-<i>` (0-based), `goal-backward`, or a completion check
    /// (`contracts`, `impact-tests`, `reachable`, `after-stage`, `unwired`,
    /// `duplicates`, `aggregated-wiring`); a freeze job's `contract:<id>`
    /// and `format`.
    pub label: String,
    pub passed: bool,
    /// The printed block for this criterion, at most 8 KiB.
    pub summary: String,
    /// File name, inside the job directory, of the criterion's full output.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub log: Option<String>,
    /// Wall time of the command in milliseconds; absent for a check that is not an acceptance command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    /// Where the result came from; absent for a check that is not an acceptance command.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<RunOrigin>,
}

/// What the child verified; `<job dir>/result.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobResult {
    pub job_id: String,
    /// The HEAD the child verified.
    pub head: String,
    /// False whenever `error` is set.
    pub passed: bool,
    pub criteria: Vec<CriterionOutcome>,
    /// A pipeline error that stopped the run, at most 2 KiB.
    pub error: Option<String>,
    /// Set by a completion job; `None` for a check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub policy_hash: Option<String>,
}

/// `text` cut to [`DETAIL_MAX_BYTES`] on a char boundary.
pub(crate) fn bounded_detail(text: &str) -> String {
    crate::models::dispute::truncate_to_byte_limit(text, DETAIL_MAX_BYTES)
}
