//! Contract: a package whose tests all use Swift Testing prints an XCTest total of zero
//! beside its own `Test run with N tests` line, and the run counts those N tests.

use super::ADAPTER;
use crate::testrun::{classify, RunOutcome, RunOutput, TestRunnerAdapter};

const STDOUT: &str = "\
Test Suite 'All tests' started at 2026-01-01 00:00:00.000.
Test Suite 'All tests' passed at 2026-01-01 00:00:00.001.
\t Executed 0 tests, with 0 failures (0 unexpected) in 0.000 (0.001) seconds
◇ Test run started.
◇ Test addsNumbers() started.
◇ Test joinsWords() started.
✔ Test addsNumbers() passed after 0.001 seconds.
✔ Test joinsWords() passed after 0.001 seconds.
✔ Test run with 2 tests passed after 0.001 seconds.
";

#[test]
fn swift_testing_run_is_counted() {
    let summary = ADAPTER.parse(&RunOutput {
        stdout: STDOUT,
        stderr: "",
        exit_code: Some(0),
    });

    assert_eq!(
        summary.executed,
        Some(2),
        "the Swift Testing tests were not counted: {summary:?}"
    );
    assert_eq!(summary.failed, Some(0), "{summary:?}");
    assert_eq!(classify(&summary, Some(0)), RunOutcome::Passed);
}
