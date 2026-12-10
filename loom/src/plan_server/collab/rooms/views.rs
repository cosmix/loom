//! Build wire views while reading a single records snapshot.

use anyhow::{Context, Result};
use chrono::DateTime;
use rusqlite::{Connection, OptionalExtension};

use super::excerpt::message_excerpt;
use super::records::{self, ChatRecord, ChatState, MessageRow, MessageState, TurnOutcome, TurnRow};
use super::viewed::Carried;
use crate::plan_server::wire::chat::{
    ChatRow, LastMessage, MessageView, PromptView, QueuedView, RoomSnapshot, TurnView,
};
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_session::attachments::{without_file_paths, Attachment};
use crate::plan_session::model::Turn;

fn profile(db: &Connection, id: &str) -> Result<PersonView> {
    let person = db
        .query_row(
            "SELECT display_name, email, avatar FROM people WHERE id = ?1",
            [id],
            |r| {
                Ok(PersonView {
                    id: id.into(),
                    display_name: r.get(0)?,
                    email: r.get(1)?,
                    avatar: r.get(2)?,
                })
            },
        )
        .optional()
        .context("read room participant")?;
    Ok(person.unwrap_or_else(|| PersonView {
        id: id.into(),
        display_name: super::local::unrecorded_name(
            id,
            crate::plan_server::records::people::UNNAMED,
        ),
        email: None,
        avatar: None,
    }))
}

pub(super) fn chat(db: &Connection, row: ChatRecord) -> Result<ChatRow> {
    let ended = row.state == ChatState::Ended;
    Ok(ChatRow {
        started_by: profile(db, &row.started_by.0)?,
        last_message: last_message(db, &row)?,
        ended_by: row
            .ended_by
            .as_ref()
            .filter(|_| ended)
            .map(|person| profile(db, &person.0))
            .transpose()?,
        ended_at: row.ended_at.filter(|_| ended),
        id: row.id,
        feature: row.feature,
        name: row.name,
        offer: row.offer,
        state: row.state,
        people: Vec::new(),
        started_at: row.started_at,
        last_message_at: row.last_message_at,
    })
}

/// The later of the chat's latest counted message and its stored latest reply; Claude's reply
/// wins a tie, being written after the message it answers. Reading costs one indexed message row
/// per chat: the reply's words were stored when its turn ended.
fn last_message(db: &Connection, chat: &ChatRecord) -> Result<Option<LastMessage>> {
    let said = records::last_counted_message(db, &chat.id)?;
    let reply = chat
        .last_reply_at
        .as_ref()
        .zip(chat.last_reply_excerpt.as_ref());
    if let Some((at, excerpt)) = reply {
        if said.as_ref().is_none_or(|m| !later(&m.at, at)) {
            return Ok(Some(LastMessage {
                author: None,
                by_claude: true,
                excerpt: excerpt.clone(),
                attachment: None,
                at: at.clone(),
            }));
        }
    }
    said.map(|m| {
        let attachments: Vec<Attachment> =
            serde_json::from_str(&m.attachments_json).context("read room attachments")?;
        Ok(LastMessage {
            author: Some(profile(db, &m.author.0)?),
            by_claude: false,
            excerpt: message_excerpt(&m.text),
            attachment: attachments.first().map(|a| a.kind.clone()),
            at: m.at,
        })
    })
    .transpose()
}

/// Whether instant `a` is after `b`. Times that do not parse compare as text, which orders RFC
/// 3339 times written in one offset.
fn later(a: &str, b: &str) -> bool {
    match (
        DateTime::parse_from_rfc3339(a),
        DateTime::parse_from_rfc3339(b),
    ) {
        (Ok(a), Ok(b)) => a > b,
        _ => a > b,
    }
}

/// `page` is the viewed page the message carries to Claude (`viewed::Carried`), drawn after
/// the attachments its author added.
pub(super) fn message(
    row: MessageRow,
    author: PersonView,
    page: Option<Attachment>,
) -> Result<MessageView> {
    let mut attachments: Vec<Attachment> =
        serde_json::from_str(&row.attachments_json).context("read room attachments")?;
    attachments.extend(page);
    Ok(MessageView {
        id: row.id,
        chat: row.chat,
        seq: row.seq,
        author,
        text: row.text,
        attachments: without_file_paths(attachments),
        to_claude: row.to_claude,
        note: row.note,
        state: row.state,
        turn: row.turn,
        at: row.at,
    })
}

