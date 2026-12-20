//! What a session call prints (`wait` drives it): the `Host job: <state>
//! (<kind>, <short head>)` first line, a refusal, and a followed job's outcome.

use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::Utc;

use super::digest;
use super::excerpt::{
    read_head_and_tail, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES, REPORT_EXCERPT_BUDGET_BYTES,
};
use super::run_fingerprint::failing_fingerprint;
use super::store::{job_dir, job_ids, load_job_record, read_progress, unfinished_logs};
use super::store_fs::{open_root, refuse_unsafe};
use super::wait::{PendingSince, WaitOutcome, WaitSite};
use super::{CriterionOutcome, JobKind, JobRecord, JobResult, JobState, RunOrigin};
use crate::fs::stage_store::load_stage;
use crate::models::stage::{RunKind, MAX_FAILED_RUNS};
use crate::utils::format_elapsed;
use crate::verify::completion::guidance::failure_guidance;
use crate::verify::contracts::completion::guidance;
use crate::verify::contracts::store::trial_filing_line;
use crate::verify::criteria::output::summary_head;

const SHORT_HEAD: usize = 12;
const EXCERPT_BYTES: usize = EXCERPT_HEAD_BYTES + EXCERPT_TAIL_BYTES;

/// The line a passing trial ends with.
const TRIAL_PASSED: &str = "Trial passed: file the dispute with the same --replacement values.";

/// `Host job: <state> (<kind>, <short head>)`, the first line of every call.
pub fn heading(kind: JobKind, state: &str, head: &str) -> String {
    labelled(kind.name(), state, head)
}

/// [`heading`] for the job `site` follows: a contracts check and a trial
/// are named as such.
pub(super) fn site_heading(site: &WaitSite<'_>, state: &str, head: &str) -> String {
    let kind = match site.contracts {
        None => site.kind.name(),
        Some([]) => "contracts check",
        Some(_) => "contracts trial",
    };
    labelled(kind, state, head)
}

fn labelled(kind: &str, state: &str, head: &str) -> String {
    let short: String = head.chars().take(SHORT_HEAD).collect();
    format!("Host job: {state} ({kind}, {short})")
}

/// A refused call: its first line, then `message`. Returns the exit code, 1.
/// Every in-session error path of `loom check`, `loom stage complete` and the
/// contract freeze ends here, so the doctrine's "read the first line" holds
/// even when the call failed before it had a job.
pub fn refusal(out: &mut dyn Write, kind: JobKind, head: &str, message: &str) -> Result<i32> {
    refused(out, &heading(kind, "refused", head), message)
}

/// [`refusal`] under `site`'s heading.
pub(super) fn site_refusal(
    out: &mut dyn Write,
    site: &WaitSite<'_>,
    head: &str,
    message: &str,
) -> Result<i32> {
    refused(out, &site_heading(site, "refused", head), message)
}

fn refused(out: &mut dyn Write, first: &str, message: &str) -> Result<i32> {
    writeln!(out, "{first}")?;
    writeln!(out, "{message}")?;
    out.flush()?;
    Ok(1)
}

/// HEAD of the checkout at `dir`, or nothing when it cannot be read: a
/// refusal still prints its first line.
pub fn head_or_empty(dir: &Path) -> String {
    digest::head(dir).unwrap_or_default()
}

/// Print the outcome of a followed job: its first line, then the detail.
pub(super) fn report(
    site: &WaitSite<'_>,
    head: &str,
    outcome: &WaitOutcome,
    out: &mut dyn Write,
) -> Result<()> {
    let text = match outcome {
        WaitOutcome::Requested { .. } => return Ok(()),
        WaitOutcome::Refused(reason) => {
            site_refusal(out, site, head, reason)?;
            return Ok(());
        }
        WaitOutcome::Pending { done, logs, since } => {
            pending_text(site, head, *done, logs, since.as_ref())
        }
        WaitOutcome::Finished(record, result) => {
            finished_text(site, head, record, result.as_ref())?
        }
    };
    out.write_all(text.as_bytes())?;
    out.flush()?;
    Ok(())
}

fn pending_text(
    site: &WaitSite<'_>,
    head: &str,
    done: usize,
    logs: &[PathBuf],
    since: Option<&PendingSince>,
) -> String {
    let heading = site_heading(site, "pending", head);
    let now = Utc::now();
    let mut text = match since {
        Some(PendingSince {
            queued_at,
            started_at: Some(started_at),
        }) => {
            let elapsed = format_elapsed((now - *started_at).num_seconds().max(0));
            let wait = format_elapsed((*started_at - *queued_at).num_seconds().max(0));
            format!(
                "{heading}: running {elapsed} (queued {wait}), {done} criteria done. The gate is \
                 still working; run the same command again to keep waiting.\n"
            )
        }
        Some(PendingSince {
            queued_at,
            started_at: None,
        }) => {
            let elapsed = format_elapsed((now - *queued_at).num_seconds().max(0));
            format!(
                "{heading}: queued {elapsed}, not started yet. Run the same command again to \
                 keep waiting.\n"
            )
        }
        None => format!(
            "{heading}: {done} criteria done. Run the same command again to keep waiting.\n"
        ),
    };
    write_unfinished(&mut text, logs, "is running");
    if let Some(duration) = last_run_duration(site) {
        let _ = writeln!(
            text,
            "The last finished {} run of this stage took {duration}.",
            site.kind.name()
        );
    }
    text
}

