//! Validate an addressed message before committing it and acknowledge only committed rows.

use std::collections::HashSet;

use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::address::{classify, Addressing};
use super::compose::RoomLine;
use super::records::{self, ChatRecord, ChatState, MessageState, NewChat, NewMessage};
use super::{room, thread_lines, views};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{Action, FeatureRole};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::records::{people, Records};
use crate::plan_server::uploads;
use crate::plan_server::wire::chat::{MessageView, RoomFrame, ThreadRef};
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_session::attachments::{
    format_message, Attachment, AttachmentInput, AttachmentKind, MAX_ATTACHMENTS,
};
use crate::plan_session::input::{check_delivered, sanitize, InputRefusal};

mod budget;

pub(super) struct Post {
    pub chat: Option<String>,
    pub feature: String,
    pub plan: Option<String>,
    pub offer: Option<String>,
    pub client_id: String,
    pub text: String,
    pub attachments: Vec<AttachmentInput>,
    pub threads: Vec<ThreadRef>,
    pub to_claude: bool,
    pub mentions: Vec<PersonId>,
}

pub fn mentions(text: &str, picked: &[PersonId], people: &[PersonView]) -> Vec<PersonId> {
    let mut seen = HashSet::new();
    picked
        .iter()
        .filter(|id| {
            people
                .iter()
                .any(|person| person.id == id.0 && named(text, &person.display_name))
                && seen.insert(&id.0)
        })
        .cloned()
        .collect()
}

fn word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn named(text: &str, name: &str) -> bool {
    !name.is_empty()
        && text.match_indices('@').any(|(i, _)| {
            !text[..i].chars().next_back().is_some_and(word)
                && text[i + 1..]
                    .strip_prefix(name)
                    .is_some_and(|tail| !tail.chars().next().is_some_and(word))
        })
}

fn mentioned(store: &Records, text: &str, picked: &[PersonId]) -> Result<Vec<PersonId>> {
    let mut candidates = Vec::new();
    let mut queried = HashSet::new();
    for person in people::get_many(store, picked)? {
        if named(text, &person.display_name) && queried.insert(person.display_name.clone()) {
            candidates.extend(
                people::suggest(store, &person.display_name, usize::MAX)?
                    .iter()
                    .map(PersonView::from),
            );
        }
    }
    Ok(mentions(text, picked, &candidates))
}

impl Post {
    /// `authorize` has already refused threads from anyone below Editor, by the session's role.
    fn attachments(
        &mut self,
        ctx: &PlanContext,
        store: &Records,
        author: &PersonId,
    ) -> Result<Vec<Attachment>> {
        ensure!(
            self.attachments.len() <= MAX_ATTACHMENTS,
            InputRefusal::TooManyAttachments
        );
        let project = ctx.project();
        let mut attachments = self
            .attachments
            .drain(..)
            .map(|input| uploads::resolve_for(ctx, &project, input, Some(author)))
            .collect::<Result<Vec<_>, _>>()?;
        if !self.threads.is_empty() {
            // A file's quote is never delivered (format_message), so a thread appended to it
            // would be accepted and silently never reach Claude.
            ensure!(
                self.threads.iter().all(|reference| attachments
                    .get(reference.attachment)
                    .is_none_or(|a| a.kind != AttachmentKind::File)),
                thread_lines::PostRefusal::InvalidAttachment
            );
            store.read(|db| {
                thread_lines::append_authorized(db, &self.feature, &mut attachments, &self.threads)
            })?;
        }
        Ok(attachments)
    }

    fn prepare(
        &mut self,
        ctx: &PlanContext,
        store: &Records,
        person: &Person,
        grant: &Authorized,
        chat: Option<&ChatRecord>,
    ) -> Result<NewMessage> {
        let attachments = self.attachments(ctx, store, &person.id)?;
        let text = sanitize(&self.text);
        let (to_claude, note) = match &grant.addressing {
            Addressing::ToClaude => (true, None),
            Addressing::ToPeople { note } => (false, note.clone()),
        };
        let offer_only = self.chat.is_none() && self.offer.is_some() && text.is_empty();
        if text.trim().is_empty() && attachments.is_empty() && !offer_only {
            bail!(InputRefusal::Empty);
        }
        if to_claude {
            let line = RoomLine {
                from: person.display_name.clone(),
                to_claude,
                text: text.clone(),
            };
            self.check_budget(ctx, chat, &line, &attachments)?;
        } else {
            check_delivered(&format_message(&text, &attachments))?;
        }
        let picked = mentioned(store, &text, &self.mentions)?;
        Ok(NewMessage {
            chat: self.chat.clone().unwrap_or_default(),
            feature: self.feature.clone(),
            author: person.id.clone(),
            client_id: self.client_id.clone(),
            text,
            attachments_json: serde_json::to_string(&attachments)
                .context("encode room attachments")?,
            to_claude,
            mentions_json: serde_json::to_string(&picked).context("encode mentions")?,
            note,
            state: if to_claude {
                MessageState::Queued
            } else {
                MessageState::Posted
            },
            // store_post stamps it under the records lock.
            at: String::new(),
        })
    }
}

