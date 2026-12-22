//! Deriving a [`PlanStatsRecord`] from the persisted stages and the token totals.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use chrono::{DateTime, Utc};
use serde::Serialize;

use super::identity::{self, RunIdentity};
use super::record::{
    ModelStats, PlanStatsRecord, StageStats, WorkingStats, MAX_RECORD_BYTES, SCHEMA_VERSION,
};
use super::sanitize::sanitize;
use crate::fs::stage_store::list_all_stages;
use crate::fs::work_dir::load_config;
use crate::host_verify::history::GateRun;
use crate::models::stage::{Stage, StageStatus};
use crate::plan_stats::gates::gate_stats;
use crate::planning::runtime::project_name;
use crate::tokens::plan_totals::{plan_tokens, PlanTokens};
use crate::tokens::BUCKET_SECS;

#[cfg(test)]
mod contract_tests;

/// Name shown when the config holds none.
const FALLBACK_PLAN_NAME: &str = "Plan";

/// The 15 language kinds from `LanguageEvidence::project_kind`.
const LANGUAGE_KINDS: [&str; 15] = [
    "rust",
    "typescript",
    "javascript",
    "python",
    "golang",
    "java",
    "kotlin",
    "scala",
    "csharp",
    "ruby",
    "php",
    "swift",
    "elixir",
    "cpp",
    "dart",
];

/// Build the record of the initialized run in `work_dir` from its persisted stages.
///
/// Wall time starts at the earliest stage start (first phase span or persisted `started_at`)
/// and ends at the latest completion, phase end or skip transition; a phase can end after
/// `completed_at` (a merge wait), and a skip sets no `completed_at`, so a skipped stage
/// counts through its last update. A plan in which no stage ever ran has the
/// initialization time for both ends and no duration. Every count is a saturating sum.
pub fn build(work_dir: &Path) -> Result<PlanStatsRecord> {
    let run = identity::ensure(work_dir)?;
    let plan_name = load_config(work_dir)?
        .and_then(|config| config.get_plan_str("plan_name").map(str::to_string))
        .filter(|name| !name.trim().is_empty())
        .unwrap_or_else(|| FALLBACK_PLAN_NAME.to_string());
    let stages = list_all_stages(work_dir)?;
    let ids: BTreeSet<String> = stages.iter().map(|stage| stage.id.clone()).collect();
    let tokens = plan_tokens(work_dir, &ids).context("cannot total the plan's tokens")?;
    let histories = gate_histories(work_dir, &ids);
    let rounds = review_round_counts(work_dir, &ids);
    let mut record = assemble(&run, plan_name, stages, &tokens, &histories)?;
    apply_review_rounds(&mut record, &rounds);
    record.project = project_of(work_dir);
    record.languages = project_root(work_dir).and_then(|root| project_languages(&root));
    // Flattened like every other string, and refitted: the added fields add bytes.
    sanitize(&mut record);
    fit_to_limit(&mut record)?;
    Ok(record)
}

/// The repository root `<repo>` for `work_dir` (`<repo>/.loom/work`), or `None`
/// when it cannot be resolved.
fn project_root(work_dir: &Path) -> Option<PathBuf> {
    let root = work_dir.parent()?.parent()?;
    // A relative `.loom/work` leaves an empty root: the current directory.
    let root = if root.as_os_str().is_empty() {
        Path::new(".")
    } else {
        root
    };
    Some(root.to_path_buf())
}

/// The name of the repository `work_dir` (`<repo>/.loom/work`) belongs to, `None`
/// when it cannot be resolved.
fn project_of(work_dir: &Path) -> Option<String> {
    let root = project_root(work_dir)?;
    project_name(&root).ok().filter(|name| !name.is_empty())
}

/// Language kinds detected in `root`, sorted with duplicates removed. `None` when
/// the scan hit a limit and found none, since the unscanned part may hold some.
fn project_languages(root: &Path) -> Option<Vec<String>> {
    let profile = crate::skills::project::ProjectProfile::discover(root);
    let detected: BTreeSet<String> = profile
        .types
        .into_iter()
        .map(|project_type| project_type.kind)
        .filter(|kind| LANGUAGE_KINDS.contains(&kind.as_str()))
        .collect();
    (!profile.truncated || !detected.is_empty()).then(|| detected.into_iter().collect())
}

