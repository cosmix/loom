use anyhow::{Context, Result};
use rusqlite::Connection;
use std::collections::BTreeSet;

pub(super) fn mentions_json(conn: &Connection, body: &str) -> Result<String> {
    if !body.contains('@') {
        return Ok("[]".to_owned());
    }
    let body = body.to_lowercase();
    let mut names = conn.prepare(
        "SELECT id, display_name FROM people WHERE display_name <> '' ORDER BY length(display_name) DESC, id",
    ).context("prepare comment mention lookup")?;
    let people = names
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?.to_lowercase(),
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()
        .context("read mention names")?;
    let mut ids = BTreeSet::new();
    for (at, _) in body.match_indices('@') {
        if body[..at].chars().next_back().is_some_and(word) {
            continue;
        }
        let tail = &body[at + 1..];
        if let Some((id, _)) = people.iter().find(|(_, name)| {
            tail.strip_prefix(name)
                .is_some_and(|rest| !rest.chars().next().is_some_and(word))
        }) {
            ids.insert(id);
        }
    }
    serde_json::to_string(&ids).context("encode comment mentions")
}

fn word(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}
