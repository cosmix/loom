use super::{effective_parents, preorder, Row};
use crate::tokens::accumulate::{AgentState, StageAgents};
use crate::tokens::discover::discover;
use crate::tokens::flow_build::build_flow;
use crate::tokens::model::{AgentKind, StageFlow, TokenUsage};
use crate::tokens::planner::{planner_pass, PlannerGroup};
use crate::tokens::tests_fixture::{
    body, claude_line, stage, unix_now, usage, Fixture, SESSION_UUID,
};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

const NOW: i64 = 1_788_523_229;

/// A subagent first seen at `first_seen`, spawned by `parent`, that wrote
/// `tokens` tokens. Every one shares a session directory.
fn sub(first_seen: Option<i64>, parent: Option<&str>, tokens: u64) -> AgentState {
    let mut state = AgentState::new(AgentKind::Subagent, "/t/s1/subagents/agent.jsonl");
    state.first_seen = first_seen;
    state.parent = parent.map(str::to_owned);
    state.total = usage(0, tokens, 0, 0);
    state
}

fn other(kind: AgentKind) -> AgentState {
    let mut state = AgentState::new(kind, "/t/s1.jsonl");
    state.first_seen = Some(1);
    state
}

fn agents(list: Vec<(&str, AgentState)>) -> StageAgents {
    list.into_iter()
        .map(|(key, state)| (key.to_owned(), state))
        .collect()
}

fn published(list: Vec<(&str, AgentState)>) -> StageFlow {
    let stages = BTreeMap::from([("alpha".to_owned(), agents(list))]);
    build_flow(&stages, NOW).stages.remove(0)
}

fn lanes(stage: &StageFlow) -> Vec<(&str, Option<&str>)> {
    stage
        .agents
        .iter()
        .map(|agent| (agent.id.as_str(), agent.parent.as_deref()))
        .collect()
}

#[test]
fn a_child_follows_its_parent_ahead_of_a_sibling_that_started_between_them() {
    let stage = published(vec![
        ("main-x", other(AgentKind::Main)),
        ("lead", sub(Some(2), None, 1)),
        ("worker", sub(Some(3), None, 1)),
        ("child", sub(Some(4), Some("lead"), 1)),
        ("codex-x", other(AgentKind::Codex)),
    ]);

    assert_eq!(
        lanes(&stage),
        [
            ("main-x", None),
            ("lead", None),
            ("child", Some("lead")),
            ("worker", None),
            ("codex-x", None),
        ]
    );
}

#[test]
fn siblings_order_by_first_seen_then_key_under_a_three_deep_chain() {
    let stage = published(vec![
        ("root", sub(Some(1), None, 1)),
        ("unseen", sub(None, Some("root"), 1)),
        ("late", sub(Some(9), Some("root"), 1)),
        ("tie-b", sub(Some(5), Some("root"), 1)),
        ("tie-a", sub(Some(5), Some("root"), 1)),
        ("grandchild", sub(Some(7), Some("tie-a"), 1)),
        ("great", sub(Some(2), Some("grandchild"), 1)),
    ]);

    assert_eq!(
        lanes(&stage),
        [
            ("root", None),
            ("tie-a", Some("root")),
            ("grandchild", Some("tie-a")),
            ("great", Some("grandchild")),
            ("tie-b", Some("root")),
            ("late", Some("root")),
            ("unseen", Some("root")),
        ]
    );
}

#[test]
fn a_forged_parent_publishes_null_and_the_row_still_counts() {
    let mut main = other(AgentKind::Main);
    main.parent = Some("absent".to_owned());
    let stage = published(vec![
        ("main-x", main),
        ("codex-x", other(AgentKind::Codex)),
        ("absent", sub(Some(1), Some("nobody"), 1)),
        ("selfish", sub(Some(2), Some("selfish"), 2)),
        ("under-main", sub(Some(3), Some("main-x"), 4)),
        ("under-codex", sub(Some(4), Some("codex-x"), 8)),
    ]);

    assert_eq!(stage.agents.len(), 6);
    assert!(stage.agents.iter().all(|agent| agent.parent.is_none()));
    assert_eq!(stage.total.cache_write, 15);
}

#[test]
fn only_the_agents_on_a_cycle_lose_their_parent() {
    let stage = published(vec![
        ("tail", sub(Some(1), Some("a"), 1)),
        ("a", sub(Some(2), Some("b"), 2)),
        ("b", sub(Some(3), Some("a"), 4)),
    ]);

    assert_eq!(
        lanes(&stage),
        [("a", None), ("tail", Some("a")), ("b", None)]
    );
    assert_eq!(stage.total.cache_write, 7);
}

#[test]
fn a_parent_in_another_session_of_the_stage_is_dropped() {
    let mut elsewhere = sub(Some(1), None, 1);
    elsewhere.file.path = "/t/s2/subagents/agent-lead.jsonl".to_owned();
    let stage = published(vec![
        ("lead", elsewhere),
        ("member", sub(Some(2), Some("lead"), 1)),
    ]);

    assert_eq!(lanes(&stage), [("lead", None), ("member", None)]);
}