/// The gate run history of each stage. An unreadable one is logged and left out:
/// the record is still worth publishing without it.
fn gate_histories(work_dir: &Path, ids: &BTreeSet<String>) -> BTreeMap<String, Vec<GateRun>> {
    ids.iter()
        .filter_map(|id| match crate::host_verify::history::read(work_dir, id) {
            Ok(runs) => Some((id.clone(), runs)),
            Err(error) => {
                tracing::warn!(stage = %id, error = %format!("{error:#}"),
                        "plan statistics leave out the stage's gate runs");
                None
            }
        })
        .collect()
}

/// Well-formed review round count of each stage. An unreadable store is logged and
/// left out: the record is still worth publishing without it.
fn review_round_counts(work_dir: &Path, ids: &BTreeSet<String>) -> BTreeMap<String, u32> {
    ids.iter()
        .filter_map(
            |id| match crate::verify::review::store::load_rounds(work_dir, id) {
                Ok(rounds) => {
                    let count = rounds.iter().filter(|round| round.is_well_formed()).count();
                    Some((id.clone(), u32::try_from(count).unwrap_or(u32::MAX)))
                }
                Err(error) => {
                    tracing::warn!(
                        stage = %id,
                        error = %format!("{error:#}"),
                        "plan statistics leave out the stage's review rounds"
                    );
                    None
                }
            },
        )
        .collect()
}

fn apply_review_rounds(record: &mut PlanStatsRecord, counts: &BTreeMap<String, u32>) {
    for stage in &mut record.stages {
        stage.review_rounds = counts.get(&stage.id).copied();
    }
}

/// The record of `run` from its stages, token totals and gate histories, with no file access.
pub(super) fn assemble(
    run: &RunIdentity,
    plan_name: String,
    mut stages: Vec<Stage>,
    tokens: &PlanTokens,
    histories: &BTreeMap<String, Vec<GateRun>>,
) -> Result<PlanStatsRecord> {
    stages.sort_by(|a, b| start_order(a).cmp(&start_order(b)));
    let (started_at, ended_at) = plan_span(&stages, run.initialized_at);
    let mut record = PlanStatsRecord {
        schema_version: SCHEMA_VERSION,
        plan_id: run.plan_id(),
        plan_name,
        project: None,
        started_at,
        ended_at,
        wall_secs: (ended_at - started_at).num_seconds().max(0),
        execution_secs: stages
            .iter()
            .fold(0, |sum, s| sum.saturating_add(execution_secs(s))),
        totals: tokens.totals,
        stages: stages
            .iter()
            .map(|stage| stage_stats(stage, tokens, histories))
            .collect(),
        models: model_stats(tokens),
        // Filled by `build()`; `assemble` does no file access.
        languages: None,
        working: working_stats(tokens),
    };
    sanitize(&mut record);
    fit_to_limit(&mut record)?;
    Ok(record)
}

/// Stages with a start sort by it, the rest after them; ties break on the id.
fn start_order(stage: &Stage) -> (bool, Option<DateTime<Utc>>, &str) {
    let start = stage_start(stage);
    (start.is_none(), start, stage.id.as_str())
}

/// When the stage first worked: its first phase span, else its persisted start.
fn stage_start(stage: &Stage) -> Option<DateTime<Utc>> {
    let phase = stage.phases.first().map(|span| span.started_at);
    match (phase, stage.started_at) {
        (Some(phase), Some(started)) => Some(phase.min(started)),
        (phase, started) => phase.or(started),
    }
}

fn plan_span(stages: &[Stage], fallback: DateTime<Utc>) -> (DateTime<Utc>, DateTime<Utc>) {
    let Some(start) = stages.iter().filter_map(stage_start).min() else {
        return (fallback, fallback);
    };
    let end = stages
        .iter()
        .filter_map(stage_end)
        .max()
        .map_or(start, |end| end.max(start));
    (start, end)
}

/// When the stage finished: the later of its completion and its last closed phase span
/// (a merge held after completion keeps the stage waiting past `completed_at`), or for a
/// skipped stage the skip transition (the stage file's last update).
fn stage_end(stage: &Stage) -> Option<DateTime<Utc>> {
    if stage.status == StageStatus::Skipped {
        return Some(stage.updated_at);
    }
    let phase_end = stage.phases.iter().filter_map(|span| span.ended_at).max();
    stage.completed_at.max(phase_end)
}

fn execution_secs(stage: &Stage) -> i64 {
    stage.execution_secs.unwrap_or(0).max(0)
}

