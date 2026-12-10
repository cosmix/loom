use serde_json::{json, Value};

use super::super::{
    records,
    test_host::{seed, until},
};
use super::{
    harness::{Fixture, Tab, HOLDS},
    post, room,
};
use crate::plan_server::hosted::identity::PersonId;

const ROLE: &str = "Your role in this feature does not allow this.";

fn removal(id: &str) -> [Value; 2] {
    [
        json!({"command":"withdraw","chat":"room","queue_id":id}),
        json!({"command":"reclaim","chat":"room","message":id}),
    ]
}

fn check_viewer_and_commenter_refusals(f: &Fixture, pending_id: &str) {
    for who in ["viewer", "commenter"] {
        if who == "commenter" {
            f.role(who, "commenter");
        }
        let tab = Tab::new(&f.ctx, who);
        let snap = tab.open(&f.ctx, "room");
        assert_eq!(snap["messages"][0]["id"], pending_id);
        let restricted = [
            json!({"command":"end","chat":"room"}),
            json!({"command":"permission","chat":"room","request_id":"p","allow":true}),
            json!({"command":"allow_session_fetches","chat":"room","request_id":"p"}),
            post(None, "new", "start a chat", true),
        ];
        for cmd in restricted.into_iter().chain(removal(pending_id)) {
            assert_eq!(tab.refused(&f.ctx, cmd), ROLE);
        }
        if who == "viewer" {
            assert_eq!(
                tab.refused(&f.ctx, post(Some("room"), "msg", "hello", false)),
                ROLE
            );
        }
        // The role for threads is checked once, from the session, before the post is stored.
        let mut threads = post(Some("room"), "threads", "see this", false);
        threads["threads"] = json!([{"attachment":0,"thread":"t"}]);
        let refusal = tab.refused(&f.ctx, threads);
        if who == "commenter" {
            assert_eq!(refusal, "Only editors and owners can add threads to chat.");
        }
    }
}

#[test]
#[serial_test::serial]
fn test_room_commands_refuse_insufficient_roles_and_foreign_messages() {
    let f = Fixture::new();
    let pending = seed(&f.store, "busy-session", &PersonId("ada".into())).unwrap();
    check_viewer_and_commenter_refusals(&f, &pending.id);
    let editor = Tab::new(&f.ctx, "editor");
    f.role("editor", "editor");
    for cmd in removal(&pending.id) {
        assert_eq!(
            editor.refused(&f.ctx, cmd),
            "This is not one of your queued messages."
        );
    }
    let joined = Tab::new(&f.ctx, "editor");
    joined.open(&f.ctx, "room");
    assert_eq!(
        editor.refused(&f.ctx, json!({"command":"interrupt","chat":"room"})),
        "Open the room first."
    );
    let rows = f.store.read(|db| records::messages(db, "room")).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].state, records::MessageState::Queued);
    assert_eq!(
        f.store
            .read(|db| records::chats_of(db, "alpha"))
            .unwrap()
            .len(),
        1
    );
}

#[test]
#[serial_test::serial]
fn test_post_after_demotion_stays_in_room_and_addresses_people() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    let ada = Tab::new(&f.ctx, "ada");
    f.role("ada", "editor");
    ada.open(&f.ctx, "room");
    f.role("ada", "commenter");
    ada.send(&f.ctx, post(Some("room"), "client", "please review", true));
    let frame = ada.frame(|f| f["room"] == "message");
    assert_eq!(frame["state"], "posted");
    assert_eq!(frame["to_claude"], false);
    assert_eq!(frame["note"], "Only editors and owners can address Claude.");
    let rows = f.store.read(|db| records::messages(db, "room")).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].state, records::MessageState::Posted);
    assert!(!rows[0].to_claude);
    assert_eq!(rows[0].note.as_deref(), frame["note"].as_str());
    assert!(f.bridge.sessions().is_empty());
}

/// A solo planner takes posts; the one it refuses is a browser that does not hold authoring.
#[test]
#[serial_test::serial]
fn test_post_refused_in_solo_mode() {
    let solo = Fixture::solo();
    let holder = Tab::solo(&solo.ctx);
    holder.accepted(&solo.ctx, post(None, "c1", "hello", false));
    let session = solo.session_of(&solo.chats()[0].id);

    let reader = Tab::solo(&solo.ctx);
    let refusal = reader.refused(&solo.ctx, post(None, "r1", "me too", false));
    assert!(refusal.starts_with(HOLDS), "{refusal}");
    assert_eq!(solo.chats().len(), 1);
    assert_eq!(solo.session_ids(), [session]);
}

fn prompt(f: &Fixture, session: &str) -> String {
    let id = uuid::Uuid::new_v4().to_string();
    f.event(
        session,
        "PermissionRequest",
        json!({"request_id":id, "tool_name":"WebFetch",
        "tool_input":{"url":"https://example.invalid/page", "prompt":"summarize"}}),
    );
    until(|| {
        f.store
            .read(records::open_prompts)
            .unwrap()
            .iter()
            .any(|r| r.id == id)
    });
    id
}

