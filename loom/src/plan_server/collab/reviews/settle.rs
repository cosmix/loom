use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use rusqlite::Connection;

use super::records::{answers_of, requests_of, AnswerRow, RequestRow};
use super::state::{reviewer_states, ReviewerState};
use crate::plan_server::collab::comments::records::{threads_of, ThreadState};
use crate::plan_server::context::PlanContext;
use crate::plan_server::live::versions::{VersionId, Versions};
use crate::plan_server::records::Records;
use crate::plan_server::wire::reviews::ReviewerView;

#[derive(Debug)]
pub struct SnapshotInputs {
    pub requests: Vec<RequestRow>,
    pub answers: Vec<AnswerRow>,
    pub open_threads: u32,
}

#[derive(Debug, Eq, PartialEq)]
pub struct SettleSnapshot {
    pub reviewers: Vec<ReviewerState>,
    pub open_threads: u32,
}

/// Copy the review rows and count open threads in a single records read.
pub fn inputs(conn: &Connection, feature: &str, doc_key: &str) -> Result<SnapshotInputs> {
    let requests = requests_of(conn, feature, doc_key)?;
    let answers = answers_of(conn, feature, doc_key)?;
    let open = threads_of(conn, feature, Some(doc_key))?
        .iter()
        .filter(|thread| thread.state == ThreadState::Open)
        .count();
    Ok(SnapshotInputs {
        requests,
        answers,
        open_threads: u32::try_from(open).context("open thread count exceeds u32")?,
    })
}

/// Call after releasing the records read. Version checks can read the same store.
pub fn snapshot(
    inputs: &SnapshotInputs,
    changed_since: &dyn Fn(&Path, &VersionId) -> Result<bool>,
    paths: &[PathBuf],
) -> SettleSnapshot {
    SettleSnapshot {
        reviewers: reviewer_states(&inputs.requests, &inputs.answers, changed_since, paths),
        open_threads: inputs.open_threads,
    }
}

/// Render the same reviewer views as the preview, from inputs already copied out of Records.
pub(crate) fn reviewer_views(
    store: &Records,
    inputs: &SnapshotInputs,
    versions: &Versions,
    paths: &[PathBuf],
) -> Result<Vec<ReviewerView>> {
    let people = super::panel::load_people(store, inputs, None)?;
    Ok(super::panel::reviewer_views(
        inputs, versions, paths, &people,
    ))
}

pub(crate) fn record_snapshot(
    ctx: &PlanContext,
    store: &Records,
    row: &super::records::SnapshotRow,
) -> Result<()> {
    store.write(|tx| super::records::insert_snapshot(tx, row))?;
    super::panel::emit(ctx, &row.feature, &row.doc_key, Some(&row.settled_by));
    Ok(())
}
