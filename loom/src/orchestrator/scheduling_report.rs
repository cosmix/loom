//! Why ready stages did not start ("the plan looks stalled — what is it waiting for?").
//!
//! # Why this exists
//!
//! A stage sitting in `Queued` is the single most confusing state loom can
//! present. It means the scheduler considered the stage and declined to start
//! it, but every reason for declining used to be invisible: the spawn guard
//! logged once per daemon run and then went quiet, the concurrency limit
//! logged nothing at all, and `loom status` showed a cheerful "Queued" either
//! way. An operator could not tell "starting in a moment" from "will never
//! start until you intervene".
//!
//! The orchestrator checks this report every poll and replaces it when the
//! snapshot changes. Both dashboards read it from disk so the report stays
//! available when the scheduler stops answering. See [`crate::orchestrator::tick`]
//! for scheduler liveness.

use crate::fs::safe_read::read_to_string_bounded;
use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[path = "scheduling_report_agy.rs"]
mod agy;
#[path = "scheduling_report_codex.rs"]
mod codex;
#[path = "scheduling_report_guard.rs"]
mod guard;
#[path = "scheduling_report_loop.rs"]
mod loop_alert;
#[path = "scheduling_report_subagents.rs"]
mod subagents;
#[cfg(test)]
#[path = "scheduling_report_tests.rs"]
mod tests;
#[path = "scheduling_report_units.rs"]
mod units_alerts;
#[cfg(test)]
#[path = "scheduling_report_write_tests.rs"]
mod write_tests;

pub use agy::agy_lane_note;
pub use codex::codex_lane_note;

/// File name inside `.loom/work/` holding the report.
const REPORT_FILE: &str = "scheduling.json";

/// Largest published report `write` reads back to compare. A larger one is
/// rewritten without comparing.
const MAX_COMPARED_BYTES: usize = 1024 * 1024;

/// How long a stage may sit unstarted before it is worth surfacing.
///
/// Below this, "Queued" is just normal scheduling latency — a worktree being
/// created, an auto-merge finishing. Above it, something is holding the stage
/// back and the operator should be told what.
const REPORT_AFTER_SECS: i64 = 60;

/// Why a ready stage was not started this tick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum BlockReason {
    /// All session slots are in use. Resolves as running stages finish.
    ConcurrencyLimit { running: usize, max: usize },
    /// The stage is held (`loom stage hold`). Resolves on release.
    Held,
    /// A dependency is not satisfied. `self_resolving` distinguishes "waiting
    /// for the daemon" from "waiting for you".
    Dependency {
        dependency: String,
        detail: String,
        self_resolving: bool,
    },
    /// The dependency check itself failed (git error, unreadable stage file).
    DependencyCheckFailed { detail: String },
    /// Base-branch resolution reported the stage as not schedulable.
    SchedulingNotReady { detail: String },
    /// Nothing proves the stage is free to start: its session inventory, lock
    /// or file cannot be read, or starting failed. Needs an operator to look.
    OwnershipUncertain { detail: String },
    /// The target guard holds the stage back: a knowledge stage waits while
    /// the target branch is held, and a stage cut from the target waits
    /// while the guard record cannot be read. Resolves once the operator
    /// accepts or restores the target, or the record reads again.
    TargetHeld,
}

impl BlockReason {
    /// Whether the orchestrator is expected to clear this without help.
    pub fn self_resolving(&self) -> bool {
        match self {
            BlockReason::ConcurrencyLimit { .. } => true,
            BlockReason::Held => false,
            BlockReason::Dependency { self_resolving, .. } => *self_resolving,
            BlockReason::DependencyCheckFailed { .. } => false,
            BlockReason::SchedulingNotReady { .. } => true,
            BlockReason::OwnershipUncertain { .. } => false,
            BlockReason::TargetHeld => false,
        }
    }

    /// One-line explanation for a dashboard.
    pub fn describe(&self) -> String {
        match self {
            BlockReason::ConcurrencyLimit { running, max } => {
                format!("all {running}/{max} session slots busy")
            }
            BlockReason::Held => "stage is held (`loom stage release <id>`)".to_string(),
            BlockReason::Dependency {
                dependency, detail, ..
            } => format!("dependency '{dependency}' {detail}"),
            BlockReason::DependencyCheckFailed { detail } => {
                format!("dependency check failed: {detail}")
            }
            BlockReason::SchedulingNotReady { detail } => detail.clone(),
            BlockReason::OwnershipUncertain { detail } => detail.clone(),
            BlockReason::TargetHeld => {
                "waiting while the target branch is held (loom target status)".to_string()
            }
        }
    }
}

/// A ready-but-unstarted stage and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockedStage {
    pub stage_id: String,
    /// When the orchestrator first saw this stage ready and could not start
    /// it. In-memory on the daemon side, so it resets on restart — which is
    /// correct: a restart is a fresh scheduling attempt.
    pub queued_since: DateTime<Utc>,
    pub reason: BlockReason,
}

impl BlockedStage {
    pub fn waiting_secs(&self, now: DateTime<Utc>) -> i64 {
        (now - self.queued_since).num_seconds().max(0)
    }
}

