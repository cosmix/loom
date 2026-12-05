//! Admission of a chained start (`--after codex:<unit>`, plan Decision 7).
//!
//! A predecessor must be a unit the same session already admitted in the same
//! stage, so the successor is always newer than every unit it waits for and no
//! cycle can form.

use std::path::Path;

use super::{unreadable, StartRequest};
use crate::native_worker::ids::validate_unit_id;
use crate::native_worker::index;
use crate::native_worker::model::{
    NativeUnitState, Outcome, Ownership, Phase, Predecessor, MAX_PREDECESSORS, MAX_QUEUED_PER_STAGE,
};

/// Check 1 for `after`: the count, each id's shape, no self and no repeat. Runs
/// before anything reads the filesystem, so no id reaches a path unvalidated.
pub(super) fn check_after_shape(payload: &StartRequest) -> Result<(), String> {
    if payload.after.len() > MAX_PREDECESSORS {
        return Err(format!(
            "at most {MAX_PREDECESSORS} --after predecessors may be named"
        ));
    }
    for (index, unit) in payload.after.iter().enumerate() {
        validate_unit_id(unit)
            .map_err(|error| format!("--after id '{unit}' is not a unit id ({error:?})"))?;
        if *unit == payload.unit_id {
            return Err(format!("--after codex:{unit} names the unit being started"));
        }
        if payload.after[..index].contains(unit) {
            return Err(format!("--after codex:{unit} is given twice"));
        }
    }
    Ok(())
}

/// Check 6 for a chained start: every predecessor resolves to the newest
/// invocation of its unit, admitted by `owner_session_id` and not ended
/// otherwise than in success, and the stage's queue has room.
pub(super) fn resolve_predecessors(
    work_dir: &Path,
    stage_id: &str,
    owner_session_id: &str,
    payload: &StartRequest,
) -> Result<Vec<Predecessor>, String> {
    // Newest first; check 4 already refused a stage with an unreadable record.
    let units: Vec<NativeUnitState> = index::stage_units(work_dir, stage_id)
        .into_iter()
        .collect::<Result<_, _>>()
        .map_err(|error| unreadable(stage_id, &error))?;
    let after = payload
        .after
        .iter()
        .map(|unit| resolve_one(&units, stage_id, owner_session_id, unit))
        .collect::<Result<Vec<_>, _>>()?;
    check_queue_capacity(&units, stage_id)?;
    Ok(after)
}

fn resolve_one(
    units: &[NativeUnitState],
    stage_id: &str,
    owner_session_id: &str,
    unit: &str,
) -> Result<Predecessor, String> {
    let Some(state) = units.iter().find(|state| state.manifest.unit_id == unit) else {
        return Err(format!(
            "--after codex:{unit} names a unit never admitted in stage '{stage_id}'"
        ));
    };
    let manifest = &state.manifest;
    if manifest.owner_session_id != owner_session_id {
        return Err(format!(
            "--after codex:{unit} was admitted by another session"
        ));
    }
    let failed = state
        .outcome
        .is_some_and(|outcome| outcome != Outcome::Succeeded);
    if state.phase == Phase::Terminal && (failed || state.ownership == Ownership::Unverified) {
        let outcome = state.outcome.map_or("unknown", Outcome::label);
        return Err(format!(
            "--after codex:{unit} ({}) already ended {outcome}; a unit queued after it could never start",
            manifest.invocation_id
        ));
    }
    Ok(Predecessor {
        unit_id: unit.to_string(),
        invocation_id: manifest.invocation_id.clone(),
    })
}

fn check_queue_capacity(units: &[NativeUnitState], stage_id: &str) -> Result<(), String> {
    let queued = units
        .iter()
        .filter(|state| state.phase == Phase::Queued)
        .count();
    if queued >= MAX_QUEUED_PER_STAGE {
        return Err(format!(
            "stage '{stage_id}' already has {MAX_QUEUED_PER_STAGE} queued native Codex workers; wait for one to start or cancel one"
        ));
    }
    Ok(())
}

/// `codex:a, codex:b` for the unit ids `after`.
pub fn unit_list<'a>(after: impl IntoIterator<Item = &'a str>) -> String {
    after
        .into_iter()
        .map(|unit| format!("codex:{unit}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The refusal of a message to a unit that is still queued.
pub(super) fn queued_message_refusal(state: &NativeUnitState) -> String {
    let after = unit_list(state.after.iter().map(|p| p.unit_id.as_str()));
    format!(
        "codex:{} ({}) is queued after {after}; message it once it starts",
        state.manifest.unit_id, state.manifest.invocation_id
    )
}

/// Whether `payload` names the same predecessor units as `state`, in any order.
pub(super) fn same_after(state: &NativeUnitState, payload: &StartRequest) -> bool {
    let mut held: Vec<&str> = state.after.iter().map(|p| p.unit_id.as_str()).collect();
    let mut asked: Vec<&str> = payload.after.iter().map(String::as_str).collect();
    held.sort_unstable();
    asked.sort_unstable();
    held == asked
}
