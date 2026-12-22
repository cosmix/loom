//! The last ended result of each gate selection, with the inputs outside the
//! tree it ran under (decision C2). A request on the same HEAD, tree,
//! selection and inputs is answered from it as a new terminal job, so nothing
//! runs.

use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use super::quiet::{save_stage_json, stage_rel};
use super::{forget, SubmitRequest};
use crate::fs::safe_fs::MAX_LOG_BYTES;
use crate::fs::stage_store::load_stage;
use crate::host_verify::store_fs::read_in;
use crate::host_verify::{new_job_id, store, JobKind, JobRecord, JobResult, JobState};
use crate::utils::sha256_hex;
use crate::verify::criteria::CachePolicy;

/// The job file that marks a job as an answer to an earlier run. Stage
/// gate-results' `host_verify/history.rs` reads the same file through its own
/// constant to tell an answered job from a run.
pub(crate) const RECORDED_FROM_FILE: &str = "recorded-from";
/// The job file holding the gate inputs a job was submitted under.
pub(crate) const INPUTS_FILE: &str = "gate-inputs";
const FULL_CHECK_KEY: &str = "check-all";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecordedRun {
    pub(crate) record: JobRecord,
    pub(crate) result: JobResult,
    pub(crate) inputs: String,
}

/// The run a recorded answer was copied from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecordedFrom {
    pub(crate) job_id: String,
    pub(crate) finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RecordedAnswer {
    pub(crate) record: JobRecord,
    pub(crate) result: JobResult,
    pub(crate) from: RecordedFrom,
}

fn normalized(criteria: &[usize]) -> Vec<usize> {
    let mut sorted = criteria.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    sorted
}

/// The slot a run of `kind` and selection is remembered under, if it is one.
pub(crate) fn recorded_key(kind: JobKind, criteria: Option<&[usize]>) -> Option<String> {
    match (kind, criteria) {
        (JobKind::Check, None) => Some(FULL_CHECK_KEY.to_string()),
        (JobKind::Check, Some(selected)) if !selected.is_empty() => {
            let joined: Vec<String> = normalized(selected).iter().map(usize::to_string).collect();
            let digest = sha256_hex(joined.join(",").as_bytes());
            Some(format!("check-{}", &digest[..16]))
        }
        (JobKind::Complete, _) => Some("complete".to_string()),
        _ => None,
    }
}

/// The key of a record that may be remembered: not a contracts or at-base check.
fn record_key(record: &JobRecord) -> Option<String> {
    if record.contracts || record.at_base {
        return None;
    }
    recorded_key(record.kind, record.criteria.as_deref())
}

/// Write the gate inputs a recordable job is submitted under next to it. A
/// failure is logged and swallowed: a job whose inputs were not noted is never
/// remembered, which only costs a run later.
pub(crate) fn note_gate_inputs(work_dir: &Path, record: &JobRecord) {
    if record_key(record).is_none() {
        return;
    }
    let noted = load_stage(&record.stage_id, work_dir)
        .and_then(|stage| gate_inputs(&stage, work_dir))
        .and_then(|inputs| {
            store::save_job_file(
                work_dir,
                &record.stage_id,
                &record.id,
                INPUTS_FILE,
                inputs.as_bytes(),
            )
        });
    if let Err(error) = noted {
        tracing::debug!(stage = %record.stage_id, job = %record.id,
            error = %format!("{error:#}"), "gate inputs were not noted");
    }
}

fn recorded_file(key: &str) -> String {
    format!("recorded-{key}.json")
}

/// The run remembered under `key`, if any. A file that does not parse counts
/// as absent: it only costs a run. So does a full check from before a contract
/// failed (`outdate_full_checks`), whichever job wrote it.
pub(crate) fn load_recorded(
    work_dir: &Path,
    stage_id: &str,
    key: &str,
) -> Result<Option<RecordedRun>> {
    let rel = stage_rel(stage_id)?.join(recorded_file(key));
    let Some(bytes) = read_in(work_dir, &rel, MAX_LOG_BYTES)? else {
        return Ok(None);
    };
    let run: RecordedRun = match serde_json::from_slice(&bytes) {
        Ok(run) => run,
        Err(error) => {
            tracing::warn!(path = %rel.display(), %error, "Ignoring a malformed recorded run");
            return Ok(None);
        }
    };
    let ended = key == FULL_CHECK_KEY && outdated(work_dir, &run.record)?;
    Ok((!ended).then_some(run))
}

/// The last remembered unscoped check.
pub(crate) fn last_full_check(work_dir: &Path, stage_id: &str) -> Result<Option<RecordedRun>> {
    load_recorded(work_dir, stage_id, FULL_CHECK_KEY)
}

