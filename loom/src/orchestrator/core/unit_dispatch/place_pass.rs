//! The part of a tick that runs over every stage at once (common.md DP2): the
//! admission state from the tick's signals and ends (AD1), then one placement
//! over the ready entries of all stages (AD4).

mod order;
mod record;
mod start;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use anyhow::{Context, Result};
use chrono::{DateTime, Utc};

use super::ports::UnitPorts;
use super::stage_pass::StagePassReport;
use super::{warn_text, UnitTickState};
use crate::fs::stage_store::load_stage;
use crate::models::stage::{Implementer, Stage, StageStatus};
use crate::native_worker::model::{NativeUnitState, Ownership, Phase};
use crate::units::admission::{self, AdmissionState, Ceilings, ProviderTick, TickFacts};
use crate::units::decide::ready::retry_not_before;
use crate::units::place::{self, PlaceView, Placement};
use crate::units::queue::{self, QueueEntry, UnitQueue, Worker};
use crate::units::waits::WaitReason;

use order::{bound_on, past_refused_shift, ready_entries, waited_on, waiting_entry, Candidate};
use record::Decision;

/// (stage id, unit id) to why the entry waits for room, and on whose bound.
type WaitReasons = HashMap<(String, String), (WaitReason, Implementer)>;
/// (stage id, unit id) to the native providers a shifted start was refused on.
type RefusedShifts = HashMap<(String, String), Vec<Implementer>>;
type Queues = BTreeMap<String, UnitQueue>;

/// Where one placement runs.
#[derive(Clone, Copy)]
pub(super) struct PlaceSite<'a> {
    /// The work directory holding the queues and the admission state.
    pub(super) work_dir: &'a Path,
    /// The repository the stages' worktrees belong to.
    pub(super) repo_root: &'a Path,
    /// The id of the running plan, empty without one.
    pub(super) plan_id: &'a str,
}

/// What one placement reads and never changes.
struct Tick<'a> {
    ports: &'a dyn UnitPorts,
    work_dir: &'a Path,
    repo_root: &'a Path,
    plan_id: &'a str,
    shift_percent: f64,
    /// The wait reasons the previous tick left.
    previous: &'a WaitReasons,
    facts: &'a TickFacts,
    admission: &'a AdmissionState,
    now: DateTime<Utc>,
}

/// The admission state from the tick's signals and ends (AD1), then one placement
/// over the ready entries of every listed stage (AD4). `stages` pairs each stage whose pass
/// succeeded with its holds read with its session id; `reports` are the reports of every pass that
/// returned one.
pub(super) fn place_pass(
    ports: &dyn UnitPorts,
    state: &mut UnitTickState,
    site: PlaceSite<'_>,
    stages: &[(Stage, String)],
    reports: &[StagePassReport],
    now: DateTime<Utc>,
) -> Result<()> {
    let PlaceSite {
        work_dir,
        repo_root,
        plan_id,
    } = site;
    let UnitTickState {
        limits,
        claude_offsets,
        wait_reasons,
        refused_shifts,
        warned,
        ..
    } = state;
    let previous = std::mem::take(wait_reasons);
    let loaded = load_admission(work_dir, warned);
    let queues = load_queues(work_dir, warned);
    // Forgotten once the unit no longer waits, and with its stage's queue.
    refused_shifts.retain(|key, _| waiting_entry(&queues, key).is_some());
    let mut facts = tick_facts(limits.ceilings, reports, &queues, &previous, now);
    count_slots(ports, work_dir, &queues, &mut facts, warned);

    let fresh = || ports.fresh_admission(&limits.ceilings);
    let standing = ports.apply_ceilings(&loaded.clone().unwrap_or_else(fresh), &limits.ceilings);
    let admission = ports.apply_tick(&standing, &facts);
    let tick = Tick {
        ports,
        work_dir,
        repo_root,
        plan_id,
        shift_percent: limits.shift_percent,
        previous: &previous,
        facts: &facts,
        admission: &admission,
        now,
    };
    tick.carry_out(stages, &queues, refused_shifts, wait_reasons, warned);
    save_admission(work_dir, loaded.as_ref(), &admission, claude_offsets)
}

