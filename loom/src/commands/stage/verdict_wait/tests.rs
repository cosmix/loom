use std::cell::Cell;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use clap::Parser;
use serde_json::json;
use tempfile::TempDir;

use super::round::ROUND_FILE;
use super::*;
use crate::commands::verify::unreturned_workers;
use crate::fs::dispute_lock::lock_stage_dispute_dir_for_daemon;
use crate::fs::inbox::{append_ledger, write_entry, LedgerOutcome, LedgerRecord};
use crate::fs::stage_store::{create_stage, update_stage};
use crate::fs::verdict_wait_lease::{probe, LeaseProbe};
use crate::models::dispute::{
    applied_marker, dispute_dir, feedback_file, request_file, verdict_file, ContractRuling,
    ContractRulingKind, DisputeKind, DisputeRequest, DisputeVerdict, DisputeVerdictRecord,
    PlanPatch,
};
use crate::models::stage::StageStatus;
use crate::orchestrator::adjudication::feedback::append_completion_failures;
use crate::provider_data::ledger::StartedAgentTypeIndex;
use crate::relay::{new_request_id, AgentRole, InboxEntry, RequestKind};
use crate::subagent_lifecycle::{validate_subagent_stop, ActiveStageSession, ClaudeEnvironment};
use crate::verify::contracts::store::{FreezeRecord, FrozenFile, FREEZE_RECORD_VERSION};

const SID: &str = "session-wait-test";

/// Asserts the wait gave up its lease. The lease descriptor is `O_CLOEXEC`, but
/// a test thread that spawns a process forks the whole descriptor table, and the
/// child holds the shared `flock` until its `exec` closes the descriptor; on
/// macOS that exec can take long enough to meet a probe, which reads `Held`.
/// A probe that settles on `Free` shortly after is the lease released.
fn assert_lease_free(scratch: &Path) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let seen = probe(scratch, "s1", SID);
        if seen == LeaseProbe::Free {
            return;
        }
        assert!(Instant::now() < deadline, "the lease stayed {seen:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

struct Fixture {
    _tmp: TempDir,
    work: PathBuf,
    scratch: PathBuf,
}

impl Fixture {
    /// Stage `s1` in `status`, naming `SID`, with `disputes` filed.
    fn new(status: StageStatus, disputes: &[u32]) -> Self {
        let tmp = TempDir::new().unwrap();
        let work = tmp.path().join("work");
        std::fs::create_dir_all(work.join("stages")).unwrap();
        let stage = Stage {
            id: "s1".to_string(),
            name: "S1".to_string(),
            status,
            session: Some(SID.to_string()),
            ..Stage::default()
        };
        create_stage(&stage, &work).unwrap();
        let scratch = tmp.path().join("scratch").join(SID);
        std::fs::DirBuilder::new()
            .mode(0o700)
            .recursive(true)
            .create(&scratch)
            .unwrap();
        for &id in disputes {
            write_request(&work, id);
        }
        Self {
            _tmp: tmp,
            work,
            scratch,
        }
    }

    fn request(&self, timeout: Duration) -> WaitRequest<'_> {
        WaitRequest {
            work_dir: &self.work,
            scratch_dir: &self.scratch,
            stage_id: "s1",
            session_id: SID,
            timeout,
        }
    }

    /// Run a wait whose clock stands still and whose sleep calls `daemon`.
    fn wait(&self, daemon: &mut dyn FnMut()) -> WaitOutcome {
        let start = Instant::now();
        let mut sleep = |_: Duration| daemon();
        let request = self.request(Duration::from_secs(60));
        run_wait(&request, &mut || start, &mut sleep).unwrap()
    }
}

fn write_request(work: &Path, id: u32) {
    let root = work.join("disputes");
    std::fs::create_dir_all(dispute_dir(&root, "s1", id)).unwrap();
    let request = DisputeRequest {
        id,
        stage_id: "s1".to_string(),
        kind: DisputeKind::criterion(Default::default(), vec![0]),
        reason: "criterion impossible".to_string(),
        evidence_commit: None,
        failure_output: None,
        fix_attempts_at_dispute: 1,
        created_at: chrono::Utc::now(),
    };
    write_record(&request_file(&root, "s1", id), &request);
}

fn write_record<T: serde::Serialize>(path: &Path, record: &T) {
    let yaml = crate::yaml::to_string(record).unwrap();
    std::fs::write(path, format!("---\n{yaml}---\n\n# Record\n")).unwrap();
}

/// Record `verdict` for dispute `id` and mark it applied.
fn apply(work: &Path, id: u32, verdict: DisputeVerdict) {
    let root = work.join("disputes");
    let record = DisputeVerdictRecord {
        id,
        stage_id: "s1".to_string(),
        verdict,
        adjudicator_attempt_count: 1,
        created_at: chrono::Utc::now(),
        model: "test".to_string(),
        session_id: None,
    };
    write_record(&verdict_file(&root, "s1", id), &record);
    std::fs::write(applied_marker(&root, "s1", id), "").unwrap();
}