fn stage_stats(
    stage: &Stage,
    tokens: &PlanTokens,
    histories: &BTreeMap<String, Vec<GateRun>>,
) -> StageStats {
    StageStats {
        id: stage.id.clone(),
        name: stage.name.clone(),
        stage_type: serde_name(&stage.stage_type),
        status: serde_name(&stage.status),
        started_at: stage.started_at,
        completed_at: stage.completed_at,
        execution_secs: execution_secs(stage),
        model: stage.model.clone(),
        effort: stage.reasoning_effort.clone(),
        phases: stage.phases.clone(),
        tokens: tokens.per_stage.get(&stage.id).copied().unwrap_or_default(),
        // Filled by `build()`; `assemble` does no file access.
        review_rounds: None,
        gates: histories.get(&stage.id).and_then(|runs| gate_stats(runs)),
    }
}

fn model_stats(tokens: &PlanTokens) -> Vec<ModelStats> {
    tokens
        .models
        .iter()
        .map(|usage| ModelStats {
            model: usage.model.clone(),
            effort: usage.effort.clone(),
            lane: usage.lane.clone(),
            agents: usage.agents,
            tokens: usage.tokens,
        })
        .collect()
}

/// The run's working-agent series in epoch seconds, from the token history.
fn working_stats(tokens: &PlanTokens) -> Option<WorkingStats> {
    let history = tokens.working.as_ref()?;
    Some(WorkingStats {
        start: history.start.saturating_mul(BUCKET_SECS),
        bucket_secs: history.unit.saturating_mul(BUCKET_SECS),
        main: history.counts.main.clone(),
        subagent: history.counts.subagent.clone(),
        codex: history.counts.codex.clone(),
        agy: history.counts.agy.clone(),
    })
}

/// The serialized name of a unit enum value, e.g. `needs-adjudication`.
pub(super) fn serde_name<T: Serialize>(value: &T) -> String {
    serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Keep the encoded record within [`MAX_RECORD_BYTES`]. The record without its working
/// series is fitted first by dropping the phase spans of the stage with the most of them,
/// one stage at a time: totals, durations and the stage rows stay, and only a timeline's
/// detail is lost, only for a plan of extraordinary size. The working series then merges
/// adjacent buckets by maximum until it fits, and goes only when one bucket does not.
fn fit_to_limit(record: &mut PlanStatsRecord) -> Result<()> {
    let working = record.working.take();
    drop_phases_to_fit(record)?;
    record.working = working;
    while record.to_json()?.len() > MAX_RECORD_BYTES {
        let Some(working) = record.working.as_mut() else {
            bail!("the plan stats record exceeds {MAX_RECORD_BYTES} bytes without working agents");
        };
        if working.len() > 1 {
            working.coarsen();
        } else {
            record.working = None;
        }
    }
    Ok(())
}

fn drop_phases_to_fit(record: &mut PlanStatsRecord) -> Result<()> {
    while record.to_json()?.len() > MAX_RECORD_BYTES {
        let Some(stage) = record
            .stages
            .iter_mut()
            .filter(|stage| !stage.phases.is_empty())
            .max_by_key(|stage| stage.phases.len())
        else {
            bail!("the plan stats record exceeds {MAX_RECORD_BYTES} bytes without phase spans");
        };
        stage.phases.clear();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::LANGUAGE_KINDS;
    use crate::language::evidence::LanguageEvidence;

    #[test]
    fn language_kinds_covers_every_language_evidence_variant() {
        let all = [
            LanguageEvidence::Rust,
            LanguageEvidence::TypeScript,
            LanguageEvidence::JavaScript,
            LanguageEvidence::Python,
            LanguageEvidence::Go,
            LanguageEvidence::Java,
            LanguageEvidence::Kotlin,
            LanguageEvidence::Scala,
            LanguageEvidence::CSharp,
            LanguageEvidence::Ruby,
            LanguageEvidence::Php,
            LanguageEvidence::Swift,
            LanguageEvidence::Elixir,
            LanguageEvidence::Cpp,
            LanguageEvidence::Dart,
        ];
        assert_eq!(LANGUAGE_KINDS.len(), all.len());
        for language in all {
            assert!(
                LANGUAGE_KINDS.contains(&language.project_kind()),
                "missing language kind {}",
                language.project_kind()
            );
        }
    }
}
