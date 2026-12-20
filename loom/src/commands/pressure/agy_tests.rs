//! The agy review beside a terminal round, against a scripted run that behaves as the real
//! owner thread does: it ends Stopped once its stop handle is stopped, TimedOut at its own
//! deadline, else with its scripted outcome; nothing has to poll it for either to happen.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::Result;
use tempfile::TempDir;

use super::agy::{review_line, stop_agy, AgyReviewer, AgyRound, AgyStopSlot, AGY_STOP_LIMIT};
use crate::agy::print::{
    AgyRunEnd, AgyUsage, PrintEnd, PrintOutcome, PrintRequest, PrintStatus, PrintStop,
};
use crate::commands::pressure::spawn::{claude_should_stop, run_claude_foreground};
use crate::pressure::agy_review::{AgyProcess, AgyReview};
use crate::pressure::{PressureResult, StepVerdict};

#[derive(Clone)]
struct Script {
    /// When the scripted outcome is ready; None never finishes on its own.
    finish_after: Option<Duration>,
    response: &'static str,
    /// Stop this slot from inside the spawn, after the handle was registered.
    stop_on_spawn: Option<AgyStopSlot>,
}

#[derive(Default)]
struct Observed {
    stop: Option<PrintStop>,
    wait_called: bool,
    polls: Vec<Instant>,
}

thread_local! {
    static SCRIPT: RefCell<Option<Script>> = const { RefCell::new(None) };
    static OBSERVED: RefCell<Arc<Mutex<Observed>>> = RefCell::new(Arc::default());
}

struct ScriptedAgy {
    started: Instant,
    timeout: Duration,
    finish_after: Option<Duration>,
    response: &'static str,
    stop: PrintStop,
    observed: Arc<Mutex<Observed>>,
}

impl ScriptedAgy {
    fn end_now(&self) -> Option<PrintEnd> {
        let elapsed = self.started.elapsed();
        if self.stop.is_stopped() {
            return Some(AgyRunEnd::Stopped);
        }
        if self.finish_after.is_some_and(|after| elapsed >= after) {
            return Some(AgyRunEnd::Exited(Ok(success(self.response))));
        }
        (elapsed >= self.timeout).then_some(AgyRunEnd::TimedOut {
            after: self.timeout,
        })
    }
}

impl AgyProcess for ScriptedAgy {
    fn is_finished(&self) -> bool {
        self.observed.lock().unwrap().polls.push(Instant::now());
        self.end_now().is_some()
    }

