//! A session is given an unchanged viewed page once, and only the message that carries it
//! draws it.

use anyhow::Result;
use rusqlite::{params, Transaction};
use tempfile::TempDir;

use super::super::opening::OpeningBudget;
use super::super::queue_head::reserve;
use super::super::records::{
    insert_chat, insert_message, set_chat_session, set_message_state, set_message_viewed,
    MessageRow, MessageState, NewChat, NewMessage,
};
use super::super::views::snapshot;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{schema, Records};
use crate::plan_session::attachments::{Attachment, AttachmentKind};

const CHAT: &str = "room";
const PATH: &str = "doc/product/alpha/section_05.md";

fn room(session: Option<&str>) -> Result<(TempDir, Records)> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &schema::all_parts())?;
    store.write(|tx| -> Result<_> {
        let chat = NewChat {
            id: CHAT.into(),
            feature: "alpha".into(),
            plan: None,
            name: "Chat".into(),
            offer: None,
            started_by: PersonId("ada".into()),
            started_at: "now".into(),
            start_client_id: None,
        };
        insert_chat(tx, &chat)?;
        set_chat_session(tx, CHAT, session)
    })?;
    Ok((dir, store))
}

fn page(quote: &str) -> String {
    let page = Attachment {
        kind: AttachmentKind::Source,
        path: PATH.into(),
        anchor: None,
        lines: None,
        stage: None,
        summary_sentence: None,
        rests_on: Vec::new(),
        quote: quote.into(),
        changed_since_selected: false,
        locked: None,
        file: None,
        findings: None,
    };
    serde_json::to_string(&page).unwrap()
}

/// Queues a message to Claude that offers the page as `quote`.
fn ask(tx: &Transaction<'_>, client: &str, quote: &str) -> Result<MessageRow> {
    let message = NewMessage {
        chat: CHAT.into(),
        feature: "alpha".into(),
        author: PersonId("ada".into()),
        client_id: client.into(),
        text: format!("question {client}"),
        attachments_json: "[]".into(),
        to_claude: true,
        mentions_json: "[]".into(),
        note: None,
        state: MessageState::Queued,
        at: "now".into(),
    };
    let row = insert_message(tx, &message)?;
    set_message_viewed(tx, &row.id, &page(quote))?;
    Ok(row)
}

/// The text Claude receives for the queue's head, then the head is recorded as delivered to
/// `session` in a turn.
fn deliver(store: &Records, session: &str) -> Result<String> {
    store.write(|tx| -> Result<_> {
        let (head, returned) = reserve(tx, CHAT, &OpeningBudget::default())?;
        assert!(returned.is_empty());
        let head = head.expect("a queued message to deliver");
        tx.execute(
            "UPDATE chat_messages SET state='delivered', bridge_session=?2, turn='turn'
             WHERE id=?1",
            params![head.message.id, session],
        )?;
        set_chat_session(tx, CHAT, Some(session))?;
        Ok(head.text)
    })
}

#[test]
fn test_a_session_is_given_an_unchanged_page_once() -> Result<()> {
    let (_dir, store) = room(Some("s1"))?;
    store.write(|tx| ask(tx, "a", "first text"))?;
    let first = deliver(&store, "s1")?;
    assert!(
        first.contains(PATH) && first.contains("> first text"),
        "{first}"
    );

    store.write(|tx| ask(tx, "b", "first text"))?;
    let again = deliver(&store, "s1")?;
    assert!(again.contains("question b"), "{again}");
    assert!(
        !again.contains(PATH),
        "an unchanged page is sent once: {again}"
    );

    store.write(|tx| ask(tx, "c", "second text"))?;
    let changed = deliver(&store, "s1")?;
    assert!(changed.contains("> second text"), "{changed}");

    store.write(|tx| ask(tx, "d", "second text"))?;
    store.write(|tx| set_chat_session(tx, CHAT, None))?;
    let replaced = deliver(&store, "s2")?;
    assert!(replaced.contains("> second text"), "{replaced}");
    Ok(())
}

#[test]
fn test_a_returned_message_gave_claude_nothing() -> Result<()> {
    let (_dir, store) = room(Some("s1"))?;
    store.write(|tx| -> Result<_> {
        let row = ask(tx, "a", "first text")?;
        set_message_state(tx, CHAT, &row.id, MessageState::Returned)?;
        ask(tx, "b", "first text")
    })?;
    assert!(deliver(&store, "s1")?.contains("> first text"));
    Ok(())
}

#[test]
fn test_only_the_message_that_carries_the_page_draws_it() -> Result<()> {
    let (_dir, store) = room(Some("s1"))?;
    store.write(|tx| ask(tx, "a", "first text"))?;
    deliver(&store, "s1")?;
    // One delivered again, one still queued behind it: neither carries the page.
    store.write(|tx| ask(tx, "b", "first text"))?;
    deliver(&store, "s1")?;
    store.write(|tx| ask(tx, "c", "first text"))?;
    let (view, _) = store.read(|db| snapshot(db, CHAT))?;
    let pages: Vec<usize> = view.messages.iter().map(|m| m.attachments.len()).collect();
    assert_eq!(pages, [1, 0, 0]);
    assert_eq!(view.messages[0].attachments[0].path, PATH);
    Ok(())
}
