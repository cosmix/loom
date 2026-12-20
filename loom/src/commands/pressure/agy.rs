//! The agy review of a terminal pressure round: whether it runs, starting it beside the
//! foreground Claude session, settling its answer into the report, and stopping it.
//!
//! The run's owner thread (in `crate::agy::print`) enforces the deadline and alone signals
//! the boundary, so nothing here starts a timer, polls during the Claude step, or signals a
//! process: a stop goes through the run's `PrintStop`.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::Result;

use crate::agy::print::{PrintEnd, PrintStop};
use crate::agy::AgyLane;
use crate::pressure::agy_review::{
    agy_model_label, agy_review_request, settle_agy_review, AgyProcess, AgyReview, AgySpawn,
};
use crate::pressure::models::PressureModels;
use crate::pressure::{PressureResult, StepVerdict};

/// How long a stop waits for the review's owner to finish its teardown.
pub(super) const AGY_STOP_LIMIT: Duration = Duration::from_secs(10);

/// The current round's stop handle, shared by the driver and the signal handler. Each round
/// replaces it; it is never cleared, because a stop after the run ended does nothing.
pub(super) type AgyStopSlot = Arc<Mutex<Option<PrintStop>>>;

/// Stop the registered review and wait up to `limit` for its teardown; true when the
/// teardown finished or nothing is registered.
pub(super) fn stop_agy(slot: &AgyStopSlot, limit: Duration) -> bool {
    // Cloned out so the lock is never held across the wait.
    let stop = slot.lock().unwrap_or_else(PoisonError::into_inner).clone();
    match stop {
        Some(stop) => stop.stop_and_wait(limit),
        None => true,
    }
}

/// Whether this run has an agy review, decided once for the dry run and the live run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum AgyPlan {
    Run {
        label: String,
    },
    /// The host runs agy but not for this plan; the reason is printed.
    Skip(String),
    /// The host has no agy lane: the run prints what it printed before agy existed.
    Unavailable,
}

impl AgyPlan {
    /// Decide from the host's `lane` and whether the plan is `visible` to agy. An effort the
    /// model does not offer is an error whatever the host; an unavailable lane or a plan
    /// outside the repository skips the review.
    pub(super) fn decide(
        models: &PressureModels,
        lane: AgyLane,
        visible: Result<(), String>,
    ) -> Result<Self> {
        let label = agy_model_label(&models.agy, &models.agy_effort)?;
        if let AgyLane::Unavailable(_) = lane {
            return Ok(Self::Unavailable);
        }
        if let Err(reason) = visible {
            return Ok(Self::Skip(reason));
        }
        Ok(Self::Run { label })
    }

    /// The agy id when the review runs.
    pub(super) fn label(&self) -> Option<&str> {
        match self {
            Self::Run { label } => Some(label),
            Self::Skip(_) | Self::Unavailable => None,
        }
    }

    /// The line a review skipped for the plan prints; an unavailable lane prints none.
    pub(super) fn skip_notice(&self) -> Option<String> {
        match self {
            Self::Run { .. } | Self::Unavailable => None,
            Self::Skip(reason) => Some(format!("agy review skipped: {reason}")),
        }
    }
}

/// Everything one run's agy reviews are started with.
pub(super) struct AgyReviewer {
    pub(super) model: String,
    pub(super) effort: String,
    pub(super) label: String,
    pub(super) timeout: Duration,
    pub(super) report: PathBuf,
    pub(super) spawn: AgySpawn,
    pub(super) slot: AgyStopSlot,
}

/// A round's result with the agy line to print, if any.
pub(super) struct AgyRound {
    pub(super) result: PressureResult,
    /// A marker, a space, then the text.
    pub(super) line: Option<String>,
}

impl AgyRound {
    pub(super) fn print(&self) {
        if let Some(line) = &self.line {
            super::print_marked(line);
        }
    }
}

impl AgyReviewer {
    /// Start the review of `invocation`, run `foreground` (Claude, and Codex beside it), then
    /// settle the review. A stopped or failed foreground stops the review and waits for it.
    pub(super) fn run_beside(
        &self,
        round: u32,
        repo_root: &Path,
        invocation: &str,
        foreground: impl FnOnce() -> Result<PressureResult>,
    ) -> Result<AgyRound> {
        let stop = PrintStop::new();
        // Registered before the spawn, so a signal during the spawn reaches the owner.
        *self.slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(stop.clone());
        let request = agy_review_request(
            repo_root,
            invocation,
            &self.model,
            &self.effort,
            self.timeout,
        );
        let process = match (self.spawn)(&request, &stop) {
            Ok(process) => process,
            Err(error) => return Ok(refused(round, &error)),
        };
        super::print_marked(&format!(
            "→ agy review ({}, read-only) started in background",
            self.label
        ));
        let result = match foreground() {
            Ok(result) if result.verdict == StepVerdict::Continue => result,
            ended => {
                stop.stop_and_wait(AGY_STOP_LIMIT);
                let _ = process.wait();
                return ended.map(|result| AgyRound { result, line: None });
            }
        };
        Ok(self.settle(round, result, process))
    }

    /// Wait for the review once the foreground ended cleanly and turn it into the round's
    /// result and line. A review that failed, a failed report write included, never stops the
    /// run.
    fn settle(&self, round: u32, result: PressureResult, process: Box<dyn AgyProcess>) -> AgyRound {
        let end = wait_agy(process);
        let Ok(review) = settle_agy_review(&end, &self.report);
        let verdict = match review {
            AgyReview::Stopped => StepVerdict::Stop {
                step: agy_step(round),
                reason: "agy review was stopped".to_owned(),
            },
            _ => result.verdict,
        };
        AgyRound {
            result: PressureResult {
                verdict,
                codex_model_used: result.codex_model_used,
                agy_model_used: Some(self.label.clone()),
            },
            line: review_line(round, &review, &self.report),
        }
    }
}

fn agy_step(round: u32) -> String {
    format!("round {round} Agy")
}

/// A spawn that failed or was refused stops the run before Claude starts.
fn refused(round: u32, error: &anyhow::Error) -> AgyRound {
    let reason = format!("{error:#}");
    AgyRound {
        line: Some(format!(
            "! round {round}: agy review could not start: {reason}"
        )),
        result: PressureResult {
            verdict: StepVerdict::Stop {
                step: agy_step(round),
                reason,
            },
            codex_model_used: None,
            agy_model_used: None,
        },
    }
}

/// The line a settled review prints; a stopped review prints none.
pub(super) fn review_line(round: u32, review: &AgyReview, report: &Path) -> Option<String> {
    match review {
        AgyReview::Written => Some(format!("✓ agy review: {}", report.display())),
        AgyReview::Empty => Some(format!("! round {round}: agy wrote no review")),
        AgyReview::Failed(reason) => Some(format!("! round {round}: agy review failed: {reason}")),
        AgyReview::Stopped => None,
    }
}

/// Wait for the review once the foreground released the terminal.
fn wait_agy(process: Box<dyn AgyProcess>) -> PrintEnd {
    super::terminal::spin_while(
        "waiting for agy review…",
        Duration::from_millis(100),
        || !process.is_finished(),
    );
    process.wait()
}
