//! Wire and file model of live token flow: `StatusData.tokens` and
//! `.loom/work/tokens/flow.json`.

use crate::fs::safe_read::read_bounded;
use crate::provider_data::claude::ClaudeUsage;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

pub const BUCKET_SECS: i64 = 30;
pub const STAGE_SERIES_LEN: usize = 120;
pub const PLAN_SERIES_LEN: usize = 60;
pub const RATE_BUCKETS: usize = 10;
/// Buckets an agent of unknown state counts as working for from its last tokens
/// on: the one it used them in and the next. With the newest bucket partial that
/// is 30 to 60 s. A recorded run or end overrides it (`tokens::run_state`).
pub const ACTIVE_BUCKETS: usize = 2;
pub const TOKENS_DIR: &str = "tokens";
pub const FLOW_FILE: &str = "flow.json";
pub const MAX_FLOW_BYTES: u64 = 512 * 1024;
pub const FLOW_STALE_SECS: i64 = 600;
/// Distinct (model, effort) keys one agent keeps; usage for a further key goes to `OTHER_MODEL`.
pub const MAX_MODEL_KEYS: usize = 8;
/// Entries of `TokenFlow.models`; the rest are merged into one `OTHER_MODEL` entry.
pub const MAX_MODEL_ROWS: usize = 24;
/// The model of usage read before any line named one.
pub const UNKNOWN_MODEL: &str = "unknown";
/// The key that absorbs usage past `MAX_MODEL_KEYS` or `MAX_MODEL_ROWS`.
pub const OTHER_MODEL: &str = "other";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input: u64,
    pub cache_write: u64,
    pub cache_read: u64,
    pub output: u64,
}

impl From<&ClaudeUsage> for TokenUsage {
    fn from(usage: &ClaudeUsage) -> Self {
        Self {
            input: usage.input,
            cache_write: usage.cache_creation,
            cache_read: usage.cache_read,
            output: usage.output,
        }
    }
}

impl TokenUsage {
    /// input + cache_write + output, saturating.
    pub fn fresh(&self) -> u64 {
        self.input
            .saturating_add(self.cache_write)
            .saturating_add(self.output)
    }

    /// Cost-weighted tokens times 20, exact: input 1, cache write 1.25, output 5,
    /// cache read 0.1 per token, the ratios the web dashboard's `COST_WEIGHT`
    /// uses, scaled so a sum over several usages needs no floor. u128 cannot
    /// overflow here.
    pub fn weighted_twentieths(&self) -> u128 {
        20 * u128::from(self.input)
            + 25 * u128::from(self.cache_write)
            + 100 * u128::from(self.output)
            + 2 * u128::from(self.cache_read)
    }

    /// Field-wise saturating add.
    pub fn add(&mut self, other: &TokenUsage) {
        self.input = self.input.saturating_add(other.input);
        self.cache_write = self.cache_write.saturating_add(other.cache_write);
        self.cache_read = self.cache_read.saturating_add(other.cache_read);
        self.output = self.output.saturating_add(other.output);
    }

    /// The ledger's cache hit: the share of `cache_read` in `cache_read + input +
    /// cache_write`, rounded half up; `None` when the input side is empty.
    pub fn cache_hit_percent(&self) -> Option<u8> {
        let input_side = self
            .cache_read
            .saturating_add(self.input)
            .saturating_add(self.cache_write);
        share_percent(self.cache_read, input_side)
    }
}

/// `part / whole` as a whole percent, rounded half up and capped at 100; `None` for an
/// empty whole.
pub fn share_percent(part: u64, whole: u64) -> Option<u8> {
    if whole == 0 {
        return None;
    }
    let doubled = part.saturating_mul(200).saturating_add(whole);
    let percent = (doubled / whole.saturating_mul(2)).min(100);
    Some(percent as u8)
}

