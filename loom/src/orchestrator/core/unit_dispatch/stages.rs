use std::path::Path;

use chrono::Utc;
use tracing::{debug, warn};

use crate::models::stage::Implementer;
use crate::native_worker::{model::Provider, subagent_gate};
use crate::orchestrator::scheduling_report::{BlockReason, ProviderLimit, UnboundUnit};
use crate::units::{admission, queue, waits};

use super::super::{lifecycle_snapshot::StageSnapshot, Orchestrator};

impl Orchestrator {
    /// DP11: the stages-at-once bound for this tick.
    pub(in crate::orchestrator::core) fn stages_at_once(&self) -> usize {
        if self.config.max_parallel_from_flag {
            self.config.max_parallel_sessions
        } else {
            self.units.limits.stages_at_once
        }
    }
    /// DP8: a stage the bound held back has started; records its wait.
    pub(in crate::orchestrator::core) fn note_stage_started(&mut self, stage_id: &str) {
        if !self.units.capped_stages.remove(stage_id) {
            return;
        }
        let Some(since) = self.queued_since.get(stage_id) else {
            return;
        };
        let plan_id = self.config.plan_id.as_deref().unwrap_or_default();
        let secs = (Utc::now() - *since).num_seconds().max(0) as u64;
        if let Err(error) = waits::note_stage_wait(&self.config.work_dir, plan_id, secs) {
            warn!(stage_id, %error, "Cannot record stage wait");
        }
    }

    pub(in crate::orchestrator::core) fn record_capped_stage(
        &mut self,
        stage_id: &str,
        running: usize,
        max: usize,
    ) {
        self.spawn_blocks.insert(
            stage_id.to_owned(),
            BlockReason::ConcurrencyLimit { running, max },
        );
        self.units.capped_stages.insert(stage_id.to_owned());
    }

    pub(in crate::orchestrator::core) fn refresh_native_providers(
        &mut self,
        snapshot: &StageSnapshot,
    ) {
        let stages = || {
            snapshot
                .records
                .values()
                .map(|(stage, _)| &stage.implementers)
        };
        self.units.native_providers = [
            stages()
                .any(|lanes| lanes.includes_codex())
                .then_some(Provider::Codex),
            stages()
                .any(|lanes| lanes.includes_agy())
                .then_some(Provider::Agy),
        ]
        .into_iter()
        .flatten()
        .collect();
    }

    pub(in crate::orchestrator::core) fn native_subagent_lines(&self) -> Vec<String> {
        if self.units.native_providers.is_empty() {
            return Vec::new();
        }
        subagent_gate::state_lines(&self.units.native_providers)
    }
}

/// The scheduling report's working-limit lines from `admission.json`.
pub(in crate::orchestrator::core) fn provider_limits(
    work_dir: &Path,
) -> Option<Vec<ProviderLimit>> {
    let state = match admission::load(work_dir) {
        Ok(state) => state?,
        Err(error) => {
            debug!(%error, "Cannot read provider limits for the scheduling report");
            return None;
        }
    };
    let limits: Vec<_> = [Implementer::Claude, Implementer::Codex, Implementer::Agy]
        .into_iter()
        .filter_map(|provider| {
            let admission = state.of(provider);
            Some(ProviderLimit {
                provider,
                limit: admission.limit?,
                cut_from: admission.cut_from?,
                signal_at: admission.last_throttle_at?,
            })
        })
        .collect();
    (!limits.is_empty()).then_some(limits)
}

/// The scheduling report's lines for entries whose worker is `Worker::Unbound`.
pub(in crate::orchestrator::core) fn unbound_units(work_dir: &Path) -> Vec<UnboundUnit> {
    let mut unbound = Vec::new();
    for stage_id in queue::stages(work_dir) {
        let Ok(Some(queue)) = queue::load(work_dir, &stage_id) else {
            continue;
        };
        for entry in queue.units {
            if let Some(queue::Worker::Unbound { agent_type, since }) = entry.worker {
                unbound.push(UnboundUnit {
                    stage_id: stage_id.clone(),
                    unit_id: entry.id,
                    agent_type,
                    since,
                });
            }
        }
    }
    unbound.sort_by(|a, b| (&a.stage_id, &a.unit_id).cmp(&(&b.stage_id, &b.unit_id)));
    unbound
}

#[cfg(test)]
#[path = "stages_tests.rs"]
mod tests;
