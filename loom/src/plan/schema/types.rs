//! Plan YAML schema type definitions

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use super::types_v2::{
    deserialize_consumer_deferred, deserialize_reasoning_effort, deserialize_stage_model,
    ProvisionEntry, RegeneratedPath,
};
use crate::models::stage::shared_fields::declares_goal_checks;

/// Shared stage and sandbox types used by the plan schema.
pub use crate::models::stage::{
    AcceptanceCriterion, CommandConfinement, DeadCodeCheck, FilesystemConfig, Implementer,
    Implementers, Lane, LinuxConfig, NetworkConfig, PermissionMode, RegressionTest, RiskClass,
    StageSandboxConfig, SuccessCriteria, TruthCheck, UnitFacts, UnitSpec, WaivedPath, WiringCheck,
    WiringTest,
};
pub use crate::plan::schema::types_v2::{ContractSpec, ReachableCheck};

/// Plan-level sandbox configuration (defaults for all stages)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandboxConfig {
    /// Whether sandboxing is enabled (default: true)
    #[serde(default = "default_sandbox_enabled")]
    pub enabled: bool,

    /// Automatically allow sandbox permissions when stage starts (default: true)
    #[serde(default = "default_auto_allow")]
    pub auto_allow: bool,

    /// Allow agents to escape sandbox with explicit commands (default: false)
    #[serde(default)]
    pub allow_unsandboxed_escape: bool,

    /// Commands excluded from sandboxing (e.g., "loom" CLI)
    #[serde(default)]
    pub excluded_commands: Vec<String>,

    /// Filesystem access restrictions
    #[serde(default)]
    pub filesystem: FilesystemConfig,

    /// Network access restrictions
    #[serde(default)]
    pub network: NetworkConfig,

    /// Linux-specific configuration
    #[serde(default)]
    pub linux: LinuxConfig,

    /// Plan-level Claude Code permission-mode override.
    /// When unset, the stage type's default applies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub permission_mode: Option<PermissionMode>,

    /// How plan-authored commands (acceptance, setup, truth checks, wiring
    /// tests, dead-code checks, baseline commands) are confined when loom
    /// executes them. Default: `confined`.
    #[serde(default)]
    pub command_confinement: CommandConfinement,
}

impl Default for SandboxConfig {
    fn default() -> Self {
        Self {
            enabled: default_sandbox_enabled(),
            auto_allow: default_auto_allow(),
            allow_unsandboxed_escape: false,
            excluded_commands: Vec::new(),
            filesystem: FilesystemConfig::default(),
            network: NetworkConfig::default(),
            linux: LinuxConfig::default(),
            permission_mode: None,
            command_confinement: CommandConfinement::default(),
        }
    }
}

// Default value functions for serde (used by SandboxConfig below)
fn default_sandbox_enabled() -> bool {
    true
}

fn default_auto_allow() -> bool {
    true
}

/// Configuration for structured code review in integration-verify stages and
/// in the sole standard stage of a plan that has none.
///
/// Declares review dimensions that the agents of such a stage must address.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodeReviewConfig {
    /// Review dimensions to cover (e.g., "security", "architecture", "testing", "wiring")
    #[serde(default)]
    pub dimensions: Vec<String>,
    /// Whether all dimensions must be explicitly covered (default: true)
    #[serde(default = "default_require_all")]
    pub require_all: bool,
}

fn default_require_all() -> bool {
    true
}

/// Stage type for specialized handling, defined in `crate::models::stage`.
pub use crate::models::stage::StageType;

/// Execution mode hint defined in `crate::models::stage`.
pub use crate::models::stage::ExecutionMode;

/// Root structure of the loom metadata block
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoomMetadata {
    pub loom: LoomConfig,
}

