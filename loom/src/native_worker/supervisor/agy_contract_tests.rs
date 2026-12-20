//! Contracts of the supervisor for an agy unit: an agy manifest runs over ACP
//! and journals its usage, and the run home is removed only once the boundary
//! is proven released.

use std::collections::VecDeque;
use std::io::{self, Cursor};
use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value};

use super::{finish_run_home, run_session, settle};
use crate::agy::home::{RunHome, TOKEN_FILE};
use crate::native_worker::boundary::Quiescence;
use crate::native_worker::ids::mint_invocation_id;
use crate::native_worker::model::{NativeEvent, Outcome, MAX_FRAME_BYTES};
use crate::native_worker::protocol::frame::{read_frame, FrameError, Transport};
use crate::native_worker::protocol::wire::SandboxMode;
use crate::native_worker::store::{read_events, read_report};
use crate::test_private_dirs::{create_dirs, private_tempdir};

// The harness is declared privately by each test module that uses it.
#[allow(clippy::duplicate_mod, dead_code)]
#[path = "../testkit/mod.rs"]
mod testkit;

use testkit::{agy_invocation, SteppingClock};

const SESSION: &str = "sess-1";
/// Polls after which the peer panics: a loop still polling by then never ends.
const MAX_POLLS: usize = 200_000;

/// An agy ACP peer: answers each request it knows by echoing its id, queuing
/// a prompt's updates before the prompt's answer.
struct AcpPeer {
    queue: VecDeque<Vec<u8>>,
    polls: usize,
    sent: Vec<Value>,
}

impl AcpPeer {
    fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            polls: 0,
            sent: Vec::new(),
        }
    }

    fn push(&mut self, frame: Value) {
        let mut raw = serde_json::to_vec(&frame).expect("serialize frame");
        raw.push(b'\n');
        self.queue.push_back(raw);
    }
}

impl Transport for AcpPeer {
    fn send(&mut self, frame: &Value) -> io::Result<()> {
        self.sent.push(frame.clone());
        let (Some(id), Some(method)) = (frame.get("id"), frame["method"].as_str()) else {
            return Ok(());
        };
        let id = id.clone();
        let result = match method {
            "initialize" => json!({ "protocolVersion": 1, "agentCapabilities": {} }),
            "session/new" => json!({ "sessionId": SESSION }),
            "session/set_model" => json!({}),
            "session/prompt" => {
                self.push(json!({
                    "jsonrpc": "2.0",
                    "method": "session/update",
                    "params": { "sessionId": SESSION, "update": {
                        "sessionUpdate": "agent_message_chunk",
                        "content": { "type": "text", "text": "Parser done." },
                    } },
                }));
                json!({ "stopReason": "end_turn", "usage": {
                    "inputTokens": 1200, "outputTokens": 80, "cachedReadTokens": 300,
                    "cachedWriteTokens": 0, "thoughtTokens": 20, "totalTokens": 1600,
                } })
            }
            _ => return Ok(()),
        };
        self.push(json!({ "jsonrpc": "2.0", "id": id, "result": result }));
        Ok(())
    }

    fn recv(&mut self, _timeout: Duration) -> Result<Option<Value>, FrameError> {
        self.polls += 1;
        assert!(
            self.polls <= MAX_POLLS,
            "the loop polled the peer {MAX_POLLS} times"
        );
        match self.queue.pop_front() {
            Some(raw) => read_frame(&mut Cursor::new(raw), MAX_FRAME_BYTES).map(Some),
            None => Ok(None),
        }
    }
}

/// The position of the first event `wanted` accepts.
fn first(events: &[NativeEvent], wanted: impl Fn(&NativeEvent) -> bool) -> usize {
    events
        .iter()
        .position(wanted)
        .unwrap_or_else(|| panic!("event missing from {events:?}"))
}

#[test]
#[serial_test::serial]
fn supervisor_runs_an_agy_manifest_over_acp() {
    let record = agy_invocation();
    let mut peer = AcpPeer::new();
    let clock = SteppingClock::new(&[]);
    let (outcome, reason) =
        run_session(&record.dir, &mut peer, &clock, SandboxMode::WorkspaceWrite)
            .expect("run_session");
    assert_eq!(outcome, Outcome::Succeeded, "reason: {reason}");
    settle(&record.dir, outcome, &reason, Quiescence::Released).expect("settle");
    let methods: Vec<&str> = peer
        .sent
        .iter()
        .filter_map(|f| f["method"].as_str())
        .collect();
    assert!(
        !methods.contains(&"thread/start"),
        "Codex frame sent: {methods:?}"
    );
    let events: Vec<NativeEvent> = read_events(&record.dir)
        .expect("events")
        .into_iter()
        .map(|record| record.event)
        .collect();
    let started = NativeEvent::ThreadStarted {
        thread_id: SESSION.into(),
    };
    let usages = events
        .iter()
        .filter(|e| matches!(e, NativeEvent::Usage { .. }))
        .count();
    assert_eq!(usages, 1, "{events:?}");
    let order = [
        first(&events, |e| *e == started),
        first(&events, |e| matches!(e, NativeEvent::TurnStarted { .. })),
        first(&events, |e| matches!(e, NativeEvent::TurnCompleted { .. })),
        first(&events, |e| matches!(e, NativeEvent::Usage { .. })),
        first(&events, |e| matches!(e, NativeEvent::ReportStored { .. })),
        first(&events, |e| matches!(e, NativeEvent::Terminal { .. })),
    ];
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "{order:?} in {events:?}"
    );
    let (text, _) = read_report(&record.dir, 1 << 20)
        .expect("report")
        .expect("a report");
    assert_eq!(text, "Parser done.");
}

/// A run home under `<root>/loom/agy`, whose login home holds a token file.
fn run_home(login: &Path) -> RunHome {
    let id = mint_invocation_id().expect("an invocation id");
    RunHome::create(login, &id, None).expect("a run home")
}

#[test]
#[serial_test::serial]
fn run_home_is_kept_unless_the_boundary_is_released() {
    let test = "supervisor::agy_contract_tests::run_home_is_kept_unless_the_boundary_is_released";
    if crate::process::sandbox_probe::skip_without_directory_owners(test) {
        return;
    }
    let dir = private_tempdir();
    let root = dir.path().canonicalize().expect("a canonical temp dir");
    let login = root.join("loom/agy/home");
    let cli = login.join(".gemini/antigravity-cli");
    create_dirs(&cli).expect("a login cli directory");
    std::fs::write(cli.join(TOKEN_FILE), "fake-token").expect("a fake token");

    let first_home = run_home(&login);
    let first_root = first_home.root().to_path_buf();
    let second_home = run_home(&login);
    let second_root = second_home.root().to_path_buf();
    assert!(first_root.is_dir() && second_root.is_dir());

    let released = finish_run_home(Some(first_home), Quiescence::Released).expect("released");
    assert!(released, "a released run home must be removed");
    assert!(
        !first_root.exists(),
        "{} survived a release",
        first_root.display()
    );

    let unverified = Quiescence::Unverified("members remain".into());
    let kept = finish_run_home(Some(second_home), unverified).expect("unverified");
    assert!(!kept, "an unverified run home must be kept");
    let token = second_root.join(".gemini/antigravity-cli").join(TOKEN_FILE);
    assert!(
        token.is_file(),
        "{} removed before release",
        token.display()
    );

    let none = finish_run_home(None, Quiescence::Released).expect("no run home");
    assert!(!none);
}
