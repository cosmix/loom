//! Chat wiring over a fake session host; `tests_dispatch` shares this harness.

use crate::fs::docs_root::DocsRoot;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{json, Value};

use super::guidance::{FixedGuidance, GuidanceProvider};
use super::install_with;
use crate::plan_server::authoring::{Take, GRACE};
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::context_hosted::Hosted;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::{IdentityGate, Person, PersonId};
use crate::plan_server::hosted::membership::creation;
use crate::plan_server::ids::{BrowserId, ConnCtx};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::records::{schema, Records};
use crate::plan_server::wire::chat::ChatCommand;
use crate::plan_server::wire::server::{MissingPrereq, PrereqKind};
use crate::plan_session::bridge::host::{LaunchSpec, SessionHost, Spawned};
use crate::plan_session::bridge::{
    Bridge, BridgeEvent, EndCause, EndMode, EndOutcome, StartRequest,
};
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::model::{ChatDelta, ChatSnapshot, SessionState};
use crate::plan_session::scope::{self, KickoffSize, SessionScope};
use crate::plan_session::spool::append_event;
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};
use crate::planning::watch::OwnWrites;
use crate::process::{IdentityStatus, ProcessIdentity};

/// Records launches and deliveries; every process is alive; spawns fail when told to.
#[derive(Default)]
pub(super) struct FakeHost {
    delivered: Mutex<Vec<(String, String)>>,
    specs: Mutex<Vec<LaunchSpec>>,
    pub(super) fail_spawn: AtomicBool,
    next_pid: AtomicU32,
}

impl FakeHost {
    pub(super) fn delivered_to(&self, socket: &str) -> Vec<String> {
        let delivered = self.delivered.lock().unwrap();
        let to = delivered.iter().filter(|(to, _)| to == socket);
        to.map(|(_, text)| text.clone()).collect()
    }
}

impl SessionHost for FakeHost {
    fn spawn(&self, spec: &LaunchSpec) -> anyhow::Result<Spawned> {
        anyhow::ensure!(!self.fail_spawn.load(Ordering::SeqCst), "scripted failure");
        self.specs.lock().unwrap().push(spec.clone());
        let pid = 3_800_000 + self.next_pid.fetch_add(1, Ordering::SeqCst);
        let start_time = Some(42);
        let identity = ProcessIdentity { pid, start_time };
        Ok(Spawned { identity })
    }

    fn deliver(&self, socket: &str, _target: &str, text: &str) -> anyhow::Result<()> {
        let call = (socket.to_owned(), text.to_owned());
        self.delivered.lock().unwrap().push(call);
        Ok(())
    }

    fn interrupt(&self, _socket: &str, _target: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn teardown(&self, _socket: &str) -> anyhow::Result<()> {
        Ok(())
    }

    fn identity(&self, _identity: ProcessIdentity) -> IdentityStatus {
        IdentityStatus::VerifiedAlive
    }
}

/// One open tab; a thread keeps its frames, so the hub's queue never fills.
pub(super) struct Tab {
    pub(super) conn: ConnCtx,
    /// The `on_open` frames.
    pub(super) opened: Vec<Value>,
    log: Arc<Mutex<Vec<Value>>>,
}

impl Tab {
    pub(super) fn frames(&self) -> Vec<Value> {
        self.log.lock().unwrap().clone()
    }
}

/// The one live session of a shared scenario, observed through the per-session API in both
/// modes.
pub(super) struct FixtureBridge(Arc<Bridge>);

impl std::ops::Deref for FixtureBridge {
    type Target = Arc<Bridge>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl FixtureBridge {
    pub(super) fn sole_session_id(&self) -> Option<String> {
        let mut chats = self
            .0
            .sessions()
            .into_iter()
            .filter(|(_, kind, _)| !kind.is_background());
        let (id, _, _) = chats.next()?;
        assert!(
            chats.next().is_none(),
            "multiple sessions require an explicit id"
        );
        Some(id)
    }

    /// The sole session's snapshot as the holder sees it, or with `holder` false as a
    /// read-only tab does; empty while no session runs.
    pub(super) fn sole_snapshot(&self, holder: bool) -> ChatSnapshot {
        let own = self
            .sole_session_id()
            .and_then(|id| self.0.chat_snapshot_of(&id));
        let mut snapshot = own.unwrap_or(ChatSnapshot {
            session: None,
            turns: Vec::new(),
            queue: Vec::new(),
        });
        if !holder {
            snapshot
                .queue
                .iter_mut()
                .for_each(|queued| queued.text = None);
        }
        snapshot
    }

    pub(super) fn on_chat_delta(&self, listener: Box<dyn Fn(&ChatDelta) + Send + Sync>) {
        self.0
            .subscribe_chat_sessions(Box::new(move |_, delta| listener(delta)));
    }
}

/// A planning context with the chat installed over the fake host, recovery done.
pub(super) struct Fixture {
    tmp: tempfile::TempDir,
    pub(super) ctx: Arc<PlanContext>,
    pub(super) host: Arc<FakeHost>,
    pub(super) bridge: FixtureBridge,
    pub(super) events: Arc<Mutex<Vec<BridgeEvent>>>,
}

impl Fixture {
    pub(super) fn new(read_only: bool) -> Fixture {
        Self::with_mode(read_only, false)
    }

    pub(super) fn with_mode(read_only: bool, hosted: bool) -> Fixture {
        Self::with_cap(read_only, hosted, None)
    }