/// The run `record` ended as, when it qualifies for remembering: it decided
/// (passed or failed), was not itself an answer, has a clean result for its own
/// head, and its noted inputs still match the inputs now.
fn qualifying_run(work_dir: &Path, record: &JobRecord) -> Result<Option<(String, RecordedRun)>> {
    let Some(key) = record_key(record) else {
        return Ok(None);
    };
    if !matches!(record.state, JobState::Passed | JobState::Failed) {
        return Ok(None);
    }
    let (stage, id) = (&record.stage_id, &record.id);
    if store::load_job_file(work_dir, stage, id, RECORDED_FROM_FILE)?.is_some() {
        return Ok(None);
    }
    let Some(result) = store::load_result(work_dir, stage, id)? else {
        return Ok(None);
    };
    if result.error.is_some() || result.job_id != *id || result.head != record.head {
        return Ok(None);
    }
    let Some(noted) = store::load_job_file(work_dir, stage, id, INPUTS_FILE)? else {
        return Ok(None);
    };
    let inputs = gate_inputs(&load_stage(stage, work_dir)?, work_dir)?;
    if noted != inputs.as_bytes() {
        return Ok(None);
    }
    Ok(Some((
        key,
        RecordedRun {
            record: record.clone(),
            result,
            inputs,
        },
    )))
}

/// Remember an ended job as its selection's last result; a job that does not
/// qualify, one of a discarded attempt, or an older one than the stored run,
/// writes nothing.
pub(crate) fn remember_run(work_dir: &Path, record: &JobRecord) -> Result<()> {
    let Some((key, run)) = qualifying_run(work_dir, record)? else {
        return Ok(());
    };
    let _lock = store::lock_stage(work_dir, &record.stage_id)?;
    let newer = load_recorded(work_dir, &record.stage_id, &key)?
        .is_some_and(|stored| stored.record.submission_order > record.submission_order);
    if newer || forget::forgotten(work_dir, record)? {
        return Ok(());
    }
    save_stage_json(work_dir, &record.stage_id, &recorded_file(&key), &run)
}

/// The terminal job a request is answered with, or `None` when a stored run
/// does not match its HEAD, tree, selection and gate inputs, or the request
/// asks for a refresh. A lookup error is logged and answers `None`.
pub(crate) fn recorded_answer(
    work_dir: &Path,
    request: &SubmitRequest<'_>,
    now: DateTime<Utc>,
) -> Option<RecordedAnswer> {
    match matching_run(work_dir, request) {
        Ok(run) => run.map(|run| answer_from(run, request, now)),
        Err(error) => {
            tracing::warn!(stage = %request.stage_id, error = %format!("{error:#}"),
                "could not look up a recorded result");
            None
        }
    }
}

fn matching_run(work_dir: &Path, request: &SubmitRequest<'_>) -> Result<Option<RecordedRun>> {
    if request.cache != CachePolicy::Use {
        return Ok(None);
    }
    let Some(key) = recorded_key(request.kind, request.criteria.as_deref()) else {
        return Ok(None);
    };
    let Some(run) = load_recorded(work_dir, request.stage_id, &key)? else {
        return Ok(None);
    };
    let stored = &run.record;
    let selection = |criteria: Option<&[usize]>| criteria.map(normalized);
    let same = stored.head == request.head
        && stored.tree_digest == request.tree_digest
        && stored.kind == request.kind
        && selection(stored.criteria.as_deref()) == selection(request.criteria.as_deref());
    if !same {
        return Ok(None);
    }
    let stage = load_stage(request.stage_id, work_dir)?;
    Ok((gate_inputs(&stage, work_dir)? == run.inputs).then_some(run))
}

/// The answer keeps the source's `submission_order` on purpose:
/// `RetryBounds::is_replay` treats an order already applied as a replay, so an
/// answer to a source that was charged charges and clears nothing, and reading
/// a result twice never spends the budget twice. The one source applied
/// without recording its order is a daemon check no session joined (it is left
/// uncharged): its first answer is charged as that session's check, and every
/// later answer is a replay.
fn answer_from(
    run: RecordedRun,
    request: &SubmitRequest<'_>,
    now: DateTime<Utc>,
) -> RecordedAnswer {
    let id = new_job_id();
    let source = run.record;
    let from = RecordedFrom {
        job_id: source.id.clone(),
        finished_at: source.finished_at,
    };
    let record = JobRecord {
        id: id.clone(),
        submission_order: source.submission_order,
        stage_id: request.stage_id.to_string(),
        session_id: request.session_id.to_string(),
        kind: request.kind,
        head: source.head,
        tree_digest: source.tree_digest,
        cache: source.cache,
        criteria: source.criteria,
        contracts: false,
        at_base: false,
        state: source.state,
        requests: vec![request.request_id.to_string()],
        queued_at: now,
        started_at: Some(now),
        finished_at: Some(now),
        pid: None,
        detail: None,
    };
    let result = JobResult {
        job_id: id,
        ..run.result
    };
    RecordedAnswer {
        record,
        result,
        from,
    }
}

