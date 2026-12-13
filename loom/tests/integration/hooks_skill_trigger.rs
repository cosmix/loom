//! Integration tests for the skill-trigger UserPromptSubmit hook.

use loom::fs::permissions::constants::HOOK_SKILL_TRIGGER;

#[path = "hooks_skill_trigger_fixture.rs"]
mod fixture;
use fixture::*;

const THREE_SKILL_PROMPT: &str =
    "build a react jsx form in typescript and ship it in docker dockerfile";

#[test]
fn every_qualifying_skill_is_one_line_with_its_path() {
    if skip_unless_python3("hooks_skill_trigger::every_qualifying_skill_is_one_line_with_its_path")
    {
        return;
    }
    let home = FakeHome::new();
    let (_hook_dir, hook) = install_hook();
    let out = run_hook(&hook, &home, THREE_SKILL_PROMPT, None, false);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let ctx = additional_context(&out.stdout);
    let positions: Vec<usize> = ["loom-docker", "loom-react", "loom-typescript"]
        .iter()
        .map(|name| {
            let line = assert_skill_line(&ctx, name, &home.catalog_skill_md(name));
            ctx.find(line).expect("line is part of the context")
        })
        .collect();
    assert!(
        positions.windows(2).all(|pair| pair[0] < pair[1]),
        "unexpected line order: {ctx}"
    );
    assert!(!ctx.contains("loom-skills"), "unexpected loader: {ctx}");
    assert_no_retired_wording(&ctx);
}

#[test]
fn ranking_is_deterministic_across_hash_seeds() {
    if skip_unless_python3("hooks_skill_trigger::ranking_is_deterministic_across_hash_seeds") {
        return;
    }
    let (_hook_dir, hook) = install_hook();
    let prompt = THREE_SKILL_PROMPT;
    let mut outputs = Vec::new();
    for seed in ["0", "1", "2", "3"] {
        // A fresh FakeHome (and so a fresh once-per-session ledger) per seed:
        // this test is about sort-order determinism across hash seeds, not
        // the ledger, and re-running the identical prompt against one ledger
        // would suggest nothing from the second call on.
        let home = FakeHome::new();
        let out = run_hook(&hook, &home, prompt, Some(seed), false);
        assert_eq!(out.code, 0, "seed {seed}: stderr={}", out.stderr);
        // Each FakeHome is a different directory and the lines name paths in it.
        outputs.push((seed, home.without_home_path(&out.stdout)));
    }
    let (first_seed, first_stdout) = &outputs[0];
    for (seed, stdout) in &outputs[1..] {
        assert_eq!(
            first_stdout, stdout,
            "seed {seed} output differs from seed {first_seed}"
        );
    }
}

#[test]
fn no_loader_line_in_any_output() {
    if skip_unless_python3("hooks_skill_trigger::no_loader_line_in_any_output") {
        return;
    }
    let home = FakeHome::new();
    let (_hook_dir, hook) = install_hook();
    let out = run_hook(&hook, &home, "skills for react", None, false);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert!(
        out.stdout.trim().is_empty(),
        "one hit per skill should qualify nothing: {}",
        out.stdout
    );
    let out = run_hook(&hook, &home, "the skill and the skills", None, false);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let ctx = additional_context(&out.stdout);
    assert_skill_line(&ctx, "loom-skills", &home.core_skill_md("loom-skills"));
    assert_eq!(ctx.lines().filter(|l| l.starts_with("  -")).count(), 1);
    assert_no_retired_wording(&ctx);
}

#[test]
fn single_match_is_one_line_with_path() {
    if skip_unless_python3("hooks_skill_trigger::single_match_is_one_line_with_path") {
        return;
    }
    let home = FakeHome::new();
    let (_hook_dir, hook) = install_hook();
    let out = run_hook(&hook, &home, "docker dockerfile", None, false);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let ctx = additional_context(&out.stdout);
    assert_skill_line(&ctx, "loom-docker", &home.catalog_skill_md("loom-docker"));
    assert!(
        !ctx.contains("loom-react") && !ctx.contains("loom-typescript"),
        "unexpected extra skill matched: {ctx}"
    );
    assert_no_retired_wording(&ctx);
}

#[test]
fn core_and_catalogued_skills_name_their_installed_path() {
    if skip_unless_python3(
        "hooks_skill_trigger::core_and_catalogued_skills_name_their_installed_path",
    ) {
        return;
    }
    let home = FakeHome::new();
    let (_hook_dir, hook) = install_hook();
    // "plan" is a stopword, no longer a name match for loom-plan-writer on
    // a mere prefix; "plan" and "writer" together are two distinct
    // single-word hits, real evidence under the new rule.
    let prompt = "plan a writer app for react jsx in typescript";
    let out = run_hook(&hook, &home, prompt, None, false);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let ctx = additional_context(&out.stdout);
    let core = home.core_skill_md("loom-plan-writer");
    assert_skill_line(&ctx, "loom-plan-writer", &core);
    for name in ["loom-react", "loom-typescript"] {
        assert_skill_line(&ctx, name, &home.catalog_skill_md(name));
    }
    assert_no_retired_wording(&ctx);
}

#[test]
fn cap_limits_flood() {
    if skip_unless_python3("hooks_skill_trigger::cap_limits_flood") {
        return;
    }
    let home = FakeHome::new();
    let (_hook_dir, hook) = install_hook();
    let prompt: Vec<String> = (0..10).map(|i| format!("alpha{i} beta{i}")).collect();
    let out = run_hook(&hook, &home, &prompt.join(" "), None, false);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    let ctx = additional_context(&out.stdout);
    let skill_lines: Vec<&str> = ctx.lines().filter(|l| l.starts_with("  -")).collect();
    assert_eq!(skill_lines.len(), 5, "expected exactly 5 lines: {ctx}");
    assert_no_retired_wording(&ctx);
}

#[path = "hooks_skill_trigger_codex.rs"]
mod codex;

#[path = "hooks_skill_trigger_evidence.rs"]
mod evidence;

#[path = "hooks_skill_trigger_reach.rs"]
mod reach;
