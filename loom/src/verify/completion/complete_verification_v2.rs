//! The verification v2 checks at stage completion, each gated on its stage
//! type: the contract check (DESIGN D9), the test-integrity gate (D13),
//! impact-selected tests (D14), the integration-verify reachable
//! re-verification (D11) and the recorded review gate (D12). Later v2 checks
//! belong here too.

use super::{
    completed_definitions, CheckSink, OutputStream, VerificationChecks, VouchSlot, CONTRACTS_LABEL,
    IMPACT_TESTS_LABEL,
};
use crate::context::worktree_graph::{build_for_worktree, WorktreeGraph};
use crate::models::stage::StageType;
use crate::plan::schema::StageDefinition;
use crate::verify::criteria::plan_confinement;
use crate::verify::goal_backward::reachable::{unevaluated_gaps, verify_reachable};
use crate::verify::{contracts::completion, impact_tests, integrity, review::gate};
use anyhow::{bail, Context, Result};
use std::path::Path;

/// [`run_v2_with`] without a vouch slot, for tests of the checks alone;
/// production code reaches the checks through `run_checks_with`.
#[cfg(test)]
pub(crate) fn run_v2(
    checks: &VerificationChecks<'_>,
    target_branch: &str,
    sink: &mut CheckSink<'_>,
) -> Result<()> {
    run_v2_with(checks, target_branch, sink, None)
}

/// Run every v2 check, cheap deterministic failures first, handing the
/// contract check, the impact-selected tests and the reachable
/// re-verification to `sink` under their labels; the impact gate leaves the
/// files it vouches for in `slot`. The review gate runs last: every edit made
/// to fix an earlier failure needs a re-review.
///
/// The test-integrity and review gates compare this worktree's change
/// fingerprint with values the loom daemon recorded, so the daemon computes
/// it (`fingerprint::compute`). With `daemon_gates` (the daemon's completion
/// job) they are not run here: the daemon runs both before it queues the job
/// and again when it applies the job's result (`host_verify::gates`).
pub(crate) fn run_v2_with(
    checks: &VerificationChecks<'_>,
    target_branch: &str,
    sink: &mut CheckSink<'_>,
    slot: Option<&VouchSlot>,
) -> Result<()> {
    let (stage, work_dir) = (checks.stage, checks.work_dir);
    let standard = stage.stage_type == StageType::Standard;
    let integration = stage.stage_type == StageType::IntegrationVerify;
    if standard && !stage.contracts.is_empty() {
        sink(CONTRACTS_LABEL, check_contracts(checks))?;
    }
    if (standard || integration) && !checks.daemon_gates {
        let worktree_root = worktree(checks, "check test integrity in")?;
        integrity::check(stage, work_dir, worktree_root, target_branch)?;
    }
    if standard {
        sink(
            IMPACT_TESTS_LABEL,
            run_impact_tests(checks, target_branch, slot),
        )?;
    }
    if integration {
        sink("reachable", reverify_reachable(checks))?;
    }
    if checks.daemon_gates {
        if gate::covers(stage) {
            (checks.emit)(OutputStream::Stdout, "Test integrity and the review gate are checked by the loom daemon when it applies this completion.");
        }
        return Ok(());
    }
    gate::check_at_completion(stage, work_dir, checks.worktree_root, target_branch)
}

/// DESIGN D9: every frozen contract still passes on the stage's tree.
fn check_contracts(checks: &VerificationChecks<'_>) -> Result<()> {
    let worktree_root = worktree(checks, "check contracts in")?;
    let acceptance_dir = checks.acceptance_dir.unwrap_or(Path::new("."));
    completion::check(
        checks.stage,
        checks.work_dir,
        acceptance_dir,
        worktree_root,
        checks.cache,
    )
}

/// The stage's worktree, which every check reading the tree needs.
fn worktree<'a>(checks: &VerificationChecks<'a>, purpose: &str) -> Result<&'a Path> {
    checks
        .worktree_root
        .with_context(|| format!("Stage '{}': no worktree to {purpose}", checks.stage.id))
}