/// A working limit that stands on a provider (AD1).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderLimit {
    pub provider: crate::models::stage::Implementer,
    pub limit: usize,
    pub cut_from: usize,
    pub signal_at: DateTime<Utc>,
}

/// A queue entry whose Claude start could not be tied to it (CU3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnboundUnit {
    pub stage_id: String,
    pub unit_id: String,
    pub agent_type: String,
    pub since: DateTime<Utc>,
}

/// The full snapshot written each poll.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchedulingReport {
    pub blocked: Vec<BlockedStage>,
    /// Why the Codex lane is unavailable, set while a stage that is neither
    /// completed nor skipped lists codex in `implementers`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub codex_lane_unavailable: Option<String>,
    /// Why the agy lane is unavailable, set while a stage that is neither
    /// completed nor skipped lists agy in `implementers`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agy_lane_unavailable: Option<String>,
    /// NS3: one line per native provider a running stage licenses, e.g.
    /// `codex subagents: off: no probe yet; the daemon starts one at the first codex unit it admits`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub native_subagents: Vec<String>,
    /// AD1: the working limits that stand, from admission.json; None while none does.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_limits: Option<Vec<ProviderLimit>>,
    /// CU3: queue entries whose Claude start could not be tied to them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unbound_units: Vec<UnboundUnit>,
}

fn report_path(work_dir: &Path) -> PathBuf {
    work_dir.join(REPORT_FILE)
}

/// Publish the snapshot if its serialized contents have changed.
///
/// Best-effort, like the tick: a diagnostic that cannot be written must not
/// disturb scheduling.
pub fn write(work_dir: &Path, report: &SchedulingReport) {
    let Ok(json) = serde_json::to_string_pretty(report) else {
        return;
    };
    // Any read error counts as changed, so the write replaces a symlink, a
    // special file or an oversized file left at the report path.
    let published = read_to_string_bounded(work_dir, Path::new(REPORT_FILE), MAX_COMPARED_BYTES);
    if published.is_ok_and(|current| current == json) {
        return;
    }
    let _ = crate::fs::cache_io::atomic_write(&report_path(work_dir), &json);
}

/// Read the last snapshot. `Ok(None)` when absent or unparseable.
pub fn read(work_dir: &Path) -> Result<Option<SchedulingReport>> {
    let path = report_path(work_dir);
    if !path.exists() {
        return Ok(None);
    }

    let content = std::fs::read_to_string(&path)?;
    Ok(serde_json::from_str(&content).ok())
}

/// Remove the report (daemon shutdown).
pub fn clear(work_dir: &Path) {
    let _ = std::fs::remove_file(report_path(work_dir));
}

/// How loudly to render an alert.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    /// Progress is happening, but slower than expected, or waiting on a slot.
    Info,
    /// Needs a human; nothing will change on its own.
    Warning,
    /// The scheduler itself has stopped.
    Critical,
}

impl Severity {
    /// The glyph both dashboards put before an alert of this severity.
    pub fn marker(self) -> &'static str {
        match self {
            Severity::Critical => "\u{2716}",
            Severity::Warning => "!",
            Severity::Info => "\u{00b7}",
        }
    }
}

/// A display-ready line for either dashboard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Alert {
    pub severity: Severity,
    pub text: String,
}

/// Build the alert list shown by `loom status` and the live TUI.
///
/// Both dashboards call this so their wording and thresholds cannot drift
/// apart.
///
/// A target hold recorded by the target guard comes first, as a warning,
/// whether the daemon runs or not: it is a recorded fact that outlives the
/// daemon. So does a guard record that cannot be read, which holds every
/// target. Everything else is gated on `daemon_running`. The tick and the
/// scheduling report describe live scheduling, and a daemon killed with
/// SIGKILL leaves both behind: without the gate, a stopped daemon would
/// report its final tick as a stall and its last blocked stages as though
/// they were still waiting.
pub fn alerts(work_dir: &Path, daemon_running: bool) -> Vec<Alert> {
    // guard_alerts (scheduling_report_guard.rs) renders each recorded hold with hold_alert().
    let mut alerts = guard::guard_alerts(work_dir);
    if !daemon_running {
        return alerts;
    }

    let now = Utc::now();

    if let Some(alert) = loop_alert::loop_alert(work_dir, now) {
        alerts.push(alert);
    }

    let Ok(Some(report)) = read(work_dir) else {
        return alerts;
    };
    alerts.extend(codex::codex_lane_alert(&report));
    alerts.extend(agy::agy_lane_alert(&report));
    alerts.extend(units_alerts::limit_alerts(&report));
    alerts.extend(units_alerts::unbound_alerts(&report));
    alerts.extend(subagents::subagent_alerts(&report));

    for blocked in &report.blocked {
        let waited = blocked.waiting_secs(now);
        if waited < REPORT_AFTER_SECS {
            continue;
        }

        alerts.push(Alert {
            severity: if blocked.reason.self_resolving() {
                Severity::Info
            } else {
                Severity::Warning
            },
            text: format!(
                "{} queued {} — {}",
                blocked.stage_id,
                crate::utils::format_elapsed(waited),
                blocked.reason.describe()
            ),
        });
    }

    alerts
}
