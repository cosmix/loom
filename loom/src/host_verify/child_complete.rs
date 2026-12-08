//! The host child's completion run (`JobKind::Complete` and `JobKind::VerdictComplete`): what
//! `loom stage complete` verifies, run by the daemon on the host for the
//! committed content the request named.
//!
//! A knowledge stage runs the snapshot and its acceptance in the repository
//! root. Any other stage captures the snapshot (the tree committed and clean,
//! HEAD at the stage branch tip, which must be the request's head), runs the
//! static gates (`verify::completion::static_gates`; a gap ends the run before
//! acceptance), then acceptance (an eligible run keeps passes of the previous
//! one while another criterion fails, `kept`), then every completion check
//! (`verify::completion`) with the daemon's gates and fail-closed detection:
//! test integrity and the review gate are checked when the daemon applies the
//! result. Those checks run only once acceptance passes, as on the operator's
//! path; each one then runs even after an earlier one failed, so one run names
//! every failing check. The result carries the snapshot's policy hash, which
//! the application binds.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use anyhow::{bail, ensure, Context, Result};

use super::child::{
    completion_config, finish, run_acceptance, run_configured, JobTree, Progress, SUMMARY_MAX_BYTES,
};
use super::child_policy::explicit_policy;
use super::child_progress::acceptance_label;
use super::{store, CriterionOutcome, JobRecord, JobResult, RunOrigin};
use crate::fs::stage_store::load_stage;
use crate::handoff::completion::content::VerificationSnapshot;
use crate::host_verify::kept::{
    confirm_kept, eligible, keeps_passes, kept_indices, passes_of, KeptBinding,
};
use crate::models::dispute::truncate_to_byte_limit;
use crate::models::stage::{Stage, StageType};
use crate::verify::completion::static_gates::{ensure_clean, run_static};
use crate::verify::completion::{run_checks, OutputStream, VerificationChecks, IMPACT_TESTS_LABEL};
use crate::verify::contracts::changes::stage_base;
use crate::verify::criteria::{contract_digests, CachePolicy, CriteriaConfig};
use crate::verify::goal_backward::gap_labels::goal_gap_ids;
use crate::verify::impact_tests::observed_impact;
use crate::verify::impact_tests::{record_observed, ObservedImpact};

/// What the run learned besides its outcomes.
#[derive(Default)]
struct Learned {
    /// The snapshot's effective policy hash, once captured.
    policy: Option<String>,
    /// Whether the stage keeps an impact-test record (a plan v2 standard
    /// stage) and what the latest impact selection observed.
    impact: Option<ObservedImpact>,
}

/// Run the completion job `record` and return its result. Every failed run
/// of a plan v2 standard stage replaces the stage's observed impact-test
/// record, so a dispute names only failures of the latest run.
pub(super) fn run(work_dir: &Path, record: &JobRecord) -> JobResult {
    let progress = Arc::new(Progress::new(work_dir, &record.stage_id, &record.id));
    let mut learned = Learned::default();
    let checked = verify(work_dir, record, &progress, &mut learned);
    let result = finish(record, progress.take_outcomes(), checked, learned.policy);
    record_failed_impact(work_dir, &record.stage_id, learned.impact, result.passed);
    result
}

/// Replace the stage's observed impact-test record with `impact` when the
/// run failed; a passing run, or a stage that keeps no record (`None`),
/// writes nothing. A record that cannot be kept is a warning; the run's own
/// result stands.
pub(super) fn record_failed_impact(
    work_dir: &Path,
    stage_id: &str,
    impact: Option<ObservedImpact>,
    passed: bool,
) {
    let Some(observed) = impact.filter(|_| !passed) else {
        return;
    };
    if let Err(error) = record_observed(work_dir, stage_id, &observed) {
        eprintln!("Warning: the impact-test failures were not recorded: {error:#}");
    }
}

