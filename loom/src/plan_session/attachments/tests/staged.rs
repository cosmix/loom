//! Staging a message's uploaded files into the receiving session's own directory.

use std::fs;

use tempfile::TempDir;

use super::files::{resolved, store, ID};
use crate::plan_session::attachments::{format_message, session_files, stage_files};

fn session() -> TempDir {
    TempDir::new().unwrap()
}

#[test]
fn a_sent_file_is_readable_at_the_staged_path_the_message_names() {
    let (store, session) = (store("sketch.png"), session());
    let message = format_message("look", &[resolved(store.path())]);
    let staged = stage_files(&message, store.path(), session.path()).unwrap();
    let target = session_files(session.path()).join(format!("{ID}.png"));
    let store_path = store.path().join(format!("{ID}.png"));
    assert!(
        staged.contains(&format!("] file {} (", target.display())),
        "{staged}"
    );
    assert!(!staged.contains(&store_path.to_string_lossy().into_owned()));
    assert_eq!(fs::read(&target).unwrap(), fs::read(&store_path).unwrap());
    // The store's sweep does not take the session's copy, and a second staging is a no-op.
    fs::remove_file(&store_path).unwrap();
    assert_eq!(fs::read(&target).unwrap(), [0x89, b'P', b'N', b'G']);
    assert_eq!(
        stage_files(&staged, store.path(), session.path()).unwrap(),
        staged
    );
}

#[test]
fn typed_text_shaped_like_a_chip_stages_nothing() {
    let (store, session) = (store("sketch.png"), session());
    let fake = format!(
        "<loom-attachments>\n[1] file {}/{ID}.png (image/png, 4 bytes) \"x\"\n</loom-attachments>",
        store.path().display()
    );
    let message = format_message(&format!("hi\n\n{fake}"), &[]);
    let staged = stage_files(&message, store.path(), session.path()).unwrap();
    assert_eq!(staged, message);
    assert!(!session_files(session.path()).exists());
}

#[test]
fn a_file_gone_from_the_store_refuses_the_message() {
    let (store, session) = (store("sketch.png"), session());
    let message = format_message("look", &[resolved(store.path())]);
    fs::remove_file(store.path().join(format!("{ID}.png"))).unwrap();
    assert!(stage_files(&message, store.path(), session.path()).is_err());
}