fn question(text: &str) -> DisputeVerdict {
    DisputeVerdict::NeedsMoreEvidence {
        questions: vec![text.to_string()],
    }
}

fn set_status(work: &Path, status: StageStatus) {
    update_stage("s1", work, |stage| {
        stage.status = status;
        Ok(())
    })
    .unwrap();
}

fn assert_retired(outcome: WaitOutcome, needle: &str) {
    let WaitOutcome::Retired(text) = outcome else {
        panic!("expected a retired wait, got {outcome:?}");
    };
    assert!(text.starts_with("retired:"), "{text}");
    assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
    assert!(
        text.ends_with("End your turn now and make no further edits."),
        "{text}"
    );
}

#[test]
fn the_cli_accepts_one_to_540_seconds() {
    let parse = |secs: &str| {
        crate::cli::Cli::try_parse_from(["loom", "stage", "verdict", "s1", "--wait", secs])
    };
    for accepted in ["1", "540"] {
        assert!(parse(accepted).is_ok(), "{accepted}");
    }
    for refused in ["0", "541"] {
        assert!(parse(refused).is_err(), "{refused}");
    }
}

#[test]
fn refuses_without_session_environment() {
    let some = |value: &str| Some(OsString::from(value));
    for (session, scratch) in [
        (None, some("/s")),
        (some(SID), None),
        (some(""), some("/s")),
    ] {
        let refusal = session_environment("s1", session, scratch, None).unwrap_err();
        assert!(refusal.starts_with("refused:"), "{refusal}");
    }
    let other = session_environment("s1", some(SID), some("/s"), some("s2")).unwrap_err();
    assert!(other.contains("s2"), "{other}");
    assert_eq!(
        session_environment("s1", some(SID), some("/s"), some("s1")),
        Ok((SID.to_string(), PathBuf::from("/s")))
    );
}

#[test]
fn refuses_when_a_codex_worker_is_out() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    crate::host_verify::submit::native_hold_tests::seed(&fixture.work, "s1");

    let outcome = fixture.wait(&mut || panic!("a refused wait must not wait"));

    let WaitOutcome::Refused(text) = outcome else {
        panic!("expected a refused wait, got {outcome:?}");
    };
    assert!(
        text.starts_with("refused: a worker of this session is still out;"),
        "{text}"
    );
    assert_lease_free(&fixture.scratch);
}

#[test]
fn a_subagent_blocks_the_wait_until_its_stop_is_recorded() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    let ledger = fixture.work.join("subagents/s1");
    std::fs::create_dir_all(&ledger).unwrap();
    let start = json!({
        "stage_id": "s1",
        "loom_session_id": SID,
        "parent_session_id": "parent-session",
        "ts": "2026-09-14T09:59:00Z",
        "agent_id": "agent-7",
        "agent_type": "loom-code-reviewer",
    });
    std::fs::write(ledger.join("starts.jsonl"), format!("{start}\n")).unwrap();
    let out = unreturned_workers(&fixture.work, "s1", SID);
    let reviewer = ("loom-code-reviewer".to_string(), "agent-7".to_string());
    assert_eq!(out, [reviewer]);

    let work = fixture.work.canonicalize().unwrap();
    let parent = work.join("parent-session.jsonl");
    let worker = work.join("parent-session/subagents/agent-agent-7.jsonl");
    std::fs::create_dir_all(worker.parent().unwrap()).unwrap();
    std::fs::write(&parent, "{}\n").unwrap();
    std::fs::write(&worker, "{\"message\":\"done\"}\n").unwrap();
    let payload = json!({
        "session_id": "parent-session", "agent_id": "agent-7", "agent_type": "loom-code-reviewer",
        "transcript_path": parent, "agent_transcript_path": worker,
    });
    let env = ClaudeEnvironment {
        work_dir: &work,
        stage_id: "s1",
        loom_session_id: SID,
        observed_at: "2026-09-14T10:00:00Z".parse().unwrap(),
    };
    let active = ActiveStageSession {
        stage_id: "s1",
        loom_session_id: SID,
    };
    let starts = StartedAgentTypeIndex::load(Some(&work));
    let stop = validate_subagent_stop(&payload, &env, &starts, &active).unwrap();
    let row = serde_json::to_string(&stop).unwrap();
    std::fs::write(ledger.join("lifecycle.jsonl"), format!("{row}\n")).unwrap();

    assert!(unreturned_workers(&fixture.work, "s1", SID).is_empty());
}

