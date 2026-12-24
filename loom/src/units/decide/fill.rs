use crate::models::stage::units::{Lane, RiskClass, UnitSpec};
use crate::units::efforts::LaneEfforts;
use crate::units::lane::{self, Starts};
use crate::units::queue::{QueueEntry, UnitKind, UnitState};
pub const LEAD_AGENT: &str = "loom-lead-engineer";
pub const EXCEPTION_AGENT: &str = "loom-senior-software-engineer";
pub const EXCEPTION_EFFORT: &str = "high";
/// DP1: one waiting entry per unit, in plan order.
pub fn fill_entries(units: &[UnitSpec], efforts: &LaneEfforts) -> Vec<QueueEntry> {
    units.iter().map(|unit| entry_for(unit, efforts)).collect()
}
/// DP1: creates and changes name symbols, not ownership paths.
pub fn entry_for(unit: &UnitSpec, efforts: &LaneEfforts) -> QueueEntry {
    let open_design = unit.facts.risk == RiskClass::OpenDesign;
    let mut entry = QueueEntry {
        id: unit.id.clone(),
        kind: if open_design {
            UnitKind::Lead
        } else {
            UnitKind::Implement
        },
        lane: unit.lane,
        agent_type: None,
        model: None,
        effort: None,
        brief: unit.brief.clone(),
        plan_brief: unit.brief.clone(),
        after: unit.after.clone(),
        owns: unit.owns.clone(),
        check: unit.check.clone(),
        scope: None,
        mechanical: unit.facts.mechanical,
        open_design,
        attempt: 1,
        same_rung_requeues: 0,
        state: UnitState::Waiting,
        held: false,
        ready_since: None,
        refused: None,
        started_at: None,
        worker: None,
        verdict: None,
        attempts: Vec::new(),
    };
    if open_design {
        entry.lane = Lane::Opus;
        entry.agent_type = Some(LEAD_AGENT.into());
        entry.model = Some("opus".into());
        entry.effort = Some(efforts.lane(Lane::Opus, false).into());
    } else {
        let lane = if unit.lane == Lane::CodexLuna && !unit.facts.mechanical {
            Lane::CodexTerra
        } else {
            unit.lane
        };
        set_lane(&mut entry, lane, efforts);
    }
    apply_plan_effort(&mut entry, unit);
    entry
}
/// The plan's effort belongs to the lane the plan named.
fn apply_plan_effort(entry: &mut QueueEntry, unit: &UnitSpec) {
    if let Some(effort) = unit.effort.as_ref().filter(|_| entry.lane == unit.lane) {
        entry.effort = Some(effort.clone());
    }
}
/// DP1: map ownership from the working directory to the repository root.
pub fn rooted(mut units: Vec<UnitSpec>, working_dir: Option<&str>) -> Vec<UnitSpec> {
    for unit in &mut units {
        for path in &mut unit.owns {
            *path = crate::plan::regenerated::from_root(working_dir.unwrap_or("."), path);
        }
    }
    units
}
/// DP1 and SK2: set a writer's lane and launch properties.
pub fn set_lane(entry: &mut QueueEntry, lane: Lane, efforts: &LaneEfforts) {
    entry.lane = lane;
    match lane::spec(lane).starts {
        Starts::Agent { agent_type, model } => {
            entry.agent_type = Some(agent_type.into());
            entry.model = Some(model.into());
        }
        Starts::Model { id } => {
            entry.agent_type = None;
            entry.model = Some(id.into());
        }
    }
    entry.effort = Some(efforts.lane(lane, entry.mechanical).into());
}
#[cfg(test)]
#[path = "fill_tests.rs"]
mod tests;
