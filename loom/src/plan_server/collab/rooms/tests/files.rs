//! Room file intake while Claude is in the room: an editor uploads, a viewer or a person with
//! no role cannot, and a delivered file reaches Claude by path while no browser, and no
//! recorded turn, ever carries that path.

use serde_json::json;

use super::harness::{Fixture, Tab};
use super::room;
use crate::plan_server::collab::rooms::records;
use crate::plan_server::collab::rooms::test_host::until;
use crate::plan_server::collab::rooms::test_upload::{upload, uploaded};
use crate::plan_session::attachments::session_files;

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
fn test_an_editor_uploads_while_another_persons_kickoff_runs_beside_a_room() {
    let f = Fixture::new();
    room(&f.ctx, "alpha", "room");
    f.role("ada", "editor");
    f.role("bo", "editor");
    let ada = Tab::new(&f.ctx, "ada");
    ada.open(&f.ctx, "room");
    f.working(&ada, "room");
    uploaded(&f.ctx, "bo");
    // The admin's kickoff is a running non-room session bo may not address.
    Tab::new(&f.ctx, "admin").send(
        &f.ctx,
        json!({"command":"start","client_id":"k1","offer":"kickoff-small",
               "feature":null,"plan":null,"text":"read","attachments":[]}),
    );
    until(|| f.bridge.sessions().len() >= 2);
    uploaded(&f.ctx, "bo");
}

#[test]
#[serial_test::serial]
fn test_a_delivered_room_file_is_staged_for_its_session_and_never_shows_its_path() {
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
    // Every upload path, the store's and a session's staged copy, lies under the runtime dir.
    let dir = f.ctx.runtime().dir.to_string_lossy().into_owned();
    let store = f.ctx.runtime().attachments.to_string_lossy().into_owned();
    let staged = session_files(&f.ctx.runtime().sessions.join(&session));
    ada.send(
        &f.ctx,
        json!({"command":"post","chat":"room","feature":"alpha","client_id":"file",
            "text":"read this","to_claude":true,
            "attachments":[{"kind":"file","id":id,"name":"notes.txt"}]}),
    );
    f.event(&session, "Stop", json!({}));
    until(|| pasted(&f, &id).is_some());
    let paste = pasted(&f, &id).unwrap();
    let file = staged.join(format!("{id}.txt"));
    assert!(
        paste.contains(&file.to_string_lossy().into_owned()) && !paste.contains(&store),
        "Claude reads the session's own copy by path: {paste}"
    );
    assert_eq!(std::fs::read(&file).unwrap(), b"notes\n");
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

/// The text pasted into the host's terminal that names the upload `id`, once one is.
fn pasted(f: &Fixture, id: &str) -> Option<String> {
    f.host
        .0
        .lock()
        .unwrap()
        .iter()
        .find(|t| t.contains(id))
        .cloned()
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
