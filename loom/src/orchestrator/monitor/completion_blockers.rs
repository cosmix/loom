use std::collections::{HashMap, HashSet};
use std::path::Path;

use chrono::{DateTime, Utc};

use crate::handoff::completion::identity::expected_stage_commit;
use crate::handoff::{current_blocker, load_trusted_session_checkpoint, CompletionCheckpoint};
use crate::models::stage::{Stage, StageStatus};

use super::events::{CompletionEscalation, MonitorEvent};
use super::review_churn_watch::ReviewChurnWatch;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Observation {
    session_id: String,
    fingerprint: String,
    repeat_count: u32,
    escalation: Option<CompletionEscalation>,
}

/// How long an unchanged escalation waits before it is emitted again. The
/// handler does nothing while a child of the session is active, so one delivery
/// is not enough; every poll would repeat its reads and warning. Revisit if the
/// handler starts reporting whether it parked.
const REDELIVERY_SECS: i64 = 30;

#[derive(Default)]
pub(crate) struct CompletionBlockerWatch {
    /// The last emitted observation per stage, and when it was emitted.
    latch: HashMap<String, (Observation, DateTime<Utc>)>,
    read_errors: HashSet<(String, String)>,
    review: ReviewChurnWatch,
}

pub(crate) struct BlockerScan {
    pub(crate) events: Vec<MonitorEvent>,
    pub(crate) owned_stage_ids: HashSet<String>,
}

impl CompletionBlockerWatch {
    pub(crate) fn scan(
        &mut self,
        stages: &[Stage],
        work_dir: &Path,
        repo_root: &Path,
        now: DateTime<Utc>,
    ) -> BlockerScan {
        self.scan_with(stages, work_dir, now, |stage| {
            expected_stage_commit(stage, repo_root).ok()
        })
    }

    fn scan_with<F>(
        &mut self,
        stages: &[Stage],
        work_dir: &Path,
        now: DateTime<Utc>,
        mut commit_for: F,
    ) -> BlockerScan
    where
        F: FnMut(&Stage) -> Option<String>,
    {
        let mut scan = BlockerScan::empty();
        let mut retained = HashSet::new();
        for stage in stages {
            self.scan_stage(
                stage,
                work_dir,
                now,
                &mut commit_for,
                &mut scan,
                &mut retained,
            );
        }
        self.latch.retain(|stage_id, _| retained.contains(stage_id));
        self.review.retain(&retained);
        scan
    }

    fn scan_stage(
        &mut self,
        stage: &Stage,
        work_dir: &Path,
        now: DateTime<Utc>,
        commit_for: &mut impl FnMut(&Stage) -> Option<String>,
        scan: &mut BlockerScan,
        retained: &mut HashSet<String>,
    ) {
        if stage.status != StageStatus::Executing {
            return;
        }
        let Some(session_id) = stage.session.as_deref() else {
            return;
        };
        // Keep cached churn even when there is no checkpoint or blocker.
        retained.insert(stage.id.clone());
        if let Some(observation) = self.retry_observation(stage, session_id, work_dir) {
            self.observe(stage, observation, now, scan);
            return;
        }
        let key = (stage.id.clone(), session_id.to_string());
        let checkpoint = match load_trusted_session_checkpoint(&stage.id, session_id, work_dir) {
            Ok(value) => {
                self.read_errors.remove(&key);
                value
            }
            Err(error) => {
                if self.read_errors.insert(key) {
                    tracing::warn!(
                        stage_id = %stage.id,
                        session_id,
                        error = %error,
                        "Completion checkpoint is unreadable"
                    );
                }
                return;
            }
        };
        if let Some(observation) = checkpoint
            .as_ref()
            .and_then(|checkpoint| classify(checkpoint, stage, commit_for(stage).as_deref(), now))
        {
            self.observe(stage, observation, now, scan);
        } else {
            self.latch.remove(&stage.id);
        }
    }

    fn retry_observation(
        &mut self,
        stage: &Stage,
        session_id: &str,
        work_dir: &Path,
    ) -> Option<Observation> {
        if stage.retry.failed_runs_exhausted() {
            return Some(failed_runs_observation(stage, session_id));
        }
        if stage.plan_version != 2 {
            return None;
        }
        let churn = self.review.churn(stage, work_dir)?;
        if !churn.exhausted() {
            return None;
        }
        let last = churn.rounds.last()?;
        Some(Observation {
            session_id: session_id.to_string(),
            fingerprint: format!("review-round-{last}"),
            repeat_count: churn.counted,
            escalation: Some(CompletionEscalation::ReviewNoProgress),
        })
    }

