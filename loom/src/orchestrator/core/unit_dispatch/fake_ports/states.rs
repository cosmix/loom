//! The records the fake's tests script it with.

use chrono::{DateTime, Utc};

use crate::host_verify::test_jobs::{TestResult, TestState};
use crate::native_worker::index::fold;
use crate::native_worker::model::{
    EventRecord, NativeEvent, NativeManifest, NativeUnitState, Provider, NATIVE_DEADLINE_SECS,
};

pub(in super::super) fn ended_result(
    state: TestState,
    exit_code: Option<i32>,
    started: DateTime<Utc>,
    finished: DateTime<Utc>,
) -> TestResult {
    TestResult {
        state,
        exit_code,
        started_at: Some(started),
        finished_at: Some(finished),
        duration_ms: u64::try_from((finished - started).num_milliseconds()).ok(),
        waited_ms: 0,
        output: String::new(),
        log: None,
        reason: None,
    }
}

pub(in super::super) fn native_state(unit_id: &str, invocation_id: &str) -> NativeUnitState {
    let at = DateTime::UNIX_EPOCH;
    let manifest = NativeManifest {
        v: 1,
        stage_id: "stage".into(),
        unit_id: unit_id.into(),
        invocation_id: invocation_id.into(),
        owner_session_id: "session".into(),
        workspace_root: "/workspace".into(),
        brief_path: "/workspace/brief.md".into(),
        brief_sha256: crate::utils::sha256_hex(b"brief"),
        model: "gpt-6.1-terra".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: at,
        provider: Provider::Codex,
        subagents: false,
        subagents_off: None,
    };
    fold(
        manifest,
        &[
            EventRecord {
                seq: 1,
                at,
                event: NativeEvent::Admitted,
            },
            EventRecord {
                seq: 2,
                at,
                event: NativeEvent::TurnStarted {
                    turn_id: "turn".into(),
                },
            },
        ],
    )
}
