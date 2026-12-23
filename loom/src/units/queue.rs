//! The stage's unit queue file (common.md SK3): one file per stage, written by the daemon only.

use std::os::fd::{AsRawFd, OwnedFd};
use std::path::Path;

use anyhow::{ensure, Context, Result};
use chrono::{DateTime, Utc};
use nix::errno::Errno;
use nix::unistd::{unlinkat, UnlinkatFlags};
use serde::{Deserialize, Serialize};

use crate::fs::safe_fs;
use crate::fs::safe_read::{is_not_found, list_dir_no_follow, EntryKind};
use crate::host_verify::store_fs;
use crate::models::stage::units::Lane;
use crate::models::stage::AcceptanceCriterion;
use crate::planning::kinds::is_slug_chars;
use crate::validation::validate_stage_id;

#[path = "queue_fs.rs"]
mod fs;

pub(super) use fs::with_lock;
pub use fs::{stage_dir, units_dir};

pub const QUEUE_VERSION: u32 = 1;
pub const MAX_QUEUE_BYTES: u64 = 1_048_576;
/// Seconds after the first refusal of a native start from which the entry no
/// longer counts as moving: the watch reports it and a fix request may take it over.
pub const REFUSED_GRACE_SECS: i64 = 60;

const MAX_UNIT_ID_BYTES: usize = 64;
/// What [`pending_writers`] names when the queue cannot be read, so that an
/// unreadable queue holds the gate.
const UNREADABLE_QUEUE: &str = "<unreadable queue>";
const STRAY_FILE: &str = "stray.json";
/// The directories of a stage's unit records; each holds files only.
const RECORD_DIRS: [&str; 5] = ["admitted", "claimed", "attempts", "checks", "evidence"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UnitKind {
    Implement,
    Review,
    Fix,
    Lead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum UnitState {
    Waiting,
    Admitted,
    Started,
    Ended,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Verdict {
    Checking,
    /// The check failed once and has not been confirmed by a rerun yet.
    Unconfirmed,
    Passed,
    Exhausted,
    /// Another writer overlapped the check's rerun three times: the entry holds
    /// the gate until the stage session takes it over with a fix request.
    Undecided,
}

/// How one finished attempt ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AttemptEnd {
    Passed,
    OwnFailure,
    Throttled,
    Lost,
}

/// Who runs the current attempt.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub enum Worker {
    Claude {
        agent_id: String,
    },
    Native {
        invocation_id: String,
    },
    /// A claimed Claude spawn whose start row could not be tied to this unit (item CU3 of common.md).
    Unbound {
        agent_type: String,
        since: DateTime<Utc>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttemptRecord {
    pub attempt: u32,
    pub lane: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    pub ended_at: DateTime<Utc>,
    pub end: AttemptEnd,
    /// Path of the evidence file under the work directory, when one was kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
}

/// Why the daemon cannot move an entry on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartRefusal {
    /// The first refusal of the current run of refusals.
    pub since: DateTime<Utc>,
    /// The newest refusal's text, as the session reads it.
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueEntry {
    pub id: String,
    pub kind: UnitKind,
    /// It serialises as the lane's one spelling, for example "haiku".
    pub lane: Lane,
    /// Claude entries: the agent type to spawn. Review entries: "loom-code-reviewer".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent_type: Option<String>,
    /// Absent for a review entry: the guard's reviewer pin decides at spawn time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// Path the worker is told to read: the unit's brief, or the attempt brief.
    pub brief: String,
    /// The unit's own brief, as the plan names it. Never changes.
    pub plan_brief: String,
    pub after: Vec<String>,
    pub owns: Vec<String>,
    /// The unit's check commands, each in string or map form.
    pub check: Vec<AcceptanceCriterion>,
    /// Review entries: the files to review; None is an unscoped round.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<Vec<String>>,
    pub mechanical: bool,
    pub open_design: bool,
    pub attempt: u32,
    pub same_rung_requeues: u8,
    pub state: UnitState,
    pub held: bool,
    /// When the entry first had everything but room.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ready_since: Option<DateTime<Utc>>,
    /// Why the entry stands still for a reason outside the queue: its native start
    /// is refused or its brief cannot be read, the stage's unit-claims record cannot
    /// be read, (state Started) its native worker ended and its processes are not
    /// proven stopped, or (state Ended, its check open) its check run cannot be
    /// read. Cleared when the reason is gone or the worker started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refused: Option<StartRefusal>,
    /// When the worker started; for a native entry in Admitted, when its start was
    /// decided, which is before its invocation is created.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worker: Option<Worker>,
    /// Set in state Ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    pub attempts: Vec<AttemptRecord>,
}

impl QueueEntry {
    /// Implement, fix and lead entries write the tree; review entries do not.
    pub fn is_writer(&self) -> bool {
        self.kind != UnitKind::Review
    }

    /// Waiting, admitted or started; or ended with verdict Checking, Unconfirmed or Undecided.
    pub fn is_pending(&self) -> bool {
        match self.state {
            UnitState::Waiting | UnitState::Admitted | UnitState::Started => true,
            UnitState::Ended => matches!(
                self.verdict,
                Some(Verdict::Checking | Verdict::Unconfirmed | Verdict::Undecided)
            ),
        }
    }

    /// The text of a refusal that has stood for longer than `REFUSED_GRACE_SECS`
    /// at `now`: such an entry no longer counts as moving (SK3).
    pub fn expired_refusal(&self, now: DateTime<Utc>) -> Option<&str> {
        let refusal = self.refused.as_ref()?;
        let grace = chrono::Duration::seconds(REFUSED_GRACE_SECS);
        (now - refusal.since > grace).then_some(refusal.text.as_str())
    }

    /// Admitted or started: the entry counts against its provider's working limit.
    pub fn holds_slot(&self) -> bool {
        matches!(self.state, UnitState::Admitted | UnitState::Started)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnitQueue {
    pub v: u32,
    pub stage_id: String,
    pub unscoped_review_queued: bool,
    /// Set when every writer entry has passed and no review entry is out;
    /// cleared by whoever adds or takes over a writer entry afterwards.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drained_at: Option<DateTime<Utc>>,
    pub units: Vec<QueueEntry>,
}

impl UnitQueue {
    fn empty(stage_id: &str) -> Self {
        Self {
            v: QUEUE_VERSION,
            stage_id: stage_id.to_owned(),
            unscoped_review_queued: false,
            drained_at: None,
            units: Vec::new(),
        }
    }
}

/// A unit id matches `^[a-z0-9][a-z0-9-]*$` and is at most 64 bytes. Called before an id enters a path.
pub fn is_unit_id(value: &str) -> bool {
    value.len() <= MAX_UNIT_ID_BYTES && is_slug_chars(value)
}

/// The stage's queue, or `None` when it has no queue file. Creates nothing.
pub fn load(work_dir: &Path, stage_id: &str) -> Result<Option<UnitQueue>> {
    let rel = fs::queue_rel(stage_id)?;
    read_queue(work_dir, stage_id, &rel).with_context(|| {
        format!(
            "cannot read the unit queue {}",
            work_dir.join(&rel).display()
        )
    })
}

fn read_queue(work_dir: &Path, stage_id: &str, rel: &Path) -> Result<Option<UnitQueue>> {
    let Some(queue) = store_fs::read_json::<UnitQueue>(work_dir, rel, MAX_QUEUE_BYTES as usize)?
    else {
        return Ok(None);
    };
    ensure!(
        queue.v == QUEUE_VERSION,
        "it has version {}, expected {QUEUE_VERSION}",
        queue.v
    );
    ensure!(
        queue.stage_id == stage_id,
        "it names stage '{}', expected '{stage_id}'",
        queue.stage_id
    );
    Ok(Some(queue))
}

/// Locks the stage's queue, loads it (an empty queue when the file is absent),
/// runs `f` and saves. The lock is held across `f`, so two updates never
/// interleave a read and a write. An error of `f` leaves the file as it was.
pub fn update<T>(
    work_dir: &Path,
    stage_id: &str,
    f: impl FnOnce(&mut UnitQueue) -> Result<T>,
) -> Result<T> {
    let rel = fs::queue_rel(stage_id)?;
    with_lock(work_dir, &fs::lock_rel(stage_id)?, |root| {
        let mut queue = load(work_dir, stage_id)?.unwrap_or_else(|| UnitQueue::empty(stage_id));
        let value = f(&mut queue)?;
        let mut bytes = serde_json::to_vec_pretty(&queue)?;
        bytes.push(b'\n');
        ensure!(
            bytes.len() as u64 <= MAX_QUEUE_BYTES,
            "the unit queue {} would hold {} bytes, more than {MAX_QUEUE_BYTES}",
            work_dir.join(&rel).display(),
            bytes.len()
        );
        store_fs::replace_file(root, &rel, &bytes)?;
        Ok(value)
    })
}

/// Ids of the pending writer entries; empty when the stage has no queue file.
/// A queue that cannot be read gives one id that is no unit's.
pub fn pending_writers(work_dir: &Path, stage_id: &str) -> Vec<String> {
    match load(work_dir, stage_id) {
        Ok(None) => Vec::new(),
        Ok(Some(queue)) => queue
            .units
            .into_iter()
            .filter(|entry| entry.is_writer() && entry.is_pending())
            .map(|entry| entry.id)
            .collect(),
        Err(_) => vec![UNREADABLE_QUEUE.to_owned()],
    }
}

/// Stage ids that have a queue file under this work directory, sorted.
pub fn stages(work_dir: &Path) -> Vec<String> {
    list_stages(work_dir).unwrap_or_default()
}

fn list_stages(work_dir: &Path) -> Result<Vec<String>> {
    let root = store_fs::open_root(work_dir)?;
    let mut stages: Vec<String> = list_dir_no_follow(&root, fs::units_rel())?
        .into_iter()
        .filter(|(_, kind)| *kind == EntryKind::Directory)
        .filter_map(|(name, _)| name.into_string().ok())
        .filter(|name| validate_stage_id(name).is_ok() && holds_queue(&root, name))
        .collect();
    stages.sort();
    Ok(stages)
}

fn holds_queue(root: &OwnedFd, stage_id: &str) -> bool {
    fs::stage_rel(stage_id)
        .and_then(|rel| list_dir_no_follow(root, &rel))
        .is_ok_and(|entries| {
            entries
                .iter()
                .any(|(name, kind)| name == fs::QUEUE_FILE && *kind == EntryKind::File)
        })
}

/// Removes the stage's queue file, its token directories (`admitted/`, `claimed/`),
/// `attempts/`, `checks/`, `evidence/` and `stray.json`, beneath the work
/// directory without following a symlink, under the queue's own lock. Absent
/// files are no error. Called by `loom stage reset`, by `loom stage retry` and
/// when a stage gets a new worktree, each under the stage admission lock: a new
/// stage attempt starts from a new queue.
pub fn discard(work_dir: &Path, stage_id: &str) -> Result<()> {
    let rel = fs::stage_rel(stage_id)?;
    // Looked up before the lock: taking it would create the directory of a
    // stage that never had a queue.
    let Some(stage) = open_stage(work_dir, &rel)? else {
        return Ok(());
    };
    with_lock(work_dir, &fs::lock_rel(stage_id)?, |_| {
        for name in [fs::QUEUE_FILE, STRAY_FILE] {
            match unlinkat(&stage, name, UnlinkatFlags::NoRemoveDir) {
                Ok(()) | Err(Errno::ENOENT) => {}
                Err(error) => {
                    return Err(error)
                        .with_context(|| format!("cannot remove {}", rel.join(name).display()))
                }
            }
        }
        for name in RECORD_DIRS {
            match store_fs::remove_job_dir(&stage, name) {
                Err(error) if !is_not_found(&error) => {
                    return Err(error.context(format!("cannot remove {}", rel.join(name).display())))
                }
                _ => {}
            }
        }
        Ok(())
    })
}

/// A no-follow descriptor of the stage's unit directory; `None` when it or the
/// work directory is absent.
fn open_stage(work_dir: &Path, rel: &Path) -> Result<Option<OwnedFd>> {
    let flags = libc::O_DIRECTORY | libc::O_RDONLY;
    let opened = store_fs::open_root(work_dir)
        .and_then(|root| safe_fs::open_safely(root.as_raw_fd(), rel, flags, 0));
    match opened {
        Ok(stage) => Ok(Some(stage)),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(error.context(format!("refusing unsafe path {}", rel.display()))),
    }
}

#[cfg(test)]
#[path = "queue_tests.rs"]
mod tests;
