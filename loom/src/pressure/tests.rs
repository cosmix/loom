use super::*;
use std::path::PathBuf;
use tempfile::TempDir;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    Delete(PathBuf),
    Pressure(u32),
    Address(u32),
    Skipped(u32),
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

fn input<'a>(
    rounds: u32,
    plan: &'a Path,
    report: &'a Path,
    agy_report: &'a Path,
) -> PipelineInput<'a> {
    PipelineInput {
        rounds,
        invocation: "PLAN-test.md",
        report,
        plan_path: plan,
        claude_model: "opus",
        today: chrono::NaiveDate::from_ymd_opt(2026, 10, 26).unwrap(),
        codex: true,
        agy_report,
        agy: false,
    }
}

/// The agy report beside `report`.
fn agy_of(report: &Path) -> PathBuf {
    crate::pressure::paths::agy_report_path(&report.with_file_name("PLAN-test.md"))
}

impl PressureDriver for RecordingDriver {
    fn delete_report(&mut self, report: &Path) -> Result<()> {
        if let Some(path) = &self.plan_to_check {
            self.record_visible_at_deletes
                .push(std::fs::read_to_string(path)?.contains("## Pressure tests"));
        }
        self.calls.push(Call::Delete(report.to_path_buf()));
        Ok(())
    }

    fn run_pressure(
        &mut self,
        round: u32,
        claude: &str,
        codex: Option<&str>,
        agy: Option<&str>,
    ) -> Result<PressureResult> {
        assert_eq!(claude, "/pressure PLAN-test.md");
        assert_eq!(codex, Some("$pressure PLAN-test.md"));
        assert_eq!(agy, None);
        self.calls.push(Call::Pressure(round));
        anyhow::ensure!(!self.fail_pressure, "codex did not start");
        if let Some(report) = &self.report {
            std::fs::write(report, "1. a finding")?;
        }
        Ok(PressureResult {
            verdict: StepVerdict::Continue,
            codex_model_used: Some("gpt-6.2-sol".into()),
            agy_model_used: None,
        })
    }

    fn run_address(&mut self, round: u32, slash: &str) -> Result<StepVerdict> {
        assert_eq!(slash, "/address PLAN-test.md");
        self.calls.push(Call::Address(round));
        Ok(StepVerdict::Continue)
    }

    fn address_skipped(&mut self, round: u32) -> Result<StepVerdict> {
        self.calls.push(Call::Skipped(round));
        Ok(StepVerdict::Continue)
    }
}

#[test]
fn test_pipeline_two_rounds_driver_call_order() {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    let agy = agy_of(&report);
    std::fs::write(&plan, "# Test plan\n\n<!-- END loom METADATA -->\n").unwrap();
    let mut driver = RecordingDriver {
        plan_to_check: Some(plan.clone()),
        report: Some(report.clone()),
        ..RecordingDriver::default()
    };

    run_pipeline(&mut driver, &input(2, &plan, &report, &agy)).unwrap();

    let delete = |path: &PathBuf| Call::Delete(path.clone());
    assert_eq!(
        driver.calls,
        vec![
            delete(&report),
            delete(&agy),
            Call::Pressure(1),
            Call::Address(1),
            delete(&report),
            delete(&agy),
            Call::Pressure(2),
            Call::Address(2),
            delete(&report),
            delete(&agy),
        ]
    );
    assert_eq!(
        driver.record_visible_at_deletes,
        [false, false, false, false, true, true]
    );
}