/// Learn what the impact check's result observed: the failures of its error,
/// or none when it passed or failed for another reason. Any other check, and
/// a stage that keeps no record, leave `impact` as it is.
pub(super) fn observe_impact(
    impact: &mut Option<ObservedImpact>,
    label: &str,
    checked: &Result<()>,
) {
    if let Some(impact) = impact.as_mut().filter(|_| label == IMPACT_TESTS_LABEL) {
        *impact = checked
            .as_ref()
            .err()
            .map(observed_impact)
            .unwrap_or_default();
    }
}

fn verify(
    work_dir: &Path,
    record: &JobRecord,
    progress: &Arc<Progress>,
    learned: &mut Learned,
) -> Result<Option<String>> {
    let stage = load_stage(&record.stage_id, work_dir)
        .with_context(|| format!("Failed to load stage '{}'", record.stage_id))?;
    forget_unless_eligible(&stage, work_dir, record);
    super::child_policy::ensure_bound_stage(&stage, work_dir)?;
    if stage.plan_version == 2 && stage.stage_type == StageType::Standard {
        learned.impact = Some(ObservedImpact::default());
    }
    let tree = JobTree::resolve(&stage, work_dir)?;
    if let Some(mismatch) = tree.differences(record)? {
        bail!("the tree does not match the request: {mismatch}");
    }
    let snapshot = VerificationSnapshot::capture(&stage, work_dir)?;
    ensure!(
        snapshot.commit == record.head,
        "the stage's committed content is {}, the request named {}",
        snapshot.commit,
        record.head
    );
    learned.policy = Some(snapshot.policy.clone());
    run_static_phase(&stage, &tree, work_dir, record.cache, progress)?;
    run_completion_acceptance(&stage, &tree, work_dir, record, &snapshot.policy, progress)?;
    progress.take_failure()?;
    if tree.knowledge && !progress.any_failed() {
        let session = stage.session.as_deref().with_context(|| {
            crate::verify::completion::knowledge::no_session_recovery(&stage.id)
        })?;
        let repo = crate::fs::work_dir::WorkDir::new(work_dir)?
            .main_project_root()
            .context("completion repository is unavailable")?;
        crate::verify::completion::knowledge::check_session(&repo, work_dir, session)?;
    }
    if !tree.knowledge && !progress.any_failed() {
        let cache = explicit_policy(record.cache);
        run_completion_checks(&stage, &tree, work_dir, cache, progress, learned)?;
        progress.take_failure()?;
    }
    let changed = tree.differences(record)?;
    if changed.is_none() {
        snapshot.validate(&stage, work_dir)?;
    }
    Ok(changed)
}

/// A completion that stores no pass forgets the stored ones before anything can
/// stop it: one of them could fail in this run and still be kept by the next.
/// Only completion jobs reach this module.
fn forget_unless_eligible(stage: &Stage, work_dir: &Path, record: &JobRecord) {
    if keeps_passes(stage) && !eligible(stage, record.kind, record.cache) {
        forget_kept(work_dir, &stage.id);
    }
}

/// The acceptance phase. An eligible run binds its passes to the session, the
/// policy and the stage's merge base; without a base it forgets the stored
/// passes.
pub(super) fn run_completion_acceptance(
    stage: &Stage,
    tree: &JobTree,
    work_dir: &Path,
    record: &JobRecord,
    policy: &str,
    progress: &Arc<Progress>,
) -> Result<()> {
    if !eligible(stage, record.kind, record.cache) {
        return run_acceptance(stage, tree, work_dir, record.cache, progress);
    }
    let base = match stage_base(&tree.git, work_dir) {
        Ok(base) => base,
        Err(error) => {
            tracing::warn!(error = %format!("{error:#}"), "no stage base: no pass is kept");
            forget_kept(work_dir, &stage.id);
            return run_acceptance(stage, tree, work_dir, record.cache, progress);
        }
    };
    let binding = KeptBinding {
        session_id: record.session_id.clone(),
        policy: policy.to_string(),
        base,
    };
    let config = completion_config(stage, tree, work_dir, record.cache, progress)?;
    run_keeping(stage, tree, work_dir, &config, binding, progress)
}

