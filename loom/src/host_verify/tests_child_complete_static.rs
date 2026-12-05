//! Contract (D4): a `Complete` host job runs the static gates before
//! acceptance and stops on a gap, so no acceptance command starts. The test
//! carries no confinement guard: only acceptance starts confined commands,
//! and the static phase ends the run before it.

use std::fs;
use std::path::Path;

use serial_test::serial;

use super::child::run_job;
use super::tests_complete_support::{Fixture, STAGE};
use super::{JobKind, JobState};
use crate::fs::stage_store::{load_stage, save_stage};
use crate::models::stage::{AcceptanceCriterion, StageType, WiringCheck};

const SENTINEL: &str = "acceptance-ran";

const STAGE_YAML: &str = "      working_dir: .\n      acceptance:\n        - \"touch acceptance-ran\"\n      wiring:\n        - source: .gitignore\n          pattern: never_present_zzz\n          description: gap\n        - source: src/not_yet.rs\n          pattern: x\n          description: later\n";

fn wiring(source: &str, pattern: &str, description: &str) -> WiringCheck {
    WiringCheck {
        source: source.to_string(),
        pattern: pattern.to_string(),
        description: description.to_string(),
        literal: false,
    }
}

/// Rewrite the fixture's plan and stage: acceptance creates the sentinel,
/// wiring 0 matches no line of an existing file, wiring 1 names a source
/// that does not exist yet.
fn plant_wiring_gap(work_dir: &Path) {
    let yaml = format!(
        "loom:\n  version: 1\n  stages:\n    - id: {STAGE}\n      name: {STAGE}\n{STAGE_YAML}"
    );
    let body = format!(
        "# Plan\n\n<!-- loom METADATA -->\n\n```yaml\n{yaml}```\n\n<!-- END loom METADATA -->\n"
    );
    fs::write(work_dir.join("PLAN-host.md"), body).expect("write plan");
    let mut stage = load_stage(STAGE, work_dir).expect("load stage");
    stage.acceptance = vec![AcceptanceCriterion::Simple(format!("touch {SENTINEL}"))];
    stage.wiring = vec![
        wiring(".gitignore", "never_present_zzz", "gap"),
        wiring("src/not_yet.rs", "x", "later"),
    ];
    save_stage(&stage, work_dir).expect("save stage");
}

#[test]
#[serial]
fn static_gaps_stop_completion_before_acceptance() {
    let fx = Fixture::new(StageType::Standard, 1);
    plant_wiring_gap(&fx.work_dir);
    let record = fx.record(JobKind::Complete, JobState::Running);

    let result = run_job(&fx.work_dir, STAGE, &record.id).expect("run_job");

    assert!(!result.passed, "{result:?}");
    assert_eq!(
        result.error.as_deref(),
        Some("acceptance not run: fix the static gaps first"),
        "{result:?}"
    );
    for label in ["goal-backward", "wiring-0"] {
        assert!(
            result
                .criteria
                .iter()
                .any(|outcome| outcome.label == label && !outcome.passed),
            "no failed `{label}` outcome: {result:?}"
        );
    }
    assert!(
        !fx.worktree.join(SENTINEL).exists(),
        "acceptance ran before the static gates stopped the run"
    );
}
