//! The agy review of a pressure round: its prompt, its read-only request, and how its end
//! becomes the `agy-<plan>` report. agy cannot write the worktree, so loom writes the report
//! from a successful answer.

use std::convert::Infallible;
use std::path::Path;
use std::time::Duration;

use anyhow::{anyhow, Result};

use crate::agy::print::{
    spawn_print, AgyRunEnd, PrintEnd, PrintRequest, PrintRun, PrintStatus, PrintStop,
};

const PROMPT_TEMPLATE: &str = include_str!("agy_review.md");

/// The review prompt for the plan at `invocation`.
pub(crate) fn agy_review_prompt(invocation: &str) -> String {
    PROMPT_TEMPLATE.replace("{{PLAN}}", invocation)
}

/// The read-only print request of one review: cwd is the repository, nothing is writable
/// and no environment is added.
pub(crate) fn agy_review_request(
    repo_root: &Path,
    invocation: &str,
    model: &str,
    effort: &str,
    timeout: Duration,
) -> PrintRequest {
    PrintRequest {
        prompt: agy_review_prompt(invocation),
        model: model.to_owned(),
        effort: effort.to_owned(),
        cwd: repo_root.to_path_buf(),
        writable: false,
        extra_env: Vec::new(),
        timeout,
    }
}

/// The agy id `<model>-<effort>`, or why the pair is not offered.
pub(crate) fn agy_model_label(model: &str, effort: &str) -> Result<String> {
    crate::agy::agy_model_id(model, effort).ok_or_else(|| {
        anyhow!(
            "agy effort {effort} is not offered by {model}; it offers {}",
            crate::agy::agy_efforts(model).join(", ")
        )
    })
}

/// Ok when the canonical `plan` lies inside the canonical `repo_root`. agy's boundary sees
/// only the repository, so a plan outside it (or a link pointing out of it) cannot be read.
pub(crate) fn agy_plan_visible(repo_root: &Path, plan: &Path) -> Result<(), String> {
    let canonical = |path: &Path| {
        path.canonicalize()
            .map_err(|error| format!("cannot resolve the plan path {}: {error}", path.display()))
    };
    let root = canonical(repo_root)?;
    let resolved = canonical(plan)?;
    if resolved.starts_with(&root) {
        Ok(())
    } else {
        Err(format!(
            "the plan {} is outside the repository {}; agy can read only the repository",
            plan.display(),
            repo_root.display()
        ))
    }
}

/// What one agy review left behind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum AgyReview {
    /// The answer was saved as the report.
    Written,
    /// agy succeeded with a blank answer; no report.
    Empty,
    /// agy failed, timed out, or could not run; no report.
    Failed(String),
    /// The run was stopped; no report and no failure.
    Stopped,
}

/// Turn the end of a review run into its report. Only a successful answer holding a
/// non-whitespace byte is written. A failed write settles as [`AgyReview::Failed`] naming the
/// report, so the terminal and the planner both carry on to `/address` and the record: no end
/// of a review is an error, which the `Infallible` error type states.
pub(crate) fn settle_agy_review(end: &PrintEnd, report: &Path) -> Result<AgyReview, Infallible> {
    let outcome = match end {
        AgyRunEnd::Exited(Ok(outcome)) => outcome,
        AgyRunEnd::Exited(Err(error)) => return Ok(AgyReview::Failed(format!("{error:#}"))),
        AgyRunEnd::TimedOut { after } => {
            return Ok(AgyReview::Failed(format!(
                "agy did not finish within {} s",
                after.as_secs()
            )))
        }
        AgyRunEnd::Stopped => return Ok(AgyReview::Stopped),
    };
    match outcome.status {
        PrintStatus::Error => Ok(AgyReview::Failed(
            outcome
                .error
                .clone()
                .or_else(|| outcome.finished_reason.clone())
                .unwrap_or_else(|| "agy reported an error".to_owned()),
        )),
        PrintStatus::Success if outcome.response.trim().is_empty() => Ok(AgyReview::Empty),
        PrintStatus::Success => Ok(
            match crate::fs::cache_io::atomic_write(report, &outcome.response) {
                Ok(()) => AgyReview::Written,
                Err(error) => AgyReview::Failed(format!(
                    "cannot write the agy review to {}: {error:#}",
                    report.display()
                )),
            },
        ),
    }
}

