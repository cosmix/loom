use std::path::Path;

use anyhow::{ensure, Context, Result};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use uuid::Uuid;

use super::panel::{self, ReviewDocument};
use super::records::{self, AnswerRow, Verdict};
use super::requests::{reconcile_document, validate_note};
use super::require;
use crate::plan_server::collab::comments::{publish_thread, threads};
use crate::plan_server::collab::doc_key::live_path;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::access::Action;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::live::{author::Author, versions::VersionId};
use crate::plan_server::records::Records;
use crate::plan_server::wire::reviews::ReviewPanelView;

pub struct AnswerInput<'a> {
    pub verdict: Verdict,
    pub version: Option<&'a str>,
    pub note: Option<&'a str>,
    pub body: Option<&'a str>,
    pub client_id: &'a str,
}

pub fn answer(
    ctx: &PlanContext,
    person: &Person,
    doc: &ReviewDocument,
    input: &AnswerInput<'_>,
) -> Result<ReviewPanelView> {
    require(ctx, person, &doc.feature, Action::Approve)?;
    validate(input)?;
    let store = Records::of(ctx).context("Reviews require hosted mode.")?;
    if reconcile_document(ctx, doc)? && panel::publish(ctx, doc, None).is_err() {
        tracing::warn!("Could not publish review withdrawal.");
    }
    if store.read(|conn| already_answered(conn, doc, &person.id, input.client_id))? {
        return panel::build(ctx, doc);
    }
    let (version, versions_json) = baselines(ctx, doc, &person.id, input)?;
    let row = AnswerRow {
        id: Uuid::new_v4().to_string(),
        feature: doc.feature.clone(),
        doc_key: doc.doc_key.clone(),
        doc_path: doc.doc_path.clone(),
        reviewer: person.id.clone(),
        request: None,
        verdict: input.verdict,
        note: input.note.map(str::to_owned),
        thread: None,
        version,
        // insert stamps it under the records lock.
        answered_at: String::new(),
        versions_json,
        client_id: Some(input.client_id.to_owned()),
    };
    let stored = store.write(|tx| insert(tx, doc, row, input))?;
    let Some(stored) = stored else {
        return panel::build(ctx, doc);
    };
    if let Some(thread) = stored.thread.as_deref() {
        publish_thread(ctx, thread, Some(&person.id));
    }
    panel::publish(ctx, doc, Some(&person.id))
}

fn validate(input: &AnswerInput<'_>) -> Result<()> {
    validate_note(input.note)?;
    ensure!(
        !input.client_id.trim().is_empty() && input.client_id.len() <= 256,
        "Invalid review client id."
    );
    if input.verdict == Verdict::Changes {
        threads::validate_body(
            input
                .body
                .context("Requesting changes requires a comment.")?,
        )?;
    } else {
        ensure!(
            input.version.is_some_and(|id| !id.is_empty()),
            "Approving requires a version."
        );
    }
    Ok(())
}

fn baselines(
    ctx: &PlanContext,
    doc: &ReviewDocument,
    person: &PersonId,
    input: &AnswerInput<'_>,
) -> Result<(String, String)> {
    let versions = panel::versions(ctx)?;
    let path = Path::new(&doc.doc_path);
    let docs_root = ctx.docs_root()?;
    let live = live_path(path, &docs_root).context("Invalid review document path.")?;
    let author = Author::Person(person.clone());
    let version = versions
        .pin_current(live, author.clone())
        .context("Pin review document version.")?;
    let approval = input.version.filter(|_| input.verdict == Verdict::Approve);
    if let Some(expected) = approval {
        ensure_current(expected, Some(&version))?;
    }
    let mut baselines = vec![(path.to_path_buf(), version.clone())];
    for path in doc.paths.iter().skip(1) {
        let live = live_path(path, &docs_root).context("Invalid review brief path.")?;
        let brief = versions
            .pin_current(live, author.clone())
            .context("Pin review brief version.")?;
        baselines.push((path.clone(), brief));
    }
    if let Some(expected) = approval {
        ensure_current(expected, versions.latest(live)?.as_ref())?;
    }
    let json = serde_json::to_string(&baselines).context("Encode review version baselines.")?;
    Ok((version.0, json))
}

fn ensure_current(expected: &str, current: Option<&VersionId>) -> Result<()> {
    ensure!(
        current.is_some_and(|id| id.0 == expected),
        "The document changed again."
    );
    Ok(())
}

