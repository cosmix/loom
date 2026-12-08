//! Contracts for the spawning agent: the sidecar's `parentAgentId` in the live
//! token flow, `loom usage` teams and `parent_model`, and `loom subagents list`.

#[path = "integration/helpers.rs"]
#[allow(dead_code)]
mod helpers;
#[path = "agent_tree_contracts/support.rs"]
mod support;
#[path = "agent_tree_contracts/usage_support.rs"]
mod usage_support;

use chrono::{Duration, SecondsFormat, Utc};
use loom::tokens::TokenUsage;
use serde_json::{json, Value};
use support::*;
use usage_support::*;

const LEAD: &str = "a0000000000000001";
const M1: &str = "a0000000000000002";
const M2: &str = "a0000000000000003";
const M3: &str = "a0000000000000004";
const M4: &str = "a0000000000000005";
const LEADS: &str = "loom-lead-engineer";
const ENG: &str = "loom-software-engineer";
const DAY: &str = "2026-10-14";
const UNTIL: &str = "2026-10-15T00:00:00Z";

/// `n` input and `n` output tokens.
fn cost(n: u64) -> TokenUsage {
    usage(n, 0, 0, n)
}

#[test]
fn child_lane_names_its_parent() {
    let fx = Fx::new();
    let now = unix_now();
    let at = fx.open("alpha", 1, now - 200, &cost(1));
    let (worker, child) = (M1, M2);
    fx.add_agent(&at, LEAD, &sidecar(LEADS, None), now - 150, &cost(2));
    fx.add_agent(&at, worker, &sidecar(ENG, None), now - 120, &cost(3));
    fx.add_agent(&at, child, &sidecar(ENG, Some(LEAD)), now - 90, &cost(4));

    let flow = fx.scan(now);
    let alpha = stage(&flow, "alpha");

    assert_eq!(parent(agent(alpha, child)), json!(LEAD), "{alpha:?}");
    assert_eq!(parent(agent(alpha, LEAD)), Value::Null, "{alpha:?}");
    assert_eq!(parent(agent(alpha, worker)), Value::Null, "{alpha:?}");
    let ids: Vec<&str> = alpha.agents.iter().map(|a| a.id.as_str()).collect();
    let at_of = |id: &str| ids.iter().position(|x| *x == id).expect("agent listed");
    assert_eq!(at_of(child), at_of(LEAD) + 1, "after its lead: {ids:?}");
    assert!(at_of(child) < at_of(worker), "before the worker: {ids:?}");
}

#[test]
fn forged_parent_is_dropped() {
    let fx = Fx::new();
    let now = unix_now();
    let at = fx.open("alpha", 1, now - 200, &cost(1));
    let mut spent = vec![cost(1), cost(2)];
    fx.add_agent(&at, LEAD, &sidecar(LEADS, None), now - 150, &cost(2));
    let forged = [
        (M1, Some(LEAD)),
        (M2, Some("a00000000000000ff")),
        (M3, Some("../x")),
        (M4, Some("a0000000\n000000001")),
        ("a0000000000000006", None),
    ];
    for (n, (member, named)) in (10u64..).zip(forged) {
        spent.push(cost(n));
        let Some(named) = named else {
            fx.add_worker(&at, member, ENG, now - 100, &cost(n));
            let target = fx.path("elsewhere.meta.json");
            let dir = fx.subagents_dir(&at.session);
            symlink_sidecar(&dir, member, &target, &sidecar(ENG, Some(LEAD)));
            continue;
        };
        fx.add_agent(&at, member, &sidecar(ENG, Some(named)), now - 100, &cost(n));
    }

    let flow = fx.scan(now);
    let alpha = stage(&flow, "alpha");

    assert_eq!(parent(agent(alpha, M1)), json!(LEAD), "{alpha:?}");
    for (member, _) in &forged[1..] {
        let published = parent(agent(alpha, member));
        assert_eq!(published, Value::Null, "{member}: {alpha:?}");
    }
    assert_eq!(alpha.total, sum(&spent), "every transcript counted once");
}