fn permission(id: &str) -> Value {
    json!({"command":"permission","chat":"room","request_id":id,"allow":false,"client_id":"answer"})
}

fn allow_session(id: &str) -> Value {
    json!({"command":"allow_session_fetches","chat":"room","request_id":id,"client_id":"allow"})
}

#[test]
#[serial_test::serial]
fn test_prompt_answers_require_asker_or_present_delegate_and_only_one_wins() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    for (who, role) in [("ada", "editor"), ("bo", "owner"), ("cy", "editor")] {
        f.role(who, role);
    }
    let (ada, bo, cy) = (
        Tab::new(&f.ctx, "ada"),
        Tab::new(&f.ctx, "bo"),
        Tab::new(&f.ctx, "cy"),
    );
    ada.open(&f.ctx, "room");
    bo.open(&f.ctx, "room");
    let session = f.working(&ada, "room");
    let id = prompt(&f, &session);
    let other_tab = Tab::new(&f.ctx, "ada");
    assert_eq!(
        other_tab.refused(&f.ctx, permission(&id)),
        "You cannot answer this prompt."
    );
    for command in [allow_session(&id), permission(&id)] {
        assert_eq!(
            bo.refused(&f.ctx, command),
            "You cannot answer this prompt."
        );
    }
    ada.send(&f.ctx, permission(&id));
    assert_eq!(ada.frame(|v| v["frame"] == "result")["ok"], true);
    let id = prompt(&f, &session);
    f.ctx.hub().unregister(ada.conn.id);
    let disconnected = std::time::Instant::now();
    super::super::room::tick(&f.ctx, disconnected);
    assert_eq!(
        bo.refused(&f.ctx, permission(&id)),
        "You cannot answer this prompt."
    );
    super::super::room::tick(&f.ctx, disconnected + std::time::Duration::from_secs(31));
    assert_eq!(
        cy.refused(&f.ctx, allow_session(&id)),
        "You cannot answer this prompt."
    );
    cy.open(&f.ctx, "room");
    race_answers(&f, &id, bo, cy);
}

fn race_answers(f: &Fixture, id: &str, owner: Tab, editor: Tab) {
    let ready = std::sync::Barrier::new(2);
    let results = std::thread::scope(|s| {
        let ctx = &f.ctx;
        let allow = allow_session(id);
        let together = &ready;
        let worker = s.spawn(move || {
            together.wait();
            editor.send(ctx, allow);
            editor.frame(|v| v["frame"] == "result")
        });
        ready.wait();
        owner.send(ctx, permission(id));
        [
            owner.frame(|v| v["frame"] == "result"),
            worker.join().unwrap(),
        ]
    });
    let row: (String, String) = f
        .store
        .read(|db| {
            db.query_row(
                "SELECT answer, answered_by FROM chat_prompts WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
        .unwrap();
    let winner = results
        .iter()
        .position(|v| v["ok"] == true)
        .expect("one winner");
    assert_eq!(results[1 - winner]["ok"], false);
    assert_eq!(results[1 - winner]["error"], "already answered");
    let expected = [("denied", "bo"), ("allowed", "cy")][winner];
    assert_eq!((row.0.as_str(), row.1.as_str()), expected);
}

#[test]
#[serial_test::serial]
fn test_room_delivery_prompt_answerable_in_background_turn() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    let ada = Tab::new(&f.ctx, "ada");
    f.role("ada", "editor");
    ada.open(&f.ctx, "room");
    let bo = Tab::new(&f.ctx, "bo");
    f.role("bo", "editor");
    bo.open(&f.ctx, "room");
    let session = f.working(&bo, "room");
    f.event(&session, "Stop", json!({}));
    until(|| f.store.read(records::running_turns).unwrap().is_empty());
    f.event(
        &session,
        "UserPromptSubmit",
        json!({"prompt":"<task-notification>done</task-notification>"}),
    );
    let id = prompt(&f, &session);
    assert_eq!(
        bo.refused(&f.ctx, permission(&id)),
        "You cannot answer this prompt."
    );
    let mut answer = permission(&id);
    answer["note"] = json!("safe\u{1b}note");
    ada.send(&f.ctx, answer);
    let reply = ada.frame(|v| v["frame"] == "result" && v["client_id"] == "answer");
    assert_eq!(reply["ok"], true);
    let note: String = f
        .store
        .read(|db| {
            db.query_row("SELECT note FROM chat_prompts WHERE id=?1", [&id], |r| {
                r.get(0)
            })
        })
        .unwrap();
    assert_eq!(note, "safenote");
    f.event(&session, "Stop", json!({}));
    until(|| f.store.read(records::running_turns).unwrap().is_empty());
    let turns = f.store.read(|db| records::turns(db, "room")).unwrap();
    assert_eq!(turns.len(), 2);
    let background = &turns[1];
    assert_eq!(background.asker.0, "ada");
    assert!(background.message.is_empty());
    assert_eq!(background.outcome, records::TurnOutcome::Finished);
    let items: Vec<Value> = serde_json::from_str(&background.items_json).unwrap();
    assert!(items
        .iter()
        .any(|i| i["request_id"] == id && i["status"] == "denied"));
}
