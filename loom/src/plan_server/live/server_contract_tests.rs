//! Contracts for the live service in a running hosted planner: `live::install` starts the writer
//! and the disk merger, and `POST /api/live/return` merges an offline draft into the open
//! document once, behind the edit right and the size limit.
//!
//! A socket opens a document with `{"type":"live","command":"open","path":...}`; the server
//! answers `{"type":"live","event":"opened","channel":...}` followed by a kind 0 binary frame on
//! that channel holding the sync step 2. Edits travel as kind 0 frames holding
//! `SyncMessage::Update`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tungstenite::Message;
use yrs::sync::SyncMessage;
use yrs::updates::decoder::Decode;
use yrs::updates::encoder::Encode;
use yrs::{ClientID, Doc, GetString, OffsetKind, Options, ReadTxn, Text, Transact, Update};

use crate::plan_server::files::doc::MAX_EDIT_BYTES;
use crate::plan_server::hosted::access::FeatureRole;
use crate::plan_server::live::frame::{self, Kind};
use crate::plan_server::tests::support::{
    body, connect_ws_as, post_as, serve_hosted_with, skip, status, Socket,
};
use crate::plan_server::RunningServer;
use crate::planning::sections::normalized_hash;

const PATH: &str = "product/alpha/index.md";

fn on_disk(server: &RunningServer) -> PathBuf {
    server.ctx.root().join("doc").join(PATH)
}

fn eventually<T>(what: &str, probe: impl Fn() -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(value) = probe() {
            return value;
        }
        assert!(Instant::now() < deadline, "within 5 s: {what}");
        thread::sleep(Duration::from_millis(20));
    }
}

/// One tab: its socket, the opened channel and its UTF-16 copy of the document.
struct Tab {
    socket: Socket,
    channel: u16,
    doc: Doc,
}

impl Tab {
    fn open(server: &RunningServer, person: &str, client: u64) -> Tab {
        let mut socket = connect_ws_as(server, person);
        socket
            .get_mut()
            .set_read_timeout(Some(Duration::from_millis(200)))
            .expect("read timeout");
        let open = json!({"type": "live", "command": "open", "path": PATH});
        socket
            .send(Message::text(open.to_string()))
            .expect("send open");
        let doc = Doc::with_options(Options {
            client_id: ClientID::new(client),
            offset_kind: OffsetKind::Utf16,
            ..Default::default()
        });
        let mut tab = Tab {
            socket,
            channel: 0,
            doc,
        };
        tab.channel = eventually_frame(&mut tab.socket, "the opened reply", |message| {
            let Message::Text(text) = message else {
                return None;
            };
            let value: Value = serde_json::from_str(text.as_str()).ok()?;
            (value["type"] == "live" && value["event"] == "opened")
                .then(|| value["channel"].as_u64().expect("channel") as u16)
        });
        let channel = tab.channel;
        let step2 = eventually_frame(&mut tab.socket, "the sync step 2", |message| {
            sync_payload(message, channel)
        });
        apply(&tab.doc, &step2);
        tab
    }

    fn insert(&mut self, at: u32, chunk: &str) {
        let before = self.doc.transact().state_vector();
        let text = self.doc.get_or_insert_text("text");
        text.insert(&mut self.doc.transact_mut(), at, chunk);
        let update = self.doc.transact().encode_diff_v1(&before);
        let bytes = frame::encode(
            Kind::Sync,
            self.channel,
            &SyncMessage::Update(update).encode_v1(),
        );
        self.socket
            .send(Message::binary(bytes))
            .expect("send the update");
    }
}

fn apply(doc: &Doc, update: &[u8]) {
    let update = Update::decode_v1(update).expect("decode a yrs update");
    doc.transact_mut()
        .apply_update(update)
        .expect("apply the update");
}

fn text_of(doc: &Doc) -> String {
    let text = doc.get_or_insert_text("text");
    let txn = doc.transact();
    text.get_string(&txn)
}

/// The update a kind 0 frame on `channel` carries.
fn sync_payload(message: Message, channel: u16) -> Option<Vec<u8>> {
    let Message::Binary(bytes) = message else {
        return None;
    };
    let (Kind::Sync, on, payload) = frame::decode(&bytes)? else {
        return None;
    };
    match SyncMessage::decode_v1(payload).ok()? {
        SyncMessage::SyncStep2(update) | SyncMessage::Update(update) if on == channel => {
            Some(update)
        }
        _ => None,
    }
}