/// Main loom configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoomConfig {
    pub version: u32,
    #[serde(default)]
    pub auto_merge: Option<bool>,
    /// Plan-level sandbox configuration (defaults for all stages)
    #[serde(default)]
    pub sandbox: SandboxConfig,
    /// Plan-level adjudication configuration (autonomous criteria amendment
    /// limits). When omitted, defaults apply via [`AdjudicationConfig::default`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adjudication: Option<AdjudicationConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_ceiling_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent_ceiling_tokens: Option<u32>,
    /// Files a stage changes only through an accepted integrity review; copied onto every `Stage`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ratchet_files: Vec<String>,
    /// Commands the daemon runs on the host in each stage worktree before a session spawns.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub provision: Vec<ProvisionEntry>,
    /// Generated paths and the command that rewrites each set.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regenerated: Vec<RegeneratedPath>,
    pub stages: Vec<StageDefinition>,
}

/// Plan-level adjudication / amendment configuration.
///
/// Caps runtime amendments applied to a single stage before human intervention
/// is required — absolute, enforced by [`crate::plan::amendment::apply_amendment`].
/// Default 10, not 3: fixes land one dispute at a time, so a multi-fix plan
/// isn't sent to a human part-way through.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AdjudicationConfig {
    /// Absolute cap on amendments per stage. Default 10.
    #[serde(default = "default_max_amendments_per_stage")]
    pub max_amendments_per_stage: u32,
}

impl Default for AdjudicationConfig {
    fn default() -> Self {
        Self {
            max_amendments_per_stage: default_max_amendments_per_stage(),
        }
    }
}

fn default_max_amendments_per_stage() -> u32 {
    10
}

