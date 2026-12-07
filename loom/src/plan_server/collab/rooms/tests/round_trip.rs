use std::{sync::Barrier, thread, time::Instant};

use serde_json::{json, Value};
use tungstenite::Message;

use super::{post, room};
use crate::plan_server::wire::chat::{RoomFrame, RoomSnapshot};
use crate::plan_server::{
    tests::support::{
        connect_ws_as, get_as, post_as, serve_hosted_with, skip, status, Socket, WAIT,
    },
    RunningServer,
};

fn grant(server: &RunningServer, feature: &str, who: &str, role: &str) {
    let body = json!({"feature":feature, "who":who, "role":role});
    let reply = post_as(
        server,
        "admin",
        "/api/roles/set",
        "application/json",
        &body.to_string(),
    );
    assert_eq!(status(&reply), 200, "{reply}");
    assert_eq!(status(&get_as(server, who, "/api/server")), 200);
}

struct Tab {
    ws: Socket,
    seen: Vec<Value>,
}

impl Tab {
    fn new(server: &RunningServer, who: &str) -> Self {
        Self {
            ws: connect_ws_as(server, who),
            seen: Vec::new(),
        }
    }

    fn send(&mut self, mut command: Value) {
        command["type"] = json!("chat");
        self.ws
            .send(Message::Text(command.to_string().into()))
            .unwrap();
    }

    fn until(&mut self, predicate: impl Fn(&Value) -> bool) -> Value {
        let deadline = Instant::now() + WAIT;
        loop {
            assert!(
                Instant::now() < deadline,
                "timed out waiting for room frame"
            );
            match self.ws.read().unwrap() {
                Message::Text(text) => {
                    let frame: Value = serde_json::from_str(text.as_str()).unwrap();
                    if frame.get("room").is_some() {
                        assert_eq!(frame["type"], "chat");
                        assert_eq!(frame["frame"], "room");
                    }
                    assert_ne!(frame["ok"], false, "refused: {frame}");
                    self.seen.push(frame.clone());
                    if predicate(&frame) {
                        return frame;
                    }
                }
                Message::Close(reason) => panic!("socket closed: {reason:?}"),
                _ => {}
            }
        }
    }

    fn open(&mut self, room: &str) -> Box<RoomSnapshot> {
        self.send(json!({"command":"open","chat":room}));
        let frame = self.until(|f| f["room"] == "snapshot" && f["chat"]["id"] == room);
        match serde_json::from_value(frame).unwrap() {
            RoomFrame::Snapshot(snapshot) => snapshot,
            other => panic!("expected a room snapshot, received {other:?}"),
        }
    }

    fn accepted(&mut self, client: &str) -> Value {
        self.until(|f| f["room"] == "accepted" && f["client_id"] == client)
    }

    fn check(&self, expected: &[(&str, &str, &Value)], acknowledgements: &[&Value]) {
        let mut messages: Vec<_> = self
            .seen
            .iter()
            .filter(|f| f["room"] == "message")
            .map(|f| {
                (
                    f["chat"].as_str().unwrap(),
                    f["text"].as_str().unwrap(),
                    &f["id"],
                )
            })
            .collect();
        messages.sort_by_key(|(chat, _, _)| *chat);
        assert_eq!(messages, expected);
        let accepted: Vec<_> = self
            .seen
            .iter()
            .filter(|f| f["room"] == "accepted")
            .collect();
        assert_eq!(accepted, acknowledgements);
    }
}

fn concurrent_posts(a: &mut Tab, b: &mut Tab) {
    let ready = Barrier::new(2);
    thread::scope(|s| {
        s.spawn(|| {
            ready.wait();
            a.send(post(Some("r1"), "a1", "@bo from A", false));
        });
        ready.wait();
        b.send(post(Some("r2"), "b1", "@ada from B", false));
    });
}

fn hosted_fixture() -> RunningServer {
    let server = serve_hosted_with("admin", &[]);
    for (feature, who, role) in [
        ("alpha", "ada", "editor"),
        ("alpha", "bo", "editor"),
        ("beta", "cy", "commenter"),
    ] {
        grant(&server, feature, who, role);
    }
    for (feature, id) in [("alpha", "r1"), ("alpha", "r2"), ("beta", "other")] {
        room(&server.ctx, feature, id);
    }
    server
}

#[test]
#[serial_test::serial]
fn hosted_room_round_trip() {
    if skip("hosted_room_round_trip") {
        return;
    }
    let server = hosted_fixture();
    let mut a = Tab::new(&server, "ada");
    let mut b = Tab::new(&server, "bo");
    let mut c = Tab::new(&server, "cy");
    a.open("r1");
    b.open("r2");
    c.open("other");
    concurrent_posts(&mut a, &mut b);
    let first = a.accepted("a1");
    let second = b.accepted("b1");
    let expected = [
        ("r1", "@bo from A", &first["id"]),
        ("r2", "@ada from B", &second["id"]),
    ];
    // Fence each socket after both posts have been acknowledged.
    a.open("r1");
    b.open("r2");
    c.open("other");
    a.check(&expected, &[&first]);
    b.check(&expected, &[&second]);
    c.check(&[], &[]);
    drop(b);

    let mut b = Tab::new(&server, "bo");
    let snapshot = b.open("r1");
    assert_eq!(snapshot.messages.len(), 1);
    assert_eq!(snapshot.messages[0].id, first["id"].as_str().unwrap());
    assert_eq!(snapshot.messages[0].text, "@bo from A");
    a.send(post(Some("r1"), "a1", "@bo replacement", false));
    assert_eq!(a.accepted("a1"), first);
    a.open("r1");
    assert_eq!(b.open("r1").messages, snapshot.messages);
    c.open("other");
    a.check(&expected, &[&first, &first]);
    b.check(&[], &[]);
    c.check(&[], &[]);
    drop((a, b, c));
    server.stop().unwrap();
}
