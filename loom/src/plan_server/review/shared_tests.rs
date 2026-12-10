//! Restore and "What a turn changed" for files that two overlapping turns changed.

use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use serde_json::{json, Value};
use tempfile::TempDir;

use super::route_tests::{served, take_authoring, SECTION};
use crate::plan_server::chat::guidance::{FixedGuidance, GuidanceProvider};
use crate::plan_server::chat::install_with;
use crate::plan_server::context::{BindInfo, PlanContext};
use crate::plan_server::files::texts::{TextStore, TurnId, MAX_TURNS};
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::prereq::ReadOnly;
use crate::plan_server::request::{ApiRequest, QueryParams};
use crate::plan_server::tests::support::{bootstrap, get, json_body, post_json, project, skip};
use crate::plan_server::RunningServer;
use crate::plan_session::bridge::host::{LaunchSpec, SessionHost, Spawned};
use crate::plan_session::bridge::{Bridge, EndCause, EndMode, StartRequest};
use crate::plan_session::kind::SessionKind;
use crate::plan_session::model::SessionState;
use crate::plan_session::spool::append_event;
use crate::planning::project::Project;
use crate::planning::runtime::{create_runtime_dir, runtime_paths_under};
use crate::planning::watch::OwnWrites;
use crate::process::{IdentityStatus, ProcessIdentity};
use crate::web_server::http::parse_head;

const ALONE: &str = "doc/product/demo/section_02.md";
const REFUSAL: &str =
    "Another chat's turn ran while this file changed. Restore is not available for it.";

/// Turns `a` and `b` run together while `SECTION` changes once; turn `c` changes `ALONE` alone.
fn overlapped_turns(dir: &TempDir, server: &RunningServer) -> Result<()> {
    let store = server.ctx.services().text_store().context("text store")?;
    let turn = |session: &str| TurnId(format!("{session}/1"));
    let end = |session: &str| store.end_turn(&turn(session), dir.path(), &server.ctx.project());
    store.begin_turn(&turn("a"));
    store.begin_turn(&turn("b"));
    fs::write(dir.path().join(SECTION), "# Both\n")?;
    end("a");
    end("b");
    store.begin_turn(&turn("c"));
    fs::write(dir.path().join(ALONE), "# Alone after\n")?;
    end("c");
    Ok(())
}

#[test]
fn restore_is_refused_for_a_file_two_turns_overlapped() -> Result<()> {
    if skip("restore_is_refused_for_a_file_two_turns_overlapped") {
        return Ok(());
    }
    let (dir, server) = served(&[(SECTION, "# Before\n"), (ALONE, "# Alone before\n")])?;
    overlapped_turns(&dir, &server)?;
    let cookie = bootstrap(&server);
    take_authoring(&server, &cookie)?;
    let listed = |session: &str| -> Value {
        let path = format!("/api/turn-sections?session={session}&turn=1");
        json_body(&get(&server, &path, &cookie))["files"].clone()
    };
    for session in ["a", "b"] {
        let files = listed(session);
        assert_eq!(files[0]["path"], SECTION, "{files}");
        assert_eq!(files[0]["shared"], true, "{files}");
    }
    assert_eq!(listed("c")[0]["shared"], Value::Null);

    let restore = |session: &str, path: &str| -> Value {
        let body = json!({"session": session, "turn": "1", "paths": [path], "force": true});
        let response = post_json(&server, "/api/restore", &cookie, &body.to_string());
        json_body(&response)["files"][0].clone()
    };
    let refused = restore("a", SECTION);
    assert_eq!(refused["result"], "refused", "{refused}");
    assert_eq!(refused["reason"], REFUSAL);
    assert_eq!(fs::read_to_string(dir.path().join(SECTION))?, "# Both\n");
    assert_eq!(restore("c", ALONE)["result"], "restored");
    assert_eq!(
        fs::read_to_string(dir.path().join(ALONE))?,
        "# Alone before\n"
    );
    server.stop()?;
    Ok(())
}

