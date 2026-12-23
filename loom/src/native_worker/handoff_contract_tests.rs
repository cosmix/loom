//! Contracts of stage codex-lane (plan Decision 7, hand-off): a worker whose
//! deadline passed asks the interrupted thread for one more turn, stores its
//! answer as a partial report and ends `TimedOut`; a hand-off turn that never
//! finishes ends at its own bound without a report.
//!
//! The scripted peer answers by the `method` of each frame sent, so it can
//! answer a second `turn/start`; the reply shapes follow `testkit/peer.rs`.

use crate::native_worker::model::Provider;
use std::cell::Cell;
use std::collections::VecDeque;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use chrono::Utc;
use serde_json::{json, Value};

use super::ids::NATIVE_DEADLINE_SECS;
use super::machine::HANDOFF_TURN_SECS;
use super::model::{NativeManifest, Outcome};
use super::protocol::frame::{FrameError, Transport};
use super::protocol::wire::SandboxMode;
use super::store::{create_invocation, read_report};
use super::supervisor::{run_session, Clock};
use crate::utils::sha256_hex;

const THREAD: &str = "thr-h";
const ANSWER: &str = "Finished: a.rs. Remaining: b.rs. Notes: none.";
const BRIEF: &[u8] = b"Write the file.";
/// Polls after which the peer panics: a loop still polling by then never ends.
const MAX_POLLS: usize = 200_000;

struct Invocation {
    _tmp: tempfile::TempDir,
    dir: PathBuf,
}

fn invocation() -> Invocation {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let work = tmp.path().join("work");
    let workspace = tmp.path().join("worktree");
    fs::create_dir_all(&work).expect("work dir");
    fs::create_dir_all(&workspace).expect("worktree dir");
    let manifest = NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: "handoff-contract".to_string(),
        unit_id: "h1".to_string(),
        invocation_id: "inv-00112233445566778899aabbccddeeff".to_string(),
        owner_session_id: "session-handoff".to_string(),
        workspace_root: workspace.clone(),
        brief_path: workspace.join("brief.md"),
        brief_sha256: sha256_hex(BRIEF),
        model: "gpt-6.1-terra".to_string(),
        effort: "xhigh".to_string(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: Utc::now(),
        subagents: false,
        subagents_off: None,
    };
    let dir = create_invocation(&work, &manifest, BRIEF).expect("create invocation");
    Invocation { _tmp: tmp, dir }
}

/// A clock that reads a start instant plus the shared offset.
struct CellClock {
    start: Instant,
    offset: Rc<Cell<Duration>>,
}

impl Clock for CellClock {
    fn now(&self) -> Instant {
        self.start + self.offset.get()
    }
}

/// Answers by method. The first `turn/start` moves the clock past the
/// deadline; the second (the hand-off) is answered with a final message when
/// `answer_handoff`, else left unanswered while the clock passes its bound.
struct HandoffPeer {
    offset: Rc<Cell<Duration>>,
    answer_handoff: bool,
    queue: VecDeque<Value>,
    turn_starts: usize,
    polls: usize,
}

impl HandoffPeer {
    fn new(offset: Rc<Cell<Duration>>, answer_handoff: bool) -> Self {
        Self {
            offset,
            answer_handoff,
            queue: VecDeque::new(),
            turn_starts: 0,
            polls: 0,
        }
    }

    fn advance(&self, secs: u64) {
        self.offset
            .set(self.offset.get() + Duration::from_secs(secs));
    }

    fn turn_start(&mut self, id: &Value) {
        self.turn_starts += 1;
        if self.turn_starts == 1 {
            self.reply(id, json!({ "turn": { "id": "t1" } }));
            self.advance(NATIVE_DEADLINE_SECS + 1);
        } else if self.answer_handoff {
            self.reply(id, json!({ "turn": { "id": "t2" } }));
            self.queue.push_back(agent_message("t2", ANSWER));
            self.queue.push_back(turn_completed("t2", "completed"));
        } else {
            self.advance(HANDOFF_TURN_SECS + 1);
        }
    }

