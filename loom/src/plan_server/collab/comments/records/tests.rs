use anyhow::Result;
use rusqlite::Connection;
use tempfile::TempDir;

use super::*;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::records::Records;

const AT: &str = "2026-12-05T10:00:00Z";
const LATER: &str = "2026-12-05T10:01:00Z";
const KEY: &str = "path:doc/part.md";
const PATH: &str = "doc/part.md";
const NEW_KEY: &str = "path:doc/moved.md";
const NEW_PATH: &str = "doc/moved.md";

fn passage(id: &str, feature: &str) -> ThreadRow {
    ThreadRow {
        id: id.into(),
        feature: feature.into(),
        doc_key: KEY.into(),
        doc_path: PATH.into(),
        kind: ThreadKind::Passage,
        placement: Placement::Anchored,
        summary_id: Some("summary".into()),
        summary_quote: Some("Summary sentence".into()),
        state: ThreadState::Open,
        resolved_by: None,
        resolved_at: None,
        created_by: PersonId("ada".into()),
        created_at: AT.into(),
        last_activity_at: AT.into(),
    }
}

fn anchor(id: &str, thread: &ThreadRow, ord: i64) -> AnchorRow {
    AnchorRow {
        id: id.into(),
        thread: thread.id.clone(),
        feature: thread.feature.clone(),
        ord,
        doc_key: thread.doc_key.clone(),
        doc_path: thread.doc_path.clone(),
        quote: "text".into(),
        anchor_start: 2,
        anchor_end: 6,
        anchor_version: Some("original".into()),
        placement: AnchorPlacement::Anchored,
    }
}

fn pending() -> SuggestionRow {
    SuggestionRow {
        id: "suggestion".into(),
        comment: "comment".into(),
        thread: "thread".into(),
        feature: "alpha".into(),
        against_text: "old text".into(),
        replacement: "new text".into(),
        state: SuggestionState::Pending,
        answered_by: None,
        answered_at: None,
        version: None,
    }
}

#[test]
fn test_schema_on_empty_connection() -> Result<()> {
    Connection::open_in_memory()?.execute_batch(SCHEMA.sql)?;
    Ok(())
}

#[test]
fn test_thread_resolve_touch_and_reopen() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let row = passage("thread", "alpha");
    let id = &row.id;
    let editor = PersonId("bea".into());
    store.write(|tx| insert_thread(tx, &row))?;
    assert_eq!(store.read(|conn| thread(conn, id))?, Some(row.clone()));

    store.write(|tx| -> Result<()> {
        set_state(tx, id, ThreadState::Resolved, &editor, LATER)?;
        touch(tx, id, LATER)
    })?;
    let resolved = ThreadRow {
        state: ThreadState::Resolved,
        resolved_by: Some(editor.clone()),
        resolved_at: Some(LATER.into()),
        last_activity_at: LATER.into(),
        ..row.clone()
    };
    assert_eq!(store.read(|conn| thread(conn, id))?, Some(resolved));

    store.write(|tx| set_state(tx, id, ThreadState::Open, &editor, LATER))?;
    let reopened = ThreadRow {
        last_activity_at: LATER.into(),
        ..row
    };
    assert_eq!(
        store.read(|conn| threads_of(conn, "alpha", Some(KEY)))?,
        std::slice::from_ref(&reopened)
    );
    assert_eq!(
        store.read(|conn| threads_of(conn, "alpha", None))?,
        [reopened]
    );
    assert!(store
        .read(|conn| threads_of(conn, "alpha", Some("missing")))?
        .is_empty());
    assert_eq!(store.read(|conn| thread(conn, "missing"))?, None);
    Ok(())
}

#[test]
fn test_set_anchor_updates_only_the_selected_passage() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let row = passage("thread", "alpha");
    let mut first = anchor("a", &row, 0);
    let second = anchor("b", &row, 1);
    store.write(|tx| -> Result<()> {
        insert_thread(tx, &row)?;
        insert_anchor(tx, &second)?;
        insert_anchor(tx, &first)
    })?;
    assert_eq!(
        store.read(|conn| anchors_of(conn, &row.id))?,
        [first.clone(), second.clone()]
    );

    store.write(|tx| set_anchor(tx, &first.id, 9, 13, None, AnchorPlacement::PassageRemoved))?;
    first.anchor_start = 9;
    first.anchor_end = 13;
    first.anchor_version = None;
    first.placement = AnchorPlacement::PassageRemoved;
    assert_eq!(
        store.read(|conn| anchors_of(conn, &row.id))?,
        [first, second]
    );
    assert_eq!(store.read(|conn| thread(conn, &row.id))?, Some(row));
    Ok(())
}

