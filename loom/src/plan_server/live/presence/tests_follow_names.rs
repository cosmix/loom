//! The followers a followed person is told of, over real sockets on an open planner: each is
//! the person (id and current name), and a nickname picked or changed after the socket opened
//! reaches the followed person's list through `profile_changed`.

use std::time::{Duration, Instant};

use serde_json::Value;
use tungstenite::Message;

use super::tests_open_names::{here, name, open, serve_open, visitor};
use crate::plan_server::tests::support::skip;
use crate::plan_server::tests::support::Socket;
use crate::plan_server::wire::live_presence::PresenceCommand;
use crate::plan_server::wire::message::ClientMessage;

const WITHIN: Duration = Duration::from_secs(3);

fn follow(socket: &mut Socket, target: &str) {
    let command = PresenceCommand::Follow {
        target: Some(target.to_owned()),
    };
    let text = serde_json::to_string(&ClientMessage::LivePresence(command)).expect("serialise");
    socket.send(Message::text(text)).expect("send follow");
}

/// The followers of the latest alpha `following` frame `socket` gets within [`WITHIN`], stopping
/// at the first list `done` accepts.
fn followers_until(socket: &mut Socket, done: impl Fn(&[Value]) -> bool) -> Vec<Value> {
    let until = Instant::now() + WITHIN;
    let mut last = Vec::new();
    while Instant::now() < until {
        let Ok(Message::Text(text)) = socket.read() else {
            continue;
        };
        let frame: Value = serde_json::from_str(text.as_str()).expect("a JSON frame");
        if frame["event"] != "following" || frame["feature"] != "alpha" {
            continue;
        }
        last = frame["followers"].as_array().expect("followers").clone();
        if done(&last) {
            break;
        }
    }
    last
}

#[test]
fn a_follower_is_sent_as_a_person_and_a_rename_reaches_the_followed() {
    if skip("a_follower_is_sent_as_a_person_and_a_rename_reaches_the_followed") {
        return;
    }
    let server = serve_open();
    let (ada_cookies, ada) = visitor(&server);
    name(&server, &ada_cookies, "Ada");
    let mut ada_socket = open(&server, &ada_cookies);
    here(&mut ada_socket, "product/alpha/index.md");

    // Bo's tab opens before he has a nickname, and follows from two tabs.
    let (bo_cookies, bo) = visitor(&server);
    let mut bo_socket = open(&server, &bo_cookies);
    let mut bo_second = open(&server, &bo_cookies);
    for socket in [&mut bo_socket, &mut bo_second] {
        here(socket, "product/alpha/index.md");
        follow(socket, &ada);
    }

    let seen = followers_until(&mut ada_socket, |list| !list.is_empty());
    assert_eq!(
        seen,
        [serde_json::json!({ "person": bo, "name": "" })],
        "two unnamed tabs are one follower, sent by id with an empty name"
    );

    name(&server, &bo_cookies, "Bo");
    let seen = followers_until(&mut ada_socket, |list| {
        list.first().is_some_and(|f| f["name"] == "Bo")
    });
    assert_eq!(seen, [serde_json::json!({ "person": bo, "name": "Bo" })]);

    name(&server, &bo_cookies, "Bo L");
    let seen = followers_until(&mut ada_socket, |list| {
        list.first().is_some_and(|f| f["name"] == "Bo L")
    });
    assert_eq!(seen, [serde_json::json!({ "person": bo, "name": "Bo L" })]);
    let _ = server.stop();
}
