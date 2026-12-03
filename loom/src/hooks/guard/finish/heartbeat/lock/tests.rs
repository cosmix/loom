use super::*;
use std::os::unix::fs::{symlink, PermissionsExt};

fn context() -> Context<'static> {
    Context::for_test(&[], serde_json::Value::Null)
}

#[test]
fn publication_after_empty_lock_recovery_backs_off_from_successor() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("lock");
    let abandoned_creator = dir.join("owner.1.1.2");
    mkdir(&dir).unwrap();
    recover(&context(), &dir, 0);
    assert!(!dir.exists());
    assert!(!publish(&dir, &abandoned_creator));

    let successor = Lock::acquire(&context(), &dir).unwrap();
    assert!(!publish(&dir, &abandoned_creator));
    assert!(successor.owner.is_dir());
    assert!(!abandoned_creator.exists());
    assert_eq!(
        fs::metadata(&dir).unwrap().permissions().mode() & 0o777,
        0o700
    );
    assert_eq!(
        fs::metadata(&successor.owner).unwrap().permissions().mode() & 0o777,
        0o700
    );
    drop(successor);
    assert!(!dir.exists());
    assert!(Lock::acquire(&context(), &dir).is_some());
}

#[test]
fn delayed_release_and_recovery_cannot_remove_a_successor() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("lock");
    let former = Lock::acquire(&context(), &dir).unwrap();
    fs::remove_dir(&former.owner).unwrap();
    fs::remove_dir(&dir).unwrap();
    let successor = Lock::acquire(&context(), &dir).unwrap();
    assert_ne!(former.owner, successor.owner);
    let _ = fs::remove_dir(&former.owner);
    let _ = fs::remove_dir(&dir);
    drop(former);
    assert!(successor.owner.is_dir());
}

#[test]
fn recovery_preserves_malformed_entries_and_fresh_empty_directories() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("lock");
    mkdir(&dir).unwrap();
    recover(&context(), &dir, 30);
    assert!(dir.is_dir());
    for name in ["owner.invalid", "owner.0.1.0", "owner.1.1.bad", "metadata"] {
        let unknown = dir.join(name);
        mkdir(&unknown).unwrap();
        recover(&context(), &dir, 0);
        assert!(unknown.is_dir());
        fs::remove_dir(unknown).unwrap();
    }
    let target = temp.path().join("target");
    mkdir(&target).unwrap();
    let link = dir.join("owner.2147483647.1.123");
    symlink(&target, &link).unwrap();
    recover(&context(), &dir, 0);
    assert!(link.is_symlink() && target.is_dir());
    fs::remove_file(&link).unwrap();
    fs::write(&link, "").unwrap();
    recover(&context(), &dir, 0);
    assert!(link.is_file());
}

#[test]
fn live_pid_wins_without_ps_but_start_time_can_prove_reuse() {
    let temp = tempfile::tempdir().unwrap();
    let dir = temp.path().join("lock");
    mkdir(&dir).unwrap();
    let pid = std::process::id();
    let owner = dir.join(format!("owner.{pid}.1.123"));
    mkdir(&owner).unwrap();
    recover(&context(), &dir, 30);
    assert!(owner.is_dir());
    let ps = temp.path().join("ps");
    fs::write(&ps, format!("#!/bin/sh\n[ \"$LC_ALL $*\" = 'C -o etime= -p {pid}' ] || exit 1\nprintf '  00:01\\n'\n")).unwrap();
    fs::set_permissions(&ps, fs::Permissions::from_mode(0o700)).unwrap();
    let ctx = Context::for_test(
        &[("LOOM_HOOK_PATH", temp.path().to_str().unwrap())],
        serde_json::Value::Null,
    );
    let now = epoch(SystemTime::now()).unwrap();
    assert!(!pid_started_after(&ctx, pid as i32, now - 6, now));
    assert!(pid_started_after(&ctx, pid as i32, now - 7, now));
    recover(&ctx, &dir, 30);
    assert!(!dir.exists());
}

#[test]
fn elapsed_time_accepts_posix_and_bsd_formats() {
    assert_eq!(elapsed_seconds(b"  01:02\n"), Some(62));
    assert_eq!(elapsed_seconds(b"01:02:03"), Some(3723));
    assert_eq!(elapsed_seconds(b"2-01:02:03"), Some(176523));
    assert_eq!(elapsed_seconds(b"ETIME\n"), None);
    assert_eq!(elapsed_seconds(b"1:2:3:4"), None);
}