    /// [`Fixture::with_mode`] with `cap` Claude turns at once in place of the configured number.
    pub(super) fn with_cap(read_only: bool, hosted: bool, cap: Option<u32>) -> Fixture {
        let tmp = tempfile::tempdir().unwrap();
        let root = fixture_root(tmp.path(), hosted);
        let (message, fix) = ("tmux is missing".into(), "install tmux".into());
        let problem = MissingPrereq {
            what: PrereqKind::Tmux,
            message,
            fix,
        };
        let read_only = ReadOnly::from_problems(read_only.then_some(problem).into_iter().collect());
        let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 7272);
        let bind = BindInfo::new(local, &"ab".repeat(32));
        let runtime = runtime_paths_under(&tmp.path().join("loom-home"), &root).unwrap();
        create_runtime_dir(&runtime).unwrap();
        let ctx = PlanContext::new(root.clone(), read_only, bind, OwnWrites::default());
        let ctx = ctx.unwrap().with_runtime(runtime.clone());
        let (ctx, host) = (Arc::new(ctx), Arc::new(FakeHost::default()));
        if hosted {
            attach_hosted(&ctx);
        }
        install_with(&ctx, host.clone(), Arc::new(FixedGuidance), move |config| {
            config.runtime = runtime;
            config.home = root.join("home");
            config.claude_bin = "/nonexistent/claude".into(); // FakeHost never runs it
            config.tick = Duration::from_millis(20);
            config.identity_interval = Duration::from_millis(100);
            config.final_write_bound = Duration::from_secs(5);
            config.turn_cap = cap.unwrap_or(config.turn_cap);
        });
        let bridge = ctx.services().bridge().unwrap();
        let events: Arc<Mutex<Vec<BridgeEvent>>> = Arc::default();
        let seen = events.clone();
        bridge.subscribe(Box::new(move |event| {
            seen.lock().unwrap().push(event.clone())
        }));
        let (tx, rx) = mpsc::channel();
        bridge.on_recovered(Box::new(move |_| tx.send(()).unwrap_or_default()));
        rx.recv_timeout(Duration::from_secs(5)).expect("recovery");
        Fixture {
            tmp,
            ctx,
            host,
            bridge: FixtureBridge(bridge),
            events,
        }
    }

    /// Open a tab of `browser`, counted by authoring as an open connection.
    pub(super) fn connect(&self, browser: &BrowserId) -> Tab {
        self.connect_as(browser, None)
    }

    fn connect_as(&self, browser: &BrowserId, person: Option<Person>) -> Tab {
        let mut conn = self.ctx.conn_ctx(browser.clone());
        conn.person = person.map(Arc::new);
        let rx = self.ctx.hub().register(&conn);
        self.ctx.authoring().connection_opened(browser);
        let parse = |frame: &str| serde_json::from_str::<Value>(frame).unwrap();
        let opened = self.ctx.hub().open_frames(&conn);
        let opened = opened.iter().map(|frame| parse(frame)).collect();
        self.ctx.hub().opened(&conn);
        let log: Arc<Mutex<Vec<Value>>> = Arc::default();
        let keep = log.clone();
        thread::spawn(move || rx.iter().for_each(|f| keep.lock().unwrap().push(parse(&f))));
        Tab { conn, opened, log }
    }
    /// Dispatch `cmd` from `tab` and return its `result` frame.
    pub(super) fn command(&self, tab: &Tab, cmd: ChatCommand) -> Value {
        let before = tab.frames().len();
        super::dispatch(&self.ctx, &tab.conn, cmd);
        wait_for("the result frame", || {
            let mut after = tab.frames().into_iter().skip(before);
            after.find(|frame| frame["frame"] == "result")
        })
    }
    /// Start a New chat from `tab` and wait for its launch.
    pub(super) fn start(&self, tab: &Tab) -> LaunchSpec {
        assert_eq!(self.command(tab, start()), ok_result(), "start refused");
        let id = wait_for("the chat", || self.bridge.sole_session_id());
        self.launched(&id)
    }
    pub(super) fn launched(&self, id: &str) -> LaunchSpec {
        wait_for("the spawn", || {
            let specs = self.host.specs.lock().unwrap();
            specs.iter().find(|spec| spec.id == id).cloned()
        })
    }
    /// Start a New chat and run its opening turn to Idle.
    pub(super) fn idle_chat(&self, tab: &Tab) -> LaunchSpec {
        let s = self.start(tab);
        self.spool(&s, "SessionStart", json!({"source": "startup"}));
        let opened = || self.host.delivered_to(&s.socket).len() == 1;
        wait_until("the opening", opened);
        self.spool(&s, "UserPromptSubmit", json!({"prompt": "opening"}));
        self.wait_state(&s, SessionState::Working);
        self.spool(&s, "Stop", json!({}));
        self.wait_state(&s, SessionState::Idle);
        s
    }
    /// Append one hook event the way the hook does.
    pub(super) fn spool(&self, s: &LaunchSpec, event: &str, extra: Value) {
        let transcript = self.tmp.path().join(format!("transcripts/{}.jsonl", s.id));
        if !transcript.exists() {
            std::fs::write(&transcript, b"").unwrap();
        }
        let mut payload = json!({"session_id": s.id, "transcript_path": transcript,
            "hook_event_name": event});
        for (key, value) in extra.as_object().unwrap() {
            payload[key] = value.clone();
        }
        append_event(s.dir.path(), event, &payload).unwrap();
        thread::sleep(Duration::from_millis(3));
    }
    pub(super) fn state(&self, s: &LaunchSpec) -> Option<SessionState> {
        let mut sessions = self.bridge.sessions().into_iter();
        sessions
            .find(|(id, ..)| *id == s.id)
            .map(|(.., state)| state)
    }
    pub(super) fn wait_state(&self, s: &LaunchSpec, state: SessionState) {
        wait_until(&format!("state {state:?}"), || self.state(s) == Some(state));
    }
    pub(super) fn ended(&self, id: &str) -> Vec<EndOutcome> {
        let events = self.events.lock().unwrap();
        let ended = events.iter().filter_map(|event| match event {
            BridgeEvent::Ended {
                id: ended, outcome, ..
            } if ended == id => Some(outcome.clone()),
            _ => None,
        });
        ended.collect()
    }

