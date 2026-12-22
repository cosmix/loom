//! Warnings binding a unit's lane to its facts (decision V2).

use super::super::types::{Lane, RiskClass, StageDefinition};
use super::v2_units::strip;

/// Emit structural warnings for units whose assigned lane does not match their
/// declared facts or rationale. Runs on plans of any version that carry units.
pub(crate) fn lane_fact_warnings(stages: &[StageDefinition]) -> Vec<String> {
    let mut warnings = Vec::new();
    for stage in stages {
        let stage_id = strip(&stage.id);
        for unit in &stage.units {
            let unit_id = strip(&unit.id);
            let lane = strip(unit.lane.as_str());
            let above_floor_non_astra = !unit.lane.is_floor() && unit.lane != Lane::CodexAstra;

            if above_floor_non_astra && unit.why.trim().is_empty() {
                warnings.push(format!(
                    "Stage '{stage_id}': unit '{unit_id}' runs on lane '{lane}', above the floor \
                     lanes, and its why is blank; state the open decision, the cross-module \
                     invariant, or the concurrency or security risk that moved it up"
                ));
            }
            if above_floor_non_astra && unit.facts.settled && unit.facts.risk == RiskClass::None {
                warnings.push(format!(
                    "Stage '{stage_id}': unit '{unit_id}' runs on lane '{lane}' but its facts say \
                     settled with risk none; move it to a floor lane or state the open decision \
                     or risk in its facts"
                ));
            }
            if unit.lane == Lane::CodexLuna && !unit.facts.mechanical {
                warnings.push(format!(
                    "Stage '{stage_id}': unit '{unit_id}' runs on lane 'codex luna' but its facts \
                     do not say mechanical: true; luna takes mechanical work only"
                ));
            }
            if unit.lane == Lane::CodexAstra && unit.why.trim().is_empty() {
                warnings.push(format!(
                    "Stage '{stage_id}': unit '{unit_id}' runs on lane 'codex astra' and its why \
                     is blank; state the algorithmically hard part"
                ));
            }
        }
    }
    warnings
}
