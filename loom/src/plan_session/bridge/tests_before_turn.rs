use std::sync::mpsc;
use std::time::Duration;

use serde_json::json;

use super::fake_host::{wait_until, Harness, CLOSING, OPENING};
use super::{EndCause, EndMode};
use crate::plan_session::kind::SessionKind::Authoring;
use crate::plan_session::model::SessionState;

#[test]
fn test_before_turn_skips_closing_message() {
    let h = Harness::ready(|_| {});
    let (called, calls) = mpsc::channel();
    *h.pins.before.lock().unwrap() = Some(Box::new(move |id, _| {
        called.send(id.to_owned()).unwrap();
    }));
    let s = h.idle(Authoring);
    assert_eq!(calls.try_recv().unwrap(), s.id);
    h.bridge
        .end(&s.id, EndMode::FinalWrite, EndCause::Holder)
        .unwrap();
    wait_until("closing paste", || h.sent(&s) == [CLOSING]);
    assert!(calls.try_recv().is_err());
}

#[test]
fn test_before_turn_allows_concurrent_bridge_calls() {
    let h = Harness::ready(|_| {});
    let (entered, calls) = mpsc::channel();
    let (release, gate) = mpsc::channel();
    let (finished, result) = mpsc::channel();
    *h.pins.before.lock().unwrap() = Some(Box::new(move |_, feature| {
        entered.send(feature.map(str::to_owned)).unwrap();
        // Bound the wait so a regression cannot deadlock the test.
        finished
            .send(gate.recv_timeout(Duration::from_secs(5)))
            .unwrap();
    }));
    let mut request = h.request(Authoring, OPENING, false);
    request.feature = Some("alpha".to_owned());
    let id = h.bridge.start_session(request).unwrap();
    let s = h.sess(&id);
    h.spool(&s, "SessionStart", json!({"source": "startup"}));
    let feature = calls.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(feature.as_deref(), Some("alpha"));
    assert_eq!(h.bridge.chat_session_id().as_deref(), Some(id.as_str()));
    release.send(()).unwrap();
    assert_eq!(result.recv_timeout(Duration::from_secs(5)).unwrap(), Ok(()));
    wait_until("opening paste", || h.host.delivered(&s.socket) == [OPENING]);
}

/// The session reads as idle before its pins are ended: the bridge still reports the turn.
#[test]
fn test_turn_is_ending_until_its_pins_are() {
    let h = Harness::ready(|_| {});
    let s = h.idle(Authoring);
    assert!(!h.bridge.turn_ending());
    h.working(&s);
    let (release, gate) = mpsc::channel();
    *h.pins.end_gate.lock().unwrap() = Some(gate);
    h.spool(&s, "Stop", json!({}));
    h.wait_state(&s, SessionState::Idle);

    assert!(h.bridge.turn_ending());

    release.send(()).unwrap();
    wait_until("the pins to end", || !h.bridge.turn_ending());
}
