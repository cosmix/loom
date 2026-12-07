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
        Self::install_in(project_with_alpha(), None, read_only, |_| {
            Arc::new(FixedGuidance)
        })
    }

    pub(super) fn install_config(
        tmp: TempDir,
        timeout: Option<Duration>,
        guidance: impl FnOnce(&PlanContext) -> Arc<dyn GuidanceProvider>,
    ) -> Self {
        Self::install_in(tmp, timeout, ReadOnly::from_problems(Vec::new()), guidance)
    }

    fn install_in(
        tmp: TempDir,
        timeout: Option<Duration>,
        read_only: ReadOnly,
        guidance: impl FnOnce(&PlanContext) -> Arc<dyn GuidanceProvider>,
    ) -> Self {
        let config = crate::user_config::redirect_user_config(tmp.path().join("config.toml"));
        let ctx = context_checked(tmp.path(), true, read_only);
        crate::plan_server::hosted::access::FrameFilter::install_if_hosted(&ctx);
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
            }
        ));
        let bridge = ctx.services().bridge().unwrap();
        let (done, ready) = mpsc::channel();
        bridge.on_recovered(Box::new(move |_| {
            let _ = done.send(());
        }));
        ready.recv_timeout(Duration::from_secs(5)).unwrap();
        let store = Records::of(&ctx).unwrap();
        Self {
            ctx,
            host,
            bridge,
            store,
            _tmp: tmp,
            _config: config,
        }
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
