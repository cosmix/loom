use anyhow::Result;
use rusqlite::{params, Connection};
use uuid::{Uuid, Version};

use super::*;
use crate::plan_server::hosted::identity::PersonId;

const AT: &str = "2026-12-05T10:00:00Z";
const LATER: &str = "2026-12-05T10:01:00Z";

fn database() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch(SCHEMA.sql)?;
    Ok(conn)
}

fn person(id: &str) -> PersonId {
    PersonId(id.to_owned())
}

fn new_chat(id: &str) -> NewChat {
    NewChat {
        id: id.into(),
        feature: "alpha".into(),
        plan: Some("plan".into()),
        name: "Planning".into(),
        offer: Some("offer".into()),
        started_by: person("ada"),
        started_at: AT.into(),
        start_client_id: None,
    }
}

fn new_message(chat: &str, client_id: &str) -> NewMessage {
    NewMessage {
        chat: chat.into(),
        feature: "alpha".into(),
        author: person("ada"),
        client_id: client_id.into(),
        text: "hello".into(),
        attachments_json: "[1]".into(),
        to_claude: true,
        mentions_json: "[\"bea\"]".into(),
        note: Some("note".into()),
        state: MessageState::Queued,
        at: AT.into(),
    }
}

fn new_turn(id: &str) -> NewTurn {
    NewTurn {
        id: id.into(),
        chat: "room".into(),
        feature: "alpha".into(),
        asker: person("ada"),
        message: "message".into(),
        started_at: AT.into(),
        outcome: TurnOutcome::Running,
        items_json: "[]".into(),
        turn_key: Some("session/turn".into()),
    }
}

#[test]
fn test_insert_chat_repeated_start_key() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    let mut start = new_chat("room");
    start.start_client_id = Some("start".into());
    assert_eq!(insert_chat(&tx, &start)?, "room");
    let stored = chat(&tx, "room")?.unwrap();
    assert_eq!(stored.state, ChatState::Starting);
    assert_eq!(stored.started_by, start.started_by);
    assert_eq!(stored.plan, start.plan);
    assert_eq!(stored.offer, start.offer);
    assert_eq!(stored.start_client_id, start.start_client_id);
    start.id = "retry".into();
    start.name = "Changed name".into();
    assert_eq!(insert_chat(&tx, &start)?, "room");
    assert!(chat(&tx, "retry")?.is_none());
    assert_eq!(chat(&tx, "room")?, Some(stored));

    start.started_by = person("bea");
    assert_eq!(insert_chat(&tx, &start)?, "retry");
    assert_eq!(insert_chat(&tx, &new_chat("unkeyed-1"))?, "unkeyed-1");
    assert_eq!(insert_chat(&tx, &new_chat("unkeyed-2"))?, "unkeyed-2");
    start.id = "other-feature".into();
    start.feature = "beta".into();
    insert_chat(&tx, &start)?;
    tx.commit()?;
    assert_eq!(chats_of(&conn, "alpha")?.len(), 4);
    assert_eq!(chats_of(&conn, "beta")?.len(), 1);
    Ok(())
}

#[test]
fn test_end_chat_clears_session_and_records_cause() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    insert_chat(&tx, &new_chat("room"))?;
    let mut newer = new_chat("newer");
    newer.started_at = LATER.into();
    insert_chat(&tx, &newer)?;
    assert_eq!(chats_of(&tx, "alpha")?[0].id, "newer");
    set_chat_state(&tx, "newer", ChatState::Working)?;
    set_chat_session(&tx, "newer", Some("bridge"))?;
    let active = chat(&tx, "newer")?.unwrap();
    assert_eq!(active.state, ChatState::Working);
    assert_eq!(active.session.as_deref(), Some("bridge"));
    set_chat_session(&tx, "newer", None)?;
    assert!(chat(&tx, "newer")?.unwrap().session.is_none());
    set_chat_session(&tx, "newer", Some("bridge"))?;
    end_chat(&tx, "newer", Some(&person("bea")), LATER, "holder")?;
    tx.commit()?;
    let listed = chats_of(&conn, "alpha")?;
    assert_eq!(listed[0].id, "room");
    let ended = &listed[1];
    assert_eq!(ended.id, "newer");
    assert_eq!(ended.state, ChatState::Ended);
    assert_eq!(ended.session, None);
    assert_eq!(ended.ended_by, Some(person("bea")));
    assert_eq!(ended.ended_at.as_deref(), Some(LATER));
    assert_eq!(ended.end_cause.as_deref(), Some("holder"));
    Ok(())
}

