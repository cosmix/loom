//! Goal-backward verification system
//!
//! Validates OUTCOMES, not just task completion:
//! - ARTIFACTS: Files that must exist with actual implementation (not stubs)
//! - WIRING: Critical connections between components (grep patterns)
//! - REACHABLE: Units the source graph must reach from an entry point (plan v2)

#[cfg(test)]
mod artifact_index_contract_tests;
pub mod artifacts;
pub mod dead_code;
mod definition_sites;
pub(crate) mod gap_labels;
#[cfg(test)]
mod gap_labels_contract_tests;
pub(crate) mod plan;
pub mod reachable;
#[cfg(test)]
mod reachable_index_contract_tests;
pub(crate) mod reachable_origins;
pub mod result;
pub(crate) mod static_gaps;
pub mod truths;
pub mod wiring;
pub mod wiring_tests;
mod wiring_v2;

pub use artifacts::{verify_artifacts, verify_regression_test};
pub use dead_code::run_dead_code_check;
pub use result::{GapType, GoalBackwardResult, VerificationGap};
pub use truths::verify_truth_checks;
pub use wiring::verify_wiring;
pub use wiring_tests::verify_wiring_tests;

use crate::context::worktree_graph::build_for_worktree;
use crate::models::dispute::CriterionField;
use crate::plan::schema::{CommandConfinement, StageDefinition};
use crate::stage_cache::StageCache;
use anyhow::Result;
use reachable::{unevaluated_gaps, verify_reachable};
use std::path::Path;

/// Run complete goal-backward verification for a stage
///
/// `tree` is the stage worktree root those commands may use in full (`None`:
/// `working_dir` is the tree). `confinement` is the stage's resolved level for
/// the plan-authored commands this runs (truth checks, wiring tests, dead-code checks);
/// confined, they also use `cache`, the stage's build caches. `plan_version`
/// is the plan's `loom.version`, which selects the wiring rules.
pub fn run_goal_backward_verification(
    stage_def: &StageDefinition,
    working_dir: &Path,
    tree: Option<&Path>,
    confinement: CommandConfinement,
    cache: Option<&StageCache>,
    plan_version: u32,
) -> Result<GoalBackwardResult> {
    let mut gaps = Vec::new();
    // 1. Verify artifacts (files exist with implementation), each gap labelled
    // with its pattern's index
    gaps.extend(artifact_gaps(stage_def, working_dir));

    // 2-3. Verify wiring checks (connections between components) and wiring
    // tests (command-based integration verification), each gap labelled with
    // its entry's index
    gaps.extend(wiring_gaps(
        stage_def,
        working_dir,
        tree,
        confinement,
        cache,
        plan_version,
    )?);

    // 4. Run dead code check if configured
    if let Some(check) = &stage_def.dead_code_check {
        gaps.extend(run_dead_code_check(
            check,
            working_dir,
            tree,
            confinement,
            cache,
        )?);
    }

    // 5. Verify regression test (for bug-fix stages)
    if let Some(ref regression_test) = stage_def.regression_test {
        gaps.extend(artifacts::verify_regression_test(
            regression_test,
            working_dir,
        )?);
    }

    // 6. Verify reachable units (plan version 2)
    gaps.extend(reachable_gaps(stage_def, working_dir, plan_version));

    Ok(GoalBackwardResult::from_gaps(gaps))
}

/// The stage's artifact patterns, verified one pattern at a time so each gap's
/// description starts `[artifact <n>]`: the 0-based index
/// `loom stage dispute-criteria --field artifacts` and `loom stage amend` take.
/// An invalid glob is one gap at its index rather than an error, so the other
/// patterns are still checked and the pattern can be disputed or amended. Any
/// other failure (a match outside the tree, a file past the size bound) fails
/// closed as an unlabelled gap: amending the pattern is not its remedy, so it
/// gets no `[artifact n]` route.
fn artifact_gaps(stage_def: &StageDefinition, working_dir: &Path) -> Vec<VerificationGap> {
    let mut gaps = Vec::new();
    for (index, pattern) in stage_def.artifacts.iter().enumerate() {
        match verify_artifacts(std::slice::from_ref(pattern), working_dir) {
            Ok(found) => gaps.extend(indexed_gaps(CriterionField::Artifacts, index, found)),
            Err(error) if glob::Pattern::new(pattern).is_err() => {
                let gap = VerificationGap::new(
                    GapType::ArtifactMissing,
                    format!("{error:#}"),
                    format!("Correct the artifact pattern: {pattern}"),
                );
                gaps.extend(indexed_gaps(CriterionField::Artifacts, index, vec![gap]));
            }
            Err(error) => gaps.push(VerificationGap::new(
                GapType::ArtifactMissing,
                format!("Artifact pattern '{pattern}' could not be checked: {error:#}"),
                "Fix the cause named above; amending the pattern does not clear it".to_string(),
            )),
        }
    }
    gaps
}

