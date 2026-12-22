//! The one full `Stage` literal; every other constructor starts from it.

use super::checks::default_plan_version;
use super::dispute_budgets::DisputeTally;
use super::implementers::Implementers;
use super::merge_block::MergeRecord;
use super::retry_bounds::RetryBounds;
use super::units::UnitRecord;
use super::{Stage, StageStatus, StageType};

impl Default for Stage {
    #[rustfmt::skip]
    fn default() -> Self {
        Self {
            // Identity
            id: String::new(), name: String::new(), description: None, summary: None,
            // Scheduling
            status: StageStatus::WaitingForDeps, dependencies: Vec::new(), parallel_group: None,
            acceptance: Vec::new(), setup: Vec::new(), files: Vec::new(),
            stage_type: StageType::default(), plan_id: None, worktree: None, session: None,
            held: false, parent_stage: None, child_stages: Vec::new(),
            // Timing
            created_at: chrono::Utc::now(), updated_at: chrono::Utc::now(), completed_at: None,
            started_at: None, duration_secs: None, execution_secs: None, attempt_started_at: None,
            // Close reason, auto-merge, working directory, retries
            close_reason: None, auto_merge: None, working_dir: Some(".".to_string()),
            retry_count: 0, max_retries: None, last_failure_at: None, failure_info: None,
            // Merge
            resolved_base: None, base_branch: None, base_merged_from: Vec::new(),
            outputs: Vec::new(), completed_commit: None, cleanup_warning: None, merged: false,
            merge_assumed: false, merge_conflict: false, merge: MergeRecord::default(),
            // Checks
            verification_status: Default::default(), context_ceiling_tokens: None,
            plan_overview: None, artifacts: Vec::new(), wiring: Vec::new(),
            wiring_tests: Vec::new(), dead_code_check: None, before_stage: Vec::new(),
            after_stage: Vec::new(),
            // Review, disputes, sandbox, execution mode, bug fix
            code_review: None, fix_attempts: 0, dispute_count: 0, tally: DisputeTally::default(),
            retry: RetryBounds::default(),
            stall_recoveries: 0, sandbox: Default::default(), execution_mode: None,
            max_fix_attempts: None, review_reason: None, issue_history: Vec::new(), bug_fix: None,
            regression_test: None,
            // Execution
            model: None, reasoning_effort: None, ultracode: false,
            implementers: Implementers::default(), subagent_timeout_secs: None,
            // Plan
            skills: Vec::new(), plan_version: default_plan_version(), contracts: Vec::new(),
            harness: Vec::new(), reachable: Vec::new(), ratchet_files: Vec::new(),
            consumer_deferred: None, phases: Vec::new(),
            unit_record: UnitRecord::default(),
        }
    }
}

/// Built-in per-[`StageType`] model and reasoning-effort defaults.
///
/// This is the LAST tier of a four-tier resolution chain, in precedence
/// order: a stage's own `model`/`reasoning_effort` plan fields, then
/// `.loom/work/config.toml`'s `[models]` section, then `~/.loom/config.toml`'s
/// `[models]` section, then the built-ins below.
/// [`crate::fs::work_dir::resolve_stage_model_effort`] is the single place
/// that walks the whole chain. A stage should OMIT `model`/`reasoning_effort`
/// so the configured tiers apply — it sets them only as a deliberate
/// per-stage override, not as the default path plans should take.
///
/// Every implementation stage's MAIN AGENT is an orchestrator: it reads
/// context, plans the work, and delegates implementation to subagents (haiku
/// workers for extremely simple or highly detailed pieces, codex terra/sol
/// workers for well-specified pieces (gpt-6-luna for mechanical work only; gpt-6.3-astra after a lower tier failed or on explicit request), sonnet workers
/// for open-ended exploration or iteration on failing tests, opus workers only for
/// architecture across modules, new algorithms, concurrency and distributed
/// systems, security-sensitive code, and bugs of unknown cause). Model
/// choice for the actual implementation work happens at the subagent level,
/// not here. The one exception is knowledge-distill: a single-agent sonnet
/// pass over memories that are already compact summaries — no subagents.
impl StageType {
    /// Fallback model when neither a plan field nor a config tier sets one.
    pub fn default_model(&self) -> &'static str {
        match self {
            // Knowledge bootstrap delegates reading to `Explore` subagents
            // and writes its findings through the CLI.
            StageType::Knowledge => "opus",
            // Distillation makes a linear pass over compact stage memories
            // to curate permanent knowledge.
            StageType::KnowledgeDistill => "sonnet",
            // The main session decomposes the work, briefs subagents, and
            // runs the gate. The subagents carry their own effort settings.
            StageType::Standard => "sonnet",
            // Integration-verify coordinates the final gate. The prober
            // and first-round reviewers default to opus through their own settings.
            StageType::IntegrationVerify => "opus",
        }
    }

    /// Fallback reasoning effort when neither a plan field nor a config tier sets one.
    pub fn default_reasoning_effort(&self) -> &'static str {
        match self {
            // `Explore` subagents read the tree, and the main session
            // synthesizes their findings and writes them through the CLI.
            StageType::Knowledge => "medium",
            // Distillation makes a linear pass over compact stage memories.
            StageType::KnowledgeDistill => "medium",
            // The main session coordinates code review and functional verification.
            // The prober and first-round reviewers default to opus through their own settings.
            StageType::IntegrationVerify => "high",
            // The main session decomposes the work, briefs subagents, and
            // runs the gate. The subagents carry their own effort settings.
            StageType::Standard => "medium",
        }
    }
}