#[test]
fn test_insert_message_sequences_per_chat_in_one_transaction() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    insert_chat(&tx, &new_chat("room"))?;
    insert_chat(&tx, &new_chat("other"))?;
    let message = new_message("room", "request");
    let first = insert_message(&tx, &message)?;
    let mut next = message.clone();
    next.author = person("bea");
    next.at = LATER.into();
    let second = insert_message(&tx, &next)?;
    let other = insert_message(&tx, &new_message("other", "request"))?;
    tx.commit()?;
    assert_eq!((first.seq, second.seq, other.seq), (1, 2, 1));
    assert_eq!(
        Uuid::parse_str(&first.id)?.get_version(),
        Some(Version::Random)
    );
    assert_eq!(first.chat, message.chat);
    assert_eq!(first.feature, message.feature);
    assert_eq!(first.author, message.author);
    assert_eq!(first.client_id, message.client_id);
    assert_eq!(first.text, message.text);
    assert_eq!(first.attachments_json, message.attachments_json);
    assert_eq!(first.to_claude, message.to_claude);
    assert_eq!(first.mentions_json, message.mentions_json);
    assert_eq!(first.note, message.note);
    assert_eq!(first.state, message.state);
    assert_eq!(first.at, message.at);
    assert_eq!(messages(&conn, "room")?, vec![first, second]);
    assert_eq!(messages(&conn, "other")?, vec![other]);
    assert_eq!(
        chat(&conn, "room")?.unwrap().last_message_at.as_deref(),
        Some(LATER)
    );
    Ok(())
}

#[test]
fn test_insert_message_retry_returns_stored_row() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    insert_chat(&tx, &new_chat("room"))?;
    let mut message = new_message("room", "request");
    let first = insert_message(&tx, &message)?;
    set_message_state(&tx, "room", &first.id, MessageState::WaitingForClaude)?;
    message.text = "changed text".into();
    message.at = LATER.into();
    let repeated = insert_message(&tx, &message)?;
    assert_eq!(repeated.id, first.id);
    assert_eq!(repeated.text, first.text);
    assert_eq!(repeated.at, first.at);
    assert_eq!(repeated.state, MessageState::WaitingForClaude);
    assert_eq!(messages(&tx, "room")?, vec![repeated]);
    assert_eq!(
        chat(&tx, "room")?.unwrap().last_message_at.as_deref(),
        Some(AT)
    );
    let second = insert_message(&tx, &new_message("room", "second"))?;
    assert_eq!(second.seq, 2);
    tx.commit()?;
    Ok(())
}

#[test]
fn test_insert_message_refuses_a_feature_other_than_its_chats() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    insert_chat(&tx, &new_chat("room"))?;
    let mut message = new_message("room", "request");
    message.feature = "beta".into();
    assert!(insert_message(&tx, &message).is_err());
    assert!(messages(&tx, "room")?.is_empty());
    message.feature = "alpha".into();
    insert_message(&tx, &message)?;
    message.feature = "beta".into();
    assert!(
        insert_message(&tx, &message).is_err(),
        "a retry under another feature does not return the stored row"
    );
    Ok(())
}

#[test]
fn test_queued_includes_waiting_in_message_order() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    insert_chat(&tx, &new_chat("room"))?;
    insert_chat(&tx, &new_chat("other"))?;
    let first = insert_message(&tx, &new_message("room", "first"))?;
    let second = insert_message(&tx, &new_message("room", "second"))?;
    let third = insert_message(&tx, &new_message("room", "third"))?;
    insert_message(&tx, &new_message("other", "fourth"))?;
    set_message_state(&tx, "room", &first.id, MessageState::WaitingForClaude)?;
    set_message_state(&tx, "room", &second.id, MessageState::Delivered)?;
    tx.execute(
        "UPDATE chat_messages SET bridge_item = ?2, bridge_session = ?3 WHERE id = ?1",
        params![first.id, "bridge-item", "bridge-session"],
    )?;
    tx.commit()?;
    let queue = queued(&conn, "room")?;
    assert_eq!(queue.len(), 2);
    assert_eq!(queue[0].id, first.id);
    assert_eq!(queue[0].state, MessageState::WaitingForClaude);
    assert_eq!(queue[0].bridge_item.as_deref(), Some("bridge-item"));
    assert_eq!(queue[0].bridge_session.as_deref(), Some("bridge-session"));
    assert_eq!(queue[1], third);
    Ok(())
}

#[test]
fn test_update_turn_removes_stopped_turn_from_running_list() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    let turn = new_turn("turn");
    let mut other = new_turn("other-turn");
    other.chat = "other".into();
    other.turn_key = None;
    insert_turn(&tx, &turn)?;
    insert_turn(&tx, &other)?;
    let running = turns(&tx, "room")?;
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].outcome, TurnOutcome::Running);
    assert_eq!(running[0].asker, turn.asker);
    assert_eq!(running[0].message, turn.message);
    assert_eq!(running[0].turn_key, turn.turn_key);
    assert_eq!(running_turns(&tx)?.len(), 2);
    let stopper = person("bea");
    update_turn(
        &tx,
        "turn",
        TurnOutcome::Stopped,
        Some(LATER),
        Some(&stopper),
        "[1]",
    )?;
    tx.commit()?;
    let rows = turns(&conn, "room")?;
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(row.outcome, TurnOutcome::Stopped);
    assert_eq!(row.ended_at.as_deref(), Some(LATER));
    assert_eq!(row.stopped_by, Some(stopper));
    assert_eq!(row.items_json, "[1]");
    assert_eq!(row.turn_key, turn.turn_key);
    let running = running_turns(&conn)?;
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].id, other.id);
    Ok(())
}

