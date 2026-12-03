//! Stage lifecycle states, status buckets, and status text conversions.

use serde::{Deserialize, Serialize};

/// Status of a stage in the execution lifecycle.
///
/// State machine transitions:
/// - `WaitingForDeps` -> `Queued` (when all dependencies are Completed AND merged)
/// - `Queued` -> `Executing` | `Blocked` (when session spawns, or pre-execution failure)
/// - `Executing` -> `Completed` | `Blocked` | `NeedsHandoff` | `WaitingForInput`
/// - `WaitingForInput` -> `Executing` (when input provided)
/// - `Blocked` -> `Queued` (when unblocked)
/// - `NeedsHandoff` -> `Queued` (when new session resumes)
/// - `Completed` is terminal for work, but stage may still be pending merge
///
/// # Scheduling Invariant
///
/// A stage transitions to `Queued` only when ALL dependencies have BOTH:
/// - `status == Completed` (work is done)
/// - `merged == true` (changes merged to main)
///
/// This ensures dependent stages can use main as their base, with all dependency work.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum StageStatus {
    /// Stage is waiting for upstream dependencies to complete AND merge.
    /// Cannot be executed until all dependencies are Completed with `merged: true`.
    #[default]
    #[serde(rename = "waiting-for-deps", alias = "pending")]
    WaitingForDeps,

    /// Stage dependencies are satisfied and merged; queued for execution.
    /// Orchestrator will pick from Queued stages to spawn sessions.
    #[serde(rename = "queued", alias = "ready")]
    Queued,

    /// Stage is actively being worked on by a session.
    #[serde(rename = "executing")]
    Executing,

    /// Stage needs user input/decision before continuing.
    #[serde(rename = "waiting-for-input")]
    WaitingForInput,

    /// Stage encountered an error and was stopped.
    /// Can be unblocked back to Queued after intervention.
    #[serde(rename = "blocked")]
    Blocked,

    /// Stage work is done. May still need merging before dependents can run.
    /// See `merged` field on Stage for merge status.
    #[serde(rename = "completed", alias = "verified")]
    Completed,

    /// Session hit context limit; needs new session to continue.
    #[serde(rename = "needs-handoff", alias = "needshandoff")]
    NeedsHandoff,

    /// Stage was explicitly skipped by user.
    /// Terminal state - does NOT satisfy dependencies.
    #[serde(rename = "skipped")]
    Skipped,

    /// Stage completed work but has merge conflicts to resolve.
    /// Transitions from Executing when progressive merge detects conflicts.
    /// Spawns a conflict resolution session to handle the merge.
    #[serde(rename = "merge-conflict")]
    MergeConflict,

    /// Stage finished executing but acceptance criteria failed.
    /// Can be retried by transitioning back to Executing.
    #[serde(rename = "completed-with-failures")]
    CompletedWithFailures,

    /// Stage merge failed with an actual error (not conflicts).
    /// Can be retried by transitioning back to Executing.
    #[serde(rename = "merge-blocked")]
    MergeBlocked,

    /// Stage needs human review before continuing.
    /// The agent has flagged something that requires human judgment.
    #[serde(rename = "needs-human-review")]
    NeedsHumanReview,

    /// Stage's criterion was disputed (acceptance criterion, wiring
    /// check, or wiring test); awaiting an adjudicator verdict.
    /// The dispute records live at `.loom/work/disputes/<stage>/<n>/`.
    #[serde(rename = "needs-adjudication")]
    NeedsAdjudication,
}

/// Coarse classification of a [`StageStatus`] into one of four display/summary
/// buckets.
///
/// This is the single source of truth for the executing/pending/completed/blocked
/// categorization that both the CLI status collector and the daemon status
/// responder need. Those two used to keep independently hand-synced match blocks
/// (the "matching CLI semantics" comment was the tell); they now both route
/// through [`StageStatus::bucket`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatusBucket {
    /// A session is (or should be) actively working: `Executing`, plus the
    /// active-attention handoff/input states the daemon counts as ongoing work.
    Executing,
    /// Not yet started, waiting in the scheduler: `WaitingForDeps`, `Queued`.
    Pending,
    /// Terminal success-ish: `Completed`, `Skipped`.
    Completed,
    /// Stopped and needing attention: `Blocked`, the merge-failure states, and the
    /// review/adjudication states.
    Blocked,
}

impl std::fmt::Display for StageStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StageStatus::WaitingForDeps => write!(f, "WaitingForDeps"),
            StageStatus::Queued => write!(f, "Queued"),
            StageStatus::Executing => write!(f, "Executing"),
            StageStatus::WaitingForInput => write!(f, "WaitingForInput"),
            StageStatus::Blocked => write!(f, "Blocked"),
            StageStatus::Completed => write!(f, "Completed"),
            StageStatus::NeedsHandoff => write!(f, "NeedsHandoff"),
            StageStatus::Skipped => write!(f, "Skipped"),
            StageStatus::MergeConflict => write!(f, "MergeConflict"),
            StageStatus::CompletedWithFailures => write!(f, "CompletedWithFailures"),
            StageStatus::MergeBlocked => write!(f, "MergeBlocked"),
            StageStatus::NeedsHumanReview => write!(f, "NeedsHumanReview"),
            StageStatus::NeedsAdjudication => write!(f, "NeedsAdjudication"),
        }
    }
}

impl std::str::FromStr for StageStatus {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> std::result::Result<Self, Self::Err> {
        match s {
            "executing" => Ok(StageStatus::Executing),
            "waiting-for-deps" | "pending" => Ok(StageStatus::WaitingForDeps),
            "queued" | "ready" => Ok(StageStatus::Queued),
            "completed" | "verified" => Ok(StageStatus::Completed),
            "blocked" => Ok(StageStatus::Blocked),
            "needs-handoff" | "needshandoff" => Ok(StageStatus::NeedsHandoff),
            "waiting-for-input" => Ok(StageStatus::WaitingForInput),
            "merge-conflict" => Ok(StageStatus::MergeConflict),
            "completed-with-failures" => Ok(StageStatus::CompletedWithFailures),
            "merge-blocked" => Ok(StageStatus::MergeBlocked),
            "skipped" => Ok(StageStatus::Skipped),
            "needs-human-review" => Ok(StageStatus::NeedsHumanReview),
            "needs-adjudication" => Ok(StageStatus::NeedsAdjudication),
            _ => anyhow::bail!("Unknown stage status: '{s}'"),
        }
    }
}
