#[path = "integration/helpers.rs"]
#[allow(dead_code)]
mod helpers;
#[path = "usage_accounting_contracts/support.rs"]
mod support;

use serde_json::{json, Value};
use std::fs;
use std::path::Path;
use support::*;

#[test]
fn since_accepts_an_rfc3339_instant() {
    let scratch = Scratch::new();
    let (claude, project) = (scratch.path("claude"), scratch.project("p"));
    let dir = claude.join(slug(&project));
    write_lines(
        &dir.join("s1.jsonl"),
        &[
            assistant("s1", "m1", "2026-10-14T06:00:00Z", 5, json!([])),
            assistant("s1", "m2", "2026-10-14T07:00:00Z", 7, json!([])),
        ],
    );
    let report = scratch.usage(&[
        "--project",
        path_str(&project),
        "--claude-root",
        path_str(&claude),
        "--since",
        "2026-10-14T06:30:00Z",
        "--until",
        "2026-10-14T23:00:00Z",
    ]);
    assert_eq!(output_total(provider(&report, "claude")), Some(7));
}

/// The removed-worktree layout: own slug, a stage worktree slug with a
/// subagent, and a sibling project that shares the prefix.
fn removed_worktree_layout(claude: &Path, project: &Path) {
    let slug = slug(project);
    let ts = "2026-10-14T06:00:00Z";
    write_lines(
        &claude.join(&slug).join("s1.jsonl"),
        &[assistant("s1", "m1", ts, 5, json!([]))],
    );
    let stage = claude.join(format!("{slug}--worktrees-stage-a"));
    write_lines(
        &stage.join("s2.jsonl"),
        &[assistant("s2", "m2", ts, 7, json!([]))],
    );
    write_lines(
        &stage.join("s2/subagents/agent-a1.jsonl"),
        &[subagent("s2", "a1", "m3", ts, 11, json!([]))],
    );
    write_lines(
        &claude.join(format!("{slug}-other")).join("s3.jsonl"),
        &[assistant("s3", "m4", ts, 100, json!([]))],
    );
}

fn claude_window<'a>(project: &'a Path, claude: &'a Path) -> Vec<&'a str> {
    vec![
        "--project",
        path_str(project),
        "--claude-root",
        path_str(claude),
        "--since",
        DAY,
        "--until",
        UNTIL,
    ]
}

#[test]
fn removed_worktree_transcripts_are_counted() {
    let scratch = Scratch::new();
    let (claude, project) = (scratch.path("claude"), scratch.project("p"));
    assert!(!project.join(".worktrees").exists());
    removed_worktree_layout(&claude, &project);
    let report = scratch.usage(&claude_window(&project, &claude));
    let entry = provider(&report, "claude");
    assert_eq!(output_total(entry), Some(23), "{entry}");
    assert_eq!(entry["coverage"]["measured_responses"].as_u64(), Some(3));
}

#[test]
fn unread_session_transcript_reads_partial() {
    let scratch = Scratch::new();
    let (claude, project) = (scratch.path("claude"), scratch.project("p"));
    removed_worktree_layout(&claude, &project);
    let stage_a = claude.join(format!("{}--worktrees-stage-a", slug(&project)));
    write_session_record(
        &project,
        "session-a-1",
        "stage-a",
        &stage_a.join("s2.jsonl"),
    );
    let first = scratch.usage(&claude_window(&project, &claude));
    let entry = provider(&first, "claude");
    assert_eq!(state(entry), "measured", "{entry}");

    let stage_b = claude.join(format!("{}--worktrees-stage-b", slug(&project)));
    write_session_record(
        &project,
        "session-b-1",
        "stage-b",
        &stage_b.join("s4.jsonl"),
    );
    let second = scratch.usage(&claude_window(&project, &claude));
    let entry = provider(&second, "claude");
    assert_eq!(state(entry), "partial", "{entry}");
    assert!(has_reason(entry, "missed-session-transcripts"), "{entry}");
}

fn codex_run(scratch: &Scratch, scope: &[&str], codex: &Path, claude: &Path) -> Value {
    let mut args = scope.to_vec();
    args.extend([
        "--provider",
        "codex",
        "--codex-root",
        path_str(codex),
        "--claude-root",
        path_str(claude),
        "--since",
        DAY,
        "--until",
        UNTIL,
    ]);
    scratch.usage(&args)
}

