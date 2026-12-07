//! Contracts for the hosted planner review of presence: a follower moves with the person it
//! follows when that person changes feature, but only into a feature the follower may see; a tab
//! that arrives on a document receives the last pointer a sharing person left there; and six
//! people present at once get hues far enough apart to tell apart.

use std::io;
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use tungstenite::Message;

use super::colours::{self, Colour};
use super::deliver;
use super::tests::{person, registry};
use super::Location;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::hosted::config::HostedConfig;
use crate::plan_server::hosted::identity::Person;
use crate::plan_server::ids::{BrowserId, ConnCtx, ConnId, PublicId};
use crate::plan_server::live::frame::{self, Kind};
use crate::plan_server::tests::support::{
    connect_ws_as, get_as, post_as, project, serve_hosted, serve_hosted_with, skip, status, Socket,
};
use crate::plan_server::wire::live_presence::{LivePresenceMessage, PresenceCommand};
use crate::plan_server::wire::message::{ClientMessage, PlanMessage};
use crate::plan_server::RunningServer;

const ALPHA_DOC: &str = "product/alpha/index.md";
const KEY: &str = "doc:product/alpha/index.md";
const WITHIN: Duration = Duration::from_secs(3);
const SETTLE: Duration = Duration::from_millis(500);

/// A frame a socket saw: a presence message, or the stamped payload of a pointer frame.
#[derive(Debug)]
enum Seen {
    Presence(LivePresenceMessage),
    Pointer(Vec<u8>),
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

fn here(feature: &str, location: Location) -> PresenceCommand {
    PresenceCommand::Here {
        feature: feature.to_owned(),
        location,
        hidden: false,
        input: true,
    }
}

fn alpha_doc() -> Location {
    Location::document(ALPHA_DOC, false)
}

fn classify(message: Message) -> Option<Seen> {
    match message {
        Message::Text(text) => match serde_json::from_str::<PlanMessage>(text.as_str()).ok()? {
            PlanMessage::LivePresence(message) => Some(Seen::Presence(message)),
            _ => None,
        },
        Message::Binary(bytes) => match frame::decode(&bytes)? {
            (Kind::Pointer, 0, stamped) => Some(Seen::Pointer(stamped.to_vec())),
            _ => None,
        },
        _ => None,
    }
}

/// Everything `socket` sees for `within`, stopping early once `done` accepts a frame.
fn watch(socket: &mut Socket, within: Duration, done: impl Fn(&Seen) -> bool) -> Vec<Seen> {
    let until = Instant::now() + within;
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

/// The slot of `person` in a `PresenceList` for alpha, when `seen` is one that lists them.
fn alpha_slot(seen: &Seen, person: &str) -> Option<u16> {
    match seen {
        Seen::Presence(LivePresenceMessage::PresenceList { feature, entries })
            if feature == "alpha" =>
        {
            entries
                .iter()
                .find(|entry| entry.person == person)
                .map(|entry| entry.slot)
        }
        _ => None,
    }
}

fn is_message(seen: &Seen, wanted: &LivePresenceMessage) -> bool {
    matches!(seen, Seen::Presence(message) if message == wanted)
}

fn grant(server: &RunningServer, person: &str, feature: &str) {
    let body = json!({ "feature": feature, "who": person, "role": FeatureRole::Editor });
    let response = post_as(
        server,
        "owner",
        "/api/roles/set",
        "application/json",
        &body.to_string(),
    );
    assert_eq!(
        status(&response),
        200,
        "grant {person} on {feature}: {response}"
    );
    let signed_in = get_as(server, person, "/api/server");
    assert_eq!(status(&signed_in), 200, "sign in as {person}: {signed_in}");
}

/// Ada follows Bo in alpha, then Bo's tab reports itself in beta. Returns Ada's socket and Bo's.
fn bo_moves_to_beta_while_followed(server: &RunningServer) -> (Socket, Socket) {
    let mut bo = open(server, "bo");
    send(&mut bo, here("alpha", alpha_doc()));
    let mut ada = open(server, "ada");
    send(&mut ada, here("alpha", alpha_doc()));
    let seen = watch(&mut ada, WITHIN, |s| alpha_slot(s, "bo").is_some());
    assert!(
        seen.iter().any(|s| alpha_slot(s, "bo").is_some()),
        "ada never saw bo in alpha: {seen:?}"
    );

    send(
        &mut ada,
        PresenceCommand::Follow {
            target: Some("bo".to_owned()),
        },
    );
    let following = LivePresenceMessage::Follow {
        feature: "alpha".to_owned(),
        target: Some("bo".to_owned()),
    };
    let seen = watch(&mut ada, WITHIN, |s| is_message(s, &following));
    assert!(
        seen.iter().any(|s| is_message(s, &following)),
        "ada never followed bo: {seen:?}"
    );

    send(&mut bo, here("beta", Location::page("Overview")));
    (ada, bo)
}

#[test]
fn test_follower_receives_follow_moved_when_target_changes_feature() {
    if skip("test_follower_receives_follow_moved_when_target_changes_feature") {
        return;
    }
    let server = serve_hosted_with(
        "owner",
        &[("ada", FeatureRole::Editor), ("bo", FeatureRole::Editor)],
    );
    let (mut ada, _bo) = bo_moves_to_beta_while_followed(&server);

    let moved = LivePresenceMessage::FollowMoved {
        feature: "alpha".to_owned(),
        target: "bo".to_owned(),
        to_feature: "beta".to_owned(),
    };
    let seen = watch(&mut ada, WITHIN, |s| is_message(s, &moved));
    assert!(
        seen.iter().any(|s| is_message(s, &moved)),
        "ada was not moved to beta with bo within {WITHIN:?}: {seen:?}"
    );
    let _ = server.stop();
}

/// A hosted server whose project has only alpha. A signed-in person is a viewer of every feature
/// the planner shows, so the feature Ada may not see is one the server does not show her: beta.
fn serve_alpha_only() -> RunningServer {
    let project = project();
    let dir = project.path().join("doc/product/alpha");
    std::fs::create_dir_all(&dir).expect("create alpha");
    std::fs::write(dir.join("index.md"), "# alpha\n").expect("write alpha's vision");
    let mut config = HostedConfig::for_tests(project.path().to_path_buf());
    config.runtime_dir = Some(project.path().join("runtime"));
    config.superowners = vec!["owner".to_owned()];
    let server = serve_hosted(config);
    server.ctx.services().keep(Arc::new(project));
    server
}

/// What a tab of `name` on `server` receives: the hub delivers only to a signed-in connection.
fn tab_of(server: &RunningServer, conn: ConnId, name: &str) -> mpsc::Receiver<Arc<String>> {
    let signed_in = Person {
        id: person(name),
        display_name: name.to_owned(),
        email: None,
        avatar: None,
        groups: Vec::new(),
    };
    server.ctx.hub().register(&ConnCtx {
        id: conn,
        person: Some(Arc::new(signed_in)),
        sign_out_url: None,
        browser: BrowserId::mint().expect("browser id"),
        public_id: PublicId::mint(),
    })
}

/// Ada, granted only alpha, follows Bo there; Bo's tab reports itself in beta. The move goes out
/// through the server's own access check and hub, as the presence service sends it.
#[test]
fn test_follow_move_without_access_ends_follow_and_names_no_feature() {
    if skip("test_follow_move_without_access_ends_follow_and_names_no_feature") {
        return;
    }
    let server = serve_alpha_only();
    grant(&server, "ada", "alpha");
    let (ada, bo) = (ConnId(1), ConnId(2));
    let inbox = tab_of(&server, ada, "ada");
    let (registry, _) = registry();
    registry.join(bo, &person("bo"), "alpha", alpha_doc());
    registry.join(ada, &person("ada"), "alpha", alpha_doc());
    assert_eq!(registry.follow(ada, &person("bo")), Some(person("bo")));
    registry.take_follow_notices();

    let moved = registry.here(
        bo,
        &person("bo"),
        "beta",
        Location::page("Overview"),
        false,
        true,
    );
    deliver::send_follow_moves(&server.ctx, moved.follows);
    let seen: Vec<String> = inbox.try_iter().map(|text| text.to_string()).collect();
    let leaked: Vec<_> = seen.iter().filter(|text| text.contains("beta")).collect();
    assert!(
        leaked.is_empty(),
        "ada, who cannot see beta, was told of it: {leaked:?}"
    );
    let ended = PlanMessage::LivePresence(LivePresenceMessage::Follow {
        feature: "alpha".to_owned(),
        target: None,
    });
    assert!(
        seen.iter()
            .any(|text| serde_json::from_str::<PlanMessage>(text).ok() == Some(ended.clone())),
        "ada's follow of bo did not end when bo left for beta: {seen:?}"
    );
    let _ = server.stop();
}

#[test]
fn test_late_arrival_receives_last_shared_pointer() {
    if skip("test_late_arrival_receives_last_shared_pointer") {
        return;
    }
    let grants = [
        ("ada", FeatureRole::Editor),
        ("bo", FeatureRole::Editor),
        ("cy", FeatureRole::Editor),
    ];
    let server = serve_hosted_with("owner", &grants);
    let mut bo = open(&server, "bo");
    send(&mut bo, here("alpha", alpha_doc()));
    let seen = watch(&mut bo, WITHIN, |s| alpha_slot(s, "bo").is_some());
    let slot = seen
        .iter()
        .find_map(|s| alpha_slot(s, "bo"))
        .expect("bo's slot in alpha");
    send(
        &mut bo,
        PresenceCommand::Anchor {
            id: 5,
            key: KEY.to_owned(),
        },
    );
    let pointer = frame::encode(Kind::Pointer, 0, &[0, 5, 0, 7, 0, 0, 0, 0]);
    bo.send(Message::binary(pointer)).expect("send a pointer");
    thread::sleep(SETTLE);

    let mut ada = open(&server, "ada");
    send(&mut ada, here("alpha", alpha_doc()));
    let from_bo =
        |s: &Seen| matches!(s, Seen::Pointer(stamped) if stamped[..2] == slot.to_le_bytes());
    let seen = watch(&mut ada, WITHIN, from_bo);
    assert!(
        seen.iter().any(from_bo),
        "ada arrived and saw no pointer from bo's slot {slot}: {seen:?}"
    );

    send(&mut bo, PresenceCommand::SharePointer { on: false });
    thread::sleep(SETTLE);
    let mut cy = open(&server, "cy");
    send(&mut cy, here("alpha", alpha_doc()));
    let seen = watch(&mut cy, WITHIN, |_| false);
    assert!(
        !seen.iter().any(|s| matches!(s, Seen::Pointer(_))),
        "cy saw a pointer bo had stopped sharing: {seen:?}"
    );
    let _ = server.stop();
}

#[test]
fn test_six_people_colours_are_pairwise_distinct_and_clear_of_claude() {
    let mut present: Vec<Colour> = Vec::new();
    for n in 1..=6 {
        let colour = colours::assign(&present, &format!("p{n}"));
        // Colours are apart in OKLab, not by hue alone: two near hues at opposite lightness and
        // chroma steps are far apart.
        for taken in present.iter().chain([&colours::CLAUDE]) {
            let apart = colours::distance(colour, *taken);
            assert!(
                apart >= colours::MIN_DISTANCE,
                "p{n} ({colour:?}) is only {apart} from {taken:?}"
            );
        }
        present.push(colour);
    }
}
