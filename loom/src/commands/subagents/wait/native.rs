//! Native workers (codex and agy) in the bounded wait.
//!
//! A `<provider>:<unit>` selector must bind to the unit's current native record.
//! Binding fails if the record is missing. Each poll reads the bound invocation
//! directly, independently of the lifecycle journal.

use std::path::Path;
use std::time::Duration;

use anyhow::{anyhow, ensure, Context, Result};
use chrono::{DateTime, Utc};

use crate::native_worker::index::{unit_snapshot, unit_state};
use crate::native_worker::model::{
    provider_mismatch, EventRecord, NativeEvent, NativeUnitState, Outcome, Ownership, Phase,
};
use crate::native_worker::store::invocation_dir;
use crate::subagent_lifecycle::WorkerOutcome;

use super::identity::IdentityScope;
use super::model::{BoundWorker, EvidenceReference, WorkerSpec};

/// Evidence source name recorded for a native worker.
const NATIVE_SOURCE: &str = "native_worker";

/// Map one folded native record onto the wait's outcome vocabulary.
pub(super) fn outcome_for(
    state: &NativeUnitState,
    now: DateTime<Utc>,
    stall_budget: Duration,
) -> WorkerOutcome {
    if state.ownership == Ownership::Unverified {
        return WorkerOutcome::Unknown(
            "native worker processes could not be proven stopped".into(),
        );
    }
    // A queued unit has produced nothing since admission, so no stall clock applies to it.
    if state.phase == Phase::Queued {
        return WorkerOutcome::Active;
    }
    if state.phase != Phase::Terminal {
        let budget = chrono::Duration::from_std(stall_budget).unwrap_or(chrono::Duration::MAX);
        let quiet = now - state.last_progress_at;
        return if quiet > budget {
            WorkerOutcome::Stalled(format!(
                "native worker {} made no progress for {}s (budget {}s)",
                state.manifest.unit_id,
                quiet.num_seconds(),
                stall_budget.as_secs()
            ))
        } else {
            WorkerOutcome::Active
        };
    }
    if state.ownership == Ownership::Held {
        return WorkerOutcome::Active;
    }
    let reason = || {
        state
            .outcome_reason
            .clone()
            .unwrap_or_else(|| "no reason recorded".to_owned())
    };
    match state.outcome {
        Some(Outcome::Succeeded) => WorkerOutcome::Succeeded,
        Some(Outcome::Cancelled) => WorkerOutcome::Cancelled(reason()),
        Some(Outcome::Failed | Outcome::TimedOut) => WorkerOutcome::Failed(reason()),
        Some(Outcome::Unknown) => WorkerOutcome::Unknown(reason()),
        None => WorkerOutcome::Unknown("terminal record has no outcome".into()),
    }
}

/// `<stage_id>/<invocation_id>`: how a bound worker names its record.
fn locator(stage_id: &str, invocation_id: &str) -> String {
    format!("{stage_id}/{invocation_id}")
}

/// Re-read the record a native worker was bound to.
///
/// `unit_state` returns the newest invocation of the unit, so a restart shows
/// up as a different invocation id and ends the wait instead of silently
/// following the new run.
pub(super) fn state_of(work_dir: &Path, worker: &BoundWorker) -> Result<NativeUnitState, String> {
    snapshot_of(work_dir, worker).map(|(state, _)| state)
}

/// [`state_of`] with the events the state was folded from, from one index read.
pub(super) fn snapshot_of(
    work_dir: &Path,
    worker: &BoundWorker,
) -> Result<(NativeUnitState, Vec<EventRecord>), String> {
    let Some((stage, invocation)) = worker
        .native_invocation
        .as_deref()
        .and_then(|locator| locator.split_once('/'))
    else {
        return Err("native worker has no bound invocation".into());
    };
    let unit = &worker.worker.id;
    let (state, events) = unit_snapshot(work_dir, stage, unit)
        .map_err(|error| format!("native worker record is unreadable: {error:?}"))?
        .ok_or_else(|| "native worker record is missing".to_owned())?;
    if state.manifest.invocation_id != invocation {
        return Err(format!(
            "unit '{unit}' was restarted as {}; watch it again",
            state.manifest.invocation_id
        ));
    }
    Ok((state, events))
}

/// Progress of a native worker the wait still considers `Active`.
pub(super) struct ActiveProgress {
    /// Seconds since the newest provider event; `None` before the first one.
    pub(super) age_secs: Option<u64>,
    /// `<provider>:<unit>` per predecessor of a queued unit; empty in every other phase.
    pub(super) queued_after: Vec<String>,
}

/// The predecessors a queued unit still waits behind, as worker names.
fn queued_after(state: &NativeUnitState) -> Vec<String> {
    if state.phase != Phase::Queued {
        return Vec::new();
    }
    state
        .after
        .iter()
        .map(|predecessor| predecessor.provider.selector(&predecessor.unit_id))
        .collect()
}

/// The newest thread, turn or progress event. Admission, boundary and control
/// events are loom's own bookkeeping, so they never count as provider progress.
fn provider_progress_at(events: &[EventRecord]) -> Option<DateTime<Utc>> {
    events
        .iter()
        .filter(|record| {
            matches!(
                record.event,
                NativeEvent::ThreadStarted { .. }
                    | NativeEvent::TurnStarted { .. }
                    | NativeEvent::Progress
                    | NativeEvent::Usage { .. }
            )
        })
        .map(|record| record.at)
        .max()
}

/// Whole seconds from `at` to `now`; a time in the future reads as 0.
fn age_secs(at: DateTime<Utc>, now: DateTime<Utc>) -> u64 {
    u64::try_from((now - at).num_seconds()).unwrap_or(0)
}

/// Read the worker's record once and report its provider progress when its
/// outcome is `Active`; any other state or unreadable record yields `None`.
pub(super) fn active_progress(
    work_dir: &Path,
    worker: &BoundWorker,
    now: DateTime<Utc>,
    stall_budget: Duration,
) -> Option<ActiveProgress> {
    let (state, events) = snapshot_of(work_dir, worker).ok()?;
    (outcome_for(&state, now, stall_budget) == WorkerOutcome::Active).then(|| ActiveProgress {
        age_secs: provider_progress_at(&events).map(|at| age_secs(at, now)),
        queued_after: queued_after(&state),
    })
}

/// Bind a native selector to the current native invocation in this worktree. A selector whose
/// provider differs from the record's is refused, naming the right selector.
pub(super) fn bind(scope: &IdentityScope, spec: WorkerSpec) -> Result<BoundWorker> {
    let state = unit_state(&scope.work_dir, &scope.stage_id, &spec.id)
        .map_err(|error| {
            anyhow!(
                "native worker record for unit '{}' is unreadable: {error:?}",
                spec.id
            )
        })?
        .with_context(|| format!("native worker record for unit '{}' is missing", spec.id))?;
    let manifest = state.manifest;
    if let Some(provider) = spec.kind.provider() {
        ensure!(
            provider == manifest.provider,
            "{}",
            provider_mismatch(provider, manifest.provider, &spec.id)
        );
    }
    ensure!(
        manifest.workspace_root == scope.canonical_worktree,
        "native worker record names another worktree"
    );
    Ok(BoundWorker {
        worker: spec,
        lifecycle_identity: None,
        native_invocation: Some(locator(&scope.stage_id, &manifest.invocation_id)),
        evidence: vec![EvidenceReference {
            source: NATIVE_SOURCE.into(),
            path: invocation_dir(&scope.work_dir, &scope.stage_id, &manifest.invocation_id),
            identity: manifest.invocation_id,
        }],
    })
}
