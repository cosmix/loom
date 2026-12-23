use crate::models::stage::units::UnitSpec;
use crate::units::queue::QueueEntry;

/// DP9's two exception agents and the reviewer.
pub const LEAD_AGENT: &str = "loom-lead-engineer";
pub const EXCEPTION_AGENT: &str = "loom-senior-software-engineer";
pub const EXCEPTION_EFFORT: &str = "high";

/// DP1: one waiting entry per unit, in plan order.
pub fn fill_entries(_units: &[UnitSpec]) -> Vec<QueueEntry> {
    todo!("replaced by stage dispatch")
}

/// The entry of one unit, whose `owns` are already from the repository root.
pub fn entry_for(_unit: &UnitSpec) -> QueueEntry {
    todo!("replaced by stage dispatch")
}

/// `units` with every `owns` entry mapped from the stage's working directory
/// ("." when None) to the repository root (`plan::regenerated::from_root`), as
/// the claim check maps them. A glob stays a glob.
pub fn rooted(_units: Vec<UnitSpec>, _working_dir: Option<&str>) -> Vec<UnitSpec> {
    todo!("replaced by stage dispatch")
}

/// Sets `lane`, `agent_type`, `model`, `effort` of a writer entry from `lane` (SK2).
pub fn set_lane(_entry: &mut QueueEntry, _lane: crate::models::stage::units::Lane) {
    todo!("replaced by stage dispatch")
}
