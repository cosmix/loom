use std::fs;
use std::os::unix::fs::symlink;

use tempfile::tempdir;

use super::{load_stray, stray_path};

const STAGE: &str = "orders";

#[test]
fn no_stray_file_reads_as_no_stray_paths() {
    let work = tempdir().unwrap();
    assert!(load_stray(work.path(), STAGE).unwrap().is_empty());
    assert!(fs::read_dir(work.path()).unwrap().next().is_none());
}

#[test]
fn the_stray_file_is_read() {
    let work = tempdir().unwrap();
    let path = stray_path(work.path(), STAGE).unwrap();
    assert_eq!(path, work.path().join("units/orders/stray.json"));
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, r#"["src/other.rs", "tests/other.rs"]"#).unwrap();

    assert_eq!(
        load_stray(work.path(), STAGE).unwrap(),
        ["src/other.rs", "tests/other.rs"]
    );
}

#[test]
fn a_symlinked_stray_file_is_refused() {
    let work = tempdir().unwrap();
    let target = tempdir().unwrap();
    let file = target.path().join("data.json");
    fs::write(&file, r#"["src/other.rs"]"#).unwrap();
    let path = stray_path(work.path(), STAGE).unwrap();
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    symlink(&file, &path).unwrap();

    assert!(load_stray(work.path(), STAGE).is_err());
}

#[test]
fn a_stage_id_that_is_no_id_is_refused() {
    let work = tempdir().unwrap();
    assert!(stray_path(work.path(), "../orders").is_err());
    assert!(load_stray(work.path(), "../orders").is_err());
}