#[test]
fn a_handed_back_subagent_does_not_block_the_wait() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    let ledger = fixture.work.join("subagents/s1");
    std::fs::create_dir_all(&ledger).unwrap();
    let work = fixture.work.canonicalize().unwrap();
    let worker = work.join("parent-session/subagents/agent-agent-7.jsonl");
    std::fs::create_dir_all(worker.parent().unwrap()).unwrap();
    let call = json!({"type": "assistant", "message": {"content": [{"type": "tool_use",
        "id": "toolu_1", "name": "SubagentHandback", "input": {"message": "done"}}]}});
    let result = json!({"type": "user", "message": {"content": [{"type": "tool_result",
        "tool_use_id": "toolu_1", "content": "delivered"}]}});
    std::fs::write(&worker, format!("{call}\n{result}\n")).unwrap();
    let start = json!({
        "stage_id": "s1",
        "loom_session_id": SID,
        "parent_session_id": "parent-session",
        "ts": "2026-09-14T09:59:00Z",
        "agent_id": "agent-7",
        "agent_type": "loom-code-reviewer",
        "worker_transcript_path": worker,
    });
    std::fs::write(ledger.join("starts.jsonl"), format!("{start}\n")).unwrap();

    assert!(unreturned_workers(&fixture.work, "s1", SID).is_empty());
    let now = Instant::now();
    let request = fixture.request(Duration::ZERO);
    let outcome = run_wait(&request, &mut || now, &mut |_| {}).unwrap();
    assert!(!matches!(outcome, WaitOutcome::Refused(_)), "{outcome:?}");
}

#[test]
fn refuses_when_no_dispute_is_open() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);

    let outcome = fixture.wait(&mut || panic!("a refused wait must not wait"));

    let WaitOutcome::Refused(text) = outcome else {
        panic!("expected a refused wait, got {outcome:?}");
    };
    assert!(text.contains("loom request status"), "{text}");
}

fn ledger_row(id: &str, outcome: &str, reason: &str) -> String {
    json!({"id": id, "kind": "file-dispute", "outcome": outcome, "reason": reason,
        "at": "2026-12-20T11:17:41Z"})
    .to_string()
}

fn write_session_ledger(fixture: &Fixture, rows: &[String]) {
    let dir = fixture.work.join("inbox").join(SID);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("ledger.jsonl"), rows.join("\n") + "\n").unwrap();
}

fn no_dispute_refusal(fixture: &Fixture) -> String {
    crate::host_verify::submit::native_hold_tests::seed(&fixture.work, "s1");
    let WaitOutcome::Refused(text) = fixture.wait(&mut || panic!("a refused wait must not wait"))
    else {
        panic!("expected a refused wait");
    };
    text
}

#[test]
fn no_open_dispute_outranks_a_worker_out() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    let text = no_dispute_refusal(&fixture);
    assert!(text.starts_with("refused: no open dispute"), "{text}");
    assert!(!text.contains("worker"), "{text}");
}

#[test]
fn no_open_dispute_names_the_refused_filing() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    let id = "9965f95a317a4e7b959b1f200e16d14b";
    write_session_ledger(&fixture, &[ledger_row(id, "refused", "add `--contract a`")]);
    let text = no_dispute_refusal(&fixture);
    assert!(text.contains("9965f95a"), "{text}");
    assert!(!text.contains("9965f95a3"), "{text}");
    assert!(text.contains("add `--contract a`"), "{text}");
}

#[test]
fn a_later_applied_filing_hides_the_refused_one() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    write_session_ledger(
        &fixture,
        &[
            ledger_row("aaaaaaaa11111111", "refused", "stale reason"),
            ledger_row("bbbbbbbb22222222", "applied", "dispute 2 filed"),
        ],
    );
    let text = no_dispute_refusal(&fixture);
    assert!(text.starts_with("refused: no open dispute"), "{text}");
    assert!(!text.contains("stale reason"), "{text}");
}

fn applying_row(id: &str) -> String {
    json!({"id": id, "kind": "file-dispute", "state": "applying", "at": "2026-12-20T11:17:41Z"})
        .to_string()
}

#[test]
fn a_newer_filing_being_applied_hides_the_refused_one() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    write_session_ledger(
        &fixture,
        &[
            ledger_row("aaaaaaaa11111111", "refused", "stale reason"),
            applying_row("bbbbbbbb22222222"),
        ],
    );
    let text = no_dispute_refusal(&fixture);
    assert!(text.starts_with("refused: no open dispute"), "{text}");
    assert!(!text.contains("stale reason"), "{text}");
}

#[test]
fn a_filing_still_in_the_inbox_hides_the_refused_one() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    write_session_ledger(
        &fixture,
        &[ledger_row("aaaaaaaa11111111", "refused", "stale reason")],
    );
    std::fs::write(
        fixture
            .work
            .join("inbox")
            .join(SID)
            .join("bbbbbbbb22222222.json"),
        b"{}",
    )
    .unwrap();
    let text = no_dispute_refusal(&fixture);
    assert!(text.starts_with("refused: no open dispute"), "{text}");
    assert!(!text.contains("stale reason"), "{text}");
}