    fn wait(self: Box<Self>) -> PrintEnd {
        self.observed.lock().unwrap().wait_called = true;
        loop {
            if let Some(end) = self.end_now() {
                return end;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }
}

fn success(response: &str) -> PrintOutcome {
    PrintOutcome {
        status: PrintStatus::Success,
        response: response.to_owned(),
        usage: AgyUsage::default(),
        finished_reason: None,
        error: None,
        duration_secs: 0.1,
    }
}

fn scripted_spawn(request: &PrintRequest, stop: &PrintStop) -> Result<Box<dyn AgyProcess>> {
    let script = SCRIPT
        .with(|script| script.borrow().clone())
        .expect("a script");
    if let Some(slot) = &script.stop_on_spawn {
        assert!(stop_agy(slot, AGY_STOP_LIMIT));
    }
    let observed = OBSERVED.with(|observed| observed.borrow().clone());
    observed.lock().unwrap().stop = Some(stop.clone());
    Ok(Box::new(ScriptedAgy {
        started: Instant::now(),
        timeout: request.timeout,
        finish_after: script.finish_after,
        response: script.response,
        stop: stop.clone(),
        observed,
    }))
}

struct Bench {
    dir: TempDir,
    reviewer: AgyReviewer,
    observed: Arc<Mutex<Observed>>,
}

impl Bench {
    fn new(script: Script, timeout: Duration) -> Self {
        let dir = TempDir::new().unwrap();
        let observed = Arc::new(Mutex::new(Observed::default()));
        OBSERVED.with(|slot| *slot.borrow_mut() = observed.clone());
        SCRIPT.with(|slot| *slot.borrow_mut() = Some(script));
        let reviewer = AgyReviewer {
            model: "gemini-4-carbon".into(),
            effort: "high".into(),
            label: "gemini-4-carbon-high".into(),
            timeout,
            report: dir.path().join("agy-PLAN-x.md"),
            spawn: scripted_spawn,
            slot: AgyStopSlot::default(),
        };
        Self {
            dir,
            reviewer,
            observed,
        }
    }

    fn report(&self) -> &Path {
        &self.reviewer.report
    }

    /// A fake Claude that runs `body` as a shell script.
    fn claude(&self, body: &str) -> PathBuf {
        let path = self.dir.path().join("claude");
        crate::test_support::write_executable(&path, &format!("#!/bin/sh\n{body}\n"));
        path
    }

    /// Run the review beside `claude`; return the round and when Claude ended.
    fn run(&self, claude: &Path) -> (AgyRound, Instant) {
        let ended = RefCell::new(None);
        let round = self
            .reviewer
            .run_beside(1, self.dir.path(), "doc/plans/PLAN-x.md", || {
                let result = claude_round(claude, self.dir.path());
                *ended.borrow_mut() = Some(Instant::now());
                result
            })
            .unwrap();
        let ended = ended.into_inner().unwrap_or_else(Instant::now);
        (round, ended)
    }
}

fn claude_round(claude: &Path, repo: &Path) -> Result<PressureResult> {
    let outcome = run_claude_foreground(
        claude,
        repo,
        "/pressure doc/plans/PLAN-x.md",
        &repo.join("marker"),
        "model",
        "high",
        Path::new("/usr/local/bin/loom"),
    )?;
    let verdict = match claude_should_stop(outcome) {
        Some(reason) => StepVerdict::Stop {
            step: "round 1 /pressure".into(),
            reason,
        },
        None => StepVerdict::Continue,
    };
    Ok(PressureResult {
        verdict,
        codex_model_used: None,
        agy_model_used: None,
    })
}

fn script(finish_after: Option<Duration>) -> Script {
    Script {
        finish_after,
        response: "1. an agy finding",
        stop_on_spawn: None,
    }
}

fn agy_stopped() -> StepVerdict {
    StepVerdict::Stop {
        step: "round 1 Agy".into(),
        reason: "agy review was stopped".into(),
    }
}

#[cfg(unix)]
#[test]
fn agy_deadline_ends_while_claude_is_still_busy() {
    let bench = Bench::new(script(None), Duration::from_secs(1));
    let claude = bench.claude("sleep 2");

    let (round, claude_ended) = bench.run(&claude);

    assert_eq!(
        round.line.as_deref(),
        Some("! round 1: agy review failed: agy did not finish within 1 s")
    );
    assert_eq!(round.result.verdict, StepVerdict::Continue);
    assert!(!bench.report().exists());
    let observed = bench.observed.lock().unwrap();
    assert!(
        observed.polls.iter().all(|poll| *poll >= claude_ended),
        "the review was polled while Claude ran"
    );
}

#[cfg(unix)]
#[test]
fn claude_failure_stops_agy_and_waits() {
    let bench = Bench::new(script(None), Duration::from_secs(60));
    let claude = bench.claude("exit 130");

    let (round, _) = bench.run(&claude);

    let observed = bench.observed.lock().unwrap();
    assert!(observed.stop.as_ref().unwrap().is_stopped());
    assert!(
        observed.wait_called,
        "the stopped review was not waited for"
    );
    let StepVerdict::Stop { step, reason } = round.result.verdict else {
        panic!("a failed Claude stops the round");
    };
    assert_eq!(step, "round 1 /pressure");
    assert!(reason.contains("claude exited with code 130"), "{reason}");
    assert_eq!(round.line, None);
    assert!(!bench.report().exists());
}

#[cfg(unix)]
#[test]
fn stop_at_registration_never_starts_the_review() {
    let bench = Bench::new(script(Some(Duration::ZERO)), Duration::from_secs(60));
    let slot = bench.reviewer.slot.clone();
    SCRIPT.with(|script| script.borrow_mut().as_mut().unwrap().stop_on_spawn = Some(slot));
    let claude = bench.claude("exit 0");

    let (round, _) = bench.run(&claude);

    assert_eq!(round.result.verdict, agy_stopped());
    assert_eq!(round.line, None);
    assert!(!bench.report().exists());
}

#[cfg(unix)]
#[test]
fn stop_after_completion_changes_nothing() {
    let bench = Bench::new(script(Some(Duration::ZERO)), Duration::from_secs(60));
    let claude = bench.claude("exit 0");

    let (round, _) = bench.run(&claude);

    assert!(stop_agy(&bench.reviewer.slot, AGY_STOP_LIMIT));
    assert_eq!(round.result.verdict, StepVerdict::Continue);
    assert_eq!(
        round.line,
        Some(format!("✓ agy review: {}", bench.report().display()))
    );
    assert_eq!(
        std::fs::read_to_string(bench.report()).unwrap(),
        "1. an agy finding"
    );
}

#[cfg(unix)]
#[test]
fn stop_through_the_handler_path_settles_stopped() {
    let bench = Bench::new(script(None), Duration::from_secs(60));
    let claude = bench.claude("sleep 1");
    let slot = bench.reviewer.slot.clone();
    let handler = thread::spawn(move || {
        thread::sleep(Duration::from_millis(300));
        stop_agy(&slot, AGY_STOP_LIMIT)
    });

    let (round, _) = bench.run(&claude);

    assert!(handler.join().unwrap());
    assert_eq!(round.result.verdict, agy_stopped());
    assert_eq!(round.line, None, "a stop printed a failure");
    assert!(!bench.report().exists());

    let timed_out = review_line(
        1,
        &AgyReview::Failed("agy did not finish within 1 s".into()),
        bench.report(),
    );
    assert_ne!(timed_out, round.line, "timeout and stop read the same");
}

#[cfg(unix)]
#[test]
fn a_fake_agy_finishing_with_success_writes_the_report() {
    let bench = Bench::new(
        script(Some(Duration::from_millis(200))),
        Duration::from_secs(60),
    );
    let claude = bench.claude("exit 0");

    let (round, _) = bench.run(&claude);

    assert_eq!(round.result.verdict, StepVerdict::Continue);
    assert_eq!(
        round.result.agy_model_used.as_deref(),
        Some("gemini-4-carbon-high")
    );
    assert_eq!(
        std::fs::read_to_string(bench.report()).unwrap(),
        "1. an agy finding"
    );
}

#[test]
fn a_refused_spawn_stops_the_round_before_claude() {
    fn refusing(_: &PrintRequest, _: &PrintStop) -> Result<Box<dyn AgyProcess>> {
        anyhow::bail!("{}", crate::agy::AGY_NOT_SIGNED_IN)
    }
    let mut bench = Bench::new(script(None), Duration::from_secs(60));
    bench.reviewer.spawn = refusing;
    let mut claude_ran = false;

    let round = bench
        .reviewer
        .run_beside(1, bench.dir.path(), "doc/plans/PLAN-x.md", || {
            claude_ran = true;
            claude_round(Path::new("/bin/true"), bench.dir.path())
        })
        .unwrap();

    assert!(!claude_ran, "Claude started after a refused agy spawn");
    let StepVerdict::Stop { step, reason } = round.result.verdict else {
        panic!("a refused spawn stops the round");
    };
    assert_eq!(step, "round 1 Agy");
    assert_eq!(reason, crate::agy::AGY_NOT_SIGNED_IN);
}