fn last_run_duration(site: &WaitSite<'_>) -> Option<String> {
    let (_, seconds) = job_ids(site.work_dir, site.stage_id)
        .ok()?
        .into_iter()
        .filter_map(|id| {
            let record = load_job_record(site.work_dir, site.stage_id, &id).ok()??;
            if record.id != id
                || record.stage_id != site.stage_id
                || record.kind != site.kind
                || !record.state.is_terminal()
            {
                return None;
            }
            let finished_at = record.finished_at?;
            let seconds = (finished_at - record.started_at?).num_seconds().max(0);
            Some((finished_at, seconds))
        })
        .max_by_key(|&(finished_at, _)| finished_at)?;
    Some(format_elapsed(seconds))
}

fn finished_text(
    site: &WaitSite<'_>,
    head: &str,
    record: &JobRecord,
    result: Option<&JobResult>,
) -> Result<String> {
    let word = match record.state {
        JobState::Passed => "passed",
        JobState::Failed => "failed",
        _ => "stopped",
    };
    let outcomes = match result {
        Some(result) => result.criteria.clone(),
        None => read_progress(site.work_dir, site.stage_id, &record.id)?,
    };
    let dir = job_dir(site.work_dir, site.stage_id, &record.id)?;
    let mut text = format!("{}\n", site_heading(site, word, head));
    let mut remaining = REPORT_EXCERPT_BUDGET_BYTES;
    for outcome in outcomes.iter().filter(|outcome| !outcome.passed) {
        write_failure(&mut text, site.work_dir, &dir, outcome, &mut remaining);
    }
    write_marks(&mut text, &outcomes);
    let error = result.and_then(|result| result.error.as_deref());
    if let Some(error) = error {
        let _ = writeln!(text, "{error}");
    }
    if let Some(detail) = &record.detail {
        let _ = writeln!(text, "{detail}");
    }
    if word == "stopped" {
        let logs = unfinished_log_paths(site.work_dir, site.stage_id, &record.id, &outcomes);
        write_unfinished(&mut text, &logs, "was running when the job stopped");
        let _ = writeln!(text, "Run the same command again to request a new run.");
    }
    if record.state == JobState::Failed {
        write_failure_guidance(&mut text, site, &outcomes);
        if let Some(line) = run_limit(site, record, &outcomes, error) {
            let _ = writeln!(text, "{line}");
        }
    }
    if let (true, Some(replacements)) = (word == "passed", site.contracts) {
        if !replacements.is_empty() {
            let files: Vec<&str> = replacements.iter().map(|r| r.file.as_str()).collect();
            let line = trial_filing_line(site.work_dir, site.stage_id, &files);
            let _ = writeln!(text, "{}", line.as_deref().unwrap_or(TRIAL_PASSED));
        }
    }
    Ok(text)
}

fn write_failure_guidance(text: &mut String, site: &WaitSite<'_>, outcomes: &[CriterionOutcome]) {
    let failed = || outcomes.iter().filter(|outcome| !outcome.passed);
    if failed().any(|outcome| outcome.label.starts_with("contract:")) {
        let _ = writeln!(text, "{}", guidance(site.stage_id));
    }
    if failed().any(|outcome| outcome.label == "goal-backward") {
        let _ = writeln!(text, "{}", failure_guidance(site.stage_id));
    }
}

fn run_limit(
    site: &WaitSite<'_>,
    record: &JobRecord,
    outcomes: &[CriterionOutcome],
    error: Option<&str>,
) -> Option<String> {
    if record.contracts || record.at_base {
        return None;
    }
    let (kind, name) = match record.kind {
        JobKind::Complete => (RunKind::Completion, "completion"),
        JobKind::Check => (RunKind::Check, "check"),
        _ => return None,
    };
    let stage = load_stage(site.stage_id, site.work_dir).ok()?;
    let fingerprint = failing_fingerprint(outcomes, error);
    let fingerprint = match (fingerprint.as_deref(), kind) {
        (Some(fp), _) => fp,
        (None, RunKind::Completion) => "no-failing-criterion",
        (None, RunKind::Check) => return None,
    };
    // An already applied check reports the stage's current count. Revisit this
    // approximation if a check-only loop makes the warning misleading.
    let n =
        stage
            .retry
            .failed_runs_after(&record.id, record.submission_order, kind, fingerprint)?;
    if n == MAX_FAILED_RUNS - 1 {
        Some(format!(
            "Run limit: this failed {name} run is counted {n} of {MAX_FAILED_RUNS} against this \
             stage (every failed completion counts, and a check counts when its failure repeats \
             the previous failed run's). One more counted run parks the stage for an operator. \
             Read the output above, change approach, or dispute a criterion that cannot pass \
             where completion runs."
        ))
    } else if n >= MAX_FAILED_RUNS {
        Some(format!(
            "Run limit: {n} of {MAX_FAILED_RUNS} failed runs counted; loom parks the stage for an \
             operator. End the session."
        ))
    } else {
        None
    }
}

