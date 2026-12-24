//! Aggregated wiring re-verification: an integration-verify stage re-runs
//! every completed stage's wiring checks on its merged tree.

use anyhow::{bail, Result};
use std::path::Path;

use super::{load_parsed_plan, OutputStream, VerificationChecks};
use crate::models::dispute::CriterionField;
use crate::models::stage::StageStatus;
use crate::plan::schema::StageDefinition;
use crate::verify::goal_backward::{indexed_gaps, VerificationGap};

/// Re-verify the wiring of every completed stage. Every stage of one plan
/// shares `plan_version`, so the finishing stage's version applies to all.
pub(super) fn aggregated_wiring(
    checks: &VerificationChecks<'_>,
    worktree_root: &Path,
) -> Result<()> {
    let mut all_gaps = Vec::new();
    let mut owner_indices = Vec::new();
    for definition in completed_definitions(checks.work_dir)? {
        let gaps = stage_wiring_gaps(checks, &definition, worktree_root)?;
        let indices = gap_indices(CriterionField::Wiring, &gaps);
        if !indices.is_empty() {
            owner_indices.push((definition.id, indices));
        }
        all_gaps.extend(gaps);
    }
    if let Some(combined) =
        combined_dispute_line(&checks.stage.id, CriterionField::Wiring, &owner_indices)
    {
        (checks.emit)(OutputStream::Stderr, &combined);
    }
    if !all_gaps.is_empty() {
        bail!(
            "Aggregated wiring re-verification failed with {} issue(s)",
            all_gaps.len()
        );
    }
    (checks.emit)(
        OutputStream::Stdout,
        "Aggregated wiring re-verification passed!",
    );
    Ok(())
}

/// The unique indices parsed from leading `[<label> <n>]` prefixes of `gaps`,
/// in first-seen order.
pub(super) fn gap_indices(field: CriterionField, gaps: &[VerificationGap]) -> Vec<usize> {
    let prefix = format!("[{} ", field.gap_label());
    let mut indices = Vec::new();
    for gap in gaps {
        let Some(index) = gap
            .description
            .strip_prefix(&prefix)
            .and_then(|rest| rest.split_once(']'))
            .and_then(|(num, _)| num.parse::<usize>().ok())
        else {
            continue;
        };
        if !indices.contains(&index) {
            indices.push(index);
        }
    }
    indices
}

/// The combined dispute hint when two or more owner stages have gaps, naming
/// every `(owner_stage, index)` pair as `--criterion <stage>:<n>`.
pub(super) fn combined_dispute_line(
    iv_stage: &str,
    field: CriterionField,
    owner_indices: &[(String, Vec<usize>)],
) -> Option<String> {
    let with_gaps: Vec<_> = owner_indices
        .iter()
        .filter(|(_, indices)| !indices.is_empty())
        .collect();
    if with_gaps.len() < 2 {
        return None;
    }
    let criteria: Vec<String> = with_gaps
        .iter()
        .flat_map(|(stage, indices)| {
            indices
                .iter()
                .map(move |index| format!("--criterion {stage}:{index}"))
        })
        .collect();
    Some(format!(
        "One cause for several stages: loom stage dispute-criteria {iv_stage} \
         --field {} {} --reason \"<why>\"",
        field.as_str(),
        criteria.join(" ")
    ))
}

/// The plan definition of every `Completed` stage, in stage-list order.
pub(crate) fn completed_definitions(work_dir: &Path) -> Result<Vec<StageDefinition>> {
    let stages = crate::fs::stage_store::list_all_stages(work_dir)?;
    let Some(plan) = load_parsed_plan(work_dir)? else {
        bail!("Could not load plan for aggregated re-verification");
    };
    let definitions = &plan.metadata.loom.stages;
    Ok(stages
        .iter()
        .filter(|stage| stage.status == StageStatus::Completed)
        .filter_map(|stage| definitions.iter().find(|item| item.id == stage.id).cloned())
        .collect())
}

