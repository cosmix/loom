use super::super::{
    compose::{conversation_block, RoomLine},
    records::*,
    test_host::until,
};
use super::{
    harness::{context, project_with_alpha, Fixture, Tab},
    post, room,
    sessions::interrupted_session,
};
use crate::plan_server::{hosted::identity::PersonId, records::people::upsert_person};
use crate::plan_session::input::MAX_DELIVERED_BYTES;
use crate::planning::guidance::{opening_message, AuthoringStart};
use serde_json::json;
use std::path::Path;

#[path = "relaunch_offers.rs"]
mod relaunch_offers;

fn editor(f: &Fixture, name: &str) -> Tab {
    f.role(name, "editor");
    Tab::new(&f.ctx, name)
}

#[test]
#[serial_test::serial]
fn test_delivery_returns_renamed_head_and_sends_next() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    let ada = editor(&f, "ada");
    let session = f.working(&ada, "room");
    let text = "a".repeat(MAX_DELIVERED_BYTES - 250);
    ada.send(&f.ctx, post(Some("room"), "large", &text, true));
    let accepted = ada.frame(|v| v["room"] == "accepted" && v["client_id"] == "large");
    let mut renamed = ada.conn.person.as_deref().unwrap().clone();
    renamed.display_name = "界".repeat(120);
    upsert_person(&f.store, &renamed, chrono::Utc::now()).unwrap();
    ada.send(&f.ctx, post(Some("room"), "later", "still deliver", true));
    f.event(&session, "Stop", json!({}));
    until(|| {
        f.host
            .0
            .lock()
            .unwrap()
            .iter()
            .any(|s| s.contains("still deliver"))
    });
    let returned = f
        .store
        .write(|tx| take_returned(tx, "room", &renamed.id))
        .unwrap();
    assert_eq!(returned.len(), 1);
    assert_eq!(returned[0].message, accepted["id"]);
    assert_eq!(returned[0].text, format!("@claude {text}"));
}

#[test]
#[serial_test::serial]
fn test_post_rejects_oversize_offer_opening_before_storage() {
    let f = offer_fixture(project_with_alpha());
    let ada = editor(&f, "ada");
    let overhead = conversation_block(
        &[],
        &RoomLine {
            from: "ada".into(),
            text: String::new(),
            to_claude: true,
        },
        MAX_DELIVERED_BYTES,
    );
    let budget = MAX_DELIVERED_BYTES - offer_prefix(&f.ctx, "knowledge").len() - 2 - overhead.len();
    let mut cmd = post(None, "new", &"x".repeat(budget + 1), true);
    cmd["offer"] = json!("knowledge");
    assert_eq!(
        ada.refused(&f.ctx, cmd.clone()),
        "This message is too long for Claude."
    );
    assert!(f.store.read(|db| chats_of(db, "alpha")).unwrap().is_empty());

    cmd["text"] = json!("x".repeat(budget));
    ada.send(&f.ctx, cmd);
    let chat = f.store.read(|db| chats_of(db, "alpha")).unwrap().remove(0);
    f.event(
        &chat.session.unwrap(),
        "SessionStart",
        json!({"source":"startup"}),
    );
    until(|| !f.host.0.lock().unwrap().is_empty());
    assert_eq!(f.host.0.lock().unwrap()[0].len(), MAX_DELIVERED_BYTES);
}

fn offer_fixture(tmp: tempfile::TempDir) -> Fixture {
    Fixture::install_config(tmp, None, |ctx| crate::plan_server::guidance::provider(ctx))
}

fn offer_prefix(ctx: &crate::plan_server::context::PlanContext, id: &str) -> String {
    let project = ctx.project();
    let start = AuthoringStart::from_offer_id(id, &project, Some("alpha")).unwrap();
    opening_message(&start, &project, Some("alpha")).unwrap()
}

fn recovered_offer(root: &Path) -> String {
    interrupted_session(root);
    let ctx = context(root, true);
    let items = json!([{"type":"text","id":"reply","markdown":"recorded answer"}]);
    ctx.hosted()
        .unwrap()
        .records
        .write(|tx| -> rusqlite::Result<()> {
            tx.execute("UPDATE chats SET offer=?1", ["knowledge"])?;
            tx.execute("UPDATE chat_turns SET items_json=?1", [items.to_string()])?;
            tx.execute(
                "UPDATE chat_messages SET text=?1 WHERE turn IS NOT NULL",
                ["x".repeat(MAX_DELIVERED_BYTES - 350)],
            )?;
            Ok(())
        })
        .unwrap();
    offer_prefix(&ctx, "knowledge")
}

fn resume(f: &Fixture) -> String {
    resume_with(f, post(Some("room"), "wake", "new request", true))
}

