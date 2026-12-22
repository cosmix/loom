//! Gated warning and worker-brief handoff cases for `hooks_spawn_guard.rs`.

use super::*;

const NONCE: &str = "0123456789abcdef0123456789abcdef";
const BRIEF: &str = "<!-- loom-worker-brief nonce=0123456789abcdef0123456789abcdef -->\n## Scoped worker brief\n\nScoped fact only.";

fn install_worker_brief_stub(root: &Path) -> std::path::PathBuf {
    let bin = root.join("bin");
    fs::create_dir_all(&bin).expect("create stub bin");
    let stub = bin.join("loom");
    fs::write(
        &stub,
        r#"#!/usr/bin/env bash
payload=$(cat)
printf '%s' "$payload" >"$LOOM_STDIN"
printf '%s\n' "$*" >>"$LOOM_CALLS"
[[ "$1" == "hook" && "$2" == "worker-brief" ]] || exit 0
[[ "$WORKER_BRIEF_RESPONSE" != "__FAIL__" ]] || exit 1
printf '%s\n' "$WORKER_BRIEF_RESPONSE"
"#,
    )
    .expect("write loom stub");
    fs::set_permissions(&stub, fs::Permissions::from_mode(0o755)).expect("chmod loom stub");
    bin
}

fn brief_response() -> String {
    json!({"nonce": NONCE, "brief": BRIEF}).to_string()
}

fn run_with_worker_brief(
    hook: &Path,
    tool_input: Value,
    cwd: &Path,
    home: &Path,
    work: &Path,
    stub_bin: &Path,
    response: &str,
) -> HookOutput {
    let pid = std::process::id().to_string();
    let path = format!("{}:/usr/bin:/bin", stub_bin.display());
    let work = work.to_string_lossy().into_owned();
    let calls = stub_bin.join("calls").to_string_lossy().into_owned();
    let stdin = stub_bin.join("stdin").to_string_lossy().into_owned();
    run_hook_payload(
        hook,
        &spawn_payload(tool_input),
        cwd,
        home,
        &[
            ("LOOM_STAGE_ID", "test-stage"),
            ("LOOM_MAIN_AGENT_PID", pid.as_str()),
            ("LOOM_WORK_DIR", work.as_str()),
            ("LOOM_SESSION_ID", "test-session"),
            ("LOOM_SESSION_TYPE", "stage"),
            ("LOOM_CALLS", calls.as_str()),
            ("LOOM_STDIN", stdin.as_str()),
            ("WORKER_BRIEF_RESPONSE", response),
            ("PATH", path.as_str()),
        ],
    )
}

/// A PreToolUse payload as Claude Code sends it: the parent session and the user
/// turn key the brief handoff.
fn spawn_payload(tool_input: Value) -> Value {
    json!({
        "tool_name": "Task", "session_id": "parent-session", "prompt_id": "turn-1",
        "tool_input": tool_input,
    })
}

/// Every pending brief-handoff entry the guard left for SubagentStart.
fn handoff_entries(work: &Path) -> Vec<Value> {
    let dir = work.join("subagents/test-stage/brief-handoff");
    let Ok(entries) = fs::read_dir(&dir) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.expect("handoff entry").path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .map(|path| {
            serde_json::from_str(&fs::read_to_string(&path).expect("read entry"))
                .expect("entry JSON")
        })
        .collect()
}

/// The guard never rewrites a call: Claude Code's auto mode refused Agent calls a
/// PreToolUse hook had rewritten. A brief goes to the handoff instead.
fn assert_handed_over_without_rewrite(out: &HookOutput, work: &Path, agent_type: &str) {
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert!(
        !out.stdout.contains("updatedInput") && !out.stdout.contains("permissionDecision"),
        "the call was rewritten: stdout={}",
        out.stdout
    );
    let expected = json!({
        "session_id": "parent-session", "prompt_id": "turn-1",
        "agent_type": agent_type, "brief": BRIEF,
    });
    assert_eq!(handoff_entries(work), vec![expected]);
}

