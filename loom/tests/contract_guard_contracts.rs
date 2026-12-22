//! Frozen contracts for stage contract-guard: the daemon refuses a stage
//! session's commit of a contract or harness file before the freeze, refuses a
//! changed frozen file after it and puts the frozen copy back, and a full check
//! of a stage whose contracts were never frozen does not pass.
//!
//! A commit is relayed as the relay hook leaves it, an entry in the session's
//! inbox, and applied by `Orchestrator::drain_session_inboxes`, the pass the
//! daemon runs on every tick.

use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;
use loom::fs::inbox::{read_ledger, write_entry, LedgerOutcome, WriteOutcome};
use loom::fs::session_files::save_session;
use loom::fs::stage_store::save_stage;
use loom::models::session::{Session, SessionStatus, SessionType};
use loom::models::stage::{CommandConfinement, Stage, StageStatus, StageType};
use loom::orchestrator::{Orchestrator, OrchestratorConfig};
use loom::plan::graph::ExecutionGraph;
use loom::plan::schema::{ContractSpec, StageDefinition};
use loom::relay::{AgentRole, InboxEntry, RequestKind};
use loom::utils::sha256_hex;
use loom::verify::contracts::completion;
use loom::verify::contracts::store::{
    write_freeze, FreezeRecord, FrozenContract, FrozenFile, FREEZE_RECORD_VERSION,
};
use serial_test::serial;
use tempfile::TempDir;
use uuid::Uuid;

#[path = "test_support/mod.rs"]
mod test_support;
use test_support::git_repo::{git, TestRepo};
use test_support::{isolated_loom_home, write_main_checkout_identity};

const STAGE: &str = "guarded-stage";
const SESSION: &str = "guarded-session";
const CONTRACT_ID: &str = "rejects-empty-order";

/// The file names of one project layout.
struct Shape {
    runner: &'static str,
    contract_file: &'static str,
    test: &'static str,
    frozen: &'static str,
    harness: Option<&'static str>,
    source: &'static str,
}

const PYTEST: Shape = Shape {
    runner: "pytest",
    contract_file: "tests/test_orders.py",
    test: "tests/test_orders.py::test_rejects_empty_order",
    frozen: "def test_rejects_empty_order():\n    assert False\n",
    harness: Some("tests/fixtures/**"),
    source: "src/orders.py",
};

const CARGO: Shape = Shape {
    runner: "cargo-test",
    contract_file: "tests/orders_contract.rs",
    test: "rejects_empty_order",
    frozen: "#[test]\nfn rejects_empty_order() {\n    panic!();\n}\n",
    harness: None,
    source: "src/orders.rs",
};

const SHAPES: [Shape; 2] = [PYTEST, CARGO];

impl Shape {
    /// An executing plan v2 `standard` stage owned by [`SESSION`]. Its commands
    /// inherit the environment, so no check creates a stage cache on the host.
    fn stage(&self) -> Stage {
        let mut stage = Stage {
            id: STAGE.to_string(),
            name: STAGE.to_string(),
            status: StageStatus::Executing,
            stage_type: StageType::Standard,
            plan_version: 2,
            session: Some(SESSION.to_string()),
            worktree: Some(STAGE.to_string()),
            contracts: vec![ContractSpec {
                id: CONTRACT_ID.to_string(),
                file: self.contract_file.to_string(),
                test: Some(self.test.to_string()),
                runner: Some(self.runner.to_string()),
                cwd: None,
                scenario: "an order without lines arrives".to_string(),
                rejects: "accepting it".to_string(),
            }],
            harness: self.harness.iter().map(|glob| glob.to_string()).collect(),
            ..Stage::default()
        };
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage
    }

    /// Freeze the contract file at `self.frozen`.
    fn freeze(&self, work_dir: &Path) {
        let record = FreezeRecord {
            version: FREEZE_RECORD_VERSION,
            stage_id: STAGE.to_string(),
            session_id: "contract-writer".to_string(),
            frozen_at: Utc::now(),
            base: "main".to_string(),
            files: vec![FrozenFile {
                path: self.contract_file.to_string(),
                sha256: sha256_hex(self.frozen.as_bytes()),
            }],
            contracts: vec![FrozenContract {
                id: CONTRACT_ID.to_string(),
                adapter: Some(self.runner.to_string()),
                outcome: "failed".to_string(),
                exit_code: Some(1),
                file: Some(self.contract_file.to_string()),
                cwd: Some(".".to_string()),
                test: Some(self.test.to_string()),
            }],
        };
        let copies = [(
            self.contract_file.to_string(),
            self.frozen.as_bytes().to_vec(),
        )];
        write_freeze(work_dir, &record, &copies).expect("write the freeze record");
    }
}

