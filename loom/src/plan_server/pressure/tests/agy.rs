//! The agy review beside `/pressure`: the report, a failed answer, Stop and shutdown through the
//! run's stop handle, the deadline, recovery, and a plan outside the repository. The agy runs
//! are fakes with the owner thread's semantics: a stop or the fake's own deadline ends them
//! whether or not anyone waits, and nothing here starts a process for agy or signals one.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serial_test::serial;

use super::fake::Script;
use super::{call_on, start_body, wait_until, Fixture, PLAN, REPORT};
use crate::agy::print::{
    AgyRunEnd, AgyUsage, PrintEnd, PrintOutcome, PrintRequest, PrintStatus, PrintStop,
};
use crate::agy::AgyLane;
use crate::plan_server::pressure::driver::accept;
use crate::plan_server::pressure::install::Tools;
use crate::plan_server::pressure::recover::interrupted_runs;
use crate::plan_server::pressure::view::StopCause;
use crate::plan_server::wire::pressure::{
    AgyState, AgyStatus, PressureRunView, PressureStepKind, RunEndKind, StepState,
};
use crate::plan_session::bridge::{RecoveredSession, RecoveryReport};
use crate::plan_session::kind::SessionKind;
use crate::pressure::agy_review::AgyProcess;

const AGY_REPORT: &str = "doc/plans/agy-PLAN-a.md";
const AGY_ID: &str = "gemini-4-carbon-high";
const REVIEW: &str = "1. an agy finding\n";

/// What the next fake agy run answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Answer {
    Success,
    Error,
    Never,
}

/// The script of the next fake run, and every run spawned so far.
struct Scripted {
    answer: Answer,
    after: Duration,
    /// The fake's own deadline, as the owner thread's `now + request.timeout`.
    deadline: Option<Duration>,
    /// Run inside the spawn, after the run's stop was registered.
    on_spawn: Option<Box<dyn FnOnce() + Send>>,
    spawned: Vec<(PrintRequest, PrintStop)>,
}

static SCRIPT: Mutex<Scripted> = Mutex::new(Scripted {
    answer: Answer::Success,
    after: Duration::from_millis(100),
    deadline: None,
    on_spawn: None,
    spawned: Vec::new(),
});
static SWEEPS: AtomicUsize = AtomicUsize::new(0);

fn script() -> std::sync::MutexGuard<'static, Scripted> {
    SCRIPT
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Every test starts from a fresh script: a success after 100 ms.
fn reset(answer: Answer) {
    let mut s = script();
    s.answer = answer;
    s.after = Duration::from_millis(100);
    s.deadline = None;
    s.on_spawn = None;
    s.spawned.clear();
    SWEEPS.store(0, Ordering::SeqCst);
}

fn spawned() -> Vec<(PrintRequest, PrintStop)> {
    script().spawned.clone()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    Answered,
    TimedOut,
    Stopped,
}

struct FakeAgy {
    stop: PrintStop,
    started: Instant,
    answer: Answer,
    after: Duration,
    deadline: Option<Duration>,
    ended: Mutex<Option<Ended>>,
}

impl FakeAgy {
    /// The first end seen is the end: a stop after the answer changes nothing.
    fn ended(&self) -> Option<Ended> {
        let mut ended = self.ended.lock().unwrap();
        if ended.is_none() {
            let elapsed = self.started.elapsed();
            *ended = if self.stop.is_stopped() {
                Some(Ended::Stopped)
            } else if self.deadline.is_some_and(|deadline| elapsed >= deadline) {
                Some(Ended::TimedOut)
            } else if self.answer != Answer::Never && elapsed >= self.after {
                Some(Ended::Answered)
            } else {
                None
            };
        }
        *ended
    }
}

impl AgyProcess for FakeAgy {
    fn is_finished(&self) -> bool {
        self.ended().is_some()
    }

    fn wait(self: Box<Self>) -> PrintEnd {
        let ended = loop {
            if let Some(ended) = self.ended() {
                break ended;
            }
            thread::sleep(Duration::from_millis(10));
        };
        match ended {
            Ended::Stopped => AgyRunEnd::Stopped,
            Ended::TimedOut => AgyRunEnd::TimedOut {
                after: self.deadline.unwrap_or_default(),
            },
            Ended::Answered => AgyRunEnd::Exited(Ok(outcome(self.answer))),
        }
    }
}

fn outcome(answer: Answer) -> PrintOutcome {
    let (status, response, error) = match answer {
        Answer::Error => (PrintStatus::Error, "", Some("quota exhausted".to_owned())),
        _ => (PrintStatus::Success, REVIEW, None),
    };
    PrintOutcome {
        status,
        response: response.to_owned(),
        usage: AgyUsage::default(),
        finished_reason: None,
        error,
        duration_secs: 0.1,
    }
}

