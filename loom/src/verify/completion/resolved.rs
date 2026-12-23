//! Completion checks for a trusted resolver result before merge landing.

use anyhow::{Context, Result};
use std::path::Path;

use super::{run_checks, CompletionFailure, OutputStream, VerificationChecks};
use crate::fs::stage_store::update_stage;
use crate::handoff::completion::content::VerificationSnapshot;
use crate::models::stage::{Stage, StageStatus};
use crate::utils::truncate_for_display;
use crate::verify::criteria::output::format_criterion_result;
use crate::verify::criteria::{
    confined_stage_cache, memory_journals_grant, plan_confinement, plan_local_binding,
    resolve_confinement, run_acceptance_with_config, CriteriaConfig, CriterionResult,
};
use crate::verify::execution_paths::resolve_acceptance_dir;
use crate::verify::integrity;
use crate::verify::review::gate;

/// Verify a resolver's result for a landing the daemon decides alone: a wiring
/// or duplicate detector that cannot run fails the completion, as it does for
/// a daemon completion job, since nobody reads a warning here.
pub(crate) fn verify_resolved_completion(
    stage: &Stage,
    work_dir: &Path,
    emit: fn(OutputStream, &str),
) -> Result<Stage> {
    verify_resolved(stage, work_dir, emit, true)
}

/// [`verify_resolved_completion`] for an operator at a terminal, who reads the
/// warning a detector that cannot run leaves and decides for themselves.
pub(crate) fn verify_resolved_completion_for_operator(
    stage: &Stage,
    work_dir: &Path,
    emit: fn(OutputStream, &str),
) -> Result<Stage> {
    verify_resolved(stage, work_dir, emit, false)
}

/// Verify the resolved worktree and preserve the original ancestry proof.
fn verify_resolved(
    stage: &Stage,
    work_dir: &Path,
    emit: fn(OutputStream, &str),
    fail_closed: bool,
) -> Result<Stage> {
    let repo = crate::fs::work_dir::WorkDir::new(work_dir)?
        .main_project_root()
        .context("completion repository is unavailable")?;
    crate::git::merge::check_resolved_worktree(&repo, &stage.id, stage.completed_commit.as_deref())
        .map_err(anyhow::Error::msg)?;
    let root = crate::git::worktree::stage_worktree_path(stage, &repo)?;
    let acceptance_dir = resolve_acceptance_dir(Some(&root), stage.working_dir.as_deref())?;
    let snapshot = VerificationSnapshot::capture(stage, work_dir)?;
    check_recorded_gates(stage, work_dir, &repo, &root).context(BeforeCriteria)?;
    run_acceptance(stage, work_dir, &root, acceptance_dir.as_deref(), emit)?;
    run_checks(
        &VerificationChecks {
            stage,
            stage_id: &stage.id,
            acceptance_dir: acceptance_dir.as_deref(),
            worktree_root: Some(&root),
            daemon_gates: false,
            fail_closed,
            cache: None,
            expected_policy: None,
            emit,
            work_dir,
        },
        &mut |_, checked| checked,
    )?;
    update_stage(&stage.id, work_dir, |current| {
        anyhow::ensure!(
            matches!(
                current.status,
                StageStatus::MergeConflict | StageStatus::MergeBlocked
            ),
            "stage left merge resolution during verification"
        );
        snapshot.validate_locked(current, work_dir)?;
        current.completed_commit = Some(snapshot.commit.clone());
        Ok(())
    })
}

/// Context of a refusal by [`check_recorded_gates`]: no criterion has run.
#[derive(Debug)]
struct BeforeCriteria;

impl std::fmt::Display for BeforeCriteria {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("refused before the acceptance criteria ran")
    }
}

/// Whether `error`, from [`verify_resolved_completion`], refuses the committed
/// merge only for lack of a review round. The same gate failing after the
/// criteria ran judges a tree they changed, which no round over the committed
/// merge clears.
pub(crate) fn lacks_only_a_review(error: &anyhow::Error) -> bool {
    error.is::<BeforeCriteria>() && gate::ReviewDue::is_cause_of(error)
}

