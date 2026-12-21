//! Contract for the one timing refusal of a stage's in-session `loom check`: a
//! check while a writing worker is out is refused before any request ticket is
//! written, `--force` overrides it, and a reviewer being out does not refuse.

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

fn check(fx: &Fixture, flags: &[&str]) -> Output {
    let mut command = fx.session_loom();
    command.args(["check", STAGE]).args(flags);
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

#[test]
#[serial]
fn a_worker_out_refuses_before_any_ticket_and_force_relays() {
    let fx = build_fixture(&["true"]);
    start_worker(&fx.work_dir, "loom-software-engineer", "agent-7");

    let refused = check(&fx, &[]);

    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert_eq!(refused.status.code(), Some(REFUSED), "{stderr}");
    assert!(
        stderr.contains("loom-software-engineer agent-7"),
        "{stderr}"
    );
    assert!(stderr.contains("--force"), "{stderr}");
    assert_eq!(tickets(&fx), 0, "a refusal writes no ticket");

    assert_requested(&check(&fx, &["--force"]));
    assert_eq!(tickets(&fx), 1);
}

#[test]
#[serial]
fn a_reviewer_out_does_not_refuse() {
    let fx = build_fixture(&["true"]);
    start_worker(&fx.work_dir, "loom-code-reviewer", "reviewer-1");

    assert_requested(&check(&fx, &[]));
}