    /// Wait for the closing message, then run its turn to the Stop that ends the chat.
    pub(super) fn finish_final_write(&self, s: &LaunchSpec) {
        let closing = self
            .ctx
            .services()
            .chat_state()
            .guidance
            .get()
            .unwrap()
            .closing_message();
        let pasted = || self.host.delivered_to(&s.socket).contains(&closing);
        wait_until("the closing message", pasted);
        self.spool(s, "UserPromptSubmit", json!({"prompt": closing}));
        self.spool(s, "Stop", json!({}));
    }

    /// The holder's last tab closes and the grace period passes.
    pub(super) fn expire_grace(&self, holder: &BrowserId) {
        let now = SystemTime::now();
        self.ctx.authoring().connection_closed(holder, now);
        let later = now + GRACE + Duration::from_secs(1);
        self.ctx.authoring().tick(later);
    }
}

fn fixture_root(tmp: &std::path::Path, hosted: bool) -> PathBuf {
    let root = tmp.join("project");
    std::fs::create_dir_all(root.join("doc/product")).unwrap();
    std::fs::write(root.join("doc/product/index.md"), "# Demo\n").unwrap();
    if hosted {
        std::fs::create_dir_all(root.join("doc/product/alpha")).unwrap();
        std::fs::write(root.join("doc/product/alpha/index.md"), "# Alpha\n").unwrap();
    }
    std::fs::create_dir_all(tmp.join("transcripts")).unwrap();
    root
}

fn attach_hosted(ctx: &PlanContext) {
    let mut config = HostedConfig::for_tests(ctx.root().to_path_buf());
    config.superowners.push("ada".into());
    let gate = IdentityGate::new(&config, None);
    let records = Records::open(&ctx.runtime().dir, &schema::all_parts()).unwrap();
    assert!(ctx
        .hosted
        .set(Hosted {
            config: Arc::new(config),
            records: Arc::new(records),
            gate,
            leases: Default::default(),
        })
        .is_ok());
}

pub(super) fn hosted_kickoff(person: &str) -> (Fixture, Tab, LaunchSpec) {
    let f = Fixture::with_mode(false, true);
    let tab = f.connect_as(
        &browser(),
        Some(Person {
            id: PersonId(person.into()),
            display_name: person.into(),
            email: None,
            avatar: None,
            groups: Vec::new(),
        }),
    );
    let cmd = ChatCommand::Start {
        client_id: Some("c1".into()),
        offer: Some("kickoff".into()),
        feature: None,
        plan: None,
        text: None,
        attachments: Vec::new(),
    };
    assert_eq!(f.command(&tab, cmd), ok_result());
    let s = f.launched(&f.bridge.sole_session_id().unwrap());
    (f, tab, s)
}

pub(super) fn named_tab(f: &Fixture, name: &str) -> Tab {
    let person =
        crate::plan_server::hosted::identity::open::nickname_person(&PersonId(name.into()), name)
            .unwrap();
    f.connect_as(&browser(), Some(person))
}

fn check_chat(f: &Fixture, tab: &Tab, cmd: ChatCommand) -> Result<(), String> {
    use crate::plan_server::hosted::access::check_command;
    use crate::plan_server::wire::message::ClientMessage;
    check_command(&f.ctx, &tab.conn, &ClientMessage::Chat(cmd))
}

#[test]
fn test_running_commands_require_access_before_session_publication() {
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::with_mode(false, true);
    let ada = named_tab(&f, "ada");
    let bo = named_tab(&f, "bo");
    let end = |session: Option<&str>| ChatCommand::End {
        session: session.map(str::to_owned),
        chat: None,
        client_id: None,
    };
    assert!(check_chat(&f, &bo, end(None)).is_err());
    let launch = f.start(&ada);
    let state = f.ctx.services().chat_state();
    assert!(check_chat(&f, &ada, end(Some(&launch.id))).is_ok());
    assert!(check_chat(&f, &bo, end(Some(&launch.id))).is_err());
    super::lock(&state.session_access).remove(&launch.id);
    assert!(check_chat(&f, &ada, end(Some(&launch.id))).is_err());
}

fn small_kickoff(f: &Fixture, tab: &Tab) -> String {
    let ids = f.bridge.sessions();
    let mut cmd = start();
    if let ChatCommand::Start { offer, .. } = &mut cmd {
        *offer = Some("kickoff-small".into());
    }
    assert!(check_chat(f, tab, cmd.clone()).is_ok());
    assert_eq!(f.command(tab, cmd), ok_result());
    f.bridge
        .sessions()
        .into_iter()
        .find(|(id, ..)| !ids.iter().any(|(before, ..)| before == id))
        .unwrap()
        .0
}

#[test]
fn test_withdraw_selects_callers_kickoff_with_two_running() {
    use crate::plan_session::bridge::SendOutcome;
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::with_mode(false, true);
    let bo = named_tab(&f, "bo");
    let cy = named_tab(&f, "cy");
    let first = small_kickoff(&f, &bo);
    let second = small_kickoff(&f, &cy);
    for (tab, other, id) in [(&bo, &cy, first), (&cy, &bo, second)] {
        let outcome = f.bridge.send(&id, "queued".into(), Vec::new()).unwrap();
        let SendOutcome::Queued { queue_id } = outcome;
        let cmd = ChatCommand::Withdraw {
            session: Some(id.clone()),
            chat: None,
            queue_id,
            client_id: Some("c1".into()),
        };
        assert!(check_chat(&f, other, cmd.clone()).is_err());
        assert!(check_chat(&f, tab, cmd.clone()).is_ok());
        assert_eq!(f.command(tab, cmd), ok_result());
        assert!(f.bridge.chat_snapshot_of(&id).unwrap().queue.is_empty());
    }
}

#[test]
fn test_catalogue_replays_both_hosted_kickoffs() {
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::with_mode(false, true);
    let tab = named_tab(&f, "bo");
    let ids = [small_kickoff(&f, &tab), small_kickoff(&f, &tab)];
    // The fake host writes no settings. Each catalogue reports its failed build.
    wait_until("both catalogue frames", || {
        ids.iter().all(|id| {
            tab.frames().iter().any(|frame| {
                frame["type"] == "commands"
                    && frame["session"] == *id
                    && frame["state"] == "unavailable"
            })
        })
    });
    let replay = named_tab(&f, "bo").opened;
    for id in ids {
        assert_eq!(
            replay
                .iter()
                .filter(|frame| frame["type"] == "commands"
                    && frame["session"] == id
                    && frame["state"] == "unavailable")
                .count(),
            1
        );
    }
}

#[test]
fn test_disk_attributes_write_tool_in_solo_and_rooms() {
    use crate::plan_server::live::{
        author::Author,
        disk::{subscribe_chat, TurnFiles},
    };
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    for hosted in [false, true] {
        let f = Fixture::with_mode(false, hosted);
        let turns = Arc::new(TurnFiles::default());
        subscribe_chat(&f.ctx, turns.clone());
        let tab = named_tab(&f, "ada");
        let s = f.start(&tab);
        f.spool(&s, "SessionStart", json!({"source": "startup"}));
        wait_until("the opening", || !f.host.delivered_to(&s.socket).is_empty());
        f.spool(&s, "UserPromptSubmit", json!({"prompt": "opening"}));
        f.wait_state(&s, SessionState::Working);
        let snapshot = f.bridge.chat_snapshot_of(&s.id).unwrap();
        let key = format!("{}/{}", s.id, snapshot.turns.last().unwrap().id);
        turns.begin(&key, &s.id, None);
        let record = json!({
            "type": "assistant", "uuid": "write-record", "sessionId": s.id,
            "timestamp": chrono::Utc::now().to_rfc3339(),
            "message": {"id": "message", "role": "assistant", "content": [
                {"type": "tool_use", "id": "write", "name": "Write",
                 "input": {"file_path": f.ctx.root().join("doc/product/index.md")}}
            ], "stop_reason": "tool_use", "usage": {"input_tokens": 1, "output_tokens": 1}}
        });
        let path = f.bridge.transcripts(&s.id).unwrap().main.unwrap();
        std::fs::write(path, format!("{record}\n")).unwrap();
        let expected = Author::Claude {
            chat: s.id,
            turn: key,
            asker: None,
        };
        wait_until("Claude's Write attribution", || {
            turns.author_for(std::path::Path::new("product/index.md")) == expected
        });
    }
}

#[test]
fn test_confirm_small_plan_requires_creation_level() {
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::with_mode(false, true);
    let bo = named_tab(&f, "bo");
    let mut small = start();
    if let ChatCommand::Start { offer, .. } = &mut small {
        *offer = Some("kickoff-small".into());
    }
    assert!(check_chat(&f, &bo, small.clone()).is_ok());
    assert_eq!(f.command(&bo, small), ok_result());
    let confirm = ChatCommand::ConfirmKickoff {
        session: f.bridge.sole_session_id().unwrap(),
        client_id: None,
        size: KickoffSize::Plan,
        name: "fresh".into(),
    };
    assert!(check_chat(&f, &bo, confirm).is_err());
}

#[test]
fn test_unwritten_plan_stays_private_until_discovery() {
    use crate::plan_server::hosted::access::{scope_of, FrameScope};
    use crate::plan_server::wire::{chat::ChatFrame, message::PlanMessage};

    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::with_mode(false, true);
    let ada = named_tab(&f, "ada");
    let bo = named_tab(&f, "bo");
    let launch = f.start(&ada);
    f.bridge
        .set_owner(&launch.id, None, Some("fresh".into()))
        .unwrap();
    // `set_owner` returns before delivery while the bridge driver is flushing; the owner reaches
    // the session's access when that flush hands the Session delta to the chat listener.
    wait_until("the plan owner to publish", || {
        super::session_access(&f.ctx, &launch.id)
            .is_some_and(|access| access.plan.as_deref() == Some("fresh"))
    });
    let frame = PlanMessage::Chat(Box::new(ChatFrame::SessionSnapshot {
        session_id: launch.id.clone(),
        snapshot: Box::new(f.bridge.sole_snapshot(false)),
    }));
    let interrupt = || ChatCommand::Interrupt {
        session: Some(launch.id.clone()),
        chat: None,
        client_id: None,
    };
    assert_eq!(
        scope_of(&f.ctx, &frame),
        FrameScope::Person(PersonId("ada".into()))
    );
    assert!(check_chat(&f, &ada, interrupt()).is_ok());
    assert!(check_chat(&f, &bo, interrupt()).is_err());

    let path = PathBuf::from("doc/plans/PLAN-fresh.md");
    std::fs::create_dir_all(f.ctx.root().join("doc/plans")).unwrap();
    std::fs::write(f.ctx.root().join(&path), "# Plan\n").unwrap();
    *f.ctx.project_mut() = crate::planning::project::Project::load(f.ctx.root()).unwrap();
    assert_eq!(scope_of(&f.ctx, &frame), FrameScope::Doc(path));
    assert!(check_chat(&f, &bo, interrupt()).is_ok());
}

#[test]
fn test_hosted_recovery_keeps_input_without_a_holder() {
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::with_mode(false, true);
    let state = f.ctx.services().chat_state();
    let reused = browser();
    super::lock(&state.returned)
        .entries
        .push(super::returned::Entry {
            holder: Some(super::returned::tag(&reused)),
            texts: vec!["another account's input".into()],
            claim: None,
        });
    super::returned::on_returned(&f.ctx, state, vec!["private".into()]);
    let person =
        crate::plan_server::hosted::identity::open::nickname_person(&PersonId("bo".into()), "Bo")
            .unwrap();
    let bo = f.connect_as(&reused, Some(person));
    assert!(!bo
        .opened
        .iter()
        .any(|frame| frame["frame"] == "queue_returned"));
    assert_eq!(super::lock(&state.returned).entries.len(), 2);
    assert_eq!(super::returned::load(&f.ctx).entries.len(), 2);
}

pub(super) fn confirm_feature(f: &Fixture, tab: &Tab, name: &str) -> Value {
    f.command(
        tab,
        ChatCommand::ConfirmKickoff {
            session: f.bridge.sole_session_id().unwrap(),
            client_id: Some("c1".into()),
            size: KickoffSize::Feature,
            name: name.into(),
        },
    )
}

#[test]
fn test_confirm_refuses_person_without_level() {
    let (f, tab, _) = hosted_kickoff("bo");
    let result = confirm_feature(&f, &tab, "fresh");
    assert_eq!(
        result["error"],
        "You cannot create features on this planner."
    );
    assert_eq!(creation::pending_of(&f.ctx, "fresh"), None);
}

#[test]
fn test_confirm_refuses_existing_or_reserved_feature_name() {
    let (f, tab, _) = hosted_kickoff("ada");
    let other = PersonId("bo".into());
    creation::record_pending(&f.ctx, &other, "fresh", "other-kickoff").unwrap();
    for name in ["alpha", "fresh"] {
        assert_eq!(
            confirm_feature(&f, &tab, name)["error"],
            "Pick another name."
        );
    }
    assert_eq!(creation::pending_of(&f.ctx, "fresh"), Some(other));
    assert_eq!(creation::pending_of(&f.ctx, "alpha"), None);
}

#[test]
fn test_confirm_reserves_before_bridge_accepts_message() {
    let (f, tab, s) = hosted_kickoff("ada");
    let ctx = Arc::downgrade(&f.ctx);
    let (seen, received) = mpsc::channel();
    f.bridge.on_chat_delta(Box::new(move |delta| {
        if let ChatDelta::Queue { queue } = delta {
            if queue
                .iter()
                .any(|message| message.first_line.contains("confirmed the feature"))
            {
                let person = ctx
                    .upgrade()
                    .and_then(|ctx| creation::pending_of(&ctx, "fresh"));
                let _ = seen.send(person);
            }
        }
    }));
    assert_eq!(confirm_feature(&f, &tab, "fresh"), ok_result());
    assert_eq!(
        received.recv_timeout(Duration::from_secs(5)).unwrap(),
        Some(PersonId("ada".into())),
    );
    creation::drop_kickoff(&f.ctx, &s.id).unwrap();
    assert_eq!(creation::pending_of(&f.ctx, "fresh"), None);
}

#[test]
fn test_confirm_rolls_back_after_bridge_send_fails() {
    let (f, tab, s) = hosted_kickoff("ada");
    let path = s.dir.path().join("pending.json");
    std::fs::create_dir(&path).unwrap();
    let result = confirm_feature(&f, &tab, "fresh");
    assert!(
        result["error"]
            .as_str()
            .unwrap()
            .contains("message could not be saved"),
        "{result}"
    );
    assert_eq!(creation::pending_of(&f.ctx, "fresh"), None);
    let SessionScope::Kickoff(kickoff) = scope::load(&s.dir, &DocsRoot::default()).unwrap() else {
        panic!("missing kickoff scope");
    };
    assert_eq!(kickoff.grant, None);
}

#[test]
fn test_discard_releases_confirmed_kickoff_without_document() {
    let (f, tab, s) = hosted_kickoff("ada");
    assert_eq!(confirm_feature(&f, &tab, "fresh"), ok_result());
    f.bridge
        .end(&s.id, EndMode::Teardown, EndCause::Caller)
        .unwrap();
    wait_until("the kickoff to end", || !f.ended(&s.id).is_empty());
    assert_eq!(
        creation::pending_of(&f.ctx, "fresh"),
        Some(PersonId("ada".into()))
    );
    let discard = ChatCommand::DiscardKickoff {
        client_id: Some("c1".into()),
        session: s.id,
        delete_files: false,
    };
    assert_eq!(f.command(&tab, discard), ok_result());
    assert_eq!(creation::pending_of(&f.ctx, "fresh"), None);
}

#[test]
fn test_continue_reserves_again_after_set_aside() {
    let (f, tab, s) = hosted_kickoff("ada");
    assert_eq!(confirm_feature(&f, &tab, "fresh"), ok_result());
    let set_aside = ChatCommand::SetAsideKickoff {
        client_id: Some("c1".into()),
        session: s.id.clone(),
        now: true,
    };
    assert_eq!(f.command(&tab, set_aside), ok_result());
    wait_until("the kickoff to end", || !f.ended(&s.id).is_empty());
    assert_eq!(creation::pending_of(&f.ctx, "fresh"), None);

    let resume = ChatCommand::ContinueKickoff {
        client_id: Some("c1".into()),
        session: s.id.clone(),
    };
    assert_eq!(f.command(&tab, resume), ok_result());
    let id = f.bridge.sole_session_id().unwrap();
    assert_ne!(id, s.id);
    let resumed = f.launched(&id);
    let SessionScope::Kickoff(kickoff) = scope::load(&resumed.dir, &DocsRoot::default()).unwrap()
    else {
        panic!("missing kickoff scope");
    };
    assert_eq!(kickoff.grant.unwrap().name, "fresh");
    creation::drop_kickoff(&f.ctx, &s.id).unwrap();
    assert_eq!(
        creation::pending_of(&f.ctx, "fresh"),
        Some(PersonId("ada".into()))
    );
    creation::drop_kickoff(&f.ctx, &id).unwrap();
    assert_eq!(creation::pending_of(&f.ctx, "fresh"), None);
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.bridge.abort();
        let _ = std::fs::remove_dir_all(&self.ctx.runtime().dir);
    }
}