/// Stage definition from plan metadata
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    /// Human-facing summary shown by the dashboard; `description` stays the agent brief.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(default)]
    pub dependencies: Vec<String>,
    #[serde(default)]
    pub parallel_group: Option<String>,
    #[serde(default)]
    pub acceptance: Vec<AcceptanceCriterion>,
    #[serde(default)]
    pub setup: Vec<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub auto_merge: Option<bool>,
    /// Working directory for acceptance criteria, relative to worktree root.
    /// REQUIRED field - forces explicit choice of execution directory.
    /// Use "." for worktree root, or a subdirectory like "loom".
    pub working_dir: String,
    /// Type of stage for specialized handling (e.g., knowledge vs standard).
    /// `None` means the field was omitted from the plan — [`detect_stage_type`]
    /// then falls back to the id/name heuristic. `Some(_)` is the plan
    /// author's explicit, final answer: it is never second-guessed by the
    /// heuristic, even when the value written is `standard` (the heuristic's
    /// own eventual default) and the id/name would otherwise suggest
    /// something else.
    ///
    /// [`detect_stage_type`]: super::detect_stage_type
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage_type: Option<StageType>,
    /// Files that must exist with real implementation (not stubs)
    /// Supports glob patterns like "src/auth/*.rs"
    #[serde(default)]
    pub artifacts: Vec<String>,
    /// Critical connections between components
    #[serde(default)]
    pub wiring: Vec<WiringCheck>,
    /// Runtime wiring tests (command-based integration verification)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub wiring_tests: Vec<WiringTest>,
    /// Dead code detection configuration
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dead_code_check: Option<DeadCodeCheck>,
    /// Before-stage verification: TruthChecks that verify pre-conditions before implementation.
    /// The plan author writes checks describing the expected "before" state.
    /// Example: exit_code: 1 for a test that should fail before the feature exists.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub before_stage: Vec<TruthCheck>,
    /// After-stage verification: TruthChecks that verify post-conditions after implementation.
    /// The plan author writes checks describing the expected "after" state.
    /// Example: exit_code: 0 for a test that should pass after the feature is built.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub after_stage: Vec<TruthCheck>,
    /// Context ceiling in tokens.
    #[serde(default)]
    pub context_ceiling_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_overview: Option<bool>,
    /// Per-stage sandbox configuration (overrides plan-level defaults)
    #[serde(default)]
    pub sandbox: StageSandboxConfig,
    /// Hint for execution mode (single agent vs team)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution_mode: Option<ExecutionMode>,
    /// Whether this stage is a bug fix that requires a regression test
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bug_fix: Option<bool>,
    /// Regression test requirement (required when bug_fix is true)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regression_test: Option<RegressionTest>,
    /// Model for the main agent of this stage, one of `haiku`, `sonnet`, `opus`,
    /// or `fable`. Any other value fails when the plan is parsed.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_stage_model"
    )]
    pub model: Option<String>,
    /// Reasoning effort override for this stage. Must be one of
    /// `"low" | "medium" | "high" | "xhigh" | "max"`. Custom deserializer
    /// rejects anything else so that a malicious plan cannot smuggle a
    /// shell-injectable string (e.g. `"low; rm -rf / #"`) into the runtime
    /// where it would be appended to the Claude Code command line.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_reasoning_effort"
    )]
    pub reasoning_effort: Option<String>,
    /// Structured code review configuration (recommended for integration-verify)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_review: Option<CodeReviewConfig>,
    /// License this stage's session for ultracode Workflow orchestration
    /// (multi-agent fan-out, potentially tens of agents). Default false;
    /// per-stage opt-in keeps the cost decision explicit.
    #[serde(default)]
    pub ultracode: bool,
    /// Which agent lanes this stage may spawn subagents from; order is
    /// informational, each piece is routed by its nature and quota.
    /// Defaults to `["claude"]`; list `["codex", "claude"]` for a stage that
    /// sends straightforward work to codex while keeping Claude subagents
    /// available for the parts that call for them.
    #[serde(default)]
    pub implementers: Implementers,
    /// How long (seconds) this stage's session may go without a heartbeat before
    /// the orchestrator flags it as silent. `None` means the built-in default
    /// (`DEFAULT_HUNG_TIMEOUT_SECS`, 300s). Raise it for stages whose subagents
    /// legitimately go quiet for long stretches — a foreground codex run or a
    /// long mechanical sweep fires no PostToolUse hook while it works. The
    /// monitor warns first; continued silence can trigger bounded recovery in
    /// `orchestrator/core/event_handler/recover_hung.rs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subagent_timeout_secs: Option<u64>,
    /// Skills this stage's agents need, by catalog name; validated by `check_declared_skills`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<String>,
    /// Behavioural contracts the contract phase writes before implementation.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub contracts: Vec<ContractSpec>,
    /// Globs (relative to `working_dir`) the contract session may also edit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub harness: Vec<String>,
    /// Units that must be reachable from an entry point in the code graph.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reachable: Vec<ReachableCheck>,
    /// The one-line reason no consumer of this stage's new units exists anywhere
    /// in the plan; satisfies the cross-stage wiring coverage warning.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "deserialize_consumer_deferred"
    )]
    pub consumer_deferred: Option<String>,
    /// What this stage needs from the finished work of each dependency, keyed
    /// by the dependency's id: behaviour its tests call or output its text
    /// quotes. Asked for on a deep dependency edge. Plan metadata: the stage
    /// record that `loom init` writes does not carry it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub dependency_why: BTreeMap<String, String>,
    /// Implementation units assigned to this stage.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<UnitSpec>,
    /// Paths that name changed symbols and need no edit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub waive: Vec<WaivedPath>,
}

impl StageDefinition {
    /// Whether the stage declares any wiring, wiring test or reachability check.
    pub fn has_wiring_coverage(&self) -> bool {
        !self.wiring.is_empty() || !self.wiring_tests.is_empty() || !self.reachable.is_empty()
    }

    /// Check if this stage definition has any goal-backward verification checks defined.
    pub fn has_any_goal_checks(&self) -> bool {
        declares_goal_checks(
            &self.artifacts,
            &self.wiring,
            &self.wiring_tests,
            self.dead_code_check.as_ref(),
            self.regression_test.as_ref(),
            &self.reachable,
        )
    }
}

/// Allowed stage `reasoning_effort` values defined in `crate::models::stage`.
pub use crate::models::stage::ALLOWED_REASONING_EFFORTS;

/// Validation error with context
#[derive(Debug)]
pub struct ValidationError {
    pub message: String,
    pub stage_id: Option<String>,
}

impl std::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(id) = &self.stage_id {
            write!(f, "Stage '{}': {}", id, self.message)
        } else {
            write!(f, "{}", self.message)
        }
    }
}

impl std::error::Error for ValidationError {}