/// Read frames for up to 5 s until `pick` accepts one.
fn eventually_frame<T>(
    socket: &mut Socket,
    what: &str,
    mut pick: impl FnMut(Message) -> Option<T>,
) -> T {
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline {
        match socket.read() {
            Ok(message) => {
                if let Some(value) = pick(message) {
                    return value;
                }
            }
            Err(tungstenite::Error::Io(e))
                if matches!(
                    e.kind(),
                    io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
                ) => {}
            Err(other) => panic!("socket failed while waiting for {what}: {other}"),
        }
    }
    panic!("within 5 s: {what}");
}

#[test]
fn live_service_writes_and_merges_in_a_running_server() {
    if skip("live_service_writes_and_merges_in_a_running_server") {
        return;
    }
    let server = serve_hosted_with("ada", &[]);
    let file = on_disk(&server);
    let mut tab = Tab::open(&server, "ada", 7001);
    tab.insert(0, "LIVE ");
    eventually("the edit reaches the file", || {
        fs::read_to_string(&file)
            .ok()
            .filter(|text| text.starts_with("LIVE "))
    });

    let mut text = fs::read_to_string(&file).expect("read the file");
    text.push_str("DISK ");
    fs::write(&file, text).expect("append to the file");
    let Tab {
        socket,
        channel,
        doc,
    } = &mut tab;
    let channel = *channel;
    eventually_frame(socket, "the disk change reaches the tab", |message| {
        apply(doc, &sync_payload(message, channel)?);
        text_of(doc).ends_with("DISK ").then_some(())
    });
    let _ = server.stop();
}

fn return_body(draft: &str, base: &str, text: &str) -> String {
    json!({
        "draft_id": draft,
        "path": PATH,
        "base_hash": normalized_hash(base),
        "base_text": base,
        "text": text,
    })
    .to_string()
}

fn post_return(server: &RunningServer, person: &str, body: &str) -> String {
    post_as(server, person, "/api/live/return", "application/json", body)
}

/// bo opens the document and types "B" at its start; returns when the server has the edit.
fn bo_types(server: &RunningServer) -> Tab {
    let mut tab = Tab::open(server, "bo", 7002);
    tab.insert(0, "B");
    let live = server
        .ctx
        .services()
        .live()
        .expect("hosted mode has live documents");
    eventually("bo's edit is live", || {
        live.docs
            .text(Path::new(PATH))
            .filter(|text| text.starts_with("Bone"))
    });
    tab
}

#[test]
fn offline_return_merges_into_the_open_document() {
    if skip("offline_return_merges_into_the_open_document") {
        return;
    }
    let grants = [("bo", FeatureRole::Editor), ("carl", FeatureRole::Viewer)];
    let server = serve_hosted_with("ada", &grants);
    let file = on_disk(&server);
    let base = "one two three\n";
    fs::write(&file, base).expect("seed the document");
    let _bo = bo_types(&server);

    let draft = return_body("d1", base, "one TWO three\n");
    let first = post_return(&server, "ada", &draft);
    assert_eq!(status(&first), 200, "{first}");
    let answer: Value = serde_json::from_str(body(&first)).expect("JSON answer");
    assert_eq!(answer["overlaps"], json!([]), "{first}");
    let merged = "Bone TWO three\n";
    eventually("the merged text reaches the file", || {
        (fs::read_to_string(&file).ok()? == merged).then_some(())
    });

    let again = post_return(&server, "ada", &draft);
    assert_eq!(status(&again), 200, "{again}");
    assert_eq!(
        body(&again),
        body(&first),
        "a retried draft answers differently"
    );
    let viewer = post_return(&server, "carl", &return_body("d3", base, "carl was here\n"));
    assert_eq!(status(&viewer), 403, "{viewer}");
    let huge = "x".repeat(MAX_EDIT_BYTES + 1);
    let large = post_return(&server, "ada", &return_body("d4", base, &huge));
    assert_eq!(status(&large), 409, "{}", &large[..large.len().min(300)]);

    thread::sleep(Duration::from_millis(2500));
    assert_eq!(
        fs::read_to_string(&file).expect("read"),
        merged,
        "a refused or repeated post changed the file"
    );
    let live = server.ctx.services().live().expect("live");
    assert_eq!(live.docs.text(Path::new(PATH)).as_deref(), Some(merged));
    let _ = server.stop();
}