    /// Emit a changed observation, and an unchanged escalation again after
    /// [`REDELIVERY_SECS`] for as long as its cause holds.
    fn observe(
        &mut self,
        stage: &Stage,
        observation: Observation,
        now: DateTime<Utc>,
        scan: &mut BlockerScan,
    ) {
        scan.owned_stage_ids.insert(stage.id.clone());
        let delivered = self.latch.get(&stage.id).is_some_and(|(last, at)| {
            *last == observation
                && (observation.escalation.is_none()
                    || now.signed_duration_since(*at).num_seconds() < REDELIVERY_SECS)
        });
        if !delivered {
            scan.events.push(observation.event(&stage.id));
            self.latch.insert(stage.id.clone(), (observation, now));
        }
    }
}

fn failed_runs_observation(stage: &Stage, session_id: &str) -> Observation {
    Observation {
        session_id: session_id.to_string(),
        fingerprint: stage
            .retry
            .failed_runs_fingerprint
            .clone()
            .unwrap_or_else(|| "failed-runs".to_string()),
        repeat_count: stage.retry.failed_runs,
        escalation: Some(CompletionEscalation::NoProgress),
    }
}

impl BlockerScan {
    fn empty() -> Self {
        Self {
            events: Vec::new(),
            owned_stage_ids: HashSet::new(),
        }
    }
}

impl Observation {
    fn event(&self, stage_id: &str) -> MonitorEvent {
        let fields = || {
            (
                stage_id.to_string(),
                self.session_id.clone(),
                self.fingerprint.clone(),
            )
        };
        match self.escalation {
            Some(escalation) => {
                let (stage_id, session_id, fingerprint) = fields();
                MonitorEvent::CompletionBlocked {
                    stage_id,
                    session_id,
                    fingerprint,
                    repeat_count: self.repeat_count,
                    escalation,
                }
            }
            None => {
                let (stage_id, session_id, fingerprint) = fields();
                MonitorEvent::CompletionPending {
                    stage_id,
                    session_id,
                    fingerprint,
                    repeat_count: self.repeat_count,
                }
            }
        }
    }
}

fn classify(
    checkpoint: &CompletionCheckpoint,
    stage: &Stage,
    current_commit: Option<&str>,
    now: DateTime<Utc>,
) -> Option<Observation> {
    if checkpoint.capacity_exhausted && checkpoint.accepted.is_none() {
        return Some(Observation {
            session_id: checkpoint.session_id.clone(),
            fingerprint: checkpoint
                .blocker
                .as_ref()
                .map(|blocker| blocker.fingerprint.clone())
                .unwrap_or_else(|| "capacity-exhausted".to_string()),
            repeat_count: checkpoint.repeat_count(),
            escalation: Some(CompletionEscalation::CapacityExhausted),
        });
    }
    let blocker = current_blocker(checkpoint, stage, current_commit)?;
    let repeat_count = checkpoint.repeat_count();
    let escalation = if repeat_count >= 2 {
        Some(CompletionEscalation::Repeated)
    } else if repeat_count == 1 && idle_budget_expired(checkpoint, stage, now) {
        Some(CompletionEscalation::IdleBudgetExpired)
    } else {
        None
    };
    Some(Observation {
        session_id: checkpoint.session_id.clone(),
        fingerprint: blocker.fingerprint.clone(),
        repeat_count,
        escalation,
    })
}

fn idle_budget_expired(
    checkpoint: &CompletionCheckpoint,
    stage: &Stage,
    now: DateTime<Utc>,
) -> bool {
    let Some(observed) = checkpoint
        .last_observed_at
        .as_deref()
        .and_then(crate::utils::parse_rfc3339_utc)
    else {
        return false;
    };
    let elapsed = now.signed_duration_since(observed).num_seconds();
    u64::try_from(elapsed).is_ok_and(|seconds| seconds > stage.effective_subagent_timeout_secs())
}

/// Drop the silence reports the completion blocker speaks for: those of the
/// stage session it was observed on. A contract writer's silence is its own.
pub(crate) fn filter_owned_hung_events(
    events: &mut Vec<MonitorEvent>,
    owned_stage_ids: &HashSet<String>,
    stages: &[Stage],
) {
    let writer_of = |session_id: &str| {
        stages
            .iter()
            .any(|stage| stage.unit_record.contract_session.as_deref() == Some(session_id))
    };
    events.retain(|event| {
        !matches!(event, MonitorEvent::SessionHung { stage_id: Some(stage_id), session_id, .. }
            if owned_stage_ids.contains(stage_id) && !writer_of(session_id))
    });
}

#[cfg(test)]
#[path = "completion_blockers_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "no_progress_scan_tests.rs"]
mod no_progress_scan_tests;
