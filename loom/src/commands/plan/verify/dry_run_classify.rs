//! How `loom plan verify --dry-run` reads one criterion result: what kind of
//! outcome it is, how serious that is for a stage of a given shape, and when a
//! first timeout earns a second run.

use crate::verify::criteria::CriterionResult;
use crate::verify::environment::{environment_marker, refused_bind_note};

/// What one criterion did at the base commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DryOutcome {
    /// The sandbox, network or disk refused it; the text is the marker found.
    Environment(String),
    /// A failed run whose output shows a refused bind on a confined macOS run without loopback;
    /// the text is the note `verify::environment::refused_bind_note` builds.
    RefusedBind(String),
    /// The command could not start (exit 126 or 127); the text is `exit <code>`.
    Missing(String),
    TimedOut,
    /// The test runner selected no test.
    ZeroTests,
    Passed,
    /// A red criterion: the expected state before the stage's work.
    Failed,
    /// A red test run that printed its summary: every failing test already
    /// exists at the base commit. The text is the run's failure lines and the
    /// end of its output, which name them.
    FailedTests(String),
    /// A test run that exited 0 and printed its summary, but did not meet the
    /// criterion's assertions, such as a `stdout_contains` naming a test the
    /// stage adds. The text is the unmet assertions.
    UnmetAssertions(String),
    /// The runner could not prepare, start or wait for the command, so it
    /// says nothing about the criterion; the text is the runner's error.
    NotRun(String),
}

/// How a finding is reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DrySeverity {
    Error,
    /// Never returned by [`severity`]: the baseline warning for a stage that
    /// cannot tell done from not done is pushed by the caller from
    /// [`stage_cannot_tell`].
    Warning,
    Note,
}

/// The zero-test guard's failure text (`verify::criteria::zero_tests`).
const ZERO_TESTS: &str = "selected zero tests";

/// Classify `result` and the `failures` the runner reported for it, assuming
/// the run printed no test summary.
pub fn classify(result: &CriterionResult, failures: &[String]) -> DryOutcome {
    classify_with(result, failures, false)
}

/// [`classify`] with `has_summary`: a test runner printed its summary, so
/// words in the output such as `operation not permitted` are an assertion's
/// own text and name no environment fault.
pub(super) fn classify_with(
    result: &CriterionResult,
    failures: &[String],
    has_summary: bool,
) -> DryOutcome {
    if result.timed_out {
        return DryOutcome::TimedOut;
    }
    if failures.iter().any(|failure| failure.contains(ZERO_TESTS)) {
        return DryOutcome::ZeroTests;
    }
    if let Some(note) = refused_bind_note(
        result.loopback_refused,
        result.timed_out,
        result.exit_code,
        &result.stdout,
        &result.stderr,
    ) {
        return DryOutcome::RefusedBind(note);
    }
    let failed_run = !result.success && result.exit_code.is_some_and(|code| code != 0);
    if failed_run && !has_summary {
        if let Some(marker) = environment_marker(&result.stdout, &result.stderr) {
            return DryOutcome::Environment(marker.to_string());
        }
    }
    if let Some(code @ (126 | 127)) = result.exit_code {
        return DryOutcome::Missing(format!("exit {code}"));
    }
    if result.success && failures.is_empty() {
        DryOutcome::Passed
    } else {
        DryOutcome::Failed
    }
}

/// How serious `outcome` is for a stage with or without dependencies.
pub fn severity(outcome: &DryOutcome, stage_has_dependencies: bool) -> Option<DrySeverity> {
    match outcome {
        DryOutcome::Environment(_) | DryOutcome::RefusedBind(_) | DryOutcome::TimedOut => {
            Some(DrySeverity::Error)
        }
        // A filter naming tests the stage itself or an earlier stage adds
        // selects nothing at base by design; the static Rust filter lint and
        // completion's zero-test guard cover a filter that stays empty.
        DryOutcome::ZeroTests
        | DryOutcome::Failed
        | DryOutcome::FailedTests(_)
        | DryOutcome::UnmetAssertions(_) => Some(DrySeverity::Note),
        // A `working_dir` the stage itself creates cannot be prepared at base.
        DryOutcome::NotRun(_) => Some(DrySeverity::Note),
        // An earlier stage may provide the program or script.
        DryOutcome::Missing(_) if stage_has_dependencies => Some(DrySeverity::Note),
        DryOutcome::Missing(_) => Some(DrySeverity::Error),
        DryOutcome::Passed if stage_has_dependencies => None,
        DryOutcome::Passed => Some(DrySeverity::Note),
    }
}

/// Whether a stage cannot tell done from not done: it has no dependencies and
/// every one of its acceptance criteria already passes at base. One passing
/// criterion among failing ones is never a finding by itself.
pub fn stage_cannot_tell(acceptance: &[DryOutcome], stage_has_dependencies: bool) -> bool {
    !stage_has_dependencies
        && !acceptance.is_empty()
        && acceptance
            .iter()
            .all(|outcome| *outcome == DryOutcome::Passed)
}

/// `first`, or the outcome of one more run when `first` timed out. The rerun
/// shares the first run's checkout, whose build cache the first run warmed, so
/// only a command that is slow with a warm cache reads as a timeout.
pub fn settle_timeout(first: DryOutcome, rerun: &mut dyn FnMut() -> DryOutcome) -> DryOutcome {
    if first == DryOutcome::TimedOut {
        rerun()
    } else {
        first
    }
}