/// Run acceptance with the stored passes that still hold under `binding`, then
/// store this run's passes, also when the run errored.
fn run_keeping(
    stage: &Stage,
    tree: &JobTree,
    work_dir: &Path,
    config: &CriteriaConfig,
    binding: KeptBinding,
    progress: &Progress,
) -> Result<()> {
    let digests = contract_digests(stage, tree.paths.acceptance_dir.as_deref(), config);
    let stored = store::load_kept(work_dir, &stage.id).unwrap_or_else(|error| {
        tracing::warn!(error = %format!("{error:#}"), "the kept passes cannot be read");
        None
    });
    let kept = kept_indices(stored.as_ref(), &binding, &digests);
    // The stored passes describe the previous run. A run killed before it stores its own, or
    // whose store fails, must not leave them for the next run to keep.
    forget_kept(work_dir, &stage.id);
    let ran = run_in_phases(stage, tree, config, kept, progress);
    let passes = passes_of(binding, &digests, &progress.outcomes());
    if let Err(error) = store::save_kept(work_dir, &stage.id, &passes) {
        tracing::warn!(error = %format!("{error:#}"), "the passes were not stored");
    }
    ran
}

/// The criteria not in `kept` first. When they all pass, the kept ones run too,
/// so a passing job has run every criterion on its own tree; otherwise the job
/// fails and they are recorded as kept.
fn run_in_phases(
    stage: &Stage,
    tree: &JobTree,
    config: &CriteriaConfig,
    kept: BTreeSet<usize>,
    progress: &Progress,
) -> Result<()> {
    let remaining = (0..stage.acceptance.len())
        .filter(|index| !kept.contains(index))
        .collect();
    // An Err partway through a phase leaves the criteria after it without an outcome, as the
    // runner always has; the job fails.
    let first = run_selected(stage, tree, config, remaining);
    if first.is_ok() && confirm_kept(&progress.outcomes()) {
        return run_selected(stage, tree, config, kept);
    }
    for index in kept {
        progress.record(kept_outcome(stage, index), None);
    }
    first
}

/// Run the criteria at `only`; the runner refuses an empty selection, which
/// here has nothing to run.
fn run_selected(
    stage: &Stage,
    tree: &JobTree,
    config: &CriteriaConfig,
    only: BTreeSet<usize>,
) -> Result<()> {
    if only.is_empty() {
        return Ok(());
    }
    run_configured(stage, tree, &config.clone().with_only(Some(only)))
}

fn kept_outcome(stage: &Stage, index: usize) -> CriterionOutcome {
    let summary = format!(
        "  ✓ passed (kept from the last completion run): {}",
        stage.acceptance[index].command()
    );
    CriterionOutcome {
        label: acceptance_label(index),
        passed: true,
        summary: truncate_to_byte_limit(&summary, SUMMARY_MAX_BYTES),
        log: None,
        duration_ms: None,
        origin: Some(RunOrigin::Kept),
    }
}

fn forget_kept(work_dir: &Path, stage_id: &str) {
    if let Err(error) = store::remove_kept(work_dir, stage_id) {
        tracing::warn!(error = %format!("{error:#}"), "the kept passes were not removed");
    }
}

/// The daemon's view of the stage's completion checks.
fn completion_checks<'a>(
    stage: &'a Stage,
    tree: &'a JobTree,
    work_dir: &'a Path,
    cache: Option<CachePolicy>,
    policy: Option<&'a str>,
) -> VerificationChecks<'a> {
    VerificationChecks {
        stage,
        stage_id: &stage.id,
        acceptance_dir: tree.paths.acceptance_dir.as_deref(),
        worktree_root: tree.paths.worktree_root.as_deref(),
        daemon_gates: true,
        fail_closed: true,
        cache,
        expected_policy: policy,
        emit: log_event,
        work_dir,
    }
}

