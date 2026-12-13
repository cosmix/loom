//! The timing rules of a standard stage's `loom check`: refusals before a new
//! request, the `--force` override, and the next-step lines.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::json;
use tempfile::TempDir;

use super::{next_step, refusal, unreturned_workers, REFUSED_EXIT};
use crate::commands::verify::CheckSelection;
use crate::host_verify::{CriterionOutcome, JobState};
use crate::models::stage::{Stage, StageType};
use crate::native_worker::gate::tests::seed_active_worker;
use crate::relay::emit::RelayContext;
use crate::subagent_lifecycle::{
    LifecycleProducer, LifecycleRecord, LifecycleState, WorkerIdentity, LIFECYCLE_VERSION,
};
use crate::verify::review::store::{load_rounds, write_round, ReviewRound, RECORD_VERSION};

pub(super) const STAGE: &str = "s1";
pub(super) const SESSION: &str = "session-1";

pub(super) fn context(session_type: &str) -> RelayContext {
    RelayContext {
        session_id: SESSION.to_string(),
        scratch_dir: PathBuf::from("scratch"),
        stage_id: Some(STAGE.to_string()),
        session_type: Some(session_type.to_string()),
        worktree_path: None,
        work_dir: None,
    }
}

pub(super) fn stage(stage_type: StageType) -> Stage {
    let mut stage = Stage::new(STAGE.to_string(), None);
    stage.id = STAGE.to_string();
    stage.stage_type = stage_type;
    stage
}

pub(super) fn ledger_dir(work: &Path) -> PathBuf {
    let dir = work.join("subagents").join(STAGE);
    fs::create_dir_all(&dir).unwrap();
    dir
}

pub(super) fn append(path: &Path, row: &serde_json::Value) {
    let mut text = fs::read_to_string(path).unwrap_or_default();
    text.push_str(&format!("{row}\n"));
    fs::write(path, text).unwrap();
}

pub(super) fn start(work: &Path, agent_type: &str, agent_id: &str, session: &str) {
    start_at(
        work,
        (agent_type, agent_id, session),
        "2026-09-14T09:59:00Z",
    );
}

fn start_at(work: &Path, (agent_type, agent_id, session): (&str, &str, &str), ts: &str) {
    let row = json!({
        "stage_id": STAGE,
        "loom_session_id": session,
        "parent_session_id": "parent",
        "agent_id": agent_id,
        "agent_type": agent_type,
        "ts": ts,
    });
    append(&ledger_dir(work).join("starts.jsonl"), &row);
}

pub(super) fn stop(work: &Path, agent_id: &str) {
    stop_at(work, agent_id, chrono::Utc::now());
}

/// A stop record of `agent_id` under the parent session `parent`.
fn stop_row(
    agent_id: &str,
    parent: &str,
    observed_at: chrono::DateTime<chrono::Utc>,
) -> serde_json::Value {
    let record = LifecycleRecord {
        version: LIFECYCLE_VERSION,
        event_id: format!("sha256:{agent_id}:{parent}:{}", observed_at.timestamp()),
        producer: LifecycleProducer::ClaudeSubagentStop,
        identity: WorkerIdentity::ClaudeSubagent {
            stage_id: STAGE.to_string(),
            loom_session_id: SESSION.to_string(),
            parent_session_id: parent.to_string(),
            agent_id: agent_id.to_string(),
            agent_type: "loom-software-engineer".to_string(),
            transcript_path: PathBuf::from("transcript.jsonl"),
        },
        observed_at,
        state: LifecycleState::Completed,
        evidence: json!({}),
    };
    serde_json::to_value(record).unwrap()
}

fn stop_at(work: &Path, agent_id: &str, observed_at: chrono::DateTime<chrono::Utc>) {
    let row = stop_row(agent_id, "parent", observed_at);
    append(&ledger_dir(work).join("lifecycle.jsonl"), &row);
}

fn record_round(work: &Path) {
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
    write_round(work, STAGE, &round).unwrap();
}