#[test]
fn a_parent_stays_within_its_session() {
    let fx = Fx::new();
    let now = unix_now();
    let at_a = fx.open("alpha", 1, now - 300, &cost(1));
    let at_b = fx.open("alpha", 2, now - 250, &cost(2));
    let (lead_b, m, n) = (M1, M2, M3);
    fx.add_agent(&at_a, LEAD, &sidecar(LEADS, None), now - 200, &cost(3));
    fx.add_agent(&at_b, lead_b, &sidecar(LEADS, None), now - 150, &cost(4));
    fx.add_agent(&at_b, m, &sidecar(ENG, Some(LEAD)), now - 100, &cost(5));
    fx.add_agent(&at_b, n, &sidecar(ENG, Some(lead_b)), now - 90, &cost(6));

    let flow = fx.scan(now);
    let alpha = stage(&flow, "alpha");

    assert_eq!(parent(agent(alpha, m)), Value::Null, "{alpha:?}");
    assert_eq!(parent(agent(alpha, n)), json!(lead_b), "{alpha:?}");
    let all: Vec<TokenUsage> = (1..=6).map(cost).collect();
    assert_eq!(alpha.total, sum(&all), "every transcript counted once");
}

fn window(project: &std::path::Path, claude: &std::path::Path) -> Vec<String> {
    let args = [
        "--project",
        path_str(project),
        "--claude-root",
        path_str(claude),
    ];
    args.iter().map(|arg| arg.to_string()).collect()
}

fn day_window(project: &std::path::Path, claude: &std::path::Path) -> Vec<String> {
    let mut args = window(project, claude);
    args.extend(["--since", DAY, "--until", UNTIL].map(str::to_owned));
    args
}

fn refs(args: &[String]) -> Vec<&str> {
    args.iter().map(String::as_str).collect()
}

#[test]
fn usage_reports_each_leads_team() {
    let scratch = Scratch::new();
    let (claude, project) = (scratch.path("claude"), scratch.project("p"));
    let s = ClaudeSession::new(&claude, &project, "s1");
    let (lead2, e, x, w) = (M1, M2, M3, M4);
    let ts = ["2026-10-14T06:00:00Z"];
    s.main(MAIN_MODEL, &ts);
    s.agent(LEAD, MAIN_MODEL, &ts, 7, &sidecar(LEADS, None));
    s.agent(lead2, MAIN_MODEL, &ts, 11, &sidecar(LEADS, None));
    s.agent(e, SUB_MODEL, &ts, 13, &sidecar(ENG, Some(LEAD)));
    s.agent(x, SUB_MODEL, &ts, 17, &sidecar("Explore", Some(LEAD)));
    s.agent(w, SUB_MODEL, &ts, 19, &sidecar(ENG, None));
    let args = day_window(&project, &claude);

    let report = scratch.usage(&refs(&args));

    let agents = &report["agents"];
    let teams = agents["teams"].as_array().cloned().unwrap_or_default();
    assert_eq!(teams.len(), 2, "two lead rows: {agents}");
    let one = team(&report, LEAD);
    assert_eq!(one["members"], json!(2), "{one}");
    assert_eq!(one["member_types"], json!(["Explore", ENG]), "{one}");
    assert_eq!(one["team"]["output"], json!(13 + 17), "{one}");
    assert_eq!(team(&report, lead2)["members"], json!(0), "{agents}");
    let teams_text = agents["teams"].to_string();
    assert!(!teams_text.contains(w), "W is in no team: {teams_text}");
    let text = scratch.usage_text(&refs(&args));
    assert!(text.lines().any(|line| line.contains("Teams")), "{text}");
    assert!(text.contains(&format!("{LEAD}: 2 members")), "{text}");
    assert!(text.contains(&format!("{lead2}: 0 members")), "{text}");
}