#[test]
fn test_room_updates_reject_missing_rows() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    assert!(set_chat_state(&tx, "missing", ChatState::Idle).is_err());
    assert!(set_chat_session(&tx, "missing", None).is_err());
    assert!(end_chat(&tx, "missing", None, AT, "holder").is_err());
    assert!(update_turn(&tx, "missing", TurnOutcome::Failed, None, None, "[]").is_err());
    insert_chat(&tx, &new_chat("room"))?;
    let row = insert_message(&tx, &new_message("room", "message"))?;
    assert!(set_message_state(&tx, "elsewhere", &row.id, MessageState::Returned).is_err());
    assert!(set_message_state(&tx, "room", "missing", MessageState::Returned).is_err());
    assert_eq!(messages(&tx, "room")?, vec![row]);
    Ok(())
}

#[test]
fn test_read_records_rejects_unknown_stored_states() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    insert_chat(&tx, &new_chat("room"))?;
    insert_message(&tx, &new_message("room", "request"))?;
    insert_turn(&tx, &new_turn("turn"))?;
    tx.execute("UPDATE chats SET state = ?1", ["unknown"])?;
    tx.execute("UPDATE chat_messages SET state = ?1", ["unknown"])?;
    tx.execute("UPDATE chat_turns SET outcome = ?1", ["unknown"])?;
    assert!(chat(&tx, "room").is_err());
    assert!(messages(&tx, "room").is_err());
    assert!(turns(&tx, "room").is_err());
    assert!(PromptAnswer::parse("unknown").is_err());
    Ok(())
}

#[test]
fn test_take_returned_deletes_only_that_rooms_personal_texts() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    let first = ReturnedRow {
        chat: "room".into(),
        feature: "alpha".into(),
        person: person("ada"),
        message: "first".into(),
        text: "first draft".into(),
        at: AT.into(),
    };
    let other_person = ReturnedRow {
        person: person("bea"),
        message: "second".into(),
        text: "second draft".into(),
        ..first.clone()
    };
    let other_chat = ReturnedRow {
        chat: "other".into(),
        ..first.clone()
    };
    insert_returned(&tx, &first)?;
    insert_returned(&tx, &other_person)?;
    insert_returned(&tx, &other_chat)?;
    assert_eq!(take_returned(&tx, "room", &person("ada"))?, vec![first]);
    tx.commit()?;
    let tx = conn.transaction()?;
    assert!(take_returned(&tx, "room", &person("ada"))?.is_empty());
    assert_eq!(
        take_returned(&tx, "room", &person("bea"))?,
        vec![other_person]
    );
    assert_eq!(
        take_returned(&tx, "other", &person("ada"))?,
        vec![other_chat]
    );
    tx.commit()?;
    Ok(())
}

#[test]
fn test_update_turn_with_items_moves_chat_last_message_time() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    insert_chat(&tx, &new_chat("room"))?;
    insert_message(&tx, &new_message("room", "request"))?;
    insert_turn(&tx, &new_turn("turn"))?;
    let items = r#"[{"type":"text","id":"reply","markdown":"done"}]"#;
    update_turn(&tx, "turn", TurnOutcome::Finished, Some(LATER), None, items)?;
    assert_eq!(
        chat(&tx, "room")?.unwrap().last_message_at.as_deref(),
        Some(LATER)
    );
    Ok(())
}

#[test]
fn test_update_turn_with_only_the_asker_item_keeps_the_time() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    insert_chat(&tx, &new_chat("room"))?;
    insert_message(&tx, &new_message("room", "request"))?;
    insert_turn(&tx, &new_turn("asked"))?;
    let items = r#"[{"type":"user","id":"u","text":"hi","attachments":[],"delivery":"delivered","origin":null,"command":null}]"#;
    update_turn(
        &tx,
        "asked",
        TurnOutcome::Finished,
        Some(LATER),
        None,
        items,
    )?;
    assert_eq!(
        chat(&tx, "room")?.unwrap().last_message_at.as_deref(),
        Some(AT),
        "the asker's own item is not Claude's reply"
    );
    Ok(())
}

#[test]
fn test_update_turn_without_items_or_earlier_than_last_message_keeps_the_time() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    insert_chat(&tx, &new_chat("room"))?;
    insert_message(&tx, &new_message("room", "request"))?;
    insert_turn(&tx, &new_turn("empty"))?;
    insert_turn(&tx, &new_turn("early"))?;
    update_turn(&tx, "empty", TurnOutcome::Finished, Some(LATER), None, "[]")?;
    assert_eq!(
        chat(&tx, "room")?.unwrap().last_message_at.as_deref(),
        Some(AT),
        "a turn with no items is not a message"
    );
    let items = r#"[{"type":"text","id":"reply","markdown":"done"}]"#;
    let before = "2026-12-05T09:00:00Z";
    update_turn(
        &tx,
        "early",
        TurnOutcome::Finished,
        Some(before),
        None,
        items,
    )?;
    assert_eq!(
        chat(&tx, "room")?.unwrap().last_message_at.as_deref(),
        Some(AT)
    );
    Ok(())
}
