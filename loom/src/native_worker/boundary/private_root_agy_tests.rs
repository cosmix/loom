//! Removing and reclaiming an agy run root `<agy root>/runs/<invocation>`:
//! removed after a proven release with nothing in it read, kept otherwise,
//! and a `runs/<invocation>` outside an agy root refused. Fixture files only.
use std::fs;
use std::path::{Path, PathBuf};

use super::{reclaim_into, remove};
use crate::native_worker::boundary::Quiescence;
use crate::native_worker::model::MacIdentity;
use crate::process::sandbox_probe::require_directory_owners;
use crate::test_private_dirs::{create_dirs, private_tempdir};

const INVOCATION: &str = "inv-0123456789abcdef0123456789abcdef";
const ROLLOUT: &str = "codex-home/sessions/rollout-2026-11-21T10-00-00-thread-a.jsonl";

/// A canonical temp directory holding `<parent>/runs/<INVOCATION>` with a
/// rollout-shaped file and the agy state directory; returns the run root.
fn run_root(parent: &str) -> (tempfile::TempDir, PathBuf, PathBuf) {
    let dir = private_tempdir();
    let base = dir.path().canonicalize().expect("a canonical temp dir");
    let root = base.join(parent).join("runs").join(INVOCATION);
    let rollout = root.join(ROLLOUT);
    create_dirs(rollout.parent().expect("a parent")).expect("the sessions tree");
    create_dirs(&root.join(".gemini/antigravity-cli")).expect("the agy state directory");
    fs::write(&rollout, "{\"type\":\"session_meta\"}\n").expect("a rollout");
    (dir, base, root)
}

fn identity(scratch_root: &Path) -> MacIdentity {
    MacIdentity {
        invocation: INVOCATION.into(),
        session: 1,
        leader_start: "0".into(),
        boot_id: "boot".into(),
        scratch_root: scratch_root.to_path_buf(),
    }
}

#[test]
fn remove_deletes_an_agy_run_root_and_keeps_its_parent() {
    require_directory_owners!("remove_deletes_an_agy_run_root_and_keeps_its_parent");
    let (_dir, base, root) = run_root("agy");
    remove(&root, INVOCATION).expect("an agy run root is removed");
    assert!(fs::symlink_metadata(&root).is_err(), "the run root is gone");
    assert!(base.join("agy/runs").is_dir(), "the runs directory stays");
    remove(&root, INVOCATION).expect("already gone is success");
}

#[test]
fn reclaim_removes_a_released_agy_run_root_and_moves_no_rollout() {
    require_directory_owners!("reclaim_removes_a_released_agy_run_root_and_moves_no_rollout");
    let (_dir, base, root) = run_root("agy");
    let host = base.join("host-sessions");
    create_dirs(&host).expect("a host sessions tree");
    let released = reclaim_into(Some(&identity(&root)), Quiescence::Released, Some(&host));
    assert_eq!(released, Ok(Quiescence::Released));
    assert!(
        fs::symlink_metadata(&root).is_err(),
        "removed after Released"
    );
    let moved = fs::read_dir(&host).expect("the host tree").count();
    assert_eq!(moved, 0, "no rollout leaves an agy run root");
}

/// Refused before any directory is opened, so it runs in every sandbox.
#[test]
fn a_runs_root_outside_an_agy_root_is_refused() {
    let (_dir, base, root) = run_root("other");
    let error = remove(&root, INVOCATION).expect_err("not an agy root");
    assert_eq!(error.kind(), std::io::ErrorKind::InvalidInput, "{error}");
    let host = base.join("host-sessions");
    create_dirs(&host).expect("a host sessions tree");
    let verdict = reclaim_into(Some(&identity(&root)), Quiescence::Released, Some(&host));
    let why = verdict.expect_err("reclaim refuses the root too");
    assert!(why.contains("could not be removed"), "{why}");
    assert!(root.join(ROLLOUT).exists(), "the refused root is untouched");
    let moved = fs::read_dir(&host).expect("the host tree").count();
    assert_eq!(moved, 0, "nothing is moved out of a refused root");
}

/// Kept without opening any directory, so it runs in every sandbox.
#[test]
fn reclaim_keeps_an_unreleased_agy_run_root() {
    let (_dir, base, root) = run_root("agy");
    let host = base.join("host-sessions");
    create_dirs(&host).expect("a host sessions tree");
    let unverified = Quiescence::Unverified("a member remains".into());
    let verdict = reclaim_into(Some(&identity(&root)), unverified.clone(), Some(&host));
    assert_eq!(verdict, Ok(unverified));
    assert!(root.join(ROLLOUT).exists(), "the unreleased root is kept");
    let moved = fs::read_dir(&host).expect("the host tree").count();
    assert_eq!(moved, 0, "nothing is moved out of an unreleased root");
}