#[test]
fn codex_totals_hold_only_the_project_threads() {
    let scratch = Scratch::new();
    let (codex, claude) = (scratch.path("codex"), scratch.path("claude-empty"));
    three_rollout_store(&codex);
    let (a, b) = (scratch.project("a"), scratch.project("b"));
    write_native_thread(&a, "stage-a", "thread-a");
    write_native_thread(&b, "stage-a", "thread-b");
    for (project, expected) in [(&a, 11), (&b, 13)] {
        let report = codex_run(&scratch, &["--project", path_str(project)], &codex, &claude);
        let entry = provider(&report, "codex");
        assert_eq!(output_total(entry), Some(expected), "{entry}");
        assert_eq!(diagnostic(entry, "foreign_codex_rows"), Some(2), "{entry}");
    }
}

#[test]
fn stage_selection_reports_only_that_stages_native_threads() {
    let scratch = Scratch::new();
    let codex = scratch.path("codex");
    let claude = scratch.path("claude-empty");
    let project = scratch.project("p");
    three_rollout_store(&codex);
    write_native_thread(&project, "alpha", "thread-a");
    write_native_thread(&project, "beta", "thread-b");
    for (stage, expected) in [("alpha", 11), ("beta", 13)] {
        let report = codex_run(
            &scratch,
            &["--project", path_str(&project), "--stage", stage],
            &codex,
            &claude,
        );
        assert_eq!(output_total(provider(&report, "codex")), Some(expected));
    }
}

#[test]
fn native_thread_without_a_rollout_reads_partial() {
    let scratch = Scratch::new();
    let codex = scratch.path("codex");
    let project = scratch.project("a");
    let now = chrono::Utc::now();
    write_rollout(&codex, "thread-a", &now.to_rfc3339(), 11);
    write_native_thread(&project, "stage-a", "thread-a");
    write_native_thread(&project, "stage-a", "thread-missing");
    let since = (now - chrono::Duration::hours(1)).to_rfc3339();
    let report = scratch.usage(&[
        "--project",
        path_str(&project),
        "--codex-root",
        path_str(&codex),
        "--provider",
        "codex",
        "--since",
        &since,
    ]);
    let entry = provider(&report, "codex");
    assert_eq!(output_total(entry), Some(11), "{entry}");
    assert_eq!(state(entry), "partial", "{entry}");
    assert!(has_reason(entry, "forward-thread-missing"), "{entry}");
}

#[test]
fn codex_scope_is_open_under_all_and_unavailable_without_loom_state() {
    let scratch = Scratch::new();
    let (codex, claude) = (scratch.path("codex"), scratch.path("claude-empty"));
    three_rollout_store(&codex);
    let report = codex_run(&scratch, &["--all"], &codex, &claude);
    let entry = provider(&report, "codex");
    assert_eq!(output_total(entry), Some(41), "{entry}");
    assert_eq!(diagnostic(entry, "foreign_codex_rows"), Some(0), "{entry}");

    let bare = scratch.path("n");
    assert!(!bare.join(".loom/work").exists());
    let report = codex_run(&scratch, &["--project", path_str(&bare)], &codex, &claude);
    let entry = provider(&report, "codex");
    assert_eq!(diagnostic(entry, "foreign_codex_rows"), Some(3), "{entry}");
    assert_eq!(
        diagnostic(entry, "codex_scope_unavailable"),
        Some(1),
        "{entry}"
    );
    assert_eq!(state(entry), "partial", "{entry}");
    assert!(has_reason(entry, "codex-scope-unavailable"), "{entry}");
}

fn write_spawn_ledger(project: &Path) {
    let dir = project.join(".loom/work/subagents/stage-a");
    let spawn = json!({"ts":"2026-10-14T06:00:01.000Z","stage_id":"stage-a","session_id":"session-a","agent_type":"loom-software-engineer","model":"sonnet"});
    let start = json!({"agent_id":"a1","agent_type":"loom-software-engineer","parent_session_id":"s1","loom_session_id":"session-a","ts":"2026-10-14T06:00:02.000Z"});
    write_lines(&dir.join("spawns.jsonl"), &[spawn.to_string()]);
    write_lines(&dir.join("starts.jsonl"), &[start.to_string()]);
}

