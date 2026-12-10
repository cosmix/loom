//! Contract for the pre-turn write: `TurnPins::before_turn(session_id, feature)` (amendment E3)
//! runs before the fake host's paste of the message that starts a turn, for the opening and for
//! a queued user message alike, so the files Claude reads hold every accepted edit.
//!
//! The bridge here is built with its own `TurnPins` double (the shared harness hard-wires
//! `FakePins`); the double stamps each `before_turn` with an `Instant`, ordered against
//! `FakeHost::timed_calls`.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::fake_host::{Call, FakeHost};
use super::tests::{wait_for, wait_until};
use super::{Bridge, BridgeConfig, LaunchGuidance, StartRequest, TurnPins};
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::model::SessionState;
use crate::plan_session::spool::append_event;
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};

const OPENING: &str = "OPEN";

/// Records every `before_turn` call with the instant it began.
#[derive(Default)]
struct LoggingPins {
    before: Mutex<Vec<(Instant, String, Option<String>)>>,
}

impl TurnPins for LoggingPins {
    fn begin_turn(&self, _turn: &str) {}

    fn end_turn(&self, _turn: &str) -> Vec<(String, Option<String>)> {
        Vec::new()
    }

    fn before_turn(&self, session_id: &str, feature: Option<&str>) {
        let call = (
            Instant::now(),
            session_id.to_owned(),
            feature.map(str::to_owned),
        );
        self.before.lock().unwrap().push(call);
    }
}

/// A bridge over the fake host and `LoggingPins`; dropping it stops and joins the driver.
struct Rig {
    _tmp: tempfile::TempDir,
    transcripts: PathBuf,
    host: Arc<FakeHost>,
    pins: Arc<LoggingPins>,
    bridge: Arc<Bridge>,
    stop: Arc<AtomicBool>,
    driver: Option<JoinHandle<()>>,
}

impl Rig {
    fn new() -> Rig {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("project");
        fs::create_dir_all(root.join("doc/plans")).unwrap();
        let transcripts = tmp.path().join("transcripts");
        fs::create_dir_all(&transcripts).unwrap();
        let runtime = runtime_paths_under(&tmp.path().join("loom-home"), &root).unwrap();
        create_runtime_dir(&runtime).unwrap();
        let config = BridgeConfig {
            project_root: root.clone(),
            runtime,
            loom_bin: PathBuf::from("/nonexistent/loom"),
            claude_bin: PathBuf::from("/nonexistent/claude"),
            home: root.join("home"),
            closing_message: Arc::new(|| "CLOSE".to_owned()),
            delivery_timeout: Duration::from_secs(10),
            final_write_bound: Duration::from_secs(30),
            permission_deny_after: Duration::from_secs(3590),
            identity_interval: Duration::from_millis(100),
            tick: Duration::from_millis(20),
            fetch_policy: Default::default(),
            closing_write_on_recovery: true,
            standing_host_grants: true,
            turn_cap: 2,
        };
        let (host, pins) = (
            Arc::new(FakeHost::default()),
            Arc::new(LoggingPins::default()),
        );
        let turn_pins: Arc<dyn TurnPins> = pins.clone();
        let bridge = Bridge::new(config, host.clone(), Some(turn_pins));
        let stop = Arc::new(AtomicBool::new(false));
        let driver = Some(bridge.run(stop.clone()));
        bridge.recover();
        Rig {
            _tmp: tmp,
            transcripts,
            host,
            pins,
            bridge,
            stop,
            driver,
        }
    }

    fn request(&self) -> StartRequest {
        let guidance = Box::new(move |dir: &SessionDir| {
            Ok::<_, anyhow::Error>(LaunchGuidance {
                brief_path: dir.brief(),
                plugin_dir: dir.plugin(),
                opening_message: OPENING.to_owned(),
                model: "opus".to_owned(),
                effort: "medium".to_owned(),
                display_name: "loom plan: tests".to_owned(),
                opening_on_argv: false,
            })
        });
        StartRequest {
            kind: SessionKind::Authoring,
            guidance,
            opening_origin: None,
            offer: None,
            feature: None,
            plan: None,
            extra_env: Vec::new(),
        }
    }

    fn spool(&self, id: &str, dir: &SessionDir, event: &str, extra: Value) {
        let transcript = self.transcripts.join(format!("{id}.jsonl"));
        let mut payload = json!({"session_id": id, "transcript_path": transcript,
            "hook_event_name": event});
        for (key, value) in extra.as_object().unwrap() {
            payload[key] = value.clone();
        }
        append_event(dir.path(), event, &payload).unwrap();
        thread::sleep(Duration::from_millis(3));
    }

    fn wait_state(&self, id: &str, state: SessionState) {
        wait_until(&format!("state {state:?}"), || {
            self.bridge
                .sessions()
                .into_iter()
                .any(|(sid, _, s)| sid == id && s == state)
        });
    }

    /// The instant of the paste of `text` into `socket`.
    fn delivered_at(&self, socket: &str, text: &str) -> Instant {
        wait_for(&format!("the paste of {text}"), || {
            self.host
                .timed_calls()
                .into_iter()
                .find_map(|(at, call)| match call {
                    Call::Deliver(to, sent) if to == socket && sent == text => Some(at),
                    _ => None,
                })
        })
    }

    fn before_turns(&self, id: &str) -> Vec<Instant> {
        let calls = self.pins.before.lock().unwrap();
        for (_, session, feature) in calls.iter() {
            assert_eq!(session, id, "before_turn named another session");
            assert_eq!(feature, &None, "the session has no feature");
        }
        calls.iter().map(|(at, ..)| *at).collect()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(driver) = self.driver.take() {
            let _ = driver.join();
        }
    }
}

#[test]
fn pre_turn_write_runs_before_delivery() {
    let rig = Rig::new();
    let id = rig.bridge.start_session(rig.request()).unwrap();
    let (spec, _) = wait_for("the spawn", || rig.host.spec(&id));
    fs::write(rig.transcripts.join(format!("{id}.jsonl")), b"").unwrap();
    rig.spool(&id, &spec.dir, "SessionStart", json!({"source": "startup"}));
    let opening_at = rig.delivered_at(&spec.socket, OPENING);
    rig.spool(
        &id,
        &spec.dir,
        "UserPromptSubmit",
        json!({"prompt": OPENING}),
    );
    rig.wait_state(&id, SessionState::Working);
    rig.spool(&id, &spec.dir, "Stop", json!({}));
    rig.wait_state(&id, SessionState::Idle);
    let idle_at = Instant::now();

    rig.bridge.send(&id, "A".to_owned(), Vec::new()).unwrap();
    let message_at = rig.delivered_at(&spec.socket, "A");
    let before = rig.before_turns(&id);
    assert!(
        before.iter().any(|at| *at <= opening_at),
        "no before_turn ran before the opening's paste: {before:?} vs {opening_at:?}"
    );
    assert!(
        before.iter().any(|at| *at > idle_at && *at <= message_at),
        "no before_turn ran between the idle session and the paste of A: {before:?}"
    );
}
