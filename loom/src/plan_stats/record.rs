//! The finished-plan record: what the plan overview shows and the archive keeps.
//!
//! The field names are the wire contract of `web/src/api/schema.ts`
//! (`planStatsSchema`): every field is public, nullable values serialize as an
//! explicit `null`, and an unknown key is refused on read.

use anyhow::Context;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::models::stage::phases::PhaseSpan;
use crate::tokens::working::halve_max;
use crate::tokens::TokenUsage;

/// Oldest `schema_version` this build reads (operator decision, 2026-12-20).
pub const OLDEST_READABLE_VERSION: u32 = 1;

/// The `schema_version` this build writes; it reads this one and every one
/// from [`OLDEST_READABLE_VERSION`].
pub const SCHEMA_VERSION: u32 = 2;

/// Largest encoded record a read accepts and a publish writes. The status frame
/// that carries a record is capped at 2 MiB (`daemon/wire.rs`), so a record of
/// this size always fits a frame on its own.
pub const MAX_RECORD_BYTES: usize = 1024 * 1024;

/// One finished plan: wall and execution time, token totals, one row per stage
/// and one per (model, effort, lane).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanStatsRecord {
    pub schema_version: u32,
    /// `<init UTC %Y%m%dT%H%M%SZ>-<source slug>-<run uuid>`, fixed when the plan
    /// is initialized; the archive file is named after it.
    pub plan_id: String,
    pub plan_name: String,
    /// The project the run belongs to, as `planning::runtime::project_name`
    /// gives it; absent when the root could not be resolved, and optional on read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub wall_secs: i64,
    /// Sum of the stages' execution counters; above `wall_secs` when stages ran
    /// in parallel.
    pub execution_secs: i64,
    pub totals: TokenUsage,
    pub stages: Vec<StageStats>,
    pub models: Vec<ModelStats>,
    /// Language kinds detected in the project at plan finish, sorted, no
    /// duplicates; an empty list when none was detected; `None` when the record
    /// predates the field, the project root is unknown, or the project scan hit
    /// a limit before detecting any. Detection stops at the project profile's
    /// entry and depth limits (`ProjectProfile::truncated`), so a list may miss
    /// a language found only past them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<String>>,
    /// Agents working over the run; absent when the run left no token
    /// evidence, and optional on read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working: Option<WorkingStats>,
    /// What ready stages and ready workers waited for room, and the units that started on
    /// another provider; absent in a record written before the field existed, and when
    /// `config.toml` or `waits.json` could not be read at plan finish; optional on read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waits: Option<WaitStats>,
    /// Native units of the run whose children's token figures the provider did not report;
    /// absent when there are none, and optional on read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub native_children_unreported: Option<u64>,
}

/// Wait and shift totals recorded over one run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitStats {
    /// Stages that were ready and waited for the stages-at-once ceiling.
    pub stages: WaitSum,
    pub claude: ProviderWaitStats,
    pub codex: ProviderWaitStats,
    pub agy: ProviderWaitStats,
}

/// Wait and shift totals for one provider over a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderWaitStats {
    /// Ready workers of this provider held by a working limit set after a throttle.
    pub behind_limit: WaitSum,
    /// Ready workers of this provider held by a ceiling the user set.
    pub behind_ceiling: WaitSum,
    /// Units that left this provider for another one: its quota showed a leading signal,
    /// it had no room, its lane was unavailable.
    pub shifted_leading: u64,
    pub shifted_no_room: u64,
    pub shifted_unavailable: u64,
}

/// Cumulative seconds waited and number of wait episodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WaitSum {
    pub secs: u64,
    pub count: u64,
}

/// How many agents of each kind worked in each bucket of a run: four arrays
/// of the same length from the first bucket with a working agent to the last.
/// A bucket is `bucket_secs` long and the first begins at `start`; an agent
/// works in a bucket when it used tokens in it or in the two minutes before.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkingStats {
    /// UTC epoch second at which the first bucket begins.
    pub start: i64,
    /// 30, or a multiple of it when adjacent buckets were merged to fit
    /// [`MAX_RECORD_BYTES`]; a merged bucket holds the maximum of its parts.
    pub bucket_secs: i64,
    pub main: Vec<u32>,
    pub subagent: Vec<u32>,
    pub codex: Vec<u32>,
    /// Absent from version 1 records; padded with zeros on read.
    #[serde(default)]
    pub agy: Vec<u32>,
}

impl WorkingStats {
    /// Merges adjacent buckets by maximum: half as many, twice as long.
    pub(super) fn coarsen(&mut self) {
        halve_max(&mut self.main);
        halve_max(&mut self.subagent);
        halve_max(&mut self.codex);
        halve_max(&mut self.agy);
        self.bucket_secs = self.bucket_secs.saturating_mul(2);
    }

    /// Buckets in each array.
    pub(super) fn len(&self) -> usize {
        self.main.len()
    }
}

/// One stage of the plan, as its persisted state left it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageStats {
    pub id: String,
    pub name: String,
    /// The stage type's serialized name, e.g. `standard`.
    pub stage_type: String,
    /// The stage status's serialized name, e.g. `completed` or `skipped`.
    pub status: String,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub execution_secs: i64,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub phases: Vec<PhaseSpan>,
    pub tokens: TokenUsage,
    /// Well-formed review rounds recorded for the stage, scoped rounds included;
    /// `None` when the record predates the field or the stage's review store
    /// could not be read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_rounds: Option<u32>,
    /// The stage's verification host jobs; absent when it had no counted run,
    /// and optional on read.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gates: Option<GateStats>,
}

