//! How a finished freeze job that did not freeze words and records its
//! refusal.
//!
//! Format failures, compile rejections at the base, and changed bound files
//! return to the writer for repair. Timeouts alone, unavailable bases, and
//! interrupted or daemon-stopped runs return for a rerun. These routes share
//! the session's return count (`refusal::record_static_refusal`). The third
//! return and other failures are filed as `freeze-refusal` disputes.

use std::path::Path;

use anyhow::Result;

use super::apply::Applied;
use super::child::SUMMARY_MAX_BYTES;
use super::{store, JobRecord, JobResult};
use crate::models::dispute::truncate_to_byte_limit;
use crate::verify::contracts::changes::HIDDEN_HARNESS_MARK;
use crate::verify::contracts::freeze::{
    BASE_UNAVAILABLE_MARK, BUILD_AT_BASE_MARK, CHECKOUT_CHANGED_MARK, FILES_MOVED_MARK,
    UNFINISHED_MARK,
};
use crate::verify::contracts::refusal::{
    problem_lines, record_job_refusal, record_static_refusal, run_output_line, JobRefusalOrigin,
    StaticRefusal, INFRASTRUCTURE_PREFIX, STATIC_RETURN_LIMIT,
};

/// Most bytes of the refusal a failed run records: the whole summaries of four
/// outcomes. A contract that does not build at the base takes its sentence and
/// up to 4000 bytes of output, whose last lines matter most, and
/// each contract of the run adds its own.
pub(super) const REFUSAL_MAX_BYTES: usize = 4 * SUMMARY_MAX_BYTES;
pub(super) const NEWER_REFUSAL: &str = "a newer freeze refusal is recorded";

/// The label of the freeze job's static gate outcome.
const FORMAT_LABEL: &str = "format";

/// Starts the message of a refusal recorded for the tick to file.
const FILED_PREFIX: &str = "filed as a freeze-refusal dispute: ";

/// Each failing outcome's label and summary, loom's own judgement, then the
/// run's error, else the job's detail. The error and the detail are quoted as
/// one run-output line each ([`run_output_line`]): they can carry the child's
/// log and the contract run's output, which the writer's tests print. A result
/// that cannot be read counts as none, so the refusal still carries the
/// detail.
pub(super) fn failure_message(work_dir: &Path, record: &JobRecord) -> String {
    let result = load_result(work_dir, record);
    format_failure_message(record, result.as_ref())
}

fn format_failure_message(record: &JobRecord, result: Option<&JobResult>) -> String {
    let mut lines: Vec<String> = result
        .iter()
        .flat_map(|result| &result.criteria)
        .filter(|outcome| !outcome.passed)
        .map(|outcome| format!("{}: {}", outcome.label, outcome.summary))
        .collect();
    lines.extend(
        result
            .and_then(|result| result.error.as_deref())
            .map(run_output_line),
    );
    if lines.is_empty() {
        let line = match record.detail.as_deref() {
            Some(detail) => run_output_line(detail),
            None => "the contract run failed".to_string(),
        };
        lines.push(line);
    }
    lines.join("\n")
}

/// The job's saved result; one that cannot be read counts as none.
fn load_result(work_dir: &Path, record: &JobRecord) -> Option<JobResult> {
    store::load_result(work_dir, &record.stage_id, &record.id).unwrap_or_else(|error| {
        tracing::warn!(
            job = %record.id,
            error = %format!("{error:#}"),
            "cannot read a freeze job's result",
        );
        None
    })
}

enum FailureRoute {
    Writer,
    Rerun,
    ResumeBuild,
    Dispute,
}

