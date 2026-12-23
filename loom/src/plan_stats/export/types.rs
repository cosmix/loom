//! The serialised export holds no `String`, path or map. A new string-valued
//! field needs an enum with an `Other` member for values outside its closed set.

use serde::Serialize;

/// Version of this export format.
pub const FORMAT_VERSION: u32 = 1;

/// Statistics from an archive of finished plans.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StatsExport {
    /// Version of the export format.
    pub format_version: u32,
    /// Binary and configuration that produced the export.
    pub exporter: Exporter,
    /// How much of the archive the export covered.
    pub archive: ExportArchive,
    /// Statistics for each readable plan, ordered by content.
    pub plans: Vec<ExportPlan>,
}

/// Environment in which the export was produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Exporter {
    /// Version of the exporting binary.
    pub loom_version: LoomVersion,
    /// Operating system family of the exporting machine.
    pub os: OsFamily,
    /// Configuration ceilings in force when exporting.
    pub ceilings: Ceilings,
}

/// Numeric core of the exporting binary's version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LoomVersion {
    /// Major version component.
    pub major: u32,
    /// Minor version component.
    pub minor: u32,
    /// Patch version component.
    pub patch: u32,
    /// Whether a prerelease or build suffix was present or the core was unreadable.
    pub development: bool,
}

/// Configuration ceilings in force when the command ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Ceilings {
    /// Maximum concurrent check commands.
    pub check_commands: u64,
}

/// Coverage of the finished-plan archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportArchive {
    /// Plans written to the export.
    pub plans: u64,
    /// Archive files the reader could not accept.
    pub skipped: u64,
    /// Whether the archive held more files than were read.
    pub truncated: bool,
}

/// Durations, stages, workers and languages of one plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportPlan {
    /// Whole seconds elapsed over the plan.
    pub wall_secs: u64,
    /// Whole execution seconds summed across stages.
    pub execution_secs: u64,
    /// Number of stages by type.
    pub stage_counts: StageCounts,
    /// Stage rows in their original start order.
    pub stages: Vec<ExportStage>,
    /// Worker rows sorted by lane and tier.
    pub workers: Vec<ExportWorker>,
    /// Detected languages, sorted and deduplicated. Absent when unrecorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub languages: Option<Vec<ExportLanguage>>,
    /// Wait and shift totals of the run. Absent when unrecorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waits: Option<ExportWaits>,
    /// Native units whose children's token figures were not reported. Absent when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub native_children_unreported: Option<u64>,
}

/// Wait and shift totals of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportWaits {
    /// Ready stages that waited for the stages-at-once ceiling.
    pub stages: ExportWaitSum,
    /// Claude worker waits and shifts.
    pub claude: ExportProviderWaits,
    /// Codex worker waits and shifts.
    pub codex: ExportProviderWaits,
    /// agy worker waits and shifts.
    pub agy: ExportProviderWaits,
}

/// Wait and shift totals for one provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportProviderWaits {
    /// Ready workers held by a working limit after a throttle.
    pub behind_limit: ExportWaitSum,
    /// Ready workers held by a user-set ceiling.
    pub behind_ceiling: ExportWaitSum,
    /// Units shifted due to a leading quota signal.
    pub shifted_leading: u64,
    /// Units shifted because the provider had no room.
    pub shifted_no_room: u64,
    /// Units shifted because the provider's lane was unavailable.
    pub shifted_unavailable: u64,
}

/// Cumulative seconds waited and number of wait episodes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportWaitSum {
    /// Total whole seconds waited.
    pub secs: u64,
    /// Number of wait episodes.
    pub count: u64,
}

/// Number of a plan's stages in each export type.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StageCounts {
    /// Standard implementation stages.
    pub standard: u64,
    /// Knowledge-gathering stages.
    pub knowledge: u64,
    /// Integration verification stages.
    pub integration_verify: u64,
    /// Knowledge distillation stages.
    pub knowledge_distill: u64,
    /// Stages whose type fell outside the export set.
    pub other: u64,
}

