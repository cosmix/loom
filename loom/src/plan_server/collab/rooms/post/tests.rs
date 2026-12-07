use chrono::{DateTime, Utc};

use super::*;

mod files;
mod page;

fn opening(post: &Post, person: &PersonView) -> (NewChat, NewMessage) {
    let start = NewChat {
        id: "chat".into(),
        feature: post.feature.clone(),
        plan: None,
        name: "Chat".into(),
        offer: None,
        started_by: PersonId(person.id.clone()),
        started_at: "now".into(),
        start_client_id: Some(post.client_id.clone()),
    };
    let message = NewMessage {
        chat: String::new(),
        feature: post.feature.clone(),
        author: start.started_by.clone(),
        client_id: post.client_id.clone(),
        text: post.text.clone(),
        attachments_json: "[]".into(),
        to_claude: true,
        mentions_json: "[]".into(),
        note: None,
        state: MessageState::Queued,
        at: "2000-01-01T00:00:00Z".into(),
    };
    (start, message)
}

/// A message that offers Claude no viewed page.
fn plain(message: &NewMessage) -> Prepared {
    Prepared {
        message: message.clone(),
        page: None,
    }
}

fn hello() -> (Post, PersonView) {
    let post = Post {
        chat: None,
        feature: "alpha".into(),
        plan: None,
        offer: None,
        client_id: "one".into(),
        text: "@claude hello".into(),
        attachments: vec![],
        threads: Vec::new(),
        mentions: vec![],
        viewed: None,
    };
    let person = PersonView {
        id: "ada".into(),
        display_name: "Ada".into(),
        email: None,
        avatar: None,
    };
    (post, person)
}

#[test]
fn test_repeated_start_acknowledges_original_after_chat_ends() -> Result<()> {
    let dir = tempfile::TempDir::new()?;
    let store = Records::open(dir.path(), &[records::SCHEMA])?;
    let (post, person) = hello();
    let (start, message) = opening(&post, &person);
    let send =
        || store.write(|tx| store_post(tx, &post, Some(&start), plain(&message), person.clone()));
    let Stored::New(first) = send()? else {
        bail!("first post already existed")
    };
    store.write(|tx| records::end_chat(tx, &first.chat, None, "later", "holder"))?;
    let Stored::Repeat(chat, id) = send()? else {
        bail!("replayed a committed post")
    };
    assert_eq!((chat, id), (first.chat, first.id));
    Ok(())
}

/// A read mark taken while the post was validated must not cover the post: its `at` is taken
/// under the records lock, so stamp order equals commit order.
#[test]
fn test_store_post_stamps_message_at_commit() -> Result<()> {
    let dir = tempfile::TempDir::new()?;
    let store = Records::open(dir.path(), &[records::SCHEMA])?;
    let (post, person) = hello();
    let (start, message) = opening(&post, &person);
    let before_commit = Utc::now();
    let Stored::New(stored) =
        store.write(|tx| store_post(tx, &post, Some(&start), plain(&message), person))?
    else {
        bail!("first post already existed")
    };
    assert!(DateTime::parse_from_rfc3339(&stored.at)? >= before_commit);
    Ok(())
}

/// Section 05: while a chat wraps up, messages to people still reach the room; addressed
/// messages are refused. An ended chat refuses both.
#[test]
fn test_wrapping_up_chat_refuses_only_addressed_posts() -> Result<()> {
    let dir = tempfile::TempDir::new()?;
    let store = Records::open(dir.path(), &[records::SCHEMA])?;
    let (mut post, person) = hello();
    let (start, mut message) = opening(&post, &person);
    let chat = store.write(|tx| records::insert_chat(tx, &start))?;
    store.write(|tx| records::set_chat_state(tx, &chat, ChatState::WrappingUp))?;
    post.chat = Some(chat.clone());
    message.chat = chat.clone();
    let addressed = store.write(|tx| store_post(tx, &post, None, plain(&message), person.clone()));
    let refusal = addressed.err().map(|e| e.root_cause().to_string());
    assert_eq!(refusal.as_deref(), Some("This chat is ending"));
    message.to_claude = false;
    message.state = MessageState::Posted;
    let Stored::New(posted) =
        store.write(|tx| store_post(tx, &post, None, plain(&message), person.clone()))?
    else {
        bail!("a people-only post was taken for a repeat")
    };
    assert!(!posted.to_claude);
    store.write(|tx| records::end_chat(tx, &chat, None, "later", "holder"))?;
    post.client_id = "two".into();
    message.client_id = "two".into();
    let ended = store.write(|tx| store_post(tx, &post, None, plain(&message), person));
    let refusal = ended.err().map(|e| e.root_cause().to_string());
    assert_eq!(refusal.as_deref(), Some("This chat has ended"));
    Ok(())
}
