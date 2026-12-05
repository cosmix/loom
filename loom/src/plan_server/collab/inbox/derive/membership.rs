use std::collections::{BTreeSet, HashSet};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::read_item;
use crate::plan_server::collab::sql::select_rows;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::hosted::membership::levels::{level_of_id, PlannerLevel};
use crate::plan_server::wire::inbox::{InboxItem, ItemKind, Place};

/// Resolve configured and stored superowners before taking the lock to derive inbox items.
pub fn superowners(ctx: &PlanContext) -> Result<Vec<PersonId>> {
    let Some(hosted) = ctx.hosted().filter(|h| h.config.provider.is_some()) else {
        return Ok(Vec::new());
    };
    let config = &hosted.config;
    let mut candidates: BTreeSet<_> = config.superowners.iter().cloned().map(PersonId).collect();
    let emails: HashSet<_> = if config.email_identifies() {
        config
            .superowners
            .iter()
            .map(|entry| entry.to_lowercase())
            .collect()
    } else {
        HashSet::new()
    };
    hosted
        .records
        .read(|conn| {
            candidates.extend(select_rows(
                conn,
                "SELECT person_id FROM levels",
                [],
                |row| row.get(0).map(PersonId),
            )?);
            if !emails.is_empty() {
                add_email_candidates(conn, &emails, &mut candidates)?;
            }
            Ok::<_, anyhow::Error>(())
        })
        .context("list inbox superowner candidates")?;

    // level_of_id takes the records lock itself, and decides which entries match the provider.
    candidates.retain(|id| level_of_id(ctx, id) == Some(PlannerLevel::Superowner));
    Ok(candidates.into_iter().collect())
}

fn add_email_candidates(
    conn: &Connection,
    emails: &HashSet<String>,
    candidates: &mut BTreeSet<PersonId>,
) -> Result<()> {
    // Match the Unicode case conversion used by the membership level check.
    let mut statement = conn.prepare("SELECT id, email FROM people WHERE email IS NOT NULL")?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let email: String = row.get(1)?;
        if emails.contains(&email.to_lowercase()) {
            candidates.insert(PersonId(row.get(0)?));
        }
    }
    Ok(())
}

/// Claiming an invitation rewrites its log row to the claimer even when the claim kept a higher
/// role, so a claimed row (one with an invitee) counts only while the claimer holds that role.
/// The invitee itself is never compared with the person.
pub(super) fn role_changes(conn: &Connection, person: &PersonId) -> Result<Vec<InboxItem>> {
    select_rows(
        conn,
        "SELECT l.feature, NULLIF(l.actor_id, 'system') AS actor, l.role AS excerpt, l.at
         FROM role_log l
         WHERE l.subject_kind = 'person' AND l.subject = ?1 AND l.actor_id <> ?1
           AND l.kind IN ('granted', 'role_changed')
           AND (l.invitee IS NULL OR EXISTS (
               SELECT 1 FROM role_grants g
               WHERE g.feature = l.feature AND g.person_id = ?1 AND g.role = l.role))
         ORDER BY l.id DESC",
        [&person.0],
        |row| {
            let feature: String = row.get("feature")?;
            read_item(row, ItemKind::RoleChange, Place::Feature, &feature)
        },
    )
    .context("derive personal role changes")
}

pub(super) fn level_changes(conn: &Connection, person: &PersonId) -> Result<Vec<InboxItem>> {
    select_rows(
        conn,
        "SELECT NULL AS feature, actor_id AS actor, COALESCE(level, 'no level') AS excerpt, at
         FROM level_log
         WHERE subject = ?1 AND actor_id <> ?1 AND actor_id <> 'system'
         ORDER BY id DESC",
        [&person.0],
        |row| read_item(row, ItemKind::LevelChange, Place::People, "people"),
    )
    .context("derive personal level changes")
}
