//! The daemon's unit scheduler (common.md DP1 to DP12): one pass per tick
//! over every daemon-run stage, then one placement over all of them.

mod check_jobs;
#[cfg(test)]
mod fake_ports;
mod fill;
mod live_ports;
#[cfg(test)]
mod live_tick_tests;
mod place_pass;
mod ports;
mod review_pass;
mod stage_pass;
mod stages;
#[cfg(test)]
mod tick_contract_tests;

use std::collections::{HashMap, HashSet};
use std::path::Path;

use anyhow::Result;
use chrono::{DateTime, Utc};

use super::{Orchestrator, OrchestratorConfig};
use crate::fs::stage_store::load_stage;
use crate::models::stage::{Implementer, Stage, StageStatus, StageType};
use crate::units::admission::Ceilings;
use crate::units::queue;
use crate::units::waits::WaitReason;
use crate::user_config::{keys, load_strict, ConfigValue};
use live_ports::LivePorts;
use place_pass::{place_pass, PlaceSite};
use ports::UnitPorts;
use stage_pass::{stage_pass, warn_once, StagePassReport};

pub(super) use fill::fill_queue;
pub(super) use stages::{provider_limits, unbound_units};

/// The configuration the tick read last (DP11). Re-read on every tick.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct TickLimits {
    pub(super) ceilings: Ceilings,
    /// The key `ceilings.max_parallel`; used only when `loom run -p` was not given.
    pub(super) stages_at_once: usize,
    /// `ceilings.shift_percent` (AD3).
    pub(super) shift_percent: f64,
}

impl Default for TickLimits {
    /// Real in the skeleton: no ceiling, the default of `loom run -p`, and the
    /// key's default of 75.
    fn default() -> Self {
        Self {
            ceilings: Ceilings::default(),
            stages_at_once: OrchestratorConfig::default().max_parallel_sessions,
            shift_percent: 75.0,
        }
    }
}

/// What the scheduler keeps between ticks. Nothing here is a unit's state:
/// the queue file holds that (DP2). A daemon restart loses this and loses
/// nothing a tick cannot read again.
#[derive(Debug, Default)]
pub(super) struct UnitTickState {
    pub(super) limits: TickLimits,
    /// (stage id, agent id) to the offset of the next `claude_rows` read.
    pub(super) claude_offsets: HashMap<(String, String), u64>,
    /// (stage id, agent id) to the time of the newest lagging signal read
    /// from that worker's transcript (TH6: the attempt's throttle mark).
    pub(super) claude_marks: HashMap<(String, String), DateTime<Utc>>,
    /// Ready stages that were held back by the stages-at-once bound (DP8).
    pub(super) capped_stages: HashSet<String>,
    /// (stage id, unit id) to why the entry waits for room and on whose bound,
    /// from the last placement that answered Wait and from the retry hold (DP8,
    /// AD1). The next tick reads which providers had an entry waiting from here.
    /// After a restart a wait with no entry here is recorded with the reason the
    /// admitting view shows.
    pub(super) wait_reasons: HashMap<(String, String), (WaitReason, Implementer)>,
    /// (stage id, unit id) to the native providers a shifted start of the waiting
    /// entry was refused on: placement passes them over, so the same
    /// refused move does not repeat on every tick. A daemon restart forgets it,
    /// which costs one more refused try.
    pub(super) refused_shifts: HashMap<(String, String), Vec<Implementer>>,
    /// Native providers some stage of the current snapshot licenses; set by
    /// `start_ready_stages`, read by the scheduling report's subagent lines.
    pub(super) native_providers: Vec<crate::native_worker::model::Provider>,
    /// Keys of warnings already logged, so a repeating one logs once.
    pub(super) warned: HashSet<String>,
}

impl Orchestrator {
    /// One scheduler pass.
    pub(super) fn tick_units(&mut self) {
        let ports = LivePorts::new(&self.config.work_dir);
        self.tick_with(&ports);
    }

