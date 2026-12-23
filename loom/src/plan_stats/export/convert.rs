//! Convert archive records to the closed sets and unsigned counters of the export.

use std::collections::BTreeMap;

use serde_json::Value;

use super::types::*;
use crate::models::stage::phases::{Phase, PhaseSpan};
use crate::models::stage::{StageStatus, StageType};
use crate::plan_stats::record::{
    GateStats, ModelStats, PlanStatsRecord, ProviderWaitStats, StageStats, WaitStats, WaitSum,
};
use crate::tokens::plan_totals::{AGY_LANE, CLAUDE_LANE, CODEX_LANE};

pub(super) fn plan(record: &PlanStatsRecord) -> ExportPlan {
    let stages: Vec<_> = record.stages.iter().map(stage).collect();
    let languages = record.languages.as_ref().map(|ids| {
        let mut languages: Vec<_> = ids.iter().map(|id| language(id)).collect();
        languages.sort_unstable();
        languages.dedup();
        languages
    });
    ExportPlan {
        wall_secs: secs(record.wall_secs),
        execution_secs: secs(record.execution_secs),
        stage_counts: stage_counts(&stages),
        stages,
        workers: workers(&record.models),
        languages,
        waits: record.waits.as_ref().map(waits),
        native_children_unreported: record.native_children_unreported,
    }
}

fn waits(waits: &WaitStats) -> ExportWaits {
    ExportWaits {
        stages: wait_sum(&waits.stages),
        claude: provider_waits(&waits.claude),
        codex: provider_waits(&waits.codex),
        agy: provider_waits(&waits.agy),
    }
}

fn provider_waits(provider: &ProviderWaitStats) -> ExportProviderWaits {
    ExportProviderWaits {
        behind_limit: wait_sum(&provider.behind_limit),
        behind_ceiling: wait_sum(&provider.behind_ceiling),
        shifted_leading: provider.shifted_leading,
        shifted_no_room: provider.shifted_no_room,
        shifted_unavailable: provider.shifted_unavailable,
    }
}

fn wait_sum(sum: &WaitSum) -> ExportWaitSum {
    ExportWaitSum {
        secs: sum.secs,
        count: sum.count,
    }
}

pub(super) fn exporter(ceiling_check_commands: u64) -> Exporter {
    Exporter {
        loom_version: version_of(env!("LOOM_VERSION")),
        os: os_family(std::env::consts::OS),
        ceilings: Ceilings {
            check_commands: ceiling_check_commands,
        },
    }
}

pub(super) fn version_of(text: &str) -> LoomVersion {
    let text = text.strip_prefix('v').unwrap_or(text);
    let mut parts = text.splitn(2, ['-', '+']);
    let core = parts.next().unwrap_or_default();
    let development = parts.next().is_some();
    let mut numbers = core.split('.').map(str::parse::<u32>);
    match (
        numbers.next(),
        numbers.next(),
        numbers.next(),
        numbers.next(),
    ) {
        (Some(Ok(major)), Some(Ok(minor)), Some(Ok(patch)), None) => LoomVersion {
            major,
            minor,
            patch,
            development,
        },
        _ => LoomVersion {
            major: 0,
            minor: 0,
            patch: 0,
            development: true,
        },
    }
}

pub(super) fn os_family(os: &str) -> OsFamily {
    match os {
        "linux" => OsFamily::Linux,
        "macos" => OsFamily::Macos,
        "freebsd" => OsFamily::Freebsd,
        _ => OsFamily::Other,
    }
}

pub(super) fn stage_type(name: &str) -> ExportStageType {
    let Ok(kind) = serde_json::from_value::<StageType>(Value::String(name.into())) else {
        return ExportStageType::Other;
    };
    match kind {
        StageType::Standard => ExportStageType::Standard,
        StageType::Knowledge => ExportStageType::Knowledge,
        StageType::IntegrationVerify => ExportStageType::IntegrationVerify,
        StageType::KnowledgeDistill => ExportStageType::KnowledgeDistill,
    }
}

pub(super) fn stage_status(name: &str) -> ExportStageStatus {
    let Ok(status) = serde_json::from_value::<StageStatus>(Value::String(name.into())) else {
        return ExportStageStatus::Other;
    };
    match status {
        StageStatus::WaitingForDeps => ExportStageStatus::WaitingForDeps,
        StageStatus::Queued => ExportStageStatus::Queued,
        StageStatus::Executing => ExportStageStatus::Executing,
        StageStatus::WaitingForInput => ExportStageStatus::WaitingForInput,
        StageStatus::Blocked => ExportStageStatus::Blocked,
        StageStatus::Completed => ExportStageStatus::Completed,
        StageStatus::NeedsHandoff => ExportStageStatus::NeedsHandoff,
        StageStatus::Skipped => ExportStageStatus::Skipped,
        StageStatus::MergeConflict => ExportStageStatus::MergeConflict,
        StageStatus::CompletedWithFailures => ExportStageStatus::CompletedWithFailures,
        StageStatus::MergeBlocked => ExportStageStatus::MergeBlocked,
        StageStatus::NeedsHumanReview => ExportStageStatus::NeedsHumanReview,
        StageStatus::NeedsAdjudication => ExportStageStatus::NeedsAdjudication,
    }
}

pub(super) fn lane(name: &str) -> ExportLane {
    match name {
        CLAUDE_LANE => ExportLane::Claude,
        CODEX_LANE => ExportLane::Codex,
        AGY_LANE => ExportLane::Agy,
        _ => ExportLane::Other,
    }
}

