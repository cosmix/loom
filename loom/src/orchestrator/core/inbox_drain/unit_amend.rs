//! Relayed amendments of unit claims.
//!
//! Every string of a request comes from the session, so all of it is validated
//! before the first write: a refused amend leaves the record as it was. The
//! caller, `apply_worker_control`, holds the stage's admission lock.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::models::stage::{Stage, UnitSpec};
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::core::unit_claims_check::{
    read_claim_texts, read_plan_context, CheckFns, CHECK_TIMEOUT,
};
use crate::orchestrator::tick::Phase;
use crate::plan::claims::{GitTree, TreeView};
use crate::plan::regenerated::read_snapshot;
use crate::unit_claims::{self, AmendedClaims, ClaimState, UnitClaim, UnitClaims};
use crate::utils::text::single_line;
use crate::verify::contracts::site::stage_site;

mod ownership;
mod recheck;

use ownership::{check_owns_collide, check_owns_inside, check_owns_regenerated, normalize_entry};
use recheck::bounded_check;

const MAX_ENTRIES: usize = 64;
const MAX_ENTRY_BYTES: usize = 512;
const MAX_NOTE_BYTES: usize = 1024;

/// The claims one amend names. An empty list keeps the current value; a list
/// holding one empty entry clears it.
pub(crate) struct AmendRequest<'a> {
    pub unit_id: &'a str,
    pub owns: &'a [String],
    pub creates: &'a [String],
    pub changes: &'a [String],
}

/// Apply an amend against the stage worktree; the `Ok` text is the settle note.
pub(crate) fn apply_amend(
    work_dir: &Path,
    stage: &Stage,
    request: AmendRequest<'_>,
) -> Result<String, String> {
    let worktree = amend_worktree(work_dir, stage)?;
    let tree = GitTree::at_head(&worktree).map_err(|error| {
        format!(
            "cannot read the tree of stage '{}': {}",
            clean(&stage.id),
            clean_error(&error)
        )
    })?;
    apply_amend_with(work_dir, stage, request, &tree, &worktree, CheckFns::REAL)
}

/// [`apply_amend`] over a given tree and claim functions.
pub(crate) fn apply_amend_with(
    work_dir: &Path,
    stage: &Stage,
    request: AmendRequest<'_>,
    tree: &dyn TreeView,
    worktree: &Path,
    check: CheckFns,
) -> Result<String, String> {
    let mut record = load_record(work_dir, stage)?;
    let unit = find_unit(stage, request.unit_id)?;
    let cleaned = clean_request(&request)?;
    let current = unit_claims::effective_units(work_dir, stage)
        .map_err(|error| unreadable_record(stage, &error))?;
    check_owns_inside(stage, &current, unit, &cleaned.owns)?;
    check_owns_collide(&current, unit, &cleaned.owns)?;
    let recheck_error =
        |error: anyhow::Error| format!("cannot check the claims again: {}", clean_error(&error));
    let regenerated = read_snapshot(work_dir).map_err(recheck_error)?;
    check_owns_regenerated(stage, &current, unit, &cleaned.owns, &regenerated)?;
    let (units, amended) = amended_units(current, &request, cleaned);

    let run = || -> anyhow::Result<UnitClaims> {
        let plan = read_plan_context(work_dir)?;
        let texts = read_claim_texts(work_dir, worktree, &units)?;
        let budget = CHECK_TIMEOUT;
        Ok(bounded_check(
            tree, &plan, stage, &units, &texts, check, budget,
        ))
    };
    let op = BusyOp::UnitClaims;
    let fresh =
        busy::while_busy(work_dir, Phase::Sync, op, &stage.id, run).map_err(recheck_error)?;

    let (state, failures, others) = merge_fresh(&mut record, unit, amended, fresh)?;
    unit_claims::fit(&mut record);
    unit_claims::save(work_dir, &record).map_err(|error| {
        format!(
            "cannot record the amended claims of unit '{}': {}",
            clean(&unit.id),
            clean_error(&error)
        )
    })?;
    Ok(settle_note(&unit.id, state, &failures, &others))
}

fn amend_worktree(work_dir: &Path, stage: &Stage) -> Result<PathBuf, String> {
    stage_site(work_dir, stage)
        .map(|(worktree, _)| worktree)
        .map_err(|error| {
            format!(
                "cannot find the worktree of stage '{}': {}",
                clean(&stage.id),
                clean_error(&error)
            )
        })
}

fn load_record(work_dir: &Path, stage: &Stage) -> Result<UnitClaims, String> {
    unit_claims::load(work_dir, &stage.id)
        .map_err(|error| unreadable_record(stage, &error))?
        .ok_or_else(|| {
            format!(
                "stage '{}' has no unit claims record; the claim check has not run",
                clean(&stage.id)
            )
        })
}

fn unreadable_record(stage: &Stage, error: &anyhow::Error) -> String {
    format!(
        "cannot read the unit claims of stage '{}': {}",
        clean(&stage.id),
        clean_error(error)
    )
}

fn find_unit<'a>(stage: &'a Stage, unit_id: &str) -> Result<&'a UnitSpec, String> {
    let mut units = stage.unit_record.units.iter();
    units.find(|unit| unit.id == unit_id).ok_or_else(|| {
        format!(
            "unit '{}' is not a unit of stage '{}'",
            clean(unit_id),
            clean(&stage.id)
        )
    })
}

