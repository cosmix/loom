//! The goal checks that only read the tree: `wiring` and `reachable`. Nothing
//! here runs a command (wiring tests, dead-code and truth checks stay with
//! the full goal-backward run).

use std::path::Path;

use anyhow::Result;

use super::{indexed_gaps, reachable_gaps, verify_wiring, VerificationGap};
use crate::models::dispute::CriterionField;
use crate::plan::schema::{StageDefinition, WiringCheck};

pub(crate) struct StaticGoal {
    pub gaps: Vec<VerificationGap>,
    /// One line per wiring entry whose source file does not exist yet.
    pub deferred: Vec<String>,
}

/// The stage's `wiring` and `reachable` gaps, each wiring entry verified alone
/// so its gap starts `[wiring <n>]`; a reachable gap starts `[reachable <n>]`.
/// A wiring entry whose source does not exist yet is deferred: the file may
/// still be to come.
pub(crate) fn static_goal_gaps(
    stage_def: &StageDefinition,
    working_dir: &Path,
    plan_version: u32,
) -> Result<StaticGoal> {
    let mut gaps = Vec::new();
    let mut deferred = Vec::new();
    for (index, check) in stage_def.wiring.iter().enumerate() {
        if source_absent(check, working_dir) {
            deferred.push(format!(
                "[wiring {index}] {} (source `{}` does not exist yet)",
                check.description, check.source
            ));
            continue;
        }
        let found = verify_wiring(std::slice::from_ref(check), working_dir, plan_version)?;
        gaps.extend(indexed_gaps(CriterionField::Wiring, index, found));
    }
    gaps.extend(reachable_gaps(stage_def, working_dir, plan_version));
    Ok(StaticGoal { gaps, deferred })
}

/// Whether `check` names no file: a glob matching none, or a missing path. A
/// glob that does not parse is not absent, so `verify_wiring` reports it.
fn source_absent(check: &WiringCheck, working_dir: &Path) -> bool {
    if !check.source.contains(['*', '?', '[']) {
        return !working_dir.join(&check.source).exists();
    }
    let base = glob::Pattern::escape(&working_dir.to_string_lossy());
    glob::glob(&format!("{base}/{}", check.source))
        .is_ok_and(|mut paths| !paths.any(|path| path.is_ok_and(|path| path.is_file())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gaps_of(source: &str, pattern: &str, plan_version: u32) -> StaticGoal {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("lib.rs"), "fn main() { start(); }\n").unwrap();
        let stage_def = StageDefinition {
            wiring: vec![WiringCheck {
                source: source.to_string(),
                pattern: pattern.to_string(),
                description: "wired".to_string(),
                literal: false,
            }],
            ..StageDefinition::default()
        };
        static_goal_gaps(&stage_def, tmp.path(), plan_version).unwrap()
    }

    #[test]
    fn a_wiring_entry_with_a_missing_source_is_deferred_not_a_gap() {
        let goal = gaps_of("src/x.rs", "start", 1);

        assert!(goal.gaps.is_empty(), "{:?}", goal.gaps);
        assert_eq!(goal.deferred.len(), 1, "{:?}", goal.deferred);
    }

    #[test]
    fn a_found_pattern_is_no_gap() {
        let goal = gaps_of("lib.rs", "start\\(\\)", 1);

        assert!(goal.gaps.is_empty(), "{:?}", goal.gaps);
        assert!(goal.deferred.is_empty(), "{:?}", goal.deferred);
    }

    #[test]
    fn a_missing_pattern_in_an_existing_file_is_a_wiring_zero_gap() {
        let goal = gaps_of("lib.rs", "never_called", 1);

        assert_eq!(goal.gaps.len(), 1, "{:?}", goal.gaps);
        let description = &goal.gaps[0].description;
        assert!(description.starts_with("[wiring 0] "), "{description}");
        assert!(goal.deferred.is_empty(), "{:?}", goal.deferred);
    }

    #[test]
    fn a_glob_source_matching_nothing_is_deferred() {
        let goal = gaps_of("src/**/*.rs", "start", 2);

        assert!(goal.gaps.is_empty(), "{:?}", goal.gaps);
        assert_eq!(goal.deferred.len(), 1, "{:?}", goal.deferred);
    }
}