pub(super) fn tier(lane: ExportLane, model: &str) -> ExportTier {
    use ExportLane::{Agy, Claude, Codex};

    model
        .to_ascii_lowercase()
        .split(|c: char| !c.is_ascii_alphanumeric())
        .find_map(|segment| {
            Some(match (lane, segment) {
                (Claude, "haiku") => ExportTier::Haiku,
                (Claude, "sonnet") => ExportTier::Sonnet,
                (Claude, "opus") => ExportTier::Opus,
                (Claude, "fable") => ExportTier::Fable,
                (Codex, "luna") => ExportTier::Luna,
                (Codex, "terra") => ExportTier::Terra,
                (Codex, "sol") => ExportTier::Sol,
                (Codex, "astra") => ExportTier::Astra,
                (Agy, "helium") => ExportTier::Helium,
                (Agy, "neon") => ExportTier::Neon,
                (Agy, "carbon") => ExportTier::Carbon,
                _ => return None,
            })
        })
        .unwrap_or(ExportTier::Other)
}

pub(super) fn language(id: &str) -> ExportLanguage {
    match id {
        "rust" => ExportLanguage::Rust,
        "typescript" => ExportLanguage::Typescript,
        "javascript" => ExportLanguage::Javascript,
        "python" => ExportLanguage::Python,
        "golang" => ExportLanguage::Golang,
        "java" => ExportLanguage::Java,
        "kotlin" => ExportLanguage::Kotlin,
        "scala" => ExportLanguage::Scala,
        "csharp" => ExportLanguage::Csharp,
        "ruby" => ExportLanguage::Ruby,
        "php" => ExportLanguage::Php,
        "swift" => ExportLanguage::Swift,
        "elixir" => ExportLanguage::Elixir,
        "cpp" => ExportLanguage::Cpp,
        "dart" => ExportLanguage::Dart,
        _ => ExportLanguage::Other,
    }
}

fn secs(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn stage(stage: &StageStats) -> ExportStage {
    ExportStage {
        stage_type: stage_type(&stage.stage_type),
        status: stage_status(&stage.status),
        execution_secs: secs(stage.execution_secs),
        phase_secs: (!stage.phases.is_empty()).then(|| phase_secs(&stage.phases)),
        review_rounds: stage.review_rounds.map(u64::from),
        gates: stage.gates.as_ref().map(gates),
    }
}

fn stage_counts(stages: &[ExportStage]) -> StageCounts {
    let mut counts = StageCounts {
        standard: 0,
        knowledge: 0,
        integration_verify: 0,
        knowledge_distill: 0,
        other: 0,
    };
    for stage in stages {
        let count = match stage.stage_type {
            ExportStageType::Standard => &mut counts.standard,
            ExportStageType::Knowledge => &mut counts.knowledge,
            ExportStageType::IntegrationVerify => &mut counts.integration_verify,
            ExportStageType::KnowledgeDistill => &mut counts.knowledge_distill,
            ExportStageType::Other => &mut counts.other,
        };
        *count += 1;
    }
    counts
}

fn workers(models: &[ModelStats]) -> Vec<ExportWorker> {
    let mut counts = BTreeMap::<_, u64>::new();
    for model in models {
        let lane = lane(&model.lane);
        let agents = counts.entry((lane, tier(lane, &model.model))).or_default();
        *agents = agents.saturating_add(u64::from(model.agents));
    }
    counts
        .into_iter()
        .map(|((lane, tier), agents)| ExportWorker { lane, tier, agents })
        .collect()
}

fn phase_secs(spans: &[PhaseSpan]) -> PhaseSecs {
    let mut totals = PhaseSecs {
        contract: 0,
        executing: 0,
        adjudication: 0,
        retry: 0,
        waiting: 0,
    };
    for span in spans {
        let Some(end) = span.ended_at else { continue };
        let duration = secs((end - span.started_at).num_seconds());
        let total = match span.phase {
            Phase::Contract => &mut totals.contract,
            Phase::Executing => &mut totals.executing,
            Phase::Adjudication => &mut totals.adjudication,
            Phase::Retry => &mut totals.retry,
            Phase::Waiting => &mut totals.waiting,
        };
        *total = total.saturating_add(duration);
    }
    totals
}

fn gates(gates: &GateStats) -> ExportGates {
    ExportGates {
        runs: u64::from(gates.runs),
        failed: u64::from(gates.failed),
        wall_secs: secs(gates.wall_secs),
        criteria_run: u64::from(gates.criteria_run),
        criteria_cached: u64::from(gates.criteria_cached),
        classes: gates.has_run_classes().then(|| ExportRunClasses {
            runs_first: u64::from(gates.runs_first),
            runs_continued: u64::from(gates.runs_continued),
            runs_confirming: u64::from(gates.runs_confirming),
            runs_forced: u64::from(gates.runs_forced),
            runs_answered: u64::from(gates.runs_answered),
            wait_secs: secs(gates.wait_secs),
            criteria_held: u64::from(gates.criteria_held),
            criteria_answered: u64::from(gates.criteria_answered),
            held_pass_secs: secs(gates.held_pass_secs),
            reruns_by_name: u64::from(gates.reruns_by_name),
            tests_by_name: u64::from(gates.tests_by_name),
            reruns_whole: u64::from(gates.reruns_whole),
            reruns_unproven: gates.reruns_unproven.map(u64::from),
        }),
    }
}

#[cfg(test)]
#[path = "convert_tests.rs"]
mod tests;
