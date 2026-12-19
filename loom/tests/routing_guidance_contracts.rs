//! Frozen contracts for the routing guidance: the spawn guard's built-in tiers, the
//! software engineer's effort, and the plan-writer's worked examples and allocation rules.

use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use tempfile::TempDir;

const SPAWN_GUARD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../loom-hooks/spawn-guard.sh");
const ENGINEER_AGENT: &str = include_str!("../../agents/loom-software-engineer.md");
const PLAN_WRITER: &str = include_str!("../../skills/loom-plan-writer/SKILL.md");
const PARALLELIZATION: &str =
    include_str!("../../skills/loom-plan-writer/references/parallelization.md");
const AUTHORING_DETAIL: &str =
    include_str!("../../skills/loom-plan-writer/references/authoring-detail.md");
const STAGE_SIZING: &str = include_str!("../../skills/loom-plan-writer/references/stage-sizing.md");
const CODEX_IMPLEMENTERS: &str =
    include_str!("../../skills/loom-plan-writer/references/codex-implementers.md");

/// What one guard run produced: the hook's JSON stdout (null when it printed nothing)
/// and the `spawns.jsonl` row it recorded.
struct Guard {
    output: Value,
    row: Value,
}

/// Runs the repository's spawn guard with a cleared environment: only PATH from the parent,
/// HOME and the working directory as two empty temporary directories, so no agent definition
/// file exists. A stage identity and work dir reach it so the spawn is recorded, but no
/// live main-agent pid, so nothing is denied. Asserts exit 0 and JSON or empty stdout.
fn run_guard(subagent_type: &str, model: Option<&str>) -> Guard {
    let home = TempDir::new().expect("create home dir");
    let cwd = TempDir::new().expect("create working dir");
    let work = TempDir::new().expect("create work dir");
    let mut tool_input = json!({
        "subagent_type": subagent_type,
        "description": "contract probe",
        "prompt": "Locate the retry policy definition.",
    });
    if let Some(model) = model {
        tool_input["model"] = json!(model);
    }
    let payload = json!({ "tool_name": "Task", "tool_input": tool_input }).to_string();
    let mut child = Command::new("bash")
        .arg(SPAWN_GUARD)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", home.path())
        .env("LOOM_STAGE_ID", "contract-stage")
        .env("LOOM_SESSION_ID", "contract-session")
        .env("LOOM_WORK_DIR", work.path())
        .current_dir(cwd.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn bash for the spawn guard");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(payload.as_bytes())
        .expect("write payload");
    let output = child.wait_with_output().expect("wait for the spawn guard");
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(
        output.status.code(),
        Some(0),
        "spawn guard exit status for {subagent_type}: stdout={stdout} stderr={stderr}"
    );
    Guard {
        output: parse_stdout(&stdout),
        row: spawn_row(work.path()),
    }
}

/// The hook's JSON stdout, `Null` when it printed nothing.
fn parse_stdout(stdout: &str) -> Value {
    if stdout.trim().is_empty() {
        return Value::Null;
    }
    serde_json::from_str(stdout.trim())
        .unwrap_or_else(|e| panic!("spawn guard stdout is not JSON ({e}): {stdout}"))
}

/// The `spawns.jsonl` row the guard recorded under `work`.
fn spawn_row(work: &Path) -> Value {
    let ledger = work.join("subagents/contract-stage/spawns.jsonl");
    let row = std::fs::read_to_string(&ledger)
        .unwrap_or_else(|e| panic!("no spawn row at {}: {e}", ledger.display()));
    serde_json::from_str(row.trim()).expect("ledger row is JSON")
}

/// The call is never rewritten: Claude Code's auto mode refuses a rewritten Agent call.
fn assert_unchanged(guard: &Guard) {
    assert!(
        guard
            .output
            .pointer("/hookSpecificOutput/updatedInput")
            .is_none(),
        "the call was rewritten: {}",
        guard.output
    );
}

fn additional_context(output: &Value) -> Option<&str> {
    output
        .pointer("/hookSpecificOutput/additionalContext")
        .and_then(Value::as_str)
}

/// The tier recorded for the spawn, as `<model>/<source>`.
fn recorded_tier(guard: &Guard) -> String {
    format!("{}/{}", guard.row["model"], guard.row["model_source"]).replace('"', "")
}

fn assert_explore_defaults_to_haiku() {
    let guard = run_guard("Explore", None);
    assert_unchanged(&guard);
    assert_eq!(
        recorded_tier(&guard),
        "haiku/table",
        "Explore with no model must record haiku: {}",
        guard.row
    );
}

#[test]
fn explore_without_model_resolves_haiku() {
    assert_explore_defaults_to_haiku();
}

#[test]
fn explore_sonnet_is_no_escalation() {
    assert_explore_defaults_to_haiku();
    let guard = run_guard("Explore", Some("sonnet"));
    assert_unchanged(&guard);
    assert_eq!(recorded_tier(&guard), "sonnet/explicit");
    if let Some(context) = additional_context(&guard.output) {
        assert!(
            !context.contains("escalation"),
            "Explore with model sonnet must not warn of an escalation: {context}"
        );
    }
}

#[test]
fn explore_opus_still_warns() {
    assert_explore_defaults_to_haiku();
    let guard = run_guard("Explore", Some("opus"));
    let context = additional_context(&guard.output).unwrap_or_default();
    assert!(
        context.contains("LOOM_HOOK_WARN:") && context.contains("escalation"),
        "Explore with model opus must carry an escalation warning: {}",
        guard.output
    );
}

#[test]
fn claude_code_guide_stays_sonnet() {
    assert_explore_defaults_to_haiku();
    let guard = run_guard("claude-code-guide", None);
    assert_unchanged(&guard);
    assert_eq!(
        recorded_tier(&guard),
        "sonnet/table",
        "claude-code-guide with no model must record sonnet: {}",
        guard.row
    );
}

#[test]
fn engineer_frontmatter_runs_at_medium() {
    let mut lines = ENGINEER_AGENT.lines();
    assert_eq!(lines.next(), Some("---"), "frontmatter must open the file");
    let frontmatter: Vec<&str> = lines.take_while(|line| *line != "---").collect();
    assert!(
        frontmatter.contains(&"effort: medium"),
        "loom-software-engineer frontmatter lacks `effort: medium`: {frontmatter:?}"
    );
    assert!(
        frontmatter.contains(&"model: sonnet"),
        "loom-software-engineer frontmatter lacks `model: sonnet`: {frontmatter:?}"
    );
}

/// The cells of a markdown table line, or None when the trimmed line does not start with `|`.
fn table_cells(line: &str) -> Option<Vec<String>> {
    let trimmed = line.trim();
    let inner = trimmed.strip_prefix('|')?;
    let inner = inner.strip_suffix('|').unwrap_or(inner);
    Some(inner.split('|').map(|c| c.trim().to_string()).collect())
}

fn is_separator(line: &str) -> bool {
    table_cells(line).is_some_and(|cells| {
        !cells.is_empty()
            && cells.iter().all(|c| {
                let core = c.trim_matches(':');
                !core.is_empty() && core.chars().all(|ch| ch == '-')
            })
    })
}

/// The Tier column of every table whose header has a `Tier` cell and a separator line below.
fn tier_columns(doc: &str) -> Vec<Vec<String>> {
    let lines: Vec<&str> = doc.lines().collect();
    let mut tables = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(header) = table_cells(line) else {
            continue;
        };
        let Some(col) = header.iter().position(|c| c == "Tier") else {
            continue;
        };
        if !lines.get(i + 1).is_some_and(|next| is_separator(next)) {
            continue;
        }
        let tiers = lines[i + 2..]
            .iter()
            .map_while(|row| table_cells(row))
            .filter_map(|cells| cells.get(col).cloned())
            .collect();
        tables.push(tiers);
    }
    tables
}