/// Writes a state that changed. Unsaved, the tick's signals are lost unless their
/// transcript rows are read again.
fn save_admission(
    work_dir: &Path,
    loaded: Option<&AdmissionState>,
    admission: &AdmissionState,
    claude_offsets: &mut HashMap<(String, String), u64>,
) -> Result<()> {
    if loaded == Some(admission) {
        return Ok(());
    }
    admission::save(work_dir, admission)
        .inspect_err(|_| claude_offsets.clear())
        .context("saving the admission state")
}

/// None when there is no state yet, or none that can be read: a fresh one takes its place.
fn load_admission(work_dir: &Path, warned: &mut HashSet<String>) -> Option<AdmissionState> {
    admission::load(work_dir).unwrap_or_else(|error| {
        let text = format!("the admission state cannot be read and starts fresh: {error:#}");
        warn_text(warned, text);
        None
    })
}

/// The queue of every stage under the work directory; one that cannot be read is left out.
fn load_queues(work_dir: &Path, warned: &mut HashSet<String>) -> Queues {
    let mut queues = Queues::new();
    for stage_id in queue::stages(work_dir) {
        match queue::load(work_dir, &stage_id) {
            Ok(Some(queue)) => {
                queues.insert(stage_id, queue);
            }
            Ok(None) => {}
            Err(error) => warn_text(
                warned,
                format!("stage '{stage_id}': its units are not counted: {error:#}"),
            ),
        }
    }
    queues
}

/// The tick's facts, with each provider's count holding only the entries whose
/// worker returned on this tick: `count_slots` adds the entries still out.
fn tick_facts(
    ceilings: Ceilings,
    reports: &[StagePassReport],
    queues: &Queues,
    previous: &WaitReasons,
    now: DateTime<Utc>,
) -> TickFacts {
    let signals = reports.iter().flat_map(|report| &report.signals);
    let mut facts = TickFacts {
        now,
        ceilings,
        throttles: signals.cloned().collect(),
        claude: ProviderTick::default(),
        codex: ProviderTick::default(),
        agy: ProviderTick::default(),
    };
    for (provider, started_at) in reports.iter().flat_map(|report| &report.ended) {
        let provider = facts.of_mut(*provider);
        provider.count += 1;
        provider.ended_starts.push(*started_at);
    }
    for bound in waited_on(queues, previous) {
        facts.of_mut(bound).waiting_for_room = true;
    }
    facts
}

/// AD2: adds every entry that holds a slot, and the live children of its native worker.
fn count_slots(
    ports: &dyn UnitPorts,
    work_dir: &Path,
    queues: &Queues,
    facts: &mut TickFacts,
    warned: &mut HashSet<String>,
) {
    for (stage_id, queue) in queues {
        let settled = has_session(work_dir, stage_id);
        for entry in queue.units.iter().filter(|entry| entry.holds_slot()) {
            let native = native_state(ports, work_dir, stage_id, entry, warned);
            // Nobody settles the entries of any other stage: its Claude workers
            // went with their session, and only a native process can still be out.
            let out = native.as_ref().is_some_and(|state| {
                state.phase != Phase::Terminal || state.ownership != Ownership::Released
            });
            if settled || out {
                let children = native.map_or(0, |state| {
                    state.children.iter().filter(|child| child.live).count()
                });
                facts.of_mut(entry.lane.provider()).count += 1 + children;
            }
        }
    }
}

/// Whether the stage is in a state whose entries the tick settles, now or once it executes again.
fn has_session(work_dir: &Path, stage_id: &str) -> bool {
    load_stage(stage_id, work_dir).is_ok_and(|stage| {
        matches!(
            stage.status,
            StageStatus::Executing | StageStatus::WaitingForInput | StageStatus::NeedsHandoff
        )
    })
}

fn native_state(
    ports: &dyn UnitPorts,
    work_dir: &Path,
    stage_id: &str,
    entry: &QueueEntry,
    warned: &mut HashSet<String>,
) -> Option<NativeUnitState> {
    let Some(Worker::Native { invocation_id }) = &entry.worker else {
        return None;
    };
    match ports.native_unit(work_dir, stage_id, invocation_id) {
        Ok(found) => found.map(|(state, _)| state),
        Err(error) => {
            let text = format!(
                "stage '{stage_id}': the record of native worker {invocation_id} cannot be read: {error:#}"
            );
            warn_text(warned, text);
            None
        }
    }
}

