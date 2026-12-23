//! Daemon-side admission of lead-issued worker commands (common.md section 13).
//!
//! `admit_start` runs on the poll thread with the stage admission lock held:
//! it reads files and writes one record directory, and never spawns, sleeps or
//! touches the network. Nothing in a request is trusted: ids, model, effort and
//! the brief are validated here, and the brief's containment is decided on the
//! opened file (`brief::read_worktree_brief`).

use std::path::{Path, PathBuf};

use chrono::Utc;

use super::ids::{mint_invocation_id, validate_stage_id, validate_unit_id, IdError};
use super::index::{self, NativeDisposition};
use super::model::{NativeManifest, Ownership, Phase, Predecessor, Provider, NATIVE_DEADLINE_SECS};
use super::store::{self, StoreError};
use crate::agy::{agy_efforts, AGY_MODELS};
use crate::codex::{CODEX_EFFORTS, CODEX_MODELS};
use crate::models::stage::{Stage, UnitSpec};
use crate::unit_claims::{waits_for, UnitClaims};
use crate::utils::text::single_line;

#[path = "admission_brief.rs"]
mod brief;
#[path = "admission_chain.rs"]
mod chain;
#[path = "admission_control.rs"]
mod control;
#[path = "admission_unit.rs"]
mod unit;
pub use brief::read_worktree_brief;
pub use unit::{admit_unit, UnitStart};

#[cfg(test)]
#[path = "admission_held_tests.rs"]
mod admission_held_tests;
#[cfg(test)]
#[path = "admission_tests.rs"]
mod tests;

pub use chain::unit_list;
pub use control::{accept_cancel, accept_message, CancelRequestIn, MessageRequest};

/// A `start` command as the lead sent it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartRequest {
    pub unit_id: String,
    pub brief_path: PathBuf,
    pub brief_sha256: String,
    pub model: String,
    pub effort: String,
    /// Selectors (`codex:<unit>` or `agy:<unit>`) of the units that must succeed before
    /// this one starts; empty for an unchained start.
    pub after: Vec<String>,
    /// The provider the --worker selector named; checked against the unit's manifest
    /// where the file is written.
    pub provider: Provider,
}

/// What a successful `start` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmissionOutcome {
    Admitted { invocation_id: String },
    AlreadyAdmitted { invocation_id: String },
}

