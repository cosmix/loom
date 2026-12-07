//! Reserve the queue head and compose the conversation sent to the bridge.
use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, Transaction};

use super::compose::{Delivery, RoomLine};
use super::opening::OpeningBudget;
use super::queue::{return_text, ReturnedText};
use super::records::{
    chat, messages, queued, set_message_state, turns, ChatRecord, ChatState, MessageRow,
    MessageState,
};
use super::viewed;
use super::worker::now;
use crate::plan_session::{
    attachments::{format_message, without_file_paths, Attachment},
    model::Item,
};

pub(super) struct Head {
    pub chat: ChatRecord,
    pub message: MessageRow,
    /// What Claude receives: the attachment block names each file's absolute path.
    pub text: String,
    /// The chips of the sent item every room member sees: never a file's path.
    pub attachments: Vec<Attachment>,
}

fn line(db: &Connection, message: &MessageRow) -> Result<RoomLine> {
    let name = db
        .query_row(
            "SELECT display_name FROM people WHERE id=?1",
            [&message.author.0],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(|| message.author.0.clone());
    Ok(RoomLine {
        from: name,
        text: message.text.clone(),
        to_claude: message.to_claude,
    })
}

fn history(db: &Connection, room: &ChatRecord, head: &MessageRow) -> Result<Vec<RoomLine>> {
    let messages = messages(db, &room.id)?;
    let previous = messages
        .iter()
        .filter(|m| m.turn.is_some())
        .map(|m| m.seq)
        .max()
        .unwrap_or(0);
    let mut lines = Vec::new();
    for row in messages.iter().take_while(|m| m.seq < head.seq) {
        if matches!(row.state, MessageState::Returned | MessageState::Withdrawn) {
            continue;
        }
        if room.session.is_some() && row.seq <= previous {
            continue;
        }
        lines.push((row.at.clone(), line(db, row)?));
    }
    if room.session.is_none() {
        // A background turn has no addressed message to attach its final reply to.
        lines.extend(final_replies(db, &room.id)?);
        lines.sort_by(|(a, _), (b, _)| a.cmp(b));
    }
    Ok(lines.into_iter().map(|(_, line)| line).collect())
}

fn final_replies(db: &Connection, chat: &str) -> Result<Vec<(String, RoomLine)>> {
    let mut replies = Vec::new();
    for turn in turns(db, chat)? {
        let items: Vec<Item> =
            serde_json::from_str(&turn.items_json).context("read recorded turn items")?;
        if let Some(text) = items.into_iter().rev().find_map(|i| match i {
            Item::Text { markdown, .. } => Some(markdown),
            _ => None,
        }) {
            let at = turn.ended_at.unwrap_or(turn.started_at);
            let line = RoomLine {
                from: "Claude".into(),
                text,
                to_claude: false,
            };
            replies.push((at, line));
        }
    }
    Ok(replies)
}

fn compose_head(
    db: &Connection,
    chat: &ChatRecord,
    message: &MessageRow,
    opening: &OpeningBudget,
) -> Result<Option<(String, Vec<Attachment>)>> {
    let lines = history(db, chat, message)?;
    let mut attachments: Vec<Attachment> = serde_json::from_str(&message.attachments_json)?;
    attachments.extend(viewed::carried(db, chat, message)?);
    let block = format_message("", &attachments);
    let block = block.strip_prefix("\n\n").unwrap_or(&block);
    let text = match opening.delivery(&lines, &line(db, message)?, block) {
        Delivery::Slash(command) => command,
        Delivery::Block(block) => format_message(&block, &attachments),
        Delivery::TooLong => return Ok(None),
    };
    // The bridge broadcasts these chips in the sent item and the turn records them.
    Ok(Some((text, without_file_paths(attachments))))
}

pub(super) fn reserve(
    tx: &Transaction<'_>,
    id: &str,
    opening: &OpeningBudget,
) -> Result<(Option<Head>, Vec<ReturnedText>)> {
    let room = chat(tx, id)?.context("No feature here.")?;
    if matches!(room.state, ChatState::Ended | ChatState::WrappingUp) {
        return Ok((None, Vec::new()));
    }
    let busy: bool = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM chat_turns WHERE chat=?1 AND outcome='running')
        OR EXISTS(SELECT 1 FROM chat_messages WHERE chat=?1 AND (state='waiting_for_claude'
        OR (state='delivered' AND turn IS NULL AND bridge_session IS NOT NULL)))",
        [id],
        |r| r.get(0),
    )?;
    if busy {
        return Ok((None, Vec::new()));
    }
    let mut returned = Vec::new();
    for message in queued(tx, id)? {
        if let Some((text, attachments)) = compose_head(tx, &room, &message, opening)? {
            set_message_state(tx, id, &message.id, MessageState::WaitingForClaude)?;
            let head = Head {
                chat: room,
                message,
                text,
                attachments,
            };
            return Ok((Some(head), returned));
        }
        returned.push(return_text(tx, &room.feature, message, &now())?);
    }
    Ok((None, returned))
}