    fn reply(&mut self, id: &Value, result: Value) {
        self.queue.push_back(json!({ "id": id, "result": result }));
    }
}

fn agent_message(turn: &str, text: &str) -> Value {
    json!({
        "method": "item/completed",
        "params": {
            "threadId": THREAD,
            "turnId": turn,
            "item": { "type": "agentMessage", "id": "m-h", "text": text, "phase": "final_answer" },
        },
    })
}

fn turn_completed(turn: &str, status: &str) -> Value {
    json!({
        "method": "turn/completed",
        "params": { "threadId": THREAD, "turn": { "id": turn, "status": status } },
    })
}

impl Transport for HandoffPeer {
    fn send(&mut self, frame: &Value) -> io::Result<()> {
        let method = frame.get("method").and_then(Value::as_str);
        let (Some(id), Some(method)) = (frame.get("id").cloned(), method) else {
            return Ok(());
        };
        match method {
            "initialize" => self.reply(&id, json!({ "userAgent": "codex" })),
            "thread/start" => self.reply(&id, json!({ "thread": { "id": THREAD } })),
            "turn/start" => self.turn_start(&id),
            "turn/interrupt" => {
                self.reply(&id, json!({}));
                self.queue.push_back(turn_completed("t1", "interrupted"));
            }
            _ => {}
        }
        Ok(())
    }

    fn recv(&mut self, _timeout: Duration) -> Result<Option<Value>, FrameError> {
        self.polls += 1;
        assert!(
            self.polls <= MAX_POLLS,
            "the loop polled the peer {MAX_POLLS} times without ending"
        );
        Ok(self.queue.pop_front())
    }
}

/// Runs a session against the peer; returns its outcome, reason and the
/// number of `turn/start` frames the peer received.
fn run(record: &Invocation, answer_handoff: bool) -> (Outcome, String, usize) {
    let offset = Rc::new(Cell::new(Duration::ZERO));
    let clock = CellClock {
        start: Instant::now(),
        offset: Rc::clone(&offset),
    };
    let mut peer = HandoffPeer::new(offset, answer_handoff);
    let mode = SandboxMode::WorkspaceWrite;
    let (outcome, reason) = run_session(&record.dir, &mut peer, &clock, mode).expect("run_session");
    (outcome, reason, peer.turn_starts)
}

#[test]
fn a_timed_out_unit_leaves_a_partial_report() {
    let record = invocation();
    let (outcome, reason, turn_starts) = run(&record, true);
    assert_eq!(outcome, Outcome::TimedOut, "reason: {reason}");
    assert_eq!(reason, "deadline expired; hand-off report stored");
    assert_eq!(
        turn_starts, 2,
        "expected the task turn and one hand-off turn"
    );
    let report = read_report(&record.dir, 1 << 20).expect("report.md readable");
    let (text, complete) = report.expect("no hand-off report was stored");
    assert!(!complete, "a hand-off report is partial");
    assert!(
        text.starts_with("TIMED OUT: partial work\n\n"),
        "report header: {text}"
    );
    assert!(text.contains(ANSWER), "report misses the answer: {text}");
}

#[test]
fn a_silent_handoff_turn_ends_timed_out_without_a_report() {
    let record = invocation();
    let (outcome, reason, turn_starts) = run(&record, false);
    assert_eq!(outcome, Outcome::TimedOut, "reason: {reason}");
    assert_eq!(
        reason,
        "deadline expired; hand-off turn did not finish within 90 s"
    );
    assert_eq!(
        turn_starts, 2,
        "expected the task turn and one hand-off turn"
    );
    let report = read_report(&record.dir, 1 << 20).expect("report.md readable");
    assert!(report.is_none(), "a silent hand-off stored a report");
}
