//! The host child's completion run (`JobKind::Complete` and `JobKind::VerdictComplete`): what
//! `loom stage complete` verifies, run by the daemon on the host for the
//! committed content the request named.
//!
//! A knowledge stage runs the snapshot and its acceptance in the repository
//! root. Any other stage captures the snapshot (the tree committed and clean,
//! HEAD at the stage branch tip, which must be the request's head), runs the
//! static gates (`verify::completion::static_gates`; a gap ends the run before
//! acceptance), then acceptance, then every completion check
//! (`verify::completion`) with the daemon's gates and fail-closed detection:
//! test integrity and the review gate are checked when the daemon applies the
//! result. Those checks run only once acceptance passes, as on the operator's
//! path; each one then runs even after an earlier one failed, so one run names
//! every failing check. An eligible run keeps passes of earlier jobs
//! (`child_kept`): its last acceptance phase, the kept test-runner criteria
//! the impact-selected tests do not vouch for, runs after the checks passed,
//! and it stores its passes once its tree is known not to have moved. The
//! result carries the snapshot's policy hash, which the application binds.

use std::borrow::Cow;
use std::path::Path;
use std::sync::Arc;

use anyhow::{bail, ensure, Context, Result};

use super::child::{completion_config, finish, run_acceptance, JobTree, Progress};
use super::child_kept::{self, forget_kept, KeptRun};
use super::child_policy::explicit_policy;
use super::excerpt::head_and_tail;
use super::{CriterionOutcome, JobRecord, JobResult};
use crate::fs::stage_store::load_stage;
use crate::handoff::completion::content::VerificationSnapshot;
use crate::host_verify::kept::{eligible, keeps_passes};
use crate::models::stage::{Stage, StageType};
use crate::verify::completion::static_gates::{ensure_clean, run_static};
use crate::verify::completion::{
    run_checks_with, OutputStream, VerificationChecks, VouchSlot, IMPACT_TESTS_LABEL,
};
use crate::verify::criteria::CachePolicy;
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
    let kept =
        run_completion_acceptance(&stage, &tree, work_dir, record, &snapshot.policy, progress)?;
    progress.take_failure()?;
    if !progress.any_failed() {
        let job = (&stage, &tree, work_dir, record);
        run_after_acceptance(job, kept.as_ref(), progress, learned)?;
    }
    let changed = tree.differences(record)?;
    if changed.is_none() {
        snapshot.validate(&stage, work_dir)?;
        if let Some(kept) = kept {
            child_kept::store_passes(kept, work_dir, &stage.id, &progress.outcomes());
        }
    }
    Ok(changed)
}

/// What runs once acceptance passed: a knowledge stage's session check, or
/// every completion check and then the kept criteria's last phase.
fn run_after_acceptance(
    (stage, tree, work_dir, record): (&Stage, &JobTree, &Path, &JobRecord),
    kept: Option<&KeptRun>,
    progress: &Progress,
    learned: &mut Learned,
) -> Result<()> {
    if tree.knowledge {
        let session = stage.session.as_deref().with_context(|| {
            crate::verify::completion::knowledge::no_session_recovery(&stage.id)
        })?;
        let repo = crate::fs::work_dir::WorkDir::new(work_dir)?
            .main_project_root()
            .context("completion repository is unavailable")?;
        return crate::verify::completion::knowledge::check_session(&repo, work_dir, session);
    }
    let cache = explicit_policy(record.cache);
    let slot = VouchSlot::default();
    run_completion_checks(stage, tree, work_dir, cache, progress, learned, &slot)?;
    progress.take_failure()?;
    if let Some(kept) = kept {
        let checks_passed = !progress.any_failed();
        child_kept::run_last_phase(kept, stage, tree, progress, checks_passed, slot.take())?;
        progress.take_failure()?;
    }
    Ok(())
}