impl Tick<'_> {
    /// Finishes the starts earlier ticks left, then places the ready entries.
    fn carry_out(
        &self,
        stages: &[(Stage, String)],
        queues: &Queues,
        refused_shifts: &mut RefusedShifts,
        wait_reasons: &mut WaitReasons,
        warned: &mut HashSet<String>,
    ) {
        for (stage, session_id) in stages {
            if let Some(queue) = queues.get(&stage.id) {
                self.finish_starts(&stage.id, session_id, queue, refused_shifts, warned);
            }
        }
        let decisions = self.decide(stages, queues, refused_shifts, wait_reasons, warned);
        for ((stage, session_id), decisions) in stages.iter().zip(decisions) {
            self.apply(&stage.id, session_id, decisions, refused_shifts, warned);
        }
    }

    /// What becomes of each ready entry, per listed stage; writes nothing. Only
    /// an entry whose record changes has a decision.
    fn decide(
        &self,
        stages: &[(Stage, String)],
        queues: &Queues,
        refused_shifts: &RefusedShifts,
        wait_reasons: &mut WaitReasons,
        warned: &mut HashSet<String>,
    ) -> Vec<Vec<(String, Decision)>> {
        let mut decisions: Vec<Vec<(String, Decision)>> = Vec::new();
        decisions.resize_with(stages.len(), Vec::new);
        let key = |found: &Candidate| (stages[found.stage].0.id.clone(), found.entry.id.clone());
        let mut wait = |found: &Candidate, why, decisions: &mut Vec<Vec<_>>| {
            wait_reasons.insert(key(found), why);
            if found.entry.ready_since.is_none() {
                decisions[found.stage].push((found.entry.id.clone(), Decision::Wait));
            }
        };
        // Read only when some entry is past its retry hold.
        let mut view = None;
        for found in &ready_entries(stages, queues) {
            let own = found.entry.lane.provider();
            if retry_not_before(found.entry).is_some_and(|at| at > self.now) {
                wait(found, (WaitReason::WorkingLimit, own), &mut decisions);
                continue;
            }
            let view = view.get_or_insert_with(|| self.view());
            let (stage, _) = &stages[found.stage];
            let ask = |view: &PlaceView| self.ports.place(found.entry, &stage.implementers, view);
            let refused = refused_shifts.get(&key(found));
            let refused = refused.map_or(&[][..], Vec::as_slice);
            match past_refused_shift(refused, view, ask) {
                Placement::Admit { lane, shift } => {
                    view.of_mut(lane.provider()).count += 1;
                    let admit = Decision::Admit { lane, shift };
                    decisions[found.stage].push((found.entry.id.clone(), admit));
                }
                Placement::Wait(Some(reason)) => {
                    wait(found, (reason, bound_on(view, own)), &mut decisions)
                }
                Placement::Wait(None) => warn_text(
                    warned,
                    format!(
                        "stage '{}': no lane can start unit '{}' now",
                        stage.id, found.entry.id
                    ),
                ),
            }
        }
        decisions
    }

    fn view(&self) -> PlaceView {
        let snapshot = self.ports.quota(self.work_dir);
        let (codex, agy) = self.ports.lanes_available();
        let provider = |provider: Implementer, lane_available: bool| {
            let facts = self.facts.of(provider);
            self.ports.provider_view(
                place::reading_of(&snapshot, provider),
                self.now.timestamp(),
                self.shift_percent,
                lane_available,
                // The slots held now: a worker that returned on this tick has left its own.
                facts.count - facts.ended_starts.len(),
                self.admission.of(provider),
            )
        };
        PlaceView {
            claude: provider(Implementer::Claude, true),
            codex: provider(Implementer::Codex, codex),
            agy: provider(Implementer::Agy, agy),
        }
    }
}

#[cfg(test)]
#[path = "place_pass_tests.rs"]
mod tests;