fn publish(work: &Path, id: u32) {
    update_stage("s1", work, |stage| {
        let receipts = &mut stage.tally.request_receipts;
        receipts.insert(format!("dispute-published:{id}"), id);
        Ok(())
    })
    .unwrap();
}

/// A filing writes `request.md` before its stage write, holding the dispute
/// lock across both, so a request no filing has published yet while the lock
/// is held still has to hold the wait.
#[test]
fn a_filing_in_flight_is_not_reported_as_resumed() {
    let fixture = Fixture::new(StageStatus::Executing, &[1, 2]);
    apply(&fixture.work, 1, question("why?"));
    publish(&fixture.work, 1);
    let _filing = lock_stage_dispute_dir_for_daemon(&fixture.work.join("disputes/s1")).unwrap();
    let start = Instant::now();
    let request = fixture.request(Duration::ZERO);
    let handshake = Duration::from_millis(100);

    let outcome = run_wait_within(&request, handshake, &mut || start, &mut |_| {
        panic!("no time to sleep")
    })
    .unwrap();

    assert!(matches!(outcome, WaitOutcome::Busy(_)), "{outcome:?}");
}

/// A filing that crashed between `request.md` and its stage write leaves a
/// request the stage does not name; the daemon settles it only under
/// adjudication, so the wait refuses at once instead of printing pending.
#[test]
fn a_crashed_first_filing_is_refused_naming_its_dispute() {
    let fixture = Fixture::new(StageStatus::Executing, &[1]);
    drop(lock_stage_dispute_dir_for_daemon(&fixture.work.join("disputes/s1")).unwrap());

    let outcome = fixture.wait(&mut || panic!("a refused wait must not wait"));

    let WaitOutcome::Refused(text) = outcome else {
        panic!("expected a refused wait, got {outcome:?}");
    };
    for needle in ["dispute 1 ", "loom request status"] {
        assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
    }
}

/// A crashed filing beside a published dispute is left out of the round, so the
/// wait resumes once the published one is applied.
#[test]
fn a_crashed_filing_beside_an_open_dispute_does_not_hold_the_resume() {
    let fixture = Fixture::new(StageStatus::Executing, &[1, 2]);
    publish(&fixture.work, 1);
    drop(lock_stage_dispute_dir_for_daemon(&fixture.work.join("disputes/s1")).unwrap());

    let outcome = fixture.wait(&mut || apply(&fixture.work, 1, question("why?")));

    let WaitOutcome::Resumed(text) = outcome else {
        panic!("expected a resumed wait, got {outcome:?}");
    };
    assert!(text.contains("dispute 1 (criterion)"), "{text}");
    assert!(!text.contains("dispute 2"), "{text}");
}

#[test]
fn a_symlinked_round_file_is_not_followed() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    let target = fixture.work.join("elsewhere.json");
    std::fs::write(&target, "{}").unwrap();
    std::os::unix::fs::symlink(&target, fixture.scratch.join(ROUND_FILE)).unwrap();

    let error = Round::load_or_new(&fixture.scratch, "s1", SID).unwrap_err();

    assert!(format!("{error:#}").contains(ROUND_FILE), "{error:#}");
}

#[test]
fn holds_the_lease_while_waiting() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    let mut seen = None;

    let outcome = fixture.wait(&mut || {
        seen = Some(probe(&fixture.scratch, "s1", SID));
        apply(&fixture.work, 1, question("why?"));
        set_status(&fixture.work, StageStatus::Executing);
    });

    assert!(matches!(outcome, WaitOutcome::Resumed(_)), "{outcome:?}");
    assert_eq!(seen, Some(LeaseProbe::Held));
    assert_lease_free(&fixture.scratch);
    assert!(!fixture.scratch.join(ROUND_FILE).exists());
}

#[test]
fn a_sibling_keeps_waiting_then_pending() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1, 2]);
    let start = Instant::now();
    let elapsed = Cell::new(Duration::ZERO);
    let mut now = || start + elapsed.get();
    let mut sleep = |_: Duration| {
        apply(&fixture.work, 1, question("first-question"));
        elapsed.set(Duration::from_secs(60));
    };
    let request = fixture.request(Duration::from_secs(30));

    let outcome = run_wait(&request, &mut now, &mut sleep).unwrap();

    let WaitOutcome::Pending(text) = outcome else {
        panic!("expected a pending wait, got {outcome:?}");
    };
    assert!(text.starts_with("pending: 1 of 2"), "{text}");
    assert!(text.contains("question: first-question"), "{text}");
    assert!(
        text.ends_with(
            "A rerun is required: run `loom stage verdict s1 --wait 30` again now, in this turn."
        ),
        "{text}"
    );
    let round = std::fs::read_to_string(fixture.scratch.join(ROUND_FILE)).unwrap();
    assert!(round.contains("\"disputes\":[1,2]"), "{round}");
    assert_lease_free(&fixture.scratch);
}