/// Write the answer's `recorded-from` file, copy the source's logs into the
/// answer's job directory and save its result. It never writes the current
/// slot; the caller does.
///
/// The report finds each outcome's log in the directory of the record it
/// prints, and the answer's directory is new. A log whose source was pruned or
/// is unreadable is dropped from the outcome, so the report prints the summary
/// alone and never names a file that does not exist. The copy runs under the
/// stage lock `submit` holds; each log is capped at `MAX_LOG_BYTES`.
pub(crate) fn persist_recorded_answer(work_dir: &Path, answer: &RecordedAnswer) -> Result<()> {
    let (stage, id) = (&answer.record.stage_id, &answer.record.id);
    let from = serde_json::to_vec(&answer.from).context("cannot encode the recorded-from file")?;
    store::save_job_file(work_dir, stage, id, RECORDED_FROM_FILE, &from)?;
    let mut result = answer.result.clone();
    for outcome in &mut result.criteria {
        outcome.log = outcome
            .log
            .take()
            .and_then(|name| copy_log(work_dir, answer, &name));
    }
    store::save_result(work_dir, stage, &result)
}

/// The name `name` has in the answer's directory, or `None` when the source
/// log cannot be copied.
fn copy_log(work_dir: &Path, answer: &RecordedAnswer, name: &str) -> Option<String> {
    let label = name.strip_suffix(".log")?;
    // `store::load_job_file` refuses the `:` of a `contract:<id>` label, so the
    // log is read by its relative path, after the label passes the same check
    // `save_criterion_log` applies to the name it writes.
    let valid = |byte: u8| matches!(byte, b'a'..=b'z' | b'0'..=b'9' | b':' | b'_' | b'-');
    if label.is_empty() || !label.bytes().all(valid) {
        return None;
    }
    let stage = &answer.record.stage_id;
    store::validate_job_id(&answer.from.job_id).ok()?;
    crate::validation::validate_id(stage).ok()?;
    let rel = Path::new(store::VERIFICATION_DIR)
        .join(stage)
        .join(&answer.from.job_id)
        .join(name);
    let bytes = read_in(work_dir, &rel, MAX_LOG_BYTES).ok().flatten()?;
    store::save_criterion_log(work_dir, stage, &answer.record.id, label, &bytes).ok()
}

/// The evidence nonce `record`'s attempt is filed under in its session's
/// completion checkpoint: its own id, or the id of the run it answers. The
/// checkpoint counts one observation per nonce, so an answer filed under its
/// own id would repeat its source's blocker and spend a nonce on every read.
/// The same nonce makes the answer's attempt a duplicate of the source's.
pub(crate) fn evidence_nonce(work_dir: &Path, record: &JobRecord) -> Result<String> {
    let from = store::load_job_file(work_dir, &record.stage_id, &record.id, RECORDED_FROM_FILE)?;
    match from {
        None => Ok(record.id.clone()),
        Some(bytes) => {
            let from: RecordedFrom =
                serde_json::from_slice(&bytes).context("malformed recorded-from file")?;
            Ok(from.job_id)
        }
    }
}

/// The line `wait` prints after the report of an answered job, or `None` for a
/// job that ran.
pub(crate) fn recorded_line(work_dir: &Path, record: &JobRecord) -> Result<Option<String>> {
    let Some(bytes) =
        store::load_job_file(work_dir, &record.stage_id, &record.id, RECORDED_FROM_FILE)?
    else {
        return Ok(None);
    };
    let from: RecordedFrom =
        serde_json::from_slice(&bytes).context("malformed recorded-from file")?;
    let ended = from.finished_at.map_or_else(String::new, |at| {
        let at = at.to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
        format!(" and ended at {at}")
    });
    let stage = &record.stage_id;
    let command = match record.kind {
        JobKind::Complete => format!("loom stage complete {stage} --no-cache"),
        _ => {
            let selection: String = record
                .criteria
                .iter()
                .flatten()
                .map(|index| format!(" --criterion {index}"))
                .collect();
            format!("loom check {stage}{selection} --rerun")
        }
    };
    Ok(Some(format!(
        "Recorded: nothing ran. Job {} ran this selection on this tree{ended}; this is its result. {command} runs it again.",
        from.job_id
    )))
}

#[path = "submit_recorded_inputs.rs"]
mod inputs;
pub(crate) use inputs::gate_inputs;
#[path = "submit_recorded_outdated.rs"]
mod outdate;
pub(crate) use outdate::outdate_full_checks;
use outdate::outdated;

#[cfg(test)]
#[path = "submit_recorded_tests.rs"]
mod tests;
