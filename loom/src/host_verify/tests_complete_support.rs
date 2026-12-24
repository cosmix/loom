//! The fixture the Complete-job tests share (`tests_apply*`,
//! `tests_child_complete`, the verdict completion tests and the relayed
//! `complete` in `inbox_drain`): a repository with one commit, the stage worktree
//! `.worktrees/stage-a` on `loom/stage-a` (none for a knowledge stage), the
//! state root `<repo>/.loom/work` holding the stage, its running session, the
//! session's signal file and a plan the state root's `config.toml` names.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use tempfile::TempDir;

use super::apply::{Applied, APPLIED_MARKER};
use super::{apply, digest, new_job_id, store};
use super::{CriterionOutcome, JobKind, JobRecord, JobResult, JobState};
use crate::fs::session_files::{load_session_exact, save_session};
use crate::fs::stage_store::{load_stage, save_stage, update_stage};
use crate::handoff::completion::policy::effective_policy_hash;
use crate::handoff::{
    load_session_checkpoint, CompletionAttemptEvidence, CompletionCheckpoint, CompletionPhase,
};
use crate::models::review::Finding;
use crate::models::session::{Session, SessionStatus, SessionType};
use crate::models::stage::{AcceptanceCriterion, Stage, StageStatus, StageType};
use crate::stage_service::observer::stage_worktree_and_target;
pub(crate) use crate::test_git::git;
use crate::test_git::TestRepo;
use crate::verify::criteria::CachePolicy;
use crate::verify::review::fingerprint;
use crate::verify::review::store::{
    finding_id, next_round, write_round, RecordedFinding, ReviewRound, RECORD_VERSION,
};

pub(crate) const STAGE: &str = "stage-a";
pub(crate) const SESSION: &str = "session-a";

/// The reason of an `Ignored` outcome; any other outcome fails the test.
pub(crate) fn ignored(applied: Applied) -> String {
    match applied {
        Applied::Ignored(reason) => reason,
        other => panic!("expected Ignored, got {other:?}"),
    }
}

pub(crate) struct Fixture {
    _cache_env: crate::test_cache_env::CacheEnv,
    _dir: TempDir,
    pub(crate) repo: PathBuf,
    pub(crate) work_dir: PathBuf,
    pub(crate) worktree: PathBuf,
    stage_type: StageType,
    plan_version: u32,
}

impl Fixture {
    pub(crate) fn new(stage_type: StageType, plan_version: u32) -> Self {
        let cache_env = crate::test_cache_env::CacheEnv::pin();
        let dir = TempDir::new().expect("temp dir");
        let repo = dir.path().canonicalize().expect("canonical temp dir");
        TestRepo::builder().no_seed().init_in(&repo);
        fs::write(repo.join(".gitignore"), ".loom/\n.worktrees/\n").expect("write .gitignore");
        git(&repo, &["add", ".gitignore"]);
        git(&repo, &["commit", "-q", "-m", "initial"]);
        let worktree = repo.join(".worktrees").join(STAGE);
        if stage_type != StageType::Knowledge {
            let branch = format!("loom/{STAGE}");
            let path = worktree.to_str().unwrap();
            git(&repo, &["worktree", "add", "-q", "-b", &branch, path]);
        }
        let work_dir = repo.join(".loom").join("work");
        fs::create_dir_all(work_dir.join("signals")).expect("create state root");
        crate::git::worktree::capture_main_identity(&repo, &work_dir).expect("capture identity");
        let fixture = Self {
            _cache_env: cache_env,
            _dir: dir,
            repo,
            work_dir,
            worktree,
            stage_type,
            plan_version,
        };
        save_stage(&fixture.stage(), &fixture.work_dir).expect("save stage");
        fixture.write_plan();
        fixture.write_session();
        fixture
    }

    fn stage(&self) -> Stage {
        let knowledge = self.stage_type == StageType::Knowledge;
        Stage {
            id: STAGE.to_string(),
            name: STAGE.to_string(),
            status: StageStatus::Executing,
            session: Some(SESSION.to_string()),
            worktree: (!knowledge).then(|| STAGE.to_string()),
            working_dir: Some(".".to_string()),
            plan_version: self.plan_version,
            stage_type: self.stage_type,
            acceptance: vec![AcceptanceCriterion::Simple("true".to_string())],
            ..Default::default()
        }
    }

    /// A second Standard record, so that stage-a is not the plan's sole
    /// standard stage, whose completion is a confirming run.
    pub(crate) fn add_standard_peer(&self) {
        let peer = Stage {
            id: "stage-b".to_string(),
            name: "stage-b".to_string(),
            stage_type: StageType::Standard,
            ..Default::default()
        };
        save_stage(&peer, &self.work_dir).expect("save the second stage");
    }

