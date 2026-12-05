//! Validate an addressed message before committing it and acknowledge only committed rows.

use std::collections::HashSet;
use std::sync::PoisonError;

use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension, Transaction};

use super::address::{classify, Addressing};
use super::compose::{self, Delivery, RoomLine};
use super::opening::OpeningBudget;
use super::records::{self, ChatRecord, ChatState, MessageState, NewChat, NewMessage};
use super::{room, views};
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::Action;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::ids::ConnCtx;
use crate::plan_server::records::{people, Records};
use crate::plan_server::wire::chat::{MessageView, RoomFrame};
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_session::attachments::{
    format_message, resolve, Attachment, DocumentAttachmentInput, MAX_ATTACHMENTS,
};
use crate::plan_session::commands::CommandTable;
use crate::plan_session::input::{
    check_alone, check_delivered, check_send, sanitize, InputRefusal,
};

pub(super) struct Post {
    pub chat: Option<String>,
    pub feature: String,
    pub plan: Option<String>,
    pub offer: Option<String>,
    pub client_id: String,
    pub text: String,
    pub attachments: Vec<DocumentAttachmentInput>,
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
    fn attachments(&mut self, ctx: &PlanContext) -> Result<Vec<Attachment>> {
        ensure!(
            self.attachments.len() <= MAX_ATTACHMENTS,
            InputRefusal::TooManyAttachments
        );
        let project = ctx.project();
        self.attachments
            .drain(..)
            .map(|input| Ok(resolve(&project, input)?))
            .collect()
    }

    fn check_budget(
        &self,
        ctx: &PlanContext,
        chat: Option<&ChatRecord>,
        line: &RoomLine,
        attachments: &[Attachment],
    ) -> Result<()> {
        let opening = match chat {
            Some(chat) => OpeningBudget::for_chat(ctx, chat)?,
            None => OpeningBudget::new(
                ctx,
                &self.feature,
                self.offer.as_deref(),
                ChatState::Starting,
            )?,
        };
        let block = format_message("", attachments);
        let block = block.strip_prefix("\n\n").unwrap_or(&block);
        match opening.delivery(&[], line, block) {
            Delivery::Slash(command) => {
                check_alone(&command, attachments.len())?;
                let table = ctx
                    .services()
                    .bridge()
                    .and_then(|b| b.command_cell(chat?.session.as_deref()?));
                if let Some(table) = table {
                    check_send(
                        &command,
                        &table.read().unwrap_or_else(PoisonError::into_inner),
                    )?;
                } else {
                    check_send(&command, &CommandTable::loading())?;
                }
            }
            Delivery::TooLong => {
                if !attachments.is_empty() {
                    if let Delivery::Slash(command) = compose::delivery(&[], line, "") {
                        check_alone(&command, attachments.len())?;
                    }
                }
                bail!("This message is too long for Claude.");
            }
            Delivery::Block(_) => {}
        }
        Ok(())
    }

    fn prepare(
        &mut self,
        ctx: &PlanContext,
        store: &Records,
        person: &Person,
        addressing: Addressing,
        chat: Option<&ChatRecord>,
        now: &str,
    ) -> Result<NewMessage> {
        let attachments = self.attachments(ctx)?;
        let text = sanitize(&self.text);
        let (to_claude, note) = match addressing {
            Addressing::ToClaude => (true, None),
            Addressing::ToPeople { note } => (false, note),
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
            at: now.into(),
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
    ensure!(chat.state != ChatState::WrappingUp, "This chat is ending");
    ensure!(chat.state != ChatState::Ended, "This chat has ended");
    message.feature = chat.feature;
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

fn authorize(
    ctx: &PlanContext,
    person: &Person,
    post: &Post,
    now: &str,
) -> Result<(Addressing, Option<NewChat>)> {
    let role = ctx
        .access()
        .role_of(person, &post.feature)
        .context("No feature here.")?;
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
    Ok((addressing, start))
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
    let (addressing, start) = authorize(ctx, person, &post, &now)?;
    let message = post.prepare(ctx, &store, person, addressing, existing.as_ref(), &now)?;
    ctx.refuse_if_stopping().map_err(anyhow::Error::msg)?;
    let stored = store.write(|tx| store_post(tx, &post, start.as_ref(), message, person.into()))?;
    match stored {
        Stored::New(message) => Ok(room::publish(ctx, conn, post, *message, person)),
        Stored::Repeat(chat, id) => {
            acknowledge(ctx, conn, chat, id, post.client_id);
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            at: "now".into(),
        };
        (start, message)
    }

    #[test]
    fn test_repeated_start_acknowledges_original_after_chat_ends() -> Result<()> {
        let dir = tempfile::TempDir::new()?;
        let store = Records::open(dir.path(), &[records::SCHEMA])?;
        let post = Post {
            chat: None,
            feature: "alpha".into(),
            plan: None,
            offer: None,
            client_id: "one".into(),
            text: "hello".into(),
            attachments: vec![],
            to_claude: true,
            mentions: vec![],
        };
        let person = PersonView {
            id: "ada".into(),
            display_name: "Ada".into(),
            email: None,
            avatar: None,
        };
        let (start, message) = opening(&post, &person);
        let send = || {
            store.write(|tx| store_post(tx, &post, Some(&start), message.clone(), person.clone()))
        };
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
}
