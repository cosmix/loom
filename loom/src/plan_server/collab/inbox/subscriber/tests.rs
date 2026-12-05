use std::io::ErrorKind;
use std::time::{Duration, Instant};

use chrono::Utc;
use serde_json::{json, Value};
use tungstenite::{Error, Message};

use super::recipients::{request_sources, Source};
use super::{CollabEvent, CollabEvents, CollabKind, PersonId, ROUTES};
use crate::plan_server::collab::rooms::records::{insert_prompt, NewPrompt};
use crate::plan_server::live::docs::LiveEvent;
use crate::plan_server::records::Records;
use crate::plan_server::tests::support::{
    connect_ws_as, get_as, json_body, post_as, read_until, serve_hosted_with, skip, status, Socket,
    WAIT,
};
use crate::plan_server::RunningServer;

fn post(server: &RunningServer, who: &str, path: &str, body: Value) -> Value {
    let response = post_as(server, who, path, "application/json", &body.to_string());
    assert_eq!(status(&response), 200, "{response}");
    json_body(&response)
}

fn inbox(server: &RunningServer, who: &str) -> Value {
    let response = get_as(server, who, "/api/inbox");
    assert_eq!(status(&response), 200, "{response}");
    json_body(&response)
}

fn inbox_frame(socket: &mut Socket) -> Value {
    serde_json::from_str(&read_until(socket, "inbox")).unwrap()
}

fn summary(socket: &mut Socket, unread: u32) -> Value {
    let update = inbox_frame(socket);
    assert_eq!(update["event"], "summary", "{update}");
    assert_eq!(update["unread"], unread, "{update}");
    update
}

fn home(server: &RunningServer, who: &str) -> Socket {
    let mut socket = connect_ws_as(server, who);
    summary(&mut socket, 0);
    socket
}

fn assert_no_inbox(socket: &mut Socket) {
    let until = Instant::now() + Duration::from_millis(250);
    loop {
        let remaining = until.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        socket.get_mut().set_read_timeout(Some(remaining)).unwrap();
        match socket.read() {
            Ok(Message::Text(text)) => {
                let frame: Value = serde_json::from_str(text.as_str()).unwrap();
                assert_ne!(frame["type"], "inbox", "unexpected inbox push: {frame}");
            }
            Err(Error::Io(error))
                if matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) =>
            {
                break
            }
            Ok(Message::Close(frame)) => panic!("unexpected close: {frame:?}"),
            Err(error) => panic!("read WebSocket frame: {error}"),
            _ => {}
        }
    }
    socket.get_mut().set_read_timeout(Some(WAIT)).unwrap();
}

fn mention(server: &RunningServer) -> Value {
    let response = post(
        server,
        "ada",
        "/api/comments/thread",
        json!({
            "feature": "alpha",
            "doc_path": "doc/product/alpha/index.md",
            "kind": "document",
            "anchors": [],
            "body": "Please check this, @bea@example.com",
        }),
    );
    assert_eq!(
        response["thread"]["comments"][0]["mentions"],
        json!(["bea"])
    );
    response["thread"]["comments"][0]["id"].clone()
}

#[test]
#[serial_test::serial]
fn test_push_edited_excerpt_with_same_unread_count_on_home() {
    if skip("test_push_edited_excerpt_with_same_unread_count_on_home") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let mut bea = home(&server, "bea");
    let comment = mention(&server);
    summary(&mut bea, 1);

    let body = "Here is the revised note, @bea@example.com";
    post(
        &server,
        "ada",
        "/api/comments/edit",
        json!({ "comment": comment, "body": body }),
    );
    summary(&mut bea, 1);
    assert_eq!(inbox(&server, "bea")["items"][0]["excerpt"], body);

    post(
        &server,
        "ada",
        "/api/comments/delete",
        json!({ "comment": comment }),
    );
    summary(&mut bea, 0);
    assert_eq!(inbox(&server, "bea")["items"], json!([]));
    drop(bea);
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_second_tab_gets_the_summary_when_it_opens() {
    if skip("test_second_tab_gets_the_summary_when_it_opens") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let mut first = home(&server, "bea");
    mention(&server);
    summary(&mut first, 1);
    let mut second = connect_ws_as(&server, "bea");
    summary(&mut second, 1);
    drop((first, second));
    server.stop().unwrap();
}

/// A rename moves a review's `doc_path` and keeps the key its rows and events carry.
#[test]
fn test_review_request_source_keeps_the_stored_document_key() {
    let dir = tempfile::tempdir().unwrap();
    let records = Records::open(
        dir.path(),
        &crate::plan_server::records::schema::all_parts(),
    )
    .unwrap();
    records
        .write(|tx| {
            tx.execute(
                "INSERT INTO review_requests (id, feature, doc_key, doc_path, reviewer,
                    requested_by, requested_at)
                 VALUES ('r1', 'alpha', 'path:doc/product/alpha/old.md',
                    'doc/product/alpha/new.md', 'bea', 'ada', '2026-12-05T10:00:00Z')",
                [],
            )
        })
        .unwrap();
    let item = crate::plan_server::wire::inbox::InboxItem {
        key: "review_request:r1".into(),
        feature: Some("alpha".into()),
        kind: crate::plan_server::wire::inbox::ItemKind::ReviewRequest,
        actor: None,
        place: crate::plan_server::wire::inbox::Place::ReviewPanel {
            doc_path: "doc/product/alpha/new.md".into(),
        },
        count: 1,
        excerpt: String::new(),
        at: "2026-12-05T10:00:00Z".into(),
        unread: true,
        waiting: None,
    };
    let sources = records
        .read(|conn| request_sources(conn, &[&item]))
        .unwrap();
    assert_eq!(
        sources,
        [Source::Review {
            feature: "alpha".into(),
            key: "path:doc/product/alpha/old.md".into()
        }]
    );
}

