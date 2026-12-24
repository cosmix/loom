//! Which agents count as working through real passes, from what loom recorded of
//! their runs: starts, stops and handbacks, session records and processes, and
//! native worker journals.

use super::checkpoint::Checkpoint;
use super::model::{AgentKind, TokenFlow, BUCKET_SECS, PLAN_SERIES_LEN};
use super::tests_fixture::{
    agents_of, append, body, claude_line, codex_count, stage, unix_now, usage, Fixture,
    SESSION_UUID, THREAD_ID,
};
use crate::fs::session_files::save_session;
use crate::models::session::{Session, SessionStatus};
use crate::native_worker::model::{NativeEvent, Outcome};
use crate::native_worker::store::{read_manifest, EventLog};
use crate::orchestrator::terminal::launch::write_test_pid_identity;
use crate::subagent_lifecycle::claude_running::tests::write_start;
use crate::test_stand_in::{require_signals, StandIn};
use chrono::{DateTime, Utc};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, UNIX_EPOCH};

/// A bucket start (divisible by 30).
const NOW: i64 = 1_788_523_200;
const NOW_BUCKET: i64 = NOW / BUCKET_SECS;
const STAGE: &str = "alpha";
const AGENT: &str = "a1";

fn at(ts: i64) -> DateTime<Utc> {
    DateTime::from_timestamp(ts, 0).expect("timestamp in range")
}

fn line(msg_id: &str, ts: i64) -> String {
    claude_line(msg_id, ts, "claude-opus-5-6", &usage(0, 10, 0, 0))
}

/// A stage whose lead session is recorded as running, with one subagent.
struct Run {
    fx: Fixture,
    session: Session,
    subagent: PathBuf,
}

impl Run {
    /// The lead used tokens at each of `main`, the subagent at each of `sub`.
    fn new(main: &[i64], sub: &[i64]) -> Self {
        let fx = Fixture::new();
        let lines = |tag: &str, times: &[i64]| {
            let lines: Vec<String> = times
                .iter()
                .map(|ts| line(&format!("{tag}{ts}"), *ts))
                .collect();
            body(&lines)
        };
        let transcript = fx.transcript(SESSION_UUID);
        std::fs::write(&transcript, lines("m", main)).expect("write transcript");
        let mut session = Session::new();
        session.assign_to_stage(STAGE.to_owned());
        session.status = SessionStatus::Running;
        session.created_at = at(NOW - 40_000);
        session.transcript_path = Some(transcript.to_string_lossy().into_owned());
        save_session(&session, &fx.work_root).expect("save session");
        let subagent = fx.add_subagent(SESSION_UUID, "agent-a1.jsonl", &lines("s", sub));
        Self {
            fx,
            session,
            subagent,
        }
    }

    fn work(&self) -> &Path {
        &self.fx.work_root
    }

    fn start(&self, ts: i64) {
        let session = &self.session.id;
        write_start(self.work(), STAGE, session, SESSION_UUID, AGENT, at(ts)).expect("start");
    }

    /// Appends the journal row the stop hook writes, which it also does for the
    /// second stop of a woken agent.
    fn stop(&self, ts: i64) {
        let digest = format!("sha256:{}", "0".repeat(64));
        let row = json!({
            "version": 1, "event_id": digest, "producer": "claude_subagent_stop",
            "identity": {"kind": "claude_subagent", "stage_id": STAGE,
                "loom_session_id": self.session.id, "parent_session_id": SESSION_UUID,
                "agent_id": AGENT, "agent_type": "worker", "transcript_path": self.subagent},
            "observed_at": at(ts).to_rfc3339(), "state": "completed",
            "evidence": {"transcript_bytes": 1, "final_record_sha256": digest},
        });
        let journal = self
            .work()
            .join("subagents")
            .join(STAGE)
            .join("lifecycle.jsonl");
        append(&journal, &format!("{row}\n"));
    }

    fn end_session(&mut self) {
        self.session.status = SessionStatus::Completed;
        save_session(&self.session, &self.fx.work_root).expect("save session");
    }

    fn scan(&self, now: i64) -> TokenFlow {
        let flow = self.fx.scan(now);
        assert_consistent(&flow);
        flow
    }
}

fn working(flow: &TokenFlow, kind: AgentKind) -> &[u32] {
    match kind {
        AgentKind::Main => &flow.plan.working.main,
        AgentKind::Subagent => &flow.plan.working.subagent,
        AgentKind::Codex => &flow.plan.working.codex,
        AgentKind::Agy => &flow.plan.working.agy,
    }
}

