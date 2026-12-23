//! Contracts: agy worker tokens reach the live flow and the plan totals, and
//! only once the worker's session id is recorded.

use crate::native_worker::model::{NativeEvent, NativeManifest, Provider, NATIVE_DEADLINE_SECS};
use crate::native_worker::store::{create_invocation, EventLog};
use crate::tokens::model::{AgentKind, TokenUsage};
use crate::tokens::plan_totals::plan_tokens;
use crate::tokens::tests_fixture::{agents_of, stage, unix_now, Fixture, SESSION_UUID};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const STAGE: &str = "stage";
const UNIT: &str = "docs-pass";
const SESSION: &str = "37c1f8fb-5be4-4d0e-9a51-0c2f6e1d8b47";

fn fixture() -> Fixture {
    let fx = Fixture::new();
    fx.add_session(STAGE, SESSION_UUID, "");
    fx
}

fn seed_agy(fx: &Fixture) -> PathBuf {
    let work = &fx.work_root;
    let manifest = NativeManifest {
        v: 1,
        stage_id: STAGE.into(),
        unit_id: UNIT.into(),
        invocation_id: "inv-fedcba9876543210fedcba9876543210".into(),
        owner_session_id: "session-1".into(),
        workspace_root: work.clone(),
        brief_path: work.join("brief.md"),
        brief_sha256: hex::encode(Sha256::digest(b"brief")),
        model: "gemini-helium".into(),
        effort: "high".into(),
        deadline_secs: NATIVE_DEADLINE_SECS,
        created_at: chrono::Utc::now(),
        provider: Provider::Agy,
        subagents: false,
        subagents_off: None,
    };
    create_invocation(work, &manifest, b"brief").expect("agy invocation")
}

fn append(dir: &Path, event: NativeEvent) {
    EventLog::open(dir)
        .expect("open journal")
        .append(event)
        .expect("append event");
}

fn usage_event(turn: &str) -> NativeEvent {
    NativeEvent::Usage {
        turn_id: turn.into(),
        model: "gemini-helium".into(),
        effort: "high".into(),
        input: 100,
        cache_read: 0,
        cache_write: 0,
        output: 10,
        thought: 0,
        child: None,
    }
}

fn expected_total() -> TokenUsage {
    TokenUsage {
        input: 200,
        cache_write: 0,
        cache_read: 0,
        output: 20,
    }
}

#[test]
fn agy_worker_tokens_reach_the_flow() {
    let fx = fixture();
    let dir = seed_agy(&fx);
    append(
        &dir,
        NativeEvent::ThreadStarted {
            thread_id: SESSION.into(),
        },
    );
    append(&dir, usage_event("p1"));
    append(&dir, usage_event("p2"));
    let now = unix_now() + 1;

    for flow in [fx.scan(now), fx.scan(now + 5)] {
        let agents = agents_of(stage(&flow, STAGE), AgentKind::Agy);
        assert_eq!(agents.len(), 1, "one agy agent: {agents:?}");
        let agent = agents[0];
        assert!(
            agent.id.starts_with(&format!("agy-{}", &SESSION[..8])),
            "{}",
            agent.id
        );
        assert_eq!(agent.unit_id.as_deref(), Some(UNIT));
        assert_eq!(
            agent.total,
            expected_total(),
            "each usage event counted once"
        );
    }

    let ids: BTreeSet<String> = [STAGE.to_string()].into_iter().collect();
    let tokens = plan_tokens(&fx.work_root, &ids).expect("plan tokens");
    let row = tokens
        .models
        .iter()
        .find(|row| row.lane == "agy" && row.model == "gemini-helium")
        .unwrap_or_else(|| panic!("no agy model row: {:?}", tokens.models));
    assert_eq!(row.tokens, expected_total());
    let working = tokens.working.expect("a working history");
    assert!(
        working.counts.agy.iter().any(|count| *count > 0),
        "agy column: {:?}",
        working.counts
    );
}

#[test]
fn agy_session_required_for_a_lane() {
    let fx = fixture();
    let dir = seed_agy(&fx);
    append(&dir, usage_event("p1"));

    let flow = fx.scan(unix_now() + 1);

    let agy: Vec<_> = flow
        .stages
        .iter()
        .flat_map(|stage| agents_of(stage, AgentKind::Agy))
        .collect();
    assert!(agy.is_empty(), "no agy agent before its session: {agy:?}");
}
