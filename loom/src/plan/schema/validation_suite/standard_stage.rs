//! Whole-suite runs in a stage that is not integration-verify.

use std::path::{Path, PathBuf};

use super::super::types::{AcceptanceCriterion, StageDefinition};
use super::super::validation::v2_lints::runs_full_suite;
use super::{classify, LINT_CWD};
use crate::utils::truncate_for_display;

/// The filtered commands a warning names, one per ecosystem.
const SCOPED_EXAMPLES: &str =
    "cargo test --lib store::load, pytest tests/store/test_load.py, go test ./store/...";

/// Where the unfiltered suite of a stage that is not integration-verify belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::plan::schema) enum SuiteGate {
    /// In the plan's integration-verify stage.
    IntegrationVerify,
    /// In this stage's own acceptance: the sole standard stage, with review dimensions.
    OwnAcceptance,
    /// The plan's only standard stage, without the review dimensions that would let it
    /// carry the suite.
    OnlyStageUnreviewed,
}

pub(super) fn warn_suites(
    stage: &StageDefinition,
    repo_root: Option<&Path>,
    gate: SuiteGate,
    warnings: &mut Vec<String>,
) {
    let cwd = repo_root.map_or_else(
        || PathBuf::from(&stage.working_dir),
        |root| root.join(&stage.working_dir),
    );
    if gate == SuiteGate::OwnAcceptance {
        warn_non_exclusive_suites(stage, &cwd, warnings);
    } else {
        warn_acceptance_suites(stage, gate, warnings);
    }
    warn_unit_suites(stage, &cwd, gate, warnings);
}

fn warn_acceptance_suites(stage: &StageDefinition, gate: SuiteGate, warnings: &mut Vec<String>) {
    let remedy = if gate == SuiteGate::IntegrationVerify {
        ", and leave the unfiltered suite to the integration-verify stage"
    } else {
        "; this is the plan's only standard stage, so its own acceptance carries the \
         unfiltered suite, marked exclusive: true, once it has `code_review.dimensions`"
    };
    for (idx, criterion) in stage.acceptance.iter().enumerate() {
        let command = criterion.command();
        let Some(run) = classify(command, Path::new(LINT_CWD)).filter(|run| run.full) else {
            continue;
        };
        let head = truncate_for_display(command, 80);
        warnings.push(format!(
            "Stage '{}': Acceptance criterion #{} runs the whole test suite ({}) ('{}'); prove \
             this stage's own code with a filtered run ({SCOPED_EXAMPLES}){remedy}.",
            stage.id,
            idx + 1,
            run.adapter.name(),
            head
        ));
    }
}

/// Reads a suite as the lint that accepts the sole stage does
/// (`v2_lints/bookends.rs`), so every accepted suite lacking `exclusive` warns.
fn warn_non_exclusive_suites(stage: &StageDefinition, cwd: &Path, warnings: &mut Vec<String>) {
    for (idx, criterion) in stage.acceptance.iter().enumerate() {
        let exclusive =
            matches!(criterion, AcceptanceCriterion::Extended(check) if check.exclusive);
        if exclusive {
            continue;
        }
        if runs_full_suite(criterion.command(), cwd) {
            warnings.push(format!(
                "Stage '{}': Acceptance criterion #{} is this plan's whole-suite run and shares \
                 the checkout with the stage's other criteria; mark it exclusive: true.",
                stage.id,
                idx + 1,
            ));
        }
    }
}

fn warn_unit_suites(
    stage: &StageDefinition,
    cwd: &Path,
    gate: SuiteGate,
    warnings: &mut Vec<String>,
) {
    let owner = if gate == SuiteGate::IntegrationVerify {
        "the integration-verify stage"
    } else {
        "this stage's gate"
    };
    for unit in &stage.units {
        for (idx, check) in unit.check.iter().enumerate() {
            let command = check.command();
            let Some(run) = classify(command, cwd).filter(|run| run.full) else {
                continue;
            };
            let head = truncate_for_display(command, 80);
            warnings.push(format!(
                "Stage '{}': Unit '{}' check #{} runs the whole test suite ({}) '{}'; prove \
                 the unit with a filtered run and leave the unfiltered suite to {owner}.",
                stage.id,
                unit.id,
                idx + 1,
                run.adapter.name(),
                head,
            ));
        }
    }
}
