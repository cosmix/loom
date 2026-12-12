//! The no-progress bound of a Claude step: a silent session is stopped; transcript writes,
//! a pending question, an end and a Stop are not mistaken for silence.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serial_test::serial;

use super::fake::{Call, Script};
use super::{wait_until, Fixture};
use crate::plan_server::pressure::view::StopCause;
use crate::plan_server::wire::pressure::{PressureEnd, RunEndKind, StepState};
use crate::plan_session::bridge::{BridgeEvent, EndCause, EndMode, Transcripts};
use crate::plan_session::model::SessionState;
use crate::process::sandbox_probe::skip_without_group_signals;

const LIMIT: Duration = Duration::from_millis(800);

fn assert_stalled(end: &PressureEnd) {
    assert_eq!(end.kind, RunEndKind::Failed, "{end:?}");
    assert_eq!(end.step.as_deref(), Some("round 1 /pressure"));
    let reason = end.reason.clone().unwrap_or_default();
    assert!(reason.contains("made no progress for"), "{reason}");
    assert!(reason.contains("pressure.step_timeout_secs"), "{reason}");
}

fn torn_down(f: &Fixture) -> bool {
    let teardown = Call::End("s-1".into(), EndMode::Teardown, EndCause::Caller);
    f.fake.calls().contains(&teardown)
}

#[test]
#[serial]
fn a_silent_session_is_stopped() {
    let false = skip_without_group_signals("a_silent_session_is_stopped") else {
        return;
    };
    let f = Fixture::stopping_idle_after(LIMIT);
    f.codex("sleep", "30");
    f.fake.script(vec![Script::Hold]);
    f.start(1);
    assert_stalled(&f.ended());
    assert!(torn_down(&f), "{:?}", f.fake.calls());
}

/// Append to `path` every 200 ms until `done`.
fn keep_writing(path: PathBuf, done: Arc<AtomicBool>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        while !done.load(Ordering::SeqCst) {
            let file = OpenOptions::new().create(true).append(true).open(&path);
            file.and_then(|mut file| file.write_all(b"{}\n")).unwrap();
            thread::sleep(Duration::from_millis(200));
        }
    })
}

#[test]
#[serial]
fn a_growing_subagent_transcript_is_progress() {
    let f = Fixture::stopping_idle_after(LIMIT);
    let main = f.root.join("transcripts/session.jsonl");
    let subagent = f.root.join("transcripts/session/subagents/agent-a1.jsonl");
    fs::create_dir_all(subagent.parent().unwrap()).unwrap();
    fs::write(&main, "").unwrap();
    *f.fake.transcripts.lock().unwrap() = Some(Transcripts {
        main: Some(main),
        subagents: vec![("a1".into(), subagent.clone())],
    });
    f.codex("report", "");
    f.fake.script(vec![Script::Marker(LIMIT * 4)]);
    let done = Arc::new(AtomicBool::new(false));
    let writer = keep_writing(subagent, Arc::clone(&done));
    f.start(1);
    let end = f.ended();
    done.store(true, Ordering::SeqCst);
    writer.join().unwrap();
    assert_eq!(end.kind, RunEndKind::Recorded, "{end:?}");
}

#[test]
#[serial]
fn a_pending_question_pauses_the_bound() {
    let false = skip_without_group_signals("a_pending_question_pauses_the_bound") else {
        return;
    };
    let f = Fixture::stopping_idle_after(LIMIT);
    f.codex("sleep", "30");
    f.fake.script(vec![Script::Hold]);
    f.start(1);
    wait_until("the session's start", || {
        f.fake.calls().contains(&Call::Start("s-1".into()))
    });
    let waiting = |waiting| BridgeEvent::Waiting {
        session: "s-1".into(),
        waiting,
    };
    f.fake.emit(&waiting(true));
    thread::sleep(LIMIT * 4);
    assert!(f.runs().running(), "stopped while waiting for an answer");
    assert!(!torn_down(&f), "{:?}", f.fake.calls());
    f.fake.emit(&waiting(false));
    assert_stalled(&f.ended());
}

#[test]
#[serial]
fn a_pending_permission_pauses_the_bound() {
    let false = skip_without_group_signals("a_pending_permission_pauses_the_bound") else {
        return;
    };
    let f = Fixture::stopping_idle_after(LIMIT);
    f.codex("sleep", "30");
    f.fake.script(vec![Script::Hold]);
    f.start(1);
    wait_until("the session's start", || {
        f.fake.calls().contains(&Call::Start("s-1".into()))
    });
    let state = |state| BridgeEvent::State {
        id: "s-1".into(),
        state,
    };
    f.fake.emit(&state(SessionState::Permission));
    thread::sleep(LIMIT * 4);
    assert!(
        f.runs().running(),
        "stopped while a permission card was open"
    );
    assert!(!torn_down(&f), "{:?}", f.fake.calls());
    f.fake.emit(&state(SessionState::Working));
    assert_stalled(&f.ended());
}

#[test]
#[serial]
fn an_end_wins_over_an_expired_bound() {
    let f = Fixture::stopping_idle_after(Duration::ZERO);
    f.codex("report", "");
    f.fake.script(vec![
        Script::Marker(Duration::ZERO),
        Script::Marker(Duration::ZERO),
    ]);
    f.start(1);
    let end = f.ended();
    assert_eq!(end.kind, RunEndKind::Recorded, "{end:?}");
}

#[test]
#[serial]
fn a_stop_wins_over_an_expired_bound() {
    let f = Fixture::stopping_idle_after(Duration::ZERO);
    f.codex("report", "");
    f.fake
        .script(vec![Script::Marker(Duration::ZERO), Script::Hold]);
    let runs = Arc::downgrade(&f.runs());
    // Stop as `/address` starts: its wait finds the bound expired and the Stop pressed.
    *f.fake.on_start.lock().unwrap() = Some(Box::new(move |id| {
        if let Some(runs) = runs.upgrade().filter(|_| id == "s-2") {
            runs.stop(StopCause::Holder("the holder".into()));
        }
    }));
    f.start(1);
    let view = f.finished();
    let end = view.ended.clone().unwrap();
    assert_eq!(end.kind, RunEndKind::Stopped, "{end:?}");
    let address = view.steps.last().unwrap();
    assert_eq!(address.state, StepState::Stopped, "{view:?}");
}
