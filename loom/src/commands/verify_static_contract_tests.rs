//! Contract (D4): `loom check --static` reports a stage's static gaps (here a
//! wiring pattern that matches no line) and runs no criterion command; a
//! wiring entry whose source does not exist yet is noted, not counted.

use std::fs;
use std::path::Path;

use serial_test::serial;

use crate::commands::stage::acceptance_runner::StageExecutionPaths;
use crate::commands::verify::static_report;
use crate::fs::stage_store::{load_stage, save_stage};
use crate::host_verify::tests_complete_support::{Fixture, STAGE};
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
fn the_static_check_reports_the_wiring_gap_and_runs_no_criterion() {
    let fx = Fixture::new(StageType::Standard, 1);
    plant_wiring_gap(&fx.work_dir);
    let stage = load_stage(STAGE, &fx.work_dir).expect("load stage");
    let paths = StageExecutionPaths {
        worktree_root: Some(fx.worktree.clone()),
        acceptance_dir: Some(fx.worktree.clone()),
    };

    let report = static_report(&stage, &paths, &fx.work_dir).expect("static report");

    let lines = report.lines.join("\n");
    assert_eq!(report.failed, 1, "{lines}");
    assert!(
        report.lines.iter().any(|line| line.contains("[wiring 0]")),
        "{lines}"
    );
    assert!(
        report
            .lines
            .iter()
            .any(|line| line.contains("[wiring 1]") && line.contains("does not exist yet")),
        "{lines}"
    );
    assert!(
        !fx.worktree.join(SENTINEL).exists(),
        "the static check ran an acceptance criterion"
    );
}
