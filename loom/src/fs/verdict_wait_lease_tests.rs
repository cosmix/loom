use std::fs::{DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use super::{probe, LeaseProbe, VerdictWaitLease, LEASE_FILE};

const SESSION: &str = "session-lease-unit";

fn scratch_dir(tmp: &Path) -> PathBuf {
    let dir = tmp.join(SESSION);
    DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&dir)
        .unwrap();
    dir
}

#[test]
fn an_acquired_lease_probes_held() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    let _lease = VerdictWaitLease::acquire(&dir, "s1", SESSION).unwrap();

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Held);
}

#[test]
fn a_dropped_lease_probes_free() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    drop(VerdictWaitLease::acquire(&dir, "s1", SESSION).unwrap());

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Free);
}

/// The duplicate stands for the copy a child spawned on another thread holds
/// from its fork until its exec.
#[test]
fn a_dropped_lease_probes_free_while_a_copy_of_its_descriptor_is_open() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    let lease = VerdictWaitLease::acquire(&dir, "s1", SESSION).unwrap();
    let _copy = lease.file.try_clone().unwrap();
    drop(lease);

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Free);
}

#[test]
fn a_missing_lease_file_probes_free() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Free);
}

#[test]
fn a_lease_held_for_another_stage_is_foreign() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    let _lease = VerdictWaitLease::acquire(&dir, "s2", SESSION).unwrap();

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Foreign);
}

#[test]
fn a_locked_file_naming_another_session_is_foreign() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    let mut holder = OpenOptions::new()
        .read(true)
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(dir.join(LEASE_FILE))
        .unwrap();
    holder
        .write_all(b"{\"v\":1,\"stage_id\":\"s1\",\"session_id\":\"other\",\"pid\":1}\n")
        .unwrap();
    // SAFETY: `holder` owns a valid open descriptor for the length of the call.
    let locked = unsafe { libc::flock(holder.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    assert_eq!(locked, 0);

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Foreign);
}

#[test]
fn a_hard_linked_lease_file_is_never_held() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    let _lease = VerdictWaitLease::acquire(&dir, "s1", SESSION).unwrap();
    std::fs::hard_link(dir.join(LEASE_FILE), tmp.path().join("second-name")).unwrap();

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Unreadable);
}

#[test]
fn a_scratch_dir_with_mode_0755_is_unreadable() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    let _lease = VerdictWaitLease::acquire(&dir, "s1", SESSION).unwrap();
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(probe(&dir, "s1", SESSION), LeaseProbe::Unreadable);
}

#[test]
fn a_second_acquire_while_held_is_refused() {
    let tmp = TempDir::new().unwrap();
    let dir = scratch_dir(tmp.path());
    let _lease = VerdictWaitLease::acquire(&dir, "s1", SESSION).unwrap();

    let error = VerdictWaitLease::acquire(&dir, "s1", SESSION)
        .err()
        .expect("the lease is already held");
    assert!(
        format!("{error:#}").contains("holds the lease"),
        "{error:#}"
    );
}
