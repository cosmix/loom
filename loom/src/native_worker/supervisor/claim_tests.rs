//! The admitted-record check against records the real store writes.

use std::path::PathBuf;

use chrono::Utc;

use super::admitted_manifest;
use crate::native_worker::model::{NativeEvent, NativeManifest, Provider};
use crate::native_worker::store::{create_invocation, EventLog};

/// An admitted record in a temp work dir, as the real store writes it.
fn admitted_record() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::TempDir::new().expect("temp dir");
    let manifest = NativeManifest {
        provider: Provider::Codex,
        v: 1,
        stage_id: "claim-unit".to_string(),
        unit_id: "unit-a".to_string(),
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
    let dir = create_invocation(tmp.path(), &manifest, b"brief").expect("admitted");
    (tmp, dir)
}

fn append(dir: &std::path::Path, event: NativeEvent) {
    EventLog::open(dir)
        .expect("log")
        .append(event)
        .expect("append");
}

#[test]
fn an_admitted_record_awaits_its_supervisor() {
    let (_tmp, dir) = admitted_record();
    let manifest = admitted_manifest(&dir).expect("admitted").expect("live");
    assert_eq!(manifest.unit_id, "unit-a");
}

#[test]
fn a_record_past_admission_is_refused() {
    let (_tmp, dir) = admitted_record();
    append(&dir, NativeEvent::BoundaryCreated);
    let error = admitted_manifest(&dir).expect_err("already started");
    assert_eq!(error.to_string(), "invocation is not in the admitted state");
}