fn already_answered(
    conn: &Connection,
    doc: &ReviewDocument,
    reviewer: &PersonId,
    client_id: &str,
) -> Result<bool> {
    let existing: Option<(String, String)> = conn
        .query_row(
            "SELECT feature, doc_key FROM review_answers WHERE reviewer = ?1 AND client_id = ?2",
            params![reviewer.0, client_id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .context("Look up the review answer by client id.")?;
    let Some((feature, key)) = existing else {
        return Ok(false);
    };
    ensure!(
        feature == doc.feature && key == doc.doc_key,
        "Review client id was already used."
    );
    Ok(true)
}

fn insert(
    tx: &Transaction<'_>,
    doc: &ReviewDocument,
    mut row: AnswerRow,
    input: &AnswerInput<'_>,
) -> Result<Option<AnswerRow>> {
    // The conflict check and both inserts share the same transaction, including on retries.
    if already_answered(tx, doc, &row.reviewer, input.client_id)? {
        return Ok(None);
    }
    // Stamped under the records lock, so stamp order equals commit order for inbox read marks.
    row.answered_at = Utc::now().to_rfc3339();
    let requests = records::requests_of(tx, &row.feature, &row.doc_key)?;
    row.request = requests
        .into_iter()
        .rev()
        .find(|request| request.reviewer == row.reviewer && request.withdrawn_at.is_none())
        .map(|request| request.id);
    if row.verdict == Verdict::Changes {
        let body = input
            .body
            .context("Requesting changes requires a comment.")?;
        row.thread = Some(threads::insert_change_request(
            tx,
            &row.feature,
            &row.doc_key,
            &row.doc_path,
            &row.reviewer,
            body,
            &row.answered_at,
        )?);
    }
    records::insert_answer(tx, &row).map(Some)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::plan_server::collab::{comments, doc_key::doc_key};
    use crate::plan_server::records::schema;

    fn document() -> ReviewDocument {
        let path = PathBuf::from("doc/product/alpha/section_01.md");
        ReviewDocument::for_test("alpha", doc_key(&path), path)
    }

    fn changes(body: Option<&str>) -> AnswerInput<'_> {
        AnswerInput {
            verdict: Verdict::Changes,
            version: None,
            note: None,
            body,
            client_id: "one",
        }
    }

    fn row(doc: &ReviewDocument) -> AnswerRow {
        AnswerRow {
            id: Uuid::new_v4().to_string(),
            feature: doc.feature.clone(),
            doc_key: doc.doc_key.clone(),
            doc_path: doc.doc_path.clone(),
            reviewer: PersonId("reviewer".into()),
            request: None,
            verdict: Verdict::Changes,
            note: None,
            thread: None,
            version: "version".into(),
            answered_at: Utc::now().to_rfc3339(),
            versions_json: "[]".into(),
            client_id: Some("one".into()),
        }
    }

    #[test]
    fn test_answer_changes_without_body_writes_nothing() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Records::open(dir.path(), &schema::all_parts())?;
        let doc = document();
        let input = changes(None);
        assert!(validate(&input).is_err());
        assert!(store
            .write(|tx| insert(tx, &doc, row(&doc), &input))
            .is_err());
        store.read(|conn| {
            assert!(records::answers_of(conn, &doc.feature, &doc.doc_key)?.is_empty());
            assert!(comments::records::threads_of(conn, &doc.feature, None)?.is_empty());
            anyhow::Ok(())
        })
    }

    #[test]
    fn test_answer_changes_retry_creates_one_thread_and_answer() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Records::open(dir.path(), &schema::all_parts())?;
        let doc = document();
        let input = changes(Some("Please explain the roll-out."));
        let first = store
            .write(|tx| insert(tx, &doc, row(&doc), &input))?
            .context("answer")?;
        assert!(store
            .write(|tx| insert(tx, &doc, row(&doc), &input))?
            .is_none());
        store.read(|conn| {
            let answers = records::answers_of(conn, &doc.feature, &doc.doc_key)?;
            let threads = comments::records::threads_of(conn, &doc.feature, None)?;
            assert_eq!(answers, vec![first.clone()]);
            assert_eq!(threads.len(), 1);
            assert_eq!(first.thread.as_deref(), Some(threads[0].id.as_str()));
            anyhow::Ok(())
        })
    }

    #[test]
    fn test_answer_insert_failure_rolls_back_change_request_thread() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Records::open(dir.path(), &schema::all_parts())?;
        store.write(|tx| {
            tx.execute_batch(
                "CREATE TRIGGER reject_answer BEFORE INSERT ON review_answers
             BEGIN SELECT RAISE(ABORT, 'rejected'); END;",
            )
        })?;
        let doc = document();
        let input = changes(Some("Please explain the roll-out."));
        assert!(store
            .write(|tx| insert(tx, &doc, row(&doc), &input))
            .is_err());
        store.read(|conn| {
            assert!(records::answers_of(conn, &doc.feature, &doc.doc_key)?.is_empty());
            assert!(comments::records::threads_of(conn, &doc.feature, None)?.is_empty());
            anyhow::Ok(())
        })
    }

    #[test]
    fn test_approve_refuses_a_superseded_version() {
        let latest = VersionId("latest".into());
        assert!(ensure_current("earlier", Some(&latest)).is_err());
        assert!(ensure_current("latest", Some(&latest)).is_ok());
    }

    /// Stamped under the records lock, so an inbox read mark cannot cover a later commit.
    #[test]
    fn test_answer_and_change_request_are_stamped_at_commit() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let store = Records::open(dir.path(), &schema::all_parts())?;
        let doc = document();
        let input = changes(Some("Please explain the roll-out."));
        let stale = AnswerRow {
            answered_at: "2000-01-01T00:00:00Z".into(),
            ..row(&doc)
        };
        let before_commit = Utc::now();
        let stored = store
            .write(|tx| insert(tx, &doc, stale, &input))?
            .context("answer")?;
        assert!(chrono::DateTime::parse_from_rfc3339(&stored.answered_at)? >= before_commit);
        let comments = store.read(|conn| {
            comments::records::comments_of(conn, stored.thread.as_deref().unwrap_or_default())
        })?;
        assert_eq!(comments[0].created_at, stored.answered_at);
        Ok(())
    }
}
