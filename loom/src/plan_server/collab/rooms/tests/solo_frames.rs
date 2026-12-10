//! Who hears a solo room: every tab reads, and returned text is the holder's.

use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::{
    super::room::{in_room, tick},
    harness::{Fixture, Tab},
    post,
};
use crate::plan_session::bridge::{EndCause, EndMode};

/// Past the 30 seconds a dropped tab keeps its place in a room.
const PAST_LEAVE: Duration = Duration::from_secs(31);

fn two_ticks(f: &Fixture) {
    let now = Instant::now();
    tick(&f.ctx, now);
    tick(&f.ctx, now + PAST_LEAVE);
}

#[test]
#[serial_test::serial]
fn a_solo_tab_stays_in_its_room_past_the_leave_window() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, _) = f.started_chat(&a, "c1", "hello");
    let gone = Tab::solo(&f.ctx);
    gone.open(&f.ctx, &id);
    f.ctx.hub().unregister(gone.conn.id);
    two_ticks(&f);
    assert!(in_room(&f.ctx, a.conn.id, &id));
    assert!(!in_room(&f.ctx, gone.conn.id, &id));
}

#[test]
#[serial_test::serial]
fn a_solo_reader_hears_the_holder_without_reopening() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&a, "c1", "hello");
    let b = Tab::solo(&f.ctx);
    b.open(&f.ctx, &id);
    two_ticks(&f);

    a.accepted(&f.ctx, post(Some(&id), "c2", "next words", false));
    b.frame(|v| v["room"] == "message" && v["text"] == "next words");
    b.frame(|v| v["room"] == "list" && v["feature"] == "alpha");
    f.bridge
        .end(&session, EndMode::Teardown, EndCause::Caller)
        .unwrap();
    b.frame(|v| v["room"] == "ended" && v["chat"] == id.as_str());
}

#[test]
#[serial_test::serial]
fn a_solo_list_reaches_every_tab() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let b = Tab::solo(&f.ctx);
    let id = a.accepted(&f.ctx, post(None, "c1", "hello", false));
    let list = b.frame(|v| v["room"] == "list" && v["chats"][0]["id"] == id.as_str());
    assert_eq!(list["feature"], "alpha");
}

fn returns(frame: &Value) -> bool {
    frame["room"] == "returned" || frame["frame"] == "queue_returned"
}

#[test]
#[serial_test::serial]
fn returned_input_reaches_the_holder_only() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, _) = f.started_chat(&a, "c1", "first words");
    let b = Tab::solo(&f.ctx);
    b.open(&f.ctx, &id);
    a.accepted(&f.ctx, post(Some(&id), "c2", "later words", false));

    a.send(
        &f.ctx,
        json!({"command":"interrupt","chat":id,"client_id":"stop"}),
    );
    let returned = a.frame(returns);
    assert_eq!(returned["texts"][0]["text"], "later words", "{returned}");
    assert_eq!(a.result("stop")["ok"], true);
    assert!(!b.queued().iter().any(returns));

    let late = Tab::solo(&f.ctx);
    let snapshot = late.open(&f.ctx, &id);
    let taken = snapshot["returned"].as_array();
    assert!(taken.is_none_or(Vec::is_empty), "{snapshot}");
}
