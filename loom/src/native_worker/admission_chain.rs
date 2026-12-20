//! Admission of a chained start (`--after codex:<unit>` or `--after agy:<unit>`, plan Decision 7).
//!
//! A predecessor must be a unit the same session already admitted in the same
//! stage, so the successor is always newer than every unit it waits for and no
//! cycle can form.

use std::path::Path;

use super::{unreadable, StartRequest};
use crate::native_worker::ids::validate_unit_id;
use crate::native_worker::index;
use crate::native_worker::model::{
    NativeUnitState, Outcome, Ownership, Phase, Predecessor, Provider, MAX_PREDECESSORS,
    MAX_QUEUED_PER_STAGE,
};

/// Check 1 for `after`: the count, each selector's shape, no self and no repeat. Runs
/// before anything reads the filesystem, so no id reaches a path unvalidated.
pub(super) fn check_after_shape(payload: &StartRequest) -> Result<(), String> {
    if payload.after.len() > MAX_PREDECESSORS {
        return Err(format!(
            "at most {MAX_PREDECESSORS} --after predecessors may be named"
        ));
    }
    for (index, selector) in payload.after.iter().enumerate() {
        let Some((_, unit)) = Provider::parse_selector(selector) else {
            return Err(format!(
                "--after must be codex:<unit-id> or agy:<unit-id>, got '{selector}'"
            ));
        };
        validate_unit_id(unit)
            .map_err(|error| format!("--after id '{unit}' is not a unit id ({error:?})"))?;
        if unit == payload.unit_id {
            return Err(format!("--after {selector} names the unit being started"));
        }
        if payload.after[..index].iter().any(|earlier| {
            Provider::parse_selector(earlier).is_some_and(|(_, other)| other == unit)
        }) {
            return Err(format!("--after {selector} is given twice"));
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
        .map(|selector| resolve_one(&units, stage_id, owner_session_id, selector))
        .collect::<Result<Vec<_>, _>>()?;
    check_queue_capacity(&units, stage_id)?;
    Ok(after)
}

fn resolve_one(
    units: &[NativeUnitState],
    stage_id: &str,
    owner_session_id: &str,
    selector: &str,
) -> Result<Predecessor, String> {
    // `check_after_shape` already refused a selector that does not parse.
    let (provider, unit) = Provider::parse_selector(selector).ok_or_else(|| {
        format!("--after must be codex:<unit-id> or agy:<unit-id>, got '{selector}'")
    })?;
    let Some(state) = units.iter().find(|state| state.manifest.unit_id == unit) else {
        return Err(format!(
            "--after {selector} names a unit never admitted in stage '{stage_id}'"
        ));
    };
    let manifest = &state.manifest;
    if manifest.provider != provider {
        return Err(format!(
            "--after {selector} does not match the unit's provider; use {}",
            manifest.provider.selector(unit)
        ));
    }
    if manifest.owner_session_id != owner_session_id {
        return Err(format!(
            "--after {selector} was admitted by another session"
        ));
    }
    let failed = state
        .outcome
        .is_some_and(|outcome| outcome != Outcome::Succeeded);
    if state.phase == Phase::Terminal && (failed || state.ownership == Ownership::Unverified) {
        let outcome = state.outcome.map_or("unknown", Outcome::label);
        return Err(format!(
            "--after {selector} ({}) already ended {outcome}; a unit queued after it could never start",
            manifest.invocation_id
        ));
    }
    Ok(Predecessor {
        unit_id: unit.to_string(),
        invocation_id: manifest.invocation_id.clone(),
        provider: manifest.provider,
    })
}

fn check_queue_capacity(units: &[NativeUnitState], stage_id: &str) -> Result<(), String> {
    let queued = units
        .iter()
        .filter(|state| state.phase == Phase::Queued)
        .count();
    if queued >= MAX_QUEUED_PER_STAGE {
        return Err(format!(
            "stage '{stage_id}' already has {MAX_QUEUED_PER_STAGE} queued native workers; wait for one to start or cancel one"
        ));
    }
    Ok(())
}

/// `codex:a, agy:b` for the selectors `after`.
pub fn unit_list<'a>(after: impl IntoIterator<Item = &'a str>) -> String {
    after.into_iter().collect::<Vec<_>>().join(", ")
}

/// The refusal of a message to a unit that is still queued.
pub(super) fn queued_message_refusal(state: &NativeUnitState) -> String {
    let selectors: Vec<String> = state
        .after
        .iter()
        .map(|p| p.provider.selector(&p.unit_id))
        .collect();
    let after = unit_list(selectors.iter().map(String::as_str));
    format!(
        "{} ({}) is queued after {after}; message it once it starts",
        state.manifest.provider.selector(&state.manifest.unit_id),
        state.manifest.invocation_id
    )
}

/// Whether `payload` names the same predecessor selectors as `state`, in any order.
pub(super) fn same_after(state: &NativeUnitState, payload: &StartRequest) -> bool {
    let mut held: Vec<String> = state
        .after
        .iter()
        .map(|p| p.provider.selector(&p.unit_id))
        .collect();
    let mut asked = payload.after.clone();
    held.sort_unstable();
    asked.sort_unstable();
    held == asked
}