pub(super) fn browser() -> BrowserId {
    BrowserId::mint().unwrap()
}

pub(super) fn start() -> ChatCommand {
    ChatCommand::Start {
        client_id: Some("c1".into()),
        offer: None,
        feature: None,
        plan: None,
        text: Some("Plan the next step.".into()),
        attachments: Vec::new(),
    }
}

pub(super) fn ok_result() -> Value {
    json!({"type": "chat", "frame": "result", "client_id": "c1", "ok": true, "error": null})
}

pub(super) fn wait_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(value) = f() {
            return value;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        thread::sleep(Duration::from_millis(10));
    }
}

pub(super) fn wait_until(what: &str, mut f: impl FnMut() -> bool) {
    wait_for(what, || f().then_some(()));
}

/// The queue entries of every `frame` chat frame that carries a queue.
fn queues(frames: &[Value], frame: &str) -> Vec<Value> {
    let entries = frames.iter().filter(|f| f["frame"] == frame);
    entries
        .filter_map(|f| match frame {
            "session" if f["delta"]["op"] == "queue" => f["delta"]["queue"].as_array(),
            "session_snapshot" => f["snapshot"]["queue"].as_array(),
            _ => None,
        })
        .flatten()
        .cloned()
        .collect()
}

/// A message to the session `id`.
fn send_to(id: &str, text: &str) -> ChatCommand {
    ChatCommand::Send {
        session: id.into(),
        client_id: Some("c1".into()),
        text: text.into(),
        attachments: Vec::new(),
    }
}

