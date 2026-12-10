//! Solo chats across an absent holder, a restart and a stop (D7).

use std::path::Path;

use serde_json::{json, Value};

use super::{
    super::{
        local::LOCAL_AUTHOR,
        records::{self, ChatState, MessageState},
        test_host::{seed, until},
    },
    harness::{context, project_with_alpha, Fixture, Tab},
    post,
};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_session::bridge::{
    host::socket_name,
    registry::{write_record, SessionRecord, SCHEMA},
    EndCause, EndMode,
};
use crate::plan_session::kind::{SessionDir, SessionKind};

const ROOM_SESSION: &str = "11111111-1111-4111-8111-111111111111";
const LONE_SESSION: &str = "22222222-2222-4222-8222-222222222222";

#[test]
#[serial_test::serial]
fn a_chat_left_by_an_away_holder_continues_with_its_history() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&a, "c1", "remember the login page");
    f.bridge
        .end(&session, EndMode::Teardown, EndCause::GraceExpired)
        .unwrap();
    until(|| f.chat(&id).session.is_none());
    let left = f.chat(&id);
    assert_eq!(left.state, ChatState::Idle);
    assert_eq!(left.end_cause.as_deref(), Some("holder_away"));

    a.accepted(&f.ctx, post(Some(&id), "c2", "go on", false));
    let opening = f.pasted(&f.session_of(&id), "continues after a pause");
    assert!(opening.contains("remember the login page"), "{opening}");
}

/// Writes the session directory a dead planner left, with one accepted text never confirmed.
fn dead_session(sessions: &Path, id: &str, text: &str) {
    let path = sessions.join(id);
    std::fs::create_dir_all(&path).unwrap();
    let record = SessionRecord {
        schema: SCHEMA,
        id: id.into(),
        kind: SessionKind::Authoring,
        socket: socket_name(id),
        tmux_session: "claude".into(),
        pid: None,
        start_time: None,
        transcript_path: None,
        started_at: chrono::Utc::now().to_rfc3339(),
        feature: None,
        plan: None,
        children: Vec::new(),
    };
    write_record(&SessionDir::new(path.clone()), &record).unwrap();
    let pending = json!({ "texts": [text] }).to_string();
    std::fs::write(path.join("pending.json"), pending).unwrap();
}

/// A room whose accepted message waits for Claude, and a session that is no room, both dead.
fn left_by_a_dead_planner(root: &Path) {
    let ctx = context(root, false);
    ctx.open_solo_records().unwrap();
    let store = ctx.chat_records().unwrap();
    let row = seed(&store, ROOM_SESSION, &PersonId(LOCAL_AUTHOR.into())).unwrap();
    store
        .write(|tx| records::set_message_state(tx, "room", &row.id, MessageState::WaitingForClaude))
        .unwrap();
    dead_session(&ctx.runtime().sessions, ROOM_SESSION, "pending");
    dead_session(&ctx.runtime().sessions, LONE_SESSION, "lone words");
}

#[test]
#[serial_test::serial]
fn recovered_room_input_is_not_returned_twice() {
    let tmp = project_with_alpha();
    left_by_a_dead_planner(tmp.path());
    let f = Fixture::solo_in(tmp);
    let a = Tab::solo(&f.ctx);

    let returned = queue_returned(&f, &a);
    let texts: Vec<&Value> = returned
        .iter()
        .flat_map(|frame| frame["texts"].as_array().unwrap())
        .collect();
    assert_eq!(texts, [&json!("lone words")]);
    let rows = f.messages("room");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].state, MessageState::Queued);
    assert!(!f.ctx.runtime().sessions.join(ROOM_SESSION).exists());
}

/// What a tab opening now is handed back, from its opening frames and its queue.
fn queue_returned(f: &Fixture, tab: &Tab) -> Vec<Value> {
    let opening = f.ctx.hub().open_frames(&tab.conn);
    let parsed = opening
        .iter()
        .map(|text| serde_json::from_str::<Value>(text).unwrap());
    let frames = parsed.chain(tab.queued());
    frames.filter(|v| v["frame"] == "queue_returned").collect()
}

#[test]
#[serial_test::serial]
fn a_solo_stop_commits_the_closing_turn() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&a, "c1", "hello");
    f.event(&session, "Stop", json!({}));
    until(|| f.turns(&id)[0].outcome == records::TurnOutcome::Finished);
    let pastes = f.host.0.lock().unwrap().len();

    let stopping = f.ctx.shutdown().begin(|_| {});
    until(|| f.host.0.lock().unwrap().len() > pastes);
    let closing = f.host.0.lock().unwrap().last().unwrap().clone();
    f.event(&session, "UserPromptSubmit", json!({"prompt":closing}));
    f.event(&session, "Stop", json!({}));
    stopping.join().unwrap();

    assert_eq!(f.turns(&id).len(), 2, "the closing turn is stored");
}
