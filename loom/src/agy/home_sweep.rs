//! The sweep of stale agy runs. It decides from the leases alone, which no
//! boundary reaches: a file inside a run directory is model-writable (the
//! macOS boundary allows writes below it) and is never read here.
use std::ffi::OsString;
use std::io::Read;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use nix::errno::Errno;
use nix::fcntl::{openat, AtFlags, OFlag};
use nix::sys::stat::{fstat, fstatat, Mode, SFlag};

use super::{
    discard, own_pid_namespace, BOUNDARY_FILE, LEASES_DIR, OWNER_FILE, RUNS_DIR, SPAWN_FILE,
    UNKNOWN,
};
use crate::fs::no_follow_tree::{entries, kind, open_directory};
use crate::native_worker::boundary::private_fs::walk;
use crate::native_worker::boundary::{verify_quiescent, Quiescence};
use crate::native_worker::model::BoundaryIdentity;

/// A lease without a readable owner, or a run directory without a lease,
/// younger than this may belong to a create in progress.
const GRACE: Duration = Duration::from_secs(600);
/// More than any owner line or boundary identity holds.
const LEASE_FILE_MAX: u64 = 64 * 1024;

/// What the sweep knows about this process and host.
struct Host {
    pid_namespace: String,
    boot_id: Option<String>,
    now: SystemTime,
}

/// A parsed owner line: `<pid> <start> <pidns> <boot id>`.
struct Owner {
    pid: u32,
    start: Option<u64>,
    pid_namespace: String,
    boot_id: String,
}

/// Reclaims stale runs below `agy_root` and returns how many. A lease is
/// kept while its owner may still run (another pid namespace, or the
/// recorded pid with its recorded start time) or while a create may be in
/// progress; for a gone owner the run is reclaimed when it never began to
/// spawn, when the host rebooted since, or when its recorded boundary is
/// proven released. A run directory with no lease is removed once it is
/// [`GRACE`] old. A missing agy root is `Ok(0)` and nothing is created.
pub(crate) fn sweep_runs_in(agy_root: &Path) -> Result<usize> {
    let root = match walk(agy_root) {
        Ok(root) => root,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error).with_context(|| format!("open {}", agy_root.display())),
    };
    let host = Host {
        pid_namespace: own_pid_namespace(),
        boot_id: crate::process::boot_id::os_boot_id().ok(),
        now: SystemTime::now(),
    };
    let leases = names_in(root.as_fd(), LEASES_DIR)?;
    let mut reclaimed = 0;
    for id in leases.iter().filter_map(|name| run_id(name)) {
        if judge_lease(agy_root, id, &host) && reclaim(agy_root, id) {
            reclaimed += 1;
        }
    }
    Ok(reclaimed + sweep_unleased(agy_root, root.as_fd(), &host)?)
}

/// Whether the lease holds no spawn marker. Only a missing marker counts:
/// any other error leaves the spawn unknown, and an unknown spawn keeps the
/// run.
pub(super) fn spawn_unmarked(lease: BorrowedFd<'_>) -> bool {
    matches!(
        fstatat(lease, SPAWN_FILE, AtFlags::AT_SYMLINK_NOFOLLOW),
        Err(Errno::ENOENT)
    )
}

/// `name` when it is a valid invocation id.
fn run_id(name: &OsString) -> Option<&str> {
    let name = name.to_str()?;
    crate::native_worker::ids::validate_invocation_id(name)
        .is_ok()
        .then_some(name)
}

/// The entries of `root/name`, none when it is missing.
fn names_in(root: BorrowedFd<'_>, name: &str) -> Result<Vec<OsString>> {
    match open_directory(root, name) {
        Ok(mut directory) => entries(&mut directory).with_context(|| format!("list {name}")),
        Err(Errno::ENOENT) => Ok(Vec::new()),
        Err(error) => Err(error).with_context(|| format!("open {name}")),
    }
}

/// Whether the lease of `id` proves its run stale. A lease that cannot be
/// read is kept.
fn judge_lease(agy_root: &Path, id: &str, host: &Host) -> bool {
    let lease = match walk(&agy_root.join(LEASES_DIR).join(id)) {
        Ok(lease) => lease,
        Err(error) => {
            tracing::warn!("agy run {id} kept: its lease cannot be opened ({error})");
            return false;
        }
    };
    let owner = read_small(lease.as_fd(), OWNER_FILE).and_then(|text| parse_owner(&text));
    match &owner {
        Some(owner) if owner_may_run(owner, host) => return false,
        None if younger_than_grace(fstat(&lease).ok(), host) => return false,
        _ => {}
    }
    if spawn_unmarked(lease.as_fd()) {
        return true;
    }
    let recorded_boot = owner.as_ref().map(|owner| owner.boot_id.as_str());
    if let (Some(recorded), Some(current)) = (recorded_boot, host.boot_id.as_deref()) {
        if recorded != UNKNOWN && recorded != current {
            return true;
        }
    }
    released(lease.as_fd(), id)
}