/// A repository with the stage's registered worktree, its state directory, and
/// a live stage session that owns the stage.
struct Fixture {
    _repo: TempDir,
    root: PathBuf,
    work_dir: PathBuf,
    worktree: PathBuf,
}

/// How the daemon settled one relayed commit.
#[derive(Debug)]
struct Settled {
    outcome: Option<LedgerOutcome>,
    reason: String,
}

impl Fixture {
    fn new(shape: &Shape) -> Self {
        isolated_loom_home();
        let repo = TestRepo::new();
        let root = repo.path().to_path_buf();
        let hooks = root.join(".git").join("hooks");
        git(&root, &["config", "gpg.format", "openpgp"]);
        git(
            &root,
            &["config", "core.hooksPath", hooks.to_str().unwrap()],
        );
        let worktree = root.join(".worktrees").join(STAGE);
        let branch = format!("loom/{STAGE}");
        let path = worktree.to_str().unwrap();
        git(&root, &["worktree", "add", "-q", "-b", &branch, path]);

        let work_dir = root.join(".loom").join("work");
        write_main_checkout_identity(&root, &work_dir);
        save_live_session(&work_dir, &worktree);
        save_stage(&shape.stage(), &work_dir).expect("save the stage record");
        Self {
            _repo: repo.into_temp_dir(),
            root,
            work_dir,
            worktree,
        }
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.worktree.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    /// Write `content` to `path` in the worktree and stage it.
    fn stage_file(&self, path: &str, content: &str) {
        self.write(path, content);
        git(&self.worktree, &["add", "--", path]);
    }

    fn content(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.worktree.join(path)).ok()
    }

    fn tip(&self) -> String {
        let reference = format!("refs/heads/loom/{STAGE}");
        git(&self.root, &["rev-parse", &reference])
    }

    /// Relay `loom stage commit` for the index as it stands and let the daemon
    /// settle it.
    fn commit(&self) -> Settled {
        let id = Uuid::new_v4().simple().to_string();
        let entry = InboxEntry {
            v: 1,
            id: id.clone(),
            kind: RequestKind::Commit,
            relayed_at: Utc::now(),
            session_id: SESSION.to_string(),
            stage_id: STAGE.to_string(),
            agent: AgentRole::Main,
            tool_use_id: None,
            payload: serde_json::json!({
                "message": "feat(orders): take orders",
                "expected_head": git(&self.worktree, &["rev-parse", "HEAD"]),
                "expected_tree": git(&self.worktree, &["write-tree"]),
            }),
        };
        let written = write_entry(&self.work_dir, &entry).expect("relay the commit");
        assert_eq!(written, WriteOutcome::Written);
        self.drain();
        let ledger = read_ledger(&self.work_dir, SESSION).expect("read the ledger");
        let settled = ledger
            .into_iter()
            .rev()
            .find(|record| record.id == id)
            .expect("the daemon settled the commit");
        Settled {
            outcome: settled.outcome,
            reason: settled.reason.unwrap_or_default(),
        }
    }

    fn drain(&self) {
        let graph = ExecutionGraph::build(vec![StageDefinition {
            id: STAGE.to_string(),
            name: STAGE.to_string(),
            working_dir: ".".to_string(),
            ..Default::default()
        }])
        .expect("build the graph");
        let config = OrchestratorConfig {
            work_dir: self.work_dir.clone(),
            repo_root: self.root.clone(),
            manual_mode: true,
            enable_skill_routing: false,
            ..Default::default()
        };
        let mut orchestrator = Orchestrator::new(config, graph).expect("construct orchestrator");
        orchestrator.drain_session_inboxes();
    }

    /// Commit the index and require a refusal that holds every one of `words`
    /// and leaves the branch where it was.
    fn assert_refused(&self, words: &[&str]) {
        let before = self.tip();
        let settled = self.commit();
        assert_eq!(
            settled.outcome,
            Some(LedgerOutcome::Refused),
            "expected a refusal holding {words:?}: {settled:?}"
        );
        for word in words {
            assert!(
                settled.reason.contains(word),
                "the refusal does not hold {word:?}: {}",
                settled.reason
            );
        }
        assert_eq!(self.tip(), before, "a refused commit moved the branch");
    }

    /// Commit the index and require that the branch takes exactly that tree.
    fn assert_applied(&self) {
        let tree = git(&self.worktree, &["write-tree"]);
        let before = self.tip();
        let settled = self.commit();
        assert_eq!(settled.outcome, Some(LedgerOutcome::Applied), "{settled:?}");
        let tip = self.tip();
        assert_ne!(tip, before, "an applied commit left the branch unmoved");
        let committed = git(&self.root, &["rev-parse", &format!("{tip}^{{tree}}")]);
        assert_eq!(committed, tree);
    }
}

