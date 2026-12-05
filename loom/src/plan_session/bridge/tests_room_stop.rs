use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

use super::super::fake_host::{wait_until, Call, Harness, Sess};
use super::super::BridgeEvent;
use crate::plan_session::kind::SessionKind::Authoring;
use crate::plan_session::model::SessionState;
use serde_json::json;

fn before_paste(h: &Harness) -> (Receiver<()>, Sender<()>) {
    let (entered, pending) = channel();
    let (release, proceed) = channel();
    *h.pins.before.lock().unwrap() = Some(Box::new(move |_, _| {
        entered.send(()).unwrap();
        proceed.recv_timeout(Duration::from_secs(5)).unwrap();
    }));
    (pending, release)
}

fn send(h: &Harness, s: &Sess) {
    h.bridge.send(&s.id, "continue".into(), Vec::new()).unwrap();
}

fn wait_escape(h: &Harness, s: &Sess) {
    wait_until("escape", || {
        h.host.count(&Call::Interrupt(s.socket.clone())) == 1
    });
}

#[test]
fn test_ignore_stopped_key_when_paste_never_reached_pane() {
    let h = Harness::ready(|_| {});
    h.bridge.enable_rooms(1);
    let s = h.idle(Authoring);
    let (entered, release) = before_paste(&h);
    send(&h, &s);
    entered.recv_timeout(Duration::from_secs(5)).unwrap();
    h.bridge.interrupt(&s.id).unwrap();
    release.send(()).unwrap();
    wait_escape(&h, &s);
    assert!(h.sent(&s).is_empty());
    let empty = h
        .bridge
        .with_session(&s.id, |s, _| s.flow.delivery.stopped_prompts.is_empty());
    assert_eq!(empty, Some(true));
}

#[test]
fn test_prevent_paste_when_interrupt_step_has_taken_delivery() {
    let h = Harness::ready(|_| {});
    h.bridge.enable_rooms(1);
    let s = h.idle(Authoring);
    let (entered, release) = before_paste(&h);
    send(&h, &s);
    entered.recv_timeout(Duration::from_secs(5)).unwrap();
    // Suspend the interrupting caller after the locked step, before its external work.
    let _pending = h
        .bridge
        .with_session(&s.id, |session, step| {
            session.interrupt(step).unwrap();
            session.stop_room_paste(step)
        })
        .unwrap();
    release.send(()).unwrap();
    wait_escape(&h, &s);
    assert!(h.sent(&s).is_empty());
}

#[test]
fn test_keep_turn_when_confirmed_retry_has_same_stopped_key() {
    let h = Harness::ready(|_| {});
    h.bridge.enable_rooms(1);
    let s = h.idle(Authoring);
    send(&h, &s);
    wait_until("first paste", || h.sent(&s) == ["continue"]);
    h.bridge.interrupt(&s.id).unwrap();
    wait_escape(&h, &s);
    h.spool(&s, "Stop", json!({}));
    send(&h, &s);
    wait_until("retry paste", || h.sent(&s) == ["continue", "continue"]);
    h.spool(&s, "UserPromptSubmit", json!({"prompt": "continue"}));
    h.wait_state(&s, SessionState::Working);
    let escaping = h.bridge.with_session(&s.id, |session, step| {
        session.confirm_text(chrono::Utc::now(), "continue", step);
        session.flow.turn.press_pending
    });
    assert_eq!(escaping, Some(false));
}

#[test]
fn test_grant_next_waiter_when_fifo_head_starts_background_turn() {
    let h = Harness::ready(|_| {});
    h.bridge.enable_rooms(2);
    let a = h.idle(Authoring);
    let b = h.idle(Authoring);
    let head = h.idle(Authoring);
    let next = h.idle(Authoring);
    for s in [&a, &b] {
        h.working(s);
    }
    send(&h, &head);
    wait_until("first waiter", || {
        h.bridge.turn_slots().waiting == std::slice::from_ref(&head.id)
    });
    send(&h, &next);
    wait_until("two waiters", || h.bridge.turn_slots().waiting.len() == 2);
    h.spool(
        &head,
        "UserPromptSubmit",
        json!({"prompt": "<task-notification>done"}),
    );
    h.wait_state(&head, SessionState::Working);
    for s in [&a, &b] {
        h.spool(s, "Stop", json!({}));
        h.wait_state(s, SessionState::Idle);
    }
    wait_until("free slot granted", || h.sent(&next) == ["continue"]);
    assert!(h.sent(&head).is_empty());
    h.spool(&head, "Stop", json!({}));
    wait_until("original delivery resumes", || {
        h.sent(&head) == ["continue"]
    });
    wait_until("original waiter granted", || {
        h.count_events(|event| {
            matches!(event,
                BridgeEvent::Waiting { session, waiting: false } if session == &head.id
            )
        }) == 1
    });
}
