//! Admission of one unit the daemon starts.
//!
//! The unit queue decides when a unit starts, so these checks assume no
//! session asked and hold no count. The brief comes as bytes: no path is read.
//! A unit id may move to another provider once every earlier invocation
//! under it ended and released its processes.
//!
//! The caller holds the stage admission lock
//! (`crate::fs::stage_admission::lock_for_daemon`), which makes the checks and
//! the record they permit one step.

use std::path::{Path, PathBuf};

use chrono::Utc;

use super::AdmissionOutcome;
use crate::agy::{agy_efforts, AGY_MODELS};
use crate::codex::{CODEX_EFFORTS, CODEX_MODELS};
use crate::models::stage::Stage;
use crate::native_worker::ids::{mint_invocation_id, validate_unit_id};
use crate::native_worker::model::{
    NativeManifest, NativeUnitState, Ownership, Phase, Provider, MAX_BRIEF_BYTES,
    NATIVE_DEADLINE_SECS,
};
use crate::native_worker::{index, store};
use crate::utils::sha256_hex;

/// One native unit the daemon starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnitStart {
    /// The queue entry's id.
    pub unit_id: String,
    pub provider: Provider,
    /// A model id of the provider's list (`CODEX_MODELS`, `AGY_MODELS`).
    pub model: String,
    /// An effort the provider accepts for `model`.
    pub effort: String,
    /// The exact bytes the worker reads: at most `MAX_BRIEF_BYTES`, UTF-8.
    /// They may come from any file; admission copies them into the record.
    pub brief: Vec<u8>,
    /// The absolute path the worker's prompt names as the brief's source
    /// (`prompt::task_text`); recorded as `NativeManifest::brief_path`.
    pub shown_brief_path: PathBuf,
    /// The stage session in force when the daemon admits the unit. Recorded as
    /// `NativeManifest::owner_session_id`; no check reads it.
    pub owner_session_id: String,
}

