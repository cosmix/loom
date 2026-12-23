//! The daemon's unit scheduler (common.md DP1 to DP12): one pass per tick
//! over every daemon-run stage, then one placement over all of them.
#![allow(dead_code, unused_imports)] // Nothing calls the scheduler yet: replaced by stage dispatch.

mod check_jobs;
#[cfg(test)]
mod fake_ports;
mod fill;
mod place_pass;
mod ports;
mod stage_pass;
mod stages;
#[cfg(test)]
mod tick_contract_tests;

use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Utc};

use super::{Orchestrator, OrchestratorConfig};
use crate::units::admission::Ceilings;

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
    /// (stage id, unit id) to why the entry waits for room, from the last
    /// placement that answered Wait and from the retry hold (DP8, AD1). The next
    /// tick reads which providers had an entry waiting from here. After a restart
    /// a wait with no entry here is recorded with the reason the admitting view shows.
    pub(super) wait_reasons: HashMap<(String, String), crate::units::waits::WaitReason>,
    /// Native providers some stage of the current snapshot licenses; set by
    /// `start_ready_stages`, read by the scheduling report's subagent lines.
    pub(super) native_providers: Vec<crate::native_worker::model::Provider>,
    /// Keys of warnings already logged, so a repeating one logs once.
    pub(super) warned: HashSet<String>,
}

impl Orchestrator {
    /// One scheduler pass.
    /// Inert: does nothing until replaced by stage dispatch.
    pub(super) fn tick_units(&mut self) {
        let _ = &self.units;
    }
}
