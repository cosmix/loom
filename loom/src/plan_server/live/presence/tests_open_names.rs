//! Names on an open planner (no sign-in provider), where a socket can open before its person
//! picks a nickname and outlives every rename: the presence list others get carries the
//! nickname stored for the person, never the socket's stale profile and never the raw id.

use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;
use tungstenite::Message;

use super::{dispatch_presence, Location};
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::PersonId;
use crate::plan_server::ids::{BrowserId, ConnCtx, ConnId, PublicId};
use crate::plan_server::records::people;
use crate::plan_server::tests::support::{
    connect_ws, cookie_header, get, host, json_body, post_json, project, serve_hosted, skip,
    status, Socket,
};
use crate::plan_server::wire::live_presence::PresenceCommand;
use crate::plan_server::wire::message::ClientMessage;
use crate::plan_server::RunningServer;

const WITHIN: Duration = Duration::from_secs(3);

/// An open planner over a project whose `alpha` feature existed before hosting started.
pub(super) fn serve_open() -> RunningServer {
    let project = project();
    let dir = project.path().join("doc/product/alpha");
    std::fs::create_dir_all(&dir).expect("create the fixture feature");
    std::fs::write(dir.join("index.md"), "# alpha\n").expect("write the fixture vision");
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.runtime_dir = Some(project.path().join("runtime"));
    config.provider = None;
    let server = serve_hosted(config);
    server.ctx.services().keep(std::sync::Arc::new(project));
    server
}

/// A new browser's cookies and its person id.
pub(super) fn visitor(server: &RunningServer) -> (String, String) {
    let first = get(server, "/api/server", "");
    assert_eq!(status(&first), 200, "{first}");
    let cookies = cookie_header(&first);
    let me = get(server, "/api/me", &cookies);
    let id = json_body(&me)["person"]["id"]
        .as_str()
        .expect("an id")
        .to_owned();
    (cookies, id)
}

pub(super) fn name(server: &RunningServer, cookies: &str, nickname: &str) {
    let body = serde_json::json!({ "nickname": nickname }).to_string();
    let named = post_json(server, "/api/nickname", cookies, &body);
    assert_eq!(status(&named), 200, "{named}");
}

pub(super) fn open(server: &RunningServer, cookies: &str) -> Socket {
    let origin = format!("http://{}", host(server));
    let mut socket = connect_ws(server, cookies, Some(&origin)).expect("open upgrade");
    socket
        .get_mut()
        .set_read_timeout(Some(Duration::from_millis(100)))
        .expect("read timeout");
    socket
}

pub(super) fn here(socket: &mut Socket, path: &str) {
    let command = PresenceCommand::Here {
        feature: "alpha".to_owned(),
        location: Location::document(path, false),
        hidden: false,
        input: true,
    };
    let text = serde_json::to_string(&ClientMessage::LivePresence(command)).expect("serialise");
    socket.send(Message::text(text)).expect("send here");
}

/// `person`'s entry in the latest alpha presence list `socket` gets within [`WITHIN`], stopping
/// at the first entry `done` accepts.
fn entry_in_list(socket: &mut Socket, person: &str, done: impl Fn(&Value) -> bool) -> Value {
    let until = Instant::now() + WITHIN;
    let mut last = Value::Null;
    while Instant::now() < until {
        let Ok(Message::Text(text)) = socket.read() else {
            continue;
        };
        let frame: Value = serde_json::from_str(text.as_str()).expect("a JSON frame");
        if frame["event"] != "presence_list" || frame["feature"] != "alpha" {
            continue;
        }
        let entries = frame["entries"].as_array().expect("entries");
        last = (entries.iter())
            .find(|entry| entry["person"] == person)
            .cloned()
            .unwrap_or_default();
        if done(&last) {
            break;
        }
    }
    last
}

/// The name `person` has in the latest alpha presence list, stopping once it is `wanted`.
fn name_in_list(socket: &mut Socket, person: &str, wanted: &str) -> Value {
    entry_in_list(socket, person, |entry| entry["name"] == wanted)["name"].clone()
}