fn resume_with(f: &Fixture, wake: serde_json::Value) -> String {
    let ada = editor(f, "ada");
    ada.send(&f.ctx, wake);
    let session = f
        .store
        .read(|db| chat(db, "room"))
        .unwrap()
        .unwrap()
        .session
        .unwrap();
    f.event(&session, "SessionStart", json!({"source":"startup"}));
    until(|| !f.host.0.lock().unwrap().is_empty());
    f.host.0.lock().unwrap()[0].clone()
}

#[test]
#[serial_test::serial]
fn test_relaunch_reserves_offer_and_restores_final_reply() {
    let tmp = project_with_alpha();
    let prefix = recovered_offer(tmp.path());
    let f = offer_fixture(tmp);
    let opening = resume(&f);
    let typed = opening.strip_prefix(&format!("{prefix}\n\n")).unwrap();
    assert!(typed.contains("continues after a planner restart"));
    assert!(typed.contains("recorded answer"));
    assert!(typed.contains("keep me"));
    assert!(typed.contains(r#"{"omitted":1}"#));
    assert!(!typed.contains("new request"));
    assert!(opening.len() <= MAX_DELIVERED_BYTES);
}

#[test]
#[serial_test::serial]
fn test_relaunch_includes_final_reply_from_background_turn() {
    let tmp = project_with_alpha();
    interrupted_session(tmp.path());
    let ctx = context(tmp.path(), true);
    let items = json!([{"type":"text","id":"reply","markdown":"background result"}]);
    ctx.hosted()
        .unwrap()
        .records
        .write(|tx| {
            insert_turn(
                tx,
                &NewTurn {
                    id: "background".into(),
                    chat: "room".into(),
                    feature: "alpha".into(),
                    asker: PersonId("ada".into()),
                    message: String::new(),
                    started_at: "earlier".into(),
                    outcome: TurnOutcome::Finished,
                    items_json: items.to_string(),
                    turn_key: Some("lost/background".into()),
                },
            )
        })
        .unwrap();
    drop(ctx);
    let f = Fixture::install(tmp);
    assert!(resume(&f).contains("background result"));
}

#[test]
#[serial_test::serial]
fn test_remove_keeps_recovered_room_dormant() {
    for command in ["withdraw", "reclaim"] {
        let tmp = project_with_alpha();
        interrupted_session(tmp.path());
        let ctx = context(tmp.path(), true);
        let last = ctx
            .hosted()
            .unwrap()
            .records
            .write(|tx| {
                insert_message(
                    tx,
                    &NewMessage {
                        chat: "room".into(),
                        feature: "alpha".into(),
                        author: PersonId("bo".into()),
                        client_id: "last".into(),
                        text: "remove me".into(),
                        attachments_json: "[]".into(),
                        mentions_json: "[]".into(),
                        note: None,
                        at: "later".into(),
                        to_claude: true,
                        state: MessageState::Queued,
                    },
                )
            })
            .unwrap();
        drop(ctx);
        let f = Fixture::install(tmp);
        let bo = editor(&f, "bo");
        let field = if command == "reclaim" {
            "message"
        } else {
            "queue_id"
        };
        bo.send(
            &f.ctx,
            json!({"command":command,"chat":"room",field:last.id}),
        );
        let rows = f.store.read(|db| queued(db, "room")).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].state, MessageState::Queued);
        assert!(f.bridge.sessions().is_empty());
    }
}

#[test]
#[serial_test::serial]
fn test_relaunch_when_offer_artifact_exists() {
    for (offer, artifact) in [
        ("write-section:01", "doc/product/alpha/section_01.md"),
        ("write-plan:demo", "doc/plans/alpha/PLAN-demo.md"),
    ] {
        let tmp = project_with_alpha();
        interrupted_session(tmp.path());
        let artifact = tmp.path().join(artifact);
        std::fs::create_dir_all(artifact.parent().unwrap()).unwrap();
        std::fs::write(artifact, "# Done\n").unwrap();
        let ctx = context(tmp.path(), true);
        ctx.hosted()
            .unwrap()
            .records
            .write(|tx| tx.execute("UPDATE chats SET offer=?1 WHERE id='room'", [offer]))
            .unwrap();
        drop(ctx);
        let f = offer_fixture(tmp);
        let opening = resume(&f);
        assert!(opening.contains("continues after a planner restart"));
        assert!(opening.contains("keep me"));
        let row = f.store.read(|db| chat(db, "room")).unwrap().unwrap();
        assert_eq!(row.offer.as_deref(), Some(offer));
    }
}

