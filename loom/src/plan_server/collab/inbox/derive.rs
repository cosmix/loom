//! Derive a person's inbox from collaboration records and their saved read state.

mod discussion;
mod membership;
mod reviews;
mod rooms;

use std::collections::{hash_map::Entry, HashMap};
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, Row};

use super::records;
use crate::plan_server::collab::doc_key::live_path;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::Visible;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::wire::inbox::{InboxItem, ItemKind, Place, WaitState};

pub use membership::superowners;

/// Load visible items for a signed-in person. Resolve access and levels outside the records lock.
pub fn items_for_person(
    ctx: &PlanContext,
    person: &Person,
    now: DateTime<Utc>,
) -> Result<Vec<InboxItem>> {
    let hosted = ctx.hosted().context("Inbox requires hosted mode.")?;
    let period = hosted.config.inbox_read_period;
    let mut items = if hosted.config.provider.is_some() {
        let superowners = superowners(ctx)?;
        hosted
            .records
            .read(|conn| items_for(conn, &person.id, now, period, &superowners))?
    } else {
        // Everyone acts as owner on the open planner, so unrequested answers have no recipients.
        hosted
            .records
            .read(|conn| derive(conn, &person.id, now, period, None))?
    };
    let visible = ctx.access().visible(person);
    items.retain(|item| can_read(&visible, item));
    Ok(items)
}

fn can_read(visible: &Visible, item: &InboxItem) -> bool {
    match (item.feature.as_deref(), &item.place) {
        // Standalone threads and reviews use the records store's empty feature name.
        (Some(""), Place::Thread { doc_path, .. } | Place::ReviewPanel { doc_path }) => {
            live_path(Path::new(doc_path)).is_some_and(|path| visible.doc(path))
        }
        (Some(feature), _) => visible.feature(feature),
        (None, _) => true,
    }
}

/// Derive items from the store. Callers with a planner context use `items_for_person` for
/// feature visibility and the open planner's answer policy.
pub fn items_for(
    conn: &Connection,
    person: &PersonId,
    now: DateTime<Utc>,
    read_period: Duration,
    superowners: &[PersonId],
) -> Result<Vec<InboxItem>> {
    derive(conn, person, now, read_period, Some(superowners))
}

fn derive(
    conn: &Connection,
    person: &PersonId,
    now: DateTime<Utc>,
    read_period: Duration,
    superowners: Option<&[PersonId]>,
) -> Result<Vec<InboxItem>> {
    let mut items = discussion::comment_mentions(conn, person)?;
    items.extend(discussion::replies(conn, person)?);
    items.extend(discussion::decisions(conn, person)?);
    items.extend(rooms::mentions(conn, person)?);
    items.extend(rooms::prompts(conn, person)?);
    items.extend(reviews::requests(conn, person)?);
    items.extend(reviews::requested_answers(conn, person)?);
    if let Some(superowners) = superowners {
        items.extend(reviews::unrequested_answers(
            conn,
            person,
            superowners.contains(person),
        )?);
    }
    items.extend(membership::role_changes(conn, person)?);
    items.extend(membership::level_changes(conn, person)?);
    let reads = records::reads(conn, person)?
        .into_iter()
        .filter_map(|row| row.read_at.map(|at| (row.item_key, at)))
        .map(|(key, at)| Ok((key, timestamp(&at)?)))
        .collect::<Result<HashMap<_, _>>>()?;
    group(items, &reads, now, read_period)
}

fn timestamp(at: &str) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(at)
        .context("parse inbox timestamp")?
        .with_timezone(&Utc))
}

fn group(
    items: Vec<InboxItem>,
    reads: &HashMap<String, DateTime<Utc>>,
    now: DateTime<Utc>,
    read_period: Duration,
) -> Result<Vec<InboxItem>> {
    let mut groups = HashMap::new();
    for mut item in items {
        let at = timestamp(&item.at)?;
        if let Some(&read_at) = reads.get(&item.key) {
            item.unread = at > read_at;
            let expired = (now - read_at).to_std().is_ok_and(|age| age > read_period);
            if expired && !item.unread && item.waiting != Some(WaitState::Waiting) {
                continue;
            }
        }
        match groups.entry(item.key.clone()) {
            Entry::Vacant(slot) => {
                slot.insert((at, item));
            }
            Entry::Occupied(mut slot) => merge(slot.get_mut(), (at, item)),
        }
    }
    let mut items: Vec<_> = groups.into_values().collect();
    items.sort_unstable_by(|(a, left), (b, right)| b.cmp(a).then_with(|| left.key.cmp(&right.key)));
    Ok(items.into_iter().map(|(_, item)| item).collect())
}

fn merge(current: &mut (DateTime<Utc>, InboxItem), mut candidate: (DateTime<Utc>, InboxItem)) {
    // Once new events arrive, the count only covers the events since the last read.
    if candidate.1.unread != current.1.unread {
        if candidate.1.unread {
            *current = candidate;
        }
    } else if candidate.0 > current.0 {
        candidate.1.count = candidate.1.count.saturating_add(current.1.count);
        *current = candidate;
    } else {
        current.1.count = current.1.count.saturating_add(candidate.1.count);
    }
}

fn read_item(
    row: &Row<'_>,
    kind: ItemKind,
    place: Place,
    key: &str,
) -> rusqlite::Result<InboxItem> {
    let excerpt: String = row.get("excerpt")?;
    Ok(InboxItem {
        key: format!("{}:{key}", kind.as_str()),
        feature: row.get("feature")?,
        kind,
        actor: row.get::<_, Option<String>>("actor")?.map(PersonId),
        place,
        count: 1,
        excerpt: excerpt.chars().take(200).collect(),
        at: row.get("at")?,
        unread: true,
        waiting: None,
    })
}

#[cfg(test)]
#[path = "derive/store_tests.rs"]
mod store_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_reopen_group_with_only_new_events() {
        let key = "mention:chat:c";
        let mention = |at: &str, message: &str| InboxItem {
            key: key.into(),
            feature: Some("f".into()),
            kind: ItemKind::Mention,
            actor: Some(PersonId("ada".into())),
            place: Place::Chat {
                chat: "c".into(),
                message: message.into(),
            },
            count: 1,
            excerpt: message.into(),
            at: at.into(),
            unread: true,
            waiting: None,
        };
        let reads = HashMap::from([(key.into(), timestamp("2026-12-05T10:00:00Z").unwrap())]);
        let items = group(
            vec![
                mention("2026-12-05T10:00:00+00:00", "read"),
                mention("2026-12-05T10:00:00.1Z", "latest"),
                mention("2026-12-05T10:00:00.01+00:00", "new"),
            ],
            &reads,
            timestamp("2026-12-05T10:01:00Z").unwrap(),
            Duration::from_secs(86_400),
        )
        .unwrap();
        assert_eq!(items.len(), 1);
        assert!(items[0].unread);
        assert_eq!(items[0].count, 2);
        assert_eq!(items[0].excerpt, "latest");
    }
}
