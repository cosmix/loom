//! The harness the bridge's unit tests drive: a runtime directory, a bridge over the fake host,
//! spool and transcript writers and bounded waits.

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use serde_json::{json, Value};

use super::fake_host::{FakeHost, FakePins};
use super::session::Phase;
use super::tests::{append_record, wait_for, wait_until};
use super::TurnPins;
use super::{
    Bridge, BridgeConfig, BridgeEvent, EndCause, EndOutcome, LaunchGuidance, StartRequest,
};
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::model::{
    ChatDelta, ChatSnapshot, DenyReason, Item, SessionState, SessionView,
};
use crate::plan_session::permission::{Answer, Behavior};
use crate::plan_session::spool::append_event;
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under, RuntimePaths};

pub(super) const OPENING: &str = "OPEN";
pub(super) const CLOSING: &str = "CLOSE";

/// A hosted planner's options: no closing write at recovery, no standing host grants.
pub(super) fn hosted(config: &mut BridgeConfig) {
    config.closing_write_on_recovery = false;
    config.standing_host_grants = false;
}

/// One session as a test sees it.
pub(super) struct Sess {
    pub(super) id: String,
    pub(super) dir: SessionDir,
    pub(super) socket: String,
    pub(super) pid: u32,
    pub(super) transcript: PathBuf,
}

/// Keep every event and chat delta `bridge` publishes.
fn record(
    bridge: &Bridge,
    events: &Arc<Mutex<Vec<BridgeEvent>>>,
    deltas: &Arc<Mutex<Vec<ChatDelta>>>,
) {
    let (seen, published) = (events.clone(), deltas.clone());
    bridge.subscribe(Box::new(move |event: &BridgeEvent| {
        seen.lock().unwrap().push(event.clone());
    }));
    bridge.subscribe_chat_sessions(Box::new(move |_: &str, delta: &ChatDelta| {
        published.lock().unwrap().push(delta.clone());
    }));
}

/// A running bridge over the fake host; dropping it stops and joins the driver.
pub(super) struct Harness {
    tmp: tempfile::TempDir,
    pub(super) runtime: RuntimePaths,
    pub(super) host: Arc<FakeHost>,
    pub(super) pins: Arc<FakePins>,
    pub(super) events: Arc<Mutex<Vec<BridgeEvent>>>,
    pub(super) deltas: Arc<Mutex<Vec<ChatDelta>>>,
    pub(super) bridge: Arc<Bridge>,
    stop: Arc<AtomicBool>,
    driver: Option<JoinHandle<()>>,
}