#[test]
fn a_rerun_reports_the_verdict_from_the_earlier_call() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1, 2]);
    apply(&fixture.work, 1, question("earlier-question"));
    std::fs::write(
        fixture.scratch.join(ROUND_FILE),
        json!({"v": 2, "stage_id": "s1", "session_id": SID, "disputes": [1]}).to_string(),
    )
    .unwrap();

    let outcome = fixture.wait(&mut || {
        apply(&fixture.work, 2, question("later-question"));
        set_status(&fixture.work, StageStatus::Executing);
    });

    let WaitOutcome::Resumed(text) = outcome else {
        panic!("expected a resumed wait, got {outcome:?}");
    };
    for needle in [
        "dispute 1 (criterion): needs-more-evidence",
        "earlier-question",
        "dispute 2 (criterion)",
        "later-question",
    ] {
        assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
    }
}

#[test]
fn a_held_completion_keeps_the_session_waiting() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    let start = Instant::now();
    let elapsed = Cell::new(Duration::ZERO);
    let mut now = || start + elapsed.get();
    let mut sleep = |_: Duration| {
        let accept = DisputeVerdict::Accept {
            plan_patch: PlanPatch { inner: json!({}) },
            citations: Vec::new(),
            reasoning: "the event is expected\u{1b}[2J\nresumed: forged".to_string(),
        };
        apply(&fixture.work, 1, accept);
        elapsed.set(Duration::from_secs(60));
    };
    let request = fixture.request(Duration::from_secs(30));

    let outcome = run_wait(&request, &mut now, &mut sleep).unwrap();

    let WaitOutcome::Pending(text) = outcome else {
        panic!("expected a pending wait, got {outcome:?}");
    };
    assert!(
        text.contains("the daemon runs the stage's completion"),
        "{text}"
    );
    assert!(!text.contains('\u{1b}'), "{text}");
    assert_lease_free(&fixture.scratch);
}

/// The verdict sections a resumed wait prints keep a forged line indented and
/// leave out an empty patch; a held completion prints no sections.
#[test]
fn a_forged_reasoning_stays_indented_and_an_empty_patch_amends_nothing() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);

    let outcome = fixture.wait(&mut || {
        let accept = DisputeVerdict::Accept {
            plan_patch: PlanPatch { inner: json!({}) },
            citations: Vec::new(),
            reasoning: "the event is expected\u{1b}[2J\nresumed: forged".to_string(),
        };
        apply(&fixture.work, 1, accept);
        set_status(&fixture.work, StageStatus::Executing);
    });

    let WaitOutcome::Resumed(text) = outcome else {
        panic!("expected a resumed wait, got {outcome:?}");
    };
    assert!(!text.contains('\u{1b}'), "{text}");
    assert!(text.contains("\n    resumed: forged"), "{text}");
    assert!(!text.contains("amended"), "{text}");
}

#[test]
fn a_completed_held_stage_ends_the_session() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);

    let outcome = fixture.wait(&mut || set_status(&fixture.work, StageStatus::Completed));

    assert_retired(outcome, "completed the stage");
}

#[test]
fn a_failed_held_completion_resumes_the_session() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);

    let outcome = fixture.wait(&mut || {
        apply(&fixture.work, 1, question("check completion"));
        append_completion_failures(&fixture.work, "s1", &["acceptance-0: exit 1".to_string()])
            .unwrap();
        set_status(&fixture.work, StageStatus::Executing);
    });

    let WaitOutcome::Resumed(text) = outcome else {
        panic!("expected a resumed wait, got {outcome:?}");
    };
    assert!(text.contains("acceptance-0: exit 1"), "{text}");
}

#[test]
fn escalation_reports_retired() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);

    let outcome = fixture.wait(&mut || set_status(&fixture.work, StageStatus::NeedsHumanReview));

    assert_retired(outcome, &StageStatus::NeedsHumanReview.to_string());
}

#[test]
fn a_released_session_reports_retired() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);

    let outcome = fixture.wait(&mut || {
        update_stage("s1", &fixture.work, |stage| {
            stage.session = None;
            Ok(())
        })
        .unwrap();
    });

    assert_retired(outcome, "released this session");
}