/// A token count a source line may leave out: an absent field and a JSON
/// `null` are both 0, any other value that is not a non-negative integer is
/// `None` (the line is unreadable).
pub(super) fn optional_count(value: Option<&Value>) -> Option<u64> {
    match value {
        None | Some(Value::Null) => Some(0),
        Some(value) => value.as_u64(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AgentKind {
    Main,
    Subagent,
    Codex,
    Agy,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentFlow {
    pub id: String,
    pub kind: AgentKind,
    pub agent_type: Option<String>,
    /// The id of the agent that spawned this one; `null` unless that agent is a
    /// published subagent of the same stage and session.
    pub parent: Option<String>,
    pub model: Option<String>,
    /// The last reasoning effort the agent's transcript named; for a native
    /// codex agent without one, the effort its worker was admitted with.
    pub effort: Option<String>,
    /// For a codex agent started by a native worker: that worker's unit id.
    pub unit_id: Option<String>,
    /// Whether the agent works now (`AgentState::works_now`).
    pub active: bool,
    pub total: TokenUsage,
    pub rate: TokenUsage,
    pub series: Vec<u64>,
}

/// Tokens used with one model at one reasoning effort.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelUsage {
    pub model: String,
    pub effort: Option<String>,
    pub total: TokenUsage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageFlow {
    pub stage_id: String,
    pub total: TokenUsage,
    pub rate: TokenUsage,
    pub series: Vec<u64>,
    /// Cache hit percent per bucket, aligned with `series`; `None` for a bucket
    /// without input-side tokens.
    pub hit_series: Vec<Option<u8>>,
    /// How many of `agents` were working per bucket, aligned with `series`; the
    /// newest value counts the `active` ones.
    pub live_series: Vec<u32>,
    pub agents: Vec<AgentFlow>,
}

/// How many agents of each kind are working in each bucket, oldest bucket
/// first, by the rule of `tokens::run_state`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkingCounts {
    pub main: Vec<u32>,
    pub subagent: Vec<u32>,
    pub codex: Vec<u32>,
    pub agy: Vec<u32>,
}

/// Concurrent agents across the plan so far, excluding idle intervals from the mean.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct RunConcurrency {
    pub peak: u32,
    pub mean_while_working: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlanFlow {
    pub total: TokenUsage,
    pub rate: TokenUsage,
    pub series: Vec<u64>,
    /// Agents working per bucket over every stage, as long as and aligned with
    /// `series`; the newest values count the `active` agents.
    pub working: WorkingCounts,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub concurrency: Option<RunConcurrency>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QuotaProvider {
    Claude,
    Codex,
    Agy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaLeft {
    pub provider: QuotaProvider,
    pub minutes_left: Option<u32>,
    pub lasts_to_reset: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TokenFlow {
    pub observed_at: i64,
    pub bucket_secs: i64,
    pub plan: PlanFlow,
    pub stages: Vec<StageFlow>,
    /// Plan-wide totals per (model, effort), largest cost-weighted total first, at most
    /// `MAX_MODEL_ROWS` entries.
    pub models: Vec<ModelUsage>,
    pub quota_left: Vec<QuotaLeft>,
    pub unreadable_lines: u64,
}

/// `<work_root>/tokens/flow.json`.
pub fn flow_path(work_root: &Path) -> PathBuf {
    work_root.join(TOKENS_DIR).join(FLOW_FILE)
}

/// The last written flow, or `None` for missing, symlinked (the file or the
/// `tokens` directory), non-regular, oversized, unreadable, or invalid files.
/// `read_bounded` opens no-follow and non-blocking and checks the type and size
/// of the opened file, so a FIFO put in its place never blocks the caller.
/// Never panics or logs.
pub fn read_flow(work_root: &Path) -> Option<TokenFlow> {
    let bytes = read_bounded(
        &work_root.join(TOKENS_DIR),
        Path::new(FLOW_FILE),
        MAX_FLOW_BYTES as usize,
    )
    .ok()?;
    serde_json::from_slice(&bytes).ok()
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
