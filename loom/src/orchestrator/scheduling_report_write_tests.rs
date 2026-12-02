use std::os::unix::fs::MetadataExt;

use super::{read, report_path, write, BlockReason, BlockedStage, SchedulingReport};

#[test]
fn identical_report_keeps_its_inode_and_changed_report_replaces_it() {
    let temp = tempfile::tempdir().unwrap();
    let path = report_path(temp.path());
    let mut report = SchedulingReport::default();
    write(temp.path(), &report);
    let original_inode = std::fs::metadata(&path).unwrap().ino();

    write(temp.path(), &report);
    assert_eq!(std::fs::metadata(&path).unwrap().ino(), original_inode);

    report.blocked.push(BlockedStage {
        stage_id: "held-stage".into(),
        queued_since: chrono::Utc::now(),
        reason: BlockReason::Held,
    });
    write(temp.path(), &report);
    assert_ne!(std::fs::metadata(&path).unwrap().ino(), original_inode);
    assert_eq!(read(temp.path()).unwrap(), Some(report));
}

#[test]
fn symlinked_report_is_replaced_by_a_regular_file() {
    let temp = tempfile::tempdir().unwrap();
    let path = report_path(temp.path());
    let report = SchedulingReport::default();
    let target = temp.path().join("elsewhere.json");
    std::fs::write(&target, serde_json::to_string_pretty(&report).unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &path).unwrap();

    write(temp.path(), &report);

    assert!(std::fs::symlink_metadata(&path).unwrap().is_file());
    assert_eq!(read(temp.path()).unwrap(), Some(report));
}
