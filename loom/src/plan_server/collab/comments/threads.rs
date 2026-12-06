//! Transactional thread mutations. Callers publish only after committing.

use anyhow::{ensure, Context, Result};
use rusqlite::{Connection, Transaction};
use std::path::Path;
use uuid::Uuid;

use super::anchor::Anchor;
use super::mentions::mentions_json;
pub use super::records::ThreadState;
use super::records::{
    self, AnchorPlacement, AnchorRow, CommentRow, Placement, ThreadKind, ThreadRow,
};
use crate::plan_server::collab::doc_key::doc_key;
use crate::plan_server::hosted::access::{permits, Action, FeatureRole, Target};
use crate::plan_server::hosted::identity::PersonId;

pub struct Passage {
    pub doc_path: String,
    pub anchor: Anchor,
    pub version: Option<String>,
}

pub struct NewThread<'a> {
    pub feature: &'a str,
    pub doc_path: &'a str,
    pub kind: ThreadKind,
    pub passages: &'a [Passage],
    pub summary_id: Option<String>,
    pub summary_quote: Option<String>,
}

impl NewThread<'_> {
    fn row(&self, author: &PersonId, now: &str) -> ThreadRow {
        ThreadRow {
            id: Uuid::new_v4().to_string(),
            feature: self.feature.to_owned(),
            doc_path: self.doc_path.to_owned(),
            doc_key: doc_key(Path::new(self.doc_path)),
            kind: self.kind,
            placement: if self.passages.is_empty() {
                Placement::Document
            } else {
                Placement::Anchored
            },
            summary_id: self.summary_id.clone(),
            summary_quote: self.summary_quote.clone(),
            state: ThreadState::Open,
            resolved_by: None,
            resolved_at: None,
            created_by: author.clone(),
            created_at: now.to_owned(),
            last_activity_at: now.to_owned(),
        }
    }
}

pub fn validate_body(body: &str) -> Result<()> {
    ensure!(!body.trim().is_empty(), "A comment needs text.");
    ensure!(
        body.chars().count() <= 10_000,
        "A comment holds at most 10,000 characters."
    );
    Ok(())
}

pub fn start(
    tx: &Transaction<'_>,
    new: NewThread<'_>,
    author: &PersonId,
    role: FeatureRole,
    body: &str,
    now: &str,
) -> Result<(String, String)> {
    ensure!(
        permits(role, Action::StartThread, false),
        "Cannot start a thread."
    );
    ensure!(
        new.kind != ThreadKind::ChangeRequest,
        "Use a review answer to request changes."
    );
    create(tx, new, author, body, now)
}

pub fn insert_change_request(
    tx: &Transaction<'_>,
    feature: &str,
    doc_key: &str,
    doc_path: &str,
    author: &PersonId,
    body: &str,
    now: &str,
) -> Result<String> {
    ensure!(
        crate::plan_server::collab::doc_key::doc_key(Path::new(doc_path)) == doc_key,
        "Document key does not match the review."
    );
    ensure!(
        matches!(
            Target::of_stored_doc(Path::new(doc_path)),
            Target::Feature(_)
        ),
        "Reviews require a feature."
    );
    let new = NewThread {
        feature,
        doc_path,
        kind: ThreadKind::ChangeRequest,
        passages: &[],
        summary_id: None,
        summary_quote: None,
    };
    create(tx, new, author, body, now).map(|(thread, _)| thread)
}

pub(super) fn check_document(feature: &str, path: &str) -> Result<()> {
    let root =
        crate::planning::kinds::root_of(Path::new(path)).context("expected a document path")?;
    let relative = path
        .strip_prefix(&root.prefix())
        .context("expected a document path")?;
    let path = crate::planning::paths::check_relpath_syntax(relative, &root)?;
    let allowed = match Target::of_doc(&path, &root) {
        Target::Feature(owner) => owner == feature,
        Target::Standalone => feature.is_empty(),
        Target::ProjectWide => false,
    };
    ensure!(allowed, "Document does not belong to this thread.");
    Ok(())
}

fn create(
    tx: &Transaction<'_>,
    new: NewThread<'_>,
    author: &PersonId,
    body: &str,
    now: &str,
) -> Result<(String, String)> {
    validate_body(body)?;
    check_document(new.feature, new.doc_path)?;
    ensure!(
        (new.kind == ThreadKind::Passage) != new.passages.is_empty(),
        "Only passage threads have anchors."
    );
    if let Some(first) = new.passages.first() {
        ensure!(
            first.doc_path == new.doc_path,
            "Thread belongs to its first passage."
        );
    }
    let row = new.row(author, now);
    records::insert_thread(tx, &row)?;
    for (ord, passage) in new.passages.iter().enumerate() {
        insert_passage(tx, &row, ord, passage)?;
    }
    let comment = append(tx, &row, author, body, now)?;
    Ok((row.id, comment))
}

fn insert_passage(tx: &Transaction<'_>, row: &ThreadRow, ord: usize, p: &Passage) -> Result<()> {
    check_document(&row.feature, &p.doc_path)?;
    let anchor = &p.anchor;
    ensure!(
        anchor.start < anchor.end && anchor.end - anchor.start == anchor.quote.len(),
        "Invalid passage offsets."
    );
    records::insert_anchor(
        tx,
        &AnchorRow {
            id: Uuid::new_v4().to_string(),
            thread: row.id.clone(),
            feature: row.feature.clone(),
            ord: ord.try_into().context("too many passages")?,
            doc_path: p.doc_path.clone(),
            doc_key: doc_key(Path::new(&p.doc_path)),
            quote: anchor.quote.clone(),
            anchor_start: anchor.start,
            anchor_end: anchor.end,
            anchor_version: p.version.clone(),
            placement: AnchorPlacement::Anchored,
        },
    )
}

