//! Stage kinds, execution policy, checks, and outputs.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Type of stage for specialized handling.
///
/// Use this to distinguish between knowledge-gathering stages and standard
/// implementation stages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StageType {
    /// Standard implementation stage
    #[default]
    Standard,
    /// Knowledge-gathering stage (e.g., knowledge-bootstrap)
    /// Can use both `loom memory` and `loom knowledge` commands
    Knowledge,
    /// Integration verification stage (e.g., integration-verify)
    /// Can use `loom memory`; its sandbox denies the knowledge directory and completion rejects a diff that touches it (curation belongs to knowledge-distill)
    IntegrationVerify,
    /// Knowledge distillation stage (runs after integration-verify)
    /// Reads all stage memories and curates into permanent knowledge.
    /// This is a WORKTREE stage — NOT a Knowledge stage. It gets a branch
    /// and merge like Standard/IntegrationVerify.
    KnowledgeDistill,
}

/// Hint for how the stage should be executed.
///
/// This is an advisory field for orchestration tooling:
/// - `Single`: Default mode, single agent executes the stage
/// - `Team`: Stage benefits from coordinated multi-agent work
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ExecutionMode {
    /// Single agent executes the stage (default)
    #[default]
    Single,
    /// Coordinated multi-agent team execution
    Team,
}

/// Claude Code permission mode controlling default tool-approval behavior.
///
/// Serialized as kebab-case in YAML (`accept-edits`, `bypass-permissions`) but
/// emitted to Claude Code's `settings.json` as camelCase via
/// [`PermissionMode::as_settings_value`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PermissionMode {
    /// Prompt for every action requiring approval.
    Default,
    /// Auto-accept Edit/Write operations on session-owned files.
    AcceptEdits,
    /// Auto-accept any action Claude's heuristics deem safe.
    Auto,
    /// Plan-only mode — propose changes without executing them.
    Plan,
    /// Bypass all permission prompts.
    BypassPermissions,
}

impl PermissionMode {
    /// Return the camelCase string Claude Code expects in `settings.json`
    /// under `permissions.defaultMode`.
    pub fn as_settings_value(self) -> &'static str {
        match self {
            PermissionMode::Default => "default",
            PermissionMode::AcceptEdits => "acceptEdits",
            PermissionMode::Auto => "auto",
            PermissionMode::Plan => "plan",
            PermissionMode::BypassPermissions => "bypassPermissions",
        }
    }
}

/// Success criteria for wiring tests.
///
/// Defines how to determine if a wiring test passed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuccessCriteria {
    /// Expected exit code (default: 0)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    /// Strings that must appear in stdout
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stdout_contains: Vec<String>,
    /// Strings that must NOT appear in stdout
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stdout_not_contains: Vec<String>,
    /// Strings that must appear in stderr
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stderr_contains: Vec<String>,
    /// Whether stderr must be empty
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stderr_empty: Option<bool>,
}

/// Wiring test to verify component integration.
///
/// Unlike WiringCheck (grep-based pattern matching), WiringTest runs
/// actual commands to verify runtime behavior of component connections.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WiringTest {
    /// Human-readable name for this test
    pub name: String,
    /// Shell command to execute
    pub command: String,
    /// Success criteria for this test
    #[serde(default)]
    pub success_criteria: SuccessCriteria,
    /// Human-readable description of what this test verifies
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Configuration for dead code detection.
///
/// Runs a command and checks output for patterns indicating dead code.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DeadCodeCheck {
    /// Command to run for dead code detection (e.g., "cargo build --message-format=json")
    pub command: String,
    /// Patterns in output that indicate dead code (e.g., "warning: unused")
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fail_patterns: Vec<String>,
    /// Patterns to ignore (e.g., "allowed_unused_function")
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ignore_patterns: Vec<String>,
}

/// Regression test requirement for bug-fix stages.
///
/// When a stage is marked as `bug_fix: true`, a regression test must be defined
/// to verify the fix is actually tested and won't regress.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegressionTest {
    /// Path to the test file (relative to working_dir)
    pub file: String,
    /// Patterns that must appear in the test file content
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub must_contain: Vec<String>,
}

/// Allowed values for `reasoning_effort` on a stage: the set Claude Code accepts on its CLI.
/// A new value needs a matching change in `launch/mod.rs`, which passes it as `--effort <value>`.
pub const ALLOWED_REASONING_EFFORTS: &[&str] = &["low", "medium", "high", "xhigh", "max"];

/// A structured output from a completed stage that can be passed to dependent stages.
///
/// Outputs allow stages to communicate computed values, discovered paths, or
/// configuration decisions to downstream stages via signals.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct StageOutput {
    /// Unique key for this output within the stage (e.g., "jwt_secret_location")
    pub key: String,
    /// The output value (can be string, number, boolean, array, or object)
    pub value: Value,
    /// Human-readable description of what this output represents
    pub description: String,
}
