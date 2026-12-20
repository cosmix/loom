//! Contracts: agy reviews read-only and only a successful answer becomes a review file, both
//! report files are cleared at every boundary, `/address` runs on either review, records of runs
//! without agy keep their text, and an agy review is skipped for a plan outside the repository.

use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Result;
use tempfile::TempDir;

use super::agy_review::{
    agy_model_label, agy_plan_visible, agy_review_request, settle_agy_review, AgyReview,
};
use super::paths::agy_report_path;
use super::record::RecordLine;
use super::{
    plan_steps, run_pipeline, PipelineInput, PipelineOutcome, PressureDriver, PressureResult, Step,
    StepVerdict,
};
use crate::agy::print::{AgyRunEnd, AgyUsage, PrintEnd, PrintOutcome, PrintStatus};

const INVOCATION: &str = "doc/plans/PLAN-x.md";
const INJECTED: &str = "injected delete failure";

#[derive(Debug, Clone, PartialEq, Eq)]
enum Call {
    Delete(PathBuf),
    Pressure(u32),
    Address(u32),
    Skipped(u32),
}

/// Records every driver call with the path of each delete. `codex_review` and `agy_review` are
/// what `run_pressure` writes to each report. Once `run_pressure` has run, every delete of
/// `fail_path` is recorded and then fails.
struct AgyDriver {
    calls: Vec<Call>,
    codex_report: PathBuf,
    agy_report: PathBuf,
    codex_review: Option<&'static str>,
    agy_review: Option<&'static str>,
    fail_path: Option<PathBuf>,
    armed: bool,
    verdict: StepVerdict,
}

