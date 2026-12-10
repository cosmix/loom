//! Validate an addressed message before committing it and acknowledge only committed rows.

use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::address::{classify, in_conversation, Addressing, Audience, Standing};
use super::compose::RoomLine;
use super::records::{self, ChatRecord, ChatState, MessageState, NewChat, NewMessage};
use super::{local, room, thread_lines, viewed, views};
use crate::plan_server::chat::offer_beside_chip;
use crate::plan_server::collab::inbox;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::{Action, FeatureRole};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::records::Records;
use crate::plan_server::uploads;
use crate::plan_server::wire::chat::{MessageView, RoomFrame, ThreadRef};
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_session::attachments::{
    format_message, Attachment, AttachmentInput, AttachmentKind, DocumentAttachmentInput,
    MAX_ATTACHMENTS,
};
use crate::plan_session::input::{check_delivered, sanitize, InputRefusal};

mod budget;
mod mention;
mod page;

pub(super) use mention::mentioned;
pub use mention::mentions;

pub(super) struct Post {
    pub chat: Option<String>,
    pub feature: String,
    pub plan: Option<String>,
    pub offer: Option<String>,
    pub client_id: String,
    pub text: String,
    pub attachments: Vec<AttachmentInput>,
    pub threads: Vec<ThreadRef>,
    pub mentions: Vec<PersonId>,
    pub viewed: Option<Box<DocumentAttachmentInput>>,
}

/// A validated message and the viewed page it offers Claude, as stored JSON.
struct Prepared {
    message: NewMessage,
    page: Option<String>,
}

impl Post {
    /// A findings chip decides a new chat: the offer beside it is neither checked nor kept.
    fn drop_offer_beside_chip(&mut self) {
        let chip = self
            .attachments
            .iter()
            .any(|input| matches!(input, AttachmentInput::Findings(_)));
        self.offer = offer_beside_chip(self.offer.take(), chip);
    }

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

    /// An offer opening may say nothing; any other message needs words or an attachment.
    fn refuse_empty(&self, text: &str, attachments: &[Attachment]) -> Result<()> {
        let offer_only = self.chat.is_none() && self.offer.is_some() && text.is_empty();
        if text.trim().is_empty() && attachments.is_empty() && !offer_only {
            bail!(InputRefusal::Empty);
        }
        Ok(())
    }

