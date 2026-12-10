use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};
use tempfile::TempDir;

use super::super::{
    records,
    test_host::{until, Host},
};
use crate::plan_server::{
    chat::{
        self,
        guidance::{FixedGuidance, GuidanceProvider},
    },
    context::{BindInfo, PlanContext},
    context_hosted::Hosted,
    hosted::{
        config::HostedConfig,
        identity::{IdentityGate, Person, PersonId},
    },
    ids::{BrowserId, ConnCtx},
    prereq::ReadOnly,
    records::{schema, Records},
    tests::support::project,
    wire::{
        message::ClientMessage,
        server::{MissingPrereq, PrereqKind},
    },
    ws::dispatch::dispatch,
};
use crate::plan_session::{bridge::Bridge, spool::append_event};
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};

pub(super) fn context(root: &Path, hosted: bool) -> Arc<PlanContext> {
    context_checked(root, hosted, ReadOnly::from_problems(Vec::new()))
}

/// A context whose host prerequisites came out as `read_only`.
fn context_checked(root: &Path, hosted: bool, read_only: ReadOnly) -> Arc<PlanContext> {
    let runtime = runtime_paths_under(&root.join("runtime"), root).unwrap();
    create_runtime_dir(&runtime).unwrap();
    let mut config = HostedConfig::for_tests(root.to_owned());
    config.superowners = vec!["admin".to_owned()];
    let bind = if hosted {
        BindInfo::hosted(config.listen, &config)
    } else {
        BindInfo::new(config.listen, &"ab".repeat(32))
    };
    let ctx =
        PlanContext::unloaded(root.into(), runtime.clone(), bind, Default::default()).unwrap();
    ctx.load_project(read_only).unwrap();
    if hosted {
        let records = Records::open(&runtime.dir, &schema::all_parts()).unwrap();
        assert!(ctx
            .hosted
            .set(Hosted {
                gate: IdentityGate::new(&config, None),
                config: Arc::new(config),
                records: Arc::new(records),
                leases: Default::default()
            })
            .is_ok());
    }
    Arc::new(ctx)
}

pub(super) struct Fixture {
    pub ctx: Arc<PlanContext>,
    pub host: Arc<Host>,
    pub bridge: Arc<Bridge>,
    pub store: Arc<Records>,
    _config: crate::user_config::UserConfigRedirect,
    _tmp: TempDir,
}

/// What a solo browser that does not hold authoring is told.
pub(super) const HOLDS: &str = "Another browser holds authoring";

pub(super) fn project_with_alpha() -> TempDir {
    let tmp = project();
    let dir = tmp.path().join("doc/product/alpha");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("index.md"), "# Alpha\n").unwrap();
    tmp
}

impl Fixture {
    pub fn new() -> Self {
        Self::install(project_with_alpha())
    }

    /// [`Fixture::new`] with `turn_cap` Claude turns at once.
    pub fn capped(turn_cap: u32) -> Self {
        let none = ReadOnly::from_problems(Vec::new());
        let set = (true, none, Some(turn_cap));
        Self::install_in(project_with_alpha(), None, set, |_| Arc::new(FixedGuidance))
    }

    /// A solo planner, whose browsers have no person.
    pub fn solo() -> Self {
        Self::solo_in(project_with_alpha())
    }

    pub fn solo_in(tmp: TempDir) -> Self {
        let none = ReadOnly::from_problems(Vec::new());
        Self::install_in(tmp, None, (false, none, None), |_| Arc::new(FixedGuidance))
    }

    pub fn install(tmp: TempDir) -> Self {
        Self::install_config(tmp, None, |_| Arc::new(FixedGuidance))
    }

    pub fn with_timeout(timeout: Duration) -> Self {
        Self::install_config(project_with_alpha(), Some(timeout), |_| {
            Arc::new(FixedGuidance)
        })
    }

    /// A planner where Claude is unavailable: every host prerequisite check failed.
    pub fn without_claude() -> Self {
        let problems = vec![MissingPrereq {
            what: PrereqKind::Claude,
            message: "Claude is not installed".into(),
            fix: "install Claude".into(),
        }];
        let read_only = ReadOnly::from_problems(problems);
        Self::install_in(project_with_alpha(), None, (true, read_only, None), |_| {
            Arc::new(FixedGuidance)
        })
    }

