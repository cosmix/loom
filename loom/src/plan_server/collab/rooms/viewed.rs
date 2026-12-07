//! Decide which messages carry the page their author was reading.
//!
//! A message to Claude offers that page (`MessageRow::viewed_json`). The chat's session is
//! given a page once: a later message carries it again only when its text changed or the
//! session was replaced. The answer is derived from the rows, so the delivered text and the
//! chips every member sees agree.

use std::collections::HashMap;

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::records::{messages, ChatRecord, MessageRow, MessageState};
use crate::plan_session::attachments::Attachment;

/// The latest standing message that offered a path.
struct Offered {
    quote: String,
    /// The session the message was handed to.
    session: Option<String>,
    /// Still ahead in the queue: it is delivered before any later message.
    pending: bool,
}

/// Reads a chat's messages in sequence order and answers, for each, the page it carries.
pub(super) struct Carried<'a> {
    session: Option<&'a str>,
    latest: HashMap<String, Offered>,
}

impl<'a> Carried<'a> {
    /// `session` is the chat's current session, which a message not yet handed over goes to.
    pub(super) fn new(session: Option<&'a str>) -> Self {
        Self {
            session,
            latest: HashMap::new(),
        }
    }

    pub(super) fn next(&mut self, row: &MessageRow) -> Result<Option<Attachment>> {
        let Some(json) = &row.viewed_json else {
            return Ok(None);
        };
        let viewed: Attachment = serde_json::from_str(json).context("read the viewed page")?;
        let session = row.bridge_session.as_deref().or(self.session);
        let given = self.latest.get(&viewed.path).is_some_and(|earlier| {
            earlier.quote == viewed.quote
                && (earlier.pending || (session.is_some() && earlier.session.as_deref() == session))
        });
        // A returned or withdrawn message gave Claude nothing.
        if !matches!(row.state, MessageState::Returned | MessageState::Withdrawn) {
            let offered = Offered {
                quote: viewed.quote.clone(),
                session: row.bridge_session.clone(),
                pending: row.bridge_session.is_none()
                    && matches!(
                        row.state,
                        MessageState::Queued | MessageState::WaitingForClaude
                    ),
            };
            self.latest.insert(viewed.path.clone(), offered);
        }
        Ok((!given).then_some(viewed))
    }
}

/// The page `message` carries to Claude, if any.
pub(super) fn carried(
    db: &Connection,
    room: &ChatRecord,
    message: &MessageRow,
) -> Result<Option<Attachment>> {
    let mut pages = Carried::new(room.session.as_deref());
    let mut page = None;
    for row in messages(db, &room.id)?
        .iter()
        .take_while(|row| row.seq <= message.seq)
    {
        page = pages.next(row)?;
    }
    Ok(page)
}

#[cfg(test)]
#[path = "tests_viewed.rs"]
mod tests;