/// A started review run as the drivers see it, so tests can supply a scripted one.
pub(crate) trait AgyProcess: Send {
    /// The run has ended. Never blocks.
    fn is_finished(&self) -> bool;
    /// Block until the run's owner finished, and return how the run ended.
    fn wait(self: Box<Self>) -> PrintEnd;
}

impl AgyProcess for PrintRun {
    fn is_finished(&self) -> bool {
        PrintRun::is_finished(self)
    }

    fn wait(self: Box<Self>) -> PrintEnd {
        PrintRun::wait(*self)
    }
}

/// Starts one review run under `stop`; a refusal is the Err, on the calling thread.
pub(crate) type AgySpawn = fn(&PrintRequest, &PrintStop) -> Result<Box<dyn AgyProcess>>;

/// The production [`AgySpawn`]: [`crate::agy::print::spawn_print`], boxed.
pub(crate) fn spawn_print_run(
    request: &PrintRequest,
    stop: &PrintStop,
) -> Result<Box<dyn AgyProcess>> {
    Ok(Box::new(spawn_print(request, stop)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agy::print::{AgyUsage, PrintOutcome};

    fn ended(
        status: PrintStatus,
        response: &str,
        error: Option<&str>,
        reason: Option<&str>,
    ) -> PrintEnd {
        AgyRunEnd::Exited(Ok(PrintOutcome {
            status,
            response: response.to_owned(),
            usage: AgyUsage::default(),
            finished_reason: reason.map(str::to_owned),
            error: error.map(str::to_owned),
            duration_secs: 1.0,
        }))
    }

    #[test]
    fn an_error_reason_falls_back_to_the_finish_reason_then_a_fixed_text() {
        let dir = tempfile::tempdir().unwrap();
        let report = dir.path().join("agy-PLAN-x.md");
        let cases = [
            (Some("quota"), Some("max_tokens"), "quota"),
            (None, Some("max_tokens"), "max_tokens"),
            (None, None, "agy reported an error"),
        ];
        for (error, reason, expected) in cases {
            let end = ended(PrintStatus::Error, "partial", error, reason);
            assert_eq!(
                settle_agy_review(&end, &report).unwrap(),
                AgyReview::Failed(expected.to_owned())
            );
            assert!(!report.exists());
        }
    }

    #[test]
    fn a_written_review_replaces_a_stale_report_with_exactly_the_answer() {
        let dir = tempfile::tempdir().unwrap();
        let report = dir.path().join("agy-PLAN-x.md");
        std::fs::write(&report, "1. stale and longer than the answer").unwrap();
        let end = ended(PrintStatus::Success, "1. new\n", None, None);
        assert_eq!(
            settle_agy_review(&end, &report).unwrap(),
            AgyReview::Written
        );
        assert_eq!(std::fs::read_to_string(&report).unwrap(), "1. new\n");
        let entries = std::fs::read_dir(dir.path()).unwrap().count();
        assert_eq!(entries, 1, "a temporary file was left beside the report");
    }

    #[test]
    fn a_failed_write_settles_failed_naming_the_report() {
        let dir = tempfile::tempdir().unwrap();
        let report = dir.path().join("missing-dir/agy-PLAN-x.md");
        let end = ended(PrintStatus::Success, "1. a finding", None, None);
        let AgyReview::Failed(reason) = settle_agy_review(&end, &report).unwrap() else {
            panic!("a failed write settles as a failed review");
        };
        let named = format!("cannot write the agy review to {}: ", report.display());
        assert!(reason.starts_with(&named), "{reason}");
        assert!(
            reason.len() > named.len(),
            "the write error is missing: {reason}"
        );
        assert!(!report.exists());
    }

    #[test]
    fn the_prompt_names_the_plan_and_forbids_writing() {
        let prompt = agy_review_prompt("doc/plans/PLAN-x.md");
        assert!(!prompt.contains("{{PLAN}}"));
        assert!(
            prompt.contains("read doc/plans/PLAN-x.md (the plan file)"),
            "{prompt}"
        );
        assert!(
            prompt.contains("Do not edit the plan or any file"),
            "{prompt}"
        );
        assert!(prompt.contains("loom saves it"), "{prompt}");
    }
}