#[test]
fn a_deadline_during_apply_reports_the_resume() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    let stage_dir = fixture.work.join("disputes/s1");
    let claim = lock_stage_dispute_dir_for_daemon(&stage_dir).unwrap();
    let (deadline_reached, at_deadline) = mpsc::channel();
    let (work, scratch) = (fixture.work.clone(), fixture.scratch.clone());
    let daemon = std::thread::spawn(move || {
        at_deadline.recv().unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let lease = probe(&scratch, "s1", SID);
        apply(&work, 1, question("why?"));
        set_status(&work, StageStatus::Executing);
        drop(claim);
        lease
    });
    // The second reading is the deadline check after the first observation.
    let start = Instant::now();
    let mut readings = 0;
    let mut now = || {
        readings += 1;
        if readings == 2 {
            deadline_reached.send(()).unwrap();
        }
        start
    };
    let request = fixture.request(Duration::ZERO);

    let outcome = run_wait(&request, &mut now, &mut |_| panic!("no time to sleep")).unwrap();

    assert!(matches!(outcome, WaitOutcome::Resumed(_)), "{outcome:?}");
    assert_eq!(daemon.join().unwrap(), LeaseProbe::Held);
}

/// Runs a wait that reaches its deadline at once while the daemon holds the
/// dispute lock past the handshake; `apply_during` runs while the wait is
/// trying for the lock.
fn deadline_under_a_held_lock(fixture: &Fixture, apply_during: bool) -> WaitOutcome {
    let claim = lock_stage_dispute_dir_for_daemon(&fixture.work.join("disputes/s1")).unwrap();
    let (deadline_reached, at_deadline) = mpsc::channel();
    let work = fixture.work.clone();
    let daemon = std::thread::spawn(move || {
        at_deadline.recv().unwrap();
        if apply_during {
            apply(&work, 1, question("why?"));
            set_status(&work, StageStatus::Executing);
        }
    });
    let start = Instant::now();
    let mut readings = 0;
    let mut now = || {
        readings += 1;
        if readings == 2 {
            deadline_reached.send(()).unwrap();
            std::thread::sleep(Duration::from_millis(100));
        }
        start
    };
    let request = fixture.request(Duration::ZERO);
    let handshake = Duration::from_millis(200);
    let outcome = run_wait_within(&request, handshake, &mut now, &mut |_| {
        panic!("no time to sleep")
    })
    .unwrap();
    daemon.join().unwrap();
    drop(claim);
    outcome
}

#[test]
fn a_deadline_without_the_lock_asks_for_an_immediate_rerun() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);

    let outcome = deadline_under_a_held_lock(&fixture, false);

    let WaitOutcome::Busy(text) = outcome else {
        panic!("expected a busy wait, got {outcome:?}");
    };
    assert!(text.starts_with("applying:"), "{text}");
    assert!(
        text.contains("run `loom stage verdict s1 --wait 0` again now, in this turn"),
        "{text}"
    );
    assert_lease_free(&fixture.scratch);
}

#[test]
fn a_deadline_without_the_lock_reports_a_resume_seen_after_the_timeout() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);

    let outcome = deadline_under_a_held_lock(&fixture, true);

    assert!(matches!(outcome, WaitOutcome::Resumed(_)), "{outcome:?}");
}

fn write_freeze(work: &Path) {
    let record = FreezeRecord {
        version: FREEZE_RECORD_VERSION,
        stage_id: "s1".to_string(),
        session_id: SID.to_string(),
        frozen_at: chrono::Utc::now(),
        base: "0123abc".to_string(),
        files: vec![FrozenFile {
            path: "tests/contract_a.rs".to_string(),
            sha256: "deadbeef".to_string(),
        }],
        contracts: Vec::new(),
    };
    let dir = work.join("contracts/s1");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("freeze.json"),
        serde_json::to_vec(&record).unwrap(),
    )
    .unwrap();
}

#[test]
fn contract_accept_lists_frozen_files() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    write_freeze(&fixture.work);

    let outcome = fixture.wait(&mut || {
        let rulings = DisputeVerdict::ContractRulings {
            rulings: vec![ContractRuling {
                contract: "c-one".to_string(),
                ruling: ContractRulingKind::Accept,
                reasoning: "the contract is wrong".to_string(),
                citations: Vec::new(),
            }],
            plan_patch: PlanPatch { inner: json!({}) },
        };
        apply(&fixture.work, 1, rulings);
        std::fs::write(
            feedback_file(&fixture.work.join("disputes"), "s1"),
            "notice\n",
        )
        .unwrap();
        set_status(&fixture.work, StageStatus::Executing);
    });

    let WaitOutcome::Resumed(text) = outcome else {
        panic!("expected a resumed wait, got {outcome:?}");
    };
    for needle in [
        "contract c-one: accept",
        "frozen contract files now:\n  tests/contract_a.rs sha256 deadbeef",
        "stage it with git add and commit it",
    ] {
        assert!(text.contains(needle), "missing {needle:?} in:\n{text}");
    }
}

fn wait_past_deadline(fixture: &Fixture) -> WaitOutcome {
    let start = Instant::now();
    let mut ticks = 0u32;
    let mut now = || {
        ticks += 1;
        start + Duration::from_secs(60 * u64::from(ticks))
    };
    let request = fixture.request(Duration::from_secs(30));
    run_wait(&request, &mut now, &mut |_| {}).unwrap()
}