#[test]
fn a_second_install_keeps_the_first_bridge_and_shutdown_hook() {
    let f = Fixture::new(false);
    let first = f.ctx.services().bridge().unwrap();

    assert!(!install_with(
        &f.ctx,
        Arc::new(FakeHost::default()),
        Arc::new(FixedGuidance),
        |_| {},
    ));

    let installed = f.ctx.services().bridge().unwrap();
    assert!(Arc::ptr_eq(&installed, &first));

    let (tx, rx) = mpsc::channel();
    let drains = f.ctx.shutdown().begin(move |message| {
        if let Some(hooks) = message.strip_prefix("waiting on: ") {
            let chat_hooks = hooks.split(", ").filter(|name| *name == "chat sessions");
            tx.send(chat_hooks.count()).unwrap();
        }
    });
    drains.join().unwrap();
    assert_eq!(rx.try_recv().unwrap(), 1);
}

#[test]
#[serial_test::serial]
fn a_read_only_browser_gets_no_queue_text() {
    let f = Fixture::new(false);
    let (holder, other) = (browser(), browser());
    let tab = f.connect(&holder);
    let watcher = f.connect(&other);
    let s = f.start(&tab);
    assert_eq!(
        f.command(&tab, send_to(&s.id, "first")),
        ok_result(),
        "not queued"
    );
    wait_until("the queue delta", || {
        !queues(&watcher.frames(), "session").is_empty()
    });
    let (late, second) = (f.connect(&other), f.connect(&holder));
    let connected = queues(&late.opened, "session_snapshot");
    for hidden in [queues(&watcher.frames(), "session"), connected] {
        assert!(!hidden.is_empty());
        assert!(hidden.iter().all(|e| e["text"].is_null()), "{hidden:?}");
        assert!(hidden.iter().any(|e| e["first_line"] == "first"));
    }
    assert_eq!(
        queues(&second.opened, "session_snapshot")[0]["text"],
        "first"
    );
    let shown = || {
        queues(&tab.frames(), "session")
            .iter()
            .any(|e| e["text"] == "first")
    };
    wait_until("the holder's queue delta", shown);
}