/// A torn-down session's turn is ended after the turn that outlived it: both are marked.
#[test]
fn a_turn_ended_by_teardown_marks_the_surviving_turns_file_shared() -> Result<()> {
    if skip("a_turn_ended_by_teardown_marks_the_surviving_turns_file_shared") {
        return Ok(());
    }
    let (dir, server) = served(&[(SECTION, "# Before\n")])?;
    let store = server.ctx.services().text_store().context("text store")?;
    let turn = |session: &str| TurnId(format!("{session}/1"));
    let end = |session: &str| store.end_turn(&turn(session), dir.path(), &server.ctx.project());
    let rel = std::path::Path::new(SECTION);
    store.begin_turn(&turn("dead"));
    store.begin_turn(&turn("alive"));
    fs::write(dir.path().join(SECTION), "# Both\n")?;
    end("alive");
    assert!(!store.turn_shared(&turn("alive"), rel));
    end("dead");
    assert!(store.turn_shared(&turn("alive"), rel));
    server.stop()?;
    Ok(())
}

/// Turn `a` ends while `b` is open and then falls out of the kept turns before `b` ends: the
/// file both changed is still marked on `b`.
#[test]
fn a_turn_evicted_before_its_peer_ends_still_marks_the_peer_shared() -> Result<()> {
    let dir = project();
    fs::create_dir_all(dir.path().join("doc/product/demo"))?;
    fs::write(dir.path().join(SECTION), "# Before\n")?;
    let project = Project::load(dir.path())?;
    let store = TextStore::load(dir.path(), &project)?;
    let turn = |session: &str| TurnId(format!("{session}/1"));
    let end = |id: &TurnId| store.end_turn(id, dir.path(), &project);
    let rel = std::path::Path::new(SECTION);
    store.begin_turn(&turn("a"));
    store.begin_turn(&turn("b"));
    fs::write(dir.path().join(SECTION), "# Both\n")?;
    end(&turn("a"));
    for filler in 0..MAX_TURNS - 1 {
        let id = turn(&format!("filler-{filler}"));
        store.begin_turn(&id);
        end(&id);
    }
    assert!(!store.turn_ended(&turn("a")), "turn a is no longer kept");
    end(&turn("b"));
    assert!(store.turn_pin(&turn("b"), rel).is_some());
    assert!(store.turn_shared(&turn("b"), rel));
    Ok(())
}

/// Every process is alive; deliveries are recorded.
#[derive(Default)]
struct AliveHost(Mutex<Vec<String>>);

impl SessionHost for AliveHost {
    fn spawn(&self, _spec: &LaunchSpec) -> Result<Spawned> {
        let (pid, start_time) = (3_700_000, Some(7));
        let identity = ProcessIdentity { pid, start_time };
        Ok(Spawned { identity })
    }
    fn deliver(&self, _socket: &str, _target: &str, text: &str) -> Result<()> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(text.to_owned());
        Ok(())
    }
    fn interrupt(&self, _socket: &str, _target: &str) -> Result<()> {
        Ok(())
    }
    fn teardown(&self, _socket: &str) -> Result<()> {
        Ok(())
    }
    fn identity(&self, _identity: ProcessIdentity) -> IdentityStatus {
        IdentityStatus::VerifiedAlive
    }
}

/// A local context with the text store and the chat installed over [`AliveHost`]; no listener.
struct ChatFixture {
    tmp: TempDir,
    ctx: Arc<PlanContext>,
    bridge: Arc<Bridge>,
    host: Arc<AliveHost>,
}

