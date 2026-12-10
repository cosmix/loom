//! Commands that name their session, with more than one session live.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use serde_json::json;

use super::super::guidance::{FixedGuidance, GuidanceProvider};
use super::super::room_start;
use super::super::tests::{browser, ok_result, wait_for, wait_until, Fixture, Tab};
use super::fetches::{request, status_of, wait_pending};
use super::kickoff::{confirm, launch};
use super::recording::record_guidance;
use super::{fixture, refused, send};
use crate::plan_server::collab::rooms::records::{ChatRecord, ChatState};
use crate::plan_server::files::texts::TurnId;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::PublicId;
use crate::plan_server::request::{ApiRequest, QueryParams};
use crate::plan_server::web_fetch::settings;
use crate::plan_server::wire::chat::ChatCommand;
use crate::plan_session::bridge::host::LaunchSpec;
use crate::plan_session::bridge::StartRequest;
use crate::plan_session::kind::{SessionDir, SessionKind};
use crate::plan_session::model::{PermissionStatus, SessionState};
use crate::plan_session::scope::{self, KickoffSize, SessionScope};
use crate::user_config::redirect_user_config;
use crate::web_server::http::parse_head;

/// A session started on the bridge, outside dispatch, as a pressure run starts its steps.
pub(super) fn bridge_session(f: &Fixture, kind: SessionKind) -> LaunchSpec {
    let ctx = Arc::clone(&f.ctx);
    let guidance =
        Box::new(move |dir: &SessionDir| FixedGuidance.authoring(&ctx, dir, None, None, None));
    let request = StartRequest {
        kind,
        guidance,
        opening_origin: None,
        offer: None,
        feature: None,
        plan: None,
        extra_env: Vec::new(),
    };
    f.launched(&f.bridge.start_session(request).unwrap())
}

/// A room of the `demo` feature that has no session yet, created with `offer`.
pub(super) fn room_record(offer: Option<&str>) -> ChatRecord {
    ChatRecord {
        id: "room".into(),
        feature: "demo".into(),
        plan: None,
        name: "room".into(),
        offer: offer.map(str::to_owned),
        started_by: PersonId("ada".into()),
        started_at: String::new(),
        state: ChatState::Starting,
        session: None,
        ended_by: None,
        ended_at: None,
        end_cause: None,
        last_message_at: None,
        last_reply_at: None,
        last_reply_excerpt: None,
        start_client_id: None,
    }
}

/// Launch a room's session the way the room worker does; the error of a refused launch.
pub(super) fn room_session(f: &Fixture, offer: Option<&str>) -> Result<LaunchSpec, String> {
    let request = room_start::request(&f.ctx, &room_record(offer), "go".into())
        .map_err(|error| error.to_string())?;
    let id = f
        .bridge
        .start_session(request)
        .map_err(|error| error.to_string())?;
    Ok(f.launched(&id))
}

#[test]
fn a_room_launch_hands_its_feature_to_the_guidance_and_the_session() {
    let f = fixture(false);
    let guidance = record_guidance(&f);

    let offer = {
        let project = f.ctx.project();
        let checklist = &project.feature("demo").unwrap().checklist;
        let mut offered = checklist.primary.iter().chain(&checklist.secondary);
        offered
            .next()
            .expect("the fixture has an offered step")
            .id()
    };

    let s = room_session(&f, Some(&offer)).unwrap();

    let call = (Some(offer), Some("go".to_owned()), Some("demo".to_owned()));
    assert_eq!(*guidance.calls.lock().unwrap(), vec![call]);
    let session = f.bridge.chat_snapshot_of(&s.id).unwrap().session.unwrap();
    assert_eq!(session.feature.as_deref(), Some("demo"));
}

#[test]
#[serial_test::serial]
fn a_send_reaches_a_pressure_step_while_its_run_refuses_other_chats() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let chat = f.idle_chat(&tab);
    let step = bridge_session(
        &f,
        SessionKind::Pressure {
            plan: "doc/plans/PLAN-x.md".into(),
        },
    );
    let running = f.ctx.services().pressure_running();
    running.0.store(true, Ordering::SeqCst);

    assert_eq!(
        f.command(&tab, send(&chat.id, "to the chat", Vec::new())),
        refused("A pressure run is in progress.")
    );
    assert_eq!(
        f.command(&tab, send(&step.id, "to the step", Vec::new())),
        ok_result()
    );

    let queued = |id: &str| f.bridge.chat_snapshot_of(id).unwrap().queue.len();
    assert_eq!(queued(&chat.id), 0);
    assert_eq!(queued(&step.id), 1);
}

#[test]
fn a_kickoff_confirm_names_its_session() {
    let f = fixture(false);
    let tab = f.connect(&browser());
    let kickoff = launch(&f, &tab, "kickoff", None);
    let room = room_session(&f, None).unwrap();
    let unnamed = ChatCommand::ConfirmKickoff {
        session: None,
        client_id: Some("c1".into()),
        size: KickoffSize::Feature,
        name: "fresh".into(),
    };
    assert_eq!(f.command(&tab, unnamed), refused("no chat is running"));
    let room_scope = std::fs::read(room.dir.scope()).ok();

    assert_eq!(
        f.command(&tab, confirm(&kickoff.id, KickoffSize::Feature, "fresh")),
        ok_result()
    );

    let docs = crate::fs::docs_root::DocsRoot::default();
    let SessionScope::Kickoff(scoped) = scope::load(&kickoff.dir, &docs).unwrap() else {
        panic!("kickoff scope missing");
    };
    assert_eq!(scoped.grant.unwrap().name, "fresh");
    assert_eq!(std::fs::read(room.dir.scope()).ok(), room_scope);
    assert!(f
        .host
        .delivered_to(&room.socket)
        .iter()
        .all(|text| !text.contains("confirmed")));
}