#[test]
fn test_rekey_doc_moves_matching_threads_and_anchors() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let mut row = passage("thread", "alpha");
    let other_feature = passage("other", "beta");
    let mut first = anchor("a", &row, 0);
    let mut second = anchor("b", &row, 1);
    second.doc_key = "path:doc/second.md".into();
    second.doc_path = "doc/second.md".into();
    let other_anchor = anchor("c", &other_feature, 0);

    store.write(|tx| -> Result<()> {
        insert_thread(tx, &row)?;
        insert_thread(tx, &other_feature)?;
        insert_anchor(tx, &first)?;
        insert_anchor(tx, &second)?;
        insert_anchor(tx, &other_anchor)?;
        rekey_doc(tx, "alpha", KEY, NEW_KEY, NEW_PATH)
    })?;

    row.doc_key = NEW_KEY.into();
    row.doc_path = NEW_PATH.into();
    first.doc_key = NEW_KEY.into();
    first.doc_path = NEW_PATH.into();
    assert!(store
        .read(|conn| threads_of(conn, "alpha", Some(KEY)))?
        .is_empty());
    assert_eq!(
        store.read(|conn| threads_of(conn, "alpha", Some(NEW_KEY)))?,
        [row.clone()]
    );
    assert_eq!(
        store.read(|conn| anchors_of(conn, &row.id))?,
        [first, second]
    );
    assert_eq!(
        store.read(|conn| threads_of(conn, "beta", Some(KEY)))?,
        [other_feature]
    );
    assert_eq!(
        store.read(|conn| anchors_of(conn, "other"))?,
        [other_anchor]
    );
    Ok(())
}

#[test]
fn test_delete_comment_preserves_edited_row() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let parent = passage("thread", "alpha");
    let mut row = CommentRow {
        id: "comment".into(),
        thread: parent.id.clone(),
        feature: parent.feature.clone(),
        author: parent.created_by.clone(),
        body: "Original text".into(),
        mentions_json: "[]".into(),
        created_at: AT.into(),
        edited_at: None,
        deleted: false,
    };
    store.write(|tx| -> Result<()> {
        insert_thread(tx, &parent)?;
        insert_comment(tx, &row)
    })?;
    assert_eq!(
        store.read(|conn| comments_of(conn, &parent.id))?,
        [row.clone()]
    );

    store.write(|tx| edit_comment(tx, &row.id, "Edited text", r#"["bea"]"#, LATER))?;
    row.body = "Edited text".into();
    row.mentions_json = r#"["bea"]"#.into();
    row.edited_at = Some(LATER.into());
    assert_eq!(
        store.read(|conn| comments_of(conn, &parent.id))?,
        [row.clone()]
    );

    store.write(|tx| delete_comment(tx, &row.id))?;
    row.deleted = true;
    assert_eq!(store.read(|conn| comments_of(conn, &parent.id))?, [row]);
    Ok(())
}

#[test]
fn test_answer_suggestion_refuses_second_decider() -> Result<()> {
    use SuggestionState::{Accepted, Accepting, Pending, Rejected};

    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let mut row = pending();
    let id = row.id.clone();
    store.write(|tx| insert_suggestion(tx, &row))?;
    assert_eq!(store.read(|conn| suggestion(conn, &id))?, Some(row.clone()));

    assert!(store.write(|tx| answer_suggestion(tx, &id, Pending, Accepting, None, None, None))?);
    let editor = PersonId("bea".into());
    assert!(!store.write(|tx| {
        answer_suggestion(tx, &id, Pending, Rejected, Some(&editor), Some(LATER), None)
    })?);
    row.state = Accepting;
    assert_eq!(store.read(|conn| suggestion(conn, &id))?, Some(row.clone()));

    assert!(store.write(|tx| {
        answer_suggestion(
            tx,
            &id,
            Accepting,
            Accepted,
            Some(&editor),
            Some(LATER),
            Some("v2"),
        )
    })?);
    row.state = Accepted;
    row.answered_by = Some(editor);
    row.answered_at = Some(LATER.into());
    row.version = Some("v2".into());
    assert_eq!(store.read(|conn| suggestion(conn, &id))?, Some(row));
    assert_eq!(store.read(|conn| suggestion(conn, "missing"))?, None);
    Ok(())
}

#[test]
fn test_updates_reject_missing_single_rows() -> Result<()> {
    let mut conn = Connection::open_in_memory()?;
    conn.execute_batch(SCHEMA.sql)?;
    let tx = conn.transaction()?;
    let by = PersonId("ada".into());
    assert!(set_state(&tx, "missing", ThreadState::Resolved, &by, AT).is_err());
    assert!(touch(&tx, "missing", AT).is_err());
    assert!(set_anchor(&tx, "missing", 0, 1, None, AnchorPlacement::Anchored).is_err());
    assert!(edit_comment(&tx, "missing", "body", "[]", AT).is_err());
    assert!(delete_comment(&tx, "missing").is_err());
    assert!(!answer_suggestion(
        &tx,
        "missing",
        SuggestionState::Pending,
        SuggestionState::Accepting,
        None,
        None,
        None,
    )?);
    Ok(())
}

#[test]
fn test_read_records_rejects_unknown_stored_states() -> Result<()> {
    let mut conn = Connection::open_in_memory()?;
    conn.execute_batch(SCHEMA.sql)?;
    let tx = conn.transaction()?;
    let row = passage("thread", "alpha");
    insert_thread(&tx, &row)?;
    insert_anchor(&tx, &anchor("a", &row, 0))?;
    insert_suggestion(&tx, &pending())?;
    tx.execute("UPDATE comment_threads SET state = ?1", ["unknown"])?;
    tx.execute("UPDATE thread_anchors SET placement = ?1", ["unknown"])?;
    tx.execute("UPDATE suggestions SET state = ?1", ["unknown"])?;

    assert!(thread(&tx, &row.id).is_err());
    assert!(anchors_of(&tx, &row.id).is_err());
    assert!(suggestion(&tx, "suggestion").is_err());
    Ok(())
}
