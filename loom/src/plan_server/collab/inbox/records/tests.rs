use tempfile::TempDir;

use super::*;
use crate::plan_server::records::Records;

const AT: &str = "2026-12-05T10:00:00Z";
const LATER: &str = "2026-12-05T10:01:00Z";

#[test]
fn test_schema_on_empty_connection() -> Result<()> {
    Connection::open_in_memory()?.execute_batch(SCHEMA.sql)?;
    Ok(())
}

#[test]
fn test_set_read_upserts_unread_for_one_person() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let ada = PersonId("ada".into());
    let bea = PersonId("bea".into());
    let item_key = "mention:42";
    store.write(|tx| -> Result<()> {
        set_read(tx, &ada, "alpha", item_key, Some(AT))?;
        set_read(tx, &bea, "alpha", item_key, Some(LATER))
    })?;

    let mut expected = ReadRow {
        person: ada.clone(),
        feature: "alpha".into(),
        item_key: item_key.into(),
        read_at: Some(AT.into()),
    };
    assert_eq!(store.read(|conn| reads(conn, &ada))?, [expected.clone()]);

    store.write(|tx| set_read(tx, &ada, "alpha", item_key, None))?;
    expected.read_at = None;
    assert_eq!(store.read(|conn| reads(conn, &ada))?, [expected]);
    assert_eq!(
        store.read(|conn| reads(conn, &bea))?,
        [ReadRow {
            person: bea,
            feature: "alpha".into(),
            item_key: item_key.into(),
            read_at: Some(LATER.into()),
        }]
    );
    Ok(())
}

#[test]
fn test_set_seen_updates_version_and_path_for_one_person() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let ada = PersonId("ada".into());
    let bea = PersonId("bea".into());
    let key = "plan:example";
    let old = "doc/PLAN-example.md";
    let new = "doc/DONE-PLAN-example.md";
    store.write(|tx| -> Result<()> {
        set_seen(tx, &ada, "alpha", key, old, "v1", AT)?;
        set_seen(tx, &bea, "alpha", key, old, "v1", AT)?;
        set_seen(tx, &ada, "beta", key, new, "v2", LATER)
    })?;

    assert!(store.read(|conn| seen(conn, &ada, "alpha"))?.is_empty());
    assert_eq!(
        store.read(|conn| seen(conn, &ada, "beta"))?,
        [SeenRow {
            person: ada,
            feature: "beta".into(),
            doc_key: key.into(),
            doc_path: new.into(),
            version: "v2".into(),
            at: LATER.into(),
        }]
    );
    assert_eq!(
        store.read(|conn| seen(conn, &bea, "alpha"))?,
        [SeenRow {
            person: bea,
            feature: "alpha".into(),
            doc_key: key.into(),
            doc_path: old.into(),
            version: "v1".into(),
            at: AT.into(),
        }]
    );
    Ok(())
}
