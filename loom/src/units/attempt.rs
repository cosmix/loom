use std::io::{Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use anyhow::{ensure, Result};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::agent_state::AgentProgress;
use crate::fs::safe_fs::open_read_no_follow;
use crate::fs::safe_read::{effective_uid, open_regular_no_follow, read_open_bounded};
use crate::host_verify::store_fs;
use crate::native_worker::{ids, store};
use crate::units::queue::{self, AttemptEnd, QueueEntry};

mod brief;
pub use brief::{start_brief, write_attempt_brief, write_fix_brief, write_review_brief};

/// DP7: the bound of one excerpt.
pub const MAX_EXCERPT_BYTES: usize = 16 * 1024;
/// Most bytes of a check run, evidence or stray file.
pub const MAX_RECORD_BYTES: u64 = 1_048_576;

/// How one attempt ended, kept for the next attempt's brief.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Evidence {
    pub attempt: u32,
    pub lane: String,
    pub end: AttemptEnd,
    /// One line: how it ended.
    pub summary: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report_tail: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tail: Option<String>,
}

/// One command of a unit's check.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckCommand {
    /// Stored before the job is submitted, so that a restart submits the same job.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub job_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<CommandResult>,
    /// The rerun when it is narrower than the criterion's own command (the failed
    /// tests by name).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rerun: Option<Rerun>,
}

/// A rerun of failed tests by name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rerun {
    pub command: String,
    /// How many tests the runner counts when every named one ran
    /// (`TestRunnerAdapter::counted_tests`).
    pub expected: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum CommandResult {
    Passed,
    /// The command was refused by plan 2's runner: no failure (DP4).
    Refused {
        reason: String,
    },
    /// `attributable`: the job ran alone (no other writer entry was started during it).
    Failed {
        attributable: bool,
        output_tail: String,
    },
}

/// The check of one attempt: `<work_dir>/units/<stage>/checks/<unit>-<attempt>.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckRun {
    pub unit_id: String,
    pub attempt: u32,
    /// One per criterion of the entry's `check`, in order.
    pub commands: Vec<CheckCommand>,
    /// The rerun of a failed check (DP4): every first failure gets one. Its
    /// result is final only when no other writer entry ran during its span;
    /// otherwise it is void and run again at the next quiet tick, at most
    /// `MAX_VOID_CONFIRMATIONS` times. True from the rerun's submission until its
    /// result is judged: a void rerun is counted once and sets it back to false.
    pub confirming: bool,
    /// Confirmation runs another writer overlapped.
    #[serde(default)]
    pub void_confirmations: u8,
    /// The output tail of the first failing run, kept when its commands are
    /// cleared for a confirmation, so an undecided entry shows both outputs; the
    /// job's reason when the check could not run.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_failure: Option<String>,
    /// When the attempt's worker ended. The entry wrote the tree from its
    /// `started_at` to here, and not while its own check ran.
    pub worker_ended_at: DateTime<Utc>,
    /// Jobs of this run that ended without running their command.
    #[serde(default)]
    pub lost_runs: u8,
    /// The stage's contract writer was seen out while a rerun's job was out: the
    /// rerun is void, though the writer may be gone when its result is judged.
    #[serde(default)]
    pub contract_writer_seen: bool,
}

impl CheckRun {
    /// The run of `entry`'s attempt with nothing submitted, its worker ended at
    /// `worker_ended_at`.
    pub fn new(entry: &QueueEntry, worker_ended_at: DateTime<Utc>) -> Self {
        Self {
            unit_id: entry.id.clone(),
            attempt: entry.attempt,
            commands: vec![CheckCommand::default(); entry.check.len()],
            confirming: false,
            void_confirmations: 0,
            first_failure: None,
            worker_ended_at,
            lost_runs: 0,
            contract_writer_seen: false,
        }
    }
}

/// After this many void confirmation runs the entry is `Verdict::Undecided`.
pub const MAX_VOID_CONFIRMATIONS: u8 = 3;
/// After this many jobs that could not run the entry is `Verdict::Undecided`.
pub const MAX_LOST_RUNS: u8 = 3;

/// A review entry's brief, as DP6 lists it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ReviewBrief {
    pub review_id: String,
    /// The reviewed unit; None for the unscoped review.
    pub unit_id: Option<String>,
    pub scope: Option<Vec<String>>,
    /// NS5: what the subagents of the unit's native attempts did, as
    /// `native_worker::index::family_record` writes it (it says when the
    /// provider reported its children incompletely); for the unscoped review, of
    /// every unit of the stage. None when no attempt had children.
    pub family: Option<String>,
    pub stray: Vec<String>,
    /// The stage's description and its acceptance commands: what the change is for.
    pub description: Option<String>,
    pub acceptance: Vec<String>,
    /// One line per open finding a reviewer may resolve: its id, severity, file,
    /// line and claim. A scoped review gets those on files of its scope, the
    /// unscoped one gets all.
    pub open_findings: Vec<String>,
}

/// Relative to the work dir, for a test's valid ids.
#[cfg(test)]
pub fn check_run_path(stage_id: &str, unit_id: &str, attempt: u32) -> PathBuf {
    checked_run_path(stage_id, unit_id, attempt).unwrap_or_else(|error| panic!("{error}"))
}

fn checked_run_path(stage_id: &str, unit_id: &str, attempt: u32) -> Result<PathBuf> {
    unit_file_path(stage_id, unit_id, "checks", &format!("-{attempt}.json"))
}