/// The stage's wiring checks and wiring tests, verified one entry at a time so
/// each gap's description starts `[wiring <n>]` or `[wiring_tests <n>]`: the
/// 0-based index `loom stage dispute-criteria --field` takes.
fn wiring_gaps(
    stage_def: &StageDefinition,
    working_dir: &Path,
    tree: Option<&Path>,
    confinement: CommandConfinement,
    cache: Option<&StageCache>,
    plan_version: u32,
) -> Result<Vec<VerificationGap>> {
    let mut gaps = Vec::new();
    for (index, check) in stage_def.wiring.iter().enumerate() {
        let found = verify_wiring(std::slice::from_ref(check), working_dir, plan_version)?;
        gaps.extend(indexed_gaps(CriterionField::Wiring, index, found));
    }
    for (index, test) in stage_def.wiring_tests.iter().enumerate() {
        let tests = std::slice::from_ref(test);
        let found = verify_wiring_tests(tests, working_dir, tree, confinement, cache)?;
        gaps.extend(indexed_gaps(CriterionField::WiringTests, index, found));
    }
    Ok(gaps)
}

/// `gaps` of entry `index` of `field`'s list, each description prefixed with
/// `[<label> <index>]`.
pub(crate) fn indexed_gaps(
    field: CriterionField,
    index: usize,
    gaps: Vec<VerificationGap>,
) -> Vec<VerificationGap> {
    gaps.into_iter()
        .map(|mut gap| {
            gap.description = format!("[{} {index}] {}", field.gap_label(), gap.description);
            gap
        })
        .collect()
}

/// Run a v2 stage's `reachable` checks against one worktree graph, built once
/// for all of them. A graph that cannot be built is one gap per entry, never a
/// pass.
fn reachable_gaps(
    stage_def: &StageDefinition,
    working_dir: &Path,
    plan_version: u32,
) -> Vec<VerificationGap> {
    if plan_version != 2 || stage_def.reachable.is_empty() {
        return Vec::new();
    }
    match build_for_worktree(working_dir) {
        Ok(graph) => verify_reachable(&stage_def.reachable, &graph),
        Err(error) => unevaluated_gaps(&stage_def.reachable, &error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::schema::{SuccessCriteria, WiringCheck, WiringTest};

    fn check(pattern: &str) -> WiringCheck {
        WiringCheck {
            source: "lib.rs".to_string(),
            pattern: pattern.to_string(),
            description: format!("{pattern} is wired"),
            literal: false,
        }
    }

    /// A pattern that matches a link out of the tree fails closed, but is not an
    /// `[artifact n]` gap: amending the pattern is not its remedy.
    #[cfg(unix)]
    #[test]
    fn a_non_glob_artifact_failure_is_a_gap_without_an_index_label() {
        let tmp = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.txt"), "data\n").unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.txt"), tmp.path().join("l.rs"))
            .unwrap();
        let stage_def = StageDefinition {
            artifacts: vec!["l.rs".to_string()],
            ..StageDefinition::default()
        };

        let gaps = artifact_gaps(&stage_def, tmp.path());

        assert_eq!(gaps.len(), 1, "{gaps:?}");
        assert!(
            gaps[0].description.contains("could not be checked"),
            "{gaps:?}"
        );
        assert!(!gaps[0].description.contains("[artifact"), "{gaps:?}");
    }

    #[test]
    fn gaps_name_their_wiring_and_wiring_tests_index() {
        if !crate::process::sandbox_probe::confined_commands_runnable() {
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("lib.rs"), "fn main() { start(); }\n").unwrap();
        let stage_def = StageDefinition {
            wiring: vec![check("start\\(\\)"), check("never_called")],
            wiring_tests: vec![WiringTest {
                name: "always fails".to_string(),
                command: "false".to_string(),
                success_criteria: SuccessCriteria::default(),
                description: None,
            }],
            ..StageDefinition::default()
        };

        let result = run_goal_backward_verification(
            &stage_def,
            tmp.path(),
            None,
            CommandConfinement::default(),
            None,
            1,
        )
        .unwrap();

        let descriptions: Vec<&str> = result
            .gaps()
            .iter()
            .map(|gap| gap.description.as_str())
            .collect();
        assert_eq!(descriptions.len(), 2, "{descriptions:?}");
        assert!(
            descriptions[0].starts_with("[wiring 1] "),
            "{descriptions:?}"
        );
        assert!(descriptions[0].contains("never_called"), "{descriptions:?}");
        assert!(
            descriptions[1].starts_with("[wiring_tests 0] "),
            "{descriptions:?}"
        );
    }
}
