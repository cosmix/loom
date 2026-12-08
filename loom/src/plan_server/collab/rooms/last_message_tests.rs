//! The chat row's `last_message` and `ended_by`, built from stored records.

use anyhow::Result;
use rusqlite::Connection;

use super::records::*;
use super::views;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::chat::{ChatRow, LastMessage};
use crate::plan_session::attachments::{Attachment, AttachmentKind};

const AT: &str = "2026-12-05T10:00:00Z";
const T1: &str = "2026-12-05T10:01:00Z";
const T2: &str = "2026-12-05T10:02:00Z";
const T3: &str = "2026-12-05T10:03:00Z";

fn database() -> Result<Connection> {
    let conn = Connection::open_in_memory()?;
    conn.execute_batch(SCHEMA.sql)?;
    conn.execute_batch(
        "CREATE TABLE people (id TEXT PRIMARY KEY, display_name TEXT NOT NULL, email TEXT, avatar TEXT);
         INSERT INTO people (id, display_name) VALUES ('ada', 'Ada'), ('bea', 'Bea');",
    )?;
    conn.execute_batch(
        "INSERT INTO chats (id, feature, name, started_by, started_at, state)
         VALUES ('room', 'alpha', 'Planning', 'ada', '2026-12-05T10:00:00Z', 'idle')",
    )?;
    Ok(conn)
}

fn row(conn: &Connection) -> Result<ChatRow> {
    views::chat(conn, chat(conn, "room")?.unwrap())
}

fn last(conn: &Connection) -> Result<Option<LastMessage>> {
    Ok(row(conn)?.last_message)
}

fn say(
    conn: &mut Connection,
    author: &str,
    text: &str,
    state: MessageState,
    at: &str,
) -> Result<()> {
    say_with(conn, author, text, "[]", state, at)
}

fn say_with(
    conn: &mut Connection,
    author: &str,
    text: &str,
    attachments_json: &str,
    state: MessageState,
    at: &str,
) -> Result<()> {
    let tx = conn.transaction()?;
    insert_message(
        &tx,
        &NewMessage {
            chat: "room".into(),
            feature: "alpha".into(),
            author: PersonId(author.into()),
            client_id: format!("{author}-{at}-{text}"),
            text: text.into(),
            attachments_json: attachments_json.into(),
            to_claude: state != MessageState::Posted,
            mentions_json: "[]".into(),
            note: None,
            state,
            at: at.into(),
        },
    )?;
    tx.commit()?;
    Ok(())
}

/// A finished turn whose items are `items`, ended at `ended_at`.
fn reply(conn: &mut Connection, id: &str, items: &str, ended_at: &str) -> Result<()> {
    let tx = conn.transaction()?;
    insert_turn(
        &tx,
        &NewTurn {
            id: id.into(),
            chat: "room".into(),
            feature: "alpha".into(),
            asker: PersonId("ada".into()),
            message: "message".into(),
            started_at: AT.into(),
            outcome: TurnOutcome::Running,
            items_json: "[]".into(),
            turn_key: Some(format!("session/{id}")),
        },
    )?;
    update_turn(&tx, id, TurnOutcome::Finished, Some(ended_at), None, items)?;
    tx.commit()?;
    Ok(())
}

fn text_item(markdown: &str) -> String {
    format!(
        "[{}]",
        serde_json::json!({"type": "text", "id": "t", "markdown": markdown})
    )
}

#[test]
fn test_chat_nobody_spoke_in_has_no_last_message() -> Result<()> {
    let conn = database()?;
    let row = row(&conn)?;
    assert_eq!(row.last_message, None);
    assert_eq!((row.ended_by, row.ended_at), (None, None));
    Ok(())
}

#[test]
fn test_person_message_to_people_is_the_last_message() -> Result<()> {
    let mut conn = database()?;
    say(
        &mut conn,
        "bea",
        "Look at **section 2**.",
        MessageState::Posted,
        T1,
    )?;
    let said = last(&conn)?.unwrap();
    assert_eq!(said.author.unwrap().display_name, "Bea");
    assert!(!said.by_claude);
    assert_eq!(said.excerpt, "Look at section 2.");
    assert_eq!((said.at.as_str(), said.attachment), (T1, None));
    Ok(())
}

#[test]
fn test_claude_reply_after_a_message_is_the_last_message() -> Result<()> {
    let mut conn = database()?;
    say(
        &mut conn,
        "ada",
        "@claude why?",
        MessageState::Delivered,
        T1,
    )?;
    reply(&mut conn, "turn", &text_item("Because of `the cache`."), T2)?;
    let said = last(&conn)?.unwrap();
    assert!(said.by_claude);
    assert_eq!(said.author, None);
    assert_eq!(
        (said.excerpt.as_str(), said.at.as_str()),
        ("Because of the cache.", T2)
    );
    say(&mut conn, "bea", "Thanks", MessageState::Posted, T3)?;
    let said = last(&conn)?.unwrap();
    assert_eq!((said.excerpt.as_str(), said.by_claude), ("Thanks", false));
    Ok(())
}

#[test]
fn test_reply_shows_the_text_item_that_ends_the_turn() -> Result<()> {
    let mut conn = database()?;
    let items = format!(
        "[{},{},{}]",
        r#"{"type":"text","id":"a","markdown":"first thoughts"}"#,
        r#"{"type":"text","id":"b","markdown":"The **answer**"}"#,
        r#"{"type":"notice","id":"n","kind":"info","text":"ignored"}"#,
    );
    reply(&mut conn, "turn", &items, T1)?;
    assert_eq!(last(&conn)?.unwrap().excerpt, "The answer");
    Ok(())
}

