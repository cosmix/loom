use super::*;
use crate::native_worker::model::NativeEvent;
use crate::native_worker::store::EventLog;
use crate::test_native_seed::seed_invocation;
use crate::tokens::children::child_tokens;
use crate::tokens::tests_fixture::{
    agents_of, append, body, codex_count, stage, unix_now, Fixture,
};

const STAGE: &str = "alpha";
const PARENT: &str = "thread-a";
const CHILD: &str = "thread-a-c";

/// A stage with one Codex unit on [`PARENT`] whose journal names [`CHILD`].
fn fixture() -> Fixture {
    let fx = Fixture::new();
    fx.add_session(STAGE, "main-session", "");
    let dir = seed_invocation(&fx.work_root, STAGE, false);
    let mut log = EventLog::open(&dir).unwrap();
    log.append(NativeEvent::ThreadStarted {
        thread_id: PARENT.into(),
    })
    .unwrap();
    log.append(NativeEvent::Child {
        id: CHILD.into(),
        title: None,
        parent: None,
        live: true,
    })
    .unwrap();
    fx
}

fn codex_sources(fx: &Fixture) -> Vec<Source> {
    let root = fx.codex_sessions();
    let mut sources = discover(
        &fx.work_root,
        Some(&root),
        &mut BTreeMap::new(),
        &BTreeMap::new(),
        0,
    )
    .unwrap();
    sources.retain(|source| source.kind == AgentKind::Codex);
    sources
}

#[test]
fn a_childs_rollout_is_the_units() {
    let fx = fixture();
    fx.add_rollout(PARENT, "{}\n");
    fx.add_rollout(CHILD, "{}\n");
    let sources = codex_sources(&fx);
    let keys: Vec<&str> = sources.iter().map(|source| source.key.as_str()).collect();
    assert_eq!(keys, ["codex-thread-a", "codex-thread-a-c"]);
    for source in &sources {
        assert_eq!(source.unit.as_ref().unwrap().unit_id, "unit-1");
    }
    let units = crate::tokens::children::readable_units(&fx.work_root, STAGE);
    assert_eq!(sources[0].not_before, None);
    assert_eq!(sources[1].not_before, Some(units[0].children[0].first_seen));
}

#[test]
fn an_unnamed_rollout_is_never_counted() {
    let fx = fixture();
    fx.add_rollout(PARENT, "{}\n");
    fx.add_rollout(CHILD, "{}\n");
    let foreign = fx.add_rollout("thread-x", "{}\n");
    let sources = codex_sources(&fx);
    assert_eq!(sources.len(), 2);
    assert!(sources
        .iter()
        .all(|source| Path::new(&source.path) != foreign));
}

#[test]
fn a_resumed_checkpoint_keeps_the_cutoff() {
    let fx = fixture();
    let now = unix_now();
    // constructed from the cumulative form of `total_token_usage`, 2026-12-20; not observed
    let replay = body(&[codex_count(now - 60, [1500, 0, 0])]);
    let rollout = fx.add_rollout(CHILD, &replay);
    let counted = || {
        let flow = fx.scan(now);
        let codex = agents_of(stage(&flow, STAGE), AgentKind::Codex);
        assert_eq!(codex.len(), 1, "the child's rollout is the only one");
        codex[0].total.input
    };
    let reported = || {
        let tokens = child_tokens(&fx.work_root, Some(&fx.codex_sessions()), STAGE);
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].replayed_rows, 1);
        (tokens[0].reported, tokens[0].total)
    };
    assert_eq!(counted(), 0);
    assert_eq!(reported(), (false, 0));
    append(&rollout, &body(&[codex_count(now + 60, [1600, 0, 0])]));
    assert_eq!(counted(), 100);
    assert_eq!(reported(), (true, 100));
}
