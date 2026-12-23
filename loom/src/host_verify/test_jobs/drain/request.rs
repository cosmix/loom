//! One request of a stage's request directory: read through the directory's
//! handle, claimed once, queued, answered, and its name removed last.

use std::ffi::OsStr;
use std::fs::File;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use anyhow::{bail, ensure, Context, Result};
use chrono::{DateTime, Utc};
use nix::errno::Errno;
use nix::fcntl::{openat, AtFlags, OFlag};
use nix::sys::stat::{fstatat, Mode};

use super::super::queue::queue_test_job;
use super::super::wire::{self, ClaimNote, RequestFile};
use super::super::{dir, load_record, publish, tests_rel};
use super::super::{Claim, TestRequest, TestState, TestSubmission};
use super::listing::{age, remove_name, Entry};
use super::{warn_once, DrainReport};
use crate::fs::safe_fs::open_safely;
use crate::fs::safe_read::{
    effective_uid, is_not_found, read_open_bounded, single_link_regular_file,
};
use crate::fs::safe_replace::create_new::publish_new_in_dir;
use crate::host_verify::new_job_id;
use crate::host_verify::store::validate_job_id;
use crate::host_verify::store_fs::{create_dirs, open_root, FILE_MODE};
use crate::models::stage::Stage;

const MAX_CLAIM_BYTES: usize = 64;
const MAX_CLAIMED_PER_TICK: usize = 12;
const MAX_ACTED_PER_TICK: usize = 256;
const REQUEST_MAX_AGE: Duration = Duration::from_secs(10 * 60);
const EXPIRED: &str = "no daemon took it within 10 minutes; run the command again";

/// The open request directory of one admitted stage.
pub(super) struct Requests<'a> {
    pub(super) work_dir: &'a Path,
    pub(super) stage: &'a Stage,
    pub(super) dir: OwnedFd,
    pub(super) now: SystemTime,
}

enum Taken {
    Claimed,
    Refused,
    /// The name was withdrawn before it was read.
    Gone,
}

