use tempfile::TempDir;

use super::*;
use crate::plan_server::records::Records;

const AT: &str = "2026-12-05T10:00:00Z";
const LATER: &str = "2026-12-05T10:01:00Z";
const KEY: &str = "path:doc/part.md";
const PATH: &str = "doc/part.md";

fn request() -> RequestRow {
    RequestRow {
        id: "request".into(),
        feature: "alpha".into(),
        doc_key: KEY.into(),
        doc_path: PATH.into(),
        reviewer: PersonId("ada".into()),
        requested_by: PersonId("bea".into()),
        note: Some("Please review.".into()),
        requested_at: AT.into(),
        withdrawn_at: None,
        withdrawn_by: None,
        withdrawn_reason: None,
    }
}

fn answer(id: &str, client_id: Option<&str>) -> AnswerRow {
    AnswerRow {
        id: id.into(),
        feature: "alpha".into(),
        doc_key: KEY.into(),
        doc_path: PATH.into(),
        reviewer: PersonId("ada".into()),
        request: Some("request".into()),
        verdict: Verdict::Changes,
        note: Some("See thread.".into()),
        thread: Some("thread".into()),
        version: "v1".into(),
        answered_at: AT.into(),
        versions_json: r#"[["doc/part.md","v1"],["doc/brief.md","v2"]]"#.into(),
        client_id: client_id.map(str::to_owned),
    }
}

#[test]
fn test_schema_on_empty_connection() -> Result<()> {
    Connection::open_in_memory()?.execute_batch(SCHEMA.sql)?;
    Ok(())
}

#[test]
fn test_withdraw_updates_only_an_active_request() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let mut row = request();
    let owner = row.requested_by.clone();
    store.write(|tx| insert_request(tx, &row))?;
    assert_eq!(
        store.read(|conn| requests_of(conn, "alpha", KEY))?,
        [row.clone()]
    );
    assert!(store
        .read(|conn| requests_of(conn, "beta", KEY))?
        .is_empty());
    assert!(store
        .read(|conn| requests_of(conn, "alpha", "other"))?
        .is_empty());

    assert!(store.write(|tx| withdraw(tx, &row.id, Some(&owner), WithdrawReason::Owner, LATER))?);
    assert!(!store.write(|tx| withdraw(tx, &row.id, None, WithdrawReason::CannotComment, AT))?);
    assert!(!store.write(|tx| withdraw(tx, "missing", None, WithdrawReason::CannotComment, AT))?);
    row.withdrawn_by = Some(owner);
    row.withdrawn_reason = Some(WithdrawReason::Owner);
    row.withdrawn_at = Some(LATER.into());
    assert_eq!(store.read(|conn| requests_of(conn, "alpha", KEY))?, [row]);
    Ok(())
}

#[test]
fn test_insert_answer_client_id_returns_the_stored_answer() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let first = answer("first", Some("retry-key"));
    let mut retry = answer("retry", Some("retry-key"));
    retry.verdict = Verdict::Approve;
    retry.feature = "beta".into();

    assert_eq!(store.write(|tx| insert_answer(tx, &first))?, first);
    assert_eq!(store.write(|tx| insert_answer(tx, &retry))?, first);
    assert_eq!(store.read(|conn| answers_of(conn, "alpha", KEY))?, [first]);
    assert!(store.read(|conn| answers_of(conn, "beta", KEY))?.is_empty());

    retry.reviewer = PersonId("bea".into());
    assert_eq!(store.write(|tx| insert_answer(tx, &retry))?, retry);
    assert_eq!(store.read(|conn| answers_of(conn, "beta", KEY))?, [retry]);
    Ok(())
}

#[test]
fn test_insert_answer_without_client_id_inserts_each_answer() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let first = answer("a", None);
    let second = answer("b", None);
    assert_eq!(store.write(|tx| insert_answer(tx, &first))?, first);
    assert_eq!(store.write(|tx| insert_answer(tx, &second))?, second);
    assert!(store.write(|tx| insert_answer(tx, &first)).is_err());
    assert_eq!(
        store.read(|conn| answers_of(conn, "alpha", KEY))?,
        [first, second]
    );
    assert!(store
        .read(|conn| answers_of(conn, "alpha", "other"))?
        .is_empty());
    Ok(())
}

#[test]
fn test_snapshot_round_trips_by_version() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let row = SnapshotRow {
        version: "settled-version".into(),
        feature: "alpha".into(),
        doc_key: KEY.into(),
        doc_path: PATH.into(),
        settled_by: PersonId("bea".into()),
        settled_at: LATER.into(),
        reviewers_json: r#"["ada"]"#.into(),
        open_threads: 2,
    };
    store.write(|tx| insert_snapshot(tx, &row))?;
    assert_eq!(store.read(|conn| snapshot(conn, &row.version))?, Some(row));
    assert_eq!(store.read(|conn| snapshot(conn, "missing"))?, None);
    Ok(())
}

#[test]
fn test_read_records_rejects_unknown_stored_states() -> Result<()> {
    let mut conn = Connection::open_in_memory()?;
    conn.execute_batch(SCHEMA.sql)?;
    let tx = conn.transaction()?;
    insert_request(&tx, &request())?;
    insert_answer(&tx, &answer("answer", None))?;
    tx.execute(
        "UPDATE review_requests SET withdrawn_reason = ?1",
        ["unknown"],
    )?;
    tx.execute("UPDATE review_answers SET verdict = ?1", ["unknown"])?;
    assert!(requests_of(&tx, "alpha", KEY).is_err());
    assert!(answers_of(&tx, "alpha", KEY).is_err());
    Ok(())
}

#[test]
fn test_rename_doc_updates_only_matching_review_rows() -> Result<()> {
    let dir = TempDir::new()?;
    let store = Records::open(dir.path(), &[SCHEMA])?;
    let mut request = request();
    let mut answer = answer("answer", None);
    let mut snapshot_row = SnapshotRow {
        version: "settled-version".into(),
        feature: "alpha".into(),
        doc_key: KEY.into(),
        doc_path: PATH.into(),
        settled_by: PersonId("bea".into()),
        settled_at: LATER.into(),
        reviewers_json: "[]".into(),
        open_threads: 0,
    };
    let mut other_request = request.clone();
    other_request.id = "other-request".into();
    other_request.feature = "beta".into();
    let mut other_answer = answer.clone();
    other_answer.id = "other-answer".into();
    other_answer.doc_key = "another-key".into();
    let new_path = "doc/plans/gamma/PLAN-work.md";
    store.write(|tx| {
        insert_request(tx, &request)?;
        insert_request(tx, &other_request)?;
        insert_answer(tx, &answer)?;
        insert_answer(tx, &other_answer)?;
        insert_snapshot(tx, &snapshot_row)?;
        rename_doc(tx, "alpha", KEY, new_path)
    })?;
    request.feature = "gamma".into();
    answer.feature = "gamma".into();
    snapshot_row.feature = "gamma".into();
    request.doc_path = new_path.into();
    answer.doc_path = new_path.into();
    snapshot_row.doc_path = new_path.into();
    store.read(|conn| -> Result<()> {
        assert_eq!(requests_of(conn, "gamma", KEY)?, [request]);
        assert_eq!(answers_of(conn, "gamma", KEY)?, [answer]);
        assert_eq!(snapshot(conn, &snapshot_row.version)?, Some(snapshot_row));
        assert_eq!(requests_of(conn, "beta", KEY)?, [other_request]);
        assert_eq!(answers_of(conn, "alpha", "another-key")?, [other_answer]);
        Ok(())
    })
}