fn fake_spawn(request: &PrintRequest, stop: &PrintStop) -> anyhow::Result<Box<dyn AgyProcess>> {
    let hook = script().on_spawn.take();
    if let Some(hook) = hook {
        hook();
    }
    let mut s = script();
    s.spawned.push((request.clone(), stop.clone()));
    Ok(Box::new(FakeAgy {
        stop: stop.clone(),
        started: Instant::now(),
        answer: s.answer,
        after: s.after,
        deadline: s.deadline,
        ended: Mutex::new(None),
    }))
}

fn native() -> AgyLane {
    AgyLane::Native
}

fn counting_sweep() -> anyhow::Result<usize> {
    SWEEPS.fetch_add(1, Ordering::SeqCst);
    Ok(0)
}

fn agy_tools(tools: Tools) -> Tools {
    Tools {
        agy_lane: native,
        agy_spawn: Some(fake_spawn),
        agy_sweep: counting_sweep,
        ..tools
    }
}

fn with_agy() -> Fixture {
    Fixture::build_with(false, agy_tools, |_| {})
}

fn agy_step(view: &PressureRunView) -> (StepState, AgyStatus) {
    let step = view
        .steps
        .iter()
        .find(|step| step.kind == PressureStepKind::Agy)
        .unwrap_or_else(|| panic!("no agy step: {view:?}"));
    (step.state.clone(), step.agy.clone().unwrap())
}

fn started(f: &Fixture) -> usize {
    f.fake.started.lock().unwrap().len()
}

#[test]
#[serial]
fn a_written_review_is_beside_the_plan_before_address_and_in_the_record() {
    reset(Answer::Success);
    let f = with_agy();
    let report = f.root.join(AGY_REPORT);
    let seen = Arc::new(Mutex::new(None));
    let keep = Arc::clone(&seen);
    *f.fake.on_start.lock().unwrap() = Some(Box::new(move |id: &str| {
        if id == "s-2" {
            *keep.lock().unwrap() = fs::read_to_string(&report).ok();
        }
    }));
    f.start(1);
    let view = f.finished();
    assert!(view.agy, "{view:?}");
    assert_eq!(view.ended.clone().unwrap().kind, RunEndKind::Recorded);
    assert_eq!(
        seen.lock().unwrap().as_deref(),
        Some(REVIEW),
        "no review at /address"
    );
    let (state, status) = agy_step(&view);
    assert_eq!(state, StepState::Done);
    assert_eq!(status.state, AgyState::ReviewWritten);
    assert_eq!(status.report_path.as_deref(), Some(AGY_REPORT));
    assert!(f.plan_text().contains(AGY_ID), "{}", f.plan_text());
    assert!(
        !f.root.join(AGY_REPORT).exists(),
        "the agy report outlived the run"
    );
    let (request, _) = spawned().remove(0);
    assert!(!request.writable && request.extra_env.is_empty());
    assert_eq!(
        (request.model.as_str(), request.effort.as_str()),
        ("gemini-4-carbon", "high")
    );
}

#[test]
#[serial]
fn a_failed_review_does_not_stop_the_run() {
    for codex_review in [true, false] {
        reset(Answer::Error);
        let f = with_agy();
        if codex_review {
            f.codex("report", "");
        }
        f.start(1);
        let view = f.finished();
        assert_eq!(
            view.ended.clone().unwrap().kind,
            RunEndKind::Recorded,
            "{view:?}"
        );
        let (state, status) = agy_step(&view);
        assert_eq!(state, StepState::Failed);
        assert_eq!(status.state, AgyState::Failed);
        assert_eq!(status.error.as_deref(), Some("quota exhausted"));
        assert!(
            f.plan_text().contains(&format!("Agy {AGY_ID}")),
            "a failed review's model is missing from the record: {}",
            f.plan_text()
        );
        let expected = if codex_review { 2 } else { 1 };
        assert_eq!(
            started(&f),
            expected,
            "/address with a Codex review: {codex_review}"
        );
    }
}

/// Start a run whose agy review never answers; return once Claude finished and agy runs alone.
fn agy_running_alone() -> Fixture {
    reset(Answer::Never);
    let f = with_agy();
    f.start(1);
    let runs = f.runs();
    wait_until("agy alone", || {
        runs.last_view()
            .is_some_and(|view| view.step == PressureStepKind::Agy)
    });
    f
}

fn assert_stopped_review(f: &Fixture, view: &PressureRunView) {
    let (state, status) = agy_step(view);
    assert_eq!(state, StepState::Stopped);
    assert_eq!(status.state, AgyState::NoReview);
    assert!(!f.root.join(AGY_REPORT).exists(), "an agy report remains");
    assert!(
        !f.plan_text().contains("## Pressure tests"),
        "a stopped run recorded"
    );
}