/// Status and measurements of one stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportStage {
    /// Type of stage.
    pub stage_type: ExportStageType,
    /// Status left by the run.
    pub status: ExportStageStatus,
    /// Whole seconds spent executing.
    pub execution_secs: u64,
    /// Whole seconds in closed spans by phase. Absent when the record holds no phase span.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phase_secs: Option<PhaseSecs>,
    /// Well-formed review rounds. Absent when unrecorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_rounds: Option<u64>,
    /// Statistics for the stage's verification jobs, when recorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gates: Option<ExportGates>,
}

/// Whole seconds spent in each phase of a stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PhaseSecs {
    /// Seconds spent writing contracts.
    pub contract: u64,
    /// Seconds spent in the first execution attempt.
    pub executing: u64,
    /// Seconds spent adjudicating disputed criteria.
    pub adjudication: u64,
    /// Seconds spent executing after a retry.
    pub retry: u64,
    /// Seconds spent queued or otherwise inactive.
    pub waiting: u64,
}

/// Agent count for one lane and model tier in a plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportWorker {
    /// Worker lane.
    pub lane: ExportLane,
    /// Model tier within the lane.
    pub tier: ExportTier,
    /// Sum of the distinct-agent counts of the contributing model rows.
    pub agents: u64,
}

/// Verification job statistics of a stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportGates {
    /// Gate runs.
    pub runs: u64,
    /// Gate runs whose state was other than passed.
    pub failed: u64,
    /// Total whole seconds elapsed in gate runs.
    pub wall_secs: u64,
    /// Acceptance criteria executed.
    pub criteria_run: u64,
    /// Acceptance criteria served from cache.
    pub criteria_cached: u64,
    /// Run-class counters. Absent when the record predates run classes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub classes: Option<ExportRunClasses>,
}

/// Gate runs by class, with waiting and criterion measurements.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExportRunClasses {
    /// Runs with no prior results record.
    pub runs_first: u64,
    /// Runs that checked a changed tree against prior results.
    pub runs_continued: u64,
    /// Integration verification runs that confirmed a tree by executing every criterion.
    pub runs_confirming: u64,
    /// Runs forced to execute every selected criterion.
    pub runs_forced: u64,
    /// Runs answered from a recorded result.
    pub runs_answered: u64,
    /// Whole seconds gate runs spent waiting.
    pub wait_secs: u64,
    /// Acceptance outcomes held from an earlier run outside answered jobs.
    pub criteria_held: u64,
    /// Acceptance outcomes reported from an answered job.
    pub criteria_answered: u64,
    /// Whole seconds spent executing criteria that already held a pass.
    pub held_pass_secs: u64,
    /// Acceptance criteria rerun for failed tests by name.
    pub reruns_by_name: u64,
    /// Failed tests rerun by name across those criteria.
    pub tests_by_name: u64,
    /// Criteria executed whole in continued runs, including those with no earlier result.
    pub reruns_whole: u64,
    /// Reruns by name based on an unproven parser. Absent when unrecorded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reruns_unproven: Option<u64>,
}

/// Supported operating system families of the exporting machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Copy, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum OsFamily {
    Linux,
    Macos,
    Freebsd,
    Other,
}

/// Supported kinds of plan stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Copy, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum ExportStageType {
    Standard,
    Knowledge,
    IntegrationVerify,
    KnowledgeDistill,
    Other,
}

/// Supported lifecycle statuses of a stage.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Copy, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum ExportStageStatus {
    WaitingForDeps,
    Queued,
    Executing,
    WaitingForInput,
    Blocked,
    Completed,
    NeedsHandoff,
    Skipped,
    MergeConflict,
    CompletedWithFailures,
    MergeBlocked,
    NeedsHumanReview,
    NeedsAdjudication,
    Other,
}

/// Supported worker lanes, in export sort order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Copy, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum ExportLane {
    Claude,
    Codex,
    Agy,
    Other,
}

/// Supported model tiers, in export sort order within each lane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Copy, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum ExportTier {
    Haiku,
    Sonnet,
    Opus,
    Fable,
    Luna,
    Terra,
    Sol,
    Astra,
    Helium,
    Neon,
    Carbon,
    Other,
}

/// Supported language identifiers from project detection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Copy, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum ExportLanguage {
    Rust,
    Typescript,
    Javascript,
    Python,
    Golang,
    Java,
    Kotlin,
    Scala,
    Csharp,
    Ruby,
    Php,
    Swift,
    Elixir,
    Cpp,
    Dart,
    Other,
}

#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