    fn plan_path(&self) -> PathBuf {
        self.work_dir.join("PLAN-host.md")
    }

    fn write_plan(&self) {
        let yaml = format!(
            "loom:\n  version: 1\n  stages:\n    - id: {STAGE}\n      name: {STAGE}\n      working_dir: .\n      acceptance:\n        - \"true\"\n"
        );
        let plan = self.plan_path();
        let body = format!(
            "# Plan\n\n<!-- loom METADATA -->\n\n```yaml\n{yaml}```\n\n<!-- END loom METADATA -->\n"
        );
        fs::write(&plan, body).expect("write plan");
        let config = format!(
            "[plan]\nsource_path = \"{}\"\nplan_id = \"host\"\nplan_name = \"host\"\nbase_branch = \"main\"\n",
            plan.display()
        );
        fs::write(self.work_dir.join("config.toml"), config).expect("write config.toml");
    }

    /// The running session that owns the stage, and its signal file.
    fn write_session(&self) {
        let mut session = Session::new();
        session.id = SESSION.to_string();
        session.session_type = match self.stage_type {
            StageType::Knowledge => SessionType::Knowledge,
            _ => SessionType::Stage,
        };
        session.assign_to_stage(STAGE.to_string());
        session.status = SessionStatus::Running;
        save_session(&session, &self.work_dir).expect("save session");
        fs::write(self.signal_path(), "# Signal\n").expect("write signal");
    }

    fn signal_path(&self) -> PathBuf {
        self.work_dir.join("signals").join(format!("{SESSION}.md"))
    }

    /// The checkout a job verifies: the worktree, or the repository root for
    /// a knowledge stage.
    fn checkout(&self) -> &Path {
        match self.stage_type {
            StageType::Knowledge => &self.repo,
            _ => &self.worktree,
        }
    }

    pub(crate) fn head(&self) -> String {
        git(self.checkout(), &["rev-parse", "HEAD"])
    }

    /// Move HEAD (and the stage branch) with an empty commit; returns it.
    pub(crate) fn commit_empty(&self) -> String {
        git(
            self.checkout(),
            &["commit", "-q", "--allow-empty", "-m", "moved"],
        );
        self.head()
    }

    /// Save a current job record of `kind` for the checkout as it stands now,
    /// finished when `state` is terminal.
    pub(crate) fn record(&self, kind: JobKind, state: JobState) -> JobRecord {
        let tree_digest = match self.stage_type {
            StageType::Knowledge => digest::knowledge_tree_digest(&self.repo),
            _ => digest::tree_digest(&self.worktree),
        }
        .expect("tree digest");
        let now = Utc::now();
        let record = JobRecord {
            id: new_job_id(),
            submission_order: 0,
            stage_id: STAGE.to_string(),
            session_id: SESSION.to_string(),
            kind,
            head: self.head(),
            tree_digest,
            cache: CachePolicy::Use,
            criteria: None,
            contracts: false,
            state,
            requests: vec!["r1".to_string()],
            queued_at: now,
            started_at: Some(now),
            finished_at: state.is_terminal().then_some(now),
            pid: None,
            detail: None,
            at_base: false,
        };
        store::save_current(&self.work_dir, &record).expect("save current record");
        record
    }

    /// A finished job: its record, and a result with one outcome per entry of
    /// `outcomes` (none when empty) bound to the stage's current policy.
    pub(crate) fn finished(
        &self,
        kind: JobKind,
        state: JobState,
        outcomes: &[(&str, bool)],
    ) -> JobRecord {
        let record = self.record(kind, state);
        if !outcomes.is_empty() {
            let result = JobResult {
                job_id: record.id.clone(),
                head: record.head.clone(),
                passed: outcomes.iter().all(|(_, passed)| *passed),
                criteria: outcomes
                    .iter()
                    .map(|(label, passed)| outcome(label, *passed))
                    .collect(),
                error: None,
                policy_hash: Some(self.policy()),
            };
            store::save_result(&self.work_dir, STAGE, &result).expect("save result");
        }
        record
    }

    /// A job that passed one acceptance criterion.
    pub(crate) fn passed(&self) -> JobRecord {
        self.finished(
            JobKind::Complete,
            JobState::Passed,
            &[("acceptance-0", true)],
        )
    }

    pub(crate) fn policy(&self) -> String {
        effective_policy_hash(&self.load_stage(), &self.work_dir).expect("policy hash")
    }

    /// Amend the plan after a job ran, so the policy its result names is stale.
    pub(crate) fn amend_policy(&self) {
        let mut plan = fs::read_to_string(self.plan_path()).expect("read plan");
        plan.push_str("\nAmended after the run.\n");
        fs::write(self.plan_path(), plan).expect("write plan");
    }

    pub(crate) fn load_stage(&self) -> Stage {
        load_stage(STAGE, &self.work_dir).expect("load stage")
    }