    /// The pass over `ports`: every stage's own pass, then one placement over all of them.
    fn tick_with(&mut self, ports: &dyn UnitPorts) {
        let now = Utc::now();
        self.read_limits();
        // Without a queue there is nothing to settle, count or place. A working
        // limit that stands grows by the clock, so the next queue's tick makes up for it.
        if queue::stages(&self.config.work_dir).is_empty() {
            return;
        }
        let mut passes = Vec::new();
        for (stage, session_id) in self.unit_stages() {
            let (work_dir, repo_root) = (&self.config.work_dir, &self.config.repo_root);
            let units = &mut self.units;
            let report = stage_pass(ports, units, work_dir, repo_root, &stage, &session_id, now);
            passes.push(((stage, session_id), report));
        }
        let (stages, reports) = placeable(passes);
        let placed = place_pass(
            ports,
            &mut self.units,
            PlaceSite {
                work_dir: &self.config.work_dir,
                repo_root: &self.config.repo_root,
                plan_id: self.config.plan_id.as_deref().unwrap_or_default(),
            },
            &stages,
            &reports,
            now,
        );
        if let Err(error) = placed {
            tracing::warn!("the unit placement failed: {error:#}");
        }
    }

    /// DP11: the keys as they stand now; one that cannot be read keeps its last value.
    fn read_limits(&mut self) {
        let repo_root = &self.config.repo_root;
        let UnitTickState { limits, warned, .. } = &mut self.units;
        let mut read = |name: &str| read_number(repo_root, name, warned);
        let ceiling = |value: u32| (value > 0).then_some(value as usize);
        if let Some(value) = read("ceilings.claude_workers") {
            limits.ceilings.claude = ceiling(value);
        }
        if let Some(value) = read("ceilings.codex_workers") {
            limits.ceilings.codex = ceiling(value);
        }
        if let Some(value) = read("ceilings.agy_workers") {
            limits.ceilings.agy = ceiling(value);
        }
        if let Some(value) = read("ceilings.max_parallel") {
            limits.stages_at_once = value.max(1) as usize;
        }
        if let Some(value) = read("ceilings.shift_percent") {
            limits.shift_percent = f64::from(value);
        }
    }

    /// The executing daemon-run stages with their session ids, in stage id order.
    fn unit_stages(&mut self) -> Vec<(Stage, String)> {
        let work_dir = &self.config.work_dir;
        let mut stages = Vec::new();
        for (stage_id, session) in &self.active_sessions {
            let found = load_stage(stage_id, work_dir).and_then(|stage| {
                let runs = stage.status == StageStatus::Executing
                    && stage.stage_type == StageType::Standard
                    && stage.session.as_deref() == Some(session.id.as_str());
                let queued = runs && queue::load(work_dir, stage_id)?.is_some();
                Ok(queued.then_some(stage))
            });
            match found {
                Ok(Some(stage)) => stages.push((stage, session.id.clone())),
                Ok(None) => {}
                Err(error) => warn_text(
                    &mut self.units.warned,
                    format!("stage '{stage_id}': its units are passed over: {error:#}"),
                ),
            }
        }
        stages.sort_by(|(left, _), (right, _)| left.id.cmp(&right.id));
        stages
    }
}

/// Splits the passes into the stages that may be placed and every report
/// returned. A stage whose pass failed has an unsettled queue, and one whose
/// holds are unread may hold any unit: neither starts anything on this tick.
fn placeable(
    passes: Vec<((Stage, String), Result<StagePassReport>)>,
) -> (Vec<(Stage, String)>, Vec<StagePassReport>) {
    let (mut stages, mut reports) = (Vec::new(), Vec::new());
    for (listed, report) in passes {
        match report {
            Ok(report) => {
                if !report.holds_unread {
                    stages.push(listed);
                }
                reports.push(report);
            }
            Err(error) => {
                tracing::warn!("stage '{}': its unit pass failed: {error:#}", listed.0.id)
            }
        }
    }
    (stages, reports)
}

fn read_number(repo_root: &Path, name: &str, warned: &mut HashSet<String>) -> Option<u32> {
    match keys::spec(name).and_then(|spec| load_strict(repo_root, spec)) {
        Ok(ConfigValue::Number(value)) => Some(value),
        Ok(other) => {
            warn_text(warned, format!("{name} is no number: {other:?}"));
            None
        }
        Err(error) => {
            let text = format!("{name} cannot be read and keeps its last value: {error:#}");
            warn_text(warned, text);
            None
        }
    }
}

/// Logs `text` the first time it is seen.
fn warn_text(warned: &mut HashSet<String>, text: String) {
    warn_once(warned, text.clone(), &text);
}
