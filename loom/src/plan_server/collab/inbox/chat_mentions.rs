//! The unread chat mentions of one person, per chat, for the summary push.

use std::collections::HashMap;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OptionalExtension};

use super::{derive, records};
use crate::plan_server::collab::sql::select_rows;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::Records;
use crate::plan_server::wire::inbox::{ChatMention, InboxItem, ItemKind, Place};

/// One entry per unread chat-mention group in `items` (already filtered for the person).
/// The group's item keeps only the newest actor, so the authors come from the records.
pub fn of(ctx: &PlanContext, person: &PersonId, items: &[InboxItem]) -> Result<Vec<ChatMention>> {
    let groups: Vec<(&InboxItem, &str)> = items
        .iter()
        .filter(|item| item.unread && item.kind == ItemKind::Mention)
        .filter_map(|item| match &item.place {
            Place::Chat { chat, .. } => Some((item, chat.as_str())),
            _ => None,
        })
        .collect();
    if groups.is_empty() {
        return Ok(Vec::new());
    }
    let store = Records::of(ctx).context("Inbox requires hosted mode.")?;
    store.read(|conn| entries(conn, person, &groups))
}

fn entries(
    conn: &Connection,
    person: &PersonId,
    groups: &[(&InboxItem, &str)],
) -> Result<Vec<ChatMention>> {
    let reads: HashMap<String, DateTime<Utc>> = records::reads(conn, person)?
        .into_iter()
        .filter_map(|row| Some((row.item_key, derive::timestamp(&row.read_at?).ok()?)))
        .collect();
    let mut mentions = Vec::new();
    for &(item, chat) in groups {
        // A chat whose row is gone has nothing to summarize; the rest still push.
        let Some(title) = title(conn, chat)? else {
            continue;
        };
        let since = reads.get(&item.key).copied();
        mentions.push(ChatMention {
            feature: item.feature.clone().unwrap_or_default(),
            chat: chat.to_owned(),
            title,
            count: item.count,
            authors: authors(conn, person, chat, since)?,
            at: item.at.clone(),
        });
    }
    Ok(mentions)
}

fn title(conn: &Connection, chat: &str) -> Result<Option<String>> {
    conn.query_row("SELECT name FROM chats WHERE id = ?1", [chat], |row| {
        row.get(0)
    })
    .optional()
    .context("read chat title for the mention summary")
}

/// Display names of the people whose mentions of `person` in `chat` arrived after `since`,
/// oldest first, each once.
fn authors(
    conn: &Connection,
    person: &PersonId,
    chat: &str,
    since: Option<DateTime<Utc>>,
) -> Result<Vec<String>> {
    let rows = select_rows(
        conn,
        "SELECT COALESCE(p.display_name, m.author) AS name, m.at
         FROM chat_mentions x JOIN chat_messages m ON m.id = x.message
         LEFT JOIN people p ON p.id = m.author
         WHERE x.person = ?1 AND m.chat = ?2 AND m.author <> ?1
           AND m.state NOT IN ('withdrawn', 'returned')
         ORDER BY m.rowid",
        [&person.0, chat],
        |row| Ok((row.get::<_, String>("name")?, row.get::<_, String>("at")?)),
    )
    .context("read chat mention authors")?;
    let mut names: Vec<String> = Vec::new();
    for (name, at) in rows {
        if since.is_none_or(|read| derive::timestamp(&at).is_ok_and(|at| at > read))
            && !names.contains(&name)
        {
            names.push(name);
        }
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::records::schema::all_parts;
    fn group(chat: &str) -> InboxItem {
        InboxItem {
            key: format!("chat:{chat}"),
            feature: Some("f".into()),
            kind: ItemKind::Mention,
            actor: None,
            place: Place::Chat {
                chat: chat.into(),
                message: "m".into(),
            },
            count: 1,
            excerpt: String::new(),
            at: "2026-12-05T10:00:00Z".into(),
            unread: true,
            waiting: None,
        }
    }

    #[test]
    fn test_a_missing_chat_row_is_skipped_not_fatal() {
        let dir = tempfile::tempdir().expect("temp dir");
        let store = Records::open(dir.path(), &all_parts()).expect("open store");
        store
            .write(|tx| {
                tx.execute(
                    "INSERT INTO chats (id, feature, name, started_by, started_at, state)
                     VALUES ('kept', 'f', 'Kept', 'ada', '2026-12-05T09:00:00Z', 'idle')",
                    [],
                )?;
                anyhow::Ok(())
            })
            .expect("insert chat");
        let (gone, kept) = (group("gone"), group("kept"));
        let found = store
            .read(|conn| {
                entries(
                    conn,
                    &PersonId("bea".into()),
                    &[(&gone, "gone"), (&kept, "kept")],
                )
            })
            .expect("summary survives a missing chat");
        let titles: Vec<&str> = found.iter().map(|m| m.title.as_str()).collect();
        assert_eq!(titles, ["Kept"]);
    }
}
