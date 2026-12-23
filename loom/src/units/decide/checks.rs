use std::path::Path;

use chrono::{DateTime, Utc};

use crate::models::stage::AcceptanceCriterion;
use crate::units::attempt::{CheckRun, Rerun};
use crate::units::queue::UnitQueue;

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
/// `verify::criteria::assertions::evaluate` over the job's own streams. A criterion
/// with an assertion on output does not hold for a job without streams.
pub fn passes(_criterion: &AcceptanceCriterion, _job: &JobOutcome) -> bool {
    todo!("replaced by stage dispatch")
}

/// `cwd` is the directory the check runs in: the stage's working directory
/// inside its worktree. The same for `rerun_command`.
pub fn adapter_read(_command: &str, _cwd: &Path, _job: &JobOutcome) -> AdapterRead {
    todo!("replaced by stage dispatch")
}

/// DP4: the failed tests of the job by name, as one command, when the
/// criterion expects exit code 0 with no output assertion, is one runner
/// invocation an adapter recognises, and the adapter names every failure of the
/// run and can narrow the command to them; None reruns the command whole.
pub fn rerun_command(
    _criterion: &AcceptanceCriterion,
    _cwd: &Path,
    _job: &JobOutcome,
) -> Option<Rerun> {
    todo!("replaced by stage dispatch")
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
pub fn rerun_read(_rerun: &Rerun, _cwd: &Path, _job: &JobOutcome) -> RerunRead {
    todo!("replaced by stage dispatch")
}

/// DP4: the job ran alone, with no other writer out during its span.
pub fn attributable(_job: &JobOutcome, _others: &[Span], _now: DateTime<Utc>) -> bool {
    todo!("replaced by stage dispatch")
}

/// Indices of commands to submit now, at most `room`.
pub fn to_submit(_run: &CheckRun, _room: usize) -> Vec<usize> {
    todo!("replaced by stage dispatch")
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
pub fn run_verdict(_run: &CheckRun) -> RunVerdict {
    todo!("replaced by stage dispatch")
}

/// The first other writer entry of the queue whose `owns` the output names, from
/// the repository root or from the stage's working directory.
pub fn conflicting_unit(
    _output: &str,
    _unit_id: &str,
    _queue: &UnitQueue,
    _working_dir: Option<&str>,
) -> Option<(String, Vec<String>)> {
    todo!("replaced by stage dispatch")
}

/// Whether `text` names `path` as a whole path (DP9's lexical match).
pub fn names_path(_text: &str, _path: &str) -> bool {
    todo!("replaced by stage dispatch")
}