/// Two working sessions, each with its fetches granted once and one card pending afterwards.
fn two_fetching(f: &Fixture, tab: &Tab) -> [(LaunchSpec, String); 2] {
    let first = f.idle_chat(tab);
    let second = bridge_session(f, SessionKind::Authoring);
    f.spool(&second, "SessionStart", json!({"source": "startup"}));
    [first, second].map(|s| {
        f.spool(&s, "UserPromptSubmit", json!({"prompt": "look it up"}));
        f.wait_state(&s, SessionState::Working);
        let input = json!({"url": "https://docs.rs/", "prompt": "p"});
        let card = request(f, &s, "WebFetch", input);
        wait_pending(f, &s.id, &card);
        (s, card)
    })
}

fn granted(f: &Fixture, id: &str) -> bool {
    f.bridge
        .chat_snapshot_of(id)
        .unwrap()
        .session
        .unwrap()
        .fetch_grant
}

fn allow_host(session: Option<&str>, request_id: &str) -> ChatCommand {
    ChatCommand::AllowFetchHost {
        chat: None,
        session: session.map(str::to_owned),
        client_id: Some("c1".into()),
        request_id: request_id.into(),
    }
}

fn ask_again(session: Option<&str>) -> ChatCommand {
    ChatCommand::AskFetchesAgain {
        chat: None,
        session: session.map(str::to_owned),
        client_id: Some("c1".into()),
    }
}

#[test]
fn a_fetch_grant_names_its_session() {
    let home = tempfile::tempdir().unwrap();
    let _redirect = redirect_user_config(home.path().join("config.toml"));
    let f = fixture(false);
    let tab = f.connect(&browser());
    let [(first, one), (second, two)] = two_fetching(&f, &tab);
    for command in [allow_host(None, &one), ask_again(None)] {
        assert_eq!(f.command(&tab, command), refused("no chat is running"));
    }

    assert_eq!(
        f.command(&tab, allow_host(Some(&first.id), &one)),
        ok_result()
    );
    wait_until("the first card", || {
        status_of(&f, &first.id, &one).map(|s| s.0) == Some(PermissionStatus::Allowed)
    });
    assert_eq!(settings(&f.ctx).current().domains, ["docs.rs"]);
    assert_eq!(
        status_of(&f, &second.id, &two).map(|s| s.0),
        Some(PermissionStatus::Pending)
    );

    for (session, card) in [(&first, &one), (&second, &two)] {
        grant(&f, &tab, session, card);
    }
    assert_eq!(f.command(&tab, ask_again(Some(&first.id))), ok_result());
    wait_for("the revoked grant", || {
        (!granted(&f, &first.id)).then_some(())
    });
    assert!(granted(&f, &second.id), "the other session keeps its grant");
}

/// Grant `session` its fetches from a fresh or still pending card.
fn grant(f: &Fixture, tab: &Tab, session: &LaunchSpec, pending: &str) {
    let mut card = pending.to_owned();
    if status_of(f, &session.id, &card).map(|s| s.0) != Some(PermissionStatus::Pending) {
        let input = json!({"url": "https://example.org/", "prompt": "p"});
        card = request(f, session, "WebFetch", input);
        wait_pending(f, &session.id, &card);
    }
    let command = ChatCommand::AllowSessionFetches {
        chat: None,
        session: Some(session.id.clone()),
        client_id: Some("c1".into()),
        request_id: card,
    };
    assert_eq!(f.command(tab, command), ok_result());
    wait_for("the grant", || granted(f, &session.id).then_some(()));
}

/// `POST /api/restore` of `path` in the pinned turn, as the handler answers it.
fn restore(f: &Fixture, path: &str) -> serde_json::Value {
    let route = crate::plan_server::review::routes()
        .into_iter()
        .find(|route| route.path == "/api/restore")
        .unwrap();
    let raw = format!("POST {} HTTP/1.1\r\nHost: localhost\r\n\r\n", route.path);
    let head = parse_head(raw.as_bytes()).unwrap().unwrap();
    let body = json!({"session": "session", "turn": "turn", "paths": [path], "force": false});
    let request = ApiRequest {
        person: None,
        sign_out_url: None,
        ctx: &f.ctx,
        head: &head,
        browser: &browser(),
        public_id: &PublicId::mint(),
        query: QueryParams::parse(None).unwrap(),
        body: body.to_string().into_bytes(),
    };
    serde_json::from_slice(&(route.handler)(&request).body).unwrap()
}

#[test]
fn restore_is_refused_while_a_solo_session_runs_a_turn() {
    const PATH: &str = "doc/product/demo/index.md";
    let f = fixture(false);
    crate::plan_server::files::install(&f.ctx);
    let tab = f.connect(&browser());
    let chat = f.idle_chat(&tab);
    let store = f.ctx.services().text_store().unwrap();
    let key = TurnId("session/turn".to_owned());
    store.begin_turn(&key);
    std::fs::write(f.ctx.root().join(PATH), "# After\n").unwrap();
    store.end_turn(&key, f.ctx.root(), &f.ctx.project());
    f.spool(&chat, "UserPromptSubmit", json!({"prompt": "again"}));
    f.wait_state(&chat, SessionState::Working);

    let refused = restore(&f, PATH);

    assert_eq!(
        refused["files"][0]["reason"], "a turn is running",
        "{refused}"
    );
    let text = std::fs::read_to_string(f.ctx.root().join(PATH)).unwrap();
    assert_eq!(text, "# After\n");
}
