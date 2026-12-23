//! Contracts: agy worker usage becomes `loom usage` rows, and the provider
//! selection lets them through.

use super::agy_provider::normalize;
use super::args::ProviderSelection;
use super::native_threads::NativeThreads;
use super::provider_types::{Provider, SourceKind, StageAttributionState};
use super::time_range::TimeRange;
use crate::native_worker::model::{
    NativeEvent, NativeManifest, Provider as WorkerProvider, NATIVE_DEADLINE_SECS,
};
use crate::native_worker::store::{create_invocation, EventLog};
use sha2::{Digest, Sha256};
use std::path::Path;

const STAGE: &str = "s1";
const INVOCATION: &str = "inv-fedcba9876543210fedcba9876543210";

fn seed_agy(work: &Path) {
    let manifest = NativeManifest {
        v: 1,
        stage_id: STAGE.into(),
        unit_id: "docs-pass".into(),
        invocation_id: INVOCATION.into(),
        owner_session_id: "session-1".into(),
        workspace_root: work.to_path_buf(),
        brief_path: work.join("brief.md"),
        brief_sha256: hex::encode(Sha256::digest(b"brief")),
        model: "gemini-helium".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: chrono::Utc::now(),
        provider: WorkerProvider::Agy,
        subagents: false,
        subagents_off: None,
    };
    let dir = create_invocation(work, &manifest, b"brief").expect("agy invocation");
    let mut log = EventLog::open(&dir).expect("open journal");
    log.append(NativeEvent::ThreadStarted {
        thread_id: "37c1f8fb-5be4-4d0e-9a51-0c2f6e1d8b47".into(),
    })
    .expect("thread started");
    log.append(NativeEvent::Usage {
        turn_id: "p1".into(),
        model: "gemini-helium".into(),
        effort: "high".into(),
        input: 100,
        cache_read: 400,
        cache_write: 30,
        output: 50,
        thought: 20,
        child: None,
    })
    .expect("usage");
}

#[test]
fn agy_usage_provider_rows() {
    let tmp = crate::test_private_dirs::private_tempdir();
    seed_agy(tmp.path());
    let now = chrono::Utc::now();
    let range = TimeRange::parse("2000-01-01T00:00:00Z", None, now).expect("range");

    let threads = NativeThreads::load(Some(tmp.path()));
    let (rows, _diagnostics) = normalize(&threads, &range, None);

    assert_eq!(rows.len(), 1, "one row per usage event");
    let row = &rows[0];
    assert_eq!(row.provider, Provider::Agy);
    assert_eq!(row.source_kind, SourceKind::AgyNative);
    let request_id = format!("{INVOCATION}:p1");
    assert_eq!(row.request_id.as_deref(), Some(request_id.as_str()));
    assert_eq!(row.attribution.stage_id.as_deref(), Some(STAGE));
    assert_eq!(row.attribution.stage_state, StageAttributionState::Known);
    let tokens = &row.tokens;
    assert_eq!(tokens.input_tokens, Some(530));
    assert_eq!(tokens.fresh_input_tokens, Some(100));
    assert_eq!(tokens.cache_read_input_tokens, Some(400));
    assert_eq!(tokens.cache_creation_input_tokens, Some(30));
    assert_eq!(
        tokens.output_tokens,
        Some(50),
        "thought stays inside output"
    );
    assert_eq!(tokens.thinking_output_tokens, Some(20));
    assert_eq!(tokens.total_tokens, Some(580));
}

#[test]
fn agy_selection_includes_agy() {
    assert!(ProviderSelection::Agy.includes(Provider::Agy));
    assert!(ProviderSelection::All.includes(Provider::Agy));
    assert!(!ProviderSelection::Agy.includes(Provider::Codex));
    assert!(!ProviderSelection::Codex.includes(Provider::Agy));
}