/// Whether the recorded owner may still be running: it lives in another
/// pid namespace (whose pids this process cannot check), or its pid runs
/// with the recorded start time (any start when none was recorded).
fn owner_may_run(owner: &Owner, host: &Host) -> bool {
    if owner.pid_namespace != UNKNOWN && owner.pid_namespace != host.pid_namespace {
        return true;
    }
    match owner.start {
        Some(start) => crate::process::process_start_time(owner.pid) == Some(start),
        None => crate::process::is_process_alive(owner.pid),
    }
}

/// Whether the lease's recorded boundary is proven stopped; logs why not.
fn released(lease: BorrowedFd<'_>, id: &str) -> bool {
    let identity = read_small(lease, BOUNDARY_FILE)
        .and_then(|text| serde_json::from_str::<BoundaryIdentity>(&text).ok());
    let Some(identity) = identity else {
        tracing::warn!(
            "agy run {id} kept: boundary identity was not recorded; kept until the next boot"
        );
        return false;
    };
    match verify_quiescent(&identity) {
        Quiescence::Released => true,
        Quiescence::Unverified(reason) => {
            tracing::warn!("agy run {id} kept: its boundary is not proven stopped ({reason})");
            false
        }
    }
}

/// Removes the run directory of `id` and then its lease; logs a failure.
fn reclaim(agy_root: &Path, id: &str) -> bool {
    match discard(agy_root, id) {
        Ok(()) => true,
        Err(error) => {
            tracing::warn!("agy run {id} kept: reclaiming it failed ({error:#})");
            false
        }
    }
}

/// Removes each run directory with no lease once it is [`GRACE`] old: a
/// create writes the lease first and a removal drops it last, so such a
/// directory is an interrupted removal.
fn sweep_unleased(agy_root: &Path, root: BorrowedFd<'_>, host: &Host) -> Result<usize> {
    let runs = names_in(root, RUNS_DIR)?;
    let mut removed = 0;
    for id in runs.iter().filter_map(|name| run_id(name)) {
        let at = |dir: &str| fstatat(root, &Path::new(dir).join(id), AtFlags::AT_SYMLINK_NOFOLLOW);
        // Only a missing lease makes a run unleased; an error that leaves the
        // lease unknown keeps the run, and so does a run that cannot be read.
        if !matches!(at(LEASES_DIR), Err(Errno::ENOENT)) {
            continue;
        }
        match at(RUNS_DIR) {
            Ok(run) if !younger_than_grace(Some(run), host) => {}
            _ => continue,
        }
        if reclaim(agy_root, id) {
            removed += 1;
        }
    }
    Ok(removed)
}

/// Whether `status` was modified less than [`GRACE`] ago (or in the
/// future). An unknown status is not young.
fn younger_than_grace(status: Option<libc::stat>, host: &Host) -> bool {
    let Some(status) = status else {
        return false;
    };
    let Ok(seconds) = u64::try_from(status.st_mtime) else {
        return false;
    };
    let modified = UNIX_EPOCH + Duration::from_secs(seconds);
    host.now
        .duration_since(modified)
        .map_or(true, |age| age < GRACE)
}

/// The text of the regular file `name` in `dir`, opened without following a
/// link, when it is at most [`LEASE_FILE_MAX`] bytes.
fn read_small(dir: BorrowedFd<'_>, name: &str) -> Option<String> {
    let flags = OFlag::O_RDONLY | OFlag::O_NOFOLLOW | OFlag::O_NONBLOCK | OFlag::O_CLOEXEC;
    let file: OwnedFd = openat(dir, name, flags, Mode::empty()).ok()?;
    let status = fstat(&file).ok()?;
    let size = u64::try_from(status.st_size).ok()?;
    if kind(status.st_mode) != SFlag::S_IFREG || size > LEASE_FILE_MAX {
        return None;
    }
    let mut text = String::new();
    std::fs::File::from(file)
        .take(LEASE_FILE_MAX)
        .read_to_string(&mut text)
        .ok()?;
    Some(text)
}

/// Parses `<pid> <start> <pidns> <boot id>`; `start` may be `-`.
fn parse_owner(text: &str) -> Option<Owner> {
    let fields: Vec<&str> = text.split_whitespace().collect();
    let [pid, start, pid_namespace, boot_id] = fields.as_slice() else {
        return None;
    };
    let start = match *start {
        UNKNOWN => None,
        start => Some(start.parse().ok()?),
    };
    Some(Owner {
        pid: pid.parse().ok()?,
        start,
        pid_namespace: (*pid_namespace).to_string(),
        boot_id: (*boot_id).to_string(),
    })
}
