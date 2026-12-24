//! The verification v2 checks at stage completion, each gated on its stage
//! type: the contract check (DESIGN D9), the test-integrity gate (D13),
//! impact-selected tests (D14), the integration-verify reachable
//! re-verification (D11) and the recorded review gate (D12). Later v2 checks
//! belong here too.

use super::aggregated::{combined_dispute_line, gap_indices};
use super::{
    completed_definitions, CheckSink, OutputStream, VerificationChecks, CONTRACTS_LABEL,
    IMPACT_TESTS_LABEL,
};
use crate::context::worktree_graph::{build_for_worktree, WorktreeGraph};
use crate::models::dispute::CriterionField;
use crate::models::stage::StageType;
use crate::plan::schema::StageDefinition;
use crate::verify::criteria::plan_confinement;
use crate::verify::goal_backward::reachable::{unevaluated_gaps, verify_reachable};
use crate::verify::{contracts::completion, impact_tests, integrity, review::gate};
use anyhow::{bail, Context, Result};
use std::path::Path;

/// Run every v2 check, cheap deterministic failures first, handing the
/// contract check, the impact-selected tests and the reachable
/// re-verification to `sink` under their labels. The review gate runs last:
/// every edit made to fix an earlier failure needs a re-review.
///
/// The test-integrity and review gates compare this worktree's change
/// fingerprint with values the loom daemon recorded, so the daemon computes
/// it (`fingerprint::compute`). With `daemon_gates` (the daemon's completion
/// job) they are not run here: the daemon runs both before it queues the job
/// and again when it applies the job's result (`host_verify::gates`).
pub(crate) fn run_v2(
    checks: &VerificationChecks<'_>,
    target_branch: &str,
    sink: &mut CheckSink<'_>,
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
        sink(IMPACT_TESTS_LABEL, run_impact_tests(checks, target_branch))?;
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
fn run_impact_tests(checks: &VerificationChecks<'_>, target_branch: &str) -> Result<()> {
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
    let failures = reachable_report(&checks.stage.id, &definitions, &graph);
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

/// All per-stage reachable failure lines, followed by the combined dispute
/// line when two or more owner stages have gaps.
fn reachable_report(
    iv_stage: &str,
    definitions: &[StageDefinition],
    graph: &Result<WorktreeGraph>,
) -> Vec<String> {
    let mut failures = Vec::new();
    let mut owner_indices = Vec::new();
    for definition in definitions {
        let (lines, indices) = reachable_failures(iv_stage, definition, graph);
        if !indices.is_empty() {
            owner_indices.push((definition.id.clone(), indices));
        }
        failures.extend(lines);
    }
    if let Some(combined) =
        combined_dispute_line(iv_stage, CriterionField::Reachable, &owner_indices)
    {
        failures.push(combined);
    }
    failures
}

/// The failure lines of one completed stage and the `[reachable n]` indices of
/// its gaps: one line per gap, then the dispute `iv_stage` files against that
/// stage's `reachable` list.
fn reachable_failures(
    iv_stage: &str,
    definition: &StageDefinition,
    graph: &Result<WorktreeGraph>,
) -> (Vec<String>, Vec<usize>) {
    let gaps = match graph {
        Ok(graph) => verify_reachable(&definition.reachable, graph),
        Err(error) => unevaluated_gaps(&definition.reachable, error),
    };
    let indices = gap_indices(CriterionField::Reachable, &gaps);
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
    (lines, indices)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::schema::ReachableCheck;

    fn reachable_def(id: &str, symbols: &[&str]) -> StageDefinition {
        StageDefinition {
            id: id.to_string(),
            reachable: symbols
                .iter()
                .map(|s| ReachableCheck {
                    symbol: (*s).to_string(),
                    from: "main".to_string(),
                    min_confidence: None,
                    description: format!("{s} is wired"),
                })
                .collect(),
            ..StageDefinition::default()
        }
    }

    #[test]
    fn two_owners_with_reachable_gaps_print_the_combined_dispute_line() {
        let defs = vec![
            reachable_def("alpha", &["a0", "a1"]),
            reachable_def("beta", &["b0"]),
        ];
        let graph: Result<WorktreeGraph> = Err(anyhow::anyhow!("no graph"));
        let lines = reachable_report("iv", &defs, &graph);
        assert_eq!(
            lines.last().map(String::as_str),
            Some(
                "One cause for several stages: loom stage dispute-criteria iv --field reachable \
                 --criterion alpha:0 --criterion alpha:1 --criterion beta:0 --reason \"<why>\""
            ),
            "{lines:?}"
        );
    }

    #[test]
    fn one_owner_with_reachable_gaps_omits_the_combined_dispute_line() {
        let defs = vec![reachable_def("alpha", &["a0"])];
        let graph: Result<WorktreeGraph> = Err(anyhow::anyhow!("no graph"));
        let lines = reachable_report("iv", &defs, &graph);
        assert!(
            lines
                .iter()
                .all(|line| !line.contains("One cause for several stages:")),
            "{lines:?}"
        );
    }
}
