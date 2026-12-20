//! Wire types for pressure test configuration and progress.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::tokens::TokenUsage;

pub mod disabled_reason {
    pub const READ_ONLY: &str = "The server is in read-only mode.";
    pub const NOT_HOLDER: &str = "Another browser holds authoring.";
    pub const RUNNING: &str = "A pressure test is already running.";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PressureOptions {
    pub available: bool,
    pub disabled_reason: Option<String>,
    /// Why a run would be Claude-only; `None` when Codex is ready.
    pub codex_missing: Option<String>,
    /// Why no run would include the agy review; `None` when agy is ready.
    pub agy_missing: Option<String>,
    pub plans: Vec<String>,
    pub defaults: PressureSlots,
    pub claude_models: Vec<String>,
    pub claude_efforts: Vec<String>,
    pub codex_models: Vec<String>,
    pub codex_efforts: Vec<String>,
    pub agy_models: Vec<String>,
    /// The efforts each agy model offers, keyed by model.
    pub agy_efforts: BTreeMap<String, Vec<String>>,
    pub running: bool,
    /// A run would pause at least one live chat of a feature (its room stays open); a session
    /// outside a feature ends instead and does not count.
    pub pauses_chats: bool,
    /// The persisted configuration block every planning launch waits on, for every browser.
    pub config_block: Option<PressureConfigBlock>,
}

/// A Codex configuration change (or one that could not be checked) waiting for the holder.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PressureConfigBlock {
    pub reason: String,
    pub changed: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PressureSlots {
    pub rounds: u32,
    pub claude_model: String,
    pub claude_effort: String,
    pub codex_model: String,
    pub codex_effort: String,
    pub agy_model: String,
    pub agy_effort: String,
    pub address_model: String,
    pub address_effort: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PressureStart {
    pub plan: String,
    #[serde(flatten)]
    pub slots: PressureSlots,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PressureStepKind {
    ClaudePressure,
    Codex,
    Agy,
    ClaudeAddress,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StepState {
    Running,
    Done,
    Failed,
    Stopped,
    /// A `/address` step that did not run: no reviewer wrote a review.
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodexState {
    Running,
    ReviewWritten,
    NoReview,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct CodexStatus {
    pub model: String,
    pub state: CodexState,
    pub report_path: Option<String>,
    pub log_tail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgyState {
    Running,
    ReviewWritten,
    NoReview,
    Failed,
}

/// The agy review of one round; loom writes its report from the answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct AgyStatus {
    pub model: String,
    pub state: AgyState,
    pub report_path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PressureStepView {
    pub round: u32,
    pub kind: PressureStepKind,
    pub session_id: Option<String>,
    pub model: String,
    pub effort: String,
    pub state: StepState,
    pub started_ms: u64,
    pub ended_ms: Option<u64>,
    pub tokens: Option<TokenUsage>,
    pub codex: Option<CodexStatus>,
    pub agy: Option<AgyStatus>,
    pub edits: Vec<String>,
    /// A Claude step's closing reply as markdown, cut to a bounded length; set when it ends.
    pub reply: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunEndKind {
    Recorded,
    Stopped,
    Failed,
    Interrupted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PressureEnd {
    pub kind: RunEndKind,
    pub by: Option<String>,
    pub step: Option<String>,
    pub reason: Option<String>,
    pub line: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub struct PressureRunView {
    pub plan: String,
    pub rounds: u32,
    /// Whether the Codex review is part of this run; fixed when the run is accepted.
    pub codex: bool,
    /// Whether the agy review is part of this run; fixed when the run is accepted.
    pub agy: bool,
    pub round: u32,
    pub step: PressureStepKind,
    pub started_ms: u64,
    pub tokens_total: u64,
    pub steps: Vec<PressureStepView>,
    pub ended: Option<PressureEnd>,
}
