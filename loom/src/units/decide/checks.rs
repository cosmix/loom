use std::path::Path;

use chrono::{DateTime, Utc};

use crate::models::stage::AcceptanceCriterion;
use crate::testrun::{self, RunOutcome, RunOutput};
use crate::units::attempt::{CheckRun, CommandResult, Rerun};
use crate::units::queue::UnitQueue;
use crate::verify::criteria::{
    assertions::{evaluate, AssertionSpec},
    CriterionResult,
};

/// Plan 2's bound on one stage's test jobs queued or running.
pub const MAX_STAGE_TEST_JOBS: usize = 12;

/// A finished test job as the judgment reads it.
#[derive(Debug, Clone, PartialEq)]
pub struct JobOutcome {
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    /// The end of the job's log, both streams under their headings: the text an
    /// excerpt and the conflict match are taken from.
    pub output: String,
    /// (stdout, stderr), each whole: what a criterion's assertions and an adapter
    /// read. None when the job kept none.
    pub streams: Option<(String, String)>,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
}

/// What an adapter reads of a failed command.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdapterRead {
    /// Not exactly one invocation a registered adapter recognises.
    None,
    Classified(crate::testrun::RunOutcome),
}

/// When another writer entry ran: (start, end); end None while it runs.
pub type Span = (DateTime<Utc>, Option<DateTime<Utc>>);

/// Whether the criterion holds for the job (exit code, `stdout_contains`,
/// `stdout_not_contains`, `stderr_empty`, timeout), judged by
/// `verify::criteria::assertions::evaluate` over the job's own streams, so a check
/// in map form is judged by the assertions the gate uses on the streams the gate
/// would read. A criterion with an assertion on output does not hold for a job
/// without streams. A run that selected no test is not rejected here: the caller
/// reads that with [`adapter_read`].
pub fn passes(criterion: &AcceptanceCriterion, job: &JobOutcome) -> bool {
    let spec = match criterion {
        AcceptanceCriterion::Simple(_) => AssertionSpec::default(),
        AcceptanceCriterion::Extended(c) => AssertionSpec {
            expected_exit: c.exit_code.unwrap_or(0),
            stdout_contains: &c.stdout_contains,
            stdout_not_contains: &c.stdout_not_contains,
            stderr_empty: c.stderr_empty == Some(true),
            ..Default::default()
        },
    };
    if job.streams.is_none()
        && (!spec.stdout_contains.is_empty()
            || !spec.stdout_not_contains.is_empty()
            || spec.stderr_empty)
    {
        return false;
    }
    let (stdout, stderr) = job.streams.clone().unwrap_or_default();
    evaluate(
        &spec,
        &CriterionResult::new(
            criterion.command().into(),
            false,
            stdout,
            stderr,
            job.exit_code,
            std::time::Duration::ZERO,
            job.timed_out,
        ),
    )
    .passed
}

fn run_output(job: &JobOutcome) -> RunOutput<'_> {
    let (stdout, stderr) = job
        .streams
        .as_ref()
        .map(|(a, b)| (a.as_str(), b.as_str()))
        .unwrap_or((&job.output, ""));
    RunOutput {
        stdout,
        stderr,
        exit_code: job.exit_code,
    }
}

/// `cwd` is the directory the check runs in: the stage's working directory
/// inside its worktree. The same for `rerun_command`.
pub fn adapter_read(command: &str, cwd: &Path, job: &JobOutcome) -> AdapterRead {
    let invocations = testrun::recognize::located_invocations(command, cwd);
    if invocations.len() != 1 {
        return AdapterRead::None;
    }
    match testrun::registry::all()
        .iter()
        .find(|a| a.recognizes(&invocations[0].1))
    {
        Some(adapter) => AdapterRead::Classified(testrun::classify(
            &adapter.parse(&run_output(job)),
            job.exit_code,
        )),
        None => AdapterRead::None,
    }
}

