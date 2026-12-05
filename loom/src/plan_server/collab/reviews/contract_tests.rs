//! Contracts for reviews: an approval goes stale on any later version of the document or its
//! brief bundle, a settle snapshot records every reviewer and the open threads, and a reviewer
//! lowered to viewer has their open requests in that feature withdrawn.

use std::path::{Path, PathBuf};

use anyhow::bail;

use super::records::{
    insert_answer, insert_request, AnswerRow, RequestRow, Verdict, SCHEMA as REVIEWS,
};
use super::settle::{inputs, snapshot};
use super::state::{reviewer_states, ReviewState, ReviewerState};
use super::withdraw_on_change;
use crate::plan_server::collab::comments::records::{
    insert_thread, Placement, ThreadKind, ThreadRow, ThreadState, SCHEMA as COMMENTS,
};
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::hosted::membership::{MembershipChange, MembershipChangeKind, RoleSubject};
use crate::plan_server::live::versions::VersionId;
use crate::plan_server::records::Records;

const DOC: &str = "doc/product/alpha/section_01.md";
const PLAN: &str = "doc/plans/alpha/PLAN-x.md";
const BRIEF: &str = "doc/plans/alpha/briefs/x/common.md";
const BRIEF_2: &str = "doc/plans/alpha/briefs/x/build/b1.md";

fn person(id: &str) -> PersonId {
    PersonId(id.to_string())
}

fn request(id: &str, feature: &str, reviewer: &str) -> RequestRow {
    RequestRow {
        id: id.to_string(),
        feature: feature.to_string(),
        doc_key: DOC.to_string(),
        doc_path: DOC.to_string(),
        reviewer: person(reviewer),
        requested_by: person("owner"),
        note: None,
        requested_at: "2026-12-05T08:00:00Z".to_string(),
        withdrawn_at: None,
        withdrawn_by: None,
        withdrawn_reason: None,
    }
}

/// An answer on `version`, with one `[path, version]` baseline per entry of `baselines`.
fn answer(
    id: &str,
    reviewer: &str,
    verdict: Verdict,
    at: &str,
    baselines: &[(&str, &str)],
) -> AnswerRow {
    let pairs: Vec<[&str; 2]> = baselines.iter().map(|(path, v)| [*path, *v]).collect();
    AnswerRow {
        id: id.to_string(),
        feature: "alpha".to_string(),
        doc_key: DOC.to_string(),
        doc_path: DOC.to_string(),
        reviewer: person(reviewer),
        // p1 holds request r1 in every scenario; everyone else answers unrequested.
        request: (reviewer == "p1").then(|| "r1".to_string()),
        verdict,
        note: None,
        thread: None,
        version: baselines[0].1.to_string(),
        answered_at: at.to_string(),
        versions_json: serde_json::to_string(&pairs).expect("baselines as JSON"),
        client_id: Some(format!("client-{id}")),
    }
}

fn paths(list: &[&str]) -> Vec<PathBuf> {
    list.iter().map(PathBuf::from).collect()
}

fn state_of<'a>(states: &'a [ReviewerState], reviewer: &str) -> &'a ReviewerState {
    states
        .iter()
        .find(|state| state.reviewer == person(reviewer))
        .unwrap_or_else(|| panic!("a state for {reviewer}"))
}

fn name(state: &ReviewState) -> &'static str {
    match state {
        ReviewState::Requested => "requested",
        ReviewState::Approved => "approved",
        ReviewState::Stale => "stale",
        ReviewState::ChangesRequested => "changes_requested",
        ReviewState::Withdrawn => "withdrawn",
    }
}

/// The state name `reviewer` holds in `states`.
fn named(states: &[ReviewerState], reviewer: &str) -> &'static str {
    name(&state_of(states, reviewer).state)
}

fn version(id: &str) -> Option<VersionId> {
    Some(VersionId(id.to_string()))
}

