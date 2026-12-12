//! The completion gates that read the tree and run no criterion command. A
//! completion runs them before acceptance, so a gap fails it at once, and
//! `loom check --static` runs them alone. The checks that follow acceptance
//! (`run_checks`) run them again on the final tree.

use std::path::Path;

use anyhow::{bail, Context, Result};

use super::{
    gap_list, knowledge, run_duplicate_check, run_unwired_check, CheckSink, CompletionFailure,
    OutputStream, VerificationChecks, FROZEN_FILES_LABEL,
};
use crate::fs::work_dir::WorkDir;
use crate::models::stage::{Stage, StageType};
use crate::verify::contracts::{drift::drift_lines, store::load_freeze};
use crate::verify::goal_backward::plan::{self, LoadedGoal};
use crate::verify::{integrity, review::gate};

/// The line a completion that stopped on static gaps ends with.
pub(crate) const STATIC_GAPS_LINE: &str = "acceptance not run: fix the static gaps first";

pub(crate) struct StaticOutcome {
    /// Gates that reported a gap.
    pub failed: usize,
    /// Deferred wiring entries and the review gate's state, one line each.
    pub notes: Vec<String>,
}

/// Run every static gate that applies to the stage, handing each one's label
/// and outcome to `sink`. A sink `Err` stops the run.
pub(crate) fn run_static(
    checks: &VerificationChecks<'_>,
    sink: &mut CheckSink<'_>,
) -> Result<StaticOutcome> {
    let repo_root = WorkDir::new(checks.work_dir)?
        .main_project_root()
        .context("completion repository is unavailable")?;
    let base = crate::fs::resolve_target_branch_from_config(checks.work_dir, &repo_root)?;
    let root = checks.worktree_root.with_context(|| {
        format!(
            "Stage '{}': no worktree to read the static gates from",
            checks.stage_id
        )
    })?;
    let mut failed = 0;
    let mut notes = Vec::new();
    run_gates(
        checks,
        (root, &repo_root, &base),
        &mut notes,
        &mut |label, checked| {
            failed += usize::from(checked.is_err());
            sink(label, checked)
        },
    )?;
    if !checks.daemon_gates && gate::covers(checks.stage) {
        notes.push(review_note(checks, root, &base));
    }
    Ok(StaticOutcome { failed, notes })
}

/// `Ok` when no gate failed, else an error whose message is [`STATIC_GAPS_LINE`].
pub(crate) fn ensure_clean(outcome: &StaticOutcome) -> Result<()> {
    if outcome.failed > 0 {
        bail!(STATIC_GAPS_LINE);
    }
    Ok(())
}

fn run_gates(
    checks: &VerificationChecks<'_>,
    (root, repo_root, base): (&Path, &Path, &str),
    notes: &mut Vec<String>,
    sink: &mut CheckSink<'_>,
) -> Result<()> {
    let (stage, work_dir) = (checks.stage, checks.work_dir);
    sink("knowledge", knowledge::check(root, repo_root, base, stage))?;
    let definition = plan::load_optional(checks.stage_id, work_dir, checks.expected_policy)?;
    if let Some(goal) = definition.as_ref().filter(|goal| goal.has_checks()) {
        sink("goal-backward", goal_gate(checks, goal, notes))?;
    }
    sink("unwired", run_unwired_check(checks, root, base))?;
    sink("duplicates", run_duplicate_check(checks, root, base))?;
    let acceptance_dir = checks.acceptance_dir.unwrap_or(Path::new("."));
    let frozen = frozen_files_gate(stage, work_dir, acceptance_dir, root);
    sink(FROZEN_FILES_LABEL, frozen)?;
    // With `daemon_gates` the daemon checks test integrity itself at apply.
    if !checks.daemon_gates && gate::covers(stage) {
        let checked = integrity::check(stage, work_dir, root, base);
        sink("test-integrity", checked)?;
    }
    Ok(())
}

/// The `wiring` and `reachable` gaps. The error names each indexed gap, which
/// is where a host job's `wiring-n` outcomes come from.
fn goal_gate(
    checks: &VerificationChecks<'_>,
    goal: &LoadedGoal,
    notes: &mut Vec<String>,
) -> Result<()> {
    let verification_dir = checks.acceptance_dir.unwrap_or(Path::new("."));
    let found = goal.static_gaps(verification_dir, checks.stage.plan_version)?;
    notes.extend(found.deferred);
    if found.gaps.is_empty() {
        return Ok(());
    }
    for gap in &found.gaps {
        (checks.emit)(
            OutputStream::Stderr,
            &format!("  ✗ {:?}: {}", gap.gap_type, gap.description),
        );
        (checks.emit)(OutputStream::Stderr, &format!("    → {}", gap.suggestion));
    }
    Err(CompletionFailure::GoalBackwardFailed {
        stage_id: checks.stage_id.to_string(),
        gaps: gap_list(&found.gaps),
    }
    .into())
}

/// Every frozen file of a `standard` stage's contracts is present and
/// unchanged. Compares hashes only: no contract runs.
fn frozen_files_gate(
    stage: &Stage,
    work_dir: &Path,
    acceptance_dir: &Path,
    root: &Path,
) -> Result<()> {
    if stage.stage_type != StageType::Standard || stage.contracts.is_empty() {
        return Ok(());
    }
    let Some(record) = load_freeze(work_dir, &stage.id)? else {
        return Ok(());
    };
    let lines = drift_lines(&record, acceptance_dir, root)?;
    if !lines.is_empty() {
        bail!("{}", lines.join("; "));
    }
    Ok(())
}

/// The review gate's state, for information: it never counts as a gap here.
fn review_note(checks: &VerificationChecks<'_>, root: &Path, base: &str) -> String {
    match gate::check_at_completion(checks.stage, checks.work_dir, Some(root), base) {
        Ok(()) => "review gate (information): satisfied for the current tree".to_string(),
        Err(error) => {
            let message = format!("{error:#}");
            let first = message.lines().next().unwrap_or_default();
            format!("review gate (information): not satisfied: {first}")
        }
    }
}

#[cfg(test)]
#[path = "static_gates_tests.rs"]
mod tests;