fn write_section_transcripts(claude: &Path, project: &Path) {
    let stage = claude.join(format!("{}--worktrees-stage-a", slug(project)));
    let watch = json!({
        "type": "assistant", "timestamp": "2026-10-14T06:00:04Z", "sessionId": "s1",
        "message": {"id": "m2", "model": "claude-opus-5-6",
            "content": bash_use("tu2", "loom subagents watch --timeout 60"),
            "usage": {"input_tokens": 40, "cache_creation_input_tokens": 0,
                "cache_read_input_tokens": 0, "output_tokens": 3}}
    });
    let agent = json!([{"type":"tool_use","id":"tu3","name":"Agent","input":{"subagent_type":"loom-software-engineer","prompt":"work"}}]);
    write_lines(
        &stage.join("s1.jsonl"),
        &[
            assistant(
                "s1",
                "m1",
                "2026-10-14T06:00:00Z",
                2,
                bash_use("tu1", "cargo test --lib x"),
            ),
            tool_result("s1", "2026-10-14T06:00:03Z", "tu1", &"x".repeat(100)),
            watch.to_string(),
            tool_result("s1", "2026-10-14T06:00:05Z", "tu2", "done"),
            assistant("s1", "m3", "2026-10-14T06:00:06Z", 4, agent),
        ],
    );
    let edit = json!([{"type":"tool_use","id":"tu4","name":"Edit","input":{"file_path":"/w/a.rs","old_string":"a","new_string":"b"}}]);
    write_lines(
        &stage.join("s1/subagents/agent-a1.jsonl"),
        &[subagent("s1", "a1", "m4", "2026-10-14T06:00:07Z", 6, edit)],
    );
}

#[test]
fn sections_report_bash_output_observation_orientation_and_requested_model() {
    let scratch = Scratch::new();
    let (claude, project) = (scratch.path("claude"), scratch.project("p"));
    write_spawn_ledger(&project);
    write_section_transcripts(&claude, &project);
    let r = scratch.usage(&claude_window(&project, &claude));
    let commands = r["tools"]["bash_output"]["by_command"].as_array().cloned();
    let row = json!({"command": "cargo test", "calls": 1, "output_bytes": 100});
    assert!(
        commands
            .unwrap_or_default()
            .iter()
            .any(|c| contains(c, &row)),
        "{}",
        r["tools"]
    );
    let observation = &r["polling"]["observation"];
    let wait = json!({"kind": "subagents-wait", "requests": 1, "resident_input_tokens": 40});
    let kinds = observation["by_kind"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(kinds.iter().any(|k| contains(k, &wait)), "{observation}");
    assert_eq!(observation["requests"].as_u64(), Some(1), "{observation}");
    assert_eq!(
        observation["output_tokens"].as_u64(),
        Some(3),
        "{observation}"
    );
    let main = &r["lifecycle"]["orientation"]["main"];
    assert_eq!(main["samples"].as_u64(), Some(1), "{}", r["lifecycle"]);
    assert_eq!(
        main["median_requests"].as_f64(),
        Some(2.0),
        "{}",
        r["lifecycle"]
    );
    let agents = r["agents"]["by_agent_model"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let model = json!({"agent_type": "loom-software-engineer", "requested_model": "sonnet"});
    assert!(
        agents.iter().any(|a| contains(a, &model)),
        "{}",
        r["agents"]
    );
}

/// Whether every key of `subset` holds the same value in `value`.
fn contains(value: &Value, subset: &Value) -> bool {
    subset
        .as_object()
        .unwrap()
        .iter()
        .all(|(key, expected)| &value[key] == expected)
}

#[test]
fn damaged_evidence_reads_partial() {
    let scratch = Scratch::new();
    let (claude, codex, project) = (
        scratch.path("claude"),
        scratch.path("codex"),
        scratch.project("p"),
    );
    let main = claude.join(slug(&project)).join("s1.jsonl");
    write_lines(
        &main,
        &[
            assistant("s1", "m1", "2026-10-14T06:00:00Z", 5, json!([])),
            "{not json".to_string(),
        ],
    );
    let dir = write_native_thread(&project, "stage-a", "thread-a");
    fs::write(dir.join("events.jsonl"), "{not json").unwrap();
    write_rollout(&codex, "thread-a", "2026-10-14T10:00:00Z", 11);
    let mut args = claude_window(&project, &claude);
    args.extend(["--codex-root", path_str(&codex), "--provider", "all"]);
    let report = scratch.usage(&args);
    let claude_entry = provider(&report, "claude");
    assert_eq!(output_total(claude_entry), Some(5), "{claude_entry}");
    assert_eq!(state(claude_entry), "partial", "{claude_entry}");
    assert!(has_reason(claude_entry, "malformed-rows"), "{claude_entry}");
    assert!(!has_reason(claude_entry, "codex-scope-unavailable"));
    let codex_entry = provider(&report, "codex");
    assert_eq!(diagnostic(codex_entry, "foreign_codex_rows"), Some(1));
    assert_eq!(state(codex_entry), "partial", "{codex_entry}");
    assert!(
        has_reason(codex_entry, "codex-scope-unavailable"),
        "{codex_entry}"
    );
}

fn agy_run(scratch: &Scratch, scope: &[&str], provider: &str, since: &str) -> Value {
    let (codex, claude) = (scratch.path("codex-empty"), scratch.path("claude-empty"));
    let mut args = scope.to_vec();
    args.extend([
        "--provider",
        provider,
        "--codex-root",
        path_str(&codex),
        "--claude-root",
        path_str(&claude),
        "--since",
        since,
    ]);
    scratch.usage(&args)
}

fn rows_of<'a>(report: &'a Value, provider: &str) -> Vec<&'a Value> {
    report["provider_ledger"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["provider"] == provider)
        .collect()
}

