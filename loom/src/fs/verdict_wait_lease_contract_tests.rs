//! Contracts for probing the verdict-wait lease: only a live flock on the
//! session's own lease file reads as held, never the record a crashed wait
//! left behind, and never a lock reached through a symlink.

use std::fs::{DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::fs::verdict_wait_lease::{probe, LeaseProbe, LEASE_FILE};

const SESSION: &str = "session-lease-contract";

fn record() -> String {
    format!("{{\"v\":1,\"stage_id\":\"s1\",\"session_id\":\"{SESSION}\",\"pid\":1}}\n")
}

/// `<tmp>/<session-id>`, mode 0700, as the session's scratch directory.
fn scratch_dir(tmp: &Path) -> PathBuf {
    let dir = tmp.join(SESSION);
    DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&dir)
        .unwrap();
    dir
}

fn write_record(path: &Path) -> std::fs::File {
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(record().as_bytes()).unwrap();
    file.flush().unwrap();
    file
}

#[test]
fn a_lease_file_without_a_live_holder_reads_free() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    let file = write_record(&dir.join(LEASE_FILE));
    drop(file);

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Free);
}

#[test]
fn a_symlinked_lease_file_is_never_held() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    let other = tmp.path().join("other.lock");
    let holder = write_record(&other);
    // SAFETY: `holder` owns a valid open descriptor for the length of the call.
    let locked = unsafe { libc::flock(holder.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    assert_eq!(locked, 0, "the test must hold the lock on the link target");
    std::os::unix::fs::symlink(&other, dir.join(LEASE_FILE)).unwrap();

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Unreadable);
    drop(holder);
}
