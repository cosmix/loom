//! Admission of a test job, and the end of a stage's live ones.

use std::path::Path;

use anyhow::Result;
use chrono::Utc;

use super::dir::printable;
use super::wire::MAX_LIVE_TEST_JOBS;
use super::{
    job_ids, load_record, lock_tests, refusals, retention, save_record, save_request, Claim,
    RefusalKind, TestRefusal, TestRequest, TestSubmission,
};
use crate::fs::session_files::load_session_exact;
use crate::fs::stage_store::load_stage;
use crate::host_verify::{bounded_detail, new_job_id, store, JobKind, JobRecord, JobState};
use crate::models::session::SessionStatus;
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::native_worker::index::{stage_disposition, NativeDisposition};
use crate::validation::validate_id;
use crate::verify::criteria::CachePolicy;

/// Queue `request`, or say why not. With a claim the job takes the claim's
/// id, and a job that already has it is answered `Queued` and left as it is,
/// whatever the stage has become since.
pub(crate) fn queue_test_job(
    work_dir: &Path,
    request: &TestRequest,
    claim: Option<&Claim<'_>>,
) -> Result<TestSubmission> {
    let stage_id = &request.stage_id;
    if let Some(queued) = already_queued(work_dir, stage_id, claim)? {
        return Ok(queued);
    }
    if let Err(refusal) = admit(work_dir, request) {
        return Ok(TestSubmission::Refused(refusal));
    }
    let _lock = lock_tests(work_dir, stage_id)?;
    if let Some(queued) = already_queued(work_dir, stage_id, claim)? {
        return Ok(queued);
    }
    if live_count(work_dir, stage_id)? >= MAX_LIVE_TEST_JOBS {
        return Ok(TestSubmission::Refused(TestRefusal {
            kind: RefusalKind::Capacity,
            reason: format!(
                "{MAX_LIVE_TEST_JOBS} test jobs of this stage are queued or running; run it again when one ends"
            ),
        }));
    }
    if let Err(error) = retention::prune(work_dir, stage_id) {
        tracing::warn!(stage = %stage_id, error = %format!("{error:#}"),
            "could not prune old test jobs");
    }
    let record = queued_record(stage_id, claim);
    save_request(work_dir, stage_id, &record.id, request)?;
    save_record(work_dir, &record)?;
    Ok(TestSubmission::Queued { job_id: record.id })
}

fn already_queued(
    work_dir: &Path,
    stage_id: &str,
    claim: Option<&Claim<'_>>,
) -> Result<Option<TestSubmission>> {
    let Some(claim) = claim.filter(|_| validate_id(stage_id).is_ok()) else {
        return Ok(None);
    };
    let record = load_record(work_dir, stage_id, claim.job_id)?;
    Ok(record.map(|record| TestSubmission::Queued { job_id: record.id }))
}

fn admit(work_dir: &Path, request: &TestRequest) -> Result<(), TestRefusal> {
    let stage = validate_id(&request.stage_id)
        .and_then(|()| load_stage(&request.stage_id, work_dir))
        .map_err(|error| refusals::permanent(&format!("the stage cannot be read: {error:#}")))?;
    if stage.stage_type == StageType::Knowledge {
        return Err(refusals::permanent(
            "a knowledge stage runs in the repository root, which every checkout session can write",
        ));
    }
    if !matches!(
        stage.status,
        StageStatus::Executing | StageStatus::WaitingForInput
    ) {
        return Err(not_live("the stage is not executing"));
    }
    if !has_agent(work_dir, &stage) {
        return Err(not_live(
            "the stage has neither a running session nor an active native worker",
        ));
    }
    refusals::check(work_dir, &stage, request)
}

fn not_live(reason: &str) -> TestRefusal {
    TestRefusal {
        kind: RefusalKind::NotLive,
        reason: reason.to_string(),
    }
}