fn queue_item(id: String, author: PersonView, text: &str, state: MessageState) -> QueuedView {
    QueuedView {
        id,
        author,
        first_line: text.lines().next().unwrap_or_default().into(),
        waiting_for_claude: state == MessageState::WaitingForClaude,
    }
}

pub(super) fn queue(db: &Connection, chat: &str) -> Result<Vec<QueuedView>> {
    records::queued(db, chat)?
        .into_iter()
        .map(|row| {
            Ok(queue_item(
                row.id,
                profile(db, &row.author.0)?,
                &row.text,
                row.state,
            ))
        })
        .collect()
}

fn turn(db: &Connection, row: TurnRow) -> Result<TurnView> {
    let id = row
        .turn_key
        .as_deref()
        .and_then(|key| key.rsplit_once('/'))
        .map_or_else(|| row.id.clone(), |(_, id)| id.into());
    let turn = Turn {
        id,
        open: row.outcome == TurnOutcome::Running,
        started_at: row.started_at,
        duration_ms: None,
        tokens: Default::default(),
        changed_files: Vec::new(),
        summaries_rebuilding: Vec::new(),
        items: serde_json::from_str(&row.items_json).context("read room turn items")?,
    };
    Ok(TurnView {
        id: row.id,
        turn_key: row.turn_key,
        asker: profile(db, &row.asker.0)?,
        message: row.message,
        outcome: row.outcome,
        stopped_by: row.stopped_by.map(|p| profile(db, &p.0)).transpose()?,
        turn,
    })
}

fn prompts(db: &Connection, chat: &str) -> Result<Vec<PromptView>> {
    let mut statement = db
        .prepare(
            "SELECT id, turn, asker, card_json, answer, answered_by, note FROM chat_prompts
         WHERE chat = ?1 ORDER BY opened_at, id",
        )
        .context("prepare room prompts")?;
    let mut rows = statement.query([chat])?;
    let mut prompts = Vec::new();
    while let Some(row) = rows.next()? {
        let asker: String = row.get(2)?;
        let card: String = row.get(3)?;
        let by: Option<String> = row.get(5)?;
        prompts.push(PromptView {
            chat: chat.into(),
            request_id: row.get(0)?,
            turn: row.get(1)?,
            asker: profile(db, &asker)?,
            card: serde_json::from_str(&card).context("read prompt card")?,
            answer: row.get(4)?,
            answered_by: by.map(|id| profile(db, &id)).transpose()?,
            note: row.get(6)?,
        });
    }
    Ok(prompts)
}

pub(super) fn snapshot(tx: &Connection, chat_id: &str) -> Result<(RoomSnapshot, Option<String>)> {
    let record = records::chat(tx, chat_id)?.context("No feature here.")?;
    let session = record.session.clone();
    let mut pages = Carried::new(session.as_deref());
    let messages = records::messages(tx, chat_id)?
        .into_iter()
        .map(|row| {
            let author = profile(tx, &row.author.0)?;
            let page = pages.next(&row)?;
            message(row, author, page)
        })
        .collect::<Result<Vec<_>>>()?;
    let turns = records::turns(tx, chat_id)?
        .into_iter()
        .map(|row| turn(tx, row))
        .collect::<Result<_>>()?;
    let snapshot = RoomSnapshot {
        chat: chat(tx, record)?,
        queue: messages
            .iter()
            .filter(|m| {
                matches!(
                    m.state,
                    MessageState::Queued | MessageState::WaitingForClaude
                )
            })
            .map(|m| queue_item(m.id.clone(), m.author.clone(), &m.text, m.state))
            .collect(),
        messages,
        turns,
        prompts: prompts(tx, chat_id)?,
        returned: Vec::new(),
    };
    Ok((snapshot, session))
}