/// The meter (the newest value of each kind) counts exactly the active lanes.
fn assert_consistent(flow: &TokenFlow) {
    for kind in [
        AgentKind::Main,
        AgentKind::Subagent,
        AgentKind::Codex,
        AgentKind::Agy,
    ] {
        let lanes = flow
            .stages
            .iter()
            .flat_map(|stage| &stage.agents)
            .filter(|agent| agent.kind == kind && agent.active)
            .count();
        assert_eq!(
            working(flow, kind).last().copied(),
            Some(lanes as u32),
            "{kind:?} at {}",
            flow.observed_at
        );
    }
}

fn active(flow: &TokenFlow, kind: AgentKind) -> bool {
    let agents = agents_of(stage(flow, STAGE), kind);
    assert_eq!(agents.len(), 1, "one {kind:?} agent");
    agents[0].active
}

/// The newest `count` values of the subagent column.
fn newest(flow: &TokenFlow, count: usize) -> Vec<u32> {
    let column = &flow.plan.working.subagent;
    column[column.len() - count..].to_vec()
}

#[test]
fn an_ended_subagent_leaves_at_the_next_pass_and_keeps_its_past() {
    let run = Run::new(&[], &[NOW - 80, NOW - 10]);
    run.start(NOW - 85);
    assert!(active(&run.scan(NOW + 1), AgentKind::Subagent));

    run.stop(NOW + 3);
    let after = run.scan(NOW + 6);
    assert!(!active(&after, AgentKind::Subagent));
    assert_eq!(newest(&after, 5), [0, 1, 1, 1, 0]);

    // The bucket it ended in counts it once it is over: it worked in part of it.
    let later = run.scan(NOW + 36);
    assert!(!active(&later, AgentKind::Subagent));
    assert_eq!(newest(&later, 6), [0, 1, 1, 1, 1, 0]);
}

#[test]
fn a_running_subagent_counts_through_a_long_gap_without_tokens() {
    let run = Run::new(&[], &[NOW - 590]);
    run.start(NOW - 600);

    let flow = run.scan(NOW);

    assert!(active(&flow, AgentKind::Subagent));
    assert_eq!(newest(&flow, 21), [1; 21], "every bucket since its start");
    assert_eq!(newest(&flow, 22)[0], 0);
    assert!(active(&run.scan(NOW + 300), AgentKind::Subagent));
}

#[test]
fn a_main_session_waiting_on_its_workers_drops_soon_after_its_last_tokens() {
    let run = Run::new(&[NOW - 20], &[NOW - 600]);
    run.start(NOW - 610);

    assert!(active(&run.scan(NOW), AgentKind::Main));
    assert!(active(&run.scan(NOW + 29), AgentKind::Main));
    let waiting = run.scan(NOW + 30);
    assert!(!active(&waiting, AgentKind::Main));
    assert!(
        active(&waiting, AgentKind::Subagent),
        "its worker still runs"
    );
}

#[test]
fn a_subagent_loom_knows_nothing_of_falls_back_to_its_tokens() {
    let run = Run::new(&[], &[NOW - 20]);

    assert!(active(&run.scan(NOW), AgentKind::Subagent));
    assert!(!active(&run.scan(NOW + 30), AgentKind::Subagent));
}

#[test]
fn a_subagent_of_a_dead_session_does_not_linger() {
    require_signals!();
    let run = Run::new(&[NOW - 200], &[NOW - 200]);
    run.start(NOW - 210);
    let child = StandIn::group_leader(Command::new("sleep").arg("60"));
    write_test_pid_identity(run.work(), &run.session, child.id()).expect("pid identity");
    assert!(active(&run.scan(NOW), AgentKind::Subagent), "alive");

    drop(child);

    let flow = run.scan(NOW + 5);
    assert!(!active(&flow, AgentKind::Subagent));
    assert!(!active(&flow, AgentKind::Main));
}

#[test]
fn a_subagent_killed_alone_stops_counting_past_the_silence_bound() {
    let run = Run::new(&[], &[NOW - 7_200]);
    run.start(NOW - 7_210);
    let silent_since = |ts: i64| {
        std::fs::File::options()
            .write(true)
            .open(&run.subagent)
            .and_then(|file| file.set_modified(UNIX_EPOCH + Duration::from_secs(ts as u64)))
            .expect("set mtime");
    };

    silent_since(NOW - 60);
    assert!(active(&run.scan(NOW), AgentKind::Subagent));
    silent_since(NOW - 7_200);
    assert!(!active(&run.scan(NOW + 5), AgentKind::Subagent));
}