pub(super) fn damage_round(work: &Path) {
    let dir = work.join("reviews").join(STAGE);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("round-1.json"), "{").unwrap();
}

/// A standard stage's lead session asking for `selection`, not joining.
fn refused(work: &Path, selection: &CheckSelection, force: bool) -> Option<String> {
    let (context, stage) = (context("stage"), stage(StageType::Standard));
    refusal(&context, &stage, work, (selection, force), || false)
}

#[test]
fn a_started_worker_without_a_stop_refuses_and_is_named() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);

    let text = refused(work.path(), &CheckSelection::All, false).expect("refused");

    assert!(text.contains("loom-software-engineer agent-7"), "{text}");
    assert!(text.contains("loom subagents watch"), "{text}");
    assert!(text.contains("--force"), "{text}");
}

#[test]
fn a_reviewer_out_does_not_refuse() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-code-reviewer", "reviewer-1", SESSION);

    assert_eq!(refused(work.path(), &CheckSelection::All, false), None);
}

#[test]
fn a_recorded_stop_returns_the_worker() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);
    stop(work.path(), "agent-7");

    assert_eq!(refused(work.path(), &CheckSelection::All, false), None);
}

#[test]
fn a_worker_of_another_session_is_ignored() {
    let work = TempDir::new().unwrap();
    start(
        work.path(),
        "loom-software-engineer",
        "agent-7",
        "session-2",
    );

    assert_eq!(refused(work.path(), &CheckSelection::All, false), None);
}

#[test]
fn a_worker_out_refuses_every_selection_but_at_base() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);

    for selection in [
        CheckSelection::Criteria(vec![0]),
        CheckSelection::Contracts,
        CheckSelection::Trial(Vec::new()),
    ] {
        assert!(refused(work.path(), &selection, false).is_some());
    }
    assert_eq!(
        refused(work.path(), &CheckSelection::AtBase(vec![0]), false),
        None
    );
}

#[test]
fn an_active_native_codex_worker_refuses() {
    let work = TempDir::new().unwrap();
    seed_active_worker(work.path(), STAGE, "unit");

    let text = refused(work.path(), &CheckSelection::Criteria(vec![0]), false).expect("refused");

    assert!(text.contains("native Codex workers"), "{text}");
}

#[test]
fn a_recorded_round_refuses_a_full_check_only() {
    let work = TempDir::new().unwrap();
    assert_eq!(refused(work.path(), &CheckSelection::All, false), None);
    record_round(work.path());

    let text = refused(work.path(), &CheckSelection::All, false).expect("refused");

    assert!(text.contains("loom stage complete s1"), "{text}");
    assert!(text.contains("loom check s1 --criterion <n>"), "{text}");
    for selection in [
        CheckSelection::Criteria(vec![1]),
        CheckSelection::Contracts,
        CheckSelection::AtBase(vec![1]),
    ] {
        assert_eq!(refused(work.path(), &selection, false), None);
    }
}

#[test]
fn an_unreadable_round_store_refuses_a_full_check_only() {
    let work = TempDir::new().unwrap();
    damage_round(work.path());

    let text = refused(work.path(), &CheckSelection::All, false).expect("refused");

    assert!(text.contains("cannot be read"), "{text}");
    assert!(text.contains("invalid review round 1"), "{text}");
    assert!(text.contains("--force"), "{text}");
    for selection in [
        CheckSelection::Criteria(vec![0]),
        CheckSelection::AtBase(vec![0]),
    ] {
        assert_eq!(refused(work.path(), &selection, false), None);
    }
    assert_eq!(refused(work.path(), &CheckSelection::All, true), None);
}

#[test]
fn a_scoped_round_does_not_refuse_a_full_check() {
    let work = TempDir::new().unwrap();
    record_round(work.path());
    let path = work.path().join("reviews").join(STAGE).join("round-1.json");
    let mut round: ReviewRound = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    round.scope = Some(vec!["src/a.rs".to_string()]);
    fs::write(&path, serde_json::to_string(&round).unwrap()).unwrap();

    assert_eq!(refused(work.path(), &CheckSelection::All, false), None);
}

