//! Room file intake while Claude is in the room: an editor uploads, a viewer or a person with
//! no role cannot, and a delivered file reaches Claude by path while no browser, and no
//! recorded turn, ever carries that path.

use std::sync::Arc;

use serde_json::{json, Value};

use super::harness::{Fixture, Tab};
use super::room;
use crate::plan_server::collab::rooms::records;
use crate::plan_server::collab::rooms::test_host::until;
use crate::plan_server::context::PlanContext;
use crate::plan_server::hosted::identity::{Person, PersonId};
use crate::plan_server::ids::{BrowserId, PublicId};
use crate::plan_server::request::{ApiRequest, QueryParams};
use crate::plan_server::uploads;
use crate::web_server::http::parse_head;

/// `POST /api/attachments` of a small text file as `who`: the status and the answer.
fn upload(ctx: &Arc<PlanContext>, who: &str) -> (u16, Value) {
    let route = uploads::routes().remove(0);
    let head = parse_head(
        b"POST /api/attachments HTTP/1.1\r\nHost: localhost\r\n\
          Content-Type: text/plain\r\nContent-Length: 6\r\n\r\n",
    )
    .unwrap()
    .unwrap();
    let response = (route.handler)(&ApiRequest {
        person: Some(Arc::new(Person {
            id: PersonId(who.into()),
            display_name: who.into(),
            email: None,
            avatar: None,
            groups: Vec::new(),
        })),
        sign_out_url: None,
        ctx,
        head: &head,
        browser: &BrowserId::mint().unwrap(),
        public_id: &PublicId::mint(),
        query: QueryParams::parse(Some("name=notes.txt")).unwrap(),
        body: b"notes\n".to_vec(),
    });
    let answer = serde_json::from_slice(&response.body).unwrap();
    (response.status, answer)
}

fn uploaded(ctx: &Arc<PlanContext>, who: &str) -> String {
    let (status, answer) = upload(ctx, who);
    assert_eq!(status, 200, "{who}: {answer}");
    answer["id"].as_str().unwrap().to_owned()
}

#[test]
#[serial_test::serial]
fn test_an_editor_uploads_while_a_room_session_runs_and_others_cannot() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    f.role("ada", "editor");
    f.role("bo", "editor");
    f.role("cy", "viewer");
    let ada = Tab::new(&f.ctx, "ada");
    ada.open(&f.ctx, "room");
    f.working(&ada, "room");

    uploaded(&f.ctx, "ada");
    uploaded(&f.ctx, "bo");
    for who in ["cy", "dan"] {
        let (status, answer) = upload(&f.ctx, who);
        assert_eq!(status, 403, "{who}: {answer}");
    }
}

#[test]
#[serial_test::serial]
fn test_a_delivered_room_file_never_shows_its_path() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    f.role("ada", "editor");
    f.role("bo", "editor");
    let ada = Tab::new(&f.ctx, "ada");
    let bo = Tab::new(&f.ctx, "bo");
    ada.open(&f.ctx, "room");
    bo.open(&f.ctx, "room");
    let id = uploaded(&f.ctx, "ada");
    let session = f.working(&ada, "room");
    let dir = f.ctx.runtime().attachments.to_string_lossy().into_owned();
    ada.send(
        &f.ctx,
        json!({"command":"post","chat":"room","feature":"alpha","client_id":"file",
            "text":"read this","to_claude":true,
            "attachments":[{"kind":"file","id":id,"name":"notes.txt"}]}),
    );
    f.event(&session, "Stop", json!({}));
    let pasted = || {
        f.host
            .0
            .lock()
            .unwrap()
            .iter()
            .find(|t| t.contains(&id))
            .cloned()
    };
    until(|| pasted().is_some());
    let paste = pasted().unwrap();
    assert!(
        paste.contains(&dir),
        "Claude reads the file by path: {paste}"
    );
    let sent = bo.frame(|frame| {
        assert!(!frame.to_string().contains(&dir), "{frame}");
        frame["room"] == "turn" && frame.to_string().contains("notes.txt")
    });
    assert!(!sent.to_string().contains(&dir));
    f.event(&session, "UserPromptSubmit", json!({"prompt": paste}));
    f.event(&session, "Stop", json!({}));
    assert_recorded_without(&f, &dir);
    f.role("cy", "viewer");
    let snapshot = Tab::new(&f.ctx, "cy").open(&f.ctx, "room").to_string();
    assert!(snapshot.contains("notes.txt") && !snapshot.contains(&dir));
}

/// Wait until a recorded turn holds the file's chip, then check no turn names its path.
fn assert_recorded_without(f: &Fixture, dir: &str) {
    let items = || {
        let turns = f.store.read(|db| records::turns(db, "room")).unwrap();
        turns
            .into_iter()
            .map(|turn| turn.items_json)
            .collect::<Vec<_>>()
    };
    until(|| items().iter().any(|json| json.contains("notes.txt")));
    for json in items() {
        assert!(!json.contains(dir), "{json}");
    }
}