#[test]
fn grace_expiry_ends_the_chat_with_a_final_write_and_frees_whoever_holds_authoring() {
    let f = Fixture::new(false);
    let (first, second) = (browser(), browser());
    let s = f.idle_chat(&f.connect(&first));
    f.expire_grace(&first);
    f.wait_state(&s, SessionState::Ending);
    let taken = f.ctx.require_authoring(&second, Take::TakeIfFree);
    assert_eq!(taken, Ok(()), "the second browser cannot take authoring");
    f.finish_final_write(&s);
    wait_until("the end", || f.ended(&s.id) == [EndOutcome::Closed]);
    wait_until("the last chat's end to free authoring", || {
        f.ctx.authoring().holder().is_none()
    });
}

/// Start a pressure run's session, as the run does.
fn start_pressure(f: &Fixture) -> LaunchSpec {
    let ctx = Arc::clone(&f.ctx);
    let guidance =
        Box::new(move |dir: &SessionDir| FixedGuidance.authoring(&ctx, dir, None, None, None));
    let request = StartRequest {
        kind: SessionKind::Pressure {
            plan: "doc/plans/PLAN-x.md".into(),
        },
        guidance,
        opening_origin: None,
        offer: None,
        feature: None,
        plan: None,
        extra_env: Vec::new(),
    };
    f.launched(&f.bridge.start_session(request).unwrap())
}

