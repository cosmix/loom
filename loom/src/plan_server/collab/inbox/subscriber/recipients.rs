use std::collections::HashSet;

use anyhow::{Context, Result};
use rusqlite::{params, Connection};

use super::super::derive;
use crate::plan_server::collab::events::{CollabEvent, CollabKind};
use crate::plan_server::collab::sql::select_rows;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::wire::inbox::{InboxItem, ItemKind, Place};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(super) enum Source {
    Message { chat: String, message: String },
    Room(String),
    Thread(String),
    Review { feature: String, key: String },
}

impl Source {
    pub(super) fn of_event(event: &CollabEvent) -> Option<Self> {
        Some(match &event.kind {
            CollabKind::ChatMessage { chat, message } => Self::Message {
                chat: chat.clone(),
                message: message.clone(),
            },
            CollabKind::RoomChanged { chat } => Self::Room(chat.clone()),
            CollabKind::Comment { thread } => Self::Thread(thread.clone()),
            CollabKind::Review { doc_key } => Self::Review {
                feature: event.feature.clone(),
                key: doc_key.clone(),
            },
            CollabKind::PromptOpened { .. } | CollabKind::PromptClosed { .. } => return None,
        })
    }

    /// The places behind a person's items. A review panel is keyed by the document key stored
    /// with its rows: a rename moves `doc_path` and keeps the key (plan 3 D10).
    pub(super) fn of_items(ctx: &PlanContext, items: &[InboxItem]) -> Result<HashSet<Self>> {
        let mut sources = HashSet::new();
        let mut requests = Vec::new();
        for item in items {
            match (&item.place, item.kind) {
                (Place::Chat { chat, .. }, _) => {
                    sources.insert(Self::Room(chat.clone()));
                }
                (Place::Thread { thread, .. }, _) => {
                    sources.insert(Self::Thread(thread.clone()));
                }
                (Place::ReviewPanel { .. }, ItemKind::ReviewRequest) => requests.push(item),
                (Place::ReviewPanel { .. }, kind) => {
                    // Answers are grouped by `<kind>:<document key>`.
                    let key = item
                        .key
                        .strip_prefix(kind.as_str())
                        .and_then(|k| k.strip_prefix(':'));
                    if let (Some(feature), Some(key)) = (&item.feature, key) {
                        sources.insert(Self::Review {
                            feature: feature.clone(),
                            key: key.to_owned(),
                        });
                    }
                }
                _ => {}
            }
        }
        if !requests.is_empty() {
            let hosted = ctx.hosted().context("Inbox requires hosted mode.")?;
            sources.extend(
                hosted
                    .records
                    .read(|conn| request_sources(conn, &requests))?,
            );
        }
        Ok(sources)
    }

    pub(super) fn recipients(&self, ctx: &PlanContext) -> Result<Vec<PersonId>> {
        let hosted = ctx.hosted().context("Inbox requires hosted mode.")?;
        match self {
            Self::Message { chat, message } => hosted
                .records
                .read(|conn| chat_mentions(conn, chat, Some(message))),
            Self::Room(chat) => hosted.records.read(|conn| chat_mentions(conn, chat, None)),
            Self::Thread(thread) => hosted.records.read(|conn| thread_people(conn, thread)),
            Self::Review { feature, key } => review_people(ctx, feature, key),
        }
    }
}

fn chat_mentions(conn: &Connection, chat: &str, message: Option<&str>) -> Result<Vec<PersonId>> {
    select_rows(
        conn,
        "SELECT DISTINCT mention.value
         FROM chat_messages m, json_each(m.mentions_json) mention
         WHERE m.chat = ?1 AND mention.value <> m.author
           AND (m.id = ?2 OR (?2 IS NULL AND m.state IN ('withdrawn', 'returned')))",
        params![chat, message],
        |row| row.get(0).map(PersonId),
    )
    .context("resolve inbox chat mentions")
}