impl ChatFixture {
    fn new() -> Result<ChatFixture> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path().join("project");
        fs::create_dir_all(root.join("doc/product/demo"))?;
        fs::write(root.join("doc/product/demo/index.md"), "# Demo\n")?;
        fs::write(root.join(SECTION), "# Before\n")?;
        let runtime = runtime_paths_under(&tmp.path().join("loom-home"), &root)?;
        create_runtime_dir(&runtime)?;
        let local = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 7272);
        let bind = BindInfo::new(local, &"ab".repeat(32));
        let ready = ReadOnly::from_problems(Vec::new());
        let ctx = PlanContext::new(root.clone(), ready, bind, OwnWrites::default())?;
        let ctx = Arc::new(ctx.with_runtime(runtime.clone()));
        crate::plan_server::files::install(&ctx);
        let host = Arc::new(AliveHost::default());
        let installed = install_with(&ctx, host.clone(), Arc::new(FixedGuidance), |config| {
            config.runtime = runtime;
            config.home = root.join("home");
            config.claude_bin = "/nonexistent/claude".into();
            config.tick = Duration::from_millis(20);
            config.final_write_bound = Duration::from_secs(5);
        });
        anyhow::ensure!(installed, "the chat was not installed");
        let bridge = ctx.services().bridge().context("bridge")?;
        let (tx, rx) = mpsc::channel();
        bridge.on_recovered(Box::new(move |_| tx.send(()).unwrap_or_default()));
        rx.recv_timeout(Duration::from_secs(5))?;
        Ok(ChatFixture {
            tmp,
            ctx,
            bridge,
            host,
        })
    }

    /// Start an Authoring session and run it into its opening turn (Working).
    fn working_chat(&self) -> Result<String> {
        let ctx = Arc::clone(&self.ctx);
        let request = StartRequest {
            kind: SessionKind::Authoring,
            guidance: Box::new(move |dir| FixedGuidance.authoring(&ctx, dir, None, None, None)),
            opening_origin: None,
            offer: None,
            feature: None,
            plan: None,
            extra_env: Vec::new(),
        };
        let id = self.bridge.start_session(request)?;
        self.spool(&id, "SessionStart", json!({"source": "startup"}))?;
        let delivered = || {
            !self
                .host
                .0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .is_empty()
        };
        until("the opening", delivered);
        self.spool(&id, "UserPromptSubmit", json!({"prompt": "opening"}))?;
        until("Working", || self.state(&id) == Some(SessionState::Working));
        Ok(id)
    }

    fn spool(&self, id: &str, event: &str, extra: Value) -> Result<()> {
        let transcript = self.tmp.path().join(format!("{id}.jsonl"));
        if !transcript.exists() {
            fs::write(&transcript, b"")?;
        }
        let mut payload = json!({"session_id": id, "transcript_path": transcript,
            "hook_event_name": event});
        for (key, value) in extra.as_object().context("extra is an object")? {
            payload[key] = value.clone();
        }
        append_event(&self.ctx.runtime().sessions.join(id), event, &payload)
    }

    fn state(&self, id: &str) -> Option<SessionState> {
        let mut sessions = self.bridge.sessions().into_iter();
        sessions
            .find(|(found, ..)| found == id)
            .map(|(.., state)| state)
    }

    /// `POST /api/restore` of `path` in turn `session/turn`, through the handler alone.
    fn restore(&self, path: &str) -> Result<Value> {
        let route = super::routes()
            .into_iter()
            .find(|route| route.path == "/api/restore");
        let route = route.context("the restore route")?;
        let raw = format!("POST {} HTTP/1.1\r\nHost: localhost\r\n\r\n", route.path);
        let head = parse_head(raw.as_bytes())?.context("a request head")?;
        let body = json!({"session": "session", "turn": "turn", "paths": [path], "force": false});
        let request = ApiRequest {
            person: None,
            sign_out_url: None,
            ctx: &self.ctx,
            head: &head,
            browser: &BrowserId::mint()?,
            public_id: &PublicId::mint(),
            query: QueryParams::parse(None).map_err(|_| anyhow::anyhow!("query"))?,
            body: body.to_string().into_bytes(),
        };
        Ok(serde_json::from_slice(&(route.handler)(&request).body)?)
    }
}

impl Drop for ChatFixture {
    fn drop(&mut self) {
        self.bridge.abort();
    }
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done() {
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Chat 1's turn and chat 2's turn overlap and both change `SECTION`; chat 1's turn ends, then
/// chat 2 is asked to end while its turn still works. Its state reads Ending, yet its turn is
/// open and the file is not marked shared yet: Restore must wait for the turn.
#[test]
fn restore_is_refused_while_an_ending_chat_still_runs_its_turn() -> Result<()> {
    let f = ChatFixture::new()?;
    let ending = f.working_chat()?;
    let store = f.ctx.services().text_store().context("text store")?;
    let key = TurnId("session/turn".to_owned());
    store.begin_turn(&key);
    fs::write(f.ctx.root().join(SECTION), "# After\n")?;
    store.end_turn(&key, f.ctx.root(), &f.ctx.project());
    f.bridge
        .end(&ending, EndMode::FinalWrite, EndCause::Holder)?;
    until("Ending", || f.state(&ending) == Some(SessionState::Ending));
    assert!(f.bridge.chat_turn_open());

    let refused = f.restore(SECTION)?;

    assert_eq!(refused["files"][0]["result"], "refused", "{refused}");
    assert_eq!(refused["files"][0]["reason"], "a turn is running");
    assert_eq!(fs::read_to_string(f.ctx.root().join(SECTION))?, "# After\n");
    Ok(())
}