    /// Record the next review round, well formed and without findings, at the
    /// worktree's change fingerprint as the daemon measures it, so the review
    /// gate passes. When `stale`, the round instead reviewed a change the
    /// worktree does not make, so the gate finds that file due for review.
    pub(crate) fn record_review(&self, stale: bool) {
        record_review_round(&self.work_dir, stale, 0);
    }

    /// Hand the stage to another session, as a handoff or a reset does.
    pub(crate) fn hand_stage_to_successor(&self) {
        update_stage(STAGE, &self.work_dir, |stage| {
            stage.session = Some("session-b".to_string());
            Ok(())
        })
        .expect("hand the stage over");
    }

    pub(crate) fn apply(&self, record: &JobRecord) -> anyhow::Result<Applied> {
        apply::apply_finished(&self.work_dir, record)
    }

    pub(crate) fn marked(&self, record: &JobRecord) -> bool {
        store::load_job_file(&self.work_dir, STAGE, &record.id, APPLIED_MARKER)
            .expect("read the applied marker")
            .is_some()
    }

    pub(crate) fn checkpoint(&self) -> Option<CompletionCheckpoint> {
        load_session_checkpoint(STAGE, SESSION, &self.work_dir).expect("load checkpoint")
    }

    pub(crate) fn latest(&self) -> CompletionAttemptEvidence {
        self.checkpoint()
            .expect("a completion checkpoint")
            .latest
            .expect("a latest attempt")
    }

    pub(crate) fn session_status(&self) -> SessionStatus {
        load_session_exact(&self.work_dir, SESSION)
            .expect("load session")
            .expect("the session record")
            .status
    }

    pub(crate) fn signal_exists(&self) -> bool {
        self.signal_path().exists()
    }

    /// The receipt of `record` is in the session's checkpoint.
    pub(crate) fn receipt_names(&self, record: &JobRecord) -> bool {
        self.checkpoint()
            .and_then(|checkpoint| checkpoint.accepted)
            .is_some_and(|receipt| {
                receipt.evidence_nonce == record.id && receipt.commit == record.head
            })
    }

    /// The latest attempt is the daemon's refusal of `record`, and the stage
    /// is untouched.
    pub(crate) fn assert_rejected(&self, record: &JobRecord) -> CompletionAttemptEvidence {
        let latest = self.latest();
        assert_eq!(latest.phase, CompletionPhase::DaemonRejected);
        assert_eq!(
            latest.external_failure_code.as_deref(),
            Some("daemon_rejected")
        );
        assert_eq!(latest.evidence_nonce, record.id);
        assert_eq!(latest.commit, record.head);
        assert!(
            latest.diagnostic_first_line.is_some(),
            "the refusal names a binding"
        );
        let stage = self.load_stage();
        assert_eq!(stage.status, StageStatus::Executing);
        assert_eq!(stage.completed_commit, None);
        assert!(!self.receipt_names(record), "a refused run has no receipt");
        latest
    }
}

/// Record the stage's next review round with `open_findings` open findings,
/// as [`Fixture::record_review`] describes.
pub(crate) fn record_review_round(work_dir: &Path, stale: bool, open_findings: usize) {
    let stage = load_stage(STAGE, work_dir).expect("load stage");
    let (repo, target) =
        stage_worktree_and_target(work_dir, &stage).expect("the stage's worktree and target");
    let mut seen = fingerprint::compute_local(&repo, &target).expect("the fingerprint");
    if stale {
        let dropped = ("dropped.rs".to_string(), Some(b"reviewed".to_vec()));
        seen = fingerprint::fingerprint_from(&seen.base, &[dropped]);
    }
    let number = next_round(work_dir, STAGE).expect("the next round");
    let findings = (1..=open_findings)
        .map(|k| RecordedFinding {
            id: finding_id(number, k),
            finding: Finding {
                severity: "high".to_string(),
                file: "src/lib.rs".to_string(),
                line: 1,
                claim: "an open finding".to_string(),
                scenario: None,
                rule: None,
            },
        })
        .collect();
    let round = ReviewRound {
        version: RECORD_VERSION,
        round: number,
        agent_id: "reviewer".to_string(),
        harvested_at: Utc::now(),
        fingerprint: seen.value,
        base: seen.base,
        files: seen.files,
        malformed: None,
        scope: None,
        findings,
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
        dropped_scope: Vec::new(),
    };
    write_round(work_dir, STAGE, &round).expect("record the review round");
}

fn outcome(label: &str, passed: bool) -> CriterionOutcome {
    let summary = if passed {
        format!("✓ {label}")
    } else {
        format!("✗ {label}: boom")
    };
    CriterionOutcome {
        label: label.to_string(),
        passed,
        summary,
        log: None,
        duration_ms: None,
        origin: None,
    }
}