impl AgyDriver {
    fn new(codex_report: &Path, agy_report: &Path) -> Self {
        Self {
            calls: Vec::new(),
            codex_report: codex_report.to_path_buf(),
            agy_report: agy_report.to_path_buf(),
            codex_review: None,
            agy_review: None,
            fail_path: None,
            armed: false,
            verdict: StepVerdict::Continue,
        }
    }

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

impl PressureDriver for AgyDriver {
    fn delete_report(&mut self, report: &Path) -> Result<()> {
        self.calls.push(Call::Delete(report.to_path_buf()));
        if self.armed && self.fail_path.as_deref() == Some(report) {
            anyhow::bail!("{INJECTED}: {}", report.display());
        }
        match std::fs::remove_file(report) {
            Err(err) if err.kind() != std::io::ErrorKind::NotFound => Err(err.into()),
            _ => Ok(()),
        }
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
        if let Some(bytes) = self.codex_review {
            std::fs::write(&self.codex_report, bytes)?;
        }
        if let Some(bytes) = self.agy_review {
            std::fs::write(&self.agy_report, bytes)?;
        }
        Ok(PressureResult {
            verdict: self.verdict.clone(),
            codex_model_used: codex.map(|_| "gpt-6.2-sol".to_owned()),
            agy_model_used: agy.map(|_| "gemini-4-carbon-high".to_owned()),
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

/// A plan in a temporary directory, with both stale reports seeded beside it.
struct Scene {
    _dir: TempDir,
    plan: PathBuf,
    codex_report: PathBuf,
    agy_report: PathBuf,
}

fn scene(plan_bytes: &[u8]) -> Scene {
    let dir = TempDir::new().unwrap();
    let plan = dir.path().join("PLAN-x.md");
    let codex_report = dir.path().join("codex-PLAN-x.md");
    let agy_report = dir.path().join("agy-PLAN-x.md");
    std::fs::write(&plan, plan_bytes).unwrap();
    std::fs::write(&codex_report, "1. stale").unwrap();
    std::fs::write(&agy_report, "1. stale").unwrap();
    Scene {
        _dir: dir,
        plan,
        codex_report,
        agy_report,
    }
}

const PLAN_TEXT: &[u8] = b"# Test plan\n\n<!-- END loom METADATA -->\n";

fn run(driver: &mut AgyDriver, scene: &Scene) -> Result<PipelineOutcome> {
    let input = PipelineInput {
        rounds: 1,
        invocation: INVOCATION,
        report: &scene.codex_report,
        plan_path: &scene.plan,
        claude_model: "opus",
        today: chrono::NaiveDate::from_ymd_opt(2026, 10, 26).unwrap(),
        codex: true,
        agy_report: &scene.agy_report,
        agy: true,
    };
    run_pipeline(driver, &input)
}

fn outcome(status: PrintStatus, response: &str, error: Option<&str>) -> PrintOutcome {
    PrintOutcome {
        status,
        response: response.to_owned(),
        usage: AgyUsage::default(),
        finished_reason: None,
        error: error.map(str::to_owned),
        duration_secs: 1.0,
    }
}

#[test]
fn agy_review_request_is_read_only() {
    let root = Path::new("/r");
    let request = agy_review_request(
        root,
        INVOCATION,
        "gemini-4-carbon",
        "high",
        Duration::from_secs(600),
    );

    assert!(
        !request.writable,
        "the agy review must not write the worktree"
    );
    assert!(request.extra_env.is_empty(), "{:?}", request.extra_env);
    assert_eq!(request.cwd, root);
    assert_eq!(request.model, "gemini-4-carbon");
    assert_eq!(request.effort, "high");
    assert_eq!(request.timeout, Duration::from_secs(600));
    assert!(request.prompt.contains(INVOCATION), "{}", request.prompt);
    assert!(!request.prompt.contains("{{PLAN}}"), "{}", request.prompt);
}

/// Settle `end` into a fresh report path; return the result and the file it left, if any.
fn settle(end: PrintEnd) -> (AgyReview, Option<String>) {
    let dir = TempDir::new().unwrap();
    let report = dir.path().join("agy-PLAN-x.md");
    let review = settle_agy_review(&end, &report).expect("only a failed write is an error");
    (review, std::fs::read_to_string(&report).ok())
}

#[test]
fn agy_review_settles_only_success() {
    let text = "## Review\nfinding";
    let written = settle(AgyRunEnd::Exited(Ok(outcome(
        PrintStatus::Success,
        text,
        None,
    ))));
    assert!(matches!(written.0, AgyReview::Written), "{:?}", written.0);
    assert_eq!(written.1.as_deref(), Some(text));

    let empty = settle(AgyRunEnd::Exited(Ok(outcome(
        PrintStatus::Success,
        "  \n",
        None,
    ))));
    assert!(matches!(empty.0, AgyReview::Empty), "{:?}", empty.0);
    assert_eq!(empty.1, None, "a blank answer was saved as a review");

    let quota = outcome(PrintStatus::Error, "partial", Some("quota"));
    let failed = settle(AgyRunEnd::Exited(Ok(quota)));
    assert!(
        matches!(&failed.0, AgyReview::Failed(reason) if reason.contains("quota")),
        "{:?}",
        failed.0
    );
    assert_eq!(failed.1, None, "a failed answer was saved as a review");

    let spawn = settle(AgyRunEnd::Exited(Err(anyhow::anyhow!("spawn failed"))));
    assert!(
        matches!(&spawn.0, AgyReview::Failed(reason) if reason.contains("spawn failed")),
        "{:?}",
        spawn.0
    );
    assert_eq!(spawn.1, None);

    let timed_out = settle(AgyRunEnd::TimedOut {
        after: Duration::from_secs(30),
    });
    assert!(
        matches!(&timed_out.0, AgyReview::Failed(reason) if reason == "agy did not finish within 30 s"),
        "{:?}",
        timed_out.0
    );
    assert_eq!(timed_out.1, None);

    let stopped = settle(AgyRunEnd::Stopped);
    assert!(matches!(stopped.0, AgyReview::Stopped), "{:?}", stopped.0);
    assert_eq!(stopped.1, None);
}

fn pressure(codex: bool, agy: bool) -> Step {
    Step::Pressure {
        claude: format!("/pressure {INVOCATION}"),
        codex: codex.then(|| format!("$pressure {INVOCATION}")),
        agy: agy.then(|| INVOCATION.to_owned()),
    }
}

#[test]
fn steps_clear_both_reports() {
    let codex = PathBuf::from("/r/doc/plans/codex-PLAN-x.md");
    let agy = PathBuf::from("/r/doc/plans/agy-PLAN-x.md");
    let delete_codex = Step::DeleteReport(codex.clone());
    let delete_agy = Step::DeleteReport(agy.clone());
    let address = Step::Address(format!("/address {INVOCATION}"));

    let mut expected = Vec::new();
    for _ in 0..2 {
        expected.extend([
            delete_codex.clone(),
            delete_agy.clone(),
            pressure(false, true),
            address.clone(),
        ]);
    }
    expected.extend([Step::Record, delete_codex.clone(), delete_agy.clone()]);
    assert_eq!(
        plan_steps(2, INVOCATION, &codex, &agy, false, true),
        expected
    );

    let codex_only = plan_steps(1, INVOCATION, &codex, &agy, true, false);
    assert_eq!(
        codex_only,
        vec![
            delete_codex.clone(),
            delete_agy.clone(),
            pressure(true, false),
            address,
            Step::Record,
            delete_codex,
            delete_agy,
        ]
    );
}

#[test]
fn address_runs_on_either_review() {
    let agy_only = scene(PLAN_TEXT);
    let mut driver = AgyDriver::new(&agy_only.codex_report, &agy_only.agy_report);
    driver.agy_review = Some("1. an agy finding");
    let line = match run(&mut driver, &agy_only).unwrap() {
        PipelineOutcome::Recorded { line } => line,
        other => panic!("expected a recorded run, got {other:?}"),
    };
    assert!(
        driver.calls.contains(&Call::Address(1)),
        "{:?}",
        driver.calls
    );
    assert!(
        !driver.calls.contains(&Call::Skipped(1)),
        "{:?}",
        driver.calls
    );
    assert_eq!(
        line,
        "- 2026-10-26: Claude opus, Codex gpt-6.2-sol, Agy gemini-4-carbon-high; \
         1 round, Codex review missing in round 1"
    );

    let neither = scene(PLAN_TEXT);
    let mut driver = AgyDriver::new(&neither.codex_report, &neither.agy_report);
    let line = match run(&mut driver, &neither).unwrap() {
        PipelineOutcome::Recorded { line } => line,
        other => panic!("expected a recorded run, got {other:?}"),
    };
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

fn record(codex: bool) -> RecordLine {
    RecordLine {
        date: chrono::NaiveDate::from_ymd_opt(2026, 10, 26).unwrap(),
        claude_model: "opus".into(),
        codex_models: if codex {
            vec!["gpt-6.2-sol".into()]
        } else {
            Vec::new()
        },
        rounds: 1,
        missing_rounds: Vec::new(),
        codex,
        agy_models: Vec::new(),
        agy_missing_rounds: Vec::new(),
        agy: false,
    }
}

#[test]
fn record_keeps_codex_lines() {
    assert_eq!(
        record(true).render(),
        "- 2026-10-26: Claude opus, Codex gpt-6.2-sol; 1 round, review addressed"
    );
    assert_eq!(
        record(false).render(),
        "- 2026-10-26: Claude opus; 1 round, Claude review only (Codex not installed)"
    );
}

#[test]
fn agy_report_sits_beside_plan() {
    assert_eq!(
        agy_report_path(Path::new("/r/doc/plans/PLAN-x.md")),
        PathBuf::from("/r/doc/plans/agy-PLAN-x.md")
    );
}

#[test]
fn agy_label_refuses_unoffered_effort() {
    let error = agy_model_label("gemini-4-carbon", "xhigh")
        .expect_err("carbon does not offer xhigh")
        .to_string();
    assert!(
        error.contains("agy effort xhigh is not offered by gemini-4-carbon"),
        "{error}"
    );
    assert_eq!(
        agy_model_label("gemini-4-carbon", "high").unwrap(),
        "gemini-4-carbon-high"
    );
}

/// A driver whose codex report delete fails once `run_pressure` has run.
fn failing_driver(scene: &Scene) -> AgyDriver {
    let mut driver = AgyDriver::new(&scene.codex_report, &scene.agy_report);
    driver.fail_path = Some(scene.codex_report.clone());
    driver
}

#[test]
fn final_cleanup_attempts_both_deletes() {
    let both = |scene: &Scene| {
        vec![
            Call::Delete(scene.codex_report.clone()),
            Call::Delete(scene.agy_report.clone()),
        ]
    };

    let recorded = scene(PLAN_TEXT);
    let mut driver = failing_driver(&recorded);
    let error = run(&mut driver, &recorded).expect_err("the codex delete failed");
    assert!(format!("{error:#}").contains(INJECTED), "{error:#}");
    assert_eq!(driver.deletes_after_pressure(), both(&recorded));
    assert!(
        !recorded.agy_report.exists(),
        "the agy report outlived the run"
    );

    let stopped = scene(PLAN_TEXT);
    let mut driver = failing_driver(&stopped);
    driver.verdict = StepVerdict::Stop {
        step: "pressure".into(),
        reason: "stopped".into(),
    };
    let _ = run(&mut driver, &stopped);
    assert_eq!(driver.deletes_after_pressure(), both(&stopped));
    assert!(
        !stopped.agy_report.exists(),
        "the agy report outlived a stop"
    );

    let refused = scene(b"# Plan \xff\xfe not utf-8\n");
    let mut driver = failing_driver(&refused);
    let error = run(&mut driver, &refused).expect_err("the record step refuses the plan");
    assert!(
        !format!("{error:#}").contains(INJECTED),
        "the cleanup error replaced the record error: {error:#}"
    );
    assert_eq!(driver.deletes_after_pressure(), both(&refused));
    assert!(
        !refused.agy_report.exists(),
        "the agy report outlived a failed record"
    );
}

#[cfg(unix)]
#[test]
fn agy_plan_outside_repo_is_skipped() {
    let repo = TempDir::new().unwrap();
    let root = repo.path().canonicalize().unwrap();
    let plans = root.join("doc/plans");
    std::fs::create_dir_all(&plans).unwrap();
    let inside = plans.join("PLAN-x.md");
    std::fs::write(&inside, "# plan\n").unwrap();
    let elsewhere = TempDir::new().unwrap();
    let outside = elsewhere.path().canonicalize().unwrap().join("PLAN-y.md");
    std::fs::write(&outside, "# plan\n").unwrap();
    let link = plans.join("PLAN-link.md");
    std::os::unix::fs::symlink(&outside, &link).unwrap();

    assert_eq!(agy_plan_visible(&root, &inside), Ok(()));
    for plan in [&outside, &link] {
        let reason = agy_plan_visible(&root, plan).expect_err("the plan is outside the repo");
        assert!(reason.contains("is outside the repository"), "{reason}");
    }
}
