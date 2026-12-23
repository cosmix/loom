use super::{agy_source, AGY_PREFIX};
use crate::native_worker::index::{jobs_in, load_stage, NativeJob};
use crate::native_worker::model::{NativeEvent, Provider};
use crate::native_worker::store::EventLog;
use crate::tokens::model::{AgentKind, TokenFlow, TokenUsage};
use crate::tokens::tests_fixture::{agents_of, stage, unix_now, Fixture, SESSION_UUID, THREAD_ID};
use std::fs;

const STAGE: &str = "stage";
const SESSION: &str = "37c1f8fb-5be4-4d0e-9a51-0c2f6e1d8b47";

fn jobs(fx: &Fixture) -> Vec<NativeJob> {
    jobs_in(&load_stage(&fx.work_root, STAGE))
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

#[test]
fn a_started_agy_invocation_gives_one_source_on_its_journal() {
    let fx = Fixture::new();
    let dir = fx.add_agy_invocation(STAGE, Some(SESSION));
    let jobs = jobs(&fx);
    assert_eq!(jobs.len(), 1);

    let source = agy_source(STAGE, &jobs[0], &fx.work_root).expect("a source");

    assert_eq!(source.key, format!("{AGY_PREFIX}{SESSION}"));
    assert_eq!(source.kind, AgentKind::Agy);
    assert_eq!(source.path, dir.join("events.jsonl").to_string_lossy());
    let unit = source.unit.expect("the unit");
    assert_eq!(
        (
            unit.unit_id.as_str(),
            unit.model.as_str(),
            unit.effort.as_str()
        ),
        ("docs-pass", "gemini-helium", "high")
    );
}

#[test]
fn an_invocation_without_a_session_gives_no_source() {
    let fx = Fixture::new();
    fx.add_agy_invocation(STAGE, None);
    assert!(agy_source(STAGE, &jobs(&fx)[0], &fx.work_root).is_none());
}

#[test]
fn an_unsafe_session_id_gives_no_source() {
    let fx = Fixture::new();
    fx.add_agy_invocation(STAGE, Some("../escape"));
    assert!(agy_source(STAGE, &jobs(&fx)[0], &fx.work_root).is_none());
}

#[test]
fn a_codex_invocation_gives_no_agy_source() {
    let fx = Fixture::new();
    fx.add_codex_thread(STAGE, THREAD_ID);
    let jobs = jobs(&fx);
    assert_eq!(jobs[0].provider, Provider::Codex);
    assert!(agy_source(STAGE, &jobs[0], &fx.work_root).is_none());
}

#[test]
fn a_journal_rewritten_after_a_repair_is_not_counted_twice() {
    let fx = Fixture::new();
    fx.add_session(STAGE, SESSION_UUID, "");
    let dir = fx.add_agy_invocation(STAGE, Some(SESSION));
    let mut log = EventLog::open(&dir).expect("open journal");
    log.append(usage_event("p1")).expect("append p1");
    log.append(usage_event("p2")).expect("append p2");
    let now = unix_now() + 1;
    let total = |flow: TokenFlow| agents_of(stage(&flow, STAGE), AgentKind::Agy)[0].total;
    let both = TokenUsage {
        input: 200,
        cache_write: 0,
        cache_read: 0,
        output: 20,
    };
    assert_eq!(total(fx.scan(now)), both);

    // Repair cuts the journal below the tracker's cursor; the tracker starts
    // the file again and must not add the surviving events on top of its old
    // total.
    let journal = dir.join("events.jsonl");
    let text = fs::read_to_string(&journal).expect("read journal");
    let kept: Vec<&str> = text.lines().take(3).collect();
    fs::write(&journal, format!("{}\n", kept.join("\n"))).expect("truncate");
    assert_eq!(total(fx.scan(now + 1)).input, 100, "the first prompt only");
    fs::write(&journal, &text).expect("rewrite");

    assert_eq!(total(fx.scan(now + 2)), both);
}
