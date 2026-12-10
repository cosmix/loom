//! Bridge tests: the options a solo planner runs rooms mode with (`closing_write_on_recovery`,
//! `standing_host_grants`, `skip_closing_write`), the `Paused` end and the authoring pause.

use std::sync::mpsc::channel;
use std::sync::Barrier;
use std::thread;
use std::time::Duration;

use serde_json::json;

use super::commands::PAUSING;
use super::fake_host::*;
use super::tests::wait_for;
use super::tests_recovery::recorded;
use super::{Bridge, BridgeError, EndCause, EndMode, EndOutcome, StartRequest};
use crate::plan_session::kind::SessionKind::{self, Authoring};
use crate::plan_session::model::{DenyReason, Item, SessionState};

const REASON: &str = "A pressure run is in progress.";

/// A solo planner's bridge (both options set) in rooms mode.
fn solo_rooms() -> Harness {
    let h = Harness::ready(|_| {});
    h.bridge.enable_rooms(2);
    h
}

#[test]
fn paused_denies_open_prompts() {
    let h = solo_rooms();
    let s = h.idle(Authoring);
    h.working(&s);
    let pending = h.permission(&s, "Bash", json!({"command": "ls"}));
    h.wait_state(&s, SessionState::Permission);
    let returned = h.bridge.end(&s.id, EndMode::FinalWrite, EndCause::Paused);
    assert_eq!(returned.unwrap(), Vec::<String>::new());
    h.wait_deny(&s, &pending, DenyReason::SessionEnded);
    let answer = h.answer(&s, &pending).unwrap();
    assert_eq!(answer.message.as_deref(), Some(PAUSING));
    let later = h.permission(&s, "Bash", json!({"command": "pwd"}));
    h.wait_deny(&s, &later, DenyReason::SessionEnded);
    let answer = h.answer(&s, &later).unwrap();
    assert_eq!(answer.message.as_deref(), Some(PAUSING), "a new prompt");
}

/// Two live recovered sessions in rooms mode; `skip` names the first to `skip_closing_write`.
fn recover_two(closing_write: bool, skip: bool) -> (Harness, Sess, Sess) {
    let h = Harness::new(|c| {
        c.closing_write_on_recovery = closing_write;
        c.final_write_bound = Duration::from_secs(1);
    });
    h.bridge.enable_rooms(2);
    let first = recorded(&h, Authoring, Some(3_800_301));
    let second = recorded(&h, Authoring, Some(3_800_302));
    for s in [&first, &second] {
        h.spool(s, "SessionStart", json!({"source": "startup"}));
    }
    if skip {
        h.bridge.skip_closing_write(vec![first.id.clone()]);
    }
    (h, first, second)
}

fn ids(sessions: &[super::RecoveredSession]) -> Vec<String> {
    let mut ids: Vec<String> = sessions.iter().map(|s| s.id.clone()).collect();
    ids.sort();
    ids
}

#[test]
fn recovery_tears_down_a_skipped_session() {
    let (h, skipped, closed) = recover_two(true, true);
    let report = h.bridge.recover();
    assert_eq!(ids(&report.torn_down), std::slice::from_ref(&skipped.id));
    assert_eq!(ids(&report.closed), std::slice::from_ref(&closed.id));
    assert!(
        h.host.delivered(&skipped.socket).is_empty(),
        "a closing write"
    );
    assert_eq!(h.sent(&closed), [CLOSING]);
    assert_eq!(h.ended(&skipped.id), Some(EndOutcome::TornDown));
}

#[test]
fn recovery_in_rooms_mode_gives_the_closing_write_only_with_the_option() {
    for closing_write in [true, false] {
        let (h, first, second) = recover_two(closing_write, false);
        let report = h.bridge.recover();
        let mut both = vec![first.id.clone(), second.id.clone()];
        both.sort();
        let (closed, torn) = match closing_write {
            true => (both, Vec::new()),
            false => (Vec::new(), both),
        };
        assert_eq!(ids(&report.closed), closed, "option {closing_write}");
        assert_eq!(ids(&report.torn_down), torn, "option {closing_write}");
        let expected: &[&str] = if closing_write { &[CLOSING] } else { &[] };
        for s in [&first, &second] {
            assert_eq!(h.sent(s), expected, "option {closing_write}");
        }
    }
}

