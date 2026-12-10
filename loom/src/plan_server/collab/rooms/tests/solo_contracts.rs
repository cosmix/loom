//! Contracts of rooms on a solo planner: every feature chat is a room, Claude reads every
//! message, the authoring holder writes, other browsers read, and chats outlive a pause, an
//! absent holder and a restart.

use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{mpsc, Arc},
    time::{Duration, Instant},
};
use tempfile::TempDir;

use super::super::local::LOCAL_AUTHOR;
use super::super::records::{
    chat, chats_of, insert_chat, insert_message, insert_prompt, insert_turn, messages,
    set_chat_session, set_chat_state, set_message_state, ChatRecord, ChatState, MessageRow,
    MessageState, NewChat, NewMessage, NewPrompt, NewTurn, TurnOutcome,
};
use super::super::restart::on_session_end;
use super::super::test_host::{seed, until, Host};
use super::harness::{context, project_with_alpha};
use super::post;
use crate::plan_server::{
    chat::{self, guidance::FixedGuidance},
    context::PlanContext,
    hosted::identity::PersonId,
    ids::{BrowserId, ConnCtx},
    records::{schema, Records},
    wire::{chat::ChatCommand, message::ClientMessage},
    ws::dispatch::dispatch,
};
use crate::plan_session::{
    bridge::{Bridge, EndCause, EndMode},
    model::SessionState,
    spool::append_event,
};

const AT: &str = "2026-12-05T10:00:00Z";
const LATER: &str = "2026-12-05T11:00:00Z";
const CHAT: &str = "chat-1";
const HOLDS: &str = "Another browser holds authoring";

struct Solo {
    ctx: Arc<PlanContext>,
    host: Arc<Host>,
    bridge: Arc<Bridge>,
    store: Arc<Records>,
    _config: crate::user_config::UserConfigRedirect,
}