#[test]
fn parent_model_compares_with_the_spawning_agent() {
    let scratch = Scratch::new();
    let (claude, project) = (scratch.path("claude"), scratch.project("p"));
    let s = ClaudeSession::new(&claude, &project, "s1");
    let (child, worker) = ("a0000000000000002", "a0000000000000003");
    let stamps = [
        "2026-10-14T06:00:00Z",
        "2026-10-14T06:01:00Z",
        "2026-10-14T06:02:00Z",
    ];
    s.main("claude-fable-5-2", &stamps[..1]);
    s.agent(
        LEAD,
        MAIN_MODEL,
        &stamps[..1],
        7,
        &sidecar("loom-lead-engineer", None),
    );
    s.agent(
        child,
        MAIN_MODEL,
        &stamps[..2],
        7,
        &sidecar("loom-software-engineer", Some(LEAD)),
    );
    s.agent(
        worker,
        MAIN_MODEL,
        &stamps,
        7,
        &sidecar("loom-software-engineer", None),
    );

    let report = scratch.usage(&refs(&day_window(&project, &claude)));

    let parent_model = &report["agents"]["parent_model"];
    assert_eq!(parent_model["same"], json!(2), "{parent_model}");
    assert_eq!(parent_model["different"], json!(4), "{parent_model}");
    assert_eq!(parent_model["unknown"], json!(0), "{parent_model}");
}

#[test]
fn a_lead_before_the_window_still_leads() {
    let scratch = Scratch::new();
    let (claude, project) = (scratch.path("claude"), scratch.project("p"));
    let s = ClaudeSession::new(&claude, &project, "s1");
    let child = "a0000000000000002";
    let ago = |d: Duration| (Utc::now() - d).to_rfc3339_opts(SecondsFormat::Secs, true);
    let (old, recent) = (ago(Duration::days(2)), ago(Duration::minutes(20)));
    let recent2 = ago(Duration::minutes(10));
    s.main("claude-fable-5-2", &[&old, &recent]);
    s.agent(
        LEAD,
        MAIN_MODEL,
        &[&old],
        7,
        &sidecar("loom-lead-engineer", None),
    );
    let meta = sidecar("loom-software-engineer", Some(LEAD));
    s.agent(child, MAIN_MODEL, &[&recent, &recent2], 7, &meta);
    let mut args = window(&project, &claude);
    args.extend(["--since", "1d"].map(str::to_owned));

    let report = scratch.usage(&refs(&args));

    let parent_model = &report["agents"]["parent_model"];
    assert_eq!(parent_model["same"], json!(2), "{parent_model}");
    assert_eq!(parent_model["different"], json!(0), "{parent_model}");
    assert_eq!(
        team(&report, LEAD)["members"],
        json!(1),
        "{}",
        report["agents"]
    );
    let text = scratch.usage_text(&refs(&args));
    assert!(text.contains(&format!("{LEAD}: 1 members")), "{text}");
}

#[test]
fn subagents_list_names_the_parent() {
    let scratch = Scratch::new();
    let (claude, project) = (scratch.path("claude"), scratch.project("p"));
    let s = ClaudeSession::new(&claude, &project, "s1");
    let (child, forged) = ("a0000000000000002", "a0000000000000003");
    let ts = ["2026-10-14T06:00:00Z"];
    s.agent(
        LEAD,
        MAIN_MODEL,
        &ts,
        7,
        &sidecar("loom-lead-engineer", None),
    );
    s.agent(
        child,
        SUB_MODEL,
        &ts,
        7,
        &sidecar("loom-software-engineer", Some(LEAD)),
    );
    s.agent(
        forged,
        SUB_MODEL,
        &ts,
        7,
        &sidecar("loom-software-engineer", Some("../x")),
    );

    let output = scratch.list(&s.subagents(), &["--json"]);

    let rows: Value = serde_json::from_slice(&output.stdout).expect("list JSON");
    let row = |id: &str| {
        let rows = rows.as_array().expect("list rows");
        rows.iter()
            .find(|r| r["agent_id"] == id)
            .cloned()
            .unwrap_or_else(|| panic!("no row for {id} in {rows:?}"))
    };
    assert_eq!(row(child).get("parent"), Some(&json!(LEAD)), "{rows}");
    assert_eq!(row(LEAD).get("parent"), None, "{rows}");
    assert_eq!(row(forged).get("parent"), None, "{rows}");
    let table = String::from_utf8_lossy(&scratch.list(&s.subagents(), &[]).stdout).into_owned();
    assert!(table.lines().any(|l| l.contains("PARENT")), "{table}");
    let child_line = table
        .lines()
        .find(|l| l.starts_with(child))
        .expect("child line");
    assert!(child_line.contains(LEAD), "{table}");
    assert!(!table.contains("../x"), "{table}");
}
