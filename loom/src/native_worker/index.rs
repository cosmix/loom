//! Read-only queries over native worker records: folded state, stage disposition, threads.

use std::cmp::Ordering;
use std::ffi::OsStr;
use std::fs;
use std::path::Path;

use chrono::{DateTime, Utc};

use super::ids::{validate_invocation_id, validate_stage_id};
use super::model::{EventRecord, NativeEvent, NativeUnitState, Ownership, Phase, Provider};
use super::store::{invocation_dir, read_events, read_manifest, stage_dir, StoreError};

#[derive(Debug, PartialEq, Eq)]
pub enum NativeDisposition {
    None,
    /// `<provider>:<unit>` selectors, newest first.
    Active(Vec<String>),
    Unverified(String),
}

impl NativeDisposition {
    pub fn blocker(&self, stage_id: &str) -> Option<String> {
        match self {
            Self::None => None,
            Self::Active(units) => Some(format!(
                "stage '{stage_id}' has running native workers ({}); cancel each with 'loom subagents cancel --stage {stage_id} --worker <provider>:<unit> --reason <text>' and wait for it to stop",
                units.join(", ")
            )),
            Self::Unverified(cause) if is_unproven_ownership(cause) => Some(format!(
                "stage '{stage_id}' has a native worker whose processes could not be proven stopped ({cause}); inspect the worktree, then run 'loom subagents release --stage {stage_id} --invocation <invocation id>'"
            )),
            // `release` cannot read a damaged record, so the remedy is manual.
            Self::Unverified(cause) => Some(format!(
                "stage '{stage_id}' has a damaged native worker record ({cause}); confirm no process of that worker still runs, then remove the damaged path under .loom/work/native-workers/{stage_id}/"
            )),
        }
    }
}

/// The cause suffix of an intact record whose ownership is `Unverified`; every other
/// `Unverified` cause comes from a damaged record or stage directory.
const UNPROVEN_OWNERSHIP: &str = ": processes not proven stopped";

fn is_unproven_ownership(cause: &str) -> bool {
    cause
        .strip_suffix(UNPROVEN_OWNERSHIP)
        .is_some_and(|id| validate_invocation_id(id).is_ok())
}

#[derive(Debug, PartialEq, Eq)]
pub struct NativeThread {
    pub thread_id: String,
    pub unit_id: String,
    pub invocation_id: String,
    pub requested_model: String,
    pub requested_effort: String,
    pub started_at: DateTime<Utc>,
}

#[path = "index_fold.rs"]
mod fold_impl;
pub use fold_impl::fold;

#[path = "index_children.rs"]
mod children;
pub use children::{children_line, family_record};

type LoadedUnit = (NativeUnitState, Vec<EventRecord>);

