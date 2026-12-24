use std::time::{Duration, Instant};

use super::tests::blocked_stage;
use crate::fs::stage_store::update_stage;
use crate::git::target_guard::Hold;
use crate::git::MergeBlock;

const ID: &str = "s";
const TEN_MINUTES: Duration = Duration::from_secs(600);

#[test]
fn overlap_is_announced_once_even_when_paths_change() {
    let (_repo, mut orchestrator) = blocked_stage();
    let now = Instant::now();
    assert!(!orchestrator.notice_held_merge(ID, now));
    update_stage(ID, &orchestrator.config.work_dir, |stage| {
        stage.block_merge(MergeBlock::UncommittedOverlap {
            paths: vec!["other".into()],
        });
        Ok(())
    })
    .unwrap();
    assert!(orchestrator.notice_held_merge(ID, now + TEN_MINUTES));
    assert!(!orchestrator.notice_held_merge(ID, now + TEN_MINUTES * 2));
}

#[test]
fn target_moved_is_never_announced() {
    let (_repo, mut orchestrator) = blocked_stage();
    update_stage(ID, &orchestrator.config.work_dir, |stage| {
        stage.block_merge(MergeBlock::TargetMoved);
        Ok(())
    })
    .unwrap();
    let now = Instant::now();
    assert!(!orchestrator.notice_held_merge(ID, now));
    assert!(!orchestrator.notice_held_merge(ID, now + TEN_MINUTES * 2));
}

#[test]
fn leaving_and_returning_to_a_block_starts_a_new_notice() {
    let (_repo, mut orchestrator) = blocked_stage();
    let now = Instant::now();
    assert!(!orchestrator.notice_held_merge(ID, now));
    assert!(orchestrator.notice_held_merge(ID, now + TEN_MINUTES));
    update_stage(ID, &orchestrator.config.work_dir, |stage| {
        stage.route_to_review("operator takes over");
        Ok(())
    })
    .unwrap();
    orchestrator.prune_retry_memos();
    update_stage(ID, &orchestrator.config.work_dir, |stage| {
        stage.block_merge(MergeBlock::UncommittedOverlap {
            paths: vec!["stage.txt".into()],
        });
        Ok(())
    })
    .unwrap();
    assert!(!orchestrator.notice_held_merge(ID, now + TEN_MINUTES * 2));
    assert!(orchestrator.notice_held_merge(ID, now + TEN_MINUTES * 3));
}

#[test]
fn a_different_block_kind_restarts_the_clock() {
    let (_repo, mut orchestrator) = blocked_stage();
    let now = Instant::now();
    assert!(!orchestrator.notice_held_merge(ID, now));
    update_stage(ID, &orchestrator.config.work_dir, |stage| {
        stage.block_merge(MergeBlock::OperatorOperation {
            marker: "rebase".into(),
        });
        Ok(())
    })
    .unwrap();
    assert!(!orchestrator.notice_held_merge(ID, now + TEN_MINUTES));
    assert!(orchestrator.notice_held_merge(ID, now + TEN_MINUTES * 2));
}

#[test]
fn unreadable_stage_preserves_the_notice_clock() {
    let (_repo, mut orchestrator) = blocked_stage();
    let now = Instant::now();
    assert!(!orchestrator.notice_held_merge(ID, now));
    let stages = orchestrator.config.work_dir.join("stages");
    let path = crate::fs::stage_files::find_stage_file(&stages, ID)
        .unwrap()
        .unwrap();
    let original = std::fs::read(&path).unwrap();
    std::fs::write(&path, "---\n: not yaml [\n---\n").unwrap();
    assert!(!orchestrator.notice_held_merge(ID, now + TEN_MINUTES));
    orchestrator.prune_retry_memos();
    std::fs::write(path, original).unwrap();
    assert!(orchestrator.notice_held_merge(ID, now + TEN_MINUTES));
}

#[test]
fn target_moved_under_a_held_target_is_announced_once() {
    let (_repo, mut orchestrator) = blocked_stage();
    update_stage(ID, &orchestrator.config.work_dir, |stage| {
        stage.block_merge(MergeBlock::TargetMoved);
        Ok(())
    })
    .unwrap();
    orchestrator.target_hold = Some(Hold {
        accepted: "a".repeat(40),
        observed: "b".repeat(40),
        reasons: Vec::new(),
        since: chrono::Utc::now(),
    });
    let now = Instant::now();
    assert!(!orchestrator.notice_held_merge(ID, now));
    assert!(orchestrator.notice_held_merge(ID, now + TEN_MINUTES));
    assert!(!orchestrator.notice_held_merge(ID, now + TEN_MINUTES * 2));
}
