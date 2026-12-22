use std::fs;
use std::os::unix::fs::symlink;

use tempfile::TempDir;

use super::*;

#[test]
fn a_failed_claims_forget_does_not_block_a_new_worktree() {
    let work = TempDir::new().unwrap();
    let claims = work.path().join("unit-claims");
    let target = work.path().join("target");
    fs::create_dir(&claims).unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(target.join("keep.txt"), "keep").unwrap();
    symlink(&target, claims.join("s1")).unwrap();
    assert!(crate::unit_claims::forget(work.path(), "s1").is_err());

    forget_for_new_worktree(work.path(), "s1").unwrap();

    assert!(target.join("keep.txt").is_file());
}