    pub(super) fn install_config(
        tmp: TempDir,
        timeout: Option<Duration>,
        guidance: impl FnOnce(&PlanContext) -> Arc<dyn GuidanceProvider>,
    ) -> Self {
        let none = ReadOnly::from_problems(Vec::new());
        Self::install_in(tmp, timeout, (true, none, None), guidance)
    }

    fn install_in(
        tmp: TempDir,
        timeout: Option<Duration>,
        (hosted, read_only, turn_cap): (bool, ReadOnly, Option<u32>),
        guidance: impl FnOnce(&PlanContext) -> Arc<dyn GuidanceProvider>,
    ) -> Self {
        let config = crate::user_config::redirect_user_config(tmp.path().join("config.toml"));
        let ctx = context_checked(tmp.path(), hosted, read_only);
        crate::plan_server::hosted::access::FrameFilter::install_if_hosted(&ctx);
        if !hosted {
            ctx.open_solo_records().unwrap();
        }
        ctx.services().set_text_store(Default::default());
        let host = Arc::new(Host::default());
        assert!(chat::install_with(
            &ctx,
            host.clone(),
            guidance(&ctx),
            |c| {
                if let Some(timeout) = timeout {
                    c.delivery_timeout = timeout;
                }
                c.home = tmp.path().to_owned();
                c.claude_bin = "/nonexistent/claude".into();
                c.tick = Duration::from_millis(10);
                c.turn_cap = turn_cap.unwrap_or(c.turn_cap);
            }
        ));
        let bridge = ctx.services().bridge().unwrap();
        let (done, ready) = mpsc::channel();
        bridge.on_recovered(Box::new(move |_| {
            let _ = done.send(());
        }));
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        let store = ctx.chat_records().unwrap();
        Self {
            ctx,
            host,
            bridge,
            store,
            _tmp: tmp,
            _config: config,
        }
    }

    pub fn chats(&self) -> Vec<records::ChatRecord> {
        let read = self.store.read(|db| records::chats_of(db, "alpha"));
        read.unwrap()
    }

    pub fn chat(&self, id: &str) -> records::ChatRecord {
        let read = self.store.read(|db| records::chat(db, id));
        read.unwrap().unwrap()
    }

    pub fn messages(&self, id: &str) -> Vec<records::MessageRow> {
        self.store.read(|db| records::messages(db, id)).unwrap()
    }

    /// Waits until the chat has a session, and returns it.
    pub fn session_of(&self, id: &str) -> String {
        until(|| self.chat(id).session.is_some());
        self.chat(id).session.unwrap()
    }

    pub fn session_ids(&self) -> Vec<String> {
        self.bridge.sessions().into_iter().map(|s| s.0).collect()
    }

    /// Reports the session started and returns the first paste that holds `needle`.
    pub fn pasted(&self, session: &str, needle: &str) -> String {
        self.event(session, "SessionStart", json!({"source":"startup"}));
        self.paste_with(needle)
    }

    pub fn paste_with(&self, needle: &str) -> String {
        let found = || {
            let pastes = self.host.0.lock().unwrap();
            pastes.iter().find(|text| text.contains(needle)).cloned()
        };
        until(|| found().is_some());
        found().unwrap()
    }

    /// The tab's post starts a new chat whose first turn runs; returns the chat and its session.
    pub fn started_chat(&self, tab: &Tab, client: &str, text: &str) -> (String, String) {
        let id = tab.accepted(&self.ctx, super::post(None, client, text, false));
        let session = self.session_of(&id);
        let paste = self.pasted(&session, text);
        self.submit(&id, &session, &paste);
        (id, session)
    }

    /// Reports `paste` submitted and waits for the chat's turn.
    pub fn submit(&self, chat: &str, session: &str, paste: &str) {
        let before = self.turns(chat).len();
        self.event(session, "UserPromptSubmit", json!({"prompt":paste}));
        until(|| self.turns(chat).len() > before);
    }

    pub fn turns(&self, chat: &str) -> Vec<records::TurnRow> {
        self.store.read(|db| records::turns(db, chat)).unwrap()
    }

    pub fn stored_chats(&self) -> i64 {
        let count = "SELECT COUNT(*) FROM chats";
        let read = self.store.read(|db| db.query_row(count, [], |r| r.get(0)));
        read.unwrap()
    }

    pub fn role(&self, who: &str, role: &str) {
        self.store
            .write(|tx| {
                tx.execute(
                    "INSERT INTO role_grants VALUES ('alpha',?1,?2,'admin','now')
             ON CONFLICT(feature,person_id) DO UPDATE SET role=excluded.role",
                    [who, role],
                )
            })
            .unwrap();
    }

