//! Loading and saving the claim record.

use std::fs::File;
use std::os::fd::{AsFd, AsRawFd, OwnedFd};
use std::path::{Path, PathBuf};

use anyhow::{ensure, Context, Result};
use serde::de::DeserializeOwned;

use super::{ClaimState, UnitClaims, DIR};
use crate::fs::safe_fs;
use crate::fs::safe_read::{is_not_found, read_bounded};
use crate::fs::safe_replace::{open_parent_at, publish_in_dir};
use crate::models::stage::{Stage, UnitSpec};
use crate::utils::text::single_line;

const STATE_FILE: &str = "state.json";
const MAX_BYTES: usize = 1024 * 1024;
const FILE_MODE: u32 = 0o600;
const DIR_MODE: libc::mode_t = 0o700;
const SHORT_FAILURE_BYTES: usize = 128;

/// `<work_dir>/unit-claims/<stage_id>/state.json`.
pub fn state_path(work_dir: &Path, stage_id: &str) -> PathBuf {
    work_dir.join(DIR).join(stage_id).join(STATE_FILE)
}

/// Load a stage's unit-claims record, returning `Ok(None)` when absent and
/// refusing symlinks, oversized files, invalid ids and malformed JSON.
pub fn load(work_dir: &Path, stage_id: &str) -> Result<Option<UnitClaims>> {
    read_json(work_dir, &rel(stage_id)?, MAX_BYTES)
}

/// Shorten a record that is over the size cap, so that its held units stay
/// recorded: one short failure per unit and no notes, then no failures.
pub(crate) fn fit(claims: &mut UnitClaims) {
    if fits(claims) {
        return;
    }
    claims.notes.clear();
    for unit in claims.units.values_mut() {
        unit.failures.truncate(1);
        if let Some(first) = unit.failures.first_mut() {
            first.truncate(first.floor_char_boundary(SHORT_FAILURE_BYTES));
        }
    }
    if !fits(claims) {
        claims
            .units
            .values_mut()
            .for_each(|unit| unit.failures.clear());
    }
}

fn fits(claims: &UnitClaims) -> bool {
    serde_json::to_vec_pretty(claims).is_ok_and(|bytes| bytes.len() <= MAX_BYTES)
}

/// Save a stage's unit-claims record. The caller holds `fs::stage_admission`
/// for the stage (`start_stage` and `apply_worker_control` do); the write is a
/// temp file renamed into place; a symlinked directory or file is refused.
pub fn save(work_dir: &Path, claims: &UnitClaims) -> Result<()> {
    let rel = rel(&claims.stage_id)?;
    let bytes = serde_json::to_vec_pretty(claims).context("cannot encode the unit claims")?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "the unit claims of stage '{}' exceed 1 MiB",
        claims.stage_id
    );
    let root = open_root(work_dir)?;
    let parent = rel.parent().context("a unit-claims path has a parent")?;
    create_dirs(&root, parent)?;
    replace_file(&root, &rel, &bytes)
}

/// The stage's units with the claims amended in its record applied; the plan's
/// units when no record exists.
pub fn effective_units(work_dir: &Path, stage: &Stage) -> Result<Vec<UnitSpec>> {
    let mut units = stage.unit_record.units.clone();
    let Some(claims) = load(work_dir, &stage.id)? else {
        return Ok(units);
    };
    for unit in &mut units {
        if let Some(amended) = claims
            .units
            .get(&unit.id)
            .and_then(|claim| claim.amended.as_ref())
        {
            unit.owns = amended.owns.clone();
            unit.creates = amended.creates.clone();
            unit.changes = amended.changes.clone();
        }
    }
    Ok(units)
}

/// The line a completion prints when units of the stage are still held.
pub fn completion_note(work_dir: &Path, stage_id: &str) -> Option<String> {
    let claims = load(work_dir, stage_id).ok()??;
    let held: Vec<String> = claims
        .units
        .iter()
        .filter(|(_, claim)| claim.state == ClaimState::Held)
        .map(|(id, _)| single_line(id))
        .collect();
    if held.is_empty() {
        return None;
    }
    let stage = single_line(stage_id);
    Some(format!(
        "Held units at completion: {}. Their claims did not resolve; loom stage units show \
         {stage} prints them.",
        held.join(", ")
    ))
}

fn rel(stage_id: &str) -> Result<PathBuf> {
    crate::validation::validate_id(stage_id)?;
    Ok(PathBuf::from(DIR).join(stage_id).join(STATE_FILE))
}

fn canonical_root(work_dir: &Path) -> Result<PathBuf> {
    work_dir
        .canonicalize()
        .with_context(|| format!("cannot resolve the state root {}", work_dir.display()))
}

/// A descriptor on the canonical state root. `work_dir` may be a symlink (a
/// worktree's `.loom/work`); nothing beneath it may be.
fn open_root(work_dir: &Path) -> Result<OwnedFd> {
    safe_fs::safe_open_dirfd(&canonical_root(work_dir)?)
}

/// Refuse a symlink anywhere on `rel`, or a final entry that is not a regular
/// file. An absent path (or absent parent) is fine.
fn refuse_unsafe(root: &OwnedFd, rel: &Path) -> Result<()> {
    let flags = libc::O_RDONLY | libc::O_NONBLOCK;
    match safe_fs::open_safely(root.as_raw_fd(), rel, flags, 0) {
        Ok(fd) => {
            let is_file = File::from(fd).metadata()?.is_file();
            ensure!(is_file, "{} is not a regular file", rel.display());
            Ok(())
        }
        Err(error) if is_not_found(&error) => Ok(()),
        Err(error) => Err(error.context(format!("refusing unsafe path {}", rel.display()))),
    }
}

/// Create every directory of `rel`, refusing a symlinked component.
fn create_dirs(root: &OwnedFd, rel: &Path) -> Result<()> {
    safe_fs::safe_create_dir_all_in_workdir(root.as_raw_fd(), rel, DIR_MODE)
        .with_context(|| format!("cannot create {}", rel.display()))
}

/// Replace `rel` with `bytes` through a temp file in the same directory. The
/// directory must exist: a job directory already pruned is not recreated.
fn replace_file(root: &OwnedFd, rel: &Path, bytes: &[u8]) -> Result<()> {
    refuse_unsafe(root, rel)?;
    let name = rel.file_name().context("a job file path names no file")?;
    open_parent_at(root.as_fd(), rel)
        .and_then(|parent| publish_in_dir(&parent, name, bytes, FILE_MODE, false))
        .with_context(|| format!("cannot write {}", rel.display()))
}

/// Read at most `max` bytes of `rel` beneath the state root; an absent file,
/// directory or state root is `None`.
fn read_in(work_dir: &Path, rel: &Path, max: usize) -> Result<Option<Vec<u8>>> {
    match canonical_root(work_dir).and_then(|root| read_bounded(&root, rel, max)) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(error),
    }
}

fn read_json<T: DeserializeOwned>(work_dir: &Path, rel: &Path, max: usize) -> Result<Option<T>> {
    let Some(bytes) = read_in(work_dir, rel, max)? else {
        return Ok(None);
    };
    let value =
        serde_json::from_slice(&bytes).with_context(|| format!("malformed {}", rel.display()))?;
    Ok(Some(value))
}