fn provider_names(report: &Value) -> Vec<&str> {
    report["provider_ledger"]["providers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["provider"].as_str().unwrap())
        .collect()
}

fn assert_agy_turn_rows(report: &Value) {
    let mut rows = rows_of(report, "agy");
    rows.sort_by_key(|row| row["request_id"].as_str().unwrap().to_owned());
    for (row, suffix, thinking, input) in [(rows[0], ":p1", 20, 530), (rows[1], ":p2", 0, 10)] {
        assert_eq!(row["source_kind"], "agy-native");
        assert!(row["request_id"].as_str().unwrap().ends_with(suffix));
        assert_eq!(row["attribution"]["stage_id"], "alpha");
        assert_eq!(row["tokens"]["thinking_output_tokens"], thinking);
        assert_eq!(row["tokens"]["input_tokens"], input);
    }
}

#[test]
fn agy_worker_journal_reaches_loom_usage_json() {
    let scratch = Scratch::new();
    let project = scratch.project("p");
    let turns = [("p1", 100, 400, 30, 50, 20), ("p2", 10, 0, 0, 5, 0)];
    write_agy_worker(&project, "alpha", "acp-session", &turns);
    write_native_thread(&project, "alpha", "thread-a");
    let since = (chrono::Utc::now() - chrono::Duration::hours(1)).to_rfc3339();
    let scope = ["--project", path_str(&project)];

    let report = agy_run(&scratch, &scope, "agy", &since);
    assert_eq!(provider_names(&report), ["agy"]);
    let entry = provider(&report, "agy");
    assert_eq!(output_total(entry), Some(55), "{entry}");
    assert_eq!(state(entry), "measured", "{entry}");
    assert_eq!(rows_of(&report, "agy").len(), 2);
    assert!(rows_of(&report, "codex").is_empty());
    assert_agy_turn_rows(&report);

    let all = agy_run(&scratch, &scope, "all", &since);
    assert_eq!(provider_names(&all), ["claude", "codex", "agy"]);
    assert_eq!(output_total(provider(&all, "agy")), Some(55));
    assert_eq!(
        rows_of(&all, "codex").len(),
        0,
        "no rollout store holds thread-a"
    );

    let other = agy_run(
        &scratch,
        &["--project", path_str(&project), "--stage", "other-stage"],
        "agy",
        &since,
    );
    assert!(rows_of(&other, "agy").is_empty());

    let unscoped = agy_run(&scratch, &["--all"], "agy", &since);
    assert_eq!(
        diagnostic(provider(&unscoped, "agy"), "missing_roots"),
        Some(1)
    );
    assert!(rows_of(&unscoped, "agy").is_empty());
}