#[test]
fn force_passes_both_refusals() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);
    record_round(work.path());

    assert!(refused(work.path(), &CheckSelection::All, false).is_some());
    assert_eq!(refused(work.path(), &CheckSelection::All, true), None);
}

#[test]
fn a_call_joining_its_pending_request_is_never_refused() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);
    record_round(work.path());
    let (context, stage) = (context("stage"), stage(StageType::Standard));

    let joined = refusal(
        &context,
        &stage,
        work.path(),
        (&CheckSelection::All, false),
        || true,
    );

    assert_eq!(joined, None);
}

#[test]
fn other_stage_and_session_types_are_never_refused() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);
    record_round(work.path());
    let selection = CheckSelection::All;
    let refused_by = |context: &RelayContext, stage: &Stage| {
        refusal(context, stage, work.path(), (&selection, false), || false)
    };

    for stage_type in [StageType::Knowledge, StageType::KnowledgeDistill] {
        assert_eq!(refused_by(&context("stage"), &stage(stage_type)), None);
    }
    for session_type in ["merge", "knowledge"] {
        let standard = stage(StageType::Standard);
        assert_eq!(refused_by(&context(session_type), &standard), None);
    }
    assert!(refused_by(&context("stage"), &stage(StageType::Standard)).is_some());
}

#[test]
fn the_refusal_exit_code_is_not_one_the_check_uses() {
    assert!(![0, 1, 4].contains(&REFUSED_EXIT));
}

fn outcome(label: &str, passed: bool) -> CriterionOutcome {
    CriterionOutcome {
        label: label.to_string(),
        passed,
        summary: String::new(),
        log: None,
        duration_ms: None,
        origin: None,
    }
}

fn step(
    selection: &CheckSelection,
    state: JobState,
    outcomes: &[CriterionOutcome],
) -> Option<String> {
    let (context, stage) = (context("stage"), stage(StageType::Standard));
    next_step((&context, &stage), selection, state, outcomes)
}

#[test]
fn a_passed_full_check_says_not_to_run_it_again() {
    let line = step(&CheckSelection::All, JobState::Passed, &[]).unwrap();

    assert!(line.starts_with("Next: these passes are stored for this tree."));
    assert!(line.contains("Do not run loom check again."), "{line}");
    assert!(line.contains("loom stage complete"), "{line}");
}

#[test]
fn completion_is_described_as_verifying_every_criterion() {
    let work = TempDir::new().unwrap();
    record_round(work.path());
    let line = step(&CheckSelection::All, JobState::Passed, &[]).unwrap();
    let refusal_text = refused(work.path(), &CheckSelection::All, false).expect("refused");

    assert!(line.contains("verifies every criterion"), "{line}");
    assert!(line.contains("version 2"), "{line}");
    assert!(!line.contains("unchanged tree"), "{line}");
    assert!(!refusal_text.contains("unchanged tree"), "{refusal_text}");
}

#[test]
fn a_failed_check_names_the_failed_criteria_for_one_fix_worker() {
    let outcomes = [
        outcome("acceptance-0", true),
        outcome("acceptance-3", false),
        outcome("acceptance-5", false),
        outcome("goal-backward", true),
    ];

    for selection in [CheckSelection::All, CheckSelection::Criteria(vec![0, 3, 5])] {
        let line = step(&selection, JobState::Failed, &outcomes).unwrap();
        assert!(line.contains("to ONE fix worker"), "{line}");
        assert!(
            line.ends_with("run: loom check s1 --criterion 3 --criterion 5"),
            "{line}"
        );
    }
}

#[test]
fn a_failed_selection_without_outcomes_rechecks_the_selection() {
    let line = step(&CheckSelection::Criteria(vec![1, 2]), JobState::Failed, &[]).unwrap();

    assert!(
        line.ends_with("loom check s1 --criterion 1 --criterion 2"),
        "{line}"
    );
}

