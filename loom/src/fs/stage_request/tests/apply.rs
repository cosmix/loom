use super::*;
use crate::fs::stage_request::{read_pending, spool_path};
use crate::fs::stage_store::{load_stage, save_stage};
use crate::fs::work_dir::WorkDir;
use crate::models::dispute::DisputeRequest;
use crate::models::stage::{Stage, StageStatus};
use crate::plan::schema::AcceptanceCriterion;
use crate::stage_service::handle_dispute_criteria;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

fn append_to_spool(root: &Path, request: &StageRequest) -> anyhow::Result<()> {
    super::super::spool::append_to_spool_for_session(root, request, "session-test")
}

/// An initialized `.loom/work` plus a worktree directory for `stage_id`, with the
/// stage saved in `status` and `acceptance_len` acceptance criteria.
fn setup(
    stage_id: &str,
    status: StageStatus,
    acceptance_len: usize,
) -> (TempDir, PathBuf, PathBuf) {
    let temp = TempDir::new().unwrap();
    let wd = WorkDir::new(temp.path()).unwrap();
    wd.initialize().unwrap();
    let work_dir = wd.root().to_path_buf();

    let mut stage = Stage::new(stage_id.to_string(), None);
    stage.id = stage_id.to_string();
    stage.status = status;
    stage.session = Some("session-test".into());
    for i in 0..acceptance_len {
        stage
            .acceptance
            .push(AcceptanceCriterion::Simple(format!("echo {i}")));
    }
    save_stage(&stage, &work_dir).unwrap();

    let worktree_root = temp.path().join(".worktrees").join(stage_id);
    std::fs::create_dir_all(&worktree_root).unwrap();
    (temp, work_dir, worktree_root)
}

fn dispute_request(criterion_index: usize) -> StageRequest {
    StageRequest::Dispute {
        field: crate::models::dispute::CriterionField::Acceptance,
        criterion_indices: vec![criterion_index],
        owner_stage: None,
        more_owners: Vec::new(),
        reason: "criterion names a binary this stage never builds".to_string(),
        evidence_commit: Some("abc1234".to_string()),
        failure_output: Some("loom: command not found".to_string()),
    }
}

#[test]
fn requests_from_a_previous_attempt_and_legacy_records_are_discarded() {
    let (_temp, work_dir, root) = setup("stale", StageStatus::Executing, 1);
    append_to_spool(
        &root,
        &StageRequest::Block {
            reason: "old block".into(),
        },
    )
    .unwrap();
    append_to_spool(&root, &dispute_request(0)).unwrap();
    append_to_spool(
        &root,
        &StageRequest::FreezeContracts {
            head: "a".repeat(40),
            tree_digest: "b".repeat(64),
            choices: Default::default(),
        },
    )
    .unwrap();
    crate::fs::jsonl_spool::append(
        &root,
        super::super::spool::SPOOL_RELPATH,
        &crate::stage_service::QueuedRequest::new(StageRequest::Block {
            reason: "legacy".into(),
        }),
        crate::stage_service::MAX_REQUEST_BYTES,
    )
    .unwrap();
    crate::fs::stage_store::update_stage("stale", &work_dir, |stage| {
        stage.session = Some("session-new".into());
        Ok(())
    })
    .unwrap();

    let result = drain_requests(&work_dir, "stale", &root).unwrap();
    assert_eq!(result.applied, 0);
    assert_eq!(result.skipped, 4);
    let stage = load_stage("stale", &work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert_eq!(stage.dispute_count, 0);
    assert!(read_pending(&root).unwrap().is_empty());
}

/// The single dispute on disk for `stage_id`, with `created_at` normalised
/// away so two runs are comparable.
fn only_dispute_on_disk(work_dir: &Path, stage_id: &str) -> DisputeRequest {
    let dir = work_dir.join("disputes").join(stage_id);
    let mut ids: Vec<u32> = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name();
        if let Some(id) = name.to_str().and_then(|n| n.parse::<u32>().ok()) {
            ids.push(id);
        }
    }
    assert_eq!(ids.len(), 1, "expected exactly one dispute in {dir:?}");
    let id = ids.pop().unwrap();

    let content = std::fs::read_to_string(dir.join(id.to_string()).join("request.md")).unwrap();
    let frontmatter = content.split("---").nth(1).unwrap();
    let mut record: DisputeRequest = crate::yaml::from_str(frontmatter).unwrap();
    record.created_at = chrono::DateTime::<chrono::Utc>::UNIX_EPOCH;
    record
}

