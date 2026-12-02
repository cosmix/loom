//! Bridge tests: the Enter that submits a paste is pressed by a later tick, once per paste,
//! without holding another session and never for a session that ended first.

use std::thread;
use std::time::Duration;

use serde_json::json;

use super::fake_host::*;
use super::flow::ENTER_AFTER_PASTE;
use super::{EndCause, EndMode};
use crate::plan_session::kind::SessionKind::{Authoring, Summary};
use crate::plan_session::model::SessionState;

fn send(h: &Harness, s: &Sess, text: &str) {
    h.bridge.send(&s.id, text.to_owned(), Vec::new()).unwrap();
}

fn submits(calls: &[Call], s: &Sess) -> usize {
    let wanted = Call::SubmitPaste(s.socket.clone());
    calls.iter().filter(|call| **call == wanted).count()
}

fn pasted(s: &Sess, text: &str) -> Call {
    Call::Deliver(s.socket.clone(), text.to_owned())
}

/// The calls logged after the first `from`.
fn since(h: &Harness, from: usize) -> Vec<Call> {
    h.host.calls().split_off(from)
}

fn opening_submitted(h: &Harness, s: &Sess) {
    wait_until("the opening's Enter", || submits(&h.host.calls(), s) == 1);
}

/// An idle chat whose opening has had its Enter.
fn idle_chat(h: &Harness) -> Sess {
    let s = h.idle(Authoring);
    opening_submitted(h, &s);
    s
}

/// A Summary session idle after its opening; a `Stop` would close it, so an idle prompt ends
/// its turn.
fn idle_summary(h: &Harness) -> Sess {
    let s = h.start(Summary);
    h.spool(&s, "SessionStart", json!({"source": "startup"}));
    wait_until("the opening", || h.host.delivered(&s.socket) == [OPENING]);
    h.working(&s);
    h.spool(
        &s,
        "Notification",
        json!({"notification_type": "idle_prompt"}),
    );
    h.wait_state(&s, SessionState::Idle);
    opening_submitted(h, &s);
    s
}

#[test]
fn each_paste_is_submitted_once_after_the_pause() {
    let h = Harness::ready(|_| {});
    let s = idle_chat(&h);
    let from = h.host.calls().len();
    send(&h, &s, "A");
    wait_until("the Enter", || submits(&since(&h, from), &s) == 1);
    settle();

    let calls = h.host.timed_calls().split_off(from);
    let seen: Vec<&Call> = calls.iter().map(|(_, call)| call).collect();
    assert_eq!(
        seen,
        [&pasted(&s, "A"), &Call::SubmitPaste(s.socket.clone())]
    );
    let pause = calls[1].0.duration_since(calls[0].0);
    assert!(pause >= ENTER_AFTER_PASTE, "Enter after only {pause:?}");
}

#[test]
fn a_waiting_enter_does_not_hold_another_session() {
    let h = Harness::ready(|_| {});
    let chat = idle_chat(&h);
    let summary = idle_summary(&h);
    let from = h.host.calls().len();
    send(&h, &chat, "A");
    send(&h, &summary, "B");
    wait_until("both Enters", || {
        let calls = since(&h, from);
        submits(&calls, &chat) == 1 && submits(&calls, &summary) == 1
    });
    settle();

    let calls = since(&h, from);
    let first_enter = calls
        .iter()
        .position(|call| matches!(call, Call::SubmitPaste(_)))
        .unwrap();
    for paste in [pasted(&chat, "A"), pasted(&summary, "B")] {
        let at = calls.iter().position(|call| *call == paste).unwrap();
        assert!(at < first_enter, "{calls:?}");
    }
    assert_eq!(submits(&calls, &chat), 1);
    assert_eq!(submits(&calls, &summary), 1);
}

#[test]
fn a_second_paste_waits_for_the_first_enter() {
    let h = Harness::ready(|_| {});
    let s = idle_chat(&h);
    h.working(&s);
    let from = h.host.calls().len();
    send(&h, &s, "A");
    send(&h, &s, "B");
    h.spool(&s, "Stop", json!({}));
    wait_until("A", || since(&h, from).contains(&pasted(&s, "A")));
    // A's turn runs and ends well inside the pause, so only the pending Enter holds B.
    h.working(&s);
    h.spool(&s, "Stop", json!({}));
    wait_until("B", || since(&h, from).contains(&pasted(&s, "B")));

    let calls = since(&h, from);
    let enter = Call::SubmitPaste(s.socket.clone());
    assert_eq!(calls[..3], [pasted(&s, "A"), enter, pasted(&s, "B")]);
}

#[test]
fn an_ended_session_gets_no_pending_enter() {
    let h = Harness::ready(|_| {});
    let s = idle_chat(&h);
    let from = h.host.calls().len();
    send(&h, &s, "A");
    wait_until("A", || since(&h, from).contains(&pasted(&s, "A")));
    h.bridge
        .end(&s.id, EndMode::Teardown, EndCause::Holder)
        .unwrap();
    thread::sleep(Duration::from_millis(500));

    let calls = since(&h, from);
    assert!(
        calls.contains(&Call::Teardown(s.socket.clone())),
        "{calls:?}"
    );
    assert_eq!(submits(&calls, &s), 0, "{calls:?}");
}