#[test]
fn a_failed_contract_names_the_contracts_check() {
    let outcomes = [outcome("acceptance-0", true), outcome("contract:c1", false)];

    let line = step(&CheckSelection::All, JobState::Failed, &outcomes).unwrap();

    assert!(line.ends_with("run: loom check s1 --contracts"), "{line}");
}

#[test]
fn a_passed_selection_says_not_to_run_a_full_check() {
    let line = step(&CheckSelection::Criteria(vec![2]), JobState::Passed, &[]).unwrap();

    assert!(line.starts_with("Next: selected criteria pass."), "{line}");
    assert!(line.contains("Do not run a full loom check"), "{line}");
}

#[test]
fn no_next_step_for_other_runs_undecided_jobs_or_other_stages() {
    assert_eq!(
        step(&CheckSelection::Contracts, JobState::Passed, &[]),
        None
    );
    assert_eq!(step(&CheckSelection::All, JobState::Cancelled, &[]), None);
    let knowledge = stage(StageType::Knowledge);
    let line = next_step(
        (&context("stage"), &knowledge),
        &CheckSelection::All,
        JobState::Passed,
        &[],
    );
    assert_eq!(line, None);
}

/// A start row under `parent` naming `transcript` as the worker's own.
fn start_naming(work: &Path, parent: &str, agent_id: &str, transcript: &Path) {
    let worker = ("loom-software-engineer", agent_id);
    start_typed(work, parent, worker, transcript);
}

fn start_typed(work: &Path, parent: &str, (agent_type, agent_id): (&str, &str), transcript: &Path) {
    let row = json!({
        "stage_id": STAGE,
        "loom_session_id": SESSION,
        "parent_session_id": parent,
        "agent_id": agent_id,
        "agent_type": agent_type,
        "ts": "2026-09-14T09:59:00Z",
        "worker_transcript_path": transcript,
    });
    append(&ledger_dir(work).join("starts.jsonl"), &row);
}

/// The transcript of `agent_id` under session `parent`, ending in a handback.
fn handback_transcript(work: &Path, agent_id: &str) -> PathBuf {
    let dir = work.canonicalize().unwrap().join("parent/subagents");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("agent-{agent_id}.jsonl"));
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use",
        "id": "toolu_1", "name": "SubagentHandback", "input": {"message": "done"}}]}});
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result",
        "tool_use_id": "toolu_1", "content": "delivered"}]}});
    append(&path, &call);
    append(&path, &result);
    path
}

fn unreturned(work: &Path) -> Vec<(String, String)> {
    unreturned_workers(work, STAGE, SESSION)
}

fn engineer(agent_id: &str) -> (String, String) {
    ("loom-software-engineer".to_string(), agent_id.to_string())
}

#[test]
fn a_handed_back_worker_is_not_unreturned() {
    let work = TempDir::new().unwrap();
    let transcript = handback_transcript(work.path(), "agent-7");
    start_naming(work.path(), "parent", "agent-7", &transcript);

    assert!(unreturned(work.path()).is_empty());
}

#[test]
fn a_worker_with_a_forged_transcript_path_stays_unreturned() {
    let work = TempDir::new().unwrap();
    let other = handback_transcript(work.path(), "agent-8");
    start_naming(work.path(), "parent", "agent-7", &other);

    assert_eq!(unreturned(work.path()), [engineer("agent-7")]);
}

#[test]
fn a_resumed_worker_is_unreturned_again() {
    let work = TempDir::new().unwrap();
    let transcript = handback_transcript(work.path(), "agent-7");
    start_naming(work.path(), "parent", "agent-7", &transcript);
    let resumed = json!({"type": "user", "message": {"content": "continue"}});
    append(&transcript, &resumed);

    assert_eq!(unreturned(work.path()), [engineer("agent-7")]);
}