/// The tree-reading gates, ahead of acceptance: every gap is recorded as an
/// outcome, then a gap ends the run before any criterion command starts. A
/// passing gate records nothing: [`run_completion_checks`] records the same
/// labels on the final tree, and the completion checkpoint keeps the first
/// outcome of a label. A knowledge stage has no worktree and runs none.
fn run_static_phase(
    stage: &Stage,
    tree: &JobTree,
    work_dir: &Path,
    cache: CachePolicy,
    progress: &Progress,
) -> Result<()> {
    if tree.knowledge {
        return Ok(());
    }
    let policy = std::env::var(super::BUDGET_POLICY_ENV).ok();
    let cache = explicit_policy(cache);
    let checks = completion_checks(stage, tree, work_dir, cache, policy.as_deref());
    let outcome = run_static(&checks, &mut |label, checked| {
        if checked.is_err() {
            progress.record(check_outcome(label, &checked), None);
            record_goal_gaps(progress, label, &checked);
        }
        Ok(())
    })?;
    progress.take_failure()?;
    for note in &outcome.notes {
        log_event(OutputStream::Stdout, note);
    }
    ensure_clean(&outcome)
}

/// Every completion check, each recorded as an outcome under its label.
fn run_completion_checks(
    stage: &Stage,
    tree: &JobTree,
    work_dir: &Path,
    cache: Option<CachePolicy>,
    progress: &Progress,
    learned: &mut Learned,
) -> Result<()> {
    let policy = std::env::var(super::BUDGET_POLICY_ENV).ok();
    let checks = completion_checks(stage, tree, work_dir, cache, policy.as_deref());
    run_checks(&checks, &mut |label, checked| {
        observe_impact(&mut learned.impact, label, &checked);
        progress.record(check_outcome(label, &checked), None);
        record_goal_gaps(progress, label, &checked);
        Ok(())
    })
}

/// A failed goal-backward check is one outcome for the whole check. Its
/// message names each indexed gap (`[artifact n]`, `[wiring n]`,
/// `[wiring_tests n]`), so each is also recorded as its own failed outcome
/// (`artifact-n`, `wiring-n`, `wiring_tests-n`): the completion checkpoint
/// keeps outcome labels as criterion ids, which the block guard reads to
/// refuse a block and name the dispute route. A failure with no indexed gap
/// (dead code, reachability, a setup error) records nothing more.
pub(super) fn record_goal_gaps(progress: &Progress, label: &str, checked: &Result<()>) {
    let Err(error) = checked else { return };
    if label != "goal-backward" {
        return;
    }
    for id in goal_gap_ids(&format!("{error:#}")) {
        // The goal-backward outcome carries the full message; a gap points to it
        // so the job's report does not print that message once per gap.
        let gap = CriterionOutcome {
            summary: format!("✗ {id}: see goal-backward"),
            label: id,
            passed: false,
            log: None,
            duration_ms: None,
            origin: None,
        };
        progress.record(gap, None);
    }
}

fn log_event(stream: OutputStream, line: &str) {
    match stream {
        OutputStream::Stdout => println!("{line}"),
        OutputStream::Stderr => eprintln!("{line}"),
    }
}

/// A check's outcome: a failure carries its message as the summary.
pub(super) fn check_outcome(label: &str, checked: &Result<()>) -> CriterionOutcome {
    let summary = match checked {
        Ok(()) => format!("✓ {label}"),
        Err(error) => format!("✗ {label}: {error:#}"),
    };
    CriterionOutcome {
        label: label.to_string(),
        passed: checked.is_ok(),
        summary: truncate_to_byte_limit(&summary, SUMMARY_MAX_BYTES),
        log: None,
        duration_ms: None,
        origin: None,
    }
}
