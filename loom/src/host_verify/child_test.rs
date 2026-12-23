//! The job child body of a test job: one command, run as a criterion of the stage would run.
//!
//! The command gets the stage's confinement, network, build caches and setup prefix. What it
//! printed and how it ended go to the job's `test-result.json` and `output.log`. The stage and
//! the tree may have changed since the job was queued, so the confinement and the working
//! directory are checked again here, before the setup or the command starts.

use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use chrono::Utc;

use super::child::{self, JobTree, SUMMARY_MAX_BYTES};
use super::test_jobs::{self, dir, refusals, TestRequest, TestResult, TestState};
use super::{child_policy, store};
use super::{CriterionOutcome, JobRecord, JobResult, RunOrigin};
use crate::fs::stage_store::load_stage;
use crate::models::dispute::truncate_to_byte_limit;
use crate::models::stage::{CommandConfinement, Stage};
use crate::testrun::{registry, RunOutput};
use crate::verify::context::CriteriaContext;
use crate::verify::criteria::{
    confined_stage_cache, expanded_setup, format_criterion_result, plan_local_binding,
    refuses_loopback, run_spec_in_stage_network, stage_network, CommandSpec, CriterionResult,
};

/// The label of the command's log, which makes its name [`test_jobs::LOG_FILE`].
const LOG_LABEL: &str = "output";
/// Most bytes of the reason a cancelled job reports.
const REASON_MAX_BYTES: usize = 512;
/// How the rendering of a sandbox denial starts the line about disputing a criterion.
const DISPUTE_LINE: &str = "    the criterion still fails;";

/// Run the test job of `record` and save its result. An error before the command has ended
/// is saved as `Cancelled` with its first line and returned as the job's error.
pub(crate) fn run(work_dir: &Path, record: &JobRecord) -> JobResult {
    let executed = execute(work_dir, record);
    let result = match &executed {
        Ok(result) => result.clone(),
        Err(error) => without_a_run(work_dir, record, TestState::Cancelled, &reason_of(error)),
    };
    let saved = test_jobs::save_result(work_dir, &record.stage_id, &record.id, &result);
    match executed.and(saved) {
        Ok(()) => child::finish(record, vec![outcome(&result)], Ok(None), None),
        Err(error) => child::finish(record, Vec::new(), Err(error), None),
    }
}

fn execute(work_dir: &Path, record: &JobRecord) -> Result<TestResult> {
    let request = test_jobs::load_request(work_dir, &record.stage_id, &record.id)?
        .context("the test job has no request")?;
    let stage = load_stage(&record.stage_id, work_dir)
        .with_context(|| format!("Failed to load stage '{}'", record.stage_id))?;
    child_policy::ensure_bound_stage(&stage, work_dir)?;
    let confinement = refusals::confinement(&stage, work_dir);
    if refusals::unconfined(confinement) {
        return Ok(without_a_run(
            work_dir,
            record,
            TestState::Refused,
            refusals::UNCONFINED_REASON,
        ));
    }
    let tree = JobTree::resolve(&stage, work_dir)?;
    let ran = run_command(work_dir, record, &stage, &tree, &request, confinement)?;
    if record.requests.is_empty() {
        test_jobs::save_streams(work_dir, &record.stage_id, &record.id, &ran)?;
    }
    let log = store::save_criterion_log(
        work_dir,
        &record.stage_id,
        &record.id,
        LOG_LABEL,
        &full_log(&ran),
    )?;
    let job_dir = test_jobs::job_dir(work_dir, &record.stage_id, &record.id)?;
    let log = std::path::absolute(job_dir.join(log)).context("cannot name the output log")?;
    Ok(TestResult {
        state: if ran.timed_out {
            TestState::TimedOut
        } else {
            TestState::Exited
        },
        exit_code: ran.exit_code.filter(|_| !ran.timed_out),
        started_at: record.started_at,
        finished_at: Some(Utc::now()),
        duration_ms: Some(millis(ran.duration.as_millis())),
        waited_ms: test_jobs::waited_ms(work_dir, record),
        output: rendered(&ran, &stage.setup),
        log: Some(log),
        reason: None,
    })
}