#[test]
#[serial_test::serial]
fn test_push_role_change_to_subject_alone() {
    if skip("test_push_role_change_to_subject_alone") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let mut bea = home(&server, "bea");
    let mut cam = home(&server, "cam");
    post(
        &server,
        "ada",
        "/api/roles/set",
        json!({
            "feature": "alpha", "who": "bea", "role": "commenter",
        }),
    );
    let frame = summary(&mut bea, 1);
    assert_eq!(
        frame["per_feature"],
        json!([{ "feature": "alpha", "unread": 1 }])
    );
    assert_no_inbox(&mut cam);
    drop((bea, cam));
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_skip_inbox_push_on_group_grant() {
    if skip("test_skip_inbox_push_on_group_grant") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let mut bea = home(&server, "bea");
    let mut ada = home(&server, "ada");
    post(
        &server,
        "ada",
        "/api/roles/set",
        json!({
            "feature": "alpha", "group": "design", "role": "commenter",
        }),
    );
    assert_no_inbox(&mut bea);
    assert_no_inbox(&mut ada);
    drop((bea, ada));
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_push_read_to_other_browser() {
    if skip("test_push_read_to_other_browser") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let mut first = home(&server, "bea");
    let mut other = connect_ws_as(&server, "bea");
    read_until(&mut other, "hello");
    // Opening a tab sends the person's summary to every tab they have.
    summary(&mut other, 0);
    summary(&mut first, 0);
    mention(&server);
    summary(&mut first, 1);
    summary(&mut other, 1);

    let key = inbox(&server, "bea")["items"][0]["key"].clone();
    post(
        &server,
        "bea",
        "/api/inbox/read",
        json!({ "keys": [key], "read": true }),
    );
    summary(&mut first, 0);
    summary(&mut other, 0);
    post(&server, "bea", "/api/inbox/read-all", json!({}));
    summary(&mut other, 0);
    drop((first, other));
    server.stop().unwrap();
}

fn raise_prompt(server: &RunningServer, asker: &PersonId) {
    let now = Utc::now().to_rfc3339();
    Records::of(&server.ctx)
        .unwrap()
        .write(|tx| {
            insert_prompt(
                tx,
                &NewPrompt {
                    id: "prompt".into(),
                    chat: "room".into(),
                    feature: "alpha".into(),
                    turn: "turn".into(),
                    asker: asker.clone(),
                    tool: "Bash".into(),
                    card_json: "{}".into(),
                    opened_at: now.clone(),
                },
            )?;
            tx.execute(
                "UPDATE chat_prompts SET raised_at = ?1 WHERE id = ?2",
                [now.as_str(), "prompt"],
            )?;
            anyhow::Ok(())
        })
        .unwrap();
}

#[test]
#[serial_test::serial]
fn test_push_prompt_to_asker() {
    if skip("test_push_prompt_to_asker") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let mut bea = home(&server, "bea");
    let mut cam = home(&server, "cam");
    let asker = PersonId("bea".into());
    raise_prompt(&server, &asker);
    CollabEvents::of(&server.ctx).emit(
        &server.ctx,
        CollabEvent {
            feature: "alpha".into(),
            actor: None,
            kind: CollabKind::PromptOpened {
                chat: "room".into(),
                request: "prompt".into(),
                asker,
            },
        },
    );
    let frame = summary(&mut bea, 1);
    assert_eq!(frame["waiting"][0]["key"], "prompt:prompt");
    assert_eq!(frame["waiting"][0]["waiting"], json!({"kind":"waiting"}));
    assert_no_inbox(&mut cam);
    drop((bea, cam));
    server.stop().unwrap();
}

/// A Claude turn's version is published after its doc_changed frames, so publication itself
/// tells online people that their feature's changed-since list moved.
#[test]
#[serial_test::serial]
fn test_push_changed_feature_when_a_version_is_published() {
    if skip("test_push_changed_feature_when_a_version_is_published") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let mut bea = home(&server, "bea");
    let live = server.ctx.services().live().unwrap();
    let publish = |path: &str| {
        live.events
            .emit(LiveEvent::VersionPublished { path: path.into() });
    };
    publish("plans/PLAN-standalone.md");
    assert_no_inbox(&mut bea);
    publish("product/alpha/index.md");
    let frame = inbox_frame(&mut bea);
    assert_eq!(
        frame,
        json!({"type": "inbox", "event": "changed", "feature": "alpha"})
    );
    drop(bea);
    server.stop().unwrap();
}

#[test]
#[serial_test::serial]
fn test_stop_inbox_worker_on_shutdown() {
    if skip("test_stop_inbox_worker_on_shutdown") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let address = std::sync::Arc::as_ptr(&server.ctx) as usize;
    let sender = ROUTES.lock().unwrap().get(&address).unwrap().send.clone();
    server.stop().unwrap();
    assert!(sender.send(super::Work::Wake).is_err());
    assert!(!ROUTES.lock().unwrap().contains_key(&address));
}