fn write_in_flight_filing(fixture: &Fixture, id: &str, command: &str) {
    record_filing(&fixture.scratch, "s1", SID, id, command).unwrap();
    relay_filing(fixture, id);
}

fn relay_filing(fixture: &Fixture, id: &str) {
    let entry = InboxEntry {
        v: 1,
        id: id.to_string(),
        kind: RequestKind::FileDispute,
        relayed_at: chrono::Utc::now(),
        session_id: SID.to_string(),
        stage_id: "s1".to_string(),
        agent: AgentRole::Main,
        tool_use_id: None,
        payload: json!({}),
    };
    write_entry(&fixture.work, &entry).unwrap();
}

#[test]
fn a_recorded_filing_in_flight_is_waited_for() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    let id = new_request_id();
    let command = "loom stage dispute-contract s1 --contract c1 --reason r";
    write_in_flight_filing(&fixture, &id, command);

    let outcome = wait_past_deadline(&fixture);

    assert!(
        matches!(outcome, WaitOutcome::Pending(_)),
        "expected Pending for an in-flight filing, got {outcome:?}"
    );
}

#[test]
fn an_executing_stage_with_a_filing_in_flight_is_not_resumed() {
    let fixture = Fixture::new(StageStatus::Executing, &[1]);
    apply(&fixture.work, 1, question("earlier-question"));
    std::fs::write(
        fixture.scratch.join(ROUND_FILE),
        json!({"v": 2, "stage_id": "s1", "session_id": SID, "disputes": [1]}).to_string(),
    )
    .unwrap();
    let id = new_request_id();
    let command = "loom stage dispute-contract s1 --contract c1 --reason r";
    write_in_flight_filing(&fixture, &id, command);

    let outcome = wait_past_deadline(&fixture);

    assert!(
        !matches!(outcome, WaitOutcome::Resumed(_)),
        "must not resume while a filing is in flight, got {outcome:?}"
    );
}

#[test]
fn a_refused_recording_ends_with_its_command() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    let id = new_request_id();
    let command = "loom stage dispute-contract s1 --contract c1 --reason \"stale\"";
    record_filing(&fixture.scratch, "s1", SID, &id, command).unwrap();
    append_ledger(
        &fixture.work,
        SID,
        &LedgerRecord {
            id: id.clone(),
            kind: RequestKind::FileDispute,
            state: None,
            outcome: Some(LedgerOutcome::Refused),
            reason: Some("frozen file changed".to_string()),
            at: chrono::Utc::now(),
        },
    )
    .unwrap();

    let first = wait_past_deadline(&fixture);

    let WaitOutcome::Refused(text) = first else {
        panic!("expected Refused, got {first:?}");
    };
    assert!(text.contains("frozen file changed"), "{text}");
    assert_eq!(text.trim_end().lines().last(), Some(command), "{text}");

    let second = wait_past_deadline(&fixture);
    assert!(
        !second.text().contains(&id[..8]),
        "second call reported the refused filing again:\n{}",
        second.text()
    );
    assert!(
        !second.text().contains(command),
        "second call reported the command again:\n{}",
        second.text()
    );
}

/// `dispute-contract && verdict --wait` in one Bash call: the filing's ticket
/// is in scratch and the relay hook has not run yet.
fn write_chained_filing(fixture: &Fixture, id: &str) {
    record_filing(&fixture.scratch, "s1", SID, id, "dispute filing").unwrap();
    std::fs::write(fixture.scratch.join(format!("{id}.req")), b"{}").unwrap();
}

#[test]
fn a_chained_filing_is_reported_as_not_relayed_and_never_as_no_open_dispute() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    let id = new_request_id();
    write_chained_filing(&fixture, &id);

    let first = wait_past_deadline(&fixture);

    let WaitOutcome::Pending(text) = &first else {
        panic!("expected Pending, got {first:?}");
    };
    assert!(text.contains("not relayed"), "{text}");
    assert!(
        text.contains("`loom stage verdict s1 --wait 540` again now, alone in its own Bash call"),
        "{text}"
    );
    assert!(!text.contains("no open dispute"), "{text}");

    // The relay hook ran when that call ended.
    relay_filing(&fixture, &id);
    let second = wait_past_deadline(&fixture);
    assert!(matches!(second, WaitOutcome::Pending(_)), "{second:?}");
    assert!(!second.text().contains("never filed"), "{}", second.text());
}

#[test]
fn a_filing_still_stranded_on_the_next_call_is_reported_as_never_filed() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    let id = new_request_id();
    write_chained_filing(&fixture, &id);
    assert!(matches!(
        wait_past_deadline(&fixture),
        WaitOutcome::Pending(_)
    ));

    let second = wait_past_deadline(&fixture);

    let WaitOutcome::Refused(text) = second else {
        panic!("expected Refused, got {second:?}");
    };
    assert!(text.contains("never filed"), "{text}");
}