#[test]
fn an_approval_goes_stale_on_any_later_version() {
    let requests = [request("r1", "alpha", "p1")];
    let docs = paths(&[DOC]);
    let v1 = [answer(
        "a1",
        "p1",
        Verdict::Approve,
        "2026-12-05T09:00:00Z",
        &[(DOC, "v1")],
    )];
    let changed = |_: &Path, v: &VersionId| anyhow::Ok(v.0 == "v1");
    let unchanged = |_: &Path, _: &VersionId| anyhow::Ok(false);
    let stale = reviewer_states(&requests, &v1, &changed, &docs);
    assert_eq!(named(&stale, "p1"), "stale");
    assert_eq!(state_of(&stale, "p1").version, version("v1"));
    let current = reviewer_states(&requests, &v1, &unchanged, &docs);
    assert_eq!(named(&current, "p1"), "approved");

    changes_requested_notes_the_move(&requests, &changed, &docs);
    the_latest_answer_decides(&requests, v1[0].clone(), &changed, &docs);
}

fn changes_requested_notes_the_move(
    requests: &[RequestRow],
    changed: &dyn Fn(&Path, &VersionId) -> anyhow::Result<bool>,
    docs: &[PathBuf],
) {
    let changes = [answer(
        "a1",
        "p1",
        Verdict::Changes,
        "2026-12-05T09:00:00Z",
        &[(DOC, "v1")],
    )];
    let asked = reviewer_states(requests, &changes, changed, docs);
    assert_eq!(named(&asked, "p1"), "changes_requested");
    assert!(
        state_of(&asked, "p1").changed_since,
        "changes asked for, and the document moved on"
    );
}

fn the_latest_answer_decides(
    requests: &[RequestRow],
    first: AnswerRow,
    changed: &dyn Fn(&Path, &VersionId) -> anyhow::Result<bool>,
    docs: &[PathBuf],
) {
    let p2 = answer(
        "a2",
        "p2",
        Verdict::Approve,
        "2026-12-05T09:30:00Z",
        &[(DOC, "v1")],
    );
    let later = answer(
        "a3",
        "p1",
        Verdict::Approve,
        "2026-12-05T10:00:00Z",
        &[(DOC, "v2")],
    );
    let answers = [first, p2, later];
    let states = reviewer_states(requests, &answers, changed, docs);
    assert!(
        state_of(&states, "p2").unrequested,
        "p2 answered without a request"
    );
    assert!(!state_of(&states, "p1").unrequested);
    assert_eq!(named(&states, "p1"), "approved");
    assert_eq!(
        state_of(&states, "p1").version,
        version("v2"),
        "the latest answer decides"
    );

    let failing = |_: &Path, v: &VersionId| {
        if v.0 == "v2" {
            bail!("version store unavailable")
        }
        anyhow::Ok(false)
    };
    let unknown = reviewer_states(requests, &answers, &failing, docs);
    assert_eq!(named(&unknown, "p1"), "stale", "an Err is stale");
}

#[test]
fn a_brief_change_stales_a_plan_approval() {
    let requests = [request("r1", "alpha", "p1")];
    let at = "2026-12-05T09:00:00Z";
    let answers = [answer(
        "a1",
        "p1",
        Verdict::Approve,
        at,
        &[(PLAN, "v1"), (BRIEF, "b1")],
    )];
    let brief_changed = |path: &Path, _: &VersionId| anyhow::Ok(path == Path::new(BRIEF));
    let unchanged = |_: &Path, _: &VersionId| anyhow::Ok(false);
    let state = |changed: &dyn Fn(&Path, &VersionId) -> anyhow::Result<bool>, list: &[&str]| {
        let states = reviewer_states(&requests, &answers, changed, &paths(list));
        named(&states, "p1")
    };
    assert_eq!(
        state(&brief_changed, &[PLAN, BRIEF]),
        "stale",
        "a change to a brief of the bundle stales the plan's approval"
    );
    assert_eq!(
        state(&unchanged, &[PLAN, BRIEF, BRIEF_2]),
        "stale",
        "a brief added since the answer has no baseline: stale"
    );
    assert_eq!(
        state(&unchanged, &[PLAN]),
        "stale",
        "a brief removed since the answer: stale"
    );
    assert_eq!(state(&unchanged, &[PLAN, BRIEF]), "approved");
}