impl Requests<'_> {
    /// Oldest first, so a stream of new requests cannot starve one. An error
    /// means the directory cannot be written; the rest waits for a later tick.
    pub(super) fn take_all(&self, mut entries: Vec<Entry>, report: &mut DrainReport) -> Result<()> {
        entries.retain(|entry| entry.request_id().is_some());
        entries.sort_by(|a, b| (a.modified, &a.name).cmp(&(b.modified, &b.name)));
        let mut claimed = 0;
        for entry in entries.iter().take(MAX_ACTED_PER_TICK) {
            if claimed == MAX_CLAIMED_PER_TICK {
                break;
            }
            let Some(id) = entry.request_id() else {
                continue;
            };
            match self.take(id)? {
                Taken::Claimed => {
                    claimed += 1;
                    report.claimed += 1;
                }
                Taken::Refused => report.refused += 1,
                Taken::Gone => continue,
            }
            remove_name(&self.dir, &entry.name)?;
        }
        Ok(())
    }

    fn take(&self, id: &str) -> Result<Taken> {
        if self.note_exists(id)? {
            self.record(id, "this request id was already claimed");
            return Ok(Taken::Refused);
        }
        match self.queue(id) {
            Ok(None) => Ok(Taken::Gone),
            Ok(Some(job_id)) => {
                let note = ClaimNote {
                    stage_id: self.stage.id.clone(),
                    job_id,
                };
                publish::publish_claim(&self.dir, id, &note)?;
                Ok(Taken::Claimed)
            }
            Err(error) => {
                self.refuse(id, &format!("{error:#}"));
                Ok(Taken::Refused)
            }
        }
    }

    fn note_exists(&self, id: &str) -> Result<bool> {
        let name = wire::claimed_name(id);
        match fstatat(&self.dir, name.as_str(), AtFlags::AT_SYMLINK_NOFOLLOW) {
            Ok(_) => Ok(true),
            Err(Errno::ENOENT) => Ok(false),
            Err(error) => Err(error).with_context(|| format!("cannot inspect {name}")),
        }
    }

    /// Queue the job of request `id` and return its id; `None` when the
    /// request is gone. Every error is the reason of a refusal.
    fn queue(&self, id: &str) -> Result<Option<String>> {
        let Some((file, modified)) = self.read(id)? else {
            return Ok(None);
        };
        let job_id = self.claim(id, modified)?;
        let request = TestRequest {
            stage_id: self.stage.id.clone(),
            command: wire::command_line(&file.argv),
            dir: PathBuf::from(file.dir),
            timeout_secs: file.timeout_secs.unwrap_or(wire::DEFAULT_TIMEOUT_SECS),
            tag: None,
            exclusive: false,
        };
        let claim = Claim {
            request_id: Some(id),
            job_id: &job_id,
        };
        match queue_test_job(self.work_dir, &request, Some(&claim))? {
            TestSubmission::Queued { job_id } => Ok(Some(job_id)),
            TestSubmission::Refused(refusal) => bail!(refusal.reason),
        }
    }

    /// The request, checked on the descriptor it is read from. `O_NONBLOCK`
    /// keeps a FIFO from blocking the open, and the regular-file check comes
    /// before any read.
    fn read(&self, id: &str) -> Result<Option<(RequestFile, SystemTime)>> {
        let name = wire::request_name(id);
        let flags = OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC;
        let file = match openat(&self.dir, name.as_str(), flags, Mode::empty()) {
            Ok(fd) => File::from(fd),
            Err(Errno::ENOENT) => return Ok(None),
            Err(Errno::ELOOP) => bail!("the request is a symlink"),
            Err(error) => return Err(error).context("cannot open the request"),
        };
        single_link_regular_file(&file)?;
        let metadata = file.metadata().context("cannot inspect the request")?;
        ensure!(
            metadata.uid() == effective_uid(),
            "the request is owned by another user"
        );
        let modified = metadata
            .modified()
            .context("cannot read the request's age")?;
        if let Some(attempt) = self.stage.attempt_started_at {
            ensure!(
                DateTime::<Utc>::from(modified) >= attempt,
                "left by an earlier attempt of the stage"
            );
        }
        let bytes = read_open_bounded(file, Path::new(&name), wire::MAX_REQUEST_BYTES)?;
        let request: RequestFile =
            serde_json::from_slice(&bytes).context("the request is malformed")?;
        wire::check_request(&request).map_err(anyhow::Error::msg)?;
        Ok(Some((request, modified)))
    }

    /// The job id of request `id`: the one an earlier pass claimed, else a new
    /// one, on disk before this returns. A request or a claim older than 10
    /// minutes gives none unless its job exists.
    fn claim(&self, id: &str, modified: SystemTime) -> Result<String> {
        let claims = open_claims(self.work_dir, &self.stage.id)?;
        let found = find_claim(&claims, id)?;
        let mut expired = age(modified, self.now) > REQUEST_MAX_AGE;
        if let Some((job_id, claimed_at)) = &found {
            if load_record(self.work_dir, &self.stage.id, job_id)?.is_some() {
                return Ok(job_id.clone());
            }
            expired |= age(*claimed_at, self.now) > REQUEST_MAX_AGE;
        }
        ensure!(!expired, EXPIRED);
        if let Some((job_id, _)) = found {
            return Ok(job_id);
        }
        let job_id = new_job_id();
        if publish_new_in_dir(&claims, OsStr::new(id), job_id.as_bytes(), FILE_MODE)? {
            return Ok(job_id);
        }
        let (job_id, _) = find_claim(&claims, id)?.context("the request's claim vanished")?;
        Ok(job_id)
    }

    fn refuse(&self, id: &str, reason: &str) {
        self.record(id, reason);
        let result = dir::refused(TestState::Refused, reason);
        let answered = publish::answer(&self.dir, self.work_dir, &self.stage.id, id, &result, None);
        if let Err(error) = answered {
            warn_once(self.work_dir, &self.stage.id, "answer", &error);
        }
    }

    fn record(&self, id: &str, reason: &str) {
        dir::record_refusal(self.work_dir, &self.stage.id, Some(id), reason);
    }
}

fn open_claims(work_dir: &Path, stage_id: &str) -> Result<OwnedFd> {
    let rel = tests_rel(stage_id)?.join(wire::CLAIMS_DIR);
    let root = open_root(work_dir)?;
    create_dirs(&root, &rel)?;
    open_safely(
        root.as_raw_fd(),
        &rel,
        libc::O_DIRECTORY | libc::O_RDONLY,
        0,
    )
}

/// The job id a claim holds, and when it was claimed.
fn find_claim(claims: &OwnedFd, id: &str) -> Result<Option<(String, SystemTime)>> {
    let flags = libc::O_RDONLY | libc::O_NONBLOCK;
    let file = match open_safely(claims.as_raw_fd(), Path::new(id), flags, 0) {
        Ok(fd) => File::from(fd),
        Err(error) if is_not_found(&error) => return Ok(None),
        Err(error) => return Err(error.context("cannot open the request's claim")),
    };
    let claimed_at = file.metadata()?.modified()?;
    let bytes = read_open_bounded(file, Path::new(id), MAX_CLAIM_BYTES)?;
    let job_id = String::from_utf8(bytes).context("the request's claim is malformed")?;
    validate_job_id(&job_id)?;
    Ok(Some((job_id, claimed_at)))
}
