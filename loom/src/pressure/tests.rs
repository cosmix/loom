use super::*;
use std::path::PathBuf;
use tempfile::TempDir;

#[derive(Debug, PartialEq, Eq)]
enum Call {
    Delete,
    Pressure(u32),
    Address(u32),
}

#[derive(Default)]
struct RecordingDriver {
    calls: Vec<Call>,
    plan_to_check: Option<PathBuf>,
    record_visible_at_deletes: Vec<bool>,
    /// `run_pressure` fails (Codex did not start) after recording its call.
    fail_pressure: bool,
    /// Where `run_pressure` writes a finding when Codex takes part.
    report: Option<PathBuf>,
}

fn input<'a>(rounds: u32, plan: &'a Path, report: &'a Path) -> PipelineInput<'a> {
    PipelineInput {
        rounds,
        invocation: "PLAN-test.md",
        report,
        plan_path: plan,
        claude_model: "opus",
        today: chrono::NaiveDate::from_ymd_opt(2026, 10, 26).unwrap(),
        codex: true,
    }
}

impl PressureDriver for RecordingDriver {
    fn delete_report(&mut self, _report: &Path) -> Result<()> {
        if let Some(path) = &self.plan_to_check {
            self.record_visible_at_deletes
                .push(std::fs::read_to_string(path)?.contains("## Pressure tests"));
        }
        self.calls.push(Call::Delete);
        Ok(())
    }

    fn run_pressure(
        &mut self,
        round: u32,
        claude: &str,
        codex: Option<&str>,
    ) -> Result<PressureResult> {
        assert_eq!(claude, "/pressure PLAN-test.md");
        assert_eq!(codex, Some("$pressure PLAN-test.md"));
        self.calls.push(Call::Pressure(round));
        anyhow::ensure!(!self.fail_pressure, "codex did not start");
        if let Some(report) = &self.report {
            std::fs::write(report, "1. a finding")?;
        }
        Ok(PressureResult {
            verdict: StepVerdict::Continue,
            codex_model_used: Some("gpt-6.2-sol".into()),
        })
    }

    fn run_address(&mut self, round: u32, slash: &str) -> Result<StepVerdict> {
        assert_eq!(slash, "/address PLAN-test.md");
        self.calls.push(Call::Address(round));
        Ok(StepVerdict::Continue)
    }

    fn address_skipped(&mut self, _round: u32) -> Result<StepVerdict> {
        Ok(StepVerdict::Continue)
    }
}

#[test]
fn test_pipeline_two_rounds_driver_call_order() {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    std::fs::write(&plan, "# Test plan\n\n<!-- END loom METADATA -->\n").unwrap();
    let mut driver = RecordingDriver {
        plan_to_check: Some(plan.clone()),
        report: Some(report.clone()),
        ..RecordingDriver::default()
    };
    let input = PipelineInput {
        rounds: 2,
        invocation: "PLAN-test.md",
        report: &report,
        plan_path: &plan,
        claude_model: "opus",
        today: chrono::NaiveDate::from_ymd_opt(2026, 10, 26).unwrap(),
        codex: true,
    };

    run_pipeline(&mut driver, &input).unwrap();

    assert_eq!(
        driver.calls,
        vec![
            Call::Delete,
            Call::Pressure(1),
            Call::Address(1),
            Call::Delete,
            Call::Pressure(2),
            Call::Address(2),
            Call::Delete,
        ]
    );
    assert_eq!(driver.record_visible_at_deletes, [false, false, true]);
}

#[test]
fn test_record_failure_still_deletes_report_and_returns_error() {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    std::fs::write(&plan, b"# Plan \xff\xfe not utf-8\n").unwrap();
    let mut driver = RecordingDriver {
        report: Some(report.clone()),
        ..RecordingDriver::default()
    };

    let result = run_pipeline(&mut driver, &input(1, &plan, &report));

    assert!(result.is_err());
    assert_eq!(
        driver.calls,
        vec![
            Call::Delete,
            Call::Pressure(1),
            Call::Address(1),
            Call::Delete,
        ],
        "the final delete_report ran after the failed record"
    );
}

#[test]
fn test_failed_step_still_deletes_report_and_returns_its_error() {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    std::fs::write(&plan, "<!-- END loom METADATA -->\n").unwrap();
    let mut driver = RecordingDriver {
        fail_pressure: true,
        ..RecordingDriver::default()
    };

    let error = run_pipeline(&mut driver, &input(2, &plan, &report)).unwrap_err();

    assert_eq!(error.to_string(), "codex did not start");
    assert_eq!(
        driver.calls,
        vec![Call::Delete, Call::Pressure(1), Call::Delete],
        "the report was not deleted after the failed step"
    );
    assert_eq!(
        std::fs::read_to_string(&plan).unwrap(),
        "<!-- END loom METADATA -->\n"
    );
}

#[test]
fn interior_record_refusal_is_an_error_and_still_cleans_up_report() {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    let text = "<!-- END loom METADATA -->\n\n## Pressure tests\n\n- old\n\n## Notes\nKeep.\n";
    std::fs::write(&plan, text).unwrap();
    let mut driver = RecordingDriver::default();
    let error = run_pipeline(&mut driver, &input(1, &plan, &report)).unwrap_err();
    assert!(
        error.to_string().contains("Cannot safely insert"),
        "{error}"
    );
    assert!(error.to_string().contains("insert this record manually"));
    assert_eq!(driver.calls.last(), Some(&Call::Delete));
    assert_eq!(std::fs::read_to_string(plan).unwrap(), text);
}

