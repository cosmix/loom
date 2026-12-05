//! Contract: a hosted chat frame is scoped by its own session or chat row, never by the chat
//! that published last.

use serde_json::{json, Value};

use super::scope::chat_scope;
use super::tests::{named_tab, ok_result, wait_for, wait_until, Fixture};
use crate::plan_server::collab::rooms::records::{insert_chat, NewChat};
use crate::plan_server::hosted::access::FrameScope;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::Records;
use crate::plan_server::wire::chat::{ChatCommand, ChatFrame, MessageView, RoomFrame};
use crate::plan_session::bridge::{EndCause, EndMode, StartRequest};
use crate::plan_session::kind::SessionKind;
use crate::plan_session::model::{ChatDelta, ChatSnapshot};

const FEATURE: &str = "alpha";
const CHAT: &str = "c1";

/// A room session of `alpha` started through the bridge, as the room server starts one.
fn start_room_session(f: &Fixture) -> String {
    let guide = f.ctx.services().chat_state().guidance.get().unwrap();
    let ctx = f.ctx.clone();
    let request = StartRequest {
        kind: SessionKind::Authoring,
        guidance: Box::new(move |dir| {
            guide.authoring(&ctx, dir, None, Some("hello"), Some(FEATURE))
        }),
        opening_origin: None,
        offer: None,
        feature: Some(FEATURE.to_owned()),
        plan: None,
        extra_env: Vec::new(),
    };
    f.bridge.start_session(request).unwrap()
}

/// Bo's small kickoff: no feature and no plan. Returns its session id.
fn start_kickoff(f: &Fixture, room_session: &str) -> String {
    let bo = named_tab(f, "bo");
    let start = ChatCommand::Start {
        client_id: Some("c1".into()),
        offer: Some("kickoff-small".into()),
        feature: None,
        plan: None,
        text: None,
        attachments: Vec::new(),
    };
    assert_eq!(f.command(&bo, start), ok_result(), "the kickoff start");
    wait_for("the kickoff session", || {
        let mut ids = f.bridge.sessions().into_iter().map(|(id, ..)| id);
        ids.find(|id| id != room_session)
    })
}

fn insert_room(f: &Fixture) {
    let records = Records::of(&f.ctx).expect("hosted records");
    let chat = NewChat {
        id: CHAT.into(),
        feature: FEATURE.into(),
        plan: None,
        name: "Planning".into(),
        offer: None,
        started_by: PersonId("ada".into()),
        started_at: "2026-12-05T10:00:00Z".into(),
        start_client_id: Some("k1".into()),
    };
    records.write(|tx| insert_chat(tx, &chat)).unwrap();
}

fn message_view() -> MessageView {
    let author = json!({"id": "ada", "display_name": "Ada"});
    serde_json::from_value(json!({
        "id": "m1", "chat": CHAT, "seq": 1, "author": author, "text": "hello",
        "attachments": [], "to_claude": false, "note": null, "state": "posted",
        "turn": null, "at": "2026-12-05T10:00:00Z",
    }))
    .unwrap()
}

/// A snapshot whose own session id is neither of the two running sessions.
fn fixture_snapshot() -> ChatSnapshot {
    let json = include_str!("../../../../web/src/plan/api/fixtures/chat-snapshot.json");
    serde_json::from_str(json).unwrap()
}

fn item_delta() -> ChatDelta {
    ChatDelta::ItemRemoved {
        turn_id: "t1".into(),
        id: "i1".into(),
    }
}

fn has_key(frame: &ChatFrame, key: &str) -> bool {
    let value: Value = serde_json::to_value(frame).unwrap();
    value.get(key).is_some()
}

/// A room frame is scoped by its chat row's feature, whatever published last.
fn assert_room_frames_take_their_chat_feature(f: &Fixture) {
    let alpha = FrameScope::Feature(FEATURE.into());
    let scope = |frame: ChatFrame| chat_scope(&f.ctx, &frame);
    let turn = RoomFrame::Turn {
        chat: CHAT.into(),
        delta: item_delta(),
    };
    assert_eq!(
        scope(ChatFrame::Room(turn)),
        alpha,
        "a room turn takes its chat's feature"
    );
    let message = ChatFrame::Room(RoomFrame::Message(message_view()));
    assert_eq!(
        scope(message),
        alpha,
        "a room message takes its chat's feature"
    );
}

/// Solo frames keep their wire shape: neither names a session.
fn assert_solo_frames_name_no_session() {
    let solo = [
        ChatFrame::Delta(item_delta()),
        ChatFrame::Snapshot(fixture_snapshot()),
    ];
    for frame in &solo {
        assert!(
            !has_key(frame, "session_id"),
            "a solo frame gained session_id: {frame:?}"
        );
    }
}

#[test]
fn a_chat_frame_is_scoped_by_its_own_session() {
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::with_mode(false, true);
    f.bridge.enable_rooms(2);
    insert_room(&f);
    let s1 = start_room_session(&f);
    let s2 = start_kickoff(&f, &s1);
    let bo = FrameScope::Person(PersonId("bo".into()));
    let scope = |frame: ChatFrame| chat_scope(&f.ctx, &frame);

    // S2's delta follows S1's session view; the running chat at send time is not S2's.
    let kickoff = ChatFrame::Session {
        session_id: s2.clone(),
        delta: item_delta(),
    };
    assert!(
        has_key(&kickoff, "session_id"),
        "a session frame names its session"
    );
    assert_eq!(
        scope(kickoff),
        bo,
        "a kickoff delta reaches only its starter"
    );
    assert_room_frames_take_their_chat_feature(&f);

    f.bridge
        .end(&s2, EndMode::Teardown, EndCause::Caller)
        .unwrap();
    wait_until("the kickoff to end", || !f.ended(&s2).is_empty());
    let snapshot = ChatFrame::SessionSnapshot {
        session_id: s2,
        snapshot: Box::new(fixture_snapshot()),
    };
    assert_eq!(scope(snapshot), bo, "an ended session keeps its scope");

    assert_solo_frames_name_no_session();
}
