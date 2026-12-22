//! The verdict-wait lease: `loom stage verdict --wait` holds an exclusive
//! `flock` on `<scratch_dir>/verdict-wait.lock` for its whole run, and the
//! daemon probes it at verdict apply to decide whether the disputing session
//! is alive and waiting. The kernel drops a `flock` when its last holder
//! exits, so a dead session, or an idle one whose command has returned, can
//! never read as holding it.
//!
//! Every doubt in [`probe`] maps to "not held", which leads to today's
//! retirement of the session; nothing here fails closed the way
//! `daemon_state::inspect_lock` must.

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use std::fs::{File, Metadata, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::time::Duration;

use super::safe_read::effective_uid;
use super::stage_admission::flock_within;

pub(crate) const LEASE_FILE: &str = "verdict-wait.lock";

/// How long `acquire` waits for another holder to let go.
const ACQUIRE_WAIT: Duration = Duration::from_secs(2);
/// The record is one short JSON line; anything longer is not a lease record.
const MAX_RECORD_BYTES: u64 = 4096;
const RECORD_VERSION: u32 = 1;

/// One line of JSON naming the waiting stage and session. `pid` is
/// informational and never trusted.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct LeaseRecord {
    v: u32,
    stage_id: String,
    session_id: String,
    pid: u32,
}

/// Holds LOCK_EX on `<scratch_dir>/verdict-wait.lock` until dropped.
pub(crate) struct VerdictWaitLease {
    file: File,
}

impl VerdictWaitLease {
    /// Validate `scratch_dir` (relay::validate_session_dir with the current
    /// uid), open or create the lease file (O_RDWR | O_CREAT | O_NOFOLLOW |
    /// O_CLOEXEC, mode 0600), take LOCK_EX within 2 s, then truncate and
    /// write the record.
    pub(crate) fn acquire(
        scratch_dir: &Path,
        stage_id: &str,
        session_id: &str,
    ) -> Result<VerdictWaitLease> {
        crate::validation::validate_id(stage_id).context("invalid stage id for the lease")?;
        let uid = effective_uid();
        crate::relay::validate_session_dir(scratch_dir, session_id, uid)
            .context("the session scratch directory cannot hold the verdict-wait lease")?;
        let path = scratch_dir.join(LEASE_FILE);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&path)
            .with_context(|| format!("opening the verdict-wait lease {}", path.display()))?;
        let metadata = file
            .metadata()
            .context("inspecting the verdict-wait lease")?;
        if !is_trusted_lease_file(&metadata, uid) {
            bail!(
                "{} is not a regular, singly linked file owned by uid {uid}",
                path.display()
            );
        }
        file.set_permissions(std::fs::Permissions::from_mode(0o600))
            .context("restricting the verdict-wait lease to mode 0600")?;
        let fd = OwnedFd::from(file);
        flock_within(&fd, ACQUIRE_WAIT)
            .context("another `loom stage verdict --wait` of this session holds the lease")?;
        let mut lease = VerdictWaitLease {
            file: File::from(fd),
        };
        write_record(&mut lease.file, stage_id, session_id)?;
        Ok(lease)
    }
}

impl Drop for VerdictWaitLease {
    /// Unlocks the open file description itself: a child spawned on another
    /// thread holds a copy of the descriptor until its exec, so closing ours
    /// alone would leave the lease held until then.
    fn drop(&mut self) {
        // SAFETY: `file` owns a valid descriptor until it closes after this returns.
        unsafe { libc::flock(self.file.as_raw_fd(), libc::LOCK_UN) };
    }
}

fn write_record(file: &mut File, stage_id: &str, session_id: &str) -> Result<()> {
    let record = LeaseRecord {
        v: RECORD_VERSION,
        stage_id: stage_id.to_string(),
        session_id: session_id.to_string(),
        pid: std::process::id(),
    };
    let mut line = serde_json::to_vec(&record).context("encoding the verdict-wait record")?;
    line.push(b'\n');
    file.set_len(0)
        .context("truncating the verdict-wait lease")?;
    file.seek(SeekFrom::Start(0))
        .context("rewinding the verdict-wait lease")?;
    file.write_all(&line)
        .context("writing the verdict-wait record")?;
    file.flush().context("flushing the verdict-wait record")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LeaseProbe {
    /// A live process holds the lock and the record names this stage and session.
    Held,
    /// No file, or the lock was free.
    Free,
    /// Locked, but the record is missing, malformed or names another stage or session.
    Foreign,
    /// The directory or file failed a check, or the probe errored.
    Unreadable,
}

/// Whether a live `loom stage verdict --wait` of `session_id` on `stage_id`
/// holds the lease in `scratch_dir`. Takes no lock that outlives the call.
pub(crate) fn probe(scratch_dir: &Path, stage_id: &str, session_id: &str) -> LeaseProbe {
    let uid = effective_uid();
    if crate::relay::validate_session_dir(scratch_dir, session_id, uid).is_err() {
        return LeaseProbe::Unreadable;
    }
    // O_NONBLOCK keeps a FIFO planted at the lease path from blocking the
    // daemon; it has no effect on a regular file.
    let file = match OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC | libc::O_NONBLOCK)
        .open(scratch_dir.join(LEASE_FILE))
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return LeaseProbe::Free,
        Err(_) => return LeaseProbe::Unreadable,
    };
    match file.metadata() {
        Ok(metadata) if is_trusted_lease_file(&metadata, uid) => {}
        _ => return LeaseProbe::Unreadable,
    }
    // SAFETY: `file` owns a live descriptor and the flags are constants. A
    // shared probe that succeeds is released when `file` drops below.
    let result = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) };
    if result == 0 {
        return LeaseProbe::Free;
    }
    if std::io::Error::last_os_error().kind() != std::io::ErrorKind::WouldBlock {
        return LeaseProbe::Unreadable;
    }
    read_record_probe(file, stage_id, session_id)
}

fn read_record_probe(file: File, stage_id: &str, session_id: &str) -> LeaseProbe {
    let mut bytes = Vec::new();
    if file.take(MAX_RECORD_BYTES).read_to_end(&mut bytes).is_err() {
        return LeaseProbe::Unreadable;
    }
    match serde_json::from_slice::<LeaseRecord>(bytes.trim_ascii()) {
        Ok(record)
            if record.v == RECORD_VERSION
                && record.stage_id == stage_id
                && record.session_id == session_id =>
        {
            LeaseProbe::Held
        }
        _ => LeaseProbe::Foreign,
    }
}

/// A regular file with one link owned by `uid`. A hard link to another locked
/// file (the daemon's own `orchestrator.lock`, say) fails the link count.
fn is_trusted_lease_file(metadata: &Metadata, uid: u32) -> bool {
    metadata.file_type().is_file() && metadata.nlink() == 1 && metadata.uid() == uid
}

#[cfg(test)]
#[path = "verdict_wait_lease_tests.rs"]
mod tests;