#[test]
fn test_zero_rounds_is_rejected_before_any_step() {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    std::fs::write(&plan, "<!-- END loom METADATA -->\n").unwrap();
    let mut driver = RecordingDriver::default();

    assert!(run_pipeline(&mut driver, &input(0, &plan, &report)).is_err());

    assert!(driver.calls.is_empty());
    assert_eq!(
        std::fs::read_to_string(&plan).unwrap(),
        "<!-- END loom METADATA -->\n"
    );
}

#[test]
fn test_plan_steps_order_and_count() {
    let report = PathBuf::from("/repo/doc/plans/codex-PLAN-foo.md");
    let steps = plan_steps(2, "doc/plans/PLAN-foo.md", &report, true);
    // 3 steps per round, then record before final deletion.
    assert_eq!(steps.len(), 2 * 3 + 2);
    assert_eq!(steps[0], Step::DeleteReport(report.clone()));
    assert_eq!(
        steps[1],
        Step::Pressure {
            claude: "/pressure doc/plans/PLAN-foo.md".into(),
            codex: Some("$pressure doc/plans/PLAN-foo.md".into()),
        }
    );
    assert_eq!(
        steps[2],
        Step::Address("/address doc/plans/PLAN-foo.md".into())
    );
    // Per-round delete must precede that round's parallel pressure step.
    assert_eq!(steps[3], Step::DeleteReport(report.clone()));
    assert_eq!(steps[6], Step::Record);
    assert_eq!(*steps.last().unwrap(), Step::DeleteReport(report));
}

#[test]
fn test_plan_steps_single_round() {
    let report = PathBuf::from("/r/codex-P.md");
    let steps = plan_steps(1, "P.md", &report, true);
    assert_eq!(steps.len(), 5);
}

#[test]
fn test_completion_instruction_workspace_preserves_original_text() {
    let marker = Path::new("/repo/.loom/work/pressure.done");
    let expected = format!(
        "AUTONOMOUS RUN: this Claude session was launched by `loom pressure`; no human will end it for you. \
         When the task is FULLY complete and the plan file is fully updated (after every subagent has finished), \
         or when your command finds nothing to do or tells you to stop without changing anything, \
         your FINAL action MUST be to run exactly this shell command and nothing after it: {}. \
         Do not run it earlier. That path is inside the repo's gitignored `.loom/work/` because the agent sandbox \
         mounts /tmp read-only; creating this one marker is the sanctioned exception to the rule against \
         writing under `.loom/work/` directly. Once that file exists the driver closes this session.",
        crate::pressure::instruction::marker_command(marker)
    );

    let instruction = completion_instruction(marker, MarkerHome::Workspace);

    assert_eq!(instruction, expected);
    assert!(instruction.contains(".loom/work"));
}

#[test]
fn test_completion_instruction_plan_session_uses_session_marker_home() {
    let marker = Path::new("/sessions/test/markers/pressure.done");

    let instruction = completion_instruction(marker, MarkerHome::PlanSession);

    assert!(instruction.contains(&marker.display().to_string()));
    assert!(!instruction.contains(".loom/work"));
    assert!(instruction.contains(
        "That path is this session's completion-marker directory, the one place outside the plan this session may write; \
         creating this one marker is the only write it is for."
    ));
}

#[test]
fn plan_steps_without_codex_drops_only_address() {
    let report = PathBuf::from("/r/codex-P.md");
    let pressure = Step::Pressure {
        claude: "/pressure P.md".into(),
        codex: None,
    };
    assert_eq!(
        plan_steps(1, "P.md", &report, false),
        [
            Step::DeleteReport(report.clone()),
            pressure,
            Step::Record,
            Step::DeleteReport(report),
        ]
    );
}

#[test]
fn review_present_requires_a_non_blank_regular_file() {
    let dir = TempDir::new().unwrap();
    let report = dir.path().join("codex-PLAN-test.md");
    assert!(!review_present(&report), "missing file");
    assert!(!review_present(dir.path()), "directory");
    std::fs::write(&report, "").unwrap();
    assert!(!review_present(&report), "empty file");
    std::fs::write(&report, " \n\t\r\n").unwrap();
    assert!(!review_present(&report), "whitespace only");
    std::fs::write(&report, "1. a finding").unwrap();
    assert!(review_present(&report), "text");
}

#[test]
fn review_present_finds_a_finding_after_64_kib_of_whitespace() {
    let dir = TempDir::new().unwrap();
    let report = dir.path().join("codex-PLAN-test.md");
    let text = format!("{}1. a finding", " \n".repeat(35 * 1024));
    std::fs::write(&report, text).unwrap();
    assert!(review_present(&report));
}

#[test]
fn review_present_treats_a_vertical_tab_as_blank() {
    let dir = TempDir::new().unwrap();
    let report = dir.path().join("codex-PLAN-test.md");
    for blank in ["\x0b\n", " \x0b\t\n"] {
        std::fs::write(&report, blank).unwrap();
        assert!(!review_present(&report), "{blank:?}");
    }
    std::fs::write(&report, "\x0bx").unwrap();
    assert!(review_present(&report));
}