/// Admits `payload` for `stage`. Called with the stage admission lock held.
/// The checks run in the order of common.md section 13; the first failure is
/// the `Err` text and no later check runs.
pub fn admit_start(
    work_dir: &Path,
    stage: &Stage,
    owner_session_id: &str,
    payload: &StartRequest,
) -> Result<AdmissionOutcome, String> {
    check_request(&stage.id, payload)?;
    chain::check_after_shape(payload)?;
    check_lane(stage, payload.provider)?;
    let (id, brief, after) = (&payload.unit_id, &payload.brief_path, &payload.after);
    refuse_held_unit(work_dir, stage, id, brief, after)?;
    let (workspace_root, brief_bytes) =
        brief::read_worktree_brief(work_dir, stage, &payload.brief_path, &payload.brief_sha256)?;
    check_not_unverified(work_dir, &stage.id)?;
    check_unit_provider(work_dir, &stage.id, payload)?;
    if let Some(invocation_id) = check_running_unit(work_dir, &stage.id, payload)? {
        return Ok(AdmissionOutcome::AlreadyAdmitted { invocation_id });
    }
    let after = if payload.after.is_empty() {
        Vec::new()
    } else {
        chain::resolve_predecessors(work_dir, &stage.id, owner_session_id, payload)?
    };
    let manifest = NativeManifest {
        v: 1,
        stage_id: stage.id.clone(),
        unit_id: payload.unit_id.clone(),
        invocation_id: mint_invocation_id()
            .map_err(|error| format!("cannot mint an invocation id: {error}"))?,
        owner_session_id: owner_session_id.to_string(),
        workspace_root,
        brief_path: payload.brief_path.clone(),
        brief_sha256: payload.brief_sha256.clone(),
        model: payload.model.clone(),
        effort: payload.effort.clone(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider: payload.provider,
        subagents: false,
        subagents_off: None,
    };
    create_record(work_dir, &manifest, &brief_bytes, &after)?;
    Ok(AdmissionOutcome::Admitted {
        invocation_id: manifest.invocation_id,
    })
}

/// Check 1: the ids, the model and the effort, judged by the provider's own lists.
fn check_request(stage_id: &str, payload: &StartRequest) -> Result<(), String> {
    check_stage_id(stage_id)?;
    check_id("unit", &payload.unit_id, validate_unit_id)?;
    let (models, efforts): (&[&str], &[&str]) = match payload.provider {
        Provider::Codex => (CODEX_MODELS, CODEX_EFFORTS),
        Provider::Agy => (AGY_MODELS, agy_efforts(&payload.model)),
    };
    if !models.contains(&payload.model.as_str()) {
        return Err(format!(
            "model '{}' is not one of {}",
            payload.model,
            models.join(", ")
        ));
    }
    if !efforts.contains(&payload.effort.as_str()) {
        return Err(format!(
            "effort '{}' is not one of {}",
            payload.effort,
            efforts.join(", ")
        ));
    }
    Ok(())
}

/// Check 2: the stage licenses the provider's lane.
fn check_lane(stage: &Stage, provider: Provider) -> Result<(), String> {
    let licensed = match provider {
        Provider::Codex => stage.implementers.includes_codex(),
        Provider::Agy => stage.implementers.includes_agy(),
    };
    if licensed {
        Ok(())
    } else {
        Err(format!(
            "stage '{}' does not license the {provider} lane",
            stage.id
        ))
    }
}

/// Refuse a start of a held unit, or of one that waits on it.
pub(crate) fn refuse_held_unit(
    work_dir: &Path,
    stage: &Stage,
    unit_id: &str,
    brief_path: &Path,
    after: &[String],
) -> Result<(), String> {
    let units = &stage.unit_record.units;
    if units.is_empty() {
        return Ok(());
    }
    let claims = match crate::unit_claims::load(work_dir, &stage.id) {
        Ok(Some(claims)) => claims,
        Ok(None) => return Ok(()),
        Err(error) => {
            eprintln!("{}", unreadable_claims(&stage.id, &error));
            return Ok(());
        }
    };
    let started = started_units(units, &claims, unit_id, brief_path, after);
    let held = units.iter().find(|held| {
        claims.is_held(&held.id)
            && started
                .iter()
                .any(|id| *id == held.id || waits_for(units, id, &held.id))
    });
    let Some(unit) = held else {
        return Ok(());
    };
    let id = single_line(&unit.id);
    let stage_id = single_line(&stage.id);
    let first = first_failure(&claims, &unit.id);
    Err(format!(
        "unit {id} is held: {first}; run loom stage units amend {stage_id} {id} [--owns <path>]... [--creates <symbol>]... [--changes <symbol>]... with only the flags for the failed claim (each replaces that whole list) and start it again"
    ))
}

/// The units a start concerns: the one it names by id or by brief, and those
/// its `--after` selectors name.
fn started_units<'a>(
    units: &'a [UnitSpec],
    claims: &UnitClaims,
    unit_id: &'a str,
    brief_path: &Path,
    after: &'a [String],
) -> Vec<&'a str> {
    let by_brief = units.iter().filter(|unit| {
        claims
            .units
            .get(&unit.id)
            .is_some_and(|claim| !claim.brief.is_empty() && brief_path.ends_with(&claim.brief))
    });
    let selected = after
        .iter()
        .filter_map(|selector| Provider::parse_selector(selector))
        .map(|(_, predecessor)| predecessor);
    std::iter::once(unit_id)
        .chain(by_brief.map(|unit| unit.id.as_str()))
        .chain(selected)
        .collect()
}