/// The request's lists, bounded and stripped, with `owns` in normal form.
fn clean_request(request: &AmendRequest<'_>) -> Result<AmendedClaims, String> {
    let owns = clean_list("owns", request.owns)?;
    let creates = clean_list("creates", request.creates)?;
    let changes = clean_list("changes", request.changes)?;
    if request.owns.is_empty() && request.creates.is_empty() && request.changes.is_empty() {
        return Err("amend names no claim: pass --owns, --creates or --changes".to_string());
    }
    // A refused form is kept as written: `check_owns_inside` names it.
    let owns = owns
        .into_iter()
        .map(|entry| normalize_entry(&entry).unwrap_or(entry));
    Ok(AmendedClaims {
        owns: deduplicated(owns),
        creates,
        changes,
    })
}

/// `values` stripped of control characters, each once, in order. A single
/// empty entry gives the empty list, which clears the claim.
fn clean_list(label: &str, values: &[String]) -> Result<Vec<String>, String> {
    if values.len() > MAX_ENTRIES {
        return Err(format!("--{label} holds more than {MAX_ENTRIES} entries"));
    }
    let entries: Vec<String> = values.iter().map(|value| single_line(value)).collect();
    if entries.len() == 1 && entries[0].is_empty() {
        return Ok(Vec::new());
    }
    if entries.iter().any(String::is_empty) {
        return Err(format!("--{label} holds an empty entry"));
    }
    if entries.iter().any(|entry| entry.len() > MAX_ENTRY_BYTES) {
        return Err(format!(
            "--{label} entry is longer than {MAX_ENTRY_BYTES} bytes"
        ));
    }
    Ok(deduplicated(entries.into_iter()))
}

fn deduplicated(entries: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = BTreeSet::new();
    entries.filter(|entry| seen.insert(entry.clone())).collect()
}

/// The effective units with the request applied, and the claims its unit then
/// holds. A list the request leaves out keeps its current value.
fn amended_units(
    mut units: Vec<UnitSpec>,
    request: &AmendRequest<'_>,
    cleaned: AmendedClaims,
) -> (Vec<UnitSpec>, AmendedClaims) {
    let mut amended = cleaned;
    for unit in units.iter_mut().filter(|unit| unit.id == request.unit_id) {
        for (named, current, new) in [
            (request.owns, &mut unit.owns, &mut amended.owns),
            (request.creates, &mut unit.creates, &mut amended.creates),
            (request.changes, &mut unit.changes, &mut amended.changes),
        ] {
            if named.is_empty() {
                new.clone_from(current);
            } else {
                current.clone_from(new);
            }
        }
    }
    (units, amended)
}

/// Put the fresh result of `unit` into the record and, because an amend moves
/// ownership, the state and failures of every other unit too. An unchecked
/// result says nothing about the others. Returns the unit's state and failures
/// and one phrase for each other unit whose state changed.
fn merge_fresh(
    record: &mut UnitClaims,
    unit: &UnitSpec,
    amended: AmendedClaims,
    mut fresh: UnitClaims,
) -> Result<(ClaimState, Vec<String>, Vec<String>), String> {
    let entry = fresh.units.remove(&unit.id).ok_or_else(|| {
        format!(
            "cannot check the claims again: no result for unit '{}'",
            clean(&unit.id)
        )
    })?;
    let brief = match record.units.get(&unit.id) {
        Some(stored) => stored.brief.clone(),
        None => unit.brief.clone(),
    };
    let claim = UnitClaim {
        state: entry.state,
        failures: entry.failures.clone(),
        amended: Some(amended),
        brief,
    };
    record.units.insert(unit.id.clone(), claim);

    let mut changed = Vec::new();
    if entry.state != ClaimState::Unchecked {
        // The notes are findings of the same check, so they go stale with it.
        record.notes = fresh.notes;
        for (id, other) in fresh.units {
            let Some(stored) = record.units.get_mut(&id) else {
                continue;
            };
            if stored.state != other.state {
                changed.extend(change_phrase(&id, other.state, &other.failures));
            }
            stored.state = other.state;
            stored.failures = other.failures;
        }
    }
    Ok((entry.state, entry.failures, changed))
}

fn change_phrase(id: &str, state: ClaimState, failures: &[String]) -> Option<String> {
    let id = clean(id);
    match state {
        ClaimState::Held => {
            let first = failures.first().map(|text| clean(text)).unwrap_or_default();
            Some(format!("; now held: {id}: {first}"))
        }
        ClaimState::Resolved => Some(format!("; also released: {id}")),
        ClaimState::Unchecked => None,
    }
}

fn settle_note(id: &str, state: ClaimState, failures: &[String], others: &[String]) -> String {
    let id = clean(id);
    let failures: Vec<String> = failures.iter().map(|text| clean(text)).collect();
    let failures = failures.join("; ");
    let mut note = match state {
        ClaimState::Resolved => format!("unit {id} released"),
        ClaimState::Held => format!("unit {id} still held: {failures}"),
        ClaimState::Unchecked => format!("unit {id} unchecked: {failures}"),
    };
    note.push_str(&others.concat());
    note.truncate(note.floor_char_boundary(MAX_NOTE_BYTES));
    note
}

fn clean_error(error: &anyhow::Error) -> String {
    clean(&format!("{error:#}"))
}

/// `text` safe to print: one line, no control characters, bounded.
fn clean(text: &str) -> String {
    let mut line = single_line(text);
    line.truncate(line.floor_char_boundary(MAX_ENTRY_BYTES));
    line
}

#[cfg(test)]
#[path = "unit_amend_tests.rs"]
mod tests;