/// The test-integrity and review gates, before the criteria: they compare
/// recorded state with the committed tree, so a resolution that fails one
/// costs no acceptance run. [`run_checks`] runs both again on the tree the
/// criteria leave.
fn check_recorded_gates(stage: &Stage, work_dir: &Path, repo: &Path, root: &Path) -> Result<()> {
    if !gate::covers(stage) {
        return Ok(());
    }
    let target_branch = crate::fs::resolve_target_branch_from_config(work_dir, repo)?;
    integrity::check(stage, work_dir, root, &target_branch)?;
    gate::check_at_completion(stage, work_dir, Some(root), &target_branch)
}

/// Run the landing's acceptance criteria with no pass cache: a check is never
/// evidence for landing. Each landing reruns the criteria, which blocks the
/// daemon tick for as long as they take; revisit if landing gates move off the
/// tick. The contract and impact checks at landing still read the cache
/// (`contracts::completion::check`, `impact_tests::criteria_config`), which is
/// safe because a resolver's check stores nothing (`host_verify::child_policy`),
/// so a pass there came from a stage session's own run of that content.
fn run_acceptance(
    stage: &Stage,
    work_dir: &Path,
    root: &Path,
    acceptance_dir: Option<&Path>,
    emit: fn(OutputStream, &str),
) -> Result<()> {
    if stage.acceptance.is_empty() {
        return Ok(());
    }
    emit(
        OutputStream::Stdout,
        &format!("Running acceptance criteria for stage '{}'...", stage.id),
    );
    if let Some(dir) = acceptance_dir {
        emit(
            OutputStream::Stdout,
            &format!("  (working directory: {})", dir.display()),
        );
    }
    let config = acceptance_config(stage, work_dir, root)?;
    let result = run_acceptance_with_config(stage, acceptance_dir, &config)
        .context("Failed to run acceptance criteria")?;
    for (index, criterion) in result.results().iter().enumerate() {
        emit(
            OutputStream::Stdout,
            &format_criterion_result(index, criterion, &stage.setup),
        );
    }
    if !result.all_passed() {
        emit(
            OutputStream::Stderr,
            &format!("Acceptance criteria FAILED for stage '{}'", stage.id),
        );
        return Err(CompletionFailure::AcceptanceFailed {
            stage_id: stage.id.clone(),
            failed: failed_commands(result.results()),
        }
        .into());
    }
    emit(OutputStream::Stdout, "All acceptance criteria passed!");
    Ok(())
}

/// The landing's acceptance configuration in the worktree `root`: no pass
/// cache, the stage's build cache for confined commands, and the plan's memory
/// journals for a knowledge-distill stage.
fn acceptance_config(stage: &Stage, work_dir: &Path, root: &Path) -> Result<CriteriaConfig> {
    let plan = plan_confinement(work_dir);
    let confinement = resolve_confinement(stage.sandbox.command_confinement, plan);
    Ok(CriteriaConfig::default()
        .with_plan_confinement(plan)
        .with_plan_local_binding(plan_local_binding(work_dir))
        .with_tree_root(Some(root))
        .with_stage_cache(confined_stage_cache(work_dir, &stage.id, confinement)?)
        .with_memory_journals(memory_journals_grant(stage, work_dir)?))
}

/// The failing commands on one line, for the refusal a resolver reads. The
/// bounds leave room in the refusal for the rest of its text.
fn failed_commands(results: &[CriterionResult]) -> String {
    const COMMAND_MAX_CHARS: usize = 200;
    const LIST_MAX_CHARS: usize = 1024;
    let commands = results
        .iter()
        .filter(|criterion| !criterion.passed())
        .map(|criterion| truncate_for_display(&criterion.command, COMMAND_MAX_CHARS))
        .collect::<Vec<_>>()
        .join("; ");
    truncate_for_display(&commands, LIST_MAX_CHARS)
}

#[cfg(test)]
#[path = "resolved_tests.rs"]
mod tests;
