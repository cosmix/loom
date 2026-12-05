//! The static phase of a `Complete` host job lets acceptance run when no
//! gate has a gap. It starts loom's real confinement and skips where that
//! cannot start; serial, because its fixture pins `HOME`.

use std::fs;

use serial_test::serial;

use super::child::run_job;
use super::tests_complete_support::{Fixture, STAGE};
use super::{JobKind, JobState};
use crate::fs::stage_store::update_stage;
use crate::models::stage::{AcceptanceCriterion, StageType, WiringCheck};
use crate::process::sandbox_probe::{confined_commands_runnable, skip_unless};

const SENTINEL: &str = "acceptance-ran";

/// Rewrite the fixture's plan and stage: acceptance creates the sentinel and
/// the one wiring entry is found.
fn plant_found_wiring(fx: &Fixture) {
    let yaml = format!(
        "loom:\n  version: 1\n  stages:\n    - id: {STAGE}\n      name: {STAGE}\n      working_dir: .\n      acceptance:\n        - \"touch {SENTINEL}\"\n      wiring:\n        - source: .gitignore\n          pattern: loom\n          description: found\n"
    );
    let body = format!(
        "# Plan\n\n<!-- loom METADATA -->\n\n```yaml\n{yaml}```\n\n<!-- END loom METADATA -->\n"
    );
    fs::write(fx.work_dir.join("PLAN-host.md"), body).expect("write plan");
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.acceptance = vec![AcceptanceCriterion::Simple(format!("touch {SENTINEL}"))];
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
    let fx = Fixture::new(StageType::Standard, 1);
    plant_found_wiring(&fx);
    let record = fx.record(JobKind::Complete, JobState::Running);

    let result = run_job(&fx.work_dir, STAGE, &record.id).expect("run_job");

    assert!(
        fx.worktree.join(SENTINEL).exists(),
        "acceptance did not run: {result:?}"
    );
    assert!(result.passed, "{result:?}");
}