pub fn load_check_run(
    work_dir: &Path,
    stage_id: &str,
    unit_id: &str,
    attempt: u32,
) -> Result<Option<CheckRun>> {
    let relative = checked_run_path(stage_id, unit_id, attempt)?;
    store_fs::read_json(work_dir, &relative, MAX_RECORD_BYTES as usize)
}

pub fn save_check_run(work_dir: &Path, stage_id: &str, run: &CheckRun) -> Result<()> {
    let relative = checked_run_path(stage_id, &run.unit_id, run.attempt)?;
    save_record(work_dir, &relative, run)
}

/// The relative path.
pub fn save_evidence(
    work_dir: &Path,
    stage_id: &str,
    unit_id: &str,
    evidence: &Evidence,
) -> Result<String> {
    let relative = unit_file_path(
        stage_id,
        unit_id,
        "evidence",
        &format!("-{}.json", evidence.attempt),
    )?;
    save_record(work_dir, &relative, evidence)?;
    Ok(relative.to_string_lossy().into_owned())
}

pub fn load_evidence(work_dir: &Path, relative: &str) -> Result<Option<Evidence>> {
    store_fs::read_json(work_dir, Path::new(relative), MAX_RECORD_BYTES as usize)
}

fn unit_file_path(stage_id: &str, unit_id: &str, dir: &str, suffix: &str) -> Result<PathBuf> {
    ensure!(queue::is_unit_id(unit_id), "invalid unit id {unit_id:?}");
    let stage = queue::stage_dir(Path::new(""), stage_id)?;
    Ok(stage.join(dir).join(format!("{unit_id}{suffix}")))
}

/// Replaced by rename: a full disk or a killed daemon leaves the old file
/// whole, never a torn record that fails every later read.
fn write_file(work_dir: &Path, relative: &Path, bytes: &[u8]) -> Result<PathBuf> {
    let root = store_fs::open_root(work_dir)?;
    let parent = relative.parent().expect("stage record has a parent");
    store_fs::create_dirs(&root, parent)?;
    store_fs::replace_file(&root, relative, bytes)?;
    Ok(work_dir.canonicalize()?.join(relative))
}

fn save_record<T: Serialize + ?Sized>(work_dir: &Path, relative: &Path, value: &T) -> Result<()> {
    let bytes = serde_json::to_vec(value)?;
    ensure!(
        bytes.len() <= MAX_RECORD_BYTES as usize,
        "{} exceeds {MAX_RECORD_BYTES} bytes",
        relative.display()
    );
    write_file(work_dir, relative, &bytes)?;
    Ok(())
}

pub fn tail(text: &str, max: usize) -> String {
    let start = text.ceil_char_boundary(text.len().saturating_sub(max));
    text[start..].to_owned()
}

pub fn native_report_tail(work_dir: &Path, stage_id: &str, invocation_id: &str) -> Option<String> {
    ids::validate_stage_id(stage_id).ok()?;
    ids::validate_invocation_id(invocation_id).ok()?;
    let relative = store::invocation_dir(Path::new(""), stage_id, invocation_id).join("report.md");
    // Open from the work root so every parent of the native report is checked.
    let root = work_dir.canonicalize().ok()?;
    let file = open_regular_no_follow(&root, relative.to_str()?, libc::O_RDONLY).ok()??;
    if file.metadata().ok()?.uid() != effective_uid() {
        return None;
    }
    let bytes = read_open_bounded(file, &relative, ids::MAX_RECORD_BYTES as usize).ok()?;
    let text = std::str::from_utf8(&bytes).ok()?;
    Some(tail(text, MAX_EXCERPT_BYTES))
}

pub fn claude_report_tail(transcript: &Path) -> Option<String> {
    const TAIL_BYTES: u64 = 512 * 1024;
    let mut file = open_read_no_follow(transcript).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    let start = meta.len().saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut bytes).ok()?;
    let rows = if start == 0 {
        &bytes[..]
    } else {
        &bytes[bytes.iter().position(|&b| b == b'\n')? + 1..]
    };
    let mut progress = AgentProgress::default();
    for line in rows.split(|&b| b == b'\n') {
        if let Ok(row) = serde_json::from_slice(line) {
            progress.observe(&row);
        }
    }
    progress
        .handback_report()
        .map(|report| tail(&report, MAX_EXCERPT_BYTES))
}

pub fn save_stray(work_dir: &Path, stage_id: &str, paths: &[String]) -> Result<()> {
    let relative = stray_path(Path::new(""), stage_id)?;
    save_record(work_dir, &relative, paths)
}

/// REAL in the skeleton: `<work_dir>/units/<stage-id>/stray.json`.
pub fn stray_path(work_dir: &Path, stage_id: &str) -> Result<PathBuf> {
    Ok(queue::stage_dir(work_dir, stage_id)?.join("stray.json"))
}

/// REAL in the skeleton: the stray paths the daemon listed (DP6), empty when
/// the file is absent. Reads a JSON array of strings without following symlinks
/// beneath the work directory, bounded by `MAX_RECORD_BYTES`. Stage
/// claude-units' watch prints them.
pub fn load_stray(work_dir: &Path, stage_id: &str) -> Result<Vec<String>> {
    let relative = stray_path(Path::new(""), stage_id)?;
    Ok(
        store_fs::read_json::<Vec<String>>(work_dir, &relative, MAX_RECORD_BYTES as usize)?
            .unwrap_or_default(),
    )
}

#[cfg(test)]
#[path = "attempt_stray_tests.rs"]
mod stray_tests;

#[cfg(test)]
#[path = "attempt_tests.rs"]
mod tests;