/// Whether the records name an agent that could use the answer. A record that
/// cannot be read is unknown and refuses nothing. No process is probed: the
/// drain cancels the job of a session that died with its record `Running`.
fn has_agent(work_dir: &Path, stage: &Stage) -> bool {
    session_running(work_dir, stage.session.as_deref())
        || session_running(work_dir, stage.unit_record.contract_session.as_deref())
        || stage_disposition(work_dir, &stage.id) != NativeDisposition::None
}

fn session_running(work_dir: &Path, session_id: Option<&str>) -> bool {
    session_id.is_some_and(|id| {
        load_session_exact(work_dir, id).map_or(true, |session| {
            session.is_some_and(|session| session.status == SessionStatus::Running)
        })
    })
}

fn queued_record(stage_id: &str, claim: Option<&Claim<'_>>) -> JobRecord {
    JobRecord {
        id: claim.map_or_else(new_job_id, |claim| claim.job_id.to_string()),
        submission_order: 0,
        stage_id: stage_id.to_string(),
        session_id: String::new(),
        kind: JobKind::Test,
        head: String::new(),
        tree_digest: String::new(),
        cache: CachePolicy::default(),
        criteria: None,
        contracts: false,
        at_base: false,
        state: JobState::Queued,
        requests: claim
            .and_then(|claim| claim.request_id.map(str::to_string))
            .into_iter()
            .collect(),
        queued_at: Utc::now(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
    }
}

/// The ids of the stage's queued and running test jobs, and the first error
/// met on a record that does not read.
fn live_ids(work_dir: &Path, stage_id: &str) -> Result<(Vec<String>, Option<anyhow::Error>)> {
    let (mut ids, mut failure) = (Vec::new(), None);
    for id in job_ids(work_dir, stage_id)? {
        match load_record(work_dir, stage_id, &id) {
            Ok(Some(record)) if !record.state.is_terminal() => ids.push(id),
            Ok(_) => {}
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    Ok((ids, failure))
}

/// One damaged record must not stop a stage's tests for good, so admission
/// counts the readable ones.
fn live_count(work_dir: &Path, stage_id: &str) -> Result<usize> {
    let (ids, failure) = live_ids(work_dir, stage_id)?;
    if let Some(error) = failure {
        tracing::warn!(stage = %stage_id, error = %format!("{error:#}"),
            "a test job record does not read and is not counted");
    }
    Ok(ids.len())
}

/// Whether a test job of the stage is queued or running. A record that cannot
/// be read is an error unless another job already answers the question.
pub(crate) fn live(work_dir: &Path, stage_id: &str) -> Result<bool> {
    let (ids, failure) = live_ids(work_dir, stage_id)?;
    match failure {
        Some(error) if ids.is_empty() => Err(error),
        _ => Ok(!ids.is_empty()),
    }
}

/// Cancel every queued or running test job of the stage; returns how many. A
/// record that cannot be read or saved stops none of the others and is the
/// error returned after them.
///
/// The stage lock is the one the runner's `compare_and_set` holds when it
/// moves a record: under the tests lock a job starting at that moment would
/// overwrite the cancellation.
pub(crate) fn cancel_live(work_dir: &Path, stage_id: &str, reason: &str) -> Result<usize> {
    let (ids, mut failure) = live_ids(work_dir, stage_id)?;
    let mut cancelled = 0;
    if !ids.is_empty() {
        let _lock = store::lock_stage(work_dir, stage_id)?;
        for id in &ids {
            match cancel_one(work_dir, stage_id, id, reason) {
                Ok(true) => cancelled += 1,
                Ok(false) => {}
                Err(error) => {
                    failure.get_or_insert(error);
                }
            }
        }
    }
    failure.map_or(Ok(cancelled), Err)
}

/// Called under the stage lock.
fn cancel_one(work_dir: &Path, stage_id: &str, job_id: &str, reason: &str) -> Result<bool> {
    let Some(mut record) = load_record(work_dir, stage_id, job_id)? else {
        return Ok(false);
    };
    if record.state.is_terminal() {
        return Ok(false);
    }
    record.state = JobState::Cancelled;
    record.detail = Some(bounded_detail(&printable(reason)));
    record.finished_at = Some(Utc::now());
    save_record(work_dir, &record)?;
    Ok(true)
}