#[test]
#[serial]
fn agy_stop_reaches_the_registered_print_stop() {
    let f = agy_running_alone();
    let (_, stop) = spawned().remove(0);
    assert!(!stop.is_stopped());
    let (status, body) = f.call("/api/pressure/stop", &f.holder, None);
    assert_eq!(status, 202, "{body}");
    // The Stop route's teardown stops the review itself, before it returns.
    assert!(
        stop.is_stopped(),
        "the Stop did not reach the run's stop handle"
    );
    let view = f.finished();
    assert_eq!(
        view.ended.clone().unwrap().kind,
        RunEndKind::Stopped,
        "{view:?}"
    );
    assert_stopped_review(&f, &view);
}

#[test]
#[serial]
fn server_shutdown_stops_a_live_agy_review() {
    let f = agy_running_alone();
    let (_, stop) = spawned().remove(0);
    let drains = f.ctx.shutdown().begin(|_: &str| {});
    drains.join().unwrap();
    assert!(
        stop.is_stopped(),
        "the shutdown did not reach the run's stop handle"
    );
    let view = f.finished();
    assert_eq!(
        view.ended.clone().unwrap().kind,
        RunEndKind::Interrupted,
        "{view:?}"
    );
    assert_stopped_review(&f, &view);
}

#[test]
#[serial]
fn agy_stop_at_registration_never_starts_the_review() {
    reset(Answer::Success);
    let f = with_agy();
    let (ctx, holder) = (Arc::downgrade(&f.ctx), f.holder.clone());
    script().on_spawn = Some(Box::new(move || {
        if let Some(ctx) = ctx.upgrade() {
            call_on(&ctx, "/api/pressure/stop", &holder, None);
        }
    }));
    f.start(1);
    let view = f.finished();
    assert_eq!(
        view.ended.clone().unwrap().kind,
        RunEndKind::Stopped,
        "{view:?}"
    );
    let runs = spawned();
    assert_eq!(runs.len(), 1);
    assert!(
        runs[0].1.is_stopped(),
        "the stop registered before the spawn was lost"
    );
    assert_stopped_review(&f, &view);
}

#[test]
#[serial]
fn stop_before_agy_registration_spawns_no_review() {
    reset(Answer::Success);
    let f = with_agy();
    let runs = Arc::downgrade(&f.runs());
    // Stop as the `/pressure` session starts, before its reviewers do.
    *f.fake.on_start.lock().unwrap() = Some(Box::new(move |id| {
        if let Some(runs) = runs.upgrade().filter(|_| id == "s-1") {
            runs.stop(StopCause::Holder("the holder".into()));
        }
    }));
    f.start(1);
    let view = f.finished();
    assert_eq!(
        view.ended.clone().unwrap().kind,
        RunEndKind::Stopped,
        "{view:?}"
    );
    assert!(spawned().is_empty(), "a stopping run spawned an agy review");
    assert!(!f.root.join(AGY_REPORT).exists(), "an agy report remains");
}

#[test]
#[serial]
fn agy_stop_after_completion_changes_nothing() {
    reset(Answer::Success);
    let f = with_agy();
    f.fake.script(vec![
        Script::Marker(Duration::from_millis(150)),
        Script::Hold,
    ]);
    let report = f.root.join(AGY_REPORT);
    let at_teardown = Arc::new(Mutex::new(None));
    let keep = Arc::clone(&at_teardown);
    let path = report.clone();
    *f.fake.on_end.lock().unwrap() = Some(Box::new(move |_: &str| {
        keep.lock()
            .unwrap()
            .get_or_insert(fs::read_to_string(&path).ok());
    }));
    f.start(1);
    wait_until("the second session", || started(&f) == 2);
    let before = fs::read_to_string(&report).unwrap();
    let (status, body) = f.call("/api/pressure/stop", &f.holder, None);
    assert_eq!(status, 202, "{body}");
    let (_, stop) = spawned().remove(0);
    assert!(
        !stop.is_stopped(),
        "a finished review's stop handle was still registered"
    );
    let view = f.finished();
    assert_eq!(view.ended.clone().unwrap().kind, RunEndKind::Stopped);
    let seen = at_teardown.lock().unwrap().clone().flatten();
    assert_eq!(
        seen.as_deref(),
        Some(before.as_str()),
        "the Stop changed the report"
    );
    assert_eq!(agy_step(&view).1.state, AgyState::ReviewWritten);
    assert!(!report.exists(), "the run's cleanup left the agy report");
}