/// The advisory rides on the first spawn of a session only, both out of a
/// stage (a TMPDIR ledger) and in one (`hooks/spawns/<session>/<agent>.tsv`).
#[test]
fn first_spawn_of_a_session_carries_the_skill_advisory_once() {
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    let input = json!({"subagent_type": "Explore", "prompt": "locate the symbol"});
    let work_dir = work.path().to_string_lossy().into_owned();
    let stage_env = [
        ("LOOM_STAGE_ID", "test-stage"),
        ("LOOM_WORK_DIR", work_dir.as_str()),
        ("LOOM_SESSION_ID", "test-session"),
    ];

    for env in [&[][..], &stage_env[..]] {
        let first = run_hook(&hook, "Task", input.clone(), cwd.path(), home.path(), env);
        let second = run_hook(&hook, "Task", input.clone(), cwd.path(), home.path(), env);
        assert!(
            first.stdout.contains("loom-orchestration"),
            "{}",
            first.stdout
        );
        assert!(
            !second.stdout.contains("loom-orchestration"),
            "{}",
            second.stdout
        );
    }
    assert!(work
        .path()
        .join("hooks/spawns/test-session/main.tsv")
        .is_file());
}

#[test]
fn explore_without_definition_resolves_builtin_haiku() {
    assert_builtin_model("Explore", "haiku");
}

#[test]
fn claude_code_guide_without_definition_resolves_builtin_sonnet() {
    assert_builtin_model("claude-code-guide", "sonnet");
}

fn assert_builtin_model(agent: &str, expected: &str) {
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    let out = gated_task(
        &hook,
        json!({"subagent_type": agent}),
        cwd.path(),
        home.path(),
        work.path(),
    );

    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert!(
        !out.stdout.contains("updatedInput"),
        "the call was rewritten: stdout={}",
        out.stdout
    );
    let row: Value = serde_json::from_str(&read_spawn_line(work.path())).expect("spawn line");
    assert_eq!(row["model"], expected);
    assert_eq!(row["model_source"], "table");
}

/// Run an `Explore` spawn with an explicit `model`; return the escalation
/// warning text, if any.
fn explore_escalation_warning(model: &str, definition: Option<&str>) -> Option<String> {
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    if let Some(tier) = definition {
        write_agent_def(cwd.path(), "Explore", tier);
    }
    let input = json!({
        "subagent_type": "Explore", "model": model,
        "prompt": "locate the symbol",
    });
    let out = gated_task(&hook, input, cwd.path(), home.path(), work.path());
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    if out.stdout.trim().is_empty() {
        return None;
    }
    let v: Value = serde_json::from_str(out.stdout.trim()).expect("parse hook output");
    get_str(&v, &["hookSpecificOutput", "additionalContext"])
        .filter(|ctx| ctx.contains("escalation"))
        .map(str::to_owned)
}

#[test]
fn explore_sonnet_is_not_an_escalation_but_opus_is() {
    assert_eq!(explore_escalation_warning("sonnet", None), None);
    assert_eq!(explore_escalation_warning("haiku", None), None);
    let warn = explore_escalation_warning("opus", None).expect("opus on Explore warns");
    assert!(warn.contains("LOOM_HOOK_WARN:"), "ctx={warn}");
}

#[test]
fn explore_definition_tier_still_warns_on_sonnet() {
    let warn = explore_escalation_warning("sonnet", Some("haiku"))
        .expect("sonnet above a defined haiku Explore warns");
    assert!(warn.contains("LOOM_HOOK_WARN:"), "ctx={warn}");
}

