//! Contract `unfrozen-writer-not-quiet`: the contract writer beside a stage
//! session writes the stage's tree, so a full `loom check` is refused while it
//! lives. Its session record and process decide that, never the stage's
//! `contract_session` alone.

#[path = "integration/helpers.rs"]
#[allow(dead_code)]
mod helpers;
#[path = "host_job_fixture/mod.rs"]
#[allow(dead_code)]
mod host_job_fixture;

use std::fs;
use std::process::{Command, Output};

use host_job_fixture::{build_fixture, Fixture, STAGE};
use loom::fs::session_files::save_session;
use loom::fs::stage_store::update_stage;
use loom::models::session::{Session, SessionStatus};
use loom::plan::schema::ContractSpec;
use loom::process::process_start_time;
use serial_test::serial;

/// The exit code of a timing refusal.
const REFUSED: i32 = 3;

/// The fixture's stage with contracts declared and nothing frozen, naming a
/// `Running` contract writer whose process is `pid`.
fn fixture_with_writer(pid: u32) -> (Fixture, Session) {
    let fx = build_fixture(&["true"]);
    let mut writer = Session::new_contract(STAGE);
    writer.status = SessionStatus::Running;
    writer.pid = Some(pid);
    writer.worktree_path = Some(fx.worktree.clone());
    save_session(&writer, &fx.work_dir).unwrap();
    // A process that ended has no start time left to read.
    let start_time = process_start_time(pid).unwrap_or(1);
    let identity = format!("{}-{}.pid", writer.tracking_key, writer.id);
    fs::write(
        fx.work_dir.join("pids").join(identity),
        format!("{pid}\n{start_time}\n"),
    )
    .unwrap();
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.plan_version = 2;
        stage.contracts = vec![ContractSpec {
            id: "rejects-x".to_string(),
            file: "tests/test_x_contract.py".to_string(),
            test: Some("tests/test_x_contract.py::test_rejects_x".to_string()),
            runner: Some("pytest".to_string()),
            cwd: None,
            scenario: "x arrives".to_string(),
            rejects: "accepting x".to_string(),
        }];
        stage.unit_record.contract_session = Some(writer.id.clone());
        Ok(())
    })
    .unwrap();
    (fx, writer)
}

/// The pid of a child that exited and was reaped.
fn ended_pid() -> u32 {
    let mut child = Command::new("true").spawn().unwrap();
    child.wait().unwrap();
    child.id()
}

fn check(fx: &Fixture) -> Output {
    fx.session_loom().args(["check", STAGE]).output().unwrap()
}

fn tickets(fx: &Fixture) -> usize {
    fs::read_dir(&fx.scratch_dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "req"))
        .count()
}

fn assert_requested(fx: &Fixture, case: &str) {
    let output = check(fx);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{case}: {stdout}\n{stderr}");
    assert!(
        stdout.starts_with("Host job: requested (check, "),
        "{case}: {stdout}"
    );
    assert_eq!(tickets(fx), 1, "{case}");
}

#[test]
#[serial]
fn unfrozen_writer_not_quiet() {
    let (fx, mut writer) = fixture_with_writer(std::process::id());
    assert!(!fx.work_dir.join("subagents").exists());

    let refused = check(&fx);

    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(REFUSED), "{stderr}");
    assert!(stderr.contains(&writer.id), "{stderr}");
    assert_eq!(tickets(&fx), 0, "a refusal writes no ticket");

    writer.status = SessionStatus::Completed;
    save_session(&writer, &fx.work_dir).unwrap();
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.unit_record.contract_session = None;
        Ok(())
    })
    .unwrap();
    assert_requested(&fx, "a retired writer");

    let (fx, _) = fixture_with_writer(ended_pid());
    assert_requested(&fx, "a writer whose process is gone");
}