/// What a stage's verification host jobs cost.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateStats {
    pub runs: u32,
    /// Runs whose state is not `passed`.
    pub failed: u32,
    pub wall_secs: i64,
    /// Runs with no prior results record.
    #[serde(default)]
    pub runs_first: u32,
    /// Runs that checked a changed tree against a prior results record.
    #[serde(default)]
    pub runs_continued: u32,
    /// Integration-verify completion runs that executed every criterion on an unconfirmed tree.
    #[serde(default)]
    pub runs_confirming: u32,
    /// Runs forced to execute every selected criterion.
    #[serde(default)]
    pub runs_forced: u32,
    /// Runs answered from a recorded result without executing.
    #[serde(default)]
    pub runs_answered: u32,
    /// Total whole seconds runs waited between queueing and start.
    #[serde(default)]
    pub wait_secs: i64,
    pub criteria_run: u32,
    pub criteria_cached: u32,
    /// Acceptance outcomes held from an earlier run outside answered jobs.
    #[serde(default)]
    pub criteria_held: u32,
    /// Acceptance outcomes reported from an answered job.
    #[serde(default)]
    pub criteria_answered: u32,
    /// Whole seconds (rounded down) spent executing criteria that already held a pass.
    #[serde(default)]
    pub held_pass_secs: i64,
    /// Executed acceptance criteria rerun for failed tests by name.
    #[serde(default)]
    pub reruns_by_name: u32,
    /// Total failed tests rerun by name across those criteria.
    #[serde(default)]
    pub tests_by_name: u32,
    /// Criteria executed whole in a continued run; also counts criteria with no earlier result because the history line cannot tell the two apart.
    #[serde(default)]
    pub reruns_whole: u32,
    /// Reruns by name that rested on an unproven parser; `None` in a record written before the counter existed, which is "not recorded" and never zero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reruns_unproven: Option<u32>,
    /// The acceptance criteria with the most total time, descending.
    pub slowest: Vec<GateCriterion>,
    /// Reads the retired `criteria_kept` key of a record written before run classes and is never written (operator decision, 2026-12-20).
    #[serde(default, skip_serializing, rename = "criteria_kept")]
    pub retired_kept: Option<u32>,
}

impl GateStats {
    /// False when the record counted runs and no run class: a record written
    /// before run classes existed, whose new counters were never recorded and
    /// read as zero, rather than a recorded zero.
    pub fn has_run_classes(&self) -> bool {
        if self.runs == 0 {
            return true;
        }
        self.runs_first
            .saturating_add(self.runs_continued)
            .saturating_add(self.runs_confirming)
            .saturating_add(self.runs_forced)
            .saturating_add(self.runs_answered)
            > 0
    }
}

/// One acceptance criterion's time over a stage's gate runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateCriterion {
    /// `acceptance-<n>`; never the command.
    pub label: String,
    pub secs: i64,
    /// Timed executions of the command.
    pub runs: u32,
}

/// Usage of one model at one reasoning effort on one lane.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelStats {
    pub model: String,
    pub effort: Option<String>,
    /// `claude`, `codex` or `agy`.
    pub lane: String,
    /// Distinct agents that used tokens here.
    pub agents: u32,
    pub tokens: TokenUsage,
}

impl PlanStatsRecord {
    /// The record as the pretty JSON the archive and the current copy hold.
    pub(super) fn to_json(&self) -> anyhow::Result<Vec<u8>> {
        serde_json::to_vec_pretty(self).context("cannot encode the plan stats record")
    }

    /// Parse a stored record, refusing a schema version outside
    /// [`OLDEST_READABLE_VERSION`]..=[`SCHEMA_VERSION`].
    ///
    /// The file is never rewritten. An older record is returned in the current
    /// shape with `working.agy` padded with zeros and `schema_version` set to
    /// [`SCHEMA_VERSION`], because the web schema validates the same record
    /// (`web/src/api/schema.ts`, `planStatsSchema`, `schema_version: z.literal(2)`,
    /// reached through `/api/statistics/plans/<id>`) and normalizing on read
    /// keeps that schema strict.
    pub(super) fn from_json(bytes: &[u8]) -> anyhow::Result<Self> {
        let mut record: Self =
            serde_json::from_slice(bytes).context("cannot parse the plan stats record")?;
        anyhow::ensure!(
            (OLDEST_READABLE_VERSION..=SCHEMA_VERSION).contains(&record.schema_version),
            "plan stats schema version {} is not {SCHEMA_VERSION}",
            record.schema_version
        );
        if let Some(working) = record.working.as_mut() {
            let len = [
                working.main.len(),
                working.subagent.len(),
                working.codex.len(),
                working.agy.len(),
            ]
            .into_iter()
            .max()
            .unwrap_or(0);
            working.agy.resize(len, 0);
        }
        record.schema_version = SCHEMA_VERSION;
        Ok(record)
    }

    /// Stages whose persisted status is `completed`.
    pub fn completed_count(&self) -> usize {
        self.stages
            .iter()
            .filter(|s| s.status == "completed")
            .count()
    }

    /// Stages whose persisted status is `skipped`.
    pub fn skipped_count(&self) -> usize {
        self.stages.iter().filter(|s| s.status == "skipped").count()
    }
}

/// Fresh plus cache-read tokens, saturating: the "all tokens" figure.
pub fn all_tokens(usage: &TokenUsage) -> u64 {
    usage.fresh().saturating_add(usage.cache_read)
}