#[test]
#[serial_test::serial]
fn grace_expiry_ends_only_authoring_sessions() {
    let f = Fixture::new(false);
    let holder = browser();
    let chat = f.idle_chat(&f.connect(&holder));
    let pressure = start_pressure(&f);
    f.expire_grace(&holder);
    f.wait_state(&chat, SessionState::Ending);
    f.finish_final_write(&chat);
    wait_until("the chat's end", || {
        f.ended(&chat.id) == [EndOutcome::Closed]
    });
    let causes: Vec<_> = (f.events.lock().unwrap().iter())
        .filter_map(|event| match event {
            BridgeEvent::Ended { cause, .. } => Some(*cause),
            _ => None,
        })
        .collect();
    assert_eq!(causes, [Some(EndCause::GraceExpired)]);
    assert!(f.ended(&pressure.id).is_empty(), "grace ended the run");
    assert_eq!(f.state(&pressure), Some(SessionState::Starting));
}

#[test]
#[serial_test::serial]
fn a_pressure_sessions_end_releases_authoring_only_without_its_runs_lease() {
    let f = Fixture::new(false);
    let holder = browser();
    f.connect(&holder);
    for leased in [true, false] {
        f.ctx.require_authoring(&holder, Take::TakeIfFree).unwrap();
        let lease = leased.then(|| f.ctx.services().leases().hold());
        let s = start_pressure(&f);
        let ended = f.bridge.end(&s.id, EndMode::Teardown, EndCause::Caller);
        assert!(ended.is_ok(), "{ended:?}");
        wait_until("the end", || !f.ended(&s.id).is_empty());
        if leased {
            thread::sleep(Duration::from_millis(200));
            assert!(
                f.ctx.authoring().is_holder(&holder),
                "released under a lease"
            );
        } else {
            wait_until("the release", || f.ctx.authoring().holder().is_none());
        }
        drop(lease);
    }
}

#[test]
fn the_shutdown_drain_ends_the_chat_with_a_final_write() {
    let f = Fixture::new(false);
    let s = f.idle_chat(&f.connect(&browser()));
    let drains = f.ctx.shutdown().begin(|_: &str| {});
    f.finish_final_write(&s);
    drains.join().unwrap();
    assert_eq!(f.ended(&s.id), [EndOutcome::Closed]);
}

#[test]
fn a_failed_chat_releases_authoring_unless_a_lease_holds_it() {
    let f = Fixture::new(false);
    let holder = browser();
    let tab = f.connect(&holder);
    f.host.fail_spawn.store(true, Ordering::SeqCst);
    // Every end is a failed launch.
    let fail = |count: usize| {
        assert_eq!(f.command(&tab, start()), ok_result());
        wait_until("the failure", || {
            let events = f.events.lock().unwrap();
            let ended = |e: &&BridgeEvent| matches!(e, BridgeEvent::Ended { .. });
            events.iter().filter(ended).count() == count
        });
    };
    // The release runs on the chat publisher's thread, after the fixture heard `Ended`.
    fail(1);
    wait_until("authoring to be freed", || {
        f.ctx.authoring().holder().is_none()
    });
    let leases = f.ctx.services().leases();
    let lease = leases.hold();
    fail(2);
    thread::sleep(Duration::from_millis(200));
    let held = f.ctx.authoring().is_holder(&holder);
    assert!(held, "released under a lease");
    drop(lease);
}

fn start_test_room(f: &Fixture, tab: &Tab) -> String {
    super::dispatch(
        &f.ctx,
        &tab.conn,
        ChatCommand::Post {
            chat: None,
            feature: "alpha".into(),
            plan: None,
            offer: None,
            client_id: "post".into(),
            text: "@claude Hello".into(),
            attachments: Vec::new(),
            threads: Vec::new(),
            mentions: Vec::new(),
            viewed: None,
        },
    );
    wait_for("the room session", || {
        f.bridge
            .sessions()
            .into_iter()
            .map(|(id, _, _)| id)
            .find(|id| crate::plan_server::collab::rooms::room_for_session(&f.ctx, id).is_some())
    })
}

#[test]
#[serial_test::serial]
fn test_session_frame_keeps_kickoff_scope_after_room_publishes() {
    use crate::plan_server::{hosted::access::FrameScope, wire::chat::ChatFrame};

    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let (f, _, kickoff) = hosted_kickoff("bo");
    let ada = named_tab(&f, "ada");
    let room = start_test_room(&f, &ada);
    wait_until("the room to publish after the kickoff", || {
        super::session_access(&f.ctx, &room).is_some_and(|access| access.feature.is_some())
    });

    let frame = ChatFrame::Session {
        session_id: kickoff.id,
        delta: ChatDelta::Queue { queue: Vec::new() },
    };
    assert_eq!(
        super::scope::chat_scope(&f.ctx, &frame),
        FrameScope::Person(PersonId("bo".into()))
    );
}

#[test]
#[serial_test::serial]
fn test_kickoff_delta_flushes_while_records_write_is_held() {
    use crate::plan_server::hosted::access::FrameFilter;

    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let (f, tab, kickoff) = hosted_kickoff("ada");
    creation::record_pending(&f.ctx, &PersonId("ada".into()), "fresh", &kickoff.id).unwrap();
    FrameFilter::install_if_hosted(&f.ctx);
    let (flushed, observed) = mpsc::channel();
    f.bridge.subscribe_chat_sessions(Box::new(move |_, delta| {
        if matches!(delta, ChatDelta::Session { session } if session.feature.as_deref() == Some("fresh")) {
            let _ = flushed.send(());
        }
    }));
    let store = Records::of(&f.ctx).unwrap();
    let (start, ready) = mpsc::channel();
    let bridge = f.bridge.0.clone();
    thread::scope(|scope| {
        scope.spawn(move || {
            ready.recv().unwrap();
            bridge
                .set_owner(&kickoff.id, Some("fresh".into()), None)
                .unwrap();
        });
        store.write(|_| -> anyhow::Result<()> {
            start.send(())?;
            observed.recv_timeout(Duration::from_secs(3))?;
            Ok(())
        })
    })
    .expect("the next bridge listener must hear the feature delta while records are locked");
    wait_until("the starter to receive the queued delta", || {
        tab.frames().iter().any(|frame| {
            frame["frame"] == "session" && frame["delta"]["session"]["feature"] == "fresh"
        })
    });
}

