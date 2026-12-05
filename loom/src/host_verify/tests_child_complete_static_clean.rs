//! The static phase of a `Complete` host job lets acceptance run when no
//! gate has a gap. One test starts loom's real confinement and skips where
//! that cannot start; the other runs acceptance with the inherited
//! environment. Serial, because the fixture pins `HOME`.

use std::collections::HashSet;
use std::fs;

use serial_test::serial;

use super::child::run_job;
use super::tests_complete_support::{Fixture, STAGE};
use super::{JobKind, JobState};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, StageType, WiringCheck};
use crate::process::sandbox_probe::{confined_commands_runnable, skip_unless};

/// Rewrite the fixture's plan and stage: acceptance writes nothing (an
/// untracked file would fail the job's unchanged-tree check) and the one
/// wiring entry is found.
fn plant_found_wiring(fx: &Fixture) {
    let yaml = format!(
        "loom:\n  version: 1\n  stages:\n    - id: {STAGE}\n      name: {STAGE}\n      working_dir: .\n      acceptance:\n        - \"true\"\n      wiring:\n        - source: .gitignore\n          pattern: loom\n          description: found\n"
    );
    let body = format!(
        "# Plan\n\n<!-- loom METADATA -->\n\n```yaml\n{yaml}```\n\n<!-- END loom METADATA -->\n"
    );
    fs::write(fx.work_dir.join("PLAN-host.md"), body).expect("write plan");
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.acceptance = vec![AcceptanceCriterion::Simple("true".to_string())];
        stage.wiring = vec![WiringCheck {
            source: ".gitignore".to_string(),
            pattern: "loom".to_string(),
            description: "found".to_string(),
            literal: false,
        }];
        Ok(())
    })
    .expect("update stage");
}

#[test]
#[serial]
fn a_clean_static_phase_lets_acceptance_run() {
    if skip_unless(
        confined_commands_runnable(),
        "a_clean_static_phase_lets_acceptance_run",
        "loom's confinement cannot start here",
    ) {
        return;
    }
    assert_clean_run(None);
}

#[test]
#[serial]
fn a_clean_run_records_each_outcome_label_once() {
    assert_clean_run(Some(CommandConfinement::Inherit));
}

/// Run a `Complete` job on the fixture with no gap and check that acceptance
/// ran, the job passed and no outcome label repeats.
fn assert_clean_run(confinement: Option<CommandConfinement>) {
    let fx = Fixture::new(StageType::Standard, 1);
    plant_found_wiring(&fx);
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.sandbox.command_confinement = confinement;
        Ok(())
    })
    .expect("set confinement");
    let record = fx.record(JobKind::Complete, JobState::Running);

    let result = run_job(&fx.work_dir, STAGE, &record.id).expect("run_job");

    assert!(
        result
            .criteria
            .iter()
            .any(|outcome| outcome.label == "acceptance-0" && outcome.passed),
        "acceptance did not run: {result:?}"
    );
    assert!(result.passed, "{result:?}");
    // The checkpoint keeps the first outcome of each label, so a label the
    // static phase and the later checks both record would hide a later failure.
    let mut seen = HashSet::new();
    for outcome in &result.criteria {
        assert!(
            seen.insert(outcome.label.as_str()),
            "label `{}` recorded twice: {result:?}",
            outcome.label
        );
    }
}