/// A completion that stores no pass forgets the stored ones before anything can
/// stop it: one of them could fail in this run and still be kept by the next.
/// Only completion jobs reach this module.
fn forget_unless_eligible(stage: &Stage, work_dir: &Path, record: &JobRecord) {
    if keeps_passes(stage) && !eligible(stage, record.kind, record.cache) {
        forget_kept(work_dir, &stage.id);
    }
}

/// The acceptance phases. An eligible run keeps passes bound to the session,
/// the policy and the stage's merge base, and returns what its last phase and
/// its store need; any other run executes every criterion.
pub(super) fn run_completion_acceptance(
    stage: &Stage,
    tree: &JobTree,
    work_dir: &Path,
    record: &JobRecord,
    policy: &str,
    progress: &Arc<Progress>,
) -> Result<Option<KeptRun>> {
    if !eligible(stage, record.kind, record.cache) {
        run_acceptance(stage, tree, work_dir, record.cache, progress)?;
        return Ok(None);
    }
    let config = completion_config(stage, tree, work_dir, record.cache, progress)?;
    child_kept::run_keeping(stage, tree, work_dir, record, policy, config, progress)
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
            let (outcome, output) = check_outcome(label, &checked);
            progress.record(outcome, output);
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

/// Every completion check, each recorded as an outcome under its label; the
/// impact gate leaves the files it vouches for in `slot`.
fn run_completion_checks(
    stage: &Stage,
    tree: &JobTree,
    work_dir: &Path,
    cache: Option<CachePolicy>,
    progress: &Progress,
    learned: &mut Learned,
    slot: &VouchSlot,
) -> Result<()> {
    let policy = std::env::var(super::BUDGET_POLICY_ENV).ok();
    let checks = completion_checks(stage, tree, work_dir, cache, policy.as_deref());
    let sink = &mut |label, checked: Result<()>| {
        observe_impact(&mut learned.impact, label, &checked);
        let (outcome, output) = check_outcome(label, &checked);
        progress.record(outcome, output);
        record_goal_gaps(progress, label, &checked);
        Ok(())
    };
    run_checks_with(&checks, sink, Some(slot))
}

/// A failed goal-backward check is one outcome for the whole check. Its
/// message names each indexed gap (`[artifact n]`, `[wiring n]`,
/// `[wiring_tests n]`, `[reachable n]`), so each is also recorded as its own
/// failed outcome (`artifact-n`, `wiring-n`, `wiring_tests-n`, `reachable-n`):
/// the completion checkpoint keeps outcome labels as criterion ids, which the
/// block guard reads to refuse a block and name the dispute route. A failure
/// with no indexed gap (dead code, a setup error) records nothing more.
pub(super) fn record_goal_gaps(progress: &Progress, label: &str, checked: &Result<()>) {
    let Err(error) = checked else { return };
    if label != "goal-backward" {
        return;
    }
    for id in goal_gap_ids(&format!("{error:#}")) {
        // The goal-backward outcome carries the diagnostic; a gap points to it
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

/// A check's outcome and the full message when it exceeds the summary budget.
pub(super) fn check_outcome(
    label: &str,
    checked: &Result<()>,
) -> (CriterionOutcome, Option<Vec<u8>>) {
    let summary = match checked {
        Ok(()) => format!("✓ {label}"),
        Err(error) => format!("✗ {label}: {error:#}"),
    };
    summarized_outcome(label, checked.is_ok(), summary)
}

pub(super) fn summarized_outcome(
    label: &str,
    passed: bool,
    text: String,
) -> (CriterionOutcome, Option<Vec<u8>>) {
    let (summary, output) = match head_and_tail(&text, 2048, 6016) {
        Cow::Borrowed(_) => (text, None),
        Cow::Owned(excerpt) => (excerpt, Some(text.into_bytes())),
    };
    let outcome = CriterionOutcome {
        label: label.to_string(),
        passed,
        summary,
        log: None,
        duration_ms: None,
        origin: None,
    };
    (outcome, output)
}