/// DP4: the failed tests of the job by name, as one command, when the
/// criterion expects exit code 0 with no output assertion, is one runner
/// invocation an adapter recognises, and the adapter names every failure of the
/// run and can narrow the command to them; None reruns the command whole.
pub fn rerun_command(
    criterion: &AcceptanceCriterion,
    cwd: &Path,
    job: &JobOutcome,
) -> Option<Rerun> {
    if let AcceptanceCriterion::Extended(c) = criterion {
        if c.exit_code.unwrap_or(0) != 0
            || !c.stdout_contains.is_empty()
            || !c.stdout_not_contains.is_empty()
            || c.stderr_empty == Some(true)
        {
            return None;
        }
    }
    // A run that was cut names only the failures it reached. The job keeps no
    // streams when its capture was incomplete.
    if job.timed_out || job.streams.is_none() {
        return None;
    }
    let sole = testrun::rerun::sole_runner_invocation(criterion.command(), cwd)?;
    let out = run_output(job);
    if testrun::classify(&sole.adapter.parse(&out), job.exit_code) != RunOutcome::Failed {
        return None;
    }
    let names = sole.adapter.failed_tests(&out)?;
    if names.is_empty()
        || names.len() > crate::host_verify::results::FAILED_TEST_CAP
        || !sole.adapter.names_every_failure(&sole.argv, &out, &names)
    {
        return None;
    }
    Some(Rerun {
        command: testrun::rerun::narrowed_command(&sole, cwd, &names)?,
        expected: sole.adapter.counted_tests(&names) as u64,
    })
}

/// What a rerun by name says of the unit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RerunRead {
    /// Exit code 0, read as passed, and at least `Rerun.expected` tests ran.
    Passed,
    Failed,
    /// A build failure, nothing or too few selected, unparsed output or a timeout:
    /// it cannot stand for the criterion, which is then rerun whole.
    Unproven,
}
pub fn rerun_read(rerun: &Rerun, cwd: &Path, job: &JobOutcome) -> RerunRead {
    if job.timed_out {
        return RerunRead::Unproven;
    }
    let Some(sole) = testrun::rerun::sole_runner_invocation(&rerun.command, cwd) else {
        return RerunRead::Unproven;
    };
    let summary = sole.adapter.parse(&run_output(job));
    match testrun::classify(&summary, job.exit_code) {
        RunOutcome::Passed
            if job.exit_code == Some(0)
                && summary.executed.is_some_and(|n| n >= rerun.expected) =>
        {
            RerunRead::Passed
        }
        RunOutcome::Failed => RerunRead::Failed,
        _ => RerunRead::Unproven,
    }
}

/// DP4: the job ran alone, with no other writer out during its span.
pub fn attributable(job: &JobOutcome, others: &[Span], now: DateTime<Utc>) -> bool {
    let Some(start) = job.started_at else {
        return false;
    };
    let end = job.finished_at.unwrap_or(now);
    !others
        .iter()
        .any(|(s, e)| *s < end && e.is_none_or(|e| e > start))
}

/// Indices of commands to submit now, at most `room`.
pub fn to_submit(run: &CheckRun, room: usize) -> Vec<usize> {
    run.commands
        .iter()
        .enumerate()
        .filter(|(_, c)| c.job_id.is_none() && c.result.is_none())
        .map(|(i, _)| i)
        .take(room)
        .collect()
}

/// The verdict of a check run.
#[derive(Debug, Clone, PartialEq)]
pub enum RunVerdict {
    Pending,
    Passed,
    /// A first failure, or a rerun another writer overlapped: run the
    /// failure again when quiet. A failure is never charged on its first showing.
    Unconfirmed,
    /// The unit's own failure, with the first failing command's output tail.
    OwnFailure(String),
}
pub fn run_verdict(run: &CheckRun) -> RunVerdict {
    if run.commands.iter().any(|c| c.result.is_none()) {
        return RunVerdict::Pending;
    }
    let failures: Vec<_> = run
        .commands
        .iter()
        .filter_map(|c| match &c.result {
            Some(CommandResult::Failed {
                attributable,
                output_tail,
            }) => Some((*attributable, output_tail)),
            _ => None,
        })
        .collect();
    if failures.is_empty() {
        return RunVerdict::Passed;
    }
    if !run.confirming || failures.iter().any(|(alone, _)| !alone) {
        return RunVerdict::Unconfirmed;
    }
    RunVerdict::OwnFailure(failures[0].1.clone())
}