pub(super) fn list_invocations(dir: &Path) -> Vec<Result<fs::DirEntry, StoreError>> {
    // A symlinked stage is damaged state, including when its target is absent.
    match fs::symlink_metadata(dir) {
        Ok(metadata) if !metadata.is_dir() || metadata.is_symlink() => {
            return vec![Err(StoreError::UnsafePath(
                "stage is not a real directory".into(),
            ))];
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Vec::new(),
        Err(error) => return vec![Err(error.into())],
        _ => {}
    }
    match fs::read_dir(dir) {
        Ok(entries) => entries
            .filter_map(|entry| match entry {
                Ok(entry) if entry.file_name().to_string_lossy().starts_with('.') => None,
                other => Some(other.map_err(StoreError::Io)),
            })
            .collect(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => vec![Err(error.into())],
    }
}

fn load_named(path: &Path, name: &OsStr, stage_id: &str) -> Result<LoadedUnit, StoreError> {
    let load = || {
        let id = name
            .to_str()
            .ok_or_else(|| StoreError::Corrupt("non-UTF-8 name".into()))?;
        validate_invocation_id(id).map_err(|error| StoreError::UnsafePath(error.to_string()))?;
        let metadata = fs::symlink_metadata(path)?;
        if !metadata.is_dir() || metadata.is_symlink() {
            return Err(StoreError::UnsafePath(
                "invocation is not a real directory".into(),
            ));
        }
        let manifest = read_manifest(path)?;
        if manifest.stage_id != stage_id || manifest.invocation_id != id {
            return Err(StoreError::Corrupt(
                "manifest ids differ from directory names".into(),
            ));
        }
        let events = read_events(path)?;
        let first = events.first().map(|record| &record.event);
        if !matches!(first, Some(NativeEvent::Admitted)) {
            return Err(StoreError::Corrupt("first event is not Admitted".into()));
        }
        Ok((fold(manifest, &events), events))
    };
    load().map_err(|error| {
        let name = name.to_string_lossy();
        if validate_invocation_id(&name).is_ok() {
            StoreError::Corrupt(format!("{name}: {error}"))
        } else {
            StoreError::Corrupt(format!(
                "stage {stage_id}: unexpected entry {name}: {error}"
            ))
        }
    })
}

/// One invocation's state, read without its siblings: `Ok(None)` when it has no record.
pub fn invocation_state(
    work_dir: &Path,
    stage_id: &str,
    invocation_id: &str,
) -> Result<Option<NativeUnitState>, StoreError> {
    validate_stage_id(stage_id).map_err(|error| StoreError::UnsafePath(error.to_string()))?;
    validate_invocation_id(invocation_id)
        .map_err(|error| StoreError::UnsafePath(error.to_string()))?;
    let path = invocation_dir(work_dir, stage_id, invocation_id);
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => load_named(&path, OsStr::new(invocation_id), stage_id).map(|(state, _)| Some(state)),
    }
}

fn sort_units(units: &mut [Result<LoadedUnit, StoreError>]) {
    units.sort_by(|a, b| match (a, b) {
        (Ok((a, _)), Ok((b, _))) => b
            .manifest
            .created_at
            .cmp(&a.manifest.created_at)
            .then_with(|| b.manifest.invocation_id.cmp(&a.manifest.invocation_id)),
        (Ok(_), Err(_)) => Ordering::Less,
        (Err(_), Ok(_)) => Ordering::Greater,
        (Err(_), Err(_)) => Ordering::Equal,
    });
}

fn load_all(work_dir: &Path, stage_id: &str) -> Vec<Result<LoadedUnit, StoreError>> {
    if let Err(error) = validate_stage_id(stage_id) {
        return vec![Err(StoreError::UnsafePath(error.to_string()))];
    }
    let mut units: Vec<_> = list_invocations(&stage_dir(work_dir, stage_id))
        .into_iter()
        .map(|entry| entry.and_then(|e| load_named(&e.path(), &e.file_name(), stage_id)))
        .collect();
    sort_units(&mut units);
    units
}

pub fn stage_units(work_dir: &Path, stage_id: &str) -> Vec<Result<NativeUnitState, StoreError>> {
    load_all(work_dir, stage_id)
        .into_iter()
        .map(|unit| unit.map(|(state, _)| state))
        .collect()
}

pub fn unit_state(
    work_dir: &Path,
    stage_id: &str,
    unit_id: &str,
) -> Result<Option<NativeUnitState>, StoreError> {
    Ok(unit_snapshot(work_dir, stage_id, unit_id)?.map(|(state, _)| state))
}

/// The newest invocation of a unit with its events: state and events from one read.
pub fn unit_snapshot(
    work_dir: &Path,
    stage_id: &str,
    unit_id: &str,
) -> Result<Option<LoadedUnit>, StoreError> {
    // Inspect every record before returning a match: corrupt siblings cannot be attributed.
    let units: Vec<_> = load_all(work_dir, stage_id)
        .into_iter()
        .collect::<Result<_, _>>()?;
    Ok(units
        .into_iter()
        .find(|(state, _)| state.manifest.unit_id == unit_id))
}

pub fn stage_disposition(work_dir: &Path, stage_id: &str) -> NativeDisposition {
    let units = stage_units(work_dir, stage_id);
    if let Some(error) = units.iter().find_map(|unit| unit.as_ref().err()) {
        // Record errors carry their context; errors listing or validating the stage need it.
        return NativeDisposition::Unverified(match error {
            StoreError::Corrupt(detail) => detail.clone(),
            _ => format!("stage {stage_id}: {error}"),
        });
    }
    let units: Vec<_> = units.into_iter().filter_map(Result::ok).collect();
    if let Some(unit) = units
        .iter()
        .find(|unit| unit.ownership == Ownership::Unverified)
    {
        return NativeDisposition::Unverified(format!(
            "{}{UNPROVEN_OWNERSHIP}",
            unit.manifest.invocation_id
        ));
    }
    let mut active = Vec::new();
    for unit in units {
        if unit.phase != Phase::Terminal || unit.ownership == Ownership::Held {
            let selector = unit.manifest.provider.selector(&unit.manifest.unit_id);
            if !active.contains(&selector) {
                active.push(selector);
            }
        }
    }
    if active.is_empty() {
        NativeDisposition::None
    } else {
        NativeDisposition::Active(active)
    }
}

/// The readable invocations of one stage with their events, loaded once so several
/// projections ([`threads_in`], [`jobs_in`]) share one directory walk.
#[derive(Default)]
pub struct StageRecords {
    units: Vec<LoadedUnit>,
    pub(crate) unreadable_files: usize,
    /// How many of `unreadable_files` have a readable manifest naming agy. A record whose
    /// manifest is itself damaged names no provider and is counted only in the total.
    pub(crate) unreadable_agy_files: usize,
}

pub fn load_stage(work_dir: &Path, stage_id: &str) -> StageRecords {
    let mut records = StageRecords::default();
    for unit in load_all(work_dir, stage_id) {
        match unit {
            Ok(unit) => records.units.push(unit),
            Err(_) => records.unreadable_files += 1,
        }
    }
    if records.unreadable_files > 0 {
        records.unreadable_agy_files = unreadable_agy_count(work_dir, stage_id);
    }
    records
}

fn unreadable_agy_count(work_dir: &Path, stage_id: &str) -> usize {
    list_invocations(&stage_dir(work_dir, stage_id))
        .into_iter()
        .flatten()
        .filter(|entry| load_named(&entry.path(), &entry.file_name(), stage_id).is_err())
        .filter(|entry| {
            read_manifest(&entry.path()).is_ok_and(|manifest| manifest.provider == Provider::Agy)
        })
        .count()
}

pub fn stage_threads(work_dir: &Path, stage_id: &str) -> Vec<NativeThread> {
    threads_in(&load_stage(work_dir, stage_id))
}

/// The Codex threads `records` started, in the records' order. Agy units are left out:
/// the feed looks up Codex rollout files by thread id, and an ACP session id has none.
pub fn threads_in(records: &StageRecords) -> Vec<NativeThread> {
    records
        .units
        .iter()
        .filter(|(unit, _)| unit.manifest.provider == Provider::Codex)
        .filter_map(|(unit, events)| {
            let thread_id = unit.thread_id.clone()?;
            let started_at = events.iter().rev().find_map(|record| match &record.event {
                NativeEvent::ThreadStarted { thread_id: id } if id == &thread_id => Some(record.at),
                _ => None,
            })?;
            Some(NativeThread {
                thread_id,
                unit_id: unit.manifest.unit_id.clone(),
                invocation_id: unit.manifest.invocation_id.clone(),
                requested_model: unit.manifest.model.clone(),
                requested_effort: unit.manifest.effort.clone(),
                started_at,
            })
        })
        .collect()
}

pub fn stages(work_dir: &Path) -> Vec<String> {
    stages_with_errors(work_dir).0
}

/// List readable stage directories and count entries that could not be inspected.
pub(crate) fn stages_with_errors(work_dir: &Path) -> (Vec<String>, usize) {
    let entries = match fs::read_dir(work_dir.join("native-workers")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return (Vec::new(), 0),
        Err(_) => return (Vec::new(), 1),
    };
    let mut stages = Vec::new();
    let mut unreadable = 0;
    for entry in entries {
        let Ok(entry) = entry else {
            unreadable += 1;
            continue;
        };
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if validate_stage_id(&name).is_ok() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => stages.push(name),
                Ok(_) => {}
                Err(_) => unreadable += 1,
            }
        }
    }
    stages.sort();
    (stages, unreadable)
}

#[path = "index_jobs.rs"]
mod jobs;
pub use jobs::{jobs_in, usage_in, NativeJob, NativeUsage};

#[path = "index_runs.rs"]
mod runs;
pub use runs::{runs_in, InvocationRuns, NativeRun};

#[cfg(test)]
#[path = "index_tests_damage.rs"]
mod damage_tests;

#[cfg(test)]
#[path = "index_tests_jobs.rs"]
mod jobs_tests;

#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
