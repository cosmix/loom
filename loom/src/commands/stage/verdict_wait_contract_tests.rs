//! Contracts for `loom stage verdict --wait`: a resumed wait hands the session
//! the ruling, the amended criterion and the feedback it continues against,
//! and a wait never takes the lease while a worker of the session is out.

use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::json;
use tempfile::TempDir;

use super::verdict_wait::{run_wait, WaitOutcome, WaitRequest};
use crate::fs::stage_store::{create_stage, update_stage};
use crate::fs::verdict_wait_lease::{probe, LeaseProbe};
use crate::models::dispute::{
    applied_marker, feedback_file, request_file, verdict_file, Citation, DisputeKind,
    DisputeRequest, DisputeVerdict, DisputeVerdictRecord, PlanPatch,
};
use crate::models::stage::{AcceptanceCriterion, Stage, StageStatus};

const SID: &str = "session-wait-contract";

/// A work dir holding stage `s1` under adjudication with session `SID`,
/// dispute 1 filed and not applied, and the session's 0700 scratch directory.
fn fixture() -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let work = tmp.path().join("work");
    std::fs::create_dir_all(work.join("stages")).unwrap();
    let stage = Stage {
        id: "s1".to_string(),
        name: "S1".to_string(),
        status: StageStatus::NeedsAdjudication,
        session: Some(SID.to_string()),
        acceptance: vec![AcceptanceCriterion::Simple(
            "cargo test --lib old_name".into(),
        )],
        ..Stage::default()
    };
    create_stage(&stage, &work).unwrap();
    let scratch = tmp.path().join("scratch").join(SID);
    std::fs::DirBuilder::new()
        .mode(0o700)
        .recursive(true)
        .create(&scratch)
        .unwrap();
    write_dispute_request(&work);
    (tmp, work, scratch)
}

fn write_dispute_request(work: &Path) {
    let disputes_root = work.join("disputes");
    std::fs::create_dir_all(disputes_root.join("s1").join("1")).unwrap();
    let req = DisputeRequest {
        id: 1,
        stage_id: "s1".to_string(),
        kind: DisputeKind::criterion(Default::default(), vec![0]),
        reason: "criterion impossible".to_string(),
        evidence_commit: None,
        failure_output: None,
        fix_attempts_at_dispute: 1,
        created_at: chrono::Utc::now(),
    };
    let yaml = crate::yaml::to_string(&req).unwrap();
    std::fs::write(
        request_file(&disputes_root, "s1", 1),
        format!("---\n{yaml}---\n\n# Dispute s1/1\n"),
    )
    .unwrap();
}

/// An accept replacing `acceptance[0]`, reasoned as `REASON-TEXT`.
fn write_accept_verdict(work: &Path) {
    let disputes_root = work.join("disputes");
    let patch = json!({
        "field": "acceptance",
        "patches": [{"op": "replace", "index": 0, "value": "cargo test --lib new_name"}],
    });
    let record = DisputeVerdictRecord {
        id: 1,
        stage_id: "s1".to_string(),
        verdict: DisputeVerdict::Accept {
            plan_patch: PlanPatch { inner: patch },
            citations: vec![Citation {
                file: "src/a.rs".to_string(),
                line: Some(4),
                excerpt: "fn new_name() {}".to_string(),
                claim: "the test was renamed".to_string(),
            }],
            reasoning: "REASON-TEXT".to_string(),
        },
        adjudicator_attempt_count: 1,
        created_at: chrono::Utc::now(),
        model: "test".to_string(),
        session_id: None,
    };
    let yaml = crate::yaml::to_string(&record).unwrap();
    std::fs::write(
        verdict_file(&disputes_root, "s1", 1),
        format!("---\n{yaml}---\n\n# Verdict s1/1\n"),
    )
    .unwrap();
}

/// What the daemon does when it applies the verdict and keeps the session.
fn play_daemon(work: &Path) {
    let disputes_root = work.join("disputes");
    write_accept_verdict(work);
    std::fs::write(applied_marker(&disputes_root, "s1", 1), "").unwrap();
    std::fs::write(feedback_file(&disputes_root, "s1"), "FEEDBACK-TEXT\n").unwrap();
    update_stage("s1", work, |stage| {
        stage.acceptance = vec![AcceptanceCriterion::Simple(
            "cargo test --lib new_name".into(),
        )];
        stage.status = StageStatus::Executing;
        Ok(())
    })
    .unwrap();
}

fn request<'a>(work: &'a Path, scratch: &'a Path) -> WaitRequest<'a> {
    WaitRequest {
        work_dir: work,
        scratch_dir: scratch,
        stage_id: "s1",
        session_id: SID,
        timeout: Duration::from_secs(600),
    }
}

#[test]
fn a_resumed_wait_prints_ruling_amendment_and_feedback() {
    let (_tmp, work, scratch) = fixture();
    let start = Instant::now();
    let mut now = || start;
    let mut played = false;
    let mut sleep = |_: Duration| {
        if !played {
            played = true;
            play_daemon(&work);
        }
    };

    let outcome = run_wait(&request(&work, &scratch), &mut now, &mut sleep).unwrap();

    let WaitOutcome::Resumed(text) = outcome else {
        panic!("expected a resumed wait, got {outcome:?}");
    };
    assert!(text.starts_with("resumed:"), "{text}");
    for needle in [
        "REASON-TEXT",
        "amended acceptance[0] replace:",
        "cargo test --lib new_name",
        "FEEDBACK-TEXT",
    ] {
        assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
    }
}

#[test]
fn a_wait_with_a_worker_out_is_refused_and_holds_no_lease() {
    let (_tmp, work, scratch) = fixture();
    let ledger = work.join("subagents").join("s1");
    std::fs::create_dir_all(&ledger).unwrap();
    let row = json!({
        "stage_id": "s1",
        "loom_session_id": SID,
        "parent_session_id": "parent",
        "agent_id": "agent-7",
        "agent_type": "loom-software-engineer",
        "ts": chrono::Utc::now().to_rfc3339(),
    });
    std::fs::write(ledger.join("starts.jsonl"), format!("{row}\n")).unwrap();
    let start = Instant::now();
    let mut now = || start;
    let mut sleep = |_: Duration| {
        panic!("a refused wait must not wait");
    };

    let outcome = run_wait(&request(&work, &scratch), &mut now, &mut sleep).unwrap();

    let WaitOutcome::Refused(text) = outcome else {
        panic!("expected a refused wait, got {outcome:?}");
    };
    assert!(text.starts_with("refused:"), "{text}");
    assert_eq!(probe(&scratch, "s1", SID), LeaseProbe::Free);
}
