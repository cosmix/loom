//! Contract for presence in a running hosted planner: a tab's `LivePresence` `Here` command makes
//! the registry push a `PresenceList` to the other people present in the feature, and a pointer
//! frame (kind 2 on channel 0) reaches the tabs on the same page; neither reaches a person who
//! is present only in another feature.

use std::io;
use std::time::{Duration, Instant};

use tungstenite::Message;

use super::Location;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::live::frame::{self, Kind};
use crate::plan_server::tests::support::{connect_ws_as, serve_hosted_with, skip, Socket};
use crate::plan_server::wire::live_presence::{LivePresenceMessage, PresenceCommand};
use crate::plan_server::wire::message::{ClientMessage, PlanMessage};
use crate::plan_server::RunningServer;

const DOC: &str = "product/alpha/index.md";
const KEY: &str = "doc:product/alpha/index.md";
const WITHIN: Duration = Duration::from_secs(2);

/// What a socket saw that this contract cares about.
#[derive(Debug, PartialEq)]
enum Seen {
    List { feature: String, has_ada: bool },
    Pointer,
}

fn open(server: &RunningServer, person: &str) -> Socket {
    let mut socket = connect_ws_as(server, person);
    socket
        .get_mut()
        .set_read_timeout(Some(Duration::from_millis(100)))
        .expect("read timeout");
    socket
}

fn send(socket: &mut Socket, command: PresenceCommand) {
    let text = serde_json::to_string(&ClientMessage::LivePresence(command)).expect("serialise");
    socket.send(Message::text(text)).expect("send a command");
}

fn here(feature: &str, path: &str) -> PresenceCommand {
    PresenceCommand::Here {
        feature: feature.to_owned(),
        location: Location::document(path, false),
        hidden: false,
        input: true,
    }
}

fn classify(message: Message) -> Option<Seen> {
    match message {
        Message::Text(text) => match serde_json::from_str::<PlanMessage>(text.as_str()).ok()? {
            PlanMessage::LivePresence(LivePresenceMessage::PresenceList { feature, entries }) => {
                let listed = serde_json::to_string(&entries).expect("serialise the entries");
                Some(Seen::List {
                    feature,
                    has_ada: listed.contains("\"ada\""),
                })
            }
            _ => None,
        },
        Message::Binary(bytes) => match frame::decode(&bytes)? {
            (Kind::Pointer, 0, _) => Some(Seen::Pointer),
            _ => None,
        },
        _ => None,
    }
}

/// Everything `socket` sees until `until`, stopping early once `done` accepts a frame.
fn watch(socket: &mut Socket, until: Instant, done: impl Fn(&Seen) -> bool) -> Vec<Seen> {
    let mut seen = Vec::new();
    while Instant::now() < until {
        match socket.read() {
            Ok(message) => {
                if let Some(frame) = classify(message) {
                    let stop = done(&frame);
                    seen.push(frame);
                    if stop {
                        break;
                    }
                }
            }
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(other) => panic!("socket failed: {other}"),
        }
    }
    seen
}

fn ada_listed_in_alpha(seen: &Seen) -> bool {
    matches!(seen, Seen::List { feature, has_ada: true } if feature == "alpha")
}

#[test]
fn presence_list_reaches_a_second_socket() {
    if skip("presence_list_reaches_a_second_socket") {
        return;
    }
    let server = serve_hosted_with("ada", &[("bo", FeatureRole::Editor)]);
    let mut bo = open(&server, "bo");
    let mut carl = open(&server, "carl");
    send(&mut bo, here("alpha", DOC));
    send(&mut carl, here("beta", "product/beta/index.md"));
    let mut ada = open(&server, "ada");
    send(&mut ada, here("alpha", DOC));
    send(
        &mut ada,
        PresenceCommand::Anchor {
            id: 5,
            key: KEY.to_owned(),
        },
    );

    let seen = watch(&mut bo, Instant::now() + WITHIN, ada_listed_in_alpha);
    assert!(
        seen.iter().any(ada_listed_in_alpha),
        "bo got no PresenceList for alpha holding ada within 2 s: {seen:?}"
    );
    let pointer = frame::encode(Kind::Pointer, 0, &[0, 5, 0, 7, 0, 0, 0, 0]);
    ada.send(Message::binary(pointer)).expect("send a pointer");
    let seen = watch(&mut bo, Instant::now() + WITHIN, |s| *s == Seen::Pointer);
    assert!(
        seen.contains(&Seen::Pointer),
        "ada's pointer never reached bo: {seen:?}"
    );

    let leaked = watch(&mut carl, Instant::now() + Duration::from_secs(1), |_| {
        false
    });
    assert!(
        !leaked.iter().any(|s| *s == Seen::Pointer
            || matches!(s, Seen::List { feature, .. } if feature == "alpha")),
        "carl, present only in beta, saw alpha's presence: {leaked:?}"
    );
    let _ = server.stop();
}