mod returned_queue {
    use super::{browser, json, named_tab, Fixture};
    use crate::plan_server::chat::lock;
    use crate::plan_server::chat::returned::{load, on_returned, RETURNED_FILE};
    use crate::plan_session::bridge::take_unsaved;

    const LIMIT: usize = 8 * 1024 * 1024;

    #[test]
    fn holderless_input_survives_another_person_opening_a_hosted_tab() {
        let f = Fixture::with_mode(false, true);
        let _first = named_tab(&f, "ada");
        let state = f.ctx.services().chat_state();
        on_returned(&f.ctx, state, vec!["private".into()]);
        let other = named_tab(&f, "bo");
        assert!(!other
            .opened
            .iter()
            .any(|frame| frame["frame"] == "queue_returned"));
        let saved = load(&f.ctx).entries;
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].holder, None);
        assert_eq!(saved[0].texts, ["private"]);
    }

    #[test]
    fn holderless_input_goes_to_the_first_solo_tab() {
        let f = Fixture::new(false);
        let state = f.ctx.services().chat_state();
        on_returned(&f.ctx, state, vec!["draft".into()]);
        let tab = f.connect(&browser());
        assert!(tab.opened.iter().any(|frame| {
            frame["frame"] == "queue_returned" && frame["texts"] == json!(["draft"])
        }));
        assert!(!f.ctx.runtime().dir.join(RETURNED_FILE).exists());
    }

    #[test]
    fn unreadable_queues_survive_the_next_return() {
        let f = Fixture::with_mode(false, true);
        let state = f.ctx.services().chat_state();
        let path = f.ctx.runtime().dir.join(RETURNED_FILE);
        let mut oversized = br#"{"entries":[]}"#.to_vec();
        oversized.resize(LIMIT + 1, b' ');
        for original in [oversized, b"invalid JSON".to_vec()] {
            std::fs::write(&path, &original).unwrap();
            *lock(&state.returned) = load(&f.ctx);
            on_returned(&f.ctx, state, vec!["incoming".into()]);
            assert!(take_unsaved());
            assert!(std::fs::read(&path).unwrap() == original);
        }
    }

    #[test]
    fn hosted_queue_drops_the_oldest_entries_by_encoded_size() {
        let f = Fixture::with_mode(false, true);
        let state = f.ctx.services().chat_state();
        let latest = "\n".repeat(LIMIT / 2 - 100);
        for text in [
            "a".repeat(256),
            "b".repeat(256),
            "middle".into(),
            latest.clone(),
        ] {
            on_returned(&f.ctx, state, vec![text]);
        }
        assert!(!take_unsaved());
        let saved = load(&f.ctx).entries;
        assert_eq!(saved.len(), 2);
        assert_eq!(saved[0].texts, ["middle"]);
        assert_eq!(saved[1].texts, [latest]);
        assert_eq!(lock(&state.returned).entries.len(), 2);
    }

    #[test]
    fn recovery_keeps_an_arrival_that_cannot_fit_on_its_own() {
        let f = Fixture::with_mode(false, true);
        let state = f.ctx.services().chat_state();
        on_returned(&f.ctx, state, vec!["saved".into()]);
        on_returned(&f.ctx, state, vec!["x".repeat(LIMIT)]);
        assert!(take_unsaved());
        let saved = load(&f.ctx).entries;
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].texts, ["saved"]);
    }
}

/// Every control kind naming `session` and no chat.
fn room_controls(session: Option<&str>) -> [ChatCommand; 3] {
    let session = || session.map(str::to_owned);
    [
        ChatCommand::Permission {
            session: session(),
            chat: None,
            client_id: Some("c1".into()),
            request_id: "card".into(),
            allow: true,
            note: None,
        },
        ChatCommand::Interrupt {
            session: session(),
            chat: None,
            client_id: Some("c1".into()),
        },
        ChatCommand::End {
            session: session(),
            chat: None,
            client_id: Some("c1".into()),
        },
    ]
}

#[test]
#[serial_test::serial]
fn test_chatless_controls_refuse_running_room() {
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    let f = Fixture::with_mode(false, true);
    let ada = named_tab(&f, "ada");
    let id = start_test_room(&f, &ada);
    for cmd in room_controls(None) {
        assert_eq!(
            check_chat(&f, &ada, cmd.clone()).unwrap_err(),
            "No feature here."
        );
        assert_eq!(f.command(&ada, cmd)["error"], "no chat is running");
    }
    for cmd in room_controls(Some(&id)) {
        assert_eq!(f.command(&ada, cmd)["error"], "Use the room's composer.");
    }
    assert!(f
        .bridge
        .sessions()
        .iter()
        .any(|(running, _, _)| running == &id));
}

#[test]
#[serial_test::serial]
fn a_started_sessions_terminal_line_takes_its_own_name_and_socket() {
    let config = tempfile::tempdir().unwrap();
    let _redirect = crate::user_config::redirect_user_config(config.path().join("config.toml"));
    for hosted in [false, true] {
        let f = Fixture::with_mode(false, hosted);
        let s = f.start(&named_tab(&f, "ada"));
        let view = f.bridge.chat_snapshot_of(&s.id).unwrap().session.unwrap();
        let described = Mutex::default();
        let event = BridgeEvent::Started {
            id: s.id.clone(),
            kind: SessionKind::Authoring,
        };
        super::lines::log_session(&f.bridge, f.ctx.runtime(), &event, &described);
        let described = described.into_inner().unwrap();
        assert_eq!(described.get(&s.id), Some(&(view.name, view.socket)));
    }
}