impl Harness {
    /// A bridge whose recovery has not run (`start_session` is Busy until `recover`).
    pub(super) fn new(tweak: impl FnOnce(&mut BridgeConfig)) -> Harness {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("project");
        fs::create_dir_all(root.join("doc/plans")).unwrap();
        fs::create_dir_all(tmp.path().join("transcripts")).unwrap();
        let runtime = runtime_paths_under(&tmp.path().join("loom-home"), &root).unwrap();
        create_runtime_dir(&runtime).unwrap();
        let mut config = BridgeConfig {
            project_root: root.clone(),
            runtime: runtime.clone(),
            loom_bin: PathBuf::from("/nonexistent/loom"),
            claude_bin: PathBuf::from("/nonexistent/claude"),
            home: root.join("home"),
            closing_message: Arc::new(|| CLOSING.to_owned()),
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
        tweak(&mut config);
        let (host, pins) = (Arc::new(FakeHost::default()), Arc::new(FakePins::default()));
        let turn_pins: Arc<dyn TurnPins> = pins.clone();
        let bridge = Bridge::new(config, host.clone(), Some(turn_pins));
        let events: Arc<Mutex<Vec<BridgeEvent>>> = Arc::default();
        let deltas: Arc<Mutex<Vec<ChatDelta>>> = Arc::default();
        record(&bridge, &events, &deltas);
        let stop = Arc::new(AtomicBool::new(false));
        let driver = Some(bridge.run(stop.clone()));
        Harness {
            tmp,
            runtime,
            host,
            pins,
            events,
            deltas,
            bridge,
            stop,
            driver,
        }
    }

    /// `new` followed by a recovery over the empty sessions directory.
    pub(super) fn ready(tweak: impl FnOnce(&mut BridgeConfig)) -> Harness {
        let harness = Harness::new(tweak);
        harness.bridge.recover();
        harness
    }

    pub(super) fn transcript_of(&self, id: &str) -> PathBuf {
        let transcripts = self.tmp.path().join("transcripts");
        transcripts.join(format!("{id}.jsonl"))
    }

    pub(super) fn request(&self, kind: SessionKind, opening: &str, on_argv: bool) -> StartRequest {
        let opening = opening.to_owned();
        let guidance = Box::new(move |dir: &SessionDir| {
            Ok::<_, anyhow::Error>(LaunchGuidance {
                brief_path: dir.brief(),
                plugin_dir: dir.plugin(),
                opening_message: opening,
                model: "opus".to_owned(),
                effort: "medium".to_owned(),
                display_name: "loom plan: tests".to_owned(),
                opening_on_argv: on_argv,
            })
        });
        let opening_origin = None;
        let extra_env = Vec::new();
        StartRequest {
            kind,
            guidance,
            opening_origin,
            offer: None,
            feature: None,
            plan: None,
            extra_env,
        }
    }

    /// Start a session and wait for its spawn; it is still Starting.
    pub(super) fn start(&self, kind: SessionKind) -> Sess {
        let id = self
            .bridge
            .start_session(self.request(kind, OPENING, false))
            .unwrap();
        self.sess(&id)
    }

    pub(super) fn sess(&self, id: &str) -> Sess {
        let (spec, pid) = wait_for("the spawn", || self.host.spec(id));
        let transcript = self.transcript_of(id);
        fs::write(&transcript, b"").unwrap();
        let (id, dir, socket) = (id.to_owned(), spec.dir, spec.socket);
        Sess {
            id,
            dir,
            socket,
            pid,
            transcript,
        }
    }

    /// Start a session and run its opening turn to its end.
    pub(super) fn idle(&self, kind: SessionKind) -> Sess {
        let s = self.start(kind);
        self.spool(&s, "SessionStart", json!({"source": "startup"}));
        wait_until("the opening", || {
            self.host.delivered(&s.socket) == [OPENING]
        });
        self.working(&s);
        self.spool(&s, "Stop", json!({}));
        self.wait_state(&s, SessionState::Idle);
        // The state reads Idle before the driver publishes the turn's `TurnEnded`: a test that
        // counts ended turns from here would otherwise count the opening's among its own.
        wait_until("the opening turns ended", || self.turns_ended(&s));
        s
    }

    /// Every turn `s` started has its `TurnEnded` recorded.
    fn turns_ended(&self, s: &Sess) -> bool {
        let count = |ended: bool| {
            self.count_events(|event| match event {
                BridgeEvent::TurnStarted { id, .. } => !ended && *id == s.id,
                BridgeEvent::TurnEnded { id, .. } => ended && *id == s.id,
                _ => false,
            })
        };
        count(false) == count(true)
    }

    pub(super) fn working(&self, s: &Sess) {
        self.spool(s, "UserPromptSubmit", json!({"prompt": "go on"}));
        self.wait_state(s, SessionState::Working);
    }

    /// Append one hook event line the way the hook does.
    pub(super) fn spool(&self, s: &Sess, event: &str, extra: Value) {
        let mut payload = json!({"session_id": s.id, "transcript_path": s.transcript,
            "hook_event_name": event});
        for (key, value) in extra.as_object().unwrap() {
            payload[key] = value.clone();
        }
        append_event(s.dir.path(), event, &payload).unwrap();
        thread::sleep(Duration::from_millis(3));
    }

    pub(super) fn permission(&self, s: &Sess, tool: &str, input: Value) -> String {
        let request = uuid::Uuid::new_v4().to_string();
        let extra = json!({"request_id": request, "tool_name": tool, "tool_input": input});
        self.spool(s, "PermissionRequest", extra);
        request
    }

    pub(super) fn record(&self, s: &Sess, record: Value) {
        append_record(&s.transcript, record, &s.id);
    }

    pub(super) fn answer(&self, s: &Sess, request: &str) -> Option<Answer> {
        let bytes = fs::read(s.dir.answers().join(format!("{request}.json"))).ok()?;
        serde_json::from_slice(&bytes).ok()
    }

    pub(super) fn wait_deny(&self, s: &Sess, request: &str, reason: DenyReason) {
        let answer = wait_for("the deny answer", || self.answer(s, request));
        assert_eq!(answer.behavior, Behavior::Deny, "{answer:?}");
        assert_eq!(answer.reason, Some(reason), "{answer:?}");
    }

    /// Texts pasted into the session, the opening excluded.
    pub(super) fn sent(&self, s: &Sess) -> Vec<String> {
        let delivered = self.host.delivered(&s.socket).into_iter();
        delivered.filter(|text| text != OPENING).collect()
    }

    pub(super) fn state(&self, s: &Sess) -> Option<SessionState> {
        let listed = self
            .bridge
            .sessions()
            .into_iter()
            .find(|(id, ..)| *id == s.id);
        listed.map(|(_, _, state)| state).or_else(|| {
            let events = self.events.lock().unwrap();
            events.iter().rev().find_map(|event| match event {
                BridgeEvent::State { id, state } if *id == s.id => Some(*state),
                _ => None,
            })
        })
    }

    pub(super) fn wait_state(&self, s: &Sess, state: SessionState) {
        wait_until(&format!("state {state:?}"), || self.state(s) == Some(state));
    }

    pub(super) fn ended(&self, id: &str) -> Option<EndOutcome> {
        let events = self.events.lock().unwrap();
        events.iter().find_map(|event| match event {
            BridgeEvent::Ended {
                id: ended, outcome, ..
            } if ended == id => Some(outcome.clone()),
            _ => None,
        })
    }

    /// The cause the session's `Ended` carried: `None` until the event arrives.
    pub(super) fn ended_cause(&self, id: &str) -> Option<Option<EndCause>> {
        let events = self.events.lock().unwrap();
        events.iter().find_map(|event| match event {
            BridgeEvent::Ended {
                id: ended, cause, ..
            } if ended == id => Some(*cause),
            _ => None,
        })
    }

    /// Wait until the final turn's `Stop` reached the close gate, then whether the gate held:
    /// the session is live and no close is pending. The gate latches `closing_stopped` and
    /// sets `close_ready` in one locked step, so this reads its decision instead of sleeping
    /// and racing the teardown that removes the session directory.
    pub(super) fn close_held(&self, s: &Sess) -> bool {
        wait_for("the final turn's Stop", || {
            let inner = self.bridge.lock();
            let Some(session) = inner.sessions.get(&s.id) else {
                return Some(false);
            };
            let open =
                matches!(session.phase, Phase::Live) && session.flow.ending.close_ready.is_none();
            session.flow.ending.closing_stopped.then_some(open)
        })
    }

    /// The snapshot of the listed chat session, for a test that has one; empty without one.
    pub(super) fn chat(&self) -> ChatSnapshot {
        let listed = self.bridge.sessions().into_iter();
        let mut snapshots = listed.filter_map(|(id, ..)| self.bridge.chat_snapshot_of(&id));
        snapshots.next().unwrap_or(ChatSnapshot {
            session: None,
            turns: Vec::new(),
            queue: Vec::new(),
        })
    }

    /// The view `id` published last: all that is left of a session once it is removed.
    pub(super) fn last_view(&self, id: &str) -> Option<SessionView> {
        let deltas = self.deltas.lock().unwrap();
        deltas.iter().rev().find_map(|delta| match delta {
            ChatDelta::Session { session } if session.id == id => Some(session.clone()),
            _ => None,
        })
    }

    /// Every version of every item the chat deltas carried, in publish order.
    pub(super) fn published_items(&self) -> Vec<Item> {
        let deltas = self.deltas.lock().unwrap();
        let items = deltas.iter().flat_map(|delta| match delta {
            ChatDelta::TurnAdded { turn } => turn.items.clone(),
            ChatDelta::ItemAdded { item, .. } | ChatDelta::ItemReplaced { item, .. } => {
                vec![item.clone()]
            }
            _ => Vec::new(),
        });
        items.collect()
    }

    pub(super) fn count_events(&self, wanted: impl Fn(&BridgeEvent) -> bool) -> usize {
        let events = self.events.lock().unwrap();
        events.iter().filter(|event| wanted(event)).count()
    }
}

impl Drop for Harness {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(driver) = self.driver.take() {
            let _ = driver.join();
        }
    }
}