/// Return a result with only format failures, build-at-base refusals, or
/// contract timeouts to the writer. Timeouts alone ask for a rerun to resume
/// the build. With a saved error, moved bound files and a hidden harness file
/// return for repair and an
/// unavailable base returns for a rerun. Other results go to dispute.
fn static_failure(result: Option<&JobResult>) -> FailureRoute {
    use FailureRoute::*;

    let Some(result) = result else {
        return Dispute;
    };
    if let Some(error) = &result.error {
        return if error.starts_with(BASE_UNAVAILABLE_MARK) {
            Rerun
        } else if [FILES_MOVED_MARK, CHECKOUT_CHANGED_MARK, HIDDEN_HARNESS_MARK]
            .iter()
            .any(|mark| error.contains(mark))
        {
            Writer
        } else {
            Dispute
        };
    }

    let mut route = Dispute;
    for outcome in result.criteria.iter().filter(|outcome| !outcome.passed) {
        let is_contract = outcome.label.starts_with("contract:");
        if outcome.label == FORMAT_LABEL
            || (is_contract && outcome.summary.contains(BUILD_AT_BASE_MARK))
        {
            route = Writer;
        } else if is_contract && outcome.summary.contains(UNFINISHED_MARK) {
            if matches!(route, Dispute) {
                route = ResumeBuild;
            }
        } else {
            return Dispute;
        }
    }
    route
}

/// Apply the refusal route, counting writer returns against the session limit.
pub(super) fn refuse_failed(work_dir: &Path, record: &JobRecord) -> Result<Applied> {
    let result = load_result(work_dir, record);
    let message = format_failure_message(record, result.as_ref());
    match static_failure(result.as_ref()) {
        FailureRoute::Writer => return_to_writer(work_dir, record, &message),
        FailureRoute::Rerun => return_infrastructure(work_dir, record, &message),
        FailureRoute::ResumeBuild => return_infrastructure(
            work_dir,
            record,
            &format!(
                "the base checkout keeps what this run built: run the freeze again\n{message}"
            ),
        ),
        FailureRoute::Dispute => refuse(work_dir, record, &message),
    }
}

/// Return an interrupted or daemon-stopped run to the waiting writer, which
/// is told to rerun the freeze; it shares the session's count and limit with
/// the static refusals, and its first problem is [`INFRASTRUCTURE_PREFIX`]ed
/// so a filed one still tells the adjudicator to have the freeze rerun.
pub(super) fn return_infrastructure(
    work_dir: &Path,
    record: &JobRecord,
    message: &str,
) -> Result<Applied> {
    let message = format!("{INFRASTRUCTURE_PREFIX}{message}");
    return_to_writer(work_dir, record, &message)
}

pub(super) fn return_to_writer(
    work_dir: &Path,
    record: &JobRecord,
    message: &str,
) -> Result<Applied> {
    let message = truncate_to_byte_limit(message, REFUSAL_MAX_BYTES);
    let recorded = record_static_refusal(
        work_dir,
        &record.stage_id,
        &record.session_id,
        origin(record),
        &problem_lines(&message),
    )?;
    Ok(match recorded {
        StaticRefusal::Returned { count } => Applied::FreezeRefused(format!(
            "returned to the contract writer ({count} of {STATIC_RETURN_LIMIT}): fix what the \
             output above names and run loom stage contracts freeze {} again\n{message}",
            record.stage_id
        )),
        StaticRefusal::Filed => Applied::FreezeRefused(format!("{FILED_PREFIX}{message}")),
        StaticRefusal::Superseded => superseded(),
    })
}

/// Record the refusal `message`, cut to [`REFUSAL_MAX_BYTES`], for the job's session: one
/// problem per line. The tick step files it while that session is still the
/// stage's contract writer, and drops it otherwise.
pub(super) fn refuse(work_dir: &Path, record: &JobRecord, message: &str) -> Result<Applied> {
    let message = truncate_to_byte_limit(message, REFUSAL_MAX_BYTES);
    let recorded = record_job_refusal(
        work_dir,
        &record.stage_id,
        &record.session_id,
        origin(record),
        &problem_lines(&message),
    )?;
    if recorded {
        Ok(Applied::FreezeRefused(format!("{FILED_PREFIX}{message}")))
    } else {
        Ok(superseded())
    }
}

/// [`refuse`] a run that failed through no one's change.
pub(super) fn refuse_infrastructure(
    work_dir: &Path,
    record: &JobRecord,
    message: &str,
) -> Result<Applied> {
    refuse(
        work_dir,
        record,
        &format!("{INFRASTRUCTURE_PREFIX}{message}"),
    )
}

fn origin(record: &JobRecord) -> JobRefusalOrigin {
    JobRefusalOrigin {
        job_id: record.id.clone(),
        submission_order: record.submission_order,
    }
}

fn superseded() -> Applied {
    Applied::Ignored(NEWER_REFUSAL.to_string())
}