#[test]
fn a_nickname_picked_after_the_socket_opened_reaches_the_others() {
    if skip("a_nickname_picked_after_the_socket_opened_reaches_the_others") {
        return;
    }
    let server = serve_open();
    // Ada's tab opens and joins the feature before she has picked a nickname, as a first
    // visit's tab does while the nickname dialog is up.
    let (ada_cookies, ada) = visitor(&server);
    let mut ada_socket = open(&server, &ada_cookies);
    here(&mut ada_socket, "product/alpha/index.md");
    name(&server, &ada_cookies, "Ada");

    let (bo_cookies, bo) = visitor(&server);
    name(&server, &bo_cookies, "Bo");
    let mut bo_socket = open(&server, &bo_cookies);
    here(&mut bo_socket, "product/alpha/index.md");

    let seen = name_in_list(&mut bo_socket, &ada, "Ada");
    assert_eq!(seen, "Ada", "Bo sees Ada by her nickname");
    let seen = name_in_list(&mut ada_socket, &bo, "Bo");
    assert_eq!(seen, "Bo", "Ada sees Bo by his nickname");

    // Her socket, admitted with no name, moving on must not put the empty name back.
    let other = "product/alpha/other.md";
    here(&mut ada_socket, other);
    let moved = entry_in_list(&mut bo_socket, &ada, |e| e["location"]["path"] == other);
    assert_eq!(moved["location"]["path"], other, "Ada's move reaches Bo");
    assert_eq!(moved["name"], "Ada", "Ada's move keeps her nickname");

    name(&server, &ada_cookies, "Ada L");
    let seen = name_in_list(&mut bo_socket, &ada, "Ada L");
    assert_eq!(seen, "Ada L", "a rename reaches Bo too");
    let _ = server.stop();
}

#[test]
fn a_person_without_a_nickname_is_never_listed_by_id() {
    if skip("a_person_without_a_nickname_is_never_listed_by_id") {
        return;
    }
    let server = serve_open();
    let (ada_cookies, ada) = visitor(&server);
    let mut ada_socket = open(&server, &ada_cookies);
    here(&mut ada_socket, "product/alpha/index.md");
    let (bo_cookies, _) = visitor(&server);
    name(&server, &bo_cookies, "Bo");
    let mut bo_socket = open(&server, &bo_cookies);
    here(&mut bo_socket, "product/alpha/index.md");

    let seen = name_in_list(&mut bo_socket, &ada, "");
    assert_eq!(
        seen, "",
        "an unnamed person is listed with no name, for the client to label"
    );
    let _ = server.stop();
}

/// A `Here` read the stored profile, then the nickname was saved and `profile_changed` ran, then
/// the `Here` took the delivery lock: it must show the saved nickname, not the one it read.
#[test]
fn a_here_that_read_the_old_profile_does_not_undo_a_saved_nickname() {
    if skip("a_here_that_read_the_old_profile_does_not_undo_a_saved_nickname") {
        return;
    }
    let server = serve_open();
    let (cookies, id) = visitor(&server);
    name(&server, &cookies, "Old");
    let hosted = server.ctx.hosted().expect("a hosted server");
    let read = people::get(&hosted.records, &PersonId(id))
        .expect("read the person")
        .expect("a stored person");
    name(&server, &cookies, "New");

    let conn = ConnCtx {
        browser: BrowserId::mint().expect("a browser id"),
        id: ConnId(9_001),
        public_id: PublicId::mint(),
        person: Some(Arc::new(read)),
        sign_out_url: None,
    };
    let command = PresenceCommand::Here {
        feature: "alpha".to_owned(),
        location: Location::document("product/alpha/index.md", false),
        hidden: false,
        input: true,
    };
    dispatch_presence(&server.ctx, &conn, command);

    let live = server.ctx.services().live().expect("live services");
    let listed = live.presence.get().expect("presence").list("alpha");
    let names: Vec<_> = listed.iter().map(|entry| entry.name.as_str()).collect();
    assert_eq!(names, ["New"]);
    let _ = server.stop();
}

#[test]
fn a_second_person_saving_a_held_nickname_is_listed_numbered() {
    if skip("a_second_person_saving_a_held_nickname_is_listed_numbered") {
        return;
    }
    let server = serve_open();
    let (ada_cookies, _) = visitor(&server);
    name(&server, &ada_cookies, "Dana");
    let mut ada_socket = open(&server, &ada_cookies);
    here(&mut ada_socket, "product/alpha/index.md");
    let (bo_cookies, bo) = visitor(&server);
    name(&server, &bo_cookies, "dana");
    let mut bo_socket = open(&server, &bo_cookies);
    here(&mut bo_socket, "product/alpha/index.md");

    let seen = name_in_list(&mut ada_socket, &bo, "dana 2");
    assert_eq!(seen, "dana 2", "the later holder is told apart by a number");
    let _ = server.stop();
}