fn open_thread(id: &str, doc_key: &str, state: ThreadState) -> ThreadRow {
    let at = "2026-12-05T09:00:00Z".to_string();
    let resolved = state == ThreadState::Resolved;
    ThreadRow {
        id: id.to_string(),
        feature: "alpha".to_string(),
        doc_key: doc_key.to_string(),
        doc_path: doc_key.to_string(),
        kind: ThreadKind::Document,
        placement: Placement::Document,
        summary_id: None,
        summary_quote: None,
        state,
        resolved_by: resolved.then(|| person("p1")),
        resolved_at: resolved.then(|| at.clone()),
        created_by: person("p1"),
        created_at: at.clone(),
        last_activity_at: at,
    }
}

fn settle_records(records: &Records) {
    let approved = answer(
        "a1",
        "p1",
        Verdict::Approve,
        "2026-12-05T09:00:00Z",
        &[(DOC, "v1")],
    );
    let changes = answer(
        "a3",
        "p3",
        Verdict::Changes,
        "2026-12-05T09:10:00Z",
        &[(DOC, "v1")],
    );
    records
        .write(|tx| {
            insert_request(tx, &request("r1", "alpha", "p1"))?;
            insert_request(tx, &request("r2", "alpha", "p2"))?;
            insert_answer(tx, &approved)?;
            insert_answer(tx, &changes)?;
            insert_thread(tx, &open_thread("th-1", DOC, ThreadState::Open))?;
            insert_thread(tx, &open_thread("th-2", DOC, ThreadState::Open))?;
            insert_thread(tx, &open_thread("th-3", DOC, ThreadState::Resolved))?;
            insert_thread(
                tx,
                &open_thread("th-4", "doc/product/alpha/other.md", ThreadState::Open),
            )
        })
        .expect("write review records");
}

#[test]
fn a_settle_records_the_reviews_it_was_made_against() {
    let dir = tempfile::tempdir().expect("temp dir");
    let records = Records::open(dir.path(), &[COMMENTS, REVIEWS]).expect("open records");
    settle_records(&records);
    let read = records
        .read(|conn| inputs(conn, "alpha", DOC))
        .expect("read the settle inputs");
    let unchanged = |_: &Path, _: &VersionId| anyhow::Ok(false);
    let taken = snapshot(&read, &unchanged, &paths(&[DOC]));
    assert_eq!(
        taken.reviewers.len(),
        3,
        "requested and unrequested reviewers all appear"
    );
    assert_eq!(named(&taken.reviewers, "p1"), "approved");
    assert_eq!(named(&taken.reviewers, "p2"), "requested");
    let p3 = state_of(&taken.reviewers, "p3");
    assert_eq!(name(&p3.state), "changes_requested");
    assert!(p3.unrequested, "p3 answered without a request");
    assert_eq!(
        taken.open_threads, 2,
        "resolved threads and other documents are not counted"
    );
}

fn change(feature: &str, who: &str, role: FeatureRole) -> MembershipChange {
    MembershipChange {
        feature: feature.to_string(),
        subject: RoleSubject::Person(person(who)),
        kind: MembershipChangeKind::RoleChanged,
        role,
        actor: Some(person("owner")),
    }
}

#[test]
fn a_reviewer_dropped_to_viewer_is_withdrawn() {
    let requests = [
        request("r1", "alpha", "p1"),
        request("r2", "alpha", "p2"),
        request("r3", "beta", "p1"),
    ];
    let lowered = withdraw_on_change(&change("alpha", "p1", FeatureRole::Viewer), &requests);
    assert_eq!(lowered, ["r1"], "only p1's request on alpha is withdrawn");
    let raised = withdraw_on_change(&change("alpha", "p2", FeatureRole::Editor), &requests);
    assert!(raised.is_empty(), "a raise withdraws nothing: {raised:?}");
    let removed = withdraw_on_change(&change("beta", "p1", FeatureRole::Viewer), &requests);
    assert_eq!(
        removed,
        ["r3"],
        "removing p1's grant on beta withdraws only r3"
    );
}
