//! Solo twins of the hosted room tests: delivery, the queue, prompts, the end and a restart.

use serde_json::{json, Value};

use super::{
    super::{
        local::LOCAL_AUTHOR,
        records::{self, ChatState, MessageState, NewTurn, TurnOutcome},
        test_host::{seed, until},
    },
    harness::{context, project_with_alpha, Fixture, Tab, HOLDS},
    post,
};
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_session::model::SessionState;

#[test]
#[serial_test::serial]
fn a_solo_post_is_delivered_and_its_turn_reaches_the_tab() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&a, "c1", "hello there");
    a.frame(|v| v["room"] == "turn" && v["delta"]["session"]["id"] == session.as_str());
    f.event(&session, "Stop", json!({}));
    until(|| f.turns(&id)[0].outcome == TurnOutcome::Finished);
    // A fresh tab: this one may still hold a snapshot from before the turn ended.
    let snapshot = Tab::solo(&f.ctx).open(&f.ctx, &id);
    assert_eq!(snapshot["turns"][0]["asker"]["id"], LOCAL_AUTHOR);
    assert_eq!(snapshot["turns"][0]["outcome"], "finished");
    assert_eq!(snapshot["messages"][0]["text"], "hello there");
}

#[test]
#[serial_test::serial]
fn a_second_solo_chat_starts_while_the_first_works() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (_, first) = f.started_chat(&a, "c1", "first job");
    let (_, second) = f.started_chat(&a, "c2", "second job");
    assert_ne!(first, second);
    let working = f.bridge.sessions();
    assert!(working.iter().all(|(_, _, s)| *s == SessionState::Working));
    assert_eq!(working.len(), 2);
}

#[test]
#[serial_test::serial]
fn a_queued_solo_message_is_withdrawn_and_never_pasted() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&a, "c1", "first job");
    a.accepted(&f.ctx, post(Some(&id), "c2", "never mind", false));
    let queued = f.messages(&id)[1].clone();
    assert_eq!(queued.state, MessageState::Queued);

    a.send(
        &f.ctx,
        json!({"command":"withdraw","chat":id,"queue_id":queued.id,"client_id":"w"}),
    );
    assert_eq!(a.result("w")["ok"], true);
    assert_ne!(f.messages(&id)[1].state, MessageState::Queued);
    f.event(&session, "Stop", json!({}));
    until(|| f.turns(&id)[0].outcome == TurnOutcome::Finished);
    let pastes = f.host.0.lock().unwrap();
    assert!(!pastes.iter().any(|text| text.contains("never mind")));
}

fn prompt(f: &Fixture, session: &str) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    let request = json!({"request_id":id, "tool_name":"WebFetch",
        "tool_input":{"url":"https://example.invalid/page", "prompt":"summarize"}});
    f.event(session, "PermissionRequest", request);
    until(|| {
        let open = f.store.read(records::open_prompts).unwrap();
        open.iter().any(|r| r.id == id)
    });
    id
}

fn deny(chat: &str, request: &str) -> Value {
    json!({"command":"permission","chat":chat,"request_id":request,"allow":false,
        "client_id":"answer"})
}

#[test]
#[serial_test::serial]
fn a_solo_prompt_is_answered_by_the_holder_alone() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&a, "c1", "look it up");
    let reader = Tab::solo(&f.ctx);
    reader.open(&f.ctx, &id);
    let request = prompt(&f, &session);

    let refusal = reader.refused(&f.ctx, deny(&id, &request));
    assert!(refusal.starts_with(HOLDS), "{refusal}");
    a.send(&f.ctx, deny(&id, &request));
    assert_eq!(a.result("answer")["ok"], true);
}

#[test]
#[serial_test::serial]
fn a_solo_end_chat_runs_the_closing_write_and_ends() {
    let f = Fixture::solo();
    let a = Tab::solo(&f.ctx);
    let (id, session) = f.started_chat(&a, "c1", "hello");
    f.event(&session, "Stop", json!({}));
    until(|| f.turns(&id)[0].outcome == TurnOutcome::Finished);
    let pastes = f.host.0.lock().unwrap().len();

    a.send(&f.ctx, json!({"command":"end","chat":id,"client_id":"e"}));
    assert_eq!(a.result("e")["ok"], true);
    until(|| f.host.0.lock().unwrap().len() > pastes);
    let closing = f.host.0.lock().unwrap().last().unwrap().clone();
    f.event(&session, "UserPromptSubmit", json!({"prompt":closing}));
    f.event(&session, "Stop", json!({}));
    until(|| f.chat(&id).state == ChatState::Ended);
    assert_eq!(f.chat(&id).end_cause.as_deref(), Some("holder"));
}

/// A chat the last planner left working: its message delivered and its turn running.
fn left_working(root: &std::path::Path) {
    let ctx = context(root, false);
    ctx.open_solo_records().unwrap();
    let store = ctx.chat_records().unwrap();
    let head = seed(&store, "lost", &PersonId(LOCAL_AUTHOR.into())).unwrap();
    store
        .write(|tx| {
            records::set_chat_state(tx, "room", ChatState::Working)?;
            records::set_message_state(tx, "room", &head.id, MessageState::Delivered)?;
            let turn = NewTurn {
                id: "turn".into(),
                chat: head.chat.clone(),
                feature: head.feature.clone(),
                message: head.id.clone(),
                asker: head.author.clone(),
                started_at: head.at.clone(),
                turn_key: Some("lost/turn".into()),
                items_json: "[]".into(),
                outcome: TurnOutcome::Running,
            };
            records::insert_turn(tx, &turn)
        })
        .unwrap();
}

#[test]
#[serial_test::serial]
fn a_solo_restart_leaves_a_working_chat_dormant() {
    let tmp = project_with_alpha();
    left_working(tmp.path());
    let f = Fixture::solo_in(tmp);
    let room = f.chat("room");
    assert_eq!((room.state, room.session), (ChatState::Idle, None));
    assert_eq!(room.end_cause.as_deref(), Some("planner_restart"));
    assert_eq!(
        f.turns("room")[0].outcome,
        TurnOutcome::InterruptedByRestart
    );
}