/// One line per outcome: `<mark> <label>`, ` (kept)` after a kept pass.
fn write_marks(text: &mut String, outcomes: &[CriterionOutcome]) {
    for outcome in outcomes {
        let mark = if outcome.passed { '✓' } else { '✗' };
        let kept = match outcome.origin {
            Some(RunOrigin::Kept) => " (kept)",
            _ => "",
        };
        let _ = writeln!(text, "{mark} {}{kept}", outcome.label);
    }
}

fn write_failure(
    text: &mut String,
    work_dir: &Path,
    dir: &Path,
    outcome: &CriterionOutcome,
    remaining: &mut usize,
) {
    let summary = outcome.summary.trim_end();
    let Some(log) = &outcome.log else {
        let _ = writeln!(text, "{summary}");
        return;
    };
    let path = absolute(dir, log);
    let path_display = path.display();
    if !outcome.label.starts_with("acceptance-") {
        let _ = writeln!(text, "{summary}\nfull log: {path_display}");
        return;
    }
    let first = summary.lines().next().unwrap_or_default();
    if *remaining == 0 {
        let _ = writeln!(text, "{first}\n    full log: {path_display}");
        return;
    }
    let Some((excerpt, len)) = acceptance_excerpt(work_dir, dir, log) else {
        let _ = writeln!(text, "{summary}\n    full log: {path_display}");
        return;
    };
    // The omission marker is not log content: charging it would leave room for
    // two full excerpts in a budget sized for three.
    let bytes = excerpt.len().min(EXCERPT_BYTES);
    if bytes > *remaining {
        let _ = writeln!(text, "{first}\n    full log: {path_display}");
        return;
    }
    *remaining -= bytes;
    let _ = writeln!(text, "{}", summary_head(summary));
    write_output(text, &path, &excerpt, len);
}

fn write_output(text: &mut String, path: &Path, excerpt: &str, len: u64) {
    let path = path.display();
    if len > EXCERPT_BYTES as u64 {
        let _ = writeln!(
            text,
            "    output (first {EXCERPT_HEAD_BYTES} and last {EXCERPT_TAIL_BYTES} of \
             {len} bytes; full log: {path}):"
        );
    } else {
        let _ = writeln!(text, "    output (full log: {path}):");
    }
    for line in excerpt.lines() {
        let _ = writeln!(text, "    {line}");
    }
}

fn acceptance_excerpt(work_dir: &Path, dir: &Path, log: &str) -> Option<(String, u64)> {
    let index = log.strip_prefix("acceptance-")?.strip_suffix(".log")?;
    index.parse::<usize>().ok()?;
    let path = dir.join(log);
    let relative = path.strip_prefix(work_dir).ok()?;
    refuse_unsafe(&open_root(work_dir).ok()?, relative).ok()?;
    read_head_and_tail(&path, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES).ok()
}

fn absolute(dir: &Path, name: &str) -> PathBuf {
    std::path::absolute(dir.join(name)).unwrap_or_else(|_| dir.join(name))
}

/// The paths of job `job_id`'s criterion logs that have no outcome among
/// `outcomes` ([`unfinished_logs`]). A job directory that cannot be listed
/// yields none: the report still prints what it knows.
pub(super) fn unfinished_log_paths(
    work_dir: &Path,
    stage_id: &str,
    job_id: &str,
    outcomes: &[CriterionOutcome],
) -> Vec<PathBuf> {
    let listed = unfinished_logs(work_dir, stage_id, job_id, outcomes)
        .and_then(|names| Ok((job_dir(work_dir, stage_id, job_id)?, names)));
    match listed {
        Ok((dir, names)) => names.iter().map(|name| absolute(&dir, name)).collect(),
        Err(error) => {
            tracing::warn!(error = %format!("{error:#}"), "cannot list the job's criterion logs");
            Vec::new()
        }
    }
}

/// One line per log of a criterion with no result: `<label> <state>; log so
/// far: <path>`.
fn write_unfinished(text: &mut String, logs: &[PathBuf], state: &str) {
    for log in logs {
        let file = log.file_name().map(|name| name.to_string_lossy());
        let label = file.as_deref().and_then(|name| name.strip_suffix(".log"));
        let label = label.unwrap_or("a criterion");
        let _ = writeln!(text, "{label} {state}; log so far: {}", log.display());
    }
}