#[test]
fn a_session_recorded_as_ended_takes_its_subagents_with_it() {
    let mut run = Run::new(&[NOW - 5], &[NOW - 5]);
    run.start(NOW - 30);
    let flow = run.scan(NOW);
    assert!(active(&flow, AgentKind::Main) && active(&flow, AgentKind::Subagent));

    run.end_session();

    let flow = run.scan(NOW + 5);
    assert!(!active(&flow, AgentKind::Main) && !active(&flow, AgentKind::Subagent));
}

#[test]
fn tokens_used_after_a_recorded_end_count_again() {
    let mut run = Run::new(&[NOW - 5], &[]);
    run.end_session();
    assert!(!active(&run.scan(NOW), AgentKind::Main));

    append(
        &run.fx.transcript(SESSION_UUID),
        &body(&[line("m2", NOW + 31)]),
    );

    assert!(active(&run.scan(NOW + 35), AgentKind::Main));
}

#[test]
fn a_handback_without_a_stop_record_ends_the_subagent() {
    let run = Run::new(&[], &[NOW - 200]);
    run.start(NOW - 210);
    assert!(active(&run.scan(NOW), AgentKind::Subagent));

    let handback = json!({"type": "assistant", "message": {"role": "assistant", "content": [
        {"type": "tool_use", "id": "t1", "name": "SubagentHandback", "input": {"message": "done"}},
    ]}});
    append(&run.subagent, &format!("{handback}\n"));

    assert!(!active(&run.scan(NOW + 5), AgentKind::Subagent));
    assert!(!active(&run.scan(NOW + 65), AgentKind::Subagent));
}

/// The settled values of each pass's window must not change in a later one, and
/// the whole-run history must agree with them.
#[test]
fn settled_buckets_never_change_across_a_stop_a_wake_and_a_second_stop() {
    let run = Run::new(&[NOW - 10], &[NOW - 40]);
    run.start(NOW - 45);
    let mut seen = std::collections::BTreeMap::new();
    let passes = (0..60).map(|n| NOW + n * 10);
    for now in passes {
        match now - NOW {
            100 => run.stop(NOW + 97),
            300 => run.start(NOW + 295),
            460 => run.stop(NOW + 452),
            _ => {}
        }
        let flow = run.scan(now);
        let first = now.div_euclid(BUCKET_SECS) - (PLAN_SERIES_LEN as i64 - 1);
        let column = &flow.plan.working.subagent;
        for (offset, count) in column[..column.len() - 1].iter().enumerate() {
            let bucket = first + offset as i64;
            assert_eq!(*seen.entry(bucket).or_insert(*count), *count, "{bucket}");
        }
    }
    let history = Checkpoint::load(&run.fx.tokens_dir()).working;
    for (index, count) in history.counts.subagent.iter().enumerate() {
        let bucket = history.start + index as i64;
        assert_eq!(seen.get(&bucket), Some(count), "{bucket}");
    }
    let from = |ts: i64| (NOW + ts).div_euclid(BUCKET_SECS);
    let worked: Vec<i64> = seen
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(bucket, _)| *bucket)
        .collect();
    let expected: Vec<i64> = (NOW_BUCKET - 2..=from(97))
        .chain(from(295)..=from(452))
        .collect();
    assert_eq!(worked, expected);
}

/// A Codex worker started now, whose only tokens are ten minutes old.
fn codex_run(owner: Option<SessionStatus>) -> (Fixture, PathBuf, i64) {
    let fx = Fixture::new();
    let now = unix_now();
    fx.add_codex_thread(STAGE, THREAD_ID);
    fx.add_rollout(THREAD_ID, &body(&[codex_count(now - 600, [50, 20, 7])]));
    let stage_dir = fx.work_root.join("native-workers").join(STAGE);
    let dir = std::fs::read_dir(stage_dir)
        .expect("stage dir")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| read_manifest(path).is_ok())
        .expect("the invocation");
    // Discovery walks the stages of the session records.
    let mut session = Session::new();
    session.assign_to_stage(STAGE.to_owned());
    if let Some(status) = owner {
        session.id = read_manifest(&dir).expect("manifest").owner_session_id;
        session.status = status;
    }
    save_session(&session, &fx.work_root).expect("save session");
    (fx, dir, now)
}

fn codex_active(fx: &Fixture, now: i64) -> bool {
    let flow = fx.scan(now);
    assert_consistent(&flow);
    active(&flow, AgentKind::Codex)
}

#[test]
fn a_native_worker_counts_until_its_terminal_record() {
    let (fx, dir, now) = codex_run(None);
    assert!(codex_active(&fx, now + 60));

    EventLog::open(&dir)
        .expect("journal")
        .append(NativeEvent::Terminal {
            outcome: Outcome::Succeeded,
            reason: "done".into(),
        })
        .expect("terminal");

    assert!(!codex_active(&fx, now + 65));
}