#[test]
fn a_very_deep_chain_is_ordered_without_recursion() {
    let depth = 100_000;
    let list: StageAgents = (0..depth)
        .map(|n| {
            let parent = (n > 0).then(|| format!("a{:06}", n - 1));
            (format!("a{n:06}"), sub(Some(1), parent.as_deref(), 0))
        })
        .collect();
    let base: Vec<Row<'_>> = list.iter().map(|(key, a)| (key.as_str(), a)).collect();

    let parents = effective_parents(&list);
    let ordered = preorder(base, &parents);

    assert_eq!(parents.len(), depth - 1);
    assert_eq!(ordered.len(), depth);
    assert_eq!(ordered[depth - 1].0, "a099999");
}

fn spawned_by(transcript: &Path, parent: &str) {
    let meta = format!(r#"{{"agentType":"loom-software-engineer","parentAgentId":"{parent}"}}"#);
    fs::write(transcript.with_extension("meta.json"), meta).expect("sidecar");
}

fn add_agent(fx: &Fixture, id: &str, ts: i64, tokens: u64) -> std::path::PathBuf {
    let line = claude_line(id, ts, "claude-sonnet-5-6", &usage(0, tokens, 0, 0));
    fx.add_subagent(SESSION_UUID, &format!("agent-{id}.jsonl"), &body(&[line]))
}

/// One session whose subagents `a1`, `a2` and `a3` started in that order.
fn three_agents() -> (Fixture, std::path::PathBuf, i64) {
    let fx = Fixture::new();
    let now = unix_now();
    fx.add_session("alpha", SESSION_UUID, "");
    add_agent(&fx, "a1", now - 90, 1);
    add_agent(&fx, "a2", now - 80, 2);
    let third = add_agent(&fx, "a3", now - 70, 4);
    (fx, third, now)
}

/// The subagent lanes of a scan at `now`, with the stage and per-agent totals.
fn scanned(fx: &Fixture, now: i64) -> (Vec<(String, Option<String>)>, Vec<TokenUsage>) {
    let flow = fx.scan(now);
    let alpha = stage(&flow, "alpha");
    let subagents = || {
        let all = alpha.agents.iter();
        all.filter(|agent| agent.kind == AgentKind::Subagent)
    };
    let lanes = subagents()
        .map(|agent| (agent.id.clone(), agent.parent.clone()))
        .collect();
    let mut by_id: Vec<_> = subagents().map(|a| (a.id.clone(), a.total)).collect();
    by_id.sort_by(|a, b| a.0.cmp(&b.0));
    let mut totals: Vec<TokenUsage> = by_id.into_iter().map(|(_, total)| total).collect();
    totals.push(alpha.total);
    (lanes, totals)
}

fn row(id: &str, parent: Option<&str>) -> (String, Option<String>) {
    (id.to_owned(), parent.map(str::to_owned))
}

#[test]
fn a_late_sidecar_moves_the_lane_and_a_later_corrupt_one_keeps_it() {
    let (fx, third, now) = three_agents();
    let (first, totals) = scanned(&fx, now);
    assert_eq!(first, [row("a1", None), row("a2", None), row("a3", None)]);
    let moved = [row("a1", None), row("a3", Some("a1")), row("a2", None)];

    spawned_by(&third, "a1");
    assert_eq!(scanned(&fx, now), (moved.to_vec(), totals.clone()));

    fs::write(third.with_extension("meta.json"), "{\"parentAgentId\":").expect("corrupt");
    assert_eq!(scanned(&fx, now), (moved.to_vec(), totals));
}

#[test]
fn only_a_subagent_source_with_a_sidecar_carries_a_parent() {
    let (fx, third, now) = three_agents();
    spawned_by(&third, "a1");

    let found = discover(
        &fx.work_root,
        Some(&fx.codex_sessions()),
        &mut BTreeMap::new(),
        &BTreeMap::new(),
        now,
    )
    .expect("discover");

    let parents: Vec<Option<&str>> = found.iter().map(|s| s.parent.as_deref()).collect();
    assert_eq!(found.len(), 4);
    assert_eq!(parents, [None, None, None, Some("a1")]);
}

#[test]
fn a_row_without_a_parent_serializes_a_present_null() {
    let stage = published(vec![("lead", sub(Some(1), None, 1))]);

    let value = serde_json::to_value(&stage.agents[0]).expect("serialize");

    assert_eq!(value.get("parent"), Some(&serde_json::Value::Null));
}

#[test]
fn planner_rows_carry_no_parent() {
    let (fx, third, now) = three_agents();
    spawned_by(&third, "a1");
    let first = third.with_file_name("agent-a1.jsonl");
    let group = PlannerGroup {
        id: "s1".to_owned(),
        main: fx.transcript(SESSION_UUID),
        subagents: vec![
            ("a1".to_owned(), first, None),
            ("a3".to_owned(), third, None),
        ],
    };

    let flows = planner_pass(&fx.tokens_dir().join("planner"), &[group], now).expect("pass");

    let rows = &flows[0].1;
    assert_eq!(rows.len(), 3, "{rows:?}");
    assert!(rows.iter().all(|row| row.parent.is_none()), "{rows:?}");
}