/// The log line for a record that cannot be read. The error can quote bytes of
/// the file, so no control character reaches the log.
fn unreadable_claims(stage_id: &str, error: &anyhow::Error) -> String {
    format!(
        "loom: unit claims unreadable for stage '{}': {}; admitting",
        single_line(stage_id),
        single_line(&format!("{error:#}"))
    )
}

fn first_failure(claims: &UnitClaims, unit_id: &str) -> String {
    claims
        .units
        .get(unit_id)
        .and_then(|claim| claim.failures.first())
        .map(|reason| single_line(reason))
        .unwrap_or_else(|| "no reason recorded".to_string())
}

/// Check 4: no record of the stage is corrupt or holds unproven ownership.
fn check_not_unverified(work_dir: &Path, stage_id: &str) -> Result<(), String> {
    let disposition = index::stage_disposition(work_dir, stage_id);
    match disposition {
        NativeDisposition::Unverified(_) => Err(disposition
            .blocker(stage_id)
            .unwrap_or_else(|| format!("stage '{stage_id}' has an unverified native worker"))),
        NativeDisposition::None | NativeDisposition::Active(_) => Ok(()),
    }
}

/// Check 4b: a unit id belongs to one provider per stage, whatever phase its
/// records are in. A record that cannot be read was already refused by check 4.
fn check_unit_provider(
    work_dir: &Path,
    stage_id: &str,
    payload: &StartRequest,
) -> Result<(), String> {
    let other = index::stage_units(work_dir, stage_id)
        .into_iter()
        .filter_map(Result::ok)
        .find(|state| {
            state.manifest.unit_id == payload.unit_id && state.manifest.provider != payload.provider
        });
    match other {
        Some(state) => Err(format!(
            "unit '{}' already belongs to provider {} in stage '{stage_id}'; a unit id belongs to one provider",
            payload.unit_id, state.manifest.provider
        )),
        None => Ok(()),
    }
}

/// Check 5: a unit still running (or holding its boundary) keeps its
/// invocation. `Some(id)` when the identical request was already admitted.
fn check_running_unit(
    work_dir: &Path,
    stage_id: &str,
    payload: &StartRequest,
) -> Result<Option<String>, String> {
    let newest = index::unit_state(work_dir, stage_id, &payload.unit_id)
        .map_err(|error| unreadable(stage_id, &error))?;
    let Some(state) = newest else {
        return Ok(None);
    };
    if state.phase == Phase::Terminal && state.ownership != Ownership::Held {
        return Ok(None);
    }
    let manifest = &state.manifest;
    if manifest.brief_sha256 == payload.brief_sha256
        && manifest.model == payload.model
        && manifest.effort == payload.effort
        && manifest.provider == payload.provider
        && chain::same_after(&state, payload)
    {
        return Ok(Some(manifest.invocation_id.clone()));
    }
    Err(format!(
        "unit {} is already running as {} with a different request",
        payload.unit_id, manifest.invocation_id
    ))
}

/// Step 7: the record directory with its manifest, brief copy and `Admitted`,
/// followed by `Queued` when the start names predecessors.
fn create_record(
    work_dir: &Path,
    manifest: &NativeManifest,
    brief: &[u8],
    after: &[Predecessor],
) -> Result<(), String> {
    let created = if after.is_empty() {
        store::create_invocation(work_dir, manifest, brief)
    } else {
        store::create_queued_invocation(work_dir, manifest, brief, after)
    };
    created
        .map(|_| ())
        .map_err(|error| unreadable(&manifest.stage_id, &error))
}

/// The stage id names a directory under the record root, so it must have the
/// shape `create_invocation` and `index::stages` accept.
fn check_stage_id(stage_id: &str) -> Result<(), String> {
    check_id("stage", stage_id, validate_stage_id)
}

fn check_id(
    what: &str,
    value: &str,
    validate: fn(&str) -> Result<(), IdError>,
) -> Result<(), String> {
    validate(value).map_err(|error| format!("{what} id '{value}' is invalid ({error:?})"))
}

fn unreadable(stage_id: &str, error: &StoreError) -> String {
    format!("native worker records of stage '{stage_id}' could not be read: {error}")
}