    pub fn event(&self, session: &str, kind: &str, mut payload: Value) {
        let transcript = self.ctx.root().join(format!("{session}.jsonl"));
        if !transcript.exists() {
            std::fs::write(&transcript, "").unwrap();
        }
        payload["session_id"] = json!(session);
        payload["transcript_path"] = json!(transcript);
        payload["hook_event_name"] = json!(kind);
        append_event(&self.ctx.runtime().sessions.join(session), kind, &payload).unwrap();
    }

    pub fn working(&self, tab: &Tab, chat: &str) -> String {
        tab.send(&self.ctx, super::post(Some(chat), chat, chat, true));
        let session = self
            .store
            .read(|db| records::chat(db, chat))
            .unwrap()
            .unwrap()
            .session
            .expect("addressed post started a room session");
        self.event(&session, "SessionStart", json!({"source":"startup"}));
        let needle = format!("\"text\":\"@claude {chat}\"");
        until(|| {
            self.host
                .0
                .lock()
                .unwrap()
                .iter()
                .any(|text| text.contains(&needle))
        });
        let paste = self
            .host
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|t| t.contains(&needle))
            .unwrap()
            .clone();
        self.event(&session, "UserPromptSubmit", json!({"prompt":paste}));
        until(|| {
            !self
                .store
                .read(|db| records::turns(db, chat))
                .unwrap()
                .is_empty()
        });
        session
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.bridge.abort();
        self.ctx.stop_workers().unwrap();
    }
}

pub(super) struct Tab {
    pub conn: ConnCtx,
    frames: mpsc::Receiver<Arc<String>>,
}

impl Tab {
    pub fn new(ctx: &PlanContext, who: &str) -> Self {
        let mut conn = ctx.conn_ctx(BrowserId::mint().unwrap());
        conn.person = Some(Arc::new(Person {
            id: PersonId(who.into()),
            display_name: who.into(),
            avatar: None,
            email: None,
            groups: Vec::new(),
        }));
        Self {
            frames: ctx.hub().register(&conn),
            conn,
        }
    }

    /// A solo browser tab: its person stays None.
    pub fn solo(ctx: &PlanContext) -> Self {
        let conn = ctx.conn_ctx(BrowserId::mint().unwrap());
        Self {
            frames: ctx.hub().register(&conn),
            conn,
        }
    }

    /// Sends a post, waits for its accepted frame and returns the chat that took it.
    pub fn accepted(&self, ctx: &Arc<PlanContext>, command: Value) -> String {
        let client = command["client_id"].clone();
        self.send(ctx, command);
        let frame = self.frame(|f| f["room"] == "accepted" && f["client_id"] == client);
        frame["chat"].as_str().unwrap().to_owned()
    }

    pub fn result(&self, client: &str) -> Value {
        self.frame(|f| f["frame"] == "result" && f["client_id"] == client)
    }

    /// Every frame queued for this tab now.
    pub fn queued(&self) -> Vec<Value> {
        let frames = std::iter::from_fn(|| self.frames.try_recv().ok());
        frames.map(|f| serde_json::from_str(&f).unwrap()).collect()
    }

    pub fn send(&self, ctx: &Arc<PlanContext>, command: Value) {
        let cmd = serde_json::from_value(command).unwrap();
        dispatch(ctx, &self.conn, ClientMessage::Chat(cmd));
    }

    pub fn frame(&self, predicate: impl Fn(&Value) -> bool) -> Value {
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let frame = self
                .frames
                .recv_timeout(end.saturating_duration_since(Instant::now()))
                .unwrap();
            let frame = serde_json::from_str(&frame).unwrap();
            if predicate(&frame) {
                return frame;
            }
        }
    }

    pub fn open(&self, ctx: &Arc<PlanContext>, room: &str) -> Value {
        self.send(ctx, json!({"command":"open","chat":room}));
        self.frame(|f| f["room"] == "snapshot" && f["chat"]["id"] == room)
    }

    pub fn refused(&self, ctx: &Arc<PlanContext>, cmd: Value) -> String {
        self.send(ctx, cmd.clone());
        let reply = self.frame(|f| f["frame"] == "result");
        assert_eq!(reply["ok"], false, "{cmd}: {reply}");
        reply["error"].as_str().unwrap().to_owned()
    }
}
