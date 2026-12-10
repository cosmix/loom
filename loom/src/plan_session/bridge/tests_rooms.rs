//! Hosted delivery reservations across driver and command boundaries.

use std::time::Duration;

use serde_json::json;

use super::fake_host::*;
use super::{BridgeEvent, EndCause, EndMode, SendOutcome};
use crate::plan_session::kind::SessionKind::{Authoring, Summary};
use crate::plan_session::model::{Item, SessionState};
use crate::process::IdentityStatus;

fn rooms(cap: u32) -> Harness {
    let h = Harness::ready(hosted);
    h.bridge.enable_rooms(cap);
    h
}

#[test]
fn test_recover_verified_room_without_closing_message() {
    let h = Harness::new(|c| {
        hosted(c);
        c.final_write_bound = Duration::from_secs(1);
    });
    h.bridge.enable_rooms(2);
    let alive = super::tests_recovery::recorded(&h, Authoring, Some(3_800_201));
    let unsure = super::tests_recovery::recorded(&h, Authoring, Some(3_800_202));
    h.host
        .set_identity(unsure.pid, IdentityStatus::Unverifiable);
    let pending = alive.dir.path().join("pending.json");
    std::fs::write(pending, br#"{"texts":["queued"]}"#).unwrap();
    h.spool(&alive, "SessionStart", json!({"source": "startup"}));

    let report = h.bridge.recover();
    assert!(report.closed.is_empty());
    assert_eq!(report.torn_down.len(), 1);
    assert_eq!(report.torn_down[0].id, alive.id);
    assert_eq!(h.host.count(&Call::Teardown(alive.socket.clone())), 1);
    assert!(h.host.delivered(&alive.socket).is_empty());
    assert_eq!(h.ended(&alive.id), Some(super::EndOutcome::TornDown));
    let returned = h.count_events(|event| {
        matches!(event,
            BridgeEvent::InputReturned { id, texts } if id == &alive.id && texts == &["queued"]
        )
    });
    assert_eq!(returned, 1);
    assert!(unsure.dir.record().exists());
    assert_eq!(h.host.count(&Call::Teardown(unsure.socket)), 0);
}

#[test]
fn test_fetch_card_hides_host_listing_in_rooms() {
    let h = rooms(1);
    let s = h.idle(Authoring);
    h.working(&s);
    let request = h.permission(&s, "WebFetch", json!({"url": "https://docs.rs/"}));
    let fetch = super::tests::wait_for("room fetch card", || {
        let turns = h.bridge.chat_snapshot_of(&s.id)?.turns;
        let mut items = turns.into_iter().flat_map(|turn| turn.items);
        items.find_map(|item| match item {
            Item::Permission {
                request_id, fetch, ..
            } if request_id == request => fetch,
            _ => None,
        })
    });
    assert_eq!(fetch.host.as_deref(), Some("docs.rs"));
    assert!(!fetch.listable);
    assert_eq!(h.bridge.fetch_host(&s.id, &request).unwrap(), "docs.rs");
}

fn send(h: &Harness, s: &Sess, text: &str) -> String {
    match h.bridge.send(&s.id, text.into(), Vec::new()).unwrap() {
        SendOutcome::Queued { queue_id } => queue_id,
        SendOutcome::Delivering { item_id } => item_id,
    }
}

fn paste(h: &Harness, s: &Sess, text: &str) -> String {
    let id = send(h, s, text);
    wait_until("paste", || h.sent(s) == [text]);
    id
}

fn confirm(h: &Harness, s: &Sess, text: &str) {
    h.spool(s, "UserPromptSubmit", json!({"prompt": text}));
    h.wait_state(s, SessionState::Working);
}

fn stop(h: &Harness, s: &Sess) {
    h.spool(s, "Stop", json!({}));
}

fn waiting_events(h: &Harness, s: &Sess) -> Vec<bool> {
    h.events
        .lock()
        .unwrap()
        .iter()
        .filter_map(|event| match event {
            BridgeEvent::Waiting { session, waiting } if session == &s.id => Some(*waiting),
            _ => None,
        })
        .collect()
}

#[test]
fn test_grant_fifo_with_three_waiting_sessions() {
    let h = rooms(1);
    let active = h.idle(Authoring);
    let mut others: Vec<_> = (0..3).map(|_| h.idle(Authoring)).collect();
    others.sort_by(|a, b| b.id.cmp(&a.id));
    paste(&h, &active, "first");
    confirm(&h, &active, "first");

    let mut order = Vec::new();
    for s in &others {
        send(&h, s, "next");
        order.push(s.id.clone());
        wait_until("FIFO wait", || h.bridge.turn_slots().waiting == order);
    }
    stop(&h, &active);
    for s in &others {
        wait_until("FIFO grant", || h.sent(s) == ["next"]);
        assert_eq!(h.bridge.turn_slots().running, std::slice::from_ref(&s.id));
        wait_until("waiting transitions", || {
            waiting_events(&h, s) == [true, false]
        });
        confirm(&h, s, "next");
        stop(&h, s);
    }
    wait_until("all released", || h.bridge.turn_slots().running.is_empty());
}

#[test]
fn test_gate_continuation_when_summary_opening_runs() {
    let h = rooms(0);
    assert_eq!(h.bridge.turn_slots().cap, Some(1));
    let summary = h.start(Summary);
    h.spool(&summary, "SessionStart", json!({"source": "startup"}));
    wait_until("summary pasted", || {
        h.host.delivered(&summary.socket) == [OPENING]
    });
    confirm(&h, &summary, OPENING);
    let request = h.request(Authoring, "continue after restart", false);
    let continuation = h.sess(&h.bridge.start_session(request).unwrap());
    h.spool(&continuation, "SessionStart", json!({"source": "startup"}));
    wait_until("continuation waiting", || {
        h.bridge.turn_slots().waiting == std::slice::from_ref(&continuation.id)
    });
    assert_eq!(
        h.bridge.turn_slots().running,
        std::slice::from_ref(&summary.id)
    );
    assert!(h.host.delivered(&continuation.socket).is_empty());
    stop(&h, &summary);
    wait_until("continuation pasted", || {
        h.host.delivered(&continuation.socket) == ["continue after restart"]
    });
    assert_eq!(h.bridge.turn_slots().running, [continuation.id]);
}

#[test]
fn test_keep_slot_when_background_handback_stops_before_confirmation() {
    let h = rooms(1);
    let a = h.idle(Authoring);
    let b = h.idle(Authoring);
    let delivery = paste(&h, &a, "mine");
    send(&h, &b, "later");
    wait_until("second session waiting", || {
        !h.bridge.turn_slots().waiting.is_empty()
    });
    confirm(&h, &a, "<task-notification>finished</task-notification>");
    stop(&h, &a);
    h.wait_state(&a, SessionState::Idle);
    assert_eq!(h.bridge.turn_slots().running, std::slice::from_ref(&a.id));
    assert!(h.sent(&b).is_empty());
    confirm(&h, &a, "mine");
    wait_until("matched delivery", || {
        h.count_events(|event| {
            matches!(event, BridgeEvent::TurnStarted {
            id, delivery: Some(sent), ..
        } if id == &a.id && sent == &delivery)
        }) == 1
    });
    assert_eq!(
        h.count_events(|event| matches!(event, BridgeEvent::TurnStarted {
        id, delivery: None, ..
    } if id == &a.id)),
        1
    );
    stop(&h, &a);
    wait_until("second session pasted", || h.sent(&b) == ["later"]);
}

fn check_release(end: impl FnOnce(&Harness, &Sess)) {
    let h = rooms(2);
    let sentinel = h.idle(Authoring);
    let active = h.idle(Authoring);
    let next = h.idle(Authoring);
    paste(&h, &sentinel, "hold");
    confirm(&h, &sentinel, "hold");
    paste(&h, &active, "work");
    confirm(&h, &active, "work");
    send(&h, &next, "next");
    wait_until("waiting", || {
        h.bridge.turn_slots().waiting == [next.id.clone()]
    });
    end(&h, &active);
    wait_until("released", || h.sent(&next) == ["next"]);
    let mut expected = [sentinel.id, next.id];
    expected.sort();
    assert_eq!(h.bridge.turn_slots().running, expected);
}

#[test]
fn test_release_when_turn_ends() {
    for event in ["Stop", "StopFailure", "Notification"] {
        check_release(|h, s| h.spool(s, event, json!({"notification_type": "idle_prompt"})));
    }
}

#[test]
fn test_release_when_interrupt_settles() {
    check_release(|h, s| {
        h.bridge.interrupt(&s.id).unwrap();
        assert!(h.bridge.turn_slots().running.contains(&s.id));
        h.record(s, interrupted());
    });
}

#[test]
fn test_release_when_session_ends_or_fails() {
    check_release(|h, s| h.spool(s, "SessionEnd", json!({})));
    check_release(|h, s| h.host.set_identity(s.pid, IdentityStatus::Dead));
    check_release(|h, s| {
        h.bridge
            .end(&s.id, EndMode::Teardown, EndCause::Caller)
            .unwrap();
    });
}

#[test]
fn test_release_when_delivery_times_out() {
    let h = Harness::ready(|c| c.delivery_timeout = Duration::from_secs(1));
    h.bridge.enable_rooms(1);
    let a = h.idle(Authoring);
    let b = h.idle(Authoring);
    paste(&h, &a, "unconfirmed");
    send(&h, &b, "next");
    wait_until("waiter", || h.bridge.turn_slots().waiting == [b.id.clone()]);
    wait_until("timeout freed slot", || h.sent(&b) == ["next"]);
    confirm(&h, &b, "next");
    stop(&h, &a);
    h.wait_state(&a, SessionState::Idle);
    assert_eq!(h.bridge.turn_slots().running, [b.id]);
}

#[test]
fn test_match_delivery_when_transcript_precedes_submit_hook() {
    let h = rooms(1);
    let s = h.idle(Authoring);
    let id = paste(&h, &s, "record first");
    let before = h.count_events(|event| matches!(event, BridgeEvent::TurnStarted { .. }));
    h.record(
        &s,
        json!({"type": "user", "origin": {"kind": "human"},
        "message": {"role": "user", "content": "record first"}}),
    );
    wait_until("confirmed turn", || {
        h.count_events(|event| {
            matches!(event,
                BridgeEvent::TurnStarted { delivery: Some(sent), .. } if sent == &id
            )
        }) == 1
    });
    assert_eq!(h.bridge.turn_slots().running, std::slice::from_ref(&s.id));
    confirm(&h, &s, "record first");
    stop(&h, &s);
    wait_until("released", || h.bridge.turn_slots().running.is_empty());
    assert_eq!(
        h.count_events(|event| matches!(event, BridgeEvent::TurnStarted { .. })),
        before + 1
    );
}

#[test]
fn test_end_waiter_without_claiming_slot_for_close() {
    let h = rooms(1);
    let a = h.idle(Authoring);
    let b = h.idle(Authoring);
    paste(&h, &b, "first");
    confirm(&h, &b, "first");
    stop(&h, &b);
    h.wait_state(&b, SessionState::Idle);
    paste(&h, &a, "hold");
    confirm(&h, &a, "hold");
    send(&h, &b, "withdraw on end");
    wait_until("waiting", || {
        h.bridge.turn_slots().waiting == [b.id.clone()]
    });
    let returned = h
        .bridge
        .end(&b.id, EndMode::FinalWrite, EndCause::Holder)
        .unwrap();
    assert_eq!(returned, ["withdraw on end"]);
    assert!(h.bridge.turn_slots().waiting.is_empty());
    wait_until("closing exempt", || h.sent(&b) == ["first", CLOSING]);
    h.spool(&b, "UserPromptSubmit", json!({"prompt": CLOSING}));
    stop(&h, &b);
    wait_until("closed", || h.ended(&b.id).is_some());
    assert_eq!(h.bridge.turn_slots().running, [a.id]);
}

#[test]
fn test_room_delivery_late_confirmation_counts_running_session() {
    let h = Harness::ready(|c| c.delivery_timeout = Duration::from_secs(1));
    h.bridge.enable_rooms(1);
    let late = h.idle(Authoring);
    let active = h.idle(Authoring);
    let next = h.idle(Authoring);
    paste(&h, &late, "late");
    send(&h, &active, "active");
    wait_until("timeout freed slot", || h.sent(&active) == ["active"]);
    confirm(&h, &active, "active");
    confirm(&h, &late, "late");
    send(&h, &next, "next");
    wait_until("waiter at cap", || {
        !h.bridge.turn_slots().waiting.is_empty()
    });
    stop(&h, &active);
    h.wait_state(&active, SessionState::Idle);
    check_held_until_stop(&h, &late, &next);
}

#[test]
fn test_room_delivery_unprompted_turn_holds_slot() {
    let h = rooms(1);
    let background = h.idle(Authoring);
    let next = h.idle(Authoring);
    confirm(
        &h,
        &background,
        "<task-notification>done</task-notification>",
    );
    send(&h, &next, "next");
    wait_until("background holds slot", || {
        !h.bridge.turn_slots().waiting.is_empty()
    });
    check_held_until_stop(&h, &background, &next);
}

fn check_held_until_stop(h: &Harness, holder: &Sess, next: &Sess) {
    assert_eq!(
        h.bridge.turn_slots().running,
        std::slice::from_ref(&holder.id)
    );
    assert!(h.sent(next).is_empty());
    stop(h, holder);
    wait_until("waiter pasted", || h.sent(next) == ["next"]);
    assert_eq!(
        h.bridge.turn_slots().running,
        std::slice::from_ref(&next.id)
    );
}

#[test]
fn test_room_delivery_stop_during_pins_prevents_paste() {
    let h = rooms(1);
    let s = h.idle(Authoring);
    let (entered, pending) = std::sync::mpsc::channel();
    let (release, proceed) = std::sync::mpsc::channel();
    *h.pins.before.lock().unwrap() = Some(Box::new(move |_, _| {
        entered.send(()).unwrap();
        proceed.recv_timeout(Duration::from_secs(5)).unwrap();
    }));
    send(&h, &s, "cancel before paste");
    pending.recv_timeout(Duration::from_secs(5)).unwrap();
    let stopped = h.bridge.interrupt(&s.id);
    release.send(()).unwrap();
    assert!(stopped.is_ok());
    wait_until("escape", || {
        h.host.count(&Call::Interrupt(s.socket.clone())) == 1
    });
    assert!(h.sent(&s).is_empty());
}

fn check_stopped_submit(observe: impl FnOnce(&Harness, &Sess)) {
    let h = Harness::ready(|c| c.delivery_timeout = Duration::from_secs(1));
    h.bridge.enable_rooms(1);
    let s = h.idle(Authoring);
    let submits = h.host.count(&Call::SubmitPaste(s.socket.clone()));
    paste(&h, &s, "still in transit");
    wait_until("paste submitted", || {
        h.host.count(&Call::SubmitPaste(s.socket.clone())) > submits
    });
    h.bridge.interrupt(&s.id).unwrap();
    let escape = Call::Interrupt(s.socket.clone());
    wait_until("initial escape", || h.host.count(&escape) == 1);
    observe(&h, &s);
    wait_until("late turn interrupted", || h.host.count(&escape) == 2);
}

#[test]
fn test_room_delivery_stop_cancels_submit_observed_after_escape() {
    check_stopped_submit(|h, s| confirm(h, s, "still in transit"));
}

#[test]
fn test_room_delivery_stop_cancels_record_observed_after_escape() {
    check_stopped_submit(|h, s| {
        h.record(
            s,
            json!({"type": "user", "origin": {"kind":"human"},
            "message": {"role":"user", "content":"still in transit"}}),
        );
    });
}

/// Two rooms with overlapping open turns; the key of the first one's pins.
fn overlapping_turns(h: &Harness) -> (Sess, String) {
    let (a, b) = (h.idle(Authoring), h.idle(Authoring));
    h.working(&a);
    h.working(&b);
    let prefix = format!("{}/", a.id);
    let key = super::tests::wait_for("the open turn's pins", || {
        let begins = h.pins.begins.lock().unwrap();
        let open = begins.iter().rfind(|key| key.starts_with(&prefix));
        open.filter(|key| !h.pins.ends.lock().unwrap().contains(key))
            .cloned()
    });
    (a, key)
}

fn assert_pins_ended_once(h: &Harness, s: &Sess, key: &str) {
    wait_until("the session to end", || h.ended(&s.id).is_some());
    wait_until("the pins to end", || !h.bridge.turn_ending());
    let ends = h.pins.ends.lock().unwrap();
    assert_eq!(ends.iter().filter(|ended| *ended == key).count(), 1);
}

#[test]
fn test_teardown_mid_turn_ends_the_turn_pins() {
    let h = rooms(2);
    let (a, key) = overlapping_turns(&h);
    h.bridge
        .end(&a.id, EndMode::Teardown, EndCause::Caller)
        .unwrap();
    assert_pins_ended_once(&h, &a, &key);
}

#[test]
fn test_process_death_mid_turn_ends_the_turn_pins() {
    let h = Harness::ready(|c| {
        hosted(c);
        c.identity_interval = Duration::from_millis(20);
    });
    h.bridge.enable_rooms(2);
    let (a, key) = overlapping_turns(&h);
    let pid = h.host.spec(&a.id).unwrap().1;
    h.host.set_identity(pid, IdentityStatus::Dead);
    assert_pins_ended_once(&h, &a, &key);
}