#[test]
fn typed_spawn_brief_is_handed_over_and_the_call_is_not_rewritten() {
    require_gate_visible!("typed_spawn_brief_is_handed_over_and_the_call_is_not_rewritten");
    let (fixture, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    write_agent_def(cwd.path(), "loom-software-engineer", "sonnet");
    let stub_bin = install_worker_brief_stub(fixture.path());
    let tool_input = json!({
        "subagent_type": "loom-software-engineer",
        "description": "scoped task",
        "prompt": "preserve quotes: ' \" and unicode λ\n",
    });

    let out = run_with_worker_brief(
        &hook,
        tool_input.clone(),
        cwd.path(),
        home.path(),
        work.path(),
        &stub_bin,
        &brief_response(),
    );

    assert_handed_over_without_rewrite(&out, work.path(), "loom-software-engineer");
    assert_eq!(
        fs::read_to_string(stub_bin.join("calls")).expect("read calls"),
        "hook worker-brief\n"
    );
    let forwarded: Value = serde_json::from_str(
        &fs::read_to_string(stub_bin.join("stdin")).expect("read forwarded stdin"),
    )
    .expect("parse forwarded stdin");
    assert_eq!(forwarded, spawn_payload(tool_input));
}

#[test]
fn typed_spawn_without_definition_or_model_is_handed_its_brief() {
    require_gate_visible!("typed_spawn_without_definition_or_model_is_handed_its_brief");
    let (fixture, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    let stub_bin = install_worker_brief_stub(fixture.path());

    let out = run_with_worker_brief(
        &hook,
        json!({"subagent_type": "unknown-worker", "prompt": "an unknown-worker prompt"}),
        cwd.path(),
        home.path(),
        work.path(),
        &stub_bin,
        &brief_response(),
    );

    assert_handed_over_without_rewrite(&out, work.path(), "unknown-worker");
}

#[test]
fn handed_over_brief_keeps_the_warning_context() {
    require_gate_visible!("handed_over_brief_keeps_the_warning_context");
    let (fixture, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    write_agent_def(cwd.path(), "loom-software-engineer", "sonnet");
    let stub_bin = install_worker_brief_stub(fixture.path());
    let tool_input = json!({
        "subagent_type": "loom-software-engineer",
        "model": "opus",
        "prompt": "escalated task",
    });

    let out = run_with_worker_brief(
        &hook,
        tool_input,
        cwd.path(),
        home.path(),
        work.path(),
        &stub_bin,
        &brief_response(),
    );

    assert_handed_over_without_rewrite(&out, work.path(), "loom-software-engineer");
    let value: Value = serde_json::from_str(out.stdout.trim()).expect("parse hook output");
    let context =
        get_str(&value, &["hookSpecificOutput", "additionalContext"]).expect("warning context");
    assert!(context.contains("LOOM_HOOK_WARN:") && context.contains("escalation"));
}

/// A spawn with no brief still leaves an entry, a marker with a null brief, so a
/// refused spawn's leftover is never the one entry the next start of its key claims.
#[test]
fn empty_or_failed_brief_leaves_a_marker_entry() {
    require_gate_visible!("empty_or_failed_brief_leaves_a_marker_entry");
    let (fixture, hook) = setup_hook();
    let (home, cwd) = (temp(), temp());
    write_agent_def(cwd.path(), "loom-software-engineer", "sonnet");
    let stub_bin = install_worker_brief_stub(fixture.path());
    let tool_input = json!({"subagent_type": "loom-software-engineer", "prompt": "no selection"});
    let empty_work = temp();
    let failed_work = temp();

    let empty = run_with_worker_brief(
        &hook,
        tool_input.clone(),
        cwd.path(),
        home.path(),
        empty_work.path(),
        &stub_bin,
        "{}",
    );
    let failed = run_with_worker_brief(
        &hook,
        tool_input,
        cwd.path(),
        home.path(),
        failed_work.path(),
        &stub_bin,
        "__FAIL__",
    );

    assert_eq!(empty.code, 0, "stderr={}", empty.stderr);
    assert_eq!(empty.stdout, failed.stdout);
    let marker = json!({
        "session_id": "parent-session", "prompt_id": "turn-1",
        "agent_type": "loom-software-engineer", "brief": null,
    });
    assert_eq!(handoff_entries(empty_work.path()), vec![marker.clone()]);
    assert_eq!(handoff_entries(failed_work.path()), vec![marker]);
}

/// Regression: neither the guard nor its policy library may emit `updatedInput`
/// or a permission decision; Claude Code's auto mode refused rewritten Agent calls.
#[test]
fn spawn_guard_source_never_rewrites_a_call() {
    use loom::fs::permissions::constants::{HOOK_SPAWN_POLICY, HOOK_UNIT_CLAIMS};
    for (name, source) in [
        ("spawn-guard.sh", HOOK_SPAWN_GUARD),
        ("_spawn_policy.sh", HOOK_SPAWN_POLICY),
        ("_unit_claims.sh", HOOK_UNIT_CLAIMS),
    ] {
        assert!(
            !source.contains("updatedInput"),
            "{name} names updatedInput"
        );
        assert!(
            !source.contains("permissionDecision"),
            "{name} names permissionDecision"
        );
    }
}

#[test]
fn untyped_denied_spawn_never_invokes_worker_brief() {
    if skip_unless_gate_visible("gate::untyped_denied_spawn_never_invokes_worker_brief") {
        return;
    }
    let (fixture, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    let stub_bin = install_worker_brief_stub(fixture.path());

    let out = run_with_worker_brief(
        &hook,
        json!({"prompt": "untyped"}),
        cwd.path(),
        home.path(),
        work.path(),
        &stub_bin,
        &brief_response(),
    );

    assert_eq!(out.code, 2, "stderr={}", out.stderr);
    assert!(!stub_bin.join("calls").exists());
}