// Both checks use the same retry keys as the unique constraints. The second runs under
// the insert transaction in case another connection accepted this request during validation.
fn accepted(db: &Connection, post: &Post, author: &PersonId) -> Result<Option<(String, String)>> {
    db.query_row(
        "SELECT m.chat, m.id FROM chat_messages m JOIN chats c ON c.id = m.chat
        WHERE m.author = ?1 AND m.client_id = ?2 AND (m.chat = ?3 OR
        (?3 IS NULL AND c.feature = ?4 AND c.started_by = ?1 AND c.start_client_id = ?2))",
        params![author.0, post.client_id, post.chat, post.feature],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .optional()
    .context("find accepted room post")
}

enum Stored {
    Repeat(String, String),
    New(Box<MessageView>),
}

fn store_post(
    tx: &Transaction<'_>,
    post: &Post,
    start: Option<&NewChat>,
    mut message: NewMessage,
    author: PersonView,
) -> Result<Stored> {
    if let Some((chat, id)) = accepted(tx, post, &message.author)? {
        return Ok(Stored::Repeat(chat, id));
    }
    if let Some(start) = start {
        message.chat = records::insert_chat(tx, start)?;
    }
    let chat = records::chat(tx, &message.chat)?.context("No feature here.")?;
    ensure!(chat.feature == message.feature, "No feature here.");
    // While a chat wraps up, people still talk in the room; only Claude stops taking messages.
    ensure!(
        !(message.to_claude && chat.state == ChatState::WrappingUp),
        "This chat is ending"
    );
    ensure!(chat.state != ChatState::Ended, "This chat has ended");
    message.feature = chat.feature;
    // Stamped under the records lock, so stamp order equals commit order and an inbox read
    // mark taken while this post was validated cannot cover it.
    message.at = chrono::Utc::now().to_rfc3339();
    let row = records::insert_message(tx, &message)?;
    Ok(Stored::New(Box::new(views::message(row, author)?)))
}

pub(super) fn acknowledge(
    ctx: &PlanContext,
    conn: &ConnCtx,
    chat: String,
    id: String,
    client_id: String,
) {
    room::direct(
        ctx,
        conn.id,
        RoomFrame::Accepted {
            chat,
            client_id,
            id,
        },
    );
}

/// What the sender may do with this post, decided before it is validated and stored.
struct Authorized {
    addressing: Addressing,
    start: Option<NewChat>,
}

fn authorize(ctx: &PlanContext, person: &Person, post: &Post, now: &str) -> Result<Authorized> {
    let role = ctx
        .access()
        .role_of(person, &post.feature)
        .context("No feature here.")?;
    ensure!(
        post.threads.is_empty() || role >= FeatureRole::Editor,
        thread_lines::PostRefusal::RoleTooLow
    );
    let addressing = classify(&post.text, post.to_claude || post.chat.is_none(), role);
    let start = if post.chat.is_none() {
        room::require(ctx, person, &post.feature, Action::StartChat)?;
        ctx.refuse_claude().map_err(anyhow::Error::msg)?;
        Some(post.start(ctx, person, now)?)
    } else {
        None
    };
    if addressing == Addressing::ToClaude {
        room::require(ctx, person, &post.feature, Action::AddressClaude)?;
        ctx.refuse_claude().map_err(anyhow::Error::msg)?;
    }
    Ok(Authorized { addressing, start })
}

pub(super) fn post(
    ctx: &PlanContext,
    conn: &ConnCtx,
    person: &Person,
    mut post: Post,
) -> Result<Option<String>> {
    ctx.refuse_if_stopping().map_err(anyhow::Error::msg)?;
    let store = Records::of(ctx).context("Room posts require a hosted planner.")?;
    let existing = if let Some(chat) = &post.chat {
        let row = store
            .read(|db| records::chat(db, chat))?
            .context("No feature here.")?;
        post.feature.clone_from(&row.feature);
        Some(row)
    } else {
        None
    };
    room::require(ctx, person, &post.feature, Action::PostToPeople)?;
    if let Some((chat, id)) = store.read(|db| accepted(db, &post, &person.id))? {
        acknowledge(ctx, conn, chat, id, post.client_id);
        return Ok(None);
    }
    let now = chrono::Utc::now().to_rfc3339();
    let grant = authorize(ctx, person, &post, &now)?;
    let message = post.prepare(ctx, &store, person, &grant, existing.as_ref())?;
    ctx.refuse_if_stopping().map_err(anyhow::Error::msg)?;
    let start = grant.start.as_ref();
    let stored = store.write(|tx| store_post(tx, &post, start, message, person.into()))?;
    match stored {
        Stored::New(message) => Ok(room::publish(ctx, conn, post, *message, person)),
        Stored::Repeat(chat, id) => {
            acknowledge(ctx, conn, chat, id, post.client_id);
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests;
