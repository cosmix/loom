//! The ordered steps shared by pressure pipeline drivers.

use std::path::{Path, PathBuf};

/// The record-writing step shown after the pressure rounds.
pub const RECORD_STEP_LABEL: &str = "write the ## Pressure tests record";

/// One step in the pressure pipeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Delete a review report file if it exists.
    DeleteReport(PathBuf),
    /// Run the independent pressure-tests concurrently: Claude `/pressure` in
    /// the foreground, Codex `$pressure` and the agy review in the background.
    Pressure {
        /// Full positional slash invocation, e.g. `/pressure doc/plans/PLAN-foo.md`.
        claude: String,
        /// Full positional skill invocation, e.g. `$pressure doc/plans/PLAN-foo.md`;
        /// `None` when Codex does not review.
        codex: Option<String>,
        /// The plan invocation the agy review reads, e.g. `doc/plans/PLAN-foo.md`;
        /// `None` when agy does not review.
        agy: Option<String>,
    },
    /// Run Claude `/address` in the foreground to fold the reviews into the plan.
    Address(String),
    /// Save the run record before final report cleanup.
    Record,
}

/// Build the ordered list of steps for `rounds` rounds.
///
/// Each round: delete both reports (so a failed review can't leave `/address`
/// reading an earlier round's or an earlier run's report) → run Claude
/// `/pressure` beside the Codex and agy reviews that take part → Claude
/// `/address` when any reviewer takes part. After all rounds, one record
/// writing, then deletion of both reports as cleanup. Both reports are deleted
/// even when their reviewer is off: a stale file must never reach `/address`.
pub fn plan_steps(
    rounds: u32,
    invocation: &str,
    report: &Path,
    agy_report: &Path,
    codex: bool,
    agy: bool,
) -> Vec<Step> {
    let deletes = [
        Step::DeleteReport(report.to_path_buf()),
        Step::DeleteReport(agy_report.to_path_buf()),
    ];
    let mut steps = Vec::new();
    for _ in 0..rounds {
        steps.extend(deletes.iter().cloned());
        steps.push(Step::Pressure {
            claude: format!("/pressure {invocation}"),
            codex: codex.then(|| format!("$pressure {invocation}")),
            agy: agy.then(|| invocation.to_owned()),
        });
        if codex || agy {
            steps.push(Step::Address(format!("/address {invocation}")));
        }
    }
    steps.push(Step::Record);
    steps.extend(deletes);
    steps
}
