//! Contract for the timing rules of an in-session full `loom check` reading the
//! review rounds fail closed: a standard stage's full check is refused once a
//! well-formed unscoped round is recorded and when the round store cannot be
//! read; an integration-verify full check is refused before a round, while a
//! finding is open, while a worker or reviewer is out and when the store cannot
//! be read. Selections and `--force` keep their rules, a refusal writes no
//! request ticket, and reading the rounds creates nothing.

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
use loom::verify::review::report::{parse_review, ParsedReview};
use loom::verify::review::store::{
    finding_id, write_round, RecordedFinding, ReviewRound, RECORD_VERSION,
};
use serde_json::json;
use serial_test::serial;

/// The exit code of a timing refusal.
const REFUSED: i32 = 3;

fn check(fx: &Fixture, flags: &[&str]) -> Output {
    let mut command = fx.session_loom();
    command.args(["check", STAGE]).args(flags);
    command.output().expect("run loom check")
}

fn tickets(fx: &Fixture) -> usize {
    fs::read_dir(&fx.scratch_dir)
        .expect("list scratch dir")
        .filter_map(Result::ok)
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "req"))
        .count()
}

/// Exit 0 and a requested host job.
fn assert_requested(fx: &Fixture, flags: &[&str]) {
    let output = check(fx, flags);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "{flags:?}\n{stdout}\n{stderr}"
    );
    assert!(
        stdout.starts_with("Host job: requested (check, "),
        "{flags:?}\n{stdout}"
    );
}

/// Exit 3 and no new request ticket; returns stderr.
fn assert_refused(fx: &Fixture, flags: &[&str]) -> String {
    let before = tickets(fx);
    let output = check(fx, flags);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert_eq!(output.status.code(), Some(REFUSED), "{flags:?}\n{stderr}");
    assert_eq!(tickets(fx), before, "a refusal writes no ticket: {stderr}");
    stderr
}

fn start_worker(work_dir: &Path, agent_type: &str, agent_id: &str) {
    let dir = work_dir.join("subagents").join(STAGE);
    fs::create_dir_all(&dir).expect("create subagents dir");
    let row = json!({
        "stage_id": STAGE,
        "loom_session_id": SESSION,
        "parent_session_id": "parent",
        "agent_id": agent_id,
        "agent_type": agent_type,
        "ts": chrono::Utc::now().to_rfc3339(),
    });
    fs::write(dir.join("starts.jsonl"), format!("{row}\n")).expect("write start row");
}

/// The harvest of a block holding one finding of `severity`.
fn harvest(severity: &str) -> ParsedReview {
    let finding = json!({
        "file": "src/a.rs",
        "line": 7,
        "claim": "a() drops the error",
        "scenario": "a failing read -> silent success",
        "severity": severity,
    });
    let text = format!(
        "```loom-review\n{}\n```\n",
        json!({ "findings": [finding] })
    );
    parse_review(&text).expect("a well-formed loom-review block parses")
}

/// Record `parsed` as well-formed unscoped round 1.
fn record_round(fx: &Fixture, parsed: &ParsedReview) {
    let findings = parsed
        .findings
        .iter()
        .enumerate()
        .map(|(index, finding)| RecordedFinding {
            id: finding_id(1, index + 1),
            finding: finding.clone(),
        })
        .collect();
    let round = ReviewRound {
        version: RECORD_VERSION,
        round: 1,
        agent_id: "reviewer-1".to_string(),
        harvested_at: chrono::Utc::now(),
        fingerprint: "sha256:0000".to_string(),
        base: String::new(),
        behaviour: Default::default(),
        files: Default::default(),
        scope: None,
        malformed: None,
        findings,
        resolved: parsed.resolved.clone(),
        unresolved: parsed.unresolved.clone(),
        suggestion_memory_ids: Vec::new(),
    };
    write_round(&fx.work_dir, STAGE, &round).expect("write review round");
}

/// `reviews/<stage>/round-1.json` holding the single character `{`.
fn damage_round_store(fx: &Fixture) {
    let dir = fx.work_dir.join("reviews").join(STAGE);
    fs::create_dir_all(&dir).expect("create reviews dir");
    fs::write(dir.join("round-1.json"), "{").expect("write damaged round");
}