/// Run the request's command behind the stage's setup, as `prepare_criterion` joins them.
fn run_command(
    work_dir: &Path,
    record: &JobRecord,
    stage: &Stage,
    tree: &JobTree,
    request: &TestRequest,
    confinement: CommandConfinement,
) -> Result<CriterionResult> {
    let root = tree
        .paths
        .worktree_root
        .as_deref()
        .context("the stage has no worktree to run a test in")?;
    let working_dir = refusals::resolve_working_dir(root, &request.dir)?;
    let network = stage_network(stage, plan_local_binding(work_dir));
    let cache = confined_stage_cache(work_dir, &stage.id, confinement)?;
    let acceptance_dir = tree.paths.acceptance_dir.as_deref().unwrap_or(root);
    let context = CriteriaContext::with_stage_id(acceptance_dir, &stage.id);
    // A worker's words were quoted one by one when its request was read. A variable's value
    // put inside those quotes could end them, so only a host caller's criterion text is expanded.
    let command = if record.requests.is_empty() {
        context.expand(&request.command)
    } else {
        request.command.clone()
    };
    let full = match expanded_setup(stage, &context) {
        Some(setup) => format!("{setup} && {command}"),
        None => command.clone(),
    };
    let mut ran = run_spec_in_stage_network(
        &CommandSpec::shell(full),
        Some(root),
        Some(&working_dir),
        Duration::from_secs(request.timeout_secs),
        confinement,
        network,
        cache.as_ref(),
    )
    .context("cannot run the command")?;
    ran.loopback_refused = refuses_loopback(confinement, network, cfg!(target_os = "macos"));
    note_running_tests(&mut ran, &command, &working_dir);
    ran.command = command;
    Ok(ran)
}

/// Name the tests a timed-out run left running, as the gate does for a criterion.
fn note_running_tests(ran: &mut CriterionResult, command: &str, cwd: &Path) {
    if ran.timed_out {
        let out = RunOutput {
            stdout: &ran.stdout,
            stderr: &ran.stderr,
            exit_code: ran.exit_code,
        };
        ran.running_at_timeout = registry::unfinished_tests(command, cwd, &out);
    }
}

/// The text a failed criterion's report shows for `ran`, without the line that names the
/// criterion and without the advice to dispute it. A passing run shows its output too.
fn rendered(ran: &CriterionResult, setup: &[String]) -> String {
    let mut shown = ran.clone();
    shown.success = false;
    let text = format_criterion_result(0, &shown, setup);
    // The command ends the first line and may itself hold line breaks.
    let named = 1 + ran.command.matches('\n').count();
    let mut lines: Vec<&str> = text.split('\n').skip(named).collect();
    if let Some(advice) = lines.iter().position(|line| line.starts_with(DISPUTE_LINE)) {
        lines.remove(advice);
    }
    truncate_to_byte_limit(&lines.join("\n"), SUMMARY_MAX_BYTES)
}

/// Both output streams whole, each under the header the report gives its tail.
fn full_log(ran: &CriterionResult) -> Vec<u8> {
    let mut log = String::new();
    for (stream, text) in [("stdout", &ran.stdout), ("stderr", &ran.stderr)] {
        if text.is_empty() {
            continue;
        }
        log.push_str(&format!("    {stream}:\n{text}"));
        if !text.ends_with('\n') {
            log.push('\n');
        }
    }
    log.into_bytes()
}

/// The result of a job whose command never ran, or whose run could not be recorded.
fn without_a_run(
    work_dir: &Path,
    record: &JobRecord,
    state: TestState,
    reason: &str,
) -> TestResult {
    TestResult {
        started_at: record.started_at,
        finished_at: Some(Utc::now()),
        waited_ms: test_jobs::waited_ms(work_dir, record),
        ..dir::refused(state, reason)
    }
}

fn reason_of(error: &anyhow::Error) -> String {
    let text = format!("{error:#}");
    truncate_to_byte_limit(text.lines().next().unwrap_or_default(), REASON_MAX_BYTES)
}

/// The job's one outcome; the runner settles the record from whether it passed.
fn outcome(result: &TestResult) -> CriterionOutcome {
    CriterionOutcome {
        label: "test".to_string(),
        passed: result.state == TestState::Exited && result.exit_code == Some(0),
        summary: result
            .reason
            .clone()
            .unwrap_or_else(|| result.output.clone()),
        log: result.log.as_ref().map(|_| test_jobs::LOG_FILE.to_string()),
        duration_ms: result.duration_ms,
        origin: result.log.as_ref().map(|_| RunOrigin::Ran),
    }
}

fn millis(value: u128) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
#[path = "child_test_tests.rs"]
mod tests;
