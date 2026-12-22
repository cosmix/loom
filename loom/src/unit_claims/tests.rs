use super::{completion_note, forget};
use std::fs;
use std::os::unix::fs::symlink;
use tempfile::TempDir;

#[test]
fn forget_removes_the_stage_directory() {
    let work = TempDir::new().unwrap();
    let claims = work.path().join("unit-claims");
    fs::create_dir_all(claims.join("s1")).unwrap();
    fs::create_dir_all(claims.join("s2")).unwrap();
    fs::write(claims.join("s1/a.json"), "{}").unwrap();
    fs::write(claims.join("s1/b.json"), "{}").unwrap();
    fs::write(claims.join("s2/c.json"), "{}").unwrap();

    forget(work.path(), "s1").unwrap();

    assert!(!claims.join("s1").exists());
    assert!(claims.join("s2/c.json").is_file());
}

#[test]
fn completion_note_is_none_without_a_record() {
    let work = TempDir::new().unwrap();
    assert_eq!(completion_note(work.path(), "s1"), None);
}

#[test]
fn forget_is_quiet_when_nothing_exists() {
    let work = TempDir::new().unwrap();
    forget(work.path(), "s1").unwrap();
    fs::create_dir(work.path().join("unit-claims")).unwrap();
    forget(work.path(), "s1").unwrap();
}

#[test]
fn a_stage_id_that_climbs_out_is_refused() {
    let work = TempDir::new().unwrap();
    fs::create_dir(work.path().join("unit-claims")).unwrap();
    let outside = work.path().join("outside");
    fs::create_dir(&outside).unwrap();
    fs::write(outside.join("keep.txt"), "keep").unwrap();

    for stage_id in ["../outside", "a/b", "", ".."] {
        assert!(forget(work.path(), stage_id).is_err(), "{stage_id:?}");
    }
    assert!(outside.join("keep.txt").is_file());
}

#[test]
fn a_symlinked_stage_directory_is_not_followed() {
    let work = TempDir::new().unwrap();
    let claims = work.path().join("unit-claims");
    let target = work.path().join("target");
    fs::create_dir(&claims).unwrap();
    fs::create_dir(&target).unwrap();
    fs::write(target.join("keep.txt"), "keep").unwrap();
    symlink(&target, claims.join("s1")).unwrap();
    fs::create_dir(claims.join("s3")).unwrap();
    symlink(&target, claims.join("s3/link")).unwrap();

    assert!(forget(work.path(), "s1").is_err());
    assert!(target.join("keep.txt").is_file());

    forget(work.path(), "s3").unwrap();
    assert!(!claims.join("s3").exists());
    assert!(target.join("keep.txt").is_file());
}

#[test]
fn a_nested_directory_is_refused() {
    let work = TempDir::new().unwrap();
    let nested = work.path().join("unit-claims/s1/nested");
    fs::create_dir_all(&nested).unwrap();
    fs::write(nested.join("keep.txt"), "keep").unwrap();

    assert!(forget(work.path(), "s1").is_err());
    assert!(nested.join("keep.txt").is_file());
}