/// The damaged store holds the damaged round and nothing else.
fn assert_store_untouched(fx: &Fixture) {
    let dir = fx.work_dir.join("reviews").join(STAGE);
    let mut names: Vec<String> = fs::read_dir(&dir)
        .expect("list reviews dir")
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(
        names,
        ["round-1.json"],
        "reading the rounds creates nothing"
    );
    let held = fs::read_to_string(dir.join("round-1.json")).expect("read damaged round");
    assert_eq!(held, "{");
}

fn make_integration_verify(fx: &Fixture) {
    update_stage(STAGE, &fx.work_dir, |stage| {
        stage.stage_type = StageType::IntegrationVerify;
        stage.plan_version = 2;
        Ok(())
    })
    .expect("update stage record");
}

fn integration_verify_fixture() -> Fixture {
    let fx = build_fixture(&["true"]);
    make_integration_verify(&fx);
    fx
}

/// (a) A standard stage with no round: the full check runs, and reading the
/// absent store creates nothing.
fn standard_without_a_round_is_requested() {
    let fx = build_fixture(&["true"]);
    assert_requested(&fx, &[]);
    assert!(
        !fx.work_dir.join("reviews").exists(),
        "reading the rounds creates no reviews directory"
    );
}

/// (b) A standard stage with a recorded unscoped round.
fn standard_with_a_round_refuses_a_full_check_only() {
    let fx = build_fixture(&["true"]);
    record_round(&fx, &ParsedReview::default());
    let stderr = assert_refused(&fx, &[]);
    assert!(stderr.contains("a review round is recorded"), "{stderr}");
    assert_requested(&fx, &["--criterion", "0"]);
    assert_requested(&fx, &["--force"]);
}

/// (c) A standard stage whose round store cannot be read.
fn standard_with_an_unreadable_store_fails_closed() {
    let fx = build_fixture(&["true"]);
    damage_round_store(&fx);
    let stderr = assert_refused(&fx, &[]);
    assert!(stderr.contains("cannot be read"), "{stderr}");
    assert!(stderr.contains("--force"), "{stderr}");
    assert_store_untouched(&fx);
    assert_requested(&fx, &["--criterion", "0"]);
    assert_requested(&fx, &["--force"]);
}

/// (d) to (g): the integration-verify review rules.
fn integration_verify_review_rules() {
    let fx = integration_verify_fixture();
    assert_refused(&fx, &[]);

    let fx = integration_verify_fixture();
    record_round(&fx, &harvest("minor"));
    assert_requested(&fx, &[]);

    let fx = integration_verify_fixture();
    record_round(&fx, &harvest("major"));
    let stderr = assert_refused(&fx, &[]);
    assert!(stderr.contains(&finding_id(1, 1)), "{stderr}");

    let fx = integration_verify_fixture();
    damage_round_store(&fx);
    let stderr = assert_refused(&fx, &[]);
    assert!(stderr.contains("cannot be read"), "{stderr}");
    assert_store_untouched(&fx);
}

/// (h) and (i): the worker and reviewer rules of both stage kinds.
fn worker_and_reviewer_rules() {
    let fx = integration_verify_fixture();
    record_round(&fx, &ParsedReview::default());
    start_worker(&fx.work_dir, "loom-code-reviewer", "reviewer-2");
    assert_refused(&fx, &[]);

    let fx = build_fixture(&["true"]);
    start_worker(&fx.work_dir, "loom-software-engineer", "agent-7");
    let stderr = assert_refused(&fx, &[]);
    assert!(stderr.contains("loom-software-engineer"), "{stderr}");
    assert!(stderr.contains("agent-7"), "{stderr}");
    assert_refused(&fx, &["--criterion", "0"]);

    let fx = integration_verify_fixture();
    record_round(&fx, &ParsedReview::default());
    start_worker(&fx.work_dir, "loom-software-engineer", "agent-7");
    assert_refused(&fx, &[]);
    assert_requested(&fx, &["--criterion", "0"]);
}

#[test]
#[serial]
fn full_check_timing_reads_the_review_rounds_fail_closed() {
    standard_without_a_round_is_requested();
    standard_with_a_round_refuses_a_full_check_only();
    worker_and_reviewer_rules();
    integration_verify_review_rules();
    standard_with_an_unreadable_store_fails_closed();
}