#[test]
fn test_record_failure_still_deletes_report_and_returns_error() {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    let agy = agy_of(&report);
    std::fs::write(&plan, b"# Plan \xff\xfe not utf-8\n").unwrap();
    let mut driver = RecordingDriver {
        report: Some(report.clone()),
        ..RecordingDriver::default()
    };

    let result = run_pipeline(&mut driver, &input(1, &plan, &report, &agy));

    assert!(result.is_err());
    assert_eq!(
        driver.calls,
        vec![
            Call::Delete(report.clone()),
            Call::Delete(agy.clone()),
            Call::Pressure(1),
            Call::Address(1),
            Call::Delete(report.clone()),
            Call::Delete(agy.clone()),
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
    let agy = agy_of(&report);
    let mut driver = RecordingDriver {
        fail_pressure: true,
        ..RecordingDriver::default()
    };

    let error = run_pipeline(&mut driver, &input(2, &plan, &report, &agy)).unwrap_err();

    assert_eq!(error.to_string(), "codex did not start");
    assert_eq!(
        driver.calls,
        vec![
            Call::Delete(report.clone()),
            Call::Delete(agy.clone()),
            Call::Pressure(1),
            Call::Delete(report.clone()),
            Call::Delete(agy.clone()),
        ],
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
    let agy = agy_of(&report);
    let mut driver = RecordingDriver::default();
    let error = run_pipeline(&mut driver, &input(1, &plan, &report, &agy)).unwrap_err();
    assert!(
        error.to_string().contains("Cannot safely insert"),
        "{error}"
    );
    assert!(error.to_string().contains("insert this record manually"));
    assert_eq!(
        driver.calls[driver.calls.len() - 2..],
        [Call::Delete(report.clone()), Call::Delete(agy.clone())]
    );
    assert_eq!(std::fs::read_to_string(plan).unwrap(), text);
}

#[test]
fn test_zero_rounds_is_rejected_before_any_step() {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    std::fs::write(&plan, "<!-- END loom METADATA -->\n").unwrap();
    let agy = agy_of(&report);
    let mut driver = RecordingDriver::default();

    assert!(run_pipeline(&mut driver, &input(0, &plan, &report, &agy)).is_err());

    assert!(driver.calls.is_empty());
    assert_eq!(
        std::fs::read_to_string(&plan).unwrap(),
        "<!-- END loom METADATA -->\n"
    );
}

#[test]
fn test_plan_steps_order_and_count() {
    let report = PathBuf::from("/repo/doc/plans/codex-PLAN-foo.md");
    let agy = PathBuf::from("/repo/doc/plans/agy-PLAN-foo.md");
    let steps = plan_steps(2, "doc/plans/PLAN-foo.md", &report, &agy, true, false);
    // 4 steps per round, then record before the two final deletions.
    assert_eq!(steps.len(), 2 * 4 + 3);
    assert_eq!(steps[0], Step::DeleteReport(report.clone()));
    assert_eq!(steps[1], Step::DeleteReport(agy.clone()));
    assert_eq!(
        steps[2],
        Step::Pressure {
            claude: "/pressure doc/plans/PLAN-foo.md".into(),
            codex: Some("$pressure doc/plans/PLAN-foo.md".into()),
            agy: None,
        }
    );
    assert_eq!(
        steps[3],
        Step::Address("/address doc/plans/PLAN-foo.md".into())
    );
    // Per-round deletes must precede that round's parallel pressure step.
    assert_eq!(steps[4], Step::DeleteReport(report.clone()));
    assert_eq!(steps[5], Step::DeleteReport(agy.clone()));
    assert_eq!(steps[8], Step::Record);
    assert_eq!(steps[9], Step::DeleteReport(report));
    assert_eq!(*steps.last().unwrap(), Step::DeleteReport(agy));
}

#[test]
fn test_plan_steps_single_round() {
    let report = PathBuf::from("/r/codex-P.md");
    let steps = plan_steps(1, "P.md", &report, Path::new("/r/agy-P.md"), true, false);
    assert_eq!(steps.len(), 7);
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
    let agy = PathBuf::from("/r/agy-P.md");
    let pressure = Step::Pressure {
        claude: "/pressure P.md".into(),
        codex: None,
        agy: None,
    };
    assert_eq!(
        plan_steps(1, "P.md", &report, &agy, false, false),
        [
            Step::DeleteReport(report.clone()),
            Step::DeleteReport(agy.clone()),
            pressure,
            Step::Record,
            Step::DeleteReport(report),
            Step::DeleteReport(agy),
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

const INJECTED: &str = "injected delete failure";

/// A driver over real files: `run_pressure` writes the configured reviews, and once it ran,
/// every delete of `fail_path` is recorded and then fails.
struct FsDriver {
    calls: Vec<Call>,
    codex_report: PathBuf,
    agy_report: PathBuf,
    codex_review: Option<&'static str>,
    agy_review: Option<&'static str>,
    fail_path: Option<PathBuf>,
    fail_pressure: bool,
    verdict: StepVerdict,
    armed: bool,
}

impl FsDriver {
    fn new(scene: &Scene) -> Self {
        Self {
            calls: Vec::new(),
            codex_report: scene.report.clone(),
            agy_report: scene.agy.clone(),
            codex_review: None,
            agy_review: None,
            fail_path: None,
            fail_pressure: false,
            verdict: StepVerdict::Continue,
            armed: false,
        }
    }

    fn failing_codex_delete(scene: &Scene) -> Self {
        Self {
            fail_path: Some(scene.report.clone()),
            ..Self::new(scene)
        }
    }

    /// The deletes from the first `run_pressure` call on.
    fn deletes_after_pressure(&self) -> Vec<Call> {
        let start = self
            .calls
            .iter()
            .position(|call| matches!(call, Call::Pressure(_)))
            .expect("the run reached run_pressure");
        self.calls[start..]
            .iter()
            .filter(|call| matches!(call, Call::Delete(_)))
            .cloned()
            .collect()
    }
}

impl PressureDriver for FsDriver {
    fn delete_report(&mut self, report: &Path) -> Result<()> {
        self.calls.push(Call::Delete(report.to_path_buf()));
        if self.armed && self.fail_path.as_deref() == Some(report) {
            anyhow::bail!("{INJECTED}: {}", report.display());
        }
        crate::claude::remove_if_exists(report)
    }

    fn run_pressure(
        &mut self,
        round: u32,
        _claude: &str,
        codex: Option<&str>,
        agy: Option<&str>,
    ) -> Result<PressureResult> {
        self.calls.push(Call::Pressure(round));
        self.armed = true;
        anyhow::ensure!(!self.fail_pressure, "codex did not start");
        if let Some(text) = self.codex_review {
            std::fs::write(&self.codex_report, text)?;
        }
        if let Some(text) = self.agy_review {
            std::fs::write(&self.agy_report, text)?;
        }
        Ok(PressureResult {
            verdict: self.verdict.clone(),
            codex_model_used: codex.map(|_| "gpt-6.2-sol".to_owned()),
            agy_model_used: agy.map(|_| "gemini-4-neon-medium".to_owned()),
        })
    }

    fn run_address(&mut self, round: u32, _slash: &str) -> Result<StepVerdict> {
        self.calls.push(Call::Address(round));
        Ok(StepVerdict::Continue)
    }

    fn address_skipped(&mut self, round: u32) -> Result<StepVerdict> {
        self.calls.push(Call::Skipped(round));
        Ok(StepVerdict::Continue)
    }
}

/// A plan in a temporary directory with both stale reports seeded beside it.
struct Scene {
    _dir: TempDir,
    plan: PathBuf,
    report: PathBuf,
    agy: PathBuf,
}

fn scene(plan_bytes: &[u8]) -> Scene {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-test.md");
    let report = dir.path().join("codex-PLAN-test.md");
    let agy = agy_of(&report);
    std::fs::write(&plan, plan_bytes).unwrap();
    std::fs::write(&report, "1. stale").unwrap();
    std::fs::write(&agy, "1. stale").unwrap();
    Scene {
        _dir: dir,
        plan,
        report,
        agy,
    }
}

const PLAN_TEXT: &[u8] = b"# Test plan\n\n<!-- END loom METADATA -->\n";
const NOT_UTF8: &[u8] = b"# Plan \xff\xfe not utf-8\n";

fn run_scene(
    driver: &mut FsDriver,
    scene: &Scene,
    codex: bool,
    agy: bool,
) -> Result<PipelineOutcome> {
    let input = PipelineInput {
        codex,
        agy,
        ..input(1, &scene.plan, &scene.report, &scene.agy)
    };
    run_pipeline(driver, &input)
}

fn both_deletes(scene: &Scene) -> Vec<Call> {
    vec![
        Call::Delete(scene.report.clone()),
        Call::Delete(scene.agy.clone()),
    ]
}

fn stop_verdict() -> StepVerdict {
    StepVerdict::Stop {
        step: "round 1 /pressure".into(),
        reason: "stopped".into(),
    }
}

#[test]
fn post_record_cleanup_attempts_both_deletes_when_the_first_fails() {
    let scene = scene(PLAN_TEXT);
    let mut driver = FsDriver::failing_codex_delete(&scene);

    let error = run_scene(&mut driver, &scene, true, true).expect_err("the first delete failed");

    assert!(format!("{error:#}").contains(INJECTED), "{error:#}");
    assert_eq!(driver.calls[driver.calls.len() - 2..], both_deletes(&scene));
    assert!(!scene.agy.exists(), "the agy report outlived the run");
}

#[test]
fn record_error_stays_primary_when_cleanup_also_fails() {
    let scene = scene(NOT_UTF8);
    let mut driver = FsDriver::failing_codex_delete(&scene);

    let error = run_scene(&mut driver, &scene, true, true).expect_err("the record failed");

    assert!(!format!("{error:#}").contains(INJECTED), "{error:#}");
    assert_eq!(driver.calls[driver.calls.len() - 2..], both_deletes(&scene));
    assert!(
        !scene.agy.exists(),
        "the agy report outlived a failed record"
    );
}

#[test]
fn stop_deletes_both_reports_even_when_the_first_delete_fails() {
    let scene = scene(PLAN_TEXT);
    let mut driver = FsDriver::failing_codex_delete(&scene);
    driver.verdict = stop_verdict();

    let result = run_scene(&mut driver, &scene, true, false);

    assert!(format!("{:#}", result.unwrap_err()).contains(INJECTED));
    assert_eq!(driver.deletes_after_pressure(), both_deletes(&scene));
    assert!(!scene.agy.exists(), "the agy report outlived a stop");

    let scene = self::scene(PLAN_TEXT);
    let mut driver = FsDriver::new(&scene);
    driver.verdict = stop_verdict();
    let outcome = run_scene(&mut driver, &scene, true, false).unwrap();
    assert!(
        matches!(outcome, PipelineOutcome::Stopped { ref step, .. } if step == "round 1 /pressure"),
        "{outcome:?}"
    );
    assert_eq!(driver.deletes_after_pressure(), both_deletes(&scene));
}

#[test]
fn step_error_deletes_both_reports_and_keeps_its_error() {
    let scene = scene(PLAN_TEXT);
    let mut driver = FsDriver::failing_codex_delete(&scene);
    driver.fail_pressure = true;

    let error = run_scene(&mut driver, &scene, false, true).expect_err("the step failed");

    assert_eq!(error.to_string(), "codex did not start");
    assert_eq!(driver.deletes_after_pressure(), both_deletes(&scene));
    assert!(!scene.agy.exists(), "the agy report outlived a failed step");
}

#[test]
fn both_reports_are_gone_after_ok_record_failure_and_stop() {
    let cases: [(&[u8], StepVerdict); 3] = [
        (PLAN_TEXT, StepVerdict::Continue),
        (NOT_UTF8, StepVerdict::Continue),
        (PLAN_TEXT, stop_verdict()),
    ];
    for (plan, verdict) in cases {
        let scene = scene(plan);
        let mut driver = FsDriver::new(&scene);
        driver.verdict = verdict.clone();
        driver.codex_review = Some("1. a codex finding");
        driver.agy_review = Some("1. an agy finding");
        let _ = run_scene(&mut driver, &scene, true, true);
        assert!(!scene.report.exists(), "codex report left: {verdict:?}");
        assert!(!scene.agy.exists(), "agy report left: {verdict:?}");
    }
}

#[test]
fn after_record_the_driver_deletes_the_codex_then_the_agy_report_once() {
    let scene = scene(PLAN_TEXT);
    let mut driver = FsDriver::new(&scene);
    driver.agy_review = Some("1. an agy finding");

    run_scene(&mut driver, &scene, true, true).unwrap();

    let after_address = driver
        .calls
        .iter()
        .rposition(|call| matches!(call, Call::Address(_) | Call::Skipped(_)))
        .unwrap();
    assert_eq!(driver.calls[after_address + 1..], both_deletes(&scene));
}

#[test]
fn plan_steps_for_each_reviewer_mix() {
    let report = PathBuf::from("/r/codex-P.md");
    let agy = PathBuf::from("/r/agy-P.md");
    for (codex, agy_on) in [(false, true), (true, false), (true, true), (false, false)] {
        let steps = plan_steps(2, "P.md", &report, &agy, codex, agy_on);
        let pressure = Step::Pressure {
            claude: "/pressure P.md".into(),
            codex: codex.then(|| "$pressure P.md".to_owned()),
            agy: agy_on.then(|| "P.md".to_owned()),
        };
        let mut expected = Vec::new();
        for _ in 0..2 {
            expected.extend([
                Step::DeleteReport(report.clone()),
                Step::DeleteReport(agy.clone()),
                pressure.clone(),
            ]);
            if codex || agy_on {
                expected.push(Step::Address("/address P.md".into()));
            }
        }
        expected.extend([
            Step::Record,
            Step::DeleteReport(report.clone()),
            Step::DeleteReport(agy.clone()),
        ]);
        assert_eq!(steps, expected, "codex={codex} agy={agy_on}");
    }
}

fn recorded_line(outcome: PipelineOutcome) -> String {
    match outcome {
        PipelineOutcome::Recorded { line } => line,
        other => panic!("expected a recorded run, got {other:?}"),
    }
}

#[test]
fn an_agy_review_alone_runs_address_and_records_the_missing_codex_review() {
    let scene = scene(PLAN_TEXT);
    let mut driver = FsDriver::new(&scene);
    driver.agy_review = Some("1. an agy finding");

    let line = recorded_line(run_scene(&mut driver, &scene, true, true).unwrap());

    assert!(
        driver.calls.contains(&Call::Address(1)),
        "{:?}",
        driver.calls
    );
    assert_eq!(
        line,
        "- 2026-10-26: Claude opus, Codex gpt-6.2-sol, Agy gemini-4-neon-medium; \
         1 round, Codex review missing in round 1"
    );
}

#[test]
fn no_review_skips_address_and_records_both_missing_reviews() {
    let scene = scene(PLAN_TEXT);
    let mut driver = FsDriver::new(&scene);

    let line = recorded_line(run_scene(&mut driver, &scene, true, true).unwrap());

    assert!(
        driver.calls.contains(&Call::Skipped(1)),
        "{:?}",
        driver.calls
    );
    assert!(
        !driver.calls.contains(&Call::Address(1)),
        "{:?}",
        driver.calls
    );
    assert!(
        line.ends_with(
            "; 1 round, Codex review missing in round 1 and Agy review missing in round 1"
        ),
        "{line}"
    );
}

#[test]
fn an_agy_only_run_never_reports_a_missing_codex_review() {
    let scene = scene(PLAN_TEXT);
    let mut driver = FsDriver::new(&scene);
    driver.codex_review = Some("1. not expected");
    driver.agy_review = Some("1. an agy finding");

    let line = recorded_line(run_scene(&mut driver, &scene, false, true).unwrap());

    assert_eq!(
        line,
        "- 2026-10-26: Claude opus, Agy gemini-4-neon-medium; 1 round, review addressed"
    );
}

#[test]
fn models_resolve_agy_from_flag_project_user_default() {
    use crate::cli::types_pressure::PressureModelFlags;
    use crate::fs::work_dir::PressureConfig;
    use crate::pressure::models::PressureModels;
    use crate::user_config::{parse_document, UserConfig};

    let user = parse_document("[pressure]\nagy_model = \"gemini-helium\"\nagy_effort = \"low\"\n")
        .unwrap();
    let project = PressureConfig::from_section_toml(
        "agy_model = \"gemini-4-neon\"\nagy_effort = \"medium\"\n",
    )
    .unwrap();
    let none = PressureConfig::default();
    let flags = PressureModelFlags {
        agy_model: Some("gemini-4-carbon".into()),
        agy_effort: Some("xhigh".into()),
        ..PressureModelFlags::default()
    };
    let pair = |models: PressureModels| (models.agy, models.agy_effort);
    let expect = |model: &str, effort: &str| (model.to_owned(), effort.to_owned());

    assert_eq!(
        pair(PressureModels::resolve(flags, &project, &user)),
        expect("gemini-4-carbon", "xhigh")
    );
    let unset = PressureModelFlags::default;
    assert_eq!(
        pair(PressureModels::resolve(unset(), &project, &user)),
        expect("gemini-4-neon", "medium")
    );
    assert_eq!(
        pair(PressureModels::resolve(unset(), &none, &user)),
        expect("gemini-helium", "low")
    );
    assert_eq!(
        pair(PressureModels::resolve(
            unset(),
            &none,
            &UserConfig::default()
        )),
        expect("gemini-4-carbon", "high")
    );
}