/// Claude wakes the same agent id again: a stop recorded before the latest
/// start belongs to the earlier run, so the woken worker is out.
#[test]
fn a_woken_worker_with_an_earlier_stop_is_still_out() {
    let work = TempDir::new().unwrap();
    let worker = ("loom-software-engineer", "agent-7", SESSION);
    start_at(work.path(), worker, "2026-09-14T09:00:00Z");
    stop_at(
        work.path(),
        "agent-7",
        "2026-09-14T09:30:00Z".parse().unwrap(),
    );
    assert!(unreturned(work.path()).is_empty());

    start_at(work.path(), worker, "2026-09-14T10:00:00Z");

    assert_eq!(unreturned(work.path()), [engineer("agent-7")]);
    stop_at(
        work.path(),
        "agent-7",
        "2026-09-14T10:30:00Z".parse().unwrap(),
    );
    assert!(unreturned(work.path()).is_empty());
}

#[test]
fn a_stop_under_another_parent_session_does_not_return_the_worker() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);
    let row = stop_row("agent-7", "other-parent", chrono::Utc::now());
    append(&ledger_dir(work.path()).join("lifecycle.jsonl"), &row);

    assert_eq!(unreturned(work.path()), [engineer("agent-7")]);
}

#[test]
fn the_dedupe_by_agent_id_survives() {
    let work = TempDir::new().unwrap();
    start(work.path(), "loom-software-engineer", "agent-7", SESSION);
    let absent = work.path().join("absent.jsonl");
    start_naming(work.path(), "other-parent", "agent-7", &absent);

    assert_eq!(unreturned(work.path()), [engineer("agent-7")]);
}

/// No stage file exists, so the sweep cannot record the reviewer's round, as
/// in a session that cannot write the store.
#[test]
fn a_handed_back_reviewer_is_out_until_its_round_is_recorded() {
    let work = TempDir::new().unwrap();
    let transcript = handback_transcript(work.path(), "reviewer-9");
    let reviewer = ("loom-code-reviewer", "reviewer-9");
    start_typed(work.path(), "parent", reviewer, &transcript);
    record_round(work.path());
    let mut iv = stage(StageType::IntegrationVerify);
    iv.plan_version = 2;
    let full = || {
        let selection = (&CheckSelection::All, false);
        refusal(&context("stage"), &iv, work.path(), selection, || false)
    };

    let text = full().expect("an unrecorded report keeps the reviewer out");
    assert!(text.contains("loom-code-reviewer reviewer-9"), "{text}");
    assert!(text.contains("no recorded review round"), "{text}");
    assert!(text.contains("loom check s1 --criterion <n>"), "{text}");
    assert!(text.contains("--force"), "{text}");

    let mut round = load_rounds(work.path(), STAGE).unwrap().remove(0);
    round.round = 2;
    round.agent_id = "reviewer-9".to_string();
    round.harvested_at = "2026-09-14T09:00:00Z".parse().unwrap();
    write_round(work.path(), STAGE, &round).unwrap();
    let text = full().expect("a round from before the latest start is an earlier report");
    assert!(text.contains("loom-code-reviewer reviewer-9"), "{text}");

    round.round = 3;
    round.harvested_at = chrono::Utc::now();
    write_round(work.path(), STAGE, &round).unwrap();

    assert_eq!(full(), None);
}

/// A version 1 stage never records a round, so none is waited for.
#[test]
fn a_handed_back_reviewer_of_a_version_1_stage_is_not_out() {
    let work = TempDir::new().unwrap();
    let transcript = handback_transcript(work.path(), "reviewer-9");
    let reviewer = ("loom-code-reviewer", "reviewer-9");
    start_typed(work.path(), "parent", reviewer, &transcript);
    let mut iv = stage(StageType::IntegrationVerify);
    iv.plan_version = 1;

    let selection = (&CheckSelection::All, false);
    let text = refusal(&context("stage"), &iv, work.path(), selection, || false);

    assert_eq!(text, None);
}
