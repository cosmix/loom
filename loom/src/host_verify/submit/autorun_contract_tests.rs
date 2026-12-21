//! Contract: the autorun decision table and `submit_if_idle`.

use chrono::Utc;

use super::quiet::{
    decide_autorun, submit_if_idle, AutorunAction, AutorunKind, AutorunMarker, AutorunView,
};
use super::{submit, Submission, SubmitRequest};
use crate::host_verify::store::{load_current, save_current};
use crate::host_verify::tests_submit::state_root;
use crate::host_verify::{JobKind, JobRecord, JobState};
use crate::verify::criteria::CachePolicy;

const STAGE: &str = "stage-a";
const HEAD: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const D0: &str = "0000000000000000000000000000000000000000000000000000000000000000";
const D1: &str = "1111111111111111111111111111111111111111111111111111111111111111";
const D2: &str = "2222222222222222222222222222222222222222222222222222222222222222";

fn record(kind: JobKind, state: JobState, requests: &[&str], session: &str) -> JobRecord {
    JobRecord {
        id: "job-1".to_string(),
        submission_order: 1,
        stage_id: STAGE.to_string(),
        session_id: session.to_string(),
        kind,
        head: HEAD.to_string(),
        tree_digest: D1.to_string(),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        at_base: false,
        state,
        requests: requests.iter().map(|id| id.to_string()).collect(),
        queued_at: Utc::now(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
    }
}

fn base_view<'a>(kind: AutorunKind) -> AutorunView<'a> {
    AutorunView {
        kind,
        session_id: "s1",
        writing: false,
        started: true,
        settled: true,
        quiet_key: "k1",
        marker: None,
        live: None,
    }
}

fn unsettled(view: AutorunView<'_>) -> AutorunView<'_> {
    AutorunView {
        settled: false,
        ..view
    }
}

fn marker(session: &str, key: &str) -> AutorunMarker {
    AutorunMarker {
        session_id: session.to_string(),
        quiet_key: key.to_string(),
        job_id: None,
    }
}

#[test]
fn autorun_holds_while_a_writer_is_out() {
    let writing = AutorunView {
        writing: true,
        ..base_view(AutorunKind::Standard)
    };
    let with = |live| decide_autorun(&AutorunView { live, ..writing });
    let own = record(JobKind::Check, JobState::Running, &["autorun-1"], "s1");
    let mixed = record(
        JobKind::Check,
        JobState::Running,
        &["autorun-1", "r1"],
        "s1",
    );
    let complete = record(JobKind::Complete, JobState::Queued, &["autorun-2"], "s1");

    assert_eq!(with(None), AutorunAction::Wait);
    assert_eq!(with(Some(&own)), AutorunAction::CancelOwn);
    assert_eq!(with(Some(&mixed)), AutorunAction::Wait);
    assert_eq!(with(Some(&complete)), AutorunAction::Wait);
}

#[test]
fn autorun_submits_once_per_quiet_point() {
    let standard = base_view(AutorunKind::Standard);
    let integration = AutorunView {
        started: false,
        ..base_view(AutorunKind::IntegrationVerify)
    };
    let decide = |view: AutorunView<'_>| decide_autorun(&view);
    let same = marker("s1", "k1");
    let other_key = marker("s1", "k0");
    let other_session = marker("s0", "k1");
    let foreign = record(JobKind::Check, JobState::Queued, &["r9"], "other");

    assert_eq!(decide(standard), AutorunAction::Evaluate);
    assert_eq!(decide(unsettled(standard)), AutorunAction::Wait);
    let with_marker = |m| AutorunView {
        marker: Some(m),
        ..standard
    };
    assert_eq!(decide(with_marker(&same)), AutorunAction::Wait);
    assert_eq!(decide(with_marker(&other_key)), AutorunAction::Evaluate);
    assert_eq!(decide(with_marker(&other_session)), AutorunAction::Evaluate);
    let not_started = AutorunView {
        started: false,
        ..standard
    };
    assert_eq!(decide(not_started), AutorunAction::Wait);
    assert_eq!(decide(integration), AutorunAction::Evaluate);
    assert_eq!(decide(unsettled(integration)), AutorunAction::Wait);
    let marked = AutorunView {
        marker: Some(&same),
        ..integration
    };
    assert_eq!(decide(marked), AutorunAction::Wait);
    let live = AutorunView {
        live: Some(&foreign),
        ..standard
    };
    assert_eq!(decide(live), AutorunAction::Wait);
}

fn req<'a>(id: &'a str, kind: JobKind, digest: &'a str) -> SubmitRequest<'a> {
    SubmitRequest {
        stage_id: STAGE,
        session_id: "s1",
        request_id: id,
        kind,
        head: HEAD,
        tree_digest: digest,
        cache: CachePolicy::Use,
        criteria: None,
    }
}

fn queued(submission: Submission) -> JobRecord {
    match submission {
        Submission::Queued(record) => record,
        other => panic!("expected Submission::Queued, got {other:?}"),
    }
}

fn pass(work: &std::path::Path, mut job: JobRecord) {
    job.state = JobState::Passed;
    job.started_at = Some(Utc::now());
    job.finished_at = Some(Utc::now());
    save_current(work, &job).unwrap();
}

#[test]
fn autorun_never_supersedes_a_live_job() {
    let (_dir, work) = state_root();
    let now = Utc::now();
    let complete = queued(submit(&work, &req("c1", JobKind::Complete, D0), now).unwrap());

    let auto = req("autorun-1", JobKind::Check, D2);
    assert!(submit_if_idle(&work, &auto, now).unwrap().is_none());
    let current = load_current(&work, STAGE).unwrap().unwrap();
    assert_eq!(current.id, complete.id);
    assert_eq!(current.state, JobState::Queued);
    pass(&work, current);

    let check = queued(submit(&work, &req("r2", JobKind::Check, D1), now).unwrap());
    assert!(submit_if_idle(&work, &auto, now).unwrap().is_none());
    let current = load_current(&work, STAGE).unwrap().unwrap();
    assert_eq!(current.id, check.id);
    assert_eq!(current.state, JobState::Queued);
    pass(&work, current);

    let job = submit_if_idle(&work, &auto, now).unwrap().unwrap();
    assert_eq!(job.kind, JobKind::Check);
    assert_eq!(job.criteria, None);
    assert_eq!(job.requests, ["autorun-1"]);
    assert_eq!(load_current(&work, STAGE).unwrap().unwrap().id, job.id);
}
