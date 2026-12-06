use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};

use super::records::{answers_of, requests_of, AnswerRow, RequestRow};
use super::settle::{self, SnapshotInputs};
use super::state::{ReviewState, ReviewerState};
use super::{requests, require};
use crate::plan_server::collab::comments::views::counts;
use crate::plan_server::collab::doc_key::{doc_key, live_path, live_path_stored};
use crate::plan_server::collab::events::{CollabEvent, CollabEvents, CollabKind};
use crate::plan_server::context::PlanContext;
use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::hosted::access::{Action, Target};
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::hosted::push;
use crate::plan_server::live::versions::Versions;
use crate::plan_server::records::{people, Records};
use crate::plan_server::wire::hosted::PersonView;
use crate::plan_server::wire::message::PlanMessage;
use crate::plan_server::wire::reviews::{
    ReviewAnswerView, ReviewPanelView, ReviewerView, ReviewsMessage, SettledView,
};
use crate::planning::briefs::bundle_files;
use crate::planning::paths::check_relpath_syntax;
use crate::planning::trace::{DocRole, SettleState};

pub struct ReviewDocument {
    pub(super) feature: String,
    pub(super) doc_key: String,
    pub(super) doc_path: String,
    pub(super) paths: Vec<PathBuf>,
    settled: bool,
}

impl ReviewDocument {
    /// Resolve the owning feature and review eligibility from the loaded project.
    pub fn load(ctx: &PlanContext, doc_path: &str) -> Result<Self> {
        let (doc, role) = Self::load_settle(ctx, doc_path)?;
        ensure!(
            matches!(role, DocRole::Plan | DocRole::Section),
            "Document is not available for review."
        );
        Ok(doc)
    }

    pub(super) fn load_settle(ctx: &PlanContext, doc_path: &str) -> Result<(Self, DocRole)> {
        ensure!(ctx.is_hosted(), "Reviews require hosted mode.");
        let root = ctx.docs_root()?;
        let relative = doc_path
            .strip_prefix(&root.prefix())
            .context("Expected a document path.")?;
        let path =
            check_relpath_syntax(relative, &root).context("Invalid review document path.")?;
        let Target::Feature(feature) = Target::of_doc(&path, &root) else {
            anyhow::bail!("Reviews require a feature document.");
        };
        let project = ctx.project();
        ensure!(
            project
                .tree
                .get(&path)
                .is_some_and(|doc| { !doc.via_symlink && doc.size <= MAX_EDIT_BYTES as u64 }),
            "Document is not available for review."
        );
        let trace_doc = project
            .features
            .iter()
            .find(|f| f.name == feature)
            .and_then(|f| f.trace.documents.iter().find(|doc| doc.path == path))
            .filter(|doc| doc.settleable)
            .context("Document is not available for review.")?;
        let mut paths = bundle_files(&project, &path);
        paths.insert(0, path.clone());
        let doc = Self {
            feature,
            doc_key: doc_key(&path),
            doc_path: doc_path.to_owned(),
            paths,
            settled: trace_doc.settle == SettleState::Settled,
        };
        Ok((doc, trace_doc.role))
    }

    pub fn feature(&self) -> &str {
        &self.feature
    }

    #[cfg(test)]
    pub(super) fn for_test(feature: &str, doc_key: String, path: PathBuf) -> Self {
        Self {
            feature: feature.into(),
            doc_key,
            doc_path: path.to_string_lossy().into_owned(),
            paths: vec![path],
            settled: false,
        }
    }
}

pub(super) fn versions(ctx: &PlanContext) -> Result<Arc<Versions>> {
    ctx.services()
        .live()
        .and_then(|live| live.versions.get().cloned())
        .context("Review versions are unavailable.")
}

pub fn panel(ctx: &PlanContext, person: &Person, doc: &ReviewDocument) -> Result<ReviewPanelView> {
    require(ctx, person, &doc.feature, Action::ReadComments)?;
    if requests::reconcile_document(ctx, doc)? {
        return publish(ctx, doc, None);
    }
    build(ctx, doc)
}

