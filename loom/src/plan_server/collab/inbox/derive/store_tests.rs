//! Derivation cases outside the frozen contracts, against a real records store.

use std::time::Duration;

use chrono::{DateTime, Utc};
use rusqlite::{params, Transaction};
use tempfile::TempDir;

use super::{can_read, items_for, read_item};
use crate::plan_server::hosted::access::Visible;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::{schema::all_parts, Records};
use crate::plan_server::wire::inbox::{InboxItem, ItemKind, Place};

const NOW: &str = "2026-12-05T10:00:00Z";
const EARLIER: &str = "2026-12-03T10:00:00Z";
const LATER: &str = "2026-12-04T10:00:00Z";

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(NOW)
        .expect("fixed now")
        .with_timezone(&Utc)
}

fn store(fill: impl FnOnce(&Transaction<'_>) -> anyhow::Result<()>) -> (TempDir, Records) {
    let dir = tempfile::tempdir().expect("temp dir");
    let records = Records::open(dir.path(), &all_parts()).expect("open records");
    records.write(fill).expect("fill records");
    (dir, records)
}

fn items(records: &Records, id: &str) -> Vec<InboxItem> {
    let period = Duration::from_secs(30 * 86_400);
    records
        .read(|conn| items_for(conn, &PersonId(id.into()), now(), period, &[]))
        .expect("derive items")
}

fn log(tx: &Transaction<'_>, role: &str, at: &str, invitee: Option<&str>) -> anyhow::Result<()> {
    tx.execute(
        "INSERT INTO role_log (feature, actor_id, subject_kind, subject, kind, role, at, invitee)
         VALUES ('f', 'o', 'person', 'b', 'granted', ?1, ?2, ?3)",
        params![role, at, invitee],
    )?;
    Ok(())
}

/// b owns f, then claims a commenter invitation: claiming keeps the owner grant but rewrites
/// the invitation's log row to b, and that row must not tell b they became a commenter.
#[test]
fn test_claim_that_did_not_raise_the_role_yields_no_role_change() {
    let (_dir, records) = store(|tx| {
        tx.execute(
            "INSERT INTO role_grants (feature, person_id, role, granted_by, granted_at)
             VALUES ('f', 'b', 'owner', 'o', ?1)",
            [EARLIER],
        )?;
        log(tx, "owner", EARLIER, None)?;
        log(tx, "commenter", LATER, Some("b@example.com"))
    });
    let items = items(&records, "b");
    let roles: Vec<_> = items
        .iter()
        .filter(|item| item.kind == ItemKind::RoleChange)
        .map(|item| (item.excerpt.as_str(), item.count))
        .collect();
    assert_eq!(roles, [("owner", 1)]);
}

fn standalone(place: Place) -> InboxItem {
    InboxItem {
        key: "review_request:standalone".into(),
        feature: Some(String::new()),
        kind: ItemKind::ReviewRequest,
        actor: None,
        place,
        count: 1,
        excerpt: String::new(),
        at: NOW.into(),
        unread: true,
        waiting: None,
    }
}

/// Renaming a reviewed document to a standalone one moves its review rows to the empty
/// feature; those items stay readable like standalone threads.
#[test]
fn test_standalone_review_items_stay_readable() {
    let visible = Visible::of_features(&["alpha"]);
    let doc_path = "doc/plans/PLAN-standalone.md".to_owned();
    let review = standalone(Place::ReviewPanel {
        doc_path: doc_path.clone(),
    });
    assert!(can_read(&visible, &review));
    let thread = standalone(Place::Thread {
        doc_path,
        thread: "t".into(),
    });
    assert!(can_read(&visible, &thread));
    assert!(!can_read(&visible, &standalone(Place::Feature)));
}

/// A standalone item whose document sits in a feature's folder follows that feature's access.
#[test]
fn test_standalone_item_in_a_feature_folder_needs_that_feature() {
    let item = standalone(Place::Thread {
        doc_path: "doc/product/beta/section.md".into(),
        thread: "t".into(),
    });
    assert!(!can_read(&Visible::of_features(&["alpha"]), &item));
    assert!(can_read(&Visible::of_features(&["beta"]), &item));
}

/// Excerpts keep 200 characters, cut on character boundaries.
#[test]
fn test_multibyte_excerpt_keeps_exactly_200_characters() {
    let (_dir, records) = store(|_| Ok(()));
    let text = "é".repeat(150) + &"ß".repeat(150);
    let item = records
        .read(|conn| {
            conn.query_row(
                "SELECT 'f' AS feature, NULL AS actor, ?1 AS excerpt, ?2 AS at",
                params![text, NOW],
                |row| read_item(row, ItemKind::Mention, Place::Feature, "k"),
            )
        })
        .expect("read item");
    assert_eq!(item.excerpt.chars().count(), 200);
    assert_eq!(item.excerpt, "é".repeat(150) + &"ß".repeat(50));
}

/// The scans that ran per recipient per event over every comment and chat message must reach
/// their rows through an index on the person.
#[test]
fn test_person_queries_search_by_index_instead_of_scanning_history() {
    use super::{discussion, rooms};
    let (_dir, records) = store(|_| Ok(()));
    let queries = [
        ("comment mentions", discussion::COMMENT_MENTIONS),
        ("replies", discussion::REPLIES),
        ("decisions", discussion::DECISIONS),
        ("chat mentions", rooms::MENTIONS),
    ];
    for (name, sql) in queries {
        let plan: Vec<String> = records
            .read(|conn| {
                let mut statement = conn.prepare(&format!("EXPLAIN QUERY PLAN {sql}"))?;
                let rows = statement.query_map(["ada"], |row| row.get::<_, String>("detail"))?;
                Ok::<_, anyhow::Error>(rows.collect::<rusqlite::Result<_>>()?)
            })
            .expect("explain query");
        let scans: Vec<_> = plan
            .iter()
            .filter(|step| {
                [
                    "comments",
                    "chat_messages",
                    "comment_threads",
                    "suggestions",
                ]
                .iter()
                .any(|table| step.starts_with(&format!("SCAN {table}")))
            })
            .collect();
        assert!(scans.is_empty(), "{name} scans {scans:?} in {plan:?}");
    }
}