/// The first other writer entry of the queue whose `owns` the output names, from
/// the repository root or from the stage's working directory.
///
/// A failing entry that declares no owned paths (a fix request) has no conflict:
/// every path would be one it does not own, and it must climb the Claude ladder
/// before a lead is queued.
pub fn conflicting_unit(
    output: &str,
    unit_id: &str,
    queue: &UnitQueue,
    working_dir: Option<&str>,
) -> Option<(String, Vec<String>)> {
    let own = queue.units.iter().find(|e| e.id == unit_id);
    let own = own.map_or(&[][..], |unit| &unit.owns);
    if own.is_empty() {
        return None;
    }
    queue
        .units
        .iter()
        .filter(|e| e.is_writer() && e.id != unit_id)
        .find(|e| {
            let mut owns = e.owns.iter();
            owns.any(|path| names_foreign(output, path, own, working_dir))
        })
        .map(|e| (e.id.clone(), e.owns.clone()))
}

/// Whether the output names, at or beneath `path`, a path that `own`, the
/// failing unit's, does not cover.
fn names_foreign(output: &str, path: &str, own: &[String], working_dir: Option<&str>) -> bool {
    if crate::plan::schema::is_wild(path) {
        return false;
    }
    let foreign = |root: &str, printed: &str| {
        mentions(output, printed)
            .any(|named| !super::reviews::owned(own, &format!("{root}{named}")))
    };
    let from_working_dir = working_dir.and_then(|dir| {
        let dir = dir.strip_prefix("./").unwrap_or(dir).trim_end_matches('/');
        let rest = path.strip_prefix(dir)?.strip_prefix('/')?;
        Some((format!("{dir}/"), rest))
    });
    foreign("", path) || from_working_dir.is_some_and(|(root, rest)| foreign(&root, rest))
}

/// Whether `text` names `path` as a whole path (DP9's lexical match).
pub fn names_path(text: &str, path: &str) -> bool {
    mentions(text, path).next().is_some()
}

/// Each place `text` names `path` as a whole path, extended to the end of its
/// path token: a directory yields what the text names beneath it.
fn mentions<'a>(text: &'a str, path: &str) -> impl Iterator<Item = &'a str> {
    let path = path
        .strip_prefix("./")
        .unwrap_or(path)
        .trim_end_matches('/')
        .to_owned();
    // Every start position: `match_indices` skips occurrences that overlap.
    text.char_indices().filter_map(move |(at, _)| {
        let rest = &text[at..];
        let whole = !path.is_empty()
            && rest.starts_with(&path)
            && starts_path(&text[..at])
            && ends_path(&rest[path.len()..]);
        whole.then(|| named(rest, path.len()))
    })
}

/// Whether a path may start after `before`. After a `/` it may only when the
/// whole token is absolute or `./`: `web/src/a.ts` does not name `src`.
fn starts_path(before: &str) -> bool {
    match before.chars().next_back() {
        None => true,
        Some('/') => {
            let token = &before[token_start(before)..];
            token.starts_with('/') || token == "./"
        }
        Some(c) => !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')),
    }
}

/// Where the path token that ends `text` starts. A bracket right after a `/`
/// belongs to a directory name (`app/(shop)`).
fn token_start(text: &str) -> usize {
    let (mut start, mut previous) = (0, None);
    for (at, c) in text.char_indices() {
        let opens = matches!(c, '(' | '[' | '{' | '<') && previous != Some('/');
        if opens || c.is_whitespace() || "\"'`=:,;|>".contains(c) {
            start = at + c.len_utf8();
        }
        previous = Some(c);
    }
    start
}

fn ends_path(after: &str) -> bool {
    let mut after = after.chars();
    match after.next() {
        None => true,
        Some('.') => !after.next().is_some_and(|c| c.is_ascii_alphanumeric()),
        Some(c) => !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-')),
    }
}

/// `rest` up to the end of the path token whose first `matched` bytes matched.
fn named(rest: &str, matched: usize) -> &str {
    let mut previous = rest[..matched].chars().next_back();
    let mut open = 0_usize;
    let end = rest[matched..].char_indices().find(|&(_, c)| {
        let stops = match c {
            '(' | '[' if previous == Some('/') => {
                open += 1;
                false
            }
            ')' | ']' if open > 0 => {
                open -= 1;
                false
            }
            _ => c.is_whitespace() || "()[]{}<>\"'`=:,;|".contains(c),
        };
        previous = Some(c);
        stops
    });
    let end = end.map_or(rest.len(), |(at, _)| matched + at);
    rest[..end].trim_end_matches(['.', '/'])
}

#[cfg(test)]
#[path = "checks_tests.rs"]
mod tests;