#[test]
fn a_fetch_card_lists_its_host_only_with_standing_host_grants() {
    for grants in [true, false] {
        let h = Harness::ready(|c| c.standing_host_grants = grants);
        h.bridge.enable_rooms(1);
        let s = h.idle(Authoring);
        h.working(&s);
        let request = h.permission(&s, "WebFetch", json!({"url": "https://docs.rs/"}));
        let fetch = wait_for("the fetch card", || {
            let turns = h.bridge.chat_snapshot_of(&s.id)?.turns;
            let mut items = turns.into_iter().flat_map(|turn| turn.items);
            items.find_map(|item| match item {
                Item::Permission {
                    request_id, fetch, ..
                } if request_id == request => fetch,
                _ => None,
            })
        });
        assert_eq!(fetch.listable, grants, "standing_host_grants {grants}");
    }
}

/// A start whose guidance waits for the returned sender: its session stays Preparing.
fn start_preparing(h: &Harness) -> (String, std::sync::mpsc::Sender<()>, thread::JoinHandle<()>) {
    let (release, wait) = channel::<()>();
    let mut request = h.request(Authoring, OPENING, false);
    let guidance = request.guidance;
    request.guidance = Box::new(move |dir| {
        wait.recv().ok();
        guidance(dir)
    });
    let bridge = h.bridge.clone();
    let starting = thread::spawn(move || {
        bridge.start_session(request).unwrap();
    });
    let id = wait_for("the preparing session", || {
        let listed = h.bridge.sessions().into_iter();
        let mut authoring = listed.filter(|(_, kind, _)| *kind == Authoring);
        let id = authoring.find(|(id, ..)| h.host.spec(id).is_none());
        id.map(|(id, ..)| id)
    });
    (id, release, starting)
}

fn busy(bridge: &Bridge, request: StartRequest) -> Option<&'static str> {
    match bridge.start_session(request) {
        Err(BridgeError::Busy(why)) => Some(why),
        _ => None,
    }
}

#[test]
fn a_paused_bridge_refuses_an_authoring_start() {
    let h = solo_rooms();
    let live = h.idle(Authoring);
    let (preparing, release, starting) = start_preparing(&h);
    let mut paused = h.bridge.pause_authoring(REASON);
    paused.sort();
    let mut expected = vec![live.id.clone(), preparing.clone()];
    expected.sort();
    assert_eq!(paused, expected);

    assert_eq!(
        busy(&h.bridge, h.request(Authoring, OPENING, false)),
        Some(REASON)
    );
    let run = h.start(super::tests::pressure());
    assert!(h.host.spec(&run.id).is_some());

    for id in [&preparing, &live.id] {
        h.bridge
            .end(id, EndMode::FinalWrite, EndCause::Paused)
            .unwrap();
    }
    release.send(()).unwrap();
    starting.join().unwrap();
    wait_until("the preparing session's end", || {
        h.ended(&preparing) == Some(EndOutcome::TornDown)
    });
    assert!(h.host.spec(&preparing).is_none(), "a paused start launched");
    assert_eq!(h.ended_cause(&preparing), Some(Some(EndCause::Paused)));

    h.bridge.resume_authoring();
    let next = h.start(Authoring);
    assert!(h.host.spec(&next.id).is_some());
}

#[test]
fn a_start_racing_the_pause_is_listed_or_refused() {
    let h = solo_rooms();
    let starts = 8;
    let barrier = Barrier::new(starts + 1);
    let requests: Vec<StartRequest> = (0..starts)
        .map(|_| h.request(Authoring, OPENING, false))
        .collect();
    let (paused, results) = thread::scope(|scope| {
        let handles: Vec<_> = requests
            .into_iter()
            .map(|request| {
                let (bridge, barrier) = (&h.bridge, &barrier);
                scope.spawn(move || {
                    barrier.wait();
                    bridge.start_session(request)
                })
            })
            .collect();
        barrier.wait();
        let paused = h.bridge.pause_authoring(REASON);
        let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
        (paused, results)
    });
    let mut started = Vec::new();
    for result in results {
        match result {
            Ok(id) => started.push(id),
            Err(BridgeError::Busy(why)) => assert_eq!(why, REASON),
            Err(other) => panic!("unexpected start result: {other:?}"),
        }
    }
    let (mut started, mut paused) = (started, paused);
    started.sort();
    paused.sort();
    assert_eq!(started, paused, "a start launched beside the pause");
}

#[test]
fn a_pause_leaves_summary_and_findings_starts_alone() {
    let h = solo_rooms();
    h.bridge.pause_authoring(REASON);
    for kind in [SessionKind::Summary, SessionKind::FindingsSort] {
        let s = h.start(kind);
        assert!(h.host.spec(&s.id).is_some());
        h.bridge
            .end(&s.id, EndMode::Teardown, EndCause::Caller)
            .unwrap();
        wait_until("the end", || h.ended(&s.id).is_some());
    }
}
