use anyhow::{Context, Result};
use rusqlite::{Connection, Row};

use super::read_item;
use crate::plan_server::collab::rooms::records::PromptAnswer;
use crate::plan_server::collab::sql::select_rows;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::inbox::{InboxItem, ItemKind, Place, WaitState};

pub(super) const MENTIONS: &str =
    "SELECT m.feature, m.chat, m.id, m.author AS actor, m.text AS excerpt, m.at
         FROM chat_mentions x JOIN chat_messages m ON m.id = x.message
         WHERE x.person = ?1 AND m.author <> ?1 AND m.state NOT IN ('withdrawn', 'returned')
         ORDER BY m.rowid DESC";

fn group(chat: &str) -> String {
    format!("chat:{chat}")
}

/// The read-state key of a chat's mention group.
pub fn mention_key(chat: &str) -> String {
    format!("{}:{}", ItemKind::Mention.as_str(), group(chat))
}

pub(super) fn mentions(conn: &Connection, person: &PersonId) -> Result<Vec<InboxItem>> {
    select_rows(conn, MENTIONS, [&person.0], |row| {
        let chat: String = row.get("chat")?;
        let place = Place::Chat {
            chat: chat.clone(),
            message: row.get("id")?,
        };
        read_item(row, ItemKind::Mention, place, &group(&chat))
    })
    .context("derive chat mentions")
}

pub(super) fn prompts(conn: &Connection, person: &PersonId) -> Result<Vec<InboxItem>> {
    select_rows(
        conn,
        "SELECT p.feature, p.id, p.chat, p.tool AS excerpt, p.raised_at AS at, NULL AS actor,
                p.answer, p.answered_by, t.stopped_by
         FROM chat_prompts p LEFT JOIN chat_turns t ON t.id = p.turn
         WHERE p.asker = ?1 AND p.raised_at IS NOT NULL
         ORDER BY p.rowid DESC",
        [&person.0],
        |row| {
            let request: String = row.get("id")?;
            let place = Place::Room {
                chat: row.get("chat")?,
                request: request.clone(),
            };
            let mut item = read_item(row, ItemKind::Prompt, place, &request)?;
            item.waiting = Some(prompt_state(row)?);
            Ok(item)
        },
    )
    .context("derive raised permission prompts")
}

fn prompt_state(row: &Row<'_>) -> rusqlite::Result<WaitState> {
    let answer: Option<PromptAnswer> = row.get("answer")?;
    let answered_by: Option<String> = row.get("answered_by")?;
    let stopped_by: Option<String> = row.get("stopped_by")?;
    Ok(match answer {
        None => WaitState::Waiting,
        Some(PromptAnswer::Allowed | PromptAnswer::Denied) => answered_by
            .map(|by| WaitState::AnsweredBy(PersonId(by)))
            .unwrap_or(WaitState::Answered),
        Some(PromptAnswer::Stopped) => stopped_by
            .or(answered_by)
            .map(|by| WaitState::TurnStopped(PersonId(by)))
            .unwrap_or(WaitState::TurnEnded),
        Some(PromptAnswer::Withdrawn | PromptAnswer::Timeout | PromptAnswer::TurnEnded) => {
            WaitState::TurnEnded
        }
    })
}
