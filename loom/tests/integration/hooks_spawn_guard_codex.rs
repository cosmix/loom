//! Spawn policy for Codex plugin agents.

use super::*;

const NATIVE_START: &str = "loom subagents start --provider codex --unit-id <unit> --brief <absolute brief path> --model <tier> --effort high";

#[test]
fn codex_plugin_spawns_outside_stages_keep_their_prompts() {
    let (_temp, hook) = setup_hook();
    let (home, cwd) = (temp(), temp());
    let input = json!({"subagent_type": "codex:codex-rescue", "model": "sonnet", "prompt": "task"});
    let out = run_hook(&hook, "Agent", input, cwd.path(), home.path(), &[]);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert!(
        !out.stdout.contains("updatedInput") && !out.stdout.contains("LOOM_HOOK_WARN"),
        "stdout={}",
        out.stdout
    );
}

#[test]
fn a_gated_stage_blocks_codex_plugin_agents() {
    if skip_unless_gate_visible("a_gated_stage_blocks_codex_plugin_agents") {
        return;
    }
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    let input = json!({"subagent_type": "codex:codex-rescue", "model": "sonnet", "prompt": "task"});
    let out = gated_task(&hook, input, cwd.path(), home.path(), work.path());
    assert_eq!(out.code, 2, "stderr={}", out.stderr);
    assert!(out.stdout.is_empty(), "stdout={}", out.stdout);
    assert!(
        out.stderr.contains(
            "Codex plugin agent codex:codex-rescue cannot be spawned inside a loom stage."
        ),
        "stderr={}",
        out.stderr
    );
    assert!(out.stderr.contains(NATIVE_START), "stderr={}", out.stderr);
}

#[test]
fn retired_agent_type_uses_the_normal_typed_spawn_path() {
    if skip_unless_gate_visible("retired_agent_type_uses_the_normal_typed_spawn_path") {
        return;
    }
    let (_temp, hook) = setup_hook();
    let (home, cwd, work) = (temp(), temp(), temp());
    let input = json!({"subagent_type": "loom-codex-forwarder", "prompt": "task"});
    let out = gated_task(&hook, input, cwd.path(), home.path(), work.path());
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let value: Value = serde_json::from_str(out.stdout.trim()).expect("parse hook output");
    let updated = &value["hookSpecificOutput"]["updatedInput"];
    assert_eq!(updated["prompt"], with_preamble("task"));
    assert!(updated.get("model").is_none(), "updatedInput={updated}");
}
