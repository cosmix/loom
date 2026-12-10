//! Contracts of the solo planner's chat store: its own file under the runtime directory, never
//! the hosted store, never through a symlink, and kept across a reopen.

use std::path::Path;

use super::{schema, solo, Records};
use crate::plan_server::collab::rooms::records::{chat, insert_chat, NewChat};
use crate::plan_server::hosted::identity::PersonId;

fn new_chat(id: &str, started_by: &str, start_client_id: &str) -> NewChat {
    NewChat {
        id: id.to_string(),
        feature: "alpha".to_string(),
        plan: None,
        name: "Planning".to_string(),
        offer: None,
        started_by: PersonId(started_by.to_string()),
        started_at: "2026-12-05T10:00:00Z".to_string(),
        start_client_id: Some(start_client_id.to_string()),
    }
}

fn insert(records: &Records, id: &str, by: &str) {
    records
        .write(|tx| insert_chat(tx, &new_chat(id, by, id)))
        .expect("insert chat");
}

fn chat_count(records: &Records) -> i64 {
    records
        .read(|db| db.query_row("SELECT COUNT(*) FROM chats", [], |row| row.get(0)))
        .expect("count chats")
}

fn has_chat(records: &Records, id: &str) -> bool {
    records
        .read(|db| chat(db, id))
        .expect("read chat")
        .is_some()
}

fn hosted(dir: &Path) -> Records {
    Records::open(dir, &schema::all_parts()).expect("open the hosted store")
}

#[test]
fn the_solo_store_is_its_own_file() {
    let runtime = tempfile::tempdir().expect("runtime dir");
    let dir = runtime.path();
    insert(&hosted(dir), "hosted-chat", "ada");

    let store = solo::open(dir).expect("open the solo store");
    assert!(
        dir.join("solo/records.sqlite").is_file(),
        "the solo store lives in <runtime>/solo/records.sqlite"
    );
    assert_eq!(chat_count(&store), 0, "the solo store holds no hosted chat");
    insert(&store, "solo-chat", "local");
    drop(store);

    let reopened = hosted(dir);
    assert!(
        !has_chat(&reopened, "solo-chat"),
        "a solo chat must not reach the hosted store"
    );
    assert!(
        has_chat(&reopened, "hosted-chat"),
        "the hosted store keeps its own row"
    );
}

#[test]
fn the_solo_store_refuses_a_symlinked_directory() {
    let runtime = tempfile::tempdir().expect("runtime dir");
    let elsewhere = tempfile::tempdir().expect("link target");
    std::os::unix::fs::symlink(elsewhere.path(), runtime.path().join("solo"))
        .expect("link the solo entry");

    assert!(
        solo::open(runtime.path()).is_err(),
        "a symlinked solo entry is refused"
    );
    let entries = std::fs::read_dir(elsewhere.path())
        .expect("read link target")
        .count();
    assert_eq!(entries, 0, "nothing is created behind the link");
}

#[test]
fn a_solo_chat_survives_a_reopen() {
    let runtime = tempfile::tempdir().expect("runtime dir");
    let store = solo::open(runtime.path()).expect("open the solo store");
    insert(&store, "kept", "local");
    drop(store);

    let store = solo::open(runtime.path()).expect("reopen the solo store");
    let row = store
        .read(|db| chat(db, "kept"))
        .expect("read chat")
        .expect("the chat survives a reopen");
    assert_eq!(row.id, "kept");
    assert_eq!(row.feature, "alpha");
    assert_eq!(row.started_by, PersonId("local".to_string()));
}
