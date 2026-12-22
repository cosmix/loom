use std::fs::File;

use tempfile::TempDir;

use super::*;

const KEY: StoreKey<'static> = StoreKey {
    target: "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
    branch: "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb",
    conflict: "cccccccccccccccccccccccccccccccccccccccc",
};
const TREE: &str = "dddddddddddddddddddddddddddddddddddddddd";

fn resolved() -> StoredOutcome {
    StoredOutcome::Resolved { tree: TREE.into() }
}

fn expected_path(work_dir: &Path) -> PathBuf {
    work_dir
        .join("regenerated-merges")
        .join(format!("{}-{}-{}", KEY.target, KEY.branch, KEY.conflict))
}

#[test]
fn a_recorded_tree_is_found_for_its_exact_key() {
    let work_dir = TempDir::new().unwrap();
    let outcome = resolved();
    record(work_dir.path(), KEY, &outcome).unwrap();
    assert_eq!(lookup(work_dir.path(), KEY), Some(outcome));
    assert_eq!(
        fs::read_to_string(expected_path(work_dir.path())).unwrap(),
        format!("resolved {TREE}\n")
    );
}

#[test]
fn another_target_tip_misses() {
    let work_dir = TempDir::new().unwrap();
    record(work_dir.path(), KEY, &resolved()).unwrap();
    for key in [
        StoreKey {
            target: TREE,
            ..KEY
        },
        StoreKey {
            branch: TREE,
            ..KEY
        },
        StoreKey {
            conflict: TREE,
            ..KEY
        },
    ] {
        assert_eq!(lookup(work_dir.path(), key), None);
    }
}

#[test]
fn a_failed_outcome_round_trips() {
    let work_dir = TempDir::new().unwrap();
    record(work_dir.path(), KEY, &StoredOutcome::Failed).unwrap();
    assert_eq!(lookup(work_dir.path(), KEY), Some(StoredOutcome::Failed));
    let outcome = resolved();
    record(work_dir.path(), KEY, &outcome).unwrap();
    assert_eq!(lookup(work_dir.path(), KEY), Some(outcome));
}

#[test]
fn garbage_in_an_entry_reads_as_a_miss() {
    let work_dir = TempDir::new().unwrap();
    let path = expected_path(work_dir.path());
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for bad in [
        "resolved not-hex\n",
        "banana\n",
        "",
        "failed\nfailed\n",
        &format!("resolved {}\n", "g".repeat(40)),
        &format!("resolved {}\n", "d".repeat(39)),
        &format!("resolved {TREE}"),
        &format!("resolved {TREE}\nfailed\n"),
    ] {
        fs::write(&path, bad).unwrap();
        assert_eq!(lookup(work_dir.path(), KEY), None, "{bad:?}");
    }
}

#[test]
fn a_key_part_that_is_not_hex_is_refused() {
    let work_dir = TempDir::new().unwrap();
    let dir = work_dir.path().join("regenerated-merges");
    fs::create_dir(&dir).unwrap();
    let key = StoreKey {
        target: "../x",
        ..KEY
    };
    assert!(record(work_dir.path(), key, &StoredOutcome::Failed).is_err());
    assert_eq!(fs::read_dir(work_dir.path()).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 0);

    let outside = work_dir
        .path()
        .join(format!("x-{}-{}", KEY.branch, KEY.conflict));
    fs::write(outside, "failed\n").unwrap();
    assert_eq!(lookup(work_dir.path(), key), None);
}

#[test]
fn record_sweeps_entries_older_than_seven_days() {
    let work_dir = TempDir::new().unwrap();
    let dir = work_dir.path().join("regenerated-merges");
    fs::create_dir(&dir).unwrap();
    let old = dir.join("old");
    let old_temp = dir.join("old.tmp");
    let fresh = dir.join("fresh");
    let eight_days_ago = SystemTime::now() - Duration::from_secs(8 * 24 * 60 * 60);
    for path in [&old, &old_temp] {
        File::create(path)
            .unwrap()
            .set_modified(eight_days_ago)
            .unwrap();
    }
    File::create(&fresh).unwrap();

    record(work_dir.path(), KEY, &resolved()).unwrap();

    assert!(!old.exists());
    assert!(!old_temp.exists());
    assert!(fresh.is_file());
    assert!(expected_path(work_dir.path()).is_file());
}