    fn prepare(
        &mut self,
        ctx: &PlanContext,
        store: &Records,
        person: &Person,
        grant: &Authorized,
        chat: Option<&ChatRecord>,
    ) -> Result<Prepared> {
        let attachments = self.attachments(ctx, store, &person.id)?;
        let text = sanitize(&self.text);
        let (to_claude, note) = match &grant.addressing {
            Addressing::ToClaude => (true, None),
            Addressing::ToPeople { note } => (false, note.clone()),
        };
        self.refuse_empty(&text, &attachments)?;
        let page = if to_claude {
            let line = RoomLine {
                from: person.display_name.clone(),
                to_claude,
                text: text.clone(),
            };
            self.sized_for_claude(ctx, chat, &line, &attachments)?
        } else {
            check_delivered(&format_message(&text, &attachments))?;
            None
        };
        let picked = mentioned(ctx, store, &self.feature, &text, &self.mentions)?;
        let message = NewMessage {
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
        };
        Ok(Prepared { message, page })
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
    prepared: Prepared,
    author: PersonView,
) -> Result<Stored> {
    let Prepared { mut message, page } = prepared;
    if let Some((chat, id)) = accepted(tx, post, &message.author)? {
        return Ok(Stored::Repeat(chat, id));
    }
    if let Some(start) = start {
        message.chat = records::insert_chat(tx, start)?;
        if !message.to_claude {
            // No session until the first message that addresses Claude.
            records::set_chat_state(tx, &message.chat, ChatState::Idle)?;
        }
    }
    let chat = records::chat(tx, &message.chat)?.context("No feature here.")?;
    ensure!(chat.feature == message.feature, "No feature here.");
    // While a chat wraps up, people still talk in the room; only Claude stops taking messages.
    ensure!(
        !(message.to_claude && chat.state == ChatState::WrappingUp),
        "This chat is ending"
    );
    ensure!(chat.state != ChatState::Ended, "This chat has ended");
    message.feature.clone_from(&chat.feature);
    // Stamped under the records lock, so stamp order equals commit order and an inbox read
    // mark taken while this post was validated cannot cover it.
    message.at = chrono::Utc::now().to_rfc3339();
    let mut row = records::insert_message(tx, &message)?;
    if let Some(page) = page {
        records::set_message_viewed(tx, &row.id, &page)?;
        row.viewed_json = Some(page);
    }
    let carried = viewed::carried(tx, &chat, &row)?;
    Ok(Stored::New(Box::new(views::message(row, author, carried)?)))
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

/// What the room says about the post before its words are read (`address::Standing`).
fn standing(
    store: &Records,
    person: &Person,
    post: &Post,
    chat: Option<&ChatRecord>,
) -> Result<Standing> {
    let Some(chat) = chat else {
        // A new chat has one person in it: its opening is for Claude, as an offer's is.
        return Ok(if post.offer.is_some() {
            Standing::Offer
        } else {
            Standing::WithClaude
        });
    };
    // While a chat wraps up Claude takes no messages, so an untagged one is for the people.
    if chat.state == ChatState::WrappingUp {
        return Ok(Standing::AmongPeople);
    }
    let rows = store.read(|db| records::messages(db, &chat.id))?;
    let said = rows
        .iter()
        .filter(|row| !matches!(row.state, MessageState::Returned | MessageState::Withdrawn))
        .map(|row| (&row.author, row.to_claude));
    Ok(if in_conversation(said, &person.id) {
        Standing::WithClaude
    } else {
        Standing::AmongPeople
    })
}

fn authorize(
    ctx: &PlanContext,
    store: &Records,
    person: &Person,
    post: &Post,
    chat: Option<&ChatRecord>,
) -> Result<Authorized> {
    let role = ctx
        .access()
        .role_of(person, &post.feature)
        .context("No feature here.")?;
    ensure!(
        post.threads.is_empty() || role >= FeatureRole::Editor,
        thread_lines::PostRefusal::RoleTooLow
    );
    let standing = match standing(store, person, post, chat)? {
        // Nobody can answer, so an untagged message is for the people. An explicit address
        // still meets `refuse_claude` below.
        Standing::WithClaude if ctx.is_hosted() && ctx.refuse_claude().is_err() => {
            Standing::AmongPeople
        }
        other => other,
    };
    let audience = match ctx.is_hosted() {
        true => Audience::People,
        false => Audience::ClaudeOnly,
    };
    let addressing = classify(&post.text, standing, role, audience);
    let start = if post.chat.is_none() {
        room::require(ctx, person, &post.feature, Action::StartChat)?;
        let now = chrono::Utc::now().to_rfc3339();
        Some(post.start(ctx, person, &now)?)
    } else {
        None
    };
    if addressing == Addressing::ToClaude {
        room::require(ctx, person, &post.feature, Action::AddressClaude)?;
        ctx.refuse_claude().map_err(anyhow::Error::msg)?;
    }
    Ok(Authorized { addressing, start })
}

/// A mentioned person who has the chat open reads the message as it arrives: mark their
/// mention group read before the event reaches the inbox, so no badge flashes for it.
fn read_by_present(ctx: &PlanContext, store: &Records, message: &MessageView, mentions: &str) {
    let present = room::reading(ctx, &message.chat);
    let Ok(mentioned) = serde_json::from_str::<Vec<PersonId>>(mentions) else {
        return;
    };
    let reading: Vec<_> = mentioned
        .iter()
        .filter(|id| **id != PersonId(message.author.id.clone()))
        .filter(|id| present.contains(&id.0))
        .collect();
    if reading.is_empty() {
        return;
    }
    let feature = crate::plan_server::chat::scope::room_feature(ctx, &message.chat);
    let marked = store.write(|tx| -> Result<_> {
        for id in reading {
            inbox::read::mark_chat_read(
                tx,
                id,
                feature.as_deref().unwrap_or_default(),
                &message.chat,
            )?;
        }
        Ok(())
    });
    if let Err(error) = marked {
        tracing::warn!(%error, "could not mark an open chat's mention read");
    }
}

pub(super) fn post(
    ctx: &PlanContext,
    conn: &ConnCtx,
    person: &Person,
    mut post: Post,
) -> Result<Option<String>> {
    ctx.refuse_if_stopping().map_err(anyhow::Error::msg)?;
    let store = ctx
        .chat_records()
        .context("Room posts require a records store.")?;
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
    local::require_feature(ctx, &post.feature)?;
    post.drop_offer_beside_chip();
    if let Some((chat, id)) = store.read(|db| accepted(db, &post, &person.id))? {
        acknowledge(ctx, conn, chat, id, post.client_id);
        return Ok(None);
    }
    let grant = authorize(ctx, &store, person, &post, existing.as_ref())?;
    let prepared = post.prepare(ctx, &store, person, &grant, existing.as_ref())?;
    ctx.refuse_if_stopping().map_err(anyhow::Error::msg)?;
    let start = grant.start.as_ref();
    let mentions = prepared.message.mentions_json.clone();
    let stored = store.write(|tx| store_post(tx, &post, start, prepared, person.into()))?;
    match stored {
        Stored::New(message) => {
            read_by_present(ctx, &store, &message, &mentions);
            Ok(room::publish(ctx, conn, post, *message, person))
        }
        Stored::Repeat(chat, id) => {
            acknowledge(ctx, conn, chat, id, post.client_id);
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests;