pub fn reply(
    tx: &Transaction<'_>,
    thread: &str,
    author: &PersonId,
    role: FeatureRole,
    body: &str,
    now: &str,
) -> Result<ThreadState> {
    reply_with_id(tx, thread, author, role, body, now).map(|(state, _)| state)
}

pub fn reply_with_id(
    tx: &Transaction<'_>,
    thread: &str,
    author: &PersonId,
    role: FeatureRole,
    body: &str,
    now: &str,
) -> Result<(ThreadState, String)> {
    ensure!(
        permits(role, Action::StartThread, false),
        "Cannot reply to a thread."
    );
    validate_body(body)?;
    let row = records::thread(tx, thread)?.context("No feature here.")?;
    let id = append(tx, &row, author, body, now)?;
    records::touch(tx, thread, now)?;
    Ok((row.state, id))
}

fn append(
    tx: &Transaction<'_>,
    row: &ThreadRow,
    author: &PersonId,
    body: &str,
    now: &str,
) -> Result<String> {
    let id = Uuid::new_v4().to_string();
    records::insert_comment(
        tx,
        &CommentRow {
            id: id.clone(),
            thread: row.id.clone(),
            feature: row.feature.clone(),
            author: author.clone(),
            body: body.to_owned(),
            mentions_json: mentions_json(tx, body)?,
            created_at: now.to_owned(),
            edited_at: None,
            deleted: false,
        },
    )?;
    Ok(id)
}

pub fn comment_parent(conn: &Connection, comment: &str) -> Result<(ThreadRow, PersonId)> {
    let (parent, author) = conn
        .query_row(
            "SELECT thread, author FROM comments WHERE id = ?1",
            [comment],
            |r| Ok((r.get::<_, String>(0)?, PersonId(r.get(1)?))),
        )
        .context("No feature here.")?;
    Ok((
        records::thread(conn, &parent)?.context("No feature here.")?,
        author,
    ))
}

fn editable(
    tx: &Transaction<'_>,
    comment: &str,
    author: &PersonId,
    role: FeatureRole,
) -> Result<ThreadRow> {
    let (row, owner) = comment_parent(tx, comment)?;
    ensure!(
        permits(role, Action::EditOwnComment, owner == *author),
        "Only the author may edit a comment."
    );
    let deleted: bool = tx
        .query_row(
            "SELECT deleted FROM comments WHERE id = ?1",
            [comment],
            |r| r.get(0),
        )
        .context("read comment status")?;
    ensure!(!deleted, "Comment deleted");
    Ok(row)
}

pub fn edit(
    tx: &Transaction<'_>,
    comment: &str,
    author: &PersonId,
    role: FeatureRole,
    body: &str,
    now: &str,
) -> Result<String> {
    let row = editable(tx, comment, author, role)?;
    validate_body(body)?;
    records::edit_comment(tx, comment, body, &mentions_json(tx, body)?, now)?;
    records::touch(tx, &row.id, now)?;
    Ok(row.id)
}

/// Returns the stored feature and thread id, including when the last row is gone.
pub struct Deletion {
    pub feature: String,
    pub thread: String,
    pub gone: bool,
}

pub fn delete(
    tx: &Transaction<'_>,
    comment: &str,
    author: &PersonId,
    role: FeatureRole,
    now: &str,
) -> Result<Deletion> {
    let row = editable(tx, comment, author, role)?;
    let only: bool = tx
        .query_row(
            "SELECT NOT EXISTS(SELECT 1 FROM comments WHERE thread = ?1 AND id <> ?2)",
            [&row.id, comment],
            |r| r.get(0),
        )
        .context("check for other comments")?;
    ensure!(
        !tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM suggestions WHERE comment = ?1 AND state = 'accepting')",
            [comment],
            |r| r.get::<_, bool>(0)
        )?,
        "Suggestion acceptance in progress."
    );
    tx.execute("DELETE FROM suggestions WHERE comment = ?1", [comment])
        .context("delete comment suggestion")?;
    if only {
        tx.execute("DELETE FROM comments WHERE id = ?1", [comment])
            .context("delete only comment")?;
        tx.execute("DELETE FROM thread_anchors WHERE thread = ?1", [&row.id])
            .context("delete thread anchors")?;
        tx.execute("DELETE FROM comment_threads WHERE id = ?1", [&row.id])
            .context("delete thread")?;
    } else {
        records::edit_comment(tx, comment, "Comment deleted", "[]", now)?;
        records::delete_comment(tx, comment)?;
        records::touch(tx, &row.id, now)?;
    }
    Ok(Deletion {
        feature: row.feature,
        thread: row.id,
        gone: only,
    })
}

pub fn set_state(
    tx: &Transaction<'_>,
    thread: &str,
    author: &PersonId,
    role: FeatureRole,
    state: ThreadState,
    now: &str,
) -> Result<()> {
    let row = records::thread(tx, thread)?.context("No feature here.")?;
    ensure!(
        permits(role, Action::ResolveThread, row.created_by == *author),
        "Cannot change the state of this thread."
    );
    if row.state != state {
        records::set_state(tx, thread, state, author, now)?;
        records::touch(tx, thread, now)?;
    }
    Ok(())
}