#[test]
fn a_spooled_block_lands_the_stage_in_blocked_and_empties_the_spool() {
    let (_temp, work_dir, worktree_root) = setup("build-api", StageStatus::Executing, 1);
    append_to_spool(
        &worktree_root,
        &StageRequest::Block {
            reason: "criterion 0 needs a binary this plan never builds".to_string(),
        },
    )
    .unwrap();

    let outcome = drain_requests(&work_dir, "build-api", &worktree_root).unwrap();

    assert_eq!(
        outcome,
        DrainOutcome {
            applied: 1,
            skipped: 0
        }
    );
    let stage = load_stage("build-api", &work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Blocked);
    assert_eq!(
        stage.close_reason.as_deref(),
        Some("criterion 0 needs a binary this plan never builds")
    );
    assert!(read_pending(&worktree_root).unwrap().is_empty());
}

#[test]
fn a_spooled_dispute_produces_the_same_on_disk_dispute_as_the_rpc_path() {
    let (_spooled, spooled_work, worktree_root) = setup("stage-disp", StageStatus::Executing, 3);
    append_to_spool(&worktree_root, &dispute_request(1)).unwrap();
    let outcome = drain_requests(&spooled_work, "stage-disp", &worktree_root).unwrap();
    assert_eq!(
        outcome,
        DrainOutcome {
            applied: 1,
            skipped: 0
        }
    );

    // The same dispute filed the way a caller that CAN reach the daemon files
    // it, in an independent work dir.
    let (_direct, direct_work, _) = setup("stage-disp", StageStatus::Executing, 3);
    handle_dispute_criteria(
        &direct_work,
        "stage-disp",
        crate::models::dispute::CriterionField::Acceptance,
        vec![1],
        "criterion names a binary this stage never builds".to_string(),
        Some("abc1234".to_string()),
        Some("loom: command not found".to_string()),
    )
    .unwrap();

    assert_eq!(
        only_dispute_on_disk(&spooled_work, "stage-disp"),
        only_dispute_on_disk(&direct_work, "stage-disp")
    );
    let spooled_stage = load_stage("stage-disp", &spooled_work).unwrap();
    let direct_stage = load_stage("stage-disp", &direct_work).unwrap();
    assert_eq!(spooled_stage.status, StageStatus::NeedsAdjudication);
    assert_eq!(spooled_stage.status, direct_stage.status);
    assert_eq!(spooled_stage.dispute_count, direct_stage.dispute_count);
}