impl Solo {
    /// The solo planner of the contract surface, built as the hosted harness builds its own.
    fn build(root: &Path) -> Self {
        let config = crate::user_config::redirect_user_config(root.join("config.toml"));
        let ctx = context(root, false);
        ctx.open_solo_records().unwrap();
        ctx.services().set_text_store(Default::default());
        let host = Arc::new(Host::default());
        let home = root.to_owned();
        assert!(chat::install_with(
            &ctx,
            host.clone(),
            Arc::new(FixedGuidance),
            |c| {
                c.home = home;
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
        let store = ctx.chat_records().unwrap();
        Self {
            ctx,
            host,
            bridge,
            store,
            _config: config,
        }
    }

    fn event(&self, session: &str, kind: &str, mut payload: Value) {
        let transcript = self.ctx.root().join(format!("{session}.jsonl"));
        if !transcript.exists() {
            std::fs::write(&transcript, "").unwrap();
        }
        payload["session_id"] = json!(session);
        payload["transcript_path"] = json!(transcript);
        payload["hook_event_name"] = json!(kind);
        append_event(&self.ctx.runtime().sessions.join(session), kind, &payload).unwrap();
    }

    fn chats(&self) -> Vec<ChatRecord> {
        self.store.read(|db| chats_of(db, "alpha")).unwrap()
    }

    fn chat(&self, id: &str) -> ChatRecord {
        self.store.read(|db| chat(db, id)).unwrap().unwrap()
    }

    fn messages(&self, id: &str) -> Vec<MessageRow> {
        self.store.read(|db| messages(db, id)).unwrap()
    }

    /// Waits until the chat has a session, and returns it.
    fn session_of(&self, id: &str) -> String {
        until(|| self.chat(id).session.is_some());
        self.chat(id).session.unwrap()
    }

    fn session_ids(&self) -> Vec<String> {
        self.bridge.sessions().into_iter().map(|s| s.0).collect()
    }

    fn snapshot_holds(&self, session: &str, text: &str) -> bool {
        let snapshot = self.bridge.chat_snapshot_of(session);
        let json = serde_json::to_string(&snapshot).unwrap();
        json.contains(&format!("\"{text}\""))
    }
}

impl Drop for Solo {
    fn drop(&mut self) {
        self.bridge.abort();
        self.ctx.stop_workers().unwrap();
    }
}

/// A solo browser tab: its person stays None.
struct Browser {
    conn: ConnCtx,
    frames: mpsc::Receiver<Arc<String>>,
}

impl Browser {
    fn new(ctx: &PlanContext) -> Self {
        let conn = ctx.conn_ctx(BrowserId::mint().unwrap());
        Self {
            frames: ctx.hub().register(&conn),
            conn,
        }
    }

    fn send(&self, ctx: &Arc<PlanContext>, command: Value) {
        let cmd = serde_json::from_value(command).unwrap();
        dispatch(ctx, &self.conn, ClientMessage::Chat(cmd));
    }

    fn frame(&self, predicate: impl Fn(&Value) -> bool) -> Value {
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

    /// Sends a post and waits for its accepted frame.
    fn accepted(&self, ctx: &Arc<PlanContext>, command: Value) {
        let client = command["client_id"].clone();
        self.send(ctx, command);
        self.frame(|f| f["room"] == "accepted" && f["client_id"] == client);
    }

    /// Sends a command and returns the error of its refusal.
    fn refused(&self, ctx: &Arc<PlanContext>, command: Value) -> String {
        self.send(ctx, command.clone());
        let reply = self.frame(|f| f["frame"] == "result");
        assert_eq!(reply["ok"], false, "{command}: {reply}");
        reply["error"].as_str().unwrap().to_owned()
    }

    fn result(&self, client: &str) -> Value {
        self.frame(|f| f["frame"] == "result" && f["client_id"] == client)
    }
}

fn local() -> PersonId {
    PersonId(LOCAL_AUTHOR.to_string())
}

fn fresh_records() -> (TempDir, Records) {
    let dir = tempfile::tempdir().expect("temp dir");
    let records = Records::open(dir.path(), &schema::all_parts()).expect("open records");
    (dir, records)
}

fn new_chat(id: &str, started_by: &str, start_client_id: &str) -> NewChat {
    NewChat {
        id: id.to_string(),
        feature: "alpha".to_string(),
        plan: None,
        name: "Planning".to_string(),
        offer: None,
        started_by: PersonId(started_by.to_string()),
        started_at: AT.to_string(),
        start_client_id: Some(start_client_id.to_string()),
    }
}

fn new_message(chat: &str, author: &str, client_id: &str, state: MessageState) -> NewMessage {
    NewMessage {
        chat: chat.to_string(),
        feature: "alpha".to_string(),
        author: PersonId(author.to_string()),
        client_id: client_id.to_string(),
        text: client_id.to_string(),
        attachments_json: "[]".to_string(),
        to_claude: true,
        mentions_json: "[]".to_string(),
        note: None,
        state,
        at: AT.to_string(),
    }
}

/// A working chat on session s1 with a Running turn started from a delivered message m1, an
/// open prompt of that turn, a Queued m2 and a WaitingForClaude m3.
fn seed_running_chat(records: &Records) {
    records
        .write(|tx| {
            insert_chat(tx, &new_chat(CHAT, "p1", "start-1"))?;
            set_chat_state(tx, CHAT, ChatState::Working)?;
            set_chat_session(tx, CHAT, Some("s1"))?;
            let states = [
                MessageState::Delivered,
                MessageState::Queued,
                MessageState::WaitingForClaude,
            ];
            let mut rows = Vec::new();
            for (index, state) in states.iter().enumerate() {
                let client = format!("c{}", index + 1);
                rows.push(insert_message(
                    tx,
                    &new_message(CHAT, "p1", &client, *state),
                )?);
            }
            insert_turn(tx, &running_turn(&rows[0].id))?;
            insert_prompt(tx, &open_prompt())?;
            anyhow::Ok(())
        })
        .expect("seed the running chat");
}

fn running_turn(message: &str) -> NewTurn {
    NewTurn {
        id: "turn-1".to_string(),
        chat: CHAT.to_string(),
        feature: "alpha".to_string(),
        asker: PersonId("p1".to_string()),
        message: message.to_string(),
        started_at: AT.to_string(),
        outcome: TurnOutcome::Running,
        items_json: "[]".to_string(),
        turn_key: None,
    }
}

fn open_prompt() -> NewPrompt {
    NewPrompt {
        id: "prompt-1".to_string(),
        chat: CHAT.to_string(),
        feature: "alpha".to_string(),
        turn: "turn-1".to_string(),
        asker: PersonId("p1".to_string()),
        tool: "Bash".to_string(),
        card_json: "{}".to_string(),
        opened_at: AT.to_string(),
    }
}

/// The rows tests/sessions.rs `interrupted_session` writes, with the local author for both.
fn interrupted_session(store: &Records) {
    let head = seed(store, "lost", &local()).unwrap();
    store
        .write(|tx| {
            set_chat_state(tx, "room", ChatState::Working)?;
            set_message_state(tx, "room", &head.id, MessageState::Delivered)?;
            insert_turn(
                tx,
                &NewTurn {
                    id: "turn".into(),
                    chat: head.chat.clone(),
                    feature: head.feature.clone(),
                    message: head.id.clone(),
                    asker: head.author.clone(),
                    started_at: head.at.clone(),
                    turn_key: Some("lost/turn".into()),
                    items_json: "[]".into(),
                    outcome: TurnOutcome::Running,
                },
            )?;
            tx.execute(
                "UPDATE chat_messages SET turn='turn' WHERE id=?1",
                [&head.id],
            )?;
            let mut queued = new_message("room", LOCAL_AUTHOR, "next", MessageState::Queued);
            queued.text = "keep me".into();
            insert_message(tx, &queued)
        })
        .unwrap();
}

/// Writes rows into the solo store of `root` before any planner is installed there.
fn before_install(root: &Path, write: impl FnOnce(&Records)) {
    let ctx = context(root, false);
    ctx.open_solo_records().unwrap();
    let store = ctx.chat_records().unwrap();
    write(&store);
}

#[test]
#[serial_test::serial]
fn a_plain_solo_message_starts_claude() {
    let tmp = project_with_alpha();
    let s = Solo::build(tmp.path());
    let a = Browser::new(&s.ctx);
    a.accepted(&s.ctx, post(None, "c1", "ask @dana about section 3", false));
    let chats = s.chats();
    assert_eq!(chats.len(), 1, "one chat of feature alpha");
    assert_eq!(chats[0].started_by, local());
    s.session_of(&chats[0].id);
    let rows = s.messages(&chats[0].id);
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].author, local());
    assert!(
        rows[0].to_claude,
        "every solo message is addressed to Claude"
    );
    assert_eq!(
        rows[0].mentions_json, "[]",
        "a solo message mentions nobody"
    );
}

#[test]
#[serial_test::serial]
fn a_second_chat_leaves_the_first_running() {
    let tmp = project_with_alpha();
    let s = Solo::build(tmp.path());
    let a = Browser::new(&s.ctx);
    a.accepted(&s.ctx, post(None, "c1", "first", false));
    a.accepted(&s.ctx, post(None, "c2", "second", false));
    let chats = s.chats();
    assert_eq!(chats.len(), 2, "two chats of feature alpha");
    let first = s.session_of(&chats[0].id);
    let second = s.session_of(&chats[1].id);
    assert_ne!(first, second, "each chat runs its own session");
    for room in s.chats() {
        assert_ne!(room.state, ChatState::Ended, "{} must stay open", room.id);
    }
    let live = s.session_ids();
    assert!(live.contains(&first) && live.contains(&second), "{live:?}");
}

#[test]
#[serial_test::serial]
fn a_read_only_browser_reads_and_cannot_write() {
    let tmp = project_with_alpha();
    let s = Solo::build(tmp.path());
    let a = Browser::new(&s.ctx);
    a.accepted(&s.ctx, post(None, "c1", "first", false));
    let id = s.chats()[0].id.clone();

    let b = Browser::new(&s.ctx);
    b.send(&s.ctx, json!({"command":"open","chat":id}));
    let snapshot = b.frame(|f| f["room"] == "snapshot" && f["chat"]["id"] == id);
    let texts = snapshot["messages"].as_array().unwrap();
    assert!(texts.iter().any(|m| m["text"] == "first"), "{snapshot}");

    let error = b.refused(&s.ctx, post(Some(&id), "b1", "me too", false));
    assert!(error.contains(HOLDS), "{error}");
    assert_eq!(s.messages(&id).len(), 1, "a refused post stores nothing");
    let error = b.refused(&s.ctx, json!({"command":"end","chat":id}));
    assert!(error.contains(HOLDS), "{error}");
    assert_ne!(s.chat(&id).state, ChatState::Ended);

    a.accepted(&s.ctx, post(Some(&id), "c2", "again", false));
    until(|| s.messages(&id).len() == 2);
}

#[test]
fn an_away_holder_or_a_pressure_run_leaves_chats_open() {
    let end = |cause: EndCause| {
        let (dir, records) = fresh_records();
        seed_running_chat(&records);
        records
            .write(|tx| on_session_end(tx, CHAT, Some(cause), false, LATER))
            .expect("end the session");
        let room = records.read(|db| chat(db, CHAT)).unwrap().unwrap();
        drop(dir);
        room
    };
    let away = end(EndCause::GraceExpired);
    assert_eq!(
        away.state,
        ChatState::Idle,
        "an away holder leaves the chat open"
    );
    assert_eq!(away.session, None);
    assert_eq!(away.end_cause.as_deref(), Some("holder_away"));

    let paused = end(EndCause::Paused);
    assert_eq!(
        paused.state,
        ChatState::Idle,
        "a pressure run leaves the chat open"
    );
    assert_eq!(paused.end_cause.as_deref(), Some("paused"));

    let ended = end(EndCause::Holder);
    assert_eq!(
        ended.state,
        ChatState::Ended,
        "the holder's end still ends it"
    );
}

#[test]
#[serial_test::serial]
fn a_send_names_its_session() {
    let tmp = project_with_alpha();
    let s = Solo::build(tmp.path());
    let a = Browser::new(&s.ctx);
    a.send(
        &s.ctx,
        json!({"command":"start","client_id":"k1","text":"plan a login page",
        "attachments":[]}),
    );
    until(|| s.session_ids().len() == 1);
    let lone = s.session_ids()[0].clone();
    let stored: i64 = s
        .store
        .read(|db| db.query_row("SELECT COUNT(*) FROM chats", [], |r| r.get(0)))
        .unwrap();
    assert_eq!(stored, 0, "a session that is no room stores no chat");
    a.accepted(&s.ctx, post(None, "c1", "in a room", false));
    until(|| s.session_ids().len() == 2);
    let room = s.session_ids().into_iter().find(|id| id != &lone).unwrap();

    a.send(
        &s.ctx,
        json!({"command":"send","session":lone,"client_id":"m1","text":"more",
        "attachments":[]}),
    );
    assert_eq!(a.result("m1")["ok"], true);
    until(|| s.snapshot_holds(&lone, "more"));
    assert!(
        !s.snapshot_holds(&room, "more"),
        "the send reached the room"
    );

    let bare = json!({"command":"send","client_id":"m2","text":"again","attachments":[]});
    if let Ok(cmd) = serde_json::from_value::<ChatCommand>(bare) {
        dispatch(&s.ctx, &a.conn, ClientMessage::Chat(cmd));
        let reply = a.result("m2");
        assert_eq!(reply["ok"], false, "{reply}");
        assert_eq!(reply["error"], "This message names no session.");
    }
    assert!(!s.snapshot_holds(&lone, "again"));
    assert!(!s.snapshot_holds(&room, "again"));
}

#[test]
#[serial_test::serial]
fn solo_reads_the_turn_cap() {
    let tmp = project_with_alpha();
    std::fs::write(tmp.path().join("config.toml"), "[plan]\nclaude_turns = 1\n").unwrap();
    let s = Solo::build(tmp.path());
    assert_eq!(s.bridge.turn_slots().cap, Some(1));
}

#[test]
#[serial_test::serial]
fn ending_the_last_chat_frees_authoring() {
    let tmp = project_with_alpha();
    let s = Solo::build(tmp.path());
    let a = Browser::new(&s.ctx);
    a.accepted(&s.ctx, post(None, "c1", "first", false));
    let session = s.session_of(&s.chats()[0].id);
    assert!(s.ctx.authoring().is_holder(&a.conn.browser));

    s.bridge
        .end(&session, EndMode::Teardown, EndCause::Caller)
        .unwrap();
    until(|| {
        s.bridge
            .sessions()
            .iter()
            .all(|(_, _, state)| matches!(state, SessionState::Ended | SessionState::Failed))
    });
    until(|| !s.ctx.authoring().is_holder(&a.conn.browser));
    let b = Browser::new(&s.ctx);
    b.accepted(&s.ctx, post(None, "b1", "mine now", false));
}

#[test]
#[serial_test::serial]
fn a_paused_chat_continues_with_its_history() {
    let tmp = project_with_alpha();
    before_install(tmp.path(), |store| {
        interrupted_session(store);
        store
            .write(|tx| on_session_end(tx, "room", Some(EndCause::Paused), false, LATER))
            .unwrap();
    });
    let s = Solo::build(tmp.path());
    let a = Browser::new(&s.ctx);
    a.accepted(&s.ctx, post(Some("room"), "wake", "new request", false));
    let session = s.session_of("room");
    s.event(&session, "SessionStart", json!({"source":"startup"}));
    until(|| !s.host.0.lock().unwrap().is_empty());
    let opening = s.host.0.lock().unwrap()[0].clone();
    assert!(opening.contains("continues after a pause"), "{opening}");
    assert!(opening.contains("pending"), "{opening}");
    assert!(
        !opening.contains("continues after a planner restart"),
        "{opening}"
    );
}

#[test]
#[serial_test::serial]
fn a_restarted_solo_planner_keeps_its_chats() {
    let tmp = project_with_alpha();
    before_install(tmp.path(), |store| {
        seed(store, "lost", &local()).unwrap();
    });
    let s = Solo::build(tmp.path());
    let room = s.chat("room");
    assert_ne!(room.state, ChatState::Ended);
    assert_eq!(room.session, None, "the dead planner's session is cleared");
    assert_eq!(room.end_cause.as_deref(), Some("planner_restart"));

    let a = Browser::new(&s.ctx);
    a.send(&s.ctx, json!({"command":"list","feature":"alpha"}));
    let list = a.frame(|f| f["room"] == "list");
    let rows = list["chats"].as_array().unwrap();
    assert!(rows.iter().any(|row| row["id"] == "room"), "{list}");
    a.send(&s.ctx, json!({"command":"open","chat":"room"}));
    let snapshot = a.frame(|f| f["room"] == "snapshot" && f["chat"]["id"] == "room");
    assert!(snapshot.to_string().contains("\"pending\""), "{snapshot}");
    a.accepted(&s.ctx, post(Some("room"), "c1", "after restart", false));
    s.session_of("room");
}