#[test]
fn test_turn_without_reply_text_leaves_the_last_message_alone() -> Result<()> {
    let mut conn = database()?;
    say(&mut conn, "bea", "hello", MessageState::Posted, T1)?;
    let tool = r#"[{"type":"thinking","id":"x","duration_ms":null}]"#;
    reply(&mut conn, "quiet", tool, T2)?;
    assert_eq!(last(&conn)?.unwrap().excerpt, "hello");
    Ok(())
}

#[test]
fn test_late_items_replace_the_reply_of_that_turn_only() -> Result<()> {
    let mut conn = database()?;
    reply(&mut conn, "one", &text_item("first"), T1)?;
    reply(&mut conn, "two", &text_item("second"), T2)?;
    let tx = conn.transaction()?;
    set_turn_items(&tx, "session/two", &text_item("second, completed"))?;
    set_turn_items(&tx, "session/one", &text_item("first, completed"))?;
    tx.commit()?;
    let said = last(&conn)?.unwrap();
    assert_eq!(
        (said.excerpt.as_str(), said.at.as_str()),
        ("second, completed", T2),
        "an earlier turn's late items never replace a later turn's reply"
    );
    Ok(())
}

#[test]
fn test_queued_withdrawn_and_returned_messages_do_not_count() -> Result<()> {
    let mut conn = database()?;
    say(&mut conn, "bea", "said", MessageState::Posted, T1)?;
    for (state, text) in [
        (MessageState::Queued, "queued"),
        (MessageState::WaitingForClaude, "waiting"),
        (MessageState::Withdrawn, "withdrawn"),
        (MessageState::Returned, "returned"),
    ] {
        say(&mut conn, "ada", text, state, T2)?;
    }
    assert_eq!(last(&conn)?.unwrap().excerpt, "said");
    conn.execute(
        "UPDATE chat_messages SET state = 'delivered', turn = 't' WHERE text = 'queued'",
        [],
    )?;
    assert_eq!(
        last(&conn)?.unwrap().excerpt,
        "queued",
        "delivered it counts"
    );
    Ok(())
}

#[test]
fn test_message_delivered_to_the_bridge_but_not_in_a_turn_does_not_count() -> Result<()> {
    let mut conn = database()?;
    say(&mut conn, "ada", "@claude go", MessageState::Delivered, T1)?;
    conn.execute("UPDATE chat_messages SET bridge_session = 's'", [])?;
    assert_eq!(last(&conn)?, None);
    Ok(())
}

#[test]
fn test_attachment_only_message_has_no_words_and_names_its_kind() -> Result<()> {
    let mut conn = database()?;
    let file = Attachment {
        kind: AttachmentKind::File,
        path: String::new(),
        anchor: None,
        lines: None,
        stage: None,
        summary_sentence: None,
        rests_on: Vec::new(),
        quote: "SECRET BODY".into(),
        changed_since_selected: false,
        locked: None,
        file: None,
        findings: None,
    };
    let json = serde_json::to_string(&[file])?;
    say_with(&mut conn, "bea", "  ", &json, MessageState::Posted, T1)?;
    let said = last(&conn)?.unwrap();
    assert_eq!(said.excerpt, "");
    assert_eq!(said.attachment, Some(AttachmentKind::File));
    assert!(!serde_json::to_string(&said)?.contains("SECRET BODY"));
    Ok(())
}

#[test]
fn test_long_markdown_is_one_trimmed_line() -> Result<()> {
    let mut conn = database()?;
    let text = format!(
        "# Title\n\n```rust\nlet x = 1;\nlet y = 2;\n```\n\n{}",
        "word ".repeat(80)
    );
    say(&mut conn, "bea", &text, MessageState::Posted, T1)?;
    let excerpt = last(&conn)?.unwrap().excerpt;
    assert!(
        excerpt.starts_with("Title let x = 1; word word"),
        "{excerpt}"
    );
    assert!(!excerpt.contains('\n') && !excerpt.contains("let y"));
    assert!(excerpt.ends_with('…'));
    assert_eq!(excerpt.chars().count(), 141);
    Ok(())
}

#[test]
fn test_slash_command_shows_only_its_name() -> Result<()> {
    let mut conn = database()?;
    say(
        &mut conn,
        "ada",
        "@claude /review the secret plan",
        MessageState::Delivered,
        T1,
    )?;
    assert_eq!(last(&conn)?.unwrap().excerpt, "/review");
    Ok(())
}

#[test]
fn test_ended_chat_carries_who_ended_it_and_when() -> Result<()> {
    let mut conn = database()?;
    let tx = conn.transaction()?;
    end_chat(&tx, "room", Some(&PersonId("bea".into())), T2, "holder")?;
    tx.commit()?;
    let ended = row(&conn)?;
    assert_eq!(ended.ended_by.unwrap().display_name, "Bea");
    assert_eq!(ended.ended_at.as_deref(), Some(T2));

    let tx = conn.transaction()?;
    end_chat(&tx, "room", None, T3, "session_ended")?;
    tx.commit()?;
    let ended = row(&conn)?;
    assert_eq!(
        (ended.ended_by, ended.ended_at.as_deref()),
        (None, Some(T3))
    );
    Ok(())
}

#[test]
fn test_wrapping_up_chat_does_not_name_an_ender_yet() -> Result<()> {
    let conn = database()?;
    conn.execute(
        "UPDATE chats SET state = 'wrapping_up', ended_by = 'bea'",
        [],
    )?;
    let row = row(&conn)?;
    assert_eq!((row.ended_by, row.ended_at), (None, None));
    Ok(())
}
