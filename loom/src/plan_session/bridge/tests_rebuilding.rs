//! Bridge tests: `set_rebuilding` stores the rebuilt summary ids on the turn, so a snapshot
//! (a browser reconnect) and a later update of the same turn keep them.

use std::sync::{Arc, Mutex};

use super::fake_host::*;
use crate::plan_session::kind::SessionKind::Authoring;
use crate::plan_session::model::ChatDelta;

fn listed(h: &Harness, turn_id: &str) -> Vec<String> {
    let turns = h.bridge.chat_snapshot(true).turns;
    let found = turns.into_iter().find(|turn| turn.id == turn_id);
    found.expect("the turn").summaries_rebuilding
}

fn published(h: &Harness, turn_id: &str) -> Vec<Vec<String>> {
    let deltas = h.deltas.lock().unwrap();
    let ids = deltas.iter().filter_map(|delta| match delta {
        ChatDelta::TurnUpdated {
            turn_id: id,
            summaries_rebuilding,
            ..
        } if id == turn_id => Some(summaries_rebuilding.clone()),
        _ => None,
    });
    ids.collect()
}

#[test]
fn rebuilt_summary_ids_survive_a_snapshot_and_a_later_update_of_the_turn() {
    let h = Harness::ready(|_| {});
    let s = h.idle(Authoring);
    h.working(&s);
    let turn_id = h
        .bridge
        .chat_snapshot(true)
        .turns
        .last()
        .unwrap()
        .id
        .clone();
    h.bridge
        .set_rebuilding(Some((&s.id, &turn_id)), vec!["a".to_owned()]);
    assert_eq!(published(&h, &turn_id).last(), Some(&vec!["a".to_owned()]));
    assert_eq!(listed(&h, &turn_id), ["a"], "the snapshot lost the ids");

    let before = published(&h, &turn_id).len();
    h.record(&s, interrupted());
    wait_until("the turn update", || published(&h, &turn_id).len() > before);
    assert_eq!(published(&h, &turn_id).last(), Some(&vec!["a".to_owned()]));
    assert_eq!(listed(&h, &turn_id), ["a"]);

    h.bridge.set_rebuilding(None, vec!["b".to_owned()]);
    assert_eq!(
        listed(&h, &turn_id),
        ["a"],
        "None named the single chat's turn"
    );
    h.bridge
        .set_rebuilding(Some((&s.id, "t999")), vec!["c".to_owned()]);
    assert_eq!(listed(&h, &turn_id), ["a"], "an unknown turn changed one");
}

/// Rooms mode: the ids reach the named session's own stream and snapshot, and no other.
#[test]
fn a_rebuild_is_attributed_to_its_own_session_in_rooms_mode() {
    let h = Harness::ready(|_| {});
    h.bridge.enable_rooms(2);
    let session_deltas: Arc<Mutex<Vec<(String, ChatDelta)>>> = Arc::default();
    let seen = session_deltas.clone();
    h.bridge
        .subscribe_chat_sessions(Box::new(move |id: &str, delta: &ChatDelta| {
            seen.lock().unwrap().push((id.to_owned(), delta.clone()));
        }));
    let (a, b) = (h.idle(Authoring), h.idle(Authoring));
    let last_turn = |id: &str| h.bridge.chat_snapshot_of(id).unwrap().turns.last().cloned();
    let turn_id = last_turn(&a.id).expect("a's turn").id;
    h.bridge
        .set_rebuilding(Some((&a.id, &turn_id)), vec!["a".to_owned()]);
    assert_eq!(last_turn(&a.id).unwrap().summaries_rebuilding, ["a"]);
    assert!(last_turn(&b.id).unwrap().summaries_rebuilding.is_empty());
    let named: Vec<String> = session_deltas
        .lock()
        .unwrap()
        .iter()
        .filter_map(|(id, delta)| match delta {
            ChatDelta::TurnUpdated {
                summaries_rebuilding,
                ..
            } if !summaries_rebuilding.is_empty() => Some(id.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(named, std::slice::from_ref(&a.id));
    h.bridge.set_rebuilding(None, vec!["b".to_owned()]);
    assert_eq!(last_turn(&a.id).unwrap().summaries_rebuilding, ["a"]);
    assert!(last_turn(&b.id).unwrap().summaries_rebuilding.is_empty());
}
