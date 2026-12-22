//! The rejected arm of an in-session completion: what it prints.

use std::path::Path;
use std::time::Duration;

use tempfile::TempDir;

use super::*;
use crate::fs::stage_store::save_stage;
use crate::handoff::{
    record_attempt_handoff, CompletionAttemptEvidence, CriterionResult, VerificationCheckpoint,
    COMPLETION_EVIDENCE_VERSION,
};
use crate::models::session::Session;
use crate::test_git::{git, TestRepo};
use crate::verify::contracts::test_support::{
    contract, write_test_freeze, CONTRACT_CONTENT, CONTRACT_FILE,
};

const STAGE: &str = "s1";
const JOB: &str = "11111111111111111111111111111111";
const DIAGNOSTIC: &str = "daemon refused: the first line";

struct Fx {
    temp: TempDir,
    session: Session,
}

/// An executing stage whose job `JOB` the daemon applied as rejected.
fn rejected_job() -> Fx {
    let temp = TempDir::new().unwrap();
    std::fs::create_dir(temp.path().join("handoffs")).unwrap();
    let mut session = Session::new();
    session.id = "session-1".to_string();
    let mut stage = Stage {
        id: STAGE.to_string(),
        status: StageStatus::Executing,
        ..Stage::default()
    };
    stage.session = Some(session.id.clone());
    save_stage(&stage, temp.path()).unwrap();
    record_attempt_handoff(&session, &stage, &rejection(&session), temp.path()).unwrap();
    store::save_job_file(temp.path(), STAGE, JOB, APPLIED_MARKER, b"rejected").unwrap();
    Fx { temp, session }
}

fn rejection(session: &Session) -> CompletionAttemptEvidence {
    CompletionAttemptEvidence {
        version: COMPLETION_EVIDENCE_VERSION,
        stage_id: STAGE.to_string(),
        session_id: session.id.clone(),
        commit: "a".repeat(40),
        check_definition_hash: "b".repeat(64),
        exact_command: "cargo test --lib".to_string(),
        evidence_nonce: JOB.to_string(),
        verification: VerificationCheckpoint {
            criteria: vec![CriterionResult {
                id: "criterion-1".to_string(),
                passed: false,
                held: false,
            }],
            environment_policy: "stage-host-allowlist-v2".to_string(),
            environment: Vec::new(),
        },
        phase: CompletionPhase::DaemonRejected,
        external_failure_code: Some("daemon_rejected".to_string()),
        diagnostic_first_line: Some(DIAGNOSTIC.to_string()),
        observed_at: "2026-09-14T10:00:00Z".to_string(),
        attestation: None,
    }
}

fn record() -> JobRecord {
    JobRecord {
        id: JOB.to_string(),
        submission_order: 0,
        stage_id: STAGE.to_string(),
        session_id: "session-1".to_string(),
        kind: JobKind::Complete,
        head: "c".repeat(40),
        tree_digest: String::new(),
        cache: CachePolicy::Use,
        criteria: None,
        contracts: false,
        state: JobState::Passed,
        requests: Vec::new(),
        queued_at: Utc::now(),
        started_at: None,
        finished_at: None,
        pid: None,
        detail: None,
        at_base: false,
    }
}

/// Write `rejection` (if any) beside the job and follow its application.
fn printed(fx: &Fx, rejection: Option<&str>) -> (i32, String) {
    let work: &Path = fx.temp.path();
    if let Some(text) = rejection {
        store::save_job_file(work, STAGE, JOB, REJECTION_FILE, text.as_bytes()).unwrap();
    }
    let site = WaitSite {
        work_dir: work,
        stage_id: STAGE,
        session_id: &fx.session.id,
        checkout: work,
        knowledge: false,
        kind: JobKind::Complete,
        cache: CachePolicy::Use,
        criteria: None,
        contracts: None,
        scratch_dir: work,
        budget: Duration::ZERO,
        at_base: false,
    };
    let mut out = Vec::new();
    let code = follow_application(&site, &record(), Duration::ZERO, &mut out).unwrap();
    (code, String::from_utf8(out).unwrap())
}

#[test]
fn a_short_multi_line_rejection_prints_whole() {
    let text = "first failure\nsecond detail\nthird detail";

    let (code, out) = printed(&rejected_job(), Some(text));

    assert_eq!(code, 1);
    assert!(out.starts_with("Host job: rejected (complete, "), "{out}");
    assert!(out.contains(text), "{out}");
    assert!(!out.contains("full text:"), "{out}");
}

#[test]
fn a_long_rejection_is_cut_and_points_at_the_whole_text() {
    let text = format!("FIRST\n{}LAST", "detail line\n".repeat(2000));

    let (code, out) = printed(&rejected_job(), Some(&text));

    assert_eq!(code, 1);
    assert!(out.contains("FIRST"), "{out}");
    assert!(out.contains("LAST\nfull text: /"), "{out}");
    assert!(out.contains("bytes omitted"), "{out}");
    assert!(out.trim_end().ends_with(REJECTION_FILE), "{out}");
}

#[test]
fn without_a_rejection_file_the_diagnostic_line_prints() {
    let (code, out) = printed(&rejected_job(), None);

    assert_eq!(code, 1);
    assert!(out.contains(DIAGNOSTIC), "{out}");
}

fn unfrozen_target() -> (TempDir, Target, PathBuf) {
    let temp = TempDir::new().unwrap();
    let repo = temp.path().canonicalize().unwrap();
    TestRepo::builder().no_seed().init_in(&repo);
    std::fs::write(repo.join(".gitignore"), ".loom/\n.worktrees/\n").unwrap();
    git(&repo, &["add", ".gitignore"]);
    git(&repo, &["commit", "-q", "-m", "initial"]);
    let worktree = repo.join(".worktrees").join(STAGE);
    let branch = format!("loom/{STAGE}");
    let path = worktree.to_str().unwrap();
    git(&repo, &["worktree", "add", "-q", "-b", &branch, path]);
    let work_dir = repo.join(".loom").join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let contract_path = worktree.join(CONTRACT_FILE);
    std::fs::create_dir_all(contract_path.parent().unwrap()).unwrap();
    std::fs::write(&contract_path, CONTRACT_CONTENT).unwrap();
    let target = Target {
        stage: Stage {
            id: STAGE.to_string(),
            stage_type: StageType::Standard,
            plan_version: 2,
            worktree: Some(STAGE.to_string()),
            contracts: vec![contract()],
            ..Stage::default()
        },
        repo_root: repo,
        checkout: worktree,
    };
    (temp, target, work_dir)
}

#[test]
fn an_unfrozen_stage_is_told_to_wait_before_it_is_told_to_commit() {
    let (_temp, target, work_dir) = unfrozen_target();

    assert_eq!(
        precondition_refusal(&target, &work_dir).as_deref(),
        Some(UNFROZEN_COMPLETION)
    );

    write_test_freeze(&work_dir, STAGE, "writer");
    let dirty = precondition_refusal(&target, &work_dir).expect("dirty worktree refused");
    assert!(dirty.starts_with(COMMIT_FIRST), "{dirty}");

    git(&target.checkout, &["add", CONTRACT_FILE]);
    git(&target.checkout, &["commit", "-q", "-m", "commit contract"]);
    assert_eq!(precondition_refusal(&target, &work_dir), None);
}