#[test]
#[serial]
fn agy_deadline_ends_the_review_while_claude_is_still_busy() {
    reset(Answer::Never);
    script().deadline = Some(Duration::from_secs(1));
    let f = with_agy();
    f.fake.script(vec![Script::Marker(Duration::from_secs(2))]);
    f.start(1);
    let view = f.finished();
    assert_eq!(
        view.ended.clone().unwrap().kind,
        RunEndKind::Recorded,
        "{view:?}"
    );
    let (state, status) = agy_step(&view);
    assert_eq!(state, StepState::Failed);
    assert_eq!(status.state, AgyState::Failed);
    assert_eq!(
        status.error.as_deref(),
        Some("agy did not finish within 1 s")
    );
    let (_, stop) = spawned().remove(0);
    assert!(
        !stop.is_stopped(),
        "the deadline is the run's own, not a stop"
    );
}

#[test]
#[serial]
fn interrupted_runs_delete_both_reports_and_sweep_once() {
    reset(Answer::Success);
    let f = Fixture::new();
    fs::write(f.root.join(REPORT), "# Review\n").unwrap();
    fs::write(f.root.join(AGY_REPORT), "# Review\n").unwrap();
    let session = RecoveredSession {
        id: "recovered".into(),
        kind: SessionKind::Pressure { plan: PLAN.into() },
        children: Vec::new(),
    };
    let report = RecoveryReport {
        torn_down: vec![session],
        closed: Vec::new(),
        left_alone: Vec::new(),
    };
    let lines = interrupted_runs(&f.root, &report, counting_sweep);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(!f.root.join(REPORT).exists());
    assert!(!f.root.join(AGY_REPORT).exists());
    assert_eq!(SWEEPS.load(Ordering::SeqCst), 1);
}

#[cfg(unix)]
#[test]
#[serial]
fn a_plan_outside_the_repository_runs_without_agy() {
    reset(Answer::Success);
    let link = |root: &Path| {
        let outside = root.parent().unwrap().join("outside/PLAN-out.md");
        fs::create_dir_all(outside.parent().unwrap()).unwrap();
        fs::write(&outside, "# Out\n\n<!-- END loom METADATA -->\n").unwrap();
        std::os::unix::fs::symlink(&outside, root.join("doc/plans/PLAN-out.md")).unwrap();
    };
    let f = Fixture::build_with(false, agy_tools, link);
    let body = start_body("doc/plans/PLAN-out.md", 1);
    // The start route lists no such plan as written; `accept` is the guard behind it.
    let (status, _) = f.call("/api/pressure/start", &f.holder, Some(body.clone()));
    assert_eq!(status, 409);
    let start = serde_json::from_value(body).unwrap();
    let public_id = f.ctx.presence().public_id(&f.holder);
    let accepted = accept(&f.runs(), &f.holder, &public_id, start, None, true);
    let accepted = accepted.unwrap_or_else(|refused| panic!("refused: {refused:?}"));
    assert!(!accepted.agy, "{accepted:?}");
    let view = f.finished();
    assert!(!view.agy);
    assert!(
        spawned().is_empty(),
        "agy reviewed a plan outside the repository"
    );
    let kinds = view.steps.iter().map(|step| &step.kind);
    assert!(
        !kinds.into_iter().any(|kind| *kind == PressureStepKind::Agy),
        "{view:?}"
    );
}

/// The boundary refuses a working directory that is not canonical, so the review runs in the
/// canonical repository even when the server's root is reached through a link.
#[cfg(unix)]
#[test]
#[serial]
fn the_review_runs_in_the_canonical_repository() {
    reset(Answer::Success);
    let f = with_agy();
    let base = f.root.parent().unwrap();
    let link = base.parent().unwrap().join(format!(
        "{}-link",
        base.file_name().unwrap().to_string_lossy()
    ));
    std::os::unix::fs::symlink(base, &link).unwrap();
    let ctx = super::context(&link.join("project"), false);
    let fake = super::FakeSessions::new(ctx.runtime().sessions.clone());
    super::install_with(&ctx, fake, agy_tools(super::tools_at(&f.tools)));
    let runs = ctx.services().pressure_runs().unwrap();
    let start = serde_json::from_value(start_body(PLAN, 1)).unwrap();
    let public_id = ctx.presence().public_id(&f.holder);
    let accepted = accept(&runs, &f.holder, &public_id, start, None, true);
    accepted.unwrap_or_else(|refused| panic!("refused: {refused:?}"));
    super::wait_for("the run's end", || {
        runs.last_view()
            .filter(|view| view.ended.is_some())
            .filter(|_| !runs.running())
    });
    let (request, _) = spawned().remove(0);
    assert_eq!(request.cwd, f.root.canonicalize().unwrap());
}
