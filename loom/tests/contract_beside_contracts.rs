//! Contract `writer-question-parks-writer-only`: a question reaches loom
//! through `loom stage waiting` and `loom stage resume`, run by the question
//! hooks with the asking session's environment. The contract writer's question
//! marks the writer alone; the stage session's question parks the stage.

use std::fs;
use std::path::{Path, PathBuf};

use loom::fs::session_files::save_session;
use loom::fs::stage_store::{load_stage, save_stage};
use loom::models::session::{Session, SessionStatus};
use loom::models::stage::{Stage, StageStatus, StageType};
use loom::plan::schema::ContractSpec;
use serde_json::Value;
use tempfile::TempDir;

#[path = "test_support/mod.rs"]
mod test_support;

const STAGE: &str = "s1";

struct Fixture {
    _dir: TempDir,
    root: PathBuf,
    work: PathBuf,
    implementer: String,
    writer: String,
}

impl Fixture {
    /// An `Executing` version 2 stage with a `Running` stage session and a
    /// `Running` contract writer beside it.
    fn new() -> Self {
        let dir = TempDir::new().expect("create fixture dir");
        let root = fs::canonicalize(dir.path())
            .expect("canonicalize fixture dir")
            .join("repo");
        let work = root.join(".loom/work");
        fs::create_dir_all(&work).expect("create work dir");
        let mut implementer = Session::new();
        implementer.assign_to_stage(STAGE.to_string());
        let mut writer = Session::new_contract(STAGE);
        for session in [&mut implementer, &mut writer] {
            session.status = SessionStatus::Running;
            save_session(session, &work).expect("save session");
        }
        let mut stage = Stage {
            id: STAGE.to_string(),
            status: StageStatus::Executing,
            plan_version: 2,
            stage_type: StageType::Standard,
            session: Some(implementer.id.clone()),
            contracts: vec![ContractSpec {
                id: "rejects-x".to_string(),
                file: "tests/test_x_contract.py".to_string(),
                test: Some("tests/test_x_contract.py::test_rejects_x".to_string()),
                runner: Some("pytest".to_string()),
                cwd: None,
                scenario: "x arrives".to_string(),
                rejects: "accepting x".to_string(),
            }],
            ..Stage::new(STAGE.to_string(), None)
        };
        stage.unit_record.contract_session = Some(writer.id.clone());
        save_stage(&stage, &work).expect("save stage");
        Self {
            _dir: dir,
            root,
            work,
            implementer: implementer.id,
            writer: writer.id,
        }
    }

    /// Run `loom stage <verb> s1` as the question hooks do for `session`.
    fn stage_command(&self, verb: &str, session: &str) {
        let output = test_support::loom_command()
            .args(["stage", verb, STAGE])
            .current_dir(&self.root)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("HOME", self.home())
            .env("LOOM_HOOK_CONTEXT", "1")
            .env("LOOM_STAGE_ID", STAGE)
            .env("LOOM_SESSION_ID", session)
            .env("LOOM_WORK_DIR", &self.work)
            .output()
            .expect("run loom");
        assert!(
            output.status.success(),
            "loom stage {verb} for {session}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn home(&self) -> &Path {
        self.root.parent().expect("the repository has a parent")
    }

    fn marker(&self) -> PathBuf {
        self.work
            .join("contracts")
            .join(STAGE)
            .join("writer-waiting")
    }

    fn stage(&self) -> Stage {
        load_stage(STAGE, &self.work).expect("load stage")
    }

    /// The whole stage record, for a before-and-after comparison.
    fn record(&self) -> Value {
        serde_json::to_value(self.stage()).expect("serialize stage")
    }

    fn assert_status(&self, expected: StageStatus, after: &str) {
        assert_eq!(self.stage().status, expected, "after {after}");
    }
}

#[test]
fn writer_question_parks_writer_only() {
    let fixture = Fixture::new();
    let (writer, implementer) = (fixture.writer.as_str(), fixture.implementer.as_str());
    let before = fixture.record();

    fixture.stage_command("waiting", writer);
    fixture.assert_status(StageStatus::Executing, "the writer's question");
    let marker = fs::read_to_string(fixture.marker()).expect("the writer's marker exists");
    assert_eq!(marker.trim(), writer, "the marker names the writer");
    assert_eq!(
        fixture.record(),
        before,
        "the writer's question leaves the stage record unchanged"
    );

    fixture.stage_command("resume", writer);
    assert!(!fixture.marker().exists(), "the answer removes the marker");
    fixture.assert_status(StageStatus::Executing, "the writer's answer");

    fixture.stage_command("waiting", implementer);
    fixture.assert_status(StageStatus::WaitingForInput, "the stage session's question");
    assert!(
        !fixture.marker().exists(),
        "the stage session's question is not the writer's"
    );

    fixture.stage_command("resume", writer);
    fixture.assert_status(
        StageStatus::WaitingForInput,
        "a writer's answer during the stage session's wait",
    );

    fixture.stage_command("resume", implementer);
    fixture.assert_status(StageStatus::Executing, "the stage session's answer");
}