#[test]
#[serial_test::serial]
fn test_relaunch_after_first_opening_stopped() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    let ada = editor(&f, "ada");
    f.bridge.enable_rooms(1);
    room(&f.ctx, "alpha", "running");
    let running = f.working(&ada, "running");
    ada.open(&f.ctx, "room");
    ada.send(
        &f.ctx,
        post(Some("room"), "first", "stop this opening", true),
    );
    let waiting = f.store.read(|db| chat(db, "room")).unwrap().unwrap();
    let waiting = waiting.session.unwrap();
    f.event(&waiting, "SessionStart", json!({"source":"startup"}));
    until(|| f.bridge.turn_slots().waiting.contains(&waiting));
    ada.send(
        &f.ctx,
        json!({"command":"interrupt","chat":"room","client_id":"stop"}),
    );
    let reply = ada.frame(|v| v["frame"] == "result" && v["client_id"] == "stop");
    assert_eq!(reply["ok"], true, "{reply}");
    let stopped = f.store.read(|db| chat(db, "room")).unwrap().unwrap();
    assert!(stopped.session.is_none());
    f.event(&running, "Stop", json!({}));
    until(|| f.bridge.turn_slots().running.is_empty());
    f.host.0.lock().unwrap().clear();
    let opening = resume(&f);
    assert!(opening.contains("new request"));
    assert!(!opening.contains("continues after a planner restart"));
}

#[test]
#[serial_test::serial]
fn test_relaunch_when_restart_lost_session_before_first_turn() {
    let tmp = project_with_alpha();
    let ctx = context(tmp.path(), true);
    room(&ctx, "alpha", "room");
    let store = &ctx.hosted().unwrap().records;
    store
        .write(|tx| set_chat_session(tx, "room", Some("lost")))
        .unwrap();
    // A second restart before anyone addresses Claude must preserve that history.
    store
        .write(|tx| super::super::restart::recover(tx, "earlier"))
        .unwrap();
    drop(ctx);
    let f = Fixture::install(tmp);
    assert!(resume(&f).contains("continues after a planner restart"));
}

/// `command` with a chip naming `F-1` of alpha's ledger.
fn with_findings_chip(mut command: serde_json::Value) -> serde_json::Value {
    command["attachments"] = json!([{
        "kind": "findings", "feature": "alpha", "ids": ["F-1"], "group": null, "label": "F-1"
    }]);
    command
}

/// An interrupted room whose history all but fills a paste, in a feature with one finding.
fn full_room_with_a_finding() -> tempfile::TempDir {
    let tmp = project_with_alpha();
    let ledger = tmp.path().join("doc/plans/alpha/findings.md");
    std::fs::create_dir_all(ledger.parent().unwrap()).unwrap();
    std::fs::write(ledger, "## F-1 One\n\nStatus: open\n\nOne thing.\n").unwrap();
    interrupted_session(tmp.path());
    context(tmp.path(), true)
        .hosted()
        .unwrap()
        .records
        .write(|tx| {
            // The queued message goes, so the one that wakes the room is the head.
            tx.execute(
                "UPDATE chat_messages SET state='withdrawn' WHERE turn IS NULL",
                [],
            )?;
            tx.execute(
                "UPDATE chat_messages SET text=?1 WHERE turn IS NOT NULL",
                ["x".repeat(MAX_DELIVERED_BYTES - 700)],
            )
        })
        .unwrap();
    tmp
}

#[test]
#[serial_test::serial]
fn test_relaunch_with_a_findings_chip_reserves_the_findings_opening() {
    let f = offer_fixture(full_room_with_a_finding());
    let ada = editor(&f, "ada");
    let too_long = "y".repeat(MAX_DELIVERED_BYTES - 700);
    let large = with_findings_chip(post(Some("room"), "large", &too_long, true));
    assert_eq!(
        ada.refused(&f.ctx, large),
        "This message is too long for Claude."
    );

    let wake = with_findings_chip(post(Some("room"), "wake", "fix it", true));
    let opening = resume_with(&f, wake);

    assert!(opening.contains("loom-plan:findings"), "{opening:.600}");
    assert!(opening.contains(r#"{"omitted":1}"#));
    assert!(opening.len() <= MAX_DELIVERED_BYTES, "{}", opening.len());
}

/// The chip decides the chat, so an offer that would be refused beside it is dropped.
#[test]
#[serial_test::serial]
fn test_a_findings_chip_starts_a_room_whatever_offer_came_with_it() {
    let tmp = project_with_alpha();
    let ledger = tmp.path().join("doc/plans/alpha/findings.md");
    std::fs::create_dir_all(ledger.parent().unwrap()).unwrap();
    std::fs::write(ledger, "## F-1 One\n\nStatus: open\n\nOne thing.\n").unwrap();
    let f = offer_fixture(tmp);
    let ada = editor(&f, "ada");
    let mut first = with_findings_chip(post(None, "first", "fix it", true));
    first["offer"] = json!("no-such-offer");

    ada.send(&f.ctx, first);

    let reply = ada.frame(|v| v["room"] == "accepted" || v["frame"] == "result");
    assert_eq!(reply["room"], "accepted", "{reply}");
    let rooms = f.store.read(|db| chats_of(db, "alpha")).unwrap();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0].offer, None);
}
