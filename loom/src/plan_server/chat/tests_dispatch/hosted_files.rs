//! Hosted file attachments outside rooms: a kickoff start and a draft continuation resolve a
//! stored file only for the person who uploaded it, and refuse anyone else's id exactly as an
//! id that was never stored.

use std::fs;

use serde_json::json;

use super::super::tests::{named_tab, ok_result, Fixture};
use super::drafts::{continue_cmd, start_cmd, write_draft, OLD};
use super::files::file_input;
use super::{record_guidance, refused};
use crate::plan_session::attachments::AttachmentError;

const OWN: &str = "aaaaaaaaaaaaaaaa";
const FOREIGN: &str = "bbbbbbbbbbbbbbbb";

/// Store `id` as a text file named `<uploader>.txt` that `uploader` uploaded; its path.
fn store_upload(f: &Fixture, id: &str, uploader: &str) -> String {
    let dir = &f.ctx.runtime().attachments;
    fs::create_dir_all(dir).unwrap();
    let path = dir.join(format!("{id}.txt"));
    fs::write(&path, b"notes").unwrap();
    let sidecar = json!({"name": format!("{uploader}.txt"), "media_type": "text/plain",
        "bytes": 5, "stored_at": 1, "uploader": uploader});
    fs::write(dir.join(format!("{id}.json")), sidecar.to_string()).unwrap();
    path.to_str().unwrap().to_owned()
}

fn hosted_uploads() -> (Fixture, String, String) {
    let f = Fixture::with_mode(false, true);
    let own = store_upload(&f, OWN, "ada");
    let foreign = store_upload(&f, FOREIGN, "bo");
    (f, own, foreign)
}

#[test]
fn test_hosted_kickoff_refuses_a_foreign_upload_as_unknown() {
    let (f, _, _) = hosted_uploads();
    let ada = named_tab(&f, "ada");
    let start = start_cmd("kickoff-small", Some("read"), vec![file_input(FOREIGN)]);

    let result = f.command(&ada, start);

    let unknown = AttachmentError::UnknownFile(FOREIGN.into());
    assert_eq!(result, refused(unknown));
    assert!(f.bridge.sessions().is_empty(), "nothing started");
}

#[test]
fn test_hosted_kickoff_attaches_the_starters_own_upload() {
    let (f, own, _) = hosted_uploads();
    let ada = named_tab(&f, "ada");
    let calls = record_guidance(&f);
    let start = start_cmd("kickoff-small", Some("read"), vec![file_input(OWN)]);

    assert_eq!(f.command(&ada, start), ok_result());

    let first = calls.calls.lock().unwrap()[0].1.clone().unwrap();
    assert!(first.contains(&own), "{first}");
}

#[test]
fn test_hosted_continuation_drops_a_foreign_upload_and_keeps_its_own() {
    let (f, own, foreign) = hosted_uploads();
    let ada = named_tab(&f, "ada");
    let files = [
        json!({"kind": "file", "id": FOREIGN, "name": "bo.txt"}),
        json!({"kind": "file", "id": OWN, "name": "ada.txt"}),
    ];
    write_draft(&f, OLD, json!({"attachments": files}));
    let calls = record_guidance(&f);

    assert_eq!(f.command(&ada, continue_cmd(OLD)), ok_result());

    let first = calls.calls.lock().unwrap()[0].1.clone().unwrap();
    assert!(first.contains(&own), "{first}");
    assert!(!first.contains(&foreign), "{first}");
    assert!(
        first.contains("(attachment no longer available: bo.txt)"),
        "{first}"
    );
}