#[test]
fn a_malformed_line_is_counted_and_the_request_after_it_still_lands() {
    let (_temp, work_dir, worktree_root) = setup("build-api", StageStatus::Executing, 1);
    let path = spool_path(&worktree_root);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{ not a request\n").unwrap();
    append_to_spool(
        &worktree_root,
        &StageRequest::Block {
            reason: "queued after the corrupt line".to_string(),
        },
    )
    .unwrap();

    let outcome = drain_requests(&work_dir, "build-api", &worktree_root).unwrap();

    assert_eq!(
        outcome,
        DrainOutcome {
            applied: 1,
            skipped: 1
        }
    );
    let stage = load_stage("build-api", &work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Blocked);
    assert_eq!(
        stage.close_reason.as_deref(),
        Some("queued after the corrupt line")
    );
}

/// `QueuedRequest` flattens `StageRequest`, whose `deny_unknown_fields` is what
/// refuses a freeze that still carries session-made `reports`: a spooled one
/// must be skipped as malformed, never read as a freeze request.
#[test]
fn a_spooled_freeze_with_legacy_reports_is_refused_as_malformed() {
    let (_temp, work_dir, worktree_root) = setup("build-api", StageStatus::Executing, 1);
    let path = spool_path(&worktree_root);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let freeze = |extra: &str| {
        format!(
            r#"{{"request_id":"r1","request":"freeze_contracts","head":"{}","tree_digest":"{}"{extra}}}"#,
            "a".repeat(40),
            "b".repeat(64)
        )
    };

    std::fs::write(&path, format!("{}\n", freeze(""))).unwrap();
    assert_eq!(
        read_pending(&worktree_root).unwrap().len(),
        1,
        "the freeze without reports is a request"
    );

    std::fs::write(&path, format!("{}\n", freeze(r#","reports":[]"#))).unwrap();
    assert!(read_pending(&worktree_root).unwrap().is_empty());
    let outcome = drain_requests(&work_dir, "build-api", &worktree_root).unwrap();
    assert_eq!(
        outcome,
        DrainOutcome {
            applied: 0,
            skipped: 1
        }
    );
}

#[test]
fn a_refused_request_is_counted_and_discarded_not_redelivered_forever() {
    // A Completed stage cannot be blocked. That is an ANSWER from the handler,
    // so it must not wedge the spool the way an I/O failure would.
    let (_temp, work_dir, worktree_root) = setup("build-api", StageStatus::Completed, 1);
    append_to_spool(
        &worktree_root,
        &StageRequest::Block {
            reason: "too late".to_string(),
        },
    )
    .unwrap();

    let outcome = drain_requests(&work_dir, "build-api", &worktree_root).unwrap();

    assert_eq!(
        outcome,
        DrainOutcome {
            applied: 0,
            skipped: 1
        }
    );
    assert_eq!(
        load_stage("build-api", &work_dir).unwrap().status,
        StageStatus::Completed
    );
    assert!(
        read_pending(&worktree_root).unwrap().is_empty(),
        "a refusal is final; redelivering it would wedge every request behind it"
    );
}

#[test]
fn a_spool_for_a_stage_that_no_longer_exists_errors_without_panicking() {
    let (_temp, work_dir, worktree_root) = setup("build-api", StageStatus::Executing, 1);
    // Stage files carry a topological-depth prefix, so drop the directory
    // rather than guessing at the filename.
    std::fs::remove_dir_all(work_dir.join("stages")).unwrap();
    append_to_spool(
        &worktree_root,
        &StageRequest::Block {
            reason: "the stage file is gone".to_string(),
        },
    )
    .unwrap();

    let error = drain_requests(&work_dir, "build-api", &worktree_root).unwrap_err();

    assert!(
        !format!("{error:#}").is_empty(),
        "the failure must be reported, not panicked"
    );
    assert_eq!(
        read_pending(&worktree_root).unwrap().len(),
        1,
        "an I/O-level failure keeps the request pending for the next tick"
    );
}

#[test]
fn a_worktree_with_no_spool_is_a_silent_no_op() {
    let (_temp, work_dir, worktree_root) = setup("build-api", StageStatus::Executing, 1);

    let outcome = drain_requests(&work_dir, "build-api", &worktree_root).unwrap();

    assert_eq!(outcome, DrainOutcome::default());
    assert_eq!(
        load_stage("build-api", &work_dir).unwrap().status,
        StageStatus::Executing
    );
}

/// A plan v2 dispute a v1 stage cannot take is refused through the daemon
/// handler and skipped, so it cannot wedge the spool.
#[test]
fn a_spooled_file_dispute_the_daemon_refuses_is_skipped() {
    let (_temp, work_dir, worktree_root) = setup("build-api", StageStatus::Executing, 1);
    let request = StageRequest::FileDispute {
        kind: crate::models::dispute::DisputeKind::Contract {
            contract_ids: vec!["rejects-x".to_string()],
            replacements: Vec::new(),
        },
        reason: "the contract asserts the wrong error".to_string(),
        evidence_commit: None,
    };
    append_to_spool(&worktree_root, &request).unwrap();

    let outcome = drain_requests(&work_dir, "build-api", &worktree_root).unwrap();

    assert_eq!(
        outcome,
        DrainOutcome {
            applied: 0,
            skipped: 1
        }
    );
    let stage = load_stage("build-api", &work_dir).unwrap();
    assert_eq!(stage.status, StageStatus::Executing);
    assert!(read_pending(&worktree_root).unwrap().is_empty());
}

#[path = "replay.rs"]
mod replay;

#[path = "attempt_tests.rs"]
mod attempt_tests;