fn stage_wiring_gaps(
    checks: &VerificationChecks<'_>,
    definition: &StageDefinition,
    worktree_root: &Path,
) -> Result<Vec<VerificationGap>> {
    if definition.wiring.is_empty() {
        return Ok(Vec::new());
    }
    let stage_id = &definition.id;
    (checks.emit)(
        OutputStream::Stdout,
        &format!("  Re-verifying wiring from stage '{stage_id}'..."),
    );
    let working_dir = if definition.working_dir == "." {
        worktree_root.to_path_buf()
    } else {
        worktree_root.join(&definition.working_dir)
    };
    let mut gaps = Vec::new();
    for (index, check) in definition.wiring.iter().enumerate() {
        let found = crate::verify::goal_backward::verify_wiring(
            std::slice::from_ref(check),
            &working_dir,
            checks.stage.plan_version,
        )?;
        gaps.extend(indexed_gaps(CriterionField::Wiring, index, found));
    }
    for gap in &gaps {
        (checks.emit)(
            OutputStream::Stderr,
            &format!("    ✗ {stage_id}: {}", gap.description),
        );
    }
    if !gaps.is_empty() {
        // The index names THIS stage's wiring list, which the integration-verify
        // stage's own `--field wiring` index does not reach.
        (checks.emit)(
            OutputStream::Stderr,
            &format!(
                "    A check no correct work could pass: loom stage dispute-criteria {} \
                 --field wiring --owner-stage {stage_id} --criterion-index <n> --reason \"<why>\"",
                checks.stage.id
            ),
        );
    }
    Ok(gaps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::stage::{Stage, StageType, WiringCheck};
    use std::cell::RefCell;

    thread_local! {
        static STDERR: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn capture(stream: OutputStream, line: &str) {
        if matches!(stream, OutputStream::Stderr) {
            STDERR.with(|lines| lines.borrow_mut().push(line.to_string()));
        }
    }

    fn check(pattern: &str) -> WiringCheck {
        WiringCheck {
            source: "src/lib.rs".to_string(),
            pattern: pattern.to_string(),
            description: format!("{pattern} is wired"),
            literal: false,
        }
    }

    /// Each gap names the index into the OWNER's list, and the failure tells
    /// the integration-verify stage how to dispute exactly that entry.
    #[test]
    fn a_gap_names_the_owners_index_and_the_owner_stage_dispute() {
        let tree = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tree.path().join("src")).unwrap();
        std::fs::write(tree.path().join("src/lib.rs"), "fn present() {}\n").unwrap();
        let iv = Stage {
            id: "iv".to_string(),
            stage_type: StageType::IntegrationVerify,
            ..Stage::default()
        };
        let checks = VerificationChecks {
            stage: &iv,
            stage_id: "iv",
            acceptance_dir: None,
            worktree_root: Some(tree.path()),
            daemon_gates: false,
            fail_closed: false,
            cache: None,
            expected_policy: None,
            emit: capture,
            work_dir: tree.path(),
        };
        let definition = StageDefinition {
            id: "up".to_string(),
            working_dir: ".".to_string(),
            wiring: vec![check("present"), check("absent_symbol")],
            ..StageDefinition::default()
        };

        let gaps = stage_wiring_gaps(&checks, &definition, tree.path()).unwrap();

        assert_eq!(gaps.len(), 1, "{gaps:?}");
        assert!(
            gaps[0].description.starts_with("[wiring 1] "),
            "{}",
            gaps[0].description
        );
        let stderr = STDERR.with(|lines| lines.borrow().join("\n"));
        assert!(stderr.contains("✗ up: [wiring 1] "), "{stderr}");
        assert!(
            stderr.contains(
                "loom stage dispute-criteria iv --field wiring --owner-stage up \
                 --criterion-index <n>"
            ),
            "{stderr}"
        );
    }

    fn setup_plan(work_dir: &Path, stages_yaml: &str, completed: &[&str]) {
        let plan = format!(
            "# PLAN\n\n<!-- loom METADATA -->\n\n```yaml\nloom:\n  version: 1\n  stages:\n\
             {stages_yaml}```\n\n<!-- END loom METADATA -->\n"
        );
        let plan_path = work_dir.join("PLAN.md");
        std::fs::write(&plan_path, plan).unwrap();
        let config = format!(
            "[plan]\nsource_path = \"{}\"\nplan_id = \"p\"\nplan_name = \"P\"\n\
             base_branch = \"main\"\n",
            plan_path.display()
        );
        std::fs::write(work_dir.join("config.toml"), config).unwrap();
        for id in completed {
            let stage = Stage {
                id: (*id).to_string(),
                name: (*id).to_string(),
                status: StageStatus::Completed,
                plan_version: 1,
                ..Stage::default()
            };
            crate::fs::stage_store::save_stage(&stage, work_dir).unwrap();
        }
    }

    fn run_aggregated(work_dir: &Path, tree: &Path) -> String {
        STDERR.with(|lines| lines.borrow_mut().clear());
        let iv = Stage {
            id: "iv".to_string(),
            stage_type: StageType::IntegrationVerify,
            plan_version: 1,
            ..Stage::default()
        };
        let checks = VerificationChecks {
            stage: &iv,
            stage_id: "iv",
            acceptance_dir: None,
            worktree_root: Some(tree),
            daemon_gates: false,
            fail_closed: false,
            cache: None,
            expected_policy: None,
            emit: capture,
            work_dir,
        };
        assert!(aggregated_wiring(&checks, tree).is_err());
        STDERR.with(|lines| lines.borrow().join("\n"))
    }

    fn owner_yaml(id: &str, patterns: &[&str]) -> String {
        let wiring: String = patterns
            .iter()
            .map(|p| {
                format!(
                    "        - source: src/lib.rs\n          pattern: {p}\n          \
                     description: \"{p} is wired\"\n"
                )
            })
            .collect();
        format!(
            "    - id: {id}\n      name: \"{id}\"\n      stage_type: standard\n      \
             working_dir: \".\"\n      dependencies: []\n      wiring:\n{wiring}      \
             acceptance:\n        - \"true\"\n"
        )
    }

    #[test]
    fn two_owners_with_gaps_print_the_combined_wiring_dispute() {
        let work = tempfile::tempdir().unwrap();
        let tree = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tree.path().join("src")).unwrap();
        std::fs::write(tree.path().join("src/lib.rs"), "fn present() {}\n").unwrap();
        let stages = format!(
            "{}{}",
            owner_yaml("alpha", &["present", "missing_a"]),
            owner_yaml("beta", &["missing_b"]),
        );
        setup_plan(work.path(), &stages, &["alpha", "beta"]);

        let stderr = run_aggregated(work.path(), tree.path());
        let expected_prefix =
            "One cause for several stages: loom stage dispute-criteria iv --field wiring ";
        let combined = stderr
            .lines()
            .last()
            .expect("stderr must include combined line");
        assert!(combined.starts_with(expected_prefix), "{stderr}");
        assert!(combined.contains("--criterion alpha:1"), "{combined}");
        assert!(combined.contains("--criterion beta:0"), "{combined}");
        assert!(combined.ends_with("--reason \"<why>\""), "{combined}");
        assert!(stderr.contains("✗ alpha: [wiring 1] "), "{stderr}");
        assert!(stderr.contains("✗ beta: [wiring 0] "), "{stderr}");
    }

    #[test]
    fn one_owner_with_gaps_omits_the_combined_wiring_dispute() {
        let work = tempfile::tempdir().unwrap();
        let tree = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tree.path().join("src")).unwrap();
        std::fs::write(tree.path().join("src/lib.rs"), "fn present() {}\n").unwrap();
        let stages = format!(
            "{}{}",
            owner_yaml("alpha", &["present", "missing_a"]),
            owner_yaml("beta", &["present"]),
        );
        setup_plan(work.path(), &stages, &["alpha", "beta"]);

        let stderr = run_aggregated(work.path(), tree.path());
        assert!(stderr.contains("✗ alpha: [wiring 1] "), "{stderr}");
        assert!(
            !stderr.contains("One cause for several stages:"),
            "{stderr}"
        );
    }
}