pub(super) fn build(ctx: &PlanContext, doc: &ReviewDocument) -> Result<ReviewPanelView> {
    let store = Records::of(ctx).context("Reviews require hosted mode.")?;
    let (inputs, settled) = store.read(|conn| panel_inputs(conn, doc))?;
    let versions = versions(ctx)?;
    let path = live_path(Path::new(&doc.doc_path), &ctx.docs_root()?)
        .context("Invalid review document path.")?;
    let current_version = versions.latest(path)?.map(|version| version.0);
    let people = load_people(&store, &inputs, settled.as_ref())?;
    Ok(ReviewPanelView {
        doc_key: doc.doc_key.clone(),
        doc_path: doc.doc_path.clone(),
        reviewers: reviewer_views(&inputs, &versions, &doc.paths, &people),
        open_threads: inputs.open_threads,
        settled: settled.map(|(id, at, version)| SettledView {
            by: person_view(&people, &id),
            at,
            version,
        }),
        current_version,
    })
}

pub(super) fn reviewer_views(
    inputs: &SnapshotInputs,
    versions: &Versions,
    paths: &[PathBuf],
    people: &BTreeMap<PersonId, PersonView>,
) -> Vec<ReviewerView> {
    let snapshot = settle::snapshot(
        inputs,
        &|path, version| {
            let path = live_path_stored(path).context("Invalid review version path.")?;
            versions.changed_since(path, version)
        },
        paths,
    );
    snapshot
        .reviewers
        .into_iter()
        .map(|state| reviewer_view(state, inputs, people))
        .collect()
}

type SettledRecord = (PersonId, String, String);

fn panel_inputs(
    conn: &Connection,
    doc: &ReviewDocument,
) -> Result<(SnapshotInputs, Option<SettledRecord>)> {
    let inputs = SnapshotInputs {
        requests: requests_of(conn, &doc.feature, &doc.doc_key)?,
        answers: answers_of(conn, &doc.feature, &doc.doc_key)?,
        open_threads: counts(conn, &doc.feature)?
            .into_iter()
            .find(|count| count.doc_key == doc.doc_key)
            .map_or(0, |count| count.open),
    };
    let settled = if doc.settled {
        conn.query_row(
            "SELECT settled_by, settled_at, version FROM settle_snapshots
             WHERE feature = ?1 AND doc_key = ?2 ORDER BY settled_at DESC, rowid DESC LIMIT 1",
            params![doc.feature, doc.doc_key],
            |row| Ok((PersonId(row.get(0)?), row.get(1)?, row.get(2)?)),
        )
        .optional()
        .context("Read latest review settlement.")?
    } else {
        None
    };
    Ok((inputs, settled))
}

pub(super) fn load_people(
    store: &Records,
    inputs: &SnapshotInputs,
    settled: Option<&SettledRecord>,
) -> Result<BTreeMap<PersonId, PersonView>> {
    let mut ids = BTreeSet::new();
    for row in &inputs.requests {
        ids.extend([row.reviewer.clone(), row.requested_by.clone()]);
    }
    ids.extend(inputs.answers.iter().map(|row| row.reviewer.clone()));
    if let Some((id, _, _)) = settled {
        ids.insert(id.clone());
    }
    Ok(
        people::get_many(store, &ids.into_iter().collect::<Vec<_>>())?
            .iter()
            .map(|person| (person.id.clone(), PersonView::from(person)))
            .collect(),
    )
}

fn person_view(people: &BTreeMap<PersonId, PersonView>, id: &PersonId) -> PersonView {
    people
        .get(id)
        .cloned()
        .unwrap_or_else(|| unknown_person(id))
}

pub(super) fn unknown_person(id: &PersonId) -> PersonView {
    PersonView {
        id: id.0.clone(),
        display_name: id.0.clone(),
        email: None,
        avatar: None,
    }
}