/// Admits `unit` for `stage` and creates its record. The caller holds the
/// stage admission lock (`crate::fs::stage_admission::lock_for_daemon`) and
/// loaded `stage` under it as Executing; this function checks neither the
/// owner session nor the stage status. The first failed check is the `Err`
/// text, and nothing is written.
pub fn admit_unit(
    work_dir: &Path,
    stage: &Stage,
    unit: &UnitStart,
) -> Result<AdmissionOutcome, String> {
    super::check_stage_id(&stage.id)?;
    check_unit_request(unit)?;
    super::check_lane(stage, unit.provider)?;
    check_brief(unit)?;
    let workspace_root = super::brief::canonical_worktree(work_dir, stage)?;
    super::check_not_unverified(work_dir, &stage.id)?;
    let sha = sha256_hex(&unit.brief);
    if let Some(state) = unreleased_record(work_dir, &stage.id, &unit.unit_id)? {
        check_unit_provider(&stage.id, unit, &state)?;
        let invocation_id = check_running_unit(unit, &sha, &state)?;
        return Ok(AdmissionOutcome::AlreadyAdmitted { invocation_id });
    }
    let launch = crate::native_worker::subagent_gate::launch_decision(unit.provider);
    let manifest = NativeManifest {
        v: 1,
        stage_id: stage.id.clone(),
        unit_id: unit.unit_id.clone(),
        invocation_id: mint_invocation_id()
            .map_err(|error| format!("cannot mint an invocation id: {error}"))?,
        owner_session_id: unit.owner_session_id.clone(),
        workspace_root,
        brief_path: unit.shown_brief_path.clone(),
        brief_sha256: sha,
        model: unit.model.clone(),
        effort: unit.effort.clone(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        provider: unit.provider,
        subagents: launch.on,
        subagents_off: launch.off_reason,
    };
    store::create_invocation(work_dir, &manifest, &unit.brief)
        .map_err(|error| super::unreadable(&stage.id, &error))?;
    Ok(AdmissionOutcome::Admitted {
        invocation_id: manifest.invocation_id,
    })
}

/// The unit id, and the model and effort by the provider's own lists.
fn check_unit_request(unit: &UnitStart) -> Result<(), String> {
    super::check_id("unit", &unit.unit_id, validate_unit_id)?;
    let (models, efforts): (&[&str], &[&str]) = match unit.provider {
        Provider::Codex => (CODEX_MODELS, CODEX_EFFORTS),
        Provider::Agy => (AGY_MODELS, agy_efforts(&unit.model)),
    };
    if !models.contains(&unit.model.as_str()) {
        return Err(format!(
            "model '{}' is not one of {}",
            unit.model,
            models.join(", ")
        ));
    }
    if !efforts.contains(&unit.effort.as_str()) {
        return Err(format!(
            "effort '{}' is not one of {}",
            unit.effort,
            efforts.join(", ")
        ));
    }
    Ok(())
}

/// The brief's bytes and the path they are shown under. The path is never
/// opened: the bytes may come from outside the worktree.
fn check_brief(unit: &UnitStart) -> Result<(), String> {
    if unit.brief.len() as u64 > MAX_BRIEF_BYTES {
        return Err(format!("the brief is longer than {MAX_BRIEF_BYTES} bytes"));
    }
    if std::str::from_utf8(&unit.brief).is_err() {
        return Err("the brief is not valid UTF-8".to_string());
    }
    // The manifest is JSON: a path it cannot hold would fail inside the store,
    // after its directories exist.
    if unit.shown_brief_path.to_str().is_none() {
        return Err(format!(
            "the shown brief path '{}' is not valid UTF-8",
            unit.shown_brief_path.display()
        ));
    }
    if !unit.shown_brief_path.is_absolute() {
        return Err(format!(
            "the shown brief path '{}' is not absolute",
            unit.shown_brief_path.display()
        ));
    }
    Ok(())
}

/// The record under `unit_id`, of any provider, that has not both ended and
/// released its processes. Records are not picked by `created_at`: the newest
/// can be an ended one after the wall clock stepped back. The first match ends
/// the search and unreadable records come last, so a match is returned beside a
/// corrupt sibling; admission refuses such a stage before it gets here, message
/// and cancel do not.
pub(super) fn unreleased_record(
    work_dir: &Path,
    stage_id: &str,
    unit_id: &str,
) -> Result<Option<NativeUnitState>, String> {
    for record in index::stage_units(work_dir, stage_id) {
        let state = record.map_err(|error| super::unreadable(stage_id, &error))?;
        let released = state.phase == Phase::Terminal && state.ownership != Ownership::Held;
        if state.manifest.unit_id == unit_id && !released {
            return Ok(Some(state));
        }
    }
    Ok(None)
}

/// A unit id runs on one provider at a time: it moves to another only after its
/// own attempt ended.
fn check_unit_provider(
    stage_id: &str,
    unit: &UnitStart,
    state: &NativeUnitState,
) -> Result<(), String> {
    let manifest = &state.manifest;
    if manifest.provider == unit.provider {
        return Ok(());
    }
    Err(format!(
        "unit '{}' still runs on provider {} in stage '{stage_id}' as {}; it may start on another provider once that invocation ended and released its processes",
        unit.unit_id, manifest.provider, manifest.invocation_id
    ))
}

/// The invocation the identical request already has: the daemon asks again
/// after a restart. `state` is the unit's unreleased record on its provider.
fn check_running_unit(
    unit: &UnitStart,
    sha: &str,
    state: &NativeUnitState,
) -> Result<String, String> {
    let manifest = &state.manifest;
    let (id, invocation) = (&unit.unit_id, &manifest.invocation_id);
    if manifest.brief_sha256 == sha
        && manifest.model == unit.model
        && manifest.effort == unit.effort
    {
        return Ok(invocation.clone());
    }
    if state.phase == Phase::Terminal {
        return Err(format!(
            "unit {id} ended as {invocation} and still holds its processes; admit it again once ownership is released"
        ));
    }
    Err(format!(
        "unit {id} is already running as {invocation} with a different request"
    ))
}

#[cfg(test)]
#[path = "admission_unit_tests.rs"]
mod tests;