fn assert_tables_carry_haiku(name: &str, doc: &str, min_tables: usize) {
    let tables = tier_columns(doc);
    assert!(
        tables.len() >= min_tables,
        "{name} holds {} worked tables, expected at least {min_tables}",
        tables.len()
    );
    for (n, tiers) in tables.iter().enumerate() {
        assert!(
            tiers.iter().any(|t| t == "haiku"),
            "{name} table {n} has no row whose Tier is haiku: {tiers:?}"
        );
    }
}

#[test]
fn worked_examples_carry_haiku_rows() {
    assert_tables_carry_haiku("parallelization.md", PARALLELIZATION, 1);
    assert_tables_carry_haiku("authoring-detail.md", AUTHORING_DETAIL, 2);
    let spawn_line = STAGE_SIZING
        .lines()
        .skip_while(|line| !line.contains("GOOD"))
        .find(|line| line.trim().starts_with("Spawn ONE"))
        .expect("stage-sizing.md GOOD example has a `Spawn ONE` line");
    assert!(
        spawn_line.contains("loom-software-developer")
            && !spawn_line.contains("loom-software-engineer"),
        "the GOOD example must spawn loom-software-developer: {spawn_line}"
    );
}

#[test]
fn plan_writer_states_the_routing_rules() {
    for needle in [
        "Tier every row downward.",
        "Bundle within a tier, split across tiers.",
        "A haiku brief settles four things.",
        "gpt-6.3-astra",
    ] {
        assert!(
            PLAN_WRITER.contains(needle),
            "loom-plan-writer SKILL.md lacks `{needle}`"
        );
    }
    for needle in ["gpt-6.3-astra", "`medium` for a terra unit"] {
        assert!(
            CODEX_IMPLEMENTERS.contains(needle),
            "codex-implementers.md lacks `{needle}`"
        );
    }
}

#[test]
fn review_round_fixes_go_to_one_worker() {
    assert!(
        PLAN_WRITER.contains("Route a review round's fixes to ONE worker"),
        "loom-plan-writer SKILL.md lacks the one-fix-worker review-round rule"
    );
    assert!(
        !PLAN_WRITER.contains("behavioural and multi-file findings to ONE"),
        "loom-plan-writer SKILL.md splits a review round's findings across fix workers"
    );
}