/// The daemon appends a hand-back's failures after it makes the stage
/// Executing, both under the dispute lock.
#[test]
fn a_resume_seen_during_a_hand_back_waits_for_its_failures() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    let work = fixture.work.clone();
    let mut daemon = None;

    let outcome = fixture.wait(&mut || {
        apply(&work, 1, question("why?"));
        let claim = lock_stage_dispute_dir_for_daemon(&work.join("disputes/s1")).unwrap();
        set_status(&work, StageStatus::Executing);
        let work = work.clone();
        daemon = Some(std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            append_completion_failures(&work, "s1", &["criterion 1 failed".to_string()]).unwrap();
            drop(claim);
        }));
    });
    daemon.expect("the wait slept once").join().unwrap();

    let WaitOutcome::Resumed(text) = outcome else {
        panic!("expected a resumed wait, got {outcome:?}");
    };
    assert!(text.contains("criterion 1 failed"), "{text}");
}

/// A recorded filing whose status cannot be read: the inbox root is a file.
fn unreadable_filing(fixture: &Fixture) -> String {
    let id = new_request_id();
    let command = "loom stage dispute-contract s1 --contract c1 --reason r";
    record_filing(&fixture.scratch, "s1", SID, &id, command).unwrap();
    std::fs::write(fixture.work.join("inbox"), b"not a directory").unwrap();
    id
}

fn assert_ledger_failure(fixture: &Fixture, outcome: WaitOutcome, id: &str) {
    let WaitOutcome::Refused(text) = outcome else {
        panic!("expected a wait ended by the ledger, got {outcome:?}");
    };
    assert!(text.contains("request ledger"), "{text}");
    assert!(text.contains(&id[..8]), "{text}");
    let round = std::fs::read_to_string(fixture.scratch.join(ROUND_FILE)).unwrap();
    assert!(round.contains(id), "the filing stays recorded: {round}");
    assert_lease_free(&fixture.scratch);
}

#[test]
fn a_lastingly_unreadable_ledger_ends_the_wait_after_five_polls() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    let id = unreadable_filing(&fixture);
    let sleeps = Cell::new(0);

    let outcome = fixture.wait(&mut || {
        sleeps.set(sleeps.get() + 1);
        assert!(sleeps.get() < 10, "the wait never gave up");
    });

    // The check before the wait and four polls of the loop.
    assert_eq!(sleeps.get(), 3);
    assert_ledger_failure(&fixture, outcome, &id);
}

#[test]
fn a_ledger_unreadable_on_every_poll_ends_the_wait_at_its_deadline() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    let id = unreadable_filing(&fixture);

    let outcome = wait_past_deadline(&fixture);

    assert_ledger_failure(&fixture, outcome, &id);
}

#[test]
fn one_unreadable_ledger_read_changes_nothing() {
    let fixture = Fixture::new(StageStatus::Executing, &[]);
    let id = unreadable_filing(&fixture);
    let start = Instant::now();
    let mut ticks = 0u32;
    let mut now = || {
        ticks += 1;
        start + Duration::from_secs(20 * u64::from(ticks))
    };
    let request = fixture.request(Duration::from_secs(30));
    let mut repair = |_: Duration| {
        std::fs::remove_file(fixture.work.join("inbox")).unwrap();
        relay_filing(&fixture, &id);
    };

    let outcome = run_wait(&request, &mut now, &mut repair).unwrap();

    assert!(matches!(outcome, WaitOutcome::Pending(_)), "{outcome:?}");
}

/// A refusal printed by a resumed wait is not printed again by the next wait.
#[test]
fn a_refused_filing_is_reported_once_across_waits() {
    let fixture = Fixture::new(StageStatus::NeedsAdjudication, &[1]);
    let id = new_request_id();
    let command = "loom stage dispute-contract s1 --contract c1 --reason r";
    record_filing(&fixture.scratch, "s1", SID, &id, command).unwrap();
    write_session_ledger(
        &fixture,
        &[ledger_row(&id, "refused", "frozen file changed")],
    );

    let first = fixture.wait(&mut || {
        apply(&fixture.work, 1, question("why?"));
        set_status(&fixture.work, StageStatus::Executing);
    });

    let WaitOutcome::Resumed(text) = &first else {
        panic!("expected Resumed, got {first:?}");
    };
    assert!(text.contains("frozen file changed"), "{text}");

    let second = fixture.wait(&mut || panic!("a refused wait must not wait"));
    let WaitOutcome::Refused(text) = second else {
        panic!("expected Refused, got {second:?}");
    };
    assert!(text.starts_with("refused: no open dispute"), "{text}");
    assert!(!text.contains("frozen file changed"), "{text}");
    assert!(!text.contains(command), "{text}");
}
