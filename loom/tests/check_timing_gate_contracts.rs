//! Contract for the one timing refusal an in-session `loom check` keeps: a
//! writing worker still out. A recorded review round, an integration-verify
//! stage with no round, and a read-only agent (the logic prober) being out all
//! relay the full check ("Host job: requested (check, " on stdout, exit 0),
//! while a writing worker out exits 3, names the worker on stderr and writes no
//! request ticket.

#[path = "integration/helpers.rs"]
#[allow(dead_code)]
mod helpers;
#[path = "host_job_fixture/mod.rs"]
#[allow(dead_code)]
mod host_job_fixture;

use std::fs;
use std::path::Path;
use std::process::Output;

use host_job_fixture::{build_fixture, Fixture, SESSION, STAGE};
use loom::fs::stage_store::update_stage;
use loom::models::stage::StageType;
use loom::verify::review::store::{write_round, ReviewRound, RECORD_VERSION};
use serial_test::serial;

/// The exit code of a timing refusal.
const REFUSED: i32 = 3;

fn start_worker(work_dir: &Path, agent_type: &str, agent_id: &str) {
    let dir = work_dir.join("subagents").join(STAGE);
    fs::create_dir_all(&dir).unwrap();
    let row = serde_json::json!({
        "stage_id": STAGE,
        "loom_session_id": SESSION,
        "parent_session_id": "parent",
        "agent_id": agent_id,
        "agent_type": agent_type,
        "ts": chrono::Utc::now().to_rfc3339(),
    });
    fs::write(dir.join("starts.jsonl"), format!("{row}\n")).unwrap();
}

fn record_round(work_dir: &Path) {
    let round = ReviewRound {
        version: RECORD_VERSION,
        round: 1,
        agent_id: "reviewer-1".to_string(),
        harvested_at: chrono::Utc::now(),
        fingerprint: "sha256:0000".to_string(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        malformed: None,
        scope: None,
        findings: Vec::new(),
        resolved: Vec::new(),
        unresolved: Vec::new(),
        suggestion_memory_ids: Vec::new(),
    };
    write_round(work_dir, STAGE, &round).unwrap();
}

fn check(fx: &Fixture) -> Output {
    let mut command = fx.session_loom();
    command.args(["check", STAGE]);
    command.output().unwrap()
}

fn tickets(fx: &Fixture) -> usize {
    fs::read_dir(&fx.scratch_dir)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "req"))
        .count()
}

fn assert_requested(output: &Output) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stdout}\n{stderr}");
    assert!(
        stdout.starts_with("Host job: requested (check, "),
        "{stdout}"
    );
}

fn make_integration_verify(fx: &Fixture) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.stage_type = StageType::IntegrationVerify;
        stage.plan_version = 2;
        Ok(())
    })
    .expect("update stage record");
}

#[test]
#[serial]
fn only_the_worker_refusal_remains() {
    let fx = build_fixture(&["true"]);
    record_round(&fx.work_dir);
    assert_requested(&check(&fx));

    let fx = build_fixture(&["true"]);
    make_integration_verify(&fx);
    assert_requested(&check(&fx));

    let fx = build_fixture(&["true"]);
    start_worker(&fx.work_dir, "loom-logic-prober", "prober-1");
    assert_requested(&check(&fx));

    let fx = build_fixture(&["true"]);
    start_worker(&fx.work_dir, "loom-software-engineer", "agent-7");
    let refused = check(&fx);
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(REFUSED), "{stderr}");
    assert!(
        stderr.contains("loom-software-engineer agent-7"),
        "{stderr}"
    );
    assert_eq!(tickets(&fx), 0, "a refusal writes no ticket");
}