/// The record of a running stage session, with this test process as its live
/// process.
fn save_live_session(work_dir: &Path, worktree: &Path) {
    let mut session = Session::new();
    session.id = SESSION.to_string();
    session.session_type = SessionType::Stage;
    session.stage_id = Some(STAGE.to_string());
    session.tracking_key = Session::derive_tracking_key(STAGE, SessionType::Stage);
    session.status = SessionStatus::Running;
    session.worktree_path = Some(worktree.to_path_buf());
    save_session(&session, work_dir).expect("save the session record");

    let pid = std::process::id();
    let started = loom::process::process_start_time(pid).expect("own process start time");
    let pids = work_dir.join("pids");
    fs::create_dir_all(&pids).unwrap();
    let file = pids.join(format!("{}-{SESSION}.pid", session.tracking_key));
    fs::write(file, format!("{pid}\n{started}\n")).unwrap();
}

#[test]
#[serial]
fn commit_before_freeze_touching_contract_refused() {
    const WRITER_ONLY: &str = "written only by its contract writer until the freeze";
    for shape in SHAPES {
        let fx = Fixture::new(&shape);
        let draft = format!("{}\n", shape.frozen);
        fx.stage_file(shape.contract_file, &draft);
        fx.assert_refused(&[shape.contract_file, WRITER_ONLY]);
        assert_eq!(
            fx.content(shape.contract_file),
            Some(draft),
            "before the freeze the file is the writer's: the daemon leaves it alone"
        );
        git(&fx.worktree, &["reset", "-q"]);

        if shape.harness.is_some() {
            let fixture = "tests/fixtures/orders/empty.json";
            fx.stage_file(fixture, "{}\n");
            fx.assert_refused(&[fixture, WRITER_ONLY]);
            git(&fx.worktree, &["reset", "-q"]);
        }

        // The writer's files are still there, untracked, beside this commit.
        fx.stage_file(shape.source, "\n");
        fx.assert_applied();
    }
}

#[test]
#[serial]
fn commit_after_freeze_changing_frozen_file_refused() {
    const DISPUTE: &str = "a contract change goes through a contract dispute";
    for shape in SHAPES {
        let fx = Fixture::new(&shape);
        let frozen = Some(shape.frozen.to_string());
        fx.write(shape.contract_file, shape.frozen);
        shape.freeze(&fx.work_dir);

        // Changed before the branch ever held it.
        fx.stage_file(shape.contract_file, "\n");
        fx.assert_refused(&[shape.contract_file, DISPUTE]);
        assert_eq!(fx.content(shape.contract_file), frozen);

        // The copy the daemon put back, staged again, commits.
        git(&fx.worktree, &["add", "--", shape.contract_file]);
        fx.stage_file(shape.source, "\n");
        fx.assert_applied();

        // Changed after the branch holds it.
        fx.stage_file(shape.contract_file, &format!("{}\n", shape.frozen));
        fx.assert_refused(&[shape.contract_file, DISPUTE]);
        assert_eq!(fx.content(shape.contract_file), frozen);

        // `git rm` takes the emptied directory with the file.
        git(&fx.worktree, &["rm", "-q", "-f", "--", shape.contract_file]);
        assert_eq!(fx.content(shape.contract_file), None);
        fx.assert_refused(&[shape.contract_file, DISPUTE]);
        assert_eq!(fx.content(shape.contract_file), frozen);
    }
}

#[test]
#[serial]
fn unfrozen_check_does_not_pass() {
    isolated_loom_home();
    for shape in SHAPES {
        let temp = TempDir::new().unwrap();
        let root = temp.path().canonicalize().unwrap();
        let work_dir = root.join(".loom").join("work");
        fs::create_dir_all(&work_dir).unwrap();
        let stage = shape.stage();

        let check = completion::unfrozen_check(&stage, &work_dir)
            .unwrap()
            .expect("an unfrozen stage has a finding");
        assert!(!check.passed(), "an unfrozen stage passed its check");
        let error = format!("{:#}", check.into_result(STAGE).unwrap_err());
        assert!(error.contains("contracts are not frozen"), "{error}");

        let refusal = completion::check(&stage, &work_dir, &root, &root, None).unwrap_err();
        let refusal = format!("{refusal:#}");
        assert!(
            refusal.contains("the contract writer is still working beside you"),
            "{refusal}"
        );

        let without_contracts = Stage {
            contracts: Vec::new(),
            ..stage.clone()
        };
        let integration_verify = Stage {
            stage_type: StageType::IntegrationVerify,
            ..stage.clone()
        };
        for other in [&without_contracts, &integration_verify] {
            let found = completion::unfrozen_check(other, &work_dir).unwrap();
            assert!(found.is_none(), "{:?} stage", other.stage_type);
        }

        shape.freeze(&work_dir);
        let found = completion::unfrozen_check(&stage, &work_dir).unwrap();
        assert!(found.is_none(), "a frozen stage still counts as unfrozen");
    }
}
