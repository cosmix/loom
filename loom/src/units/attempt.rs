use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::host_verify::store_fs;
use crate::units::queue::{self, AttemptEnd, QueueEntry};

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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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

/// Relative to the work dir.
pub fn check_run_path(_stage_id: &str, _unit_id: &str, _attempt: u32) -> PathBuf {
    todo!("replaced by stage dispatch")
}

pub fn load_check_run(
    _work_dir: &Path,
    _stage_id: &str,
    _unit_id: &str,
    _attempt: u32,
) -> Result<Option<CheckRun>> {
    todo!("replaced by stage dispatch")
}

pub fn save_check_run(_work_dir: &Path, _stage_id: &str, _run: &CheckRun) -> Result<()> {
    todo!("replaced by stage dispatch")
}

/// The relative path.
pub fn save_evidence(
    _work_dir: &Path,
    _stage_id: &str,
    _unit_id: &str,
    _evidence: &Evidence,
) -> Result<String> {
    todo!("replaced by stage dispatch")
}

pub fn load_evidence(_work_dir: &Path, _relative: &str) -> Result<Option<Evidence>> {
    todo!("replaced by stage dispatch")
}

pub fn tail(_text: &str, _max: usize) -> String {
    todo!("replaced by stage dispatch")
}

pub fn write_attempt_brief(
    _work_dir: &Path,
    _worktree: &Path,
    _stage_id: &str,
    _entry: &QueueEntry,
) -> Result<PathBuf> {
    todo!("replaced by stage dispatch")
}

pub fn write_fix_brief(
    _work_dir: &Path,
    _stage_id: &str,
    _unit_id: &str,
    _bytes: &[u8],
) -> Result<PathBuf> {
    todo!("replaced by stage dispatch")
}

pub fn write_review_brief(
    _work_dir: &Path,
    _stage_id: &str,
    _brief: &ReviewBrief,
) -> Result<PathBuf> {
    todo!("replaced by stage dispatch")
}

/// The bytes a native start reads and the absolute path it is shown under.
pub fn start_brief(
    _work_dir: &Path,
    _worktree: &Path,
    _entry: &QueueEntry,
) -> Result<(Vec<u8>, PathBuf)> {
    todo!("replaced by stage dispatch")
}

pub fn native_report_tail(
    _work_dir: &Path,
    _stage_id: &str,
    _invocation_id: &str,
) -> Option<String> {
    todo!("replaced by stage dispatch")
}

pub fn claude_report_tail(_transcript: &Path) -> Option<String> {
    todo!("replaced by stage dispatch")
}

pub fn save_stray(_work_dir: &Path, _stage_id: &str, _paths: &[String]) -> Result<()> {
    todo!("replaced by stage dispatch")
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
