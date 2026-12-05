//! Place labels for a batch of inbox items: one query per record kind, never one per item.

use std::collections::{BTreeSet, HashMap};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::super::comments::records::anchors_of_threads;
use super::super::sql::select_rows;
use crate::plan_server::wire::inbox::{InboxItem, Place};

const QUOTE_CHARS: usize = 80;

pub(super) struct Labels {
    chats: HashMap<String, String>,
    // The first anchor of a thread in each document.
    quotes: HashMap<(String, String), String>,
}

impl Labels {
    pub(super) fn load(conn: &Connection, items: &[InboxItem]) -> Result<Self> {
        let mut chats = BTreeSet::new();
        let mut threads = BTreeSet::new();
        for item in items {
            match &item.place {
                Place::Chat { chat, .. } | Place::Room { chat, .. } => {
                    chats.insert(chat.as_str());
                }
                Place::Thread { thread, .. } => {
                    threads.insert(thread.as_str());
                }
                _ => {}
            }
        }
        Ok(Self {
            chats: chat_names(conn, &chats.into_iter().collect::<Vec<_>>())?,
            quotes: thread_quotes(conn, &threads.into_iter().collect::<Vec<_>>())?,
        })
    }

    pub(super) fn of(&self, place: &Place) -> Option<String> {
        match place {
            Place::Chat { chat, .. } | Place::Room { chat, .. } => self.chats.get(chat).cloned(),
            Place::Thread { thread, doc_path } => self
                .quotes
                .get(&(thread.clone(), doc_path.clone()))
                .filter(|quote| !quote.is_empty())
                .cloned(),
            _ => None,
        }
    }
}

fn chat_names(conn: &Connection, ids: &[&str]) -> Result<HashMap<String, String>> {
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let names = select_rows(
        conn,
        "SELECT id, name FROM chats WHERE id IN (SELECT value FROM json_each(?1))",
        [serde_json::to_string(ids).context("encode chat ids")?],
        |row| Ok((row.get::<_, String>("id")?, row.get::<_, String>("name")?)),
    )
    .context("read chat names for inbox labels")?;
    Ok(names.into_iter().collect())
}

fn thread_quotes(conn: &Connection, ids: &[&str]) -> Result<HashMap<(String, String), String>> {
    let mut quotes = HashMap::new();
    if ids.is_empty() {
        return Ok(quotes);
    }
    for anchor in anchors_of_threads(conn, ids)? {
        let quote = anchor
            .quote
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        quotes
            .entry((anchor.thread, anchor.doc_path))
            .or_insert_with(|| quote.chars().take(QUOTE_CHARS).collect());
    }
    Ok(quotes)
}