/// DESIGN D14: the tests that reach what the stage changed since its merge
/// base with `target_branch` pass. A test that cannot be selected or run, one
/// whose tests fail at the base with at least as many failures counted, and
/// one a dispute accepted are notes, never failures. A failure is
/// `impact_tests::ImpactTestsFailed`, which `complete` records for a dispute.
/// A conclusive passing run leaves the files it vouches for in `slot`.
fn run_impact_tests(
    checks: &VerificationChecks<'_>,
    target_branch: &str,
    slot: Option<&VouchSlot>,
) -> Result<()> {
    (checks.emit)(OutputStream::Stdout, "Running impact-selected tests...");
    let working_dir = checks.acceptance_dir.unwrap_or(Path::new("."));
    let work_dir = checks.work_dir;
    let config = impact_tests::criteria_config(
        work_dir,
        plan_confinement(work_dir),
        checks.worktree_root,
        checks.cache,
    );
    let outcome = impact_tests::run(checks.stage, work_dir, working_dir, &config, target_branch)?;
    for note in &outcome.notes {
        (checks.emit)(OutputStream::Stdout, &format!("  Note: {note}"));
    }
    for ran in &outcome.ran {
        (checks.emit)(OutputStream::Stdout, &format!("  ✓ {ran}"));
    }
    // Never an empty set for `None`: the kept ledger reads `None` as no evidence.
    if let (Some(slot), Some(vouched)) = (slot, outcome.vouched) {
        slot.set(vouched);
    }
    Ok(())
}

/// DESIGN D11: every completed stage's `reachable` checks still hold on the
/// merged tree. One graph serves every stage and is built from the worktree
/// root: joining a stage's `working_dir` onto the already-resolved
/// `acceptance_dir` would apply a `working_dir` twice. A graph that cannot be
/// built fails every entry, so each still carries the label a dispute names.
fn reverify_reachable(checks: &VerificationChecks<'_>) -> Result<()> {
    let definitions: Vec<StageDefinition> = completed_definitions(checks.work_dir)?
        .into_iter()
        .filter(|definition| !definition.reachable.is_empty())
        .collect();
    if definitions.is_empty() {
        return Ok(());
    }
    (checks.emit)(
        OutputStream::Stdout,
        "Running aggregated reachable re-verification...",
    );
    let worktree_root = worktree(checks, "re-verify reachable units in")?;
    let graph = build_for_worktree(worktree_root)
        .context("building the worktree source graph for reachable re-verification");
    let failures: Vec<String> = definitions
        .iter()
        .flat_map(|definition| reachable_failures(&checks.stage.id, definition, &graph))
        .collect();
    if failures.is_empty() {
        (checks.emit)(
            OutputStream::Stdout,
            "Aggregated reachable re-verification passed!",
        );
        return Ok(());
    }
    bail!(
        "Aggregated reachable re-verification failed on the merged tree:\n  - {}",
        failures.join("\n  - ")
    )
}

/// The failure lines of one completed stage: one per gap, then the dispute
/// `iv_stage` files against that stage's `reachable` list.
fn reachable_failures(
    iv_stage: &str,
    definition: &StageDefinition,
    graph: &Result<WorktreeGraph>,
) -> Vec<String> {
    let gaps = match graph {
        Ok(graph) => verify_reachable(&definition.reachable, graph),
        Err(error) => unevaluated_gaps(&definition.reachable, error),
    };
    let owner = &definition.id;
    let mut lines: Vec<String> = gaps
        .iter()
        .map(|gap| {
            format!(
                "stage '{owner}': {}\n    → {}",
                gap.description, gap.suggestion
            )
        })
        .collect();
    if !lines.is_empty() {
        lines.push(format!(
            "A reachable entry no correct work could satisfy: loom stage dispute-criteria \
             {iv_stage} --field reachable --owner-stage {owner} --criterion-index <n> \
             --reason \"<why>\""
        ));
    }
    lines
}