#[test]
fn a_native_worker_without_a_terminal_record_does_not_linger() {
    let (fx, _, now) = codex_run(Some(SessionStatus::Running));
    assert!(codex_active(&fx, now + 60));
    assert!(!codex_active(&fx, now + 4_000), "silent past the bound");

    let (fx, _, now) = codex_run(Some(SessionStatus::Crashed));
    assert!(!codex_active(&fx, now + 60), "its owner session ended");
}

/// The buckets from the one holding `from` to the one holding `to`.
fn covered(from: i64, to: i64) -> Vec<i64> {
    (from.div_euclid(BUCKET_SECS)..=to.div_euclid(BUCKET_SECS)).collect()
}

/// The buckets the whole-run history counts a subagent in.
fn worked_in_history(run: &Run) -> Vec<i64> {
    let history = Checkpoint::load(&run.fx.tokens_dir()).working;
    let counts = history.counts.subagent.iter().enumerate();
    counts
        .filter(|(_, count)| **count > 0)
        .map(|(index, _)| history.start + index as i64)
        .collect()
}

#[test]
fn a_refused_checkpoint_keeps_the_runs_of_sessions_that_ended() {
    let mut run = Run::new(&[], &[NOW - 3_600]);
    run.start(NOW - 3_610);
    run.stop(NOW - 3_000);
    run.end_session();
    run.scan(NOW);
    let expected = covered(NOW - 3_610, NOW - 3_000);
    assert_eq!(worked_in_history(&run), expected);

    std::fs::write(
        run.fx.tokens_dir().join("checkpoint.json"),
        "{\"version\":0}",
    )
    .expect("write checkpoint");

    assert!(!active(&run.scan(NOW + 5), AgentKind::Subagent));
    assert_eq!(worked_in_history(&run), expected);
}

#[test]
fn a_stop_and_a_session_end_no_pass_saw_complete_the_run() {
    let mut run = Run::new(&[], &[NOW - 600]);
    run.start(NOW - 610);
    assert!(active(&run.scan(NOW - 400), AgentKind::Subagent));

    run.stop(NOW - 100);
    run.end_session();

    assert!(!active(&run.scan(NOW), AgentKind::Subagent));
    assert_eq!(worked_in_history(&run), covered(NOW - 610, NOW - 100));
}

#[test]
fn a_stop_recorded_before_the_session_process_died_completes_the_run() {
    require_signals!();
    let run = Run::new(&[], &[NOW - 600]);
    run.start(NOW - 610);
    run.stop(NOW - 100);
    let child = StandIn::group_leader(Command::new("sleep").arg("60"));
    write_test_pid_identity(run.work(), &run.session, child.id()).expect("pid identity");
    drop(child);

    assert!(!active(&run.scan(NOW), AgentKind::Subagent));
    assert_eq!(worked_in_history(&run), covered(NOW - 610, NOW - 100));
}

/// The journals of a session that is over are read once: rows that turn up in
/// them later change nothing.
#[test]
fn the_journals_of_an_ended_session_are_not_read_again() {
    let mut run = Run::new(&[], &[NOW - 600]);
    run.start(NOW - 610);
    run.stop(NOW - 400);
    run.end_session();
    run.scan(NOW);
    let first = worked_in_history(&run);

    run.start(NOW - 200);
    run.stop(NOW - 100);
    run.scan(NOW + 5);

    assert_eq!(worked_in_history(&run), first);
    assert_eq!(first, covered(NOW - 610, NOW - 400));
}

/// A new session record can take the transcript of one that ended, and wake its
/// subagent.
#[test]
fn a_session_resumed_after_its_end_has_its_journals_read_again() {
    let mut run = Run::new(&[], &[NOW - 600]);
    run.start(NOW - 610);
    run.stop(NOW - 400);
    run.end_session();
    run.scan(NOW);

    let mut resumed = Session::new();
    resumed.assign_to_stage(STAGE.to_owned());
    resumed.status = SessionStatus::Running;
    resumed.created_at = at(NOW);
    resumed
        .transcript_path
        .clone_from(&run.session.transcript_path);
    save_session(&resumed, run.work()).expect("save session");
    run.session = resumed;
    run.start(NOW + 40);
    assert!(active(&run.scan(NOW + 50), AgentKind::Subagent));
    run.stop(NOW + 160);
    run.end_session();

    run.scan(NOW + 300);

    let mut expected = covered(NOW - 610, NOW - 400);
    expected.extend(covered(NOW + 40, NOW + 160));
    assert_eq!(worked_in_history(&run), expected);
}
