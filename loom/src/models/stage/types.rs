use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::models::failure::FailureInfo;
use crate::plan::schema::{CodeReviewConfig, ContractSpec, ReachableCheck};

use super::checks::{default_plan_version, AcceptanceCriterion, TruthCheck, WiringCheck};
use super::dispute_budgets::DisputeTally;
use super::implementers::Implementers;
use super::merge_block::MergeRecord;
use super::persisted::deserialize_persisted_reasoning_effort;
use super::phases::PhaseSpan;
use super::retry_bounds::RetryBounds;
use super::sandbox_config::StageSandboxConfig;
use super::units::UnitRecord;
use super::verification_status::VerificationStatus;
use super::{
    DeadCodeCheck, ExecutionMode, RegressionTest, StageOutput, StageStatus, StageType, WiringTest,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Stage {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    /// Human-facing summary of what the stage delivers, shown by the dashboard.
    #[serde(default)]
    pub summary: Option<String>,
    pub status: StageStatus,
    pub dependencies: Vec<String>,
    pub parallel_group: Option<String>,
    pub acceptance: Vec<AcceptanceCriterion>,
    #[serde(default)]
    pub setup: Vec<String>,
    pub files: Vec<String>,
    /// Type of stage for specialized handling (knowledge vs standard)
    #[serde(default)]
    pub stage_type: StageType,
    pub plan_id: Option<String>,
    pub worktree: Option<String>,
    pub session: Option<String>,
    #[serde(default)]
    pub held: bool,
    pub parent_stage: Option<String>,
    pub child_stages: Vec<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
    /// When the stage first transitioned to Executing.
    /// Persisted to track timing even after orchestrator restart.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    /// Final duration in seconds (computed when stage completes).
    /// Persisted so timing is retained even after completion.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_secs: Option<i64>,
    /// Accumulated execution time in seconds across all attempts.
    /// Only counts time spent in Executing state (excludes backoff/waiting).
    /// Managed by `begin_attempt()` and `accumulate_attempt_time()` in methods.rs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_secs: Option<i64>,
    /// Timestamp when the current execution attempt started.
    /// Set on each transition to Executing, cleared when attempt ends.
    /// See `begin_attempt()` and `accumulate_attempt_time()` in methods.rs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt_started_at: Option<DateTime<Utc>>,
    pub close_reason: Option<String>,
    #[serde(default)]
    pub auto_merge: Option<bool>,
    /// Working directory for acceptance criteria, relative to worktree root.
    /// If set, criteria run from this subdirectory instead of worktree root.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<String>,
    /// Number of retry attempts for this stage
    #[serde(default)]
    pub retry_count: u32,
    /// Maximum retries allowed (None = use global default of 3)
    #[serde(default)]
    pub max_retries: Option<u32>,
    /// Timestamp of last failure (for backoff calculation)
    pub last_failure_at: Option<DateTime<Utc>>,
    /// Detailed failure information if stage is blocked due to failure
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure_info: Option<FailureInfo>,
    /// The resolved base branch used for worktree creation
    /// The main branch or a dependency branch such as `loom/dep-id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_base: Option<String>,
    /// Base branch used for this stage's worktree
    /// The main branch or a dependency branch such as `loom/dep-id`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_branch: Option<String>,
    /// Dependencies that were merged to create the base branch (if multiple deps)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub base_merged_from: Vec<String>,
    /// Structured outputs from this stage for dependent stages
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub outputs: Vec<StageOutput>,
    /// SHA of HEAD commit when stage completed
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub completed_commit: Option<String>,
    /// Why the post-merge worktree/branch cleanup failed or was refused, when
    /// it did. Set by `MergeLifecycle::cleanup`, cleared by the next cleanup
    /// that succeeds (including `loom worktree remove`). Surfaced by
    /// `loom status`; a merged stage with this set still has its worktree
    /// and branch on disk.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cleanup_warning: Option<String>,
    /// Whether this stage's changes have been merged to the merge point.
    ///
    /// Semantics vary by completion mode:
    /// - **Normal completion**: `true` only after successful git merge
    /// - **`--no-verify` completion**: merge is skipped entirely, remains `false`
    /// - **`--force-unsafe` completion**: follows `--assume-merged` flag:
    ///   - With `--assume-merged`: set to `true` (assumes manual merge)
    ///   - Without `--assume-merged`: remains `false` (manual merge needed)
    ///
    /// Dependent stages only transition to `Queued` when dependencies have BOTH
    /// `status == Completed` AND `merged == true`. This ensures dependents can
    /// use the merge point as their base, containing all dependency work.
    #[serde(default)]
    pub merged: bool,
    /// Whether `merged` was asserted by an operator through
    /// `loom stage complete --force-unsafe --assume-merged` rather than set
    /// by a merge loom performed. Written on every `--force-unsafe`
    /// completion, so a later one without the flag resets it with `merged`;
    /// merges loom performs never touch it.
    #[serde(default)]
    pub merge_assumed: bool,
    /// Whether stage has unresolved merge conflicts
    #[serde(default)]
    pub merge_conflict: bool,
    /// Why the merge was not advanced, and its conflict and handback state;
    /// see [`MergeRecord`].
    #[serde(flatten)]
    pub merge: MergeRecord,
    /// Goal-backward verification status
    #[serde(default)]
    pub verification_status: VerificationStatus,
    /// Stage-specific context ceiling in tokens.
    #[serde(default)]
    pub context_ceiling_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_overview: Option<bool>,
    /// Files that must exist with real implementation (not stubs)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<String>,
    /// Critical connections between components
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wiring: Vec<WiringCheck>,
    /// Runtime wiring tests (command-based integration verification)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wiring_tests: Vec<WiringTest>,
    /// Dead code detection configuration
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dead_code_check: Option<DeadCodeCheck>,
    /// Before-stage verification checks (pre-conditions)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before_stage: Vec<TruthCheck>,
    /// After-stage verification checks (post-conditions)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after_stage: Vec<TruthCheck>,
    /// Structured review requirements for integration verification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_review: Option<CodeReviewConfig>,
    /// Number of fix attempts made for this stage (acceptance/review cycles)
    #[serde(default)]
    pub fix_attempts: u32,
    /// Number of disputes filed against this stage's acceptance criteria.
    #[serde(default)]
    pub dispute_count: u32,
    /// Adjudication counters; see [`DisputeTally`].
    #[serde(flatten)]
    pub tally: DisputeTally,
    /// Failed runs and the last operator release of the stage's retry limits.
    #[serde(flatten)]
    pub retry: RetryBounds,
    /// Times the daemon has recovered this stage from a stalled session — a
    /// live agent whose heartbeat went silent far past its response budget.
    /// Bounds that recovery so a stage that stalls every attempt is handed to
    /// an operator instead of being re-queued forever. Persisted rather than
    /// held in memory so a restarted daemon cannot reset the bound and resume
    /// the loop. Owned by `event_handler::recover_hung`.
    #[serde(default)]
    pub stall_recoveries: u32,
    /// Per-stage sandbox configuration
    #[serde(default)]
    pub sandbox: StageSandboxConfig,
    /// Hint for execution mode (single agent vs team)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_mode: Option<ExecutionMode>,
    /// Maximum fix attempts allowed (None = use default of 3)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_fix_attempts: Option<u32>,
    /// Reason the stage was flagged for human review
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_reason: Option<String>,
    /// Every issue the stage has moved past, oldest first ([`StageIssue`](super::StageIssue)).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub issue_history: Vec<super::StageIssue>,
    /// Whether this stage is a bug fix that requires a regression test
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bug_fix: Option<bool>,
    /// Regression test requirement (required when bug_fix is true)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regression_test: Option<RegressionTest>,
    /// Model override for this stage (e.g., "opus", "sonnet")
    /// When set, Claude Code sessions for this stage use this model
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Reasoning effort override for this stage (e.g., "low", "medium", "high", "max")
    /// When set, Claude Code sessions for this stage use this effort level.
    /// Re-validated against `ALLOWED_REASONING_EFFORTS` on load — an invalid value
    /// persisted to disk is dropped to `None` rather than reaching the spawn command.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_persisted_reasoning_effort"
    )]
    pub reasoning_effort: Option<String>,
    /// License this stage's session for ultracode Workflow orchestration
    /// (multi-agent fan-out). Copied from the plan's StageDefinition.
    #[serde(default)]
    pub ultracode: bool,
    /// Which agent lanes this stage may spawn subagents from, in listed
    /// order (informational only). Copied from the plan's StageDefinition.
    #[serde(default)]
    pub implementers: Implementers,
    /// How long (seconds) this stage's session may go without a heartbeat before
    /// the orchestrator flags it as silent. Copied from the plan's StageDefinition;
    /// `None` means the built-in default. Resolve it through
    /// [`Stage::effective_subagent_timeout_secs`] rather than reading it directly.
    #[serde(default)]
    pub subagent_timeout_secs: Option<u64>,
    /// Skills this stage's agents need, by catalog name. Copied from the plan's StageDefinition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
    /// The plan's `loom.version`; every v2 behaviour is gated on `plan_version == 2`.
    /// A stage file written before the field existed reads as 1.
    #[serde(default = "default_plan_version")]
    pub plan_version: u32,
    /// Behavioural contracts. Copied from the plan's StageDefinition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contracts: Vec<ContractSpec>,
    /// Globs the contract session may also edit. Copied from the plan's StageDefinition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harness: Vec<String>,
    /// Reachability checks. Copied from the plan's StageDefinition.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reachable: Vec<ReachableCheck>,
    /// Files changed only through an accepted integrity review. Copied from `loom.ratchet_files`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ratchet_files: Vec<String>,
    /// One-line reason no consumer of this stage's new units exists. Copied from the plan's StageDefinition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub consumer_deferred: Option<String>,
    /// Work phases this stage has been through, oldest first; owned by `phases::record`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub phases: Vec<PhaseSpan>,
    /// Plan units and waived paths, plus the contract writer's session ID set by the daemon.
    #[serde(flatten)]
    pub unit_record: UnitRecord,
}
