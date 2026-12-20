//! The `GET /api/statistics` payload, mirrored by `web/src/api/statistics.ts`.
//!
//! Every field is public and always serialized (an `Option` as `null`), and an unknown
//! key is refused on read.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::plan_stats::ModelStats;
use crate::tokens::TokenUsage;

/// Everything the statistics page computes its figures from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlobalStats {
    pub schema_version: u32,
    pub generated_at: DateTime<Utc>,
    /// Newest first by `ended_at`, at most [`super::MAX_PLANS`].
    pub plans: Vec<PlanDigest>,
    /// The archive held more records than [`super::MAX_PLANS`].
    pub truncated: bool,
    pub skipped: Skipped,
    /// In the order `claude`, `codex`, `agy`; a provider without a point is left out.
    pub quota: Vec<QuotaSeries>,
    /// Sorted by `(at, project, trigger, model)`.
    pub upkeep: Vec<UpkeepRow>,
}

/// Archive files that gave no record, and series left out of records that were kept.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skipped {
    pub unreadable: u32,
    pub oversize: u32,
    pub unsupported: u32,
    /// Plans carried with `working` null although their record has a series: unsound, longer
    /// than one plan may take, or past the payload's cell budget.
    pub working: u32,
}

/// One finished plan, its stages cut into hours.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanDigest {
    pub plan_id: String,
    pub plan_name: String,
    pub project: Option<String>,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub wall_secs: i64,
    pub execution_secs: i64,
    pub stages: Vec<StageDigest>,
    pub models: Vec<ModelStats>,
    /// Agents working over the run on the payload's shared grid; null when the record has no
    /// series or it was left out (counted in [`Skipped::working`]).
    pub working: Option<WorkingCells>,
}

/// How many agents of each kind worked in each cell of the shared grid: four columns of the
/// same length, never empty. A cell holds the most agents any recorded bucket overlapping it
/// had, so counts of one plan are maxima and never sums; counts of different plans add.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkingCells {
    /// UTC epoch second at which the first cell begins, a multiple of `cell_secs`.
    pub start: i64,
    /// Always [`super::working::WORKING_CELL_SECS`].
    pub cell_secs: i64,
    pub main: Vec<u32>,
    pub subagent: Vec<u32>,
    pub codex: Vec<u32>,
    pub agy: Vec<u32>,
}

/// One stage: its tokens and where its phase time fell.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageDigest {
    pub stage_type: String,
    pub status: String,
    pub execution_secs: i64,
    pub tokens: TokenUsage,
    /// The column sums of `hours`.
    pub phase_secs: PhaseSecs,
    /// `(start of a UTC hour in epoch seconds, seconds inside it per phase in the order
    /// contract, executing, adjudication, retry, waiting)`, ascending, never empty.
    pub hours: Vec<(i64, [i64; 5])>,
}

/// Seconds per phase.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PhaseSecs {
    pub contract: i64,
    pub executing: i64,
    pub adjudication: i64,
    pub retry: i64,
    pub waiting: i64,
}

/// One provider's account-wide readings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuotaSeries {
    pub provider: String,
    /// The plan label of the newest reading.
    pub plan: Option<String>,
    /// Ascending by `at`.
    pub points: Vec<QuotaPoint>,
}

/// The highest reading of one window in one UTC hour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuotaPoint {
    pub at: i64,
    /// `five-hour` or `seven-day`.
    pub window: String,
    pub used_percent: f64,
    /// The first point of a new reset period.
    pub reset: bool,
}

/// Tokens one project spent rebuilding summaries in one UTC hour.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpkeepRow {
    pub project: String,
    /// Start of the UTC hour, epoch seconds.
    pub at: i64,
    pub trigger: String,
    pub model: Option<String>,
    pub tokens: TokenUsage,
}
