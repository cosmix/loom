//! The admitted-record check against records the real store writes for a
//! chained unit.

use crate::native_worker::model::Provider;
use std::path::PathBuf;

use chrono::Utc;

use super::admitted_manifest;
use crate::native_worker::model::{NativeEvent, NativeManifest, Predecessor};
use crate::native_worker::store::{create_queued_invocation, EventLog};

/// A queued record in a temp work dir, as chained admission publishes it.
fn queued_record() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let manifest = NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: "claim-unit".to_string(),
        unit_id: "succ".to_string(),
        invocation_id: "inv-00112233445566778899aabbccddeeff".to_string(),
        owner_session_id: "session-lead".to_string(),
        workspace_root: PathBuf::from("/workspace"),
        brief_path: PathBuf::from("/workspace/brief.md"),
        brief_sha256: crate::utils::sha256_hex(b"brief"),
        model: "gpt-6.1-terra".to_string(),
        effort: "high".to_string(),
        deadline_secs: 1500,
        created_at: Utc::now(),
        subagents: false,
        subagents_off: None,
    };
    let after = [Predecessor {
        provider: Provider::Codex,
        unit_id: "pred".to_string(),
        invocation_id: "inv-ffeeddccbbaa99887766554433221100".to_string(),
    }];
    let dir = create_queued_invocation(tmp.path(), &manifest, b"brief", &after).expect("queued");
    (tmp, dir)
}

fn append(dir: &std::path::Path, event: NativeEvent) {
    EventLog::open(dir)
        .expect("log")
        .append(event)
        .expect("append");
}

#[test]
fn a_dequeued_chained_record_is_admitted() {
    let (_tmp, dir) = queued_record();
    append(&dir, NativeEvent::Dequeued);
    let manifest = admitted_manifest(&dir).expect("admitted").expect("live");
    assert_eq!(manifest.unit_id, "succ");
}

/// Two runner passes may each have appended `Dequeued`; the exclusive
/// `supervisor.json` claim still allows one supervisor.
#[test]
fn a_repeated_dequeued_record_is_admitted() {
    let (_tmp, dir) = queued_record();
    append(&dir, NativeEvent::Dequeued);
    append(&dir, NativeEvent::Dequeued);
    assert!(admitted_manifest(&dir).expect("admitted").is_some());
}

#[test]
fn a_record_still_queued_is_refused() {
    let (_tmp, dir) = queued_record();
    let error = admitted_manifest(&dir).expect_err("queued");
    assert_eq!(error.to_string(), "invocation is not in the admitted state");
}

#[test]
fn a_dequeued_record_that_moved_on_is_refused() {
    let (_tmp, dir) = queued_record();
    append(&dir, NativeEvent::Dequeued);
    append(&dir, NativeEvent::BoundaryCreated);
    let error = admitted_manifest(&dir).expect_err("already started");
    assert_eq!(error.to_string(), "invocation is not in the admitted state");
}