fn thread_people(conn: &Connection, thread: &str) -> Result<Vec<PersonId>> {
    select_rows(
        conn,
        "SELECT mention.value FROM comments c, json_each(c.mentions_json) mention
         WHERE c.thread = ?1 AND c.deleted = 0 AND mention.value <> c.author
         UNION
         SELECT t.created_by FROM comment_threads t WHERE t.id = ?1 AND EXISTS (
             SELECT 1 FROM comments c WHERE c.thread = t.id AND c.deleted = 0
               AND c.author <> t.created_by
         )
         UNION
         SELECT p.author FROM comments p WHERE p.thread = ?1 AND EXISTS (
             SELECT 1 FROM comments c WHERE c.thread = p.thread AND c.deleted = 0
               AND c.author <> p.author AND c.rowid > p.rowid
         )
         UNION
         SELECT c.author FROM suggestions s JOIN comments c ON c.id = s.comment
         WHERE s.thread = ?1 AND c.deleted = 0 AND s.answered_by <> c.author
           AND s.answered_at IS NOT NULL AND s.state IN ('accepted', 'rejected')",
        [thread],
        |row| row.get(0).map(PersonId),
    )
    .context("resolve inbox thread recipients")
}

fn review_people(ctx: &PlanContext, feature: &str, key: &str) -> Result<Vec<PersonId>> {
    let hosted = ctx.hosted().context("Inbox requires hosted mode.")?;
    let include_owners = hosted.config.provider.is_some();
    let (mut people, fallback) = hosted.records.read(|conn| {
        let people = review_participants(conn, feature, key, include_owners)?;
        let fallback = if include_owners {
            unowned_reviewers(conn, feature, key)?
        } else {
            (0, None)
        };
        Ok::<_, anyhow::Error>((people, fallback))
    })?;
    let (reviewers, first) = fallback;
    if reviewers > 0 {
        // A single reviewer cannot receive an item for their own answers.
        people.extend(
            derive::superowners(ctx)?
                .into_iter()
                .filter(|person| reviewers > 1 || first.as_deref() != Some(person.0.as_str())),
        );
    }
    Ok(people)
}

fn review_participants(
    conn: &Connection,
    feature: &str,
    key: &str,
    include_owners: bool,
) -> Result<Vec<PersonId>> {
    select_rows(
        conn,
        "SELECT r.reviewer FROM review_requests r
         WHERE r.feature = ?1 AND r.doc_key = ?2 AND r.requested_by <> r.reviewer
         UNION
         SELECT r.requested_by FROM review_requests r JOIN review_answers a
             ON a.request = r.id AND a.feature = r.feature AND a.reviewer = r.reviewer
         WHERE a.feature = ?1 AND a.doc_key = ?2 AND a.reviewer <> r.requested_by
         UNION
         SELECT g.person_id FROM role_grants g WHERE ?3 AND g.feature = ?1 AND g.role = 'owner'
           AND EXISTS (SELECT 1 FROM review_answers a WHERE a.feature = ?1 AND a.doc_key = ?2
                       AND a.request IS NULL AND a.reviewer <> g.person_id)",
        params![feature, key, include_owners],
        |row| row.get(0).map(PersonId),
    )
    .context("resolve inbox review recipients")
}

fn unowned_reviewers(conn: &Connection, feature: &str, key: &str) -> Result<(i64, Option<String>)> {
    conn.query_row(
        "SELECT COUNT(DISTINCT reviewer), MIN(reviewer) FROM review_answers
         WHERE feature = ?1 AND doc_key = ?2 AND request IS NULL
           AND NOT EXISTS (SELECT 1 FROM role_grants WHERE feature = ?1 AND role = 'owner')",
        params![feature, key],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
    .context("resolve unrequested reviews without feature owners")
}

/// Review requests are grouped by request id, so their document key comes from the request row.
pub(super) fn request_sources(conn: &Connection, items: &[&InboxItem]) -> Result<Vec<Source>> {
    let ids: Vec<&str> = items
        .iter()
        .filter_map(|item| item.key.strip_prefix("review_request:"))
        .collect();
    select_rows(
        conn,
        "SELECT feature, doc_key FROM review_requests
         WHERE id IN (SELECT value FROM json_each(?1))",
        [serde_json::to_string(&ids).context("encode review request ids")?],
        |row| {
            Ok(Source::Review {
                feature: row.get("feature")?,
                key: row.get("doc_key")?,
            })
        },
    )
    .context("resolve review request documents")
}