fn reviewer_view(
    state: ReviewerState,
    inputs: &SnapshotInputs,
    people: &BTreeMap<PersonId, PersonView>,
) -> ReviewerView {
    let answers = inputs
        .answers
        .iter()
        .rev()
        .filter(|row| row.reviewer == state.reviewer);
    let active_answer = answers.clone().next().filter(|_| state.version.is_some());
    let request = displayed_request(&inputs.requests, &state.reviewer, active_answer);
    let (note, thread, at, withdrawn_reason) = match (active_answer, request) {
        (Some(answer), _) => (
            answer.note.clone(),
            answer.thread.clone(),
            Some(answer.answered_at.clone()),
            None,
        ),
        (_, Some(row)) if state.state == ReviewState::Withdrawn => (
            row.note.clone(),
            None,
            row.withdrawn_at.clone(),
            row.withdrawn_reason,
        ),
        (_, Some(row)) => (row.note.clone(), None, Some(row.requested_at.clone()), None),
        _ => (None, None, None, None),
    };
    ReviewerView {
        person: person_view(people, &state.reviewer),
        state: state.state,
        version: state.version.map(|version| version.0),
        unrequested: state.unrequested,
        requested_by: request.map(|row| person_view(people, &row.requested_by)),
        note,
        thread,
        at,
        withdrawn_reason,
        changed_since: state.state == ReviewState::ChangesRequested && state.changed_since,
        history: answers.map(answer_view).collect(),
    }
}

fn displayed_request<'a>(
    requests: &'a [RequestRow],
    reviewer: &PersonId,
    answer: Option<&AnswerRow>,
) -> Option<&'a RequestRow> {
    if let Some(open) = requests
        .iter()
        .rev()
        .find(|row| &row.reviewer == reviewer && row.withdrawn_at.is_none())
    {
        return Some(open);
    }
    match answer {
        Some(answer) => {
            let id = answer.request.as_deref()?;
            requests.iter().find(|row| row.id == id)
        }
        None => requests.iter().rev().find(|row| &row.reviewer == reviewer),
    }
}

fn answer_view(row: &AnswerRow) -> ReviewAnswerView {
    ReviewAnswerView {
        verdict: row.verdict,
        version: row.version.clone(),
        note: row.note.clone(),
        thread: row.thread.clone(),
        at: row.answered_at.clone(),
    }
}

/// Publish a committed review change and return the same panel sent to members.
pub fn publish(
    ctx: &PlanContext,
    doc: &ReviewDocument,
    actor: Option<&PersonId>,
) -> Result<ReviewPanelView> {
    let panel = publish_panel(ctx, doc);
    emit(ctx, &doc.feature, &doc.doc_key, actor);
    panel
}

pub(super) fn publish_panel(ctx: &PlanContext, doc: &ReviewDocument) -> Result<ReviewPanelView> {
    let panel = build(ctx, doc)?;
    push::to_members(
        ctx,
        &doc.feature,
        &PlanMessage::Reviews(ReviewsMessage::Panel {
            feature: doc.feature.clone(),
            doc_path: doc.doc_path.clone(),
            panel: panel.clone(),
        }),
    );
    Ok(panel)
}

pub(super) fn emit(ctx: &PlanContext, feature: &str, doc_key: &str, actor: Option<&PersonId>) {
    CollabEvents::of(ctx).emit(
        ctx,
        CollabEvent {
            feature: feature.to_owned(),
            actor: actor.cloned(),
            kind: CollabKind::Review {
                doc_key: doc_key.to_owned(),
            },
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan_server::collab::comments::{anchor, records, threads};
    use crate::plan_server::hosted::access::FeatureRole;

    #[test]
    fn test_panel_counts_threads_anchored_in_a_second_document() -> Result<()> {
        let home = "doc/product/alpha/section_01.md";
        let second = "doc/product/alpha/section_02.md";
        let path = PathBuf::from(second);
        let doc = ReviewDocument::for_test("alpha", doc_key(&path), path);
        let mut conn = Connection::open_in_memory()?;
        conn.execute_batch(records::SCHEMA.sql)?;
        conn.execute_batch(super::super::records::SCHEMA.sql)?;
        let tx = conn.transaction()?;
        let selection = anchor::selection("review", "review", 0, 6)?;
        let passages = [home, second, second].map(|path| threads::Passage {
            doc_path: path.into(),
            anchor: selection.clone(),
            version: None,
        });
        let thread = threads::NewThread {
            feature: "alpha",
            doc_path: home,
            kind: records::ThreadKind::Passage,
            passages: &passages,
            summary_id: None,
            summary_quote: None,
        };
        threads::start(
            &tx,
            thread,
            &PersonId("reviewer".into()),
            FeatureRole::Commenter,
            "Open on both",
            "2026-12-05T10:00:00Z",
        )?;
        assert_eq!(panel_inputs(&tx, &doc)?.0.open_threads, 1);
        Ok(())
    }
}
