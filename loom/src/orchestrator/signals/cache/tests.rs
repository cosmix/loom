//! Verify signal cache metrics and stable-prefix guidance.

use super::*;

#[test]
fn test_compute_hash_deterministic() {
    let content = "test content";
    let hash1 = compute_hash(content);
    let hash2 = compute_hash(content);
    assert_eq!(hash1, hash2);
    assert_eq!(hash1, "6ae8a75555209fd6");
}

#[test]
fn test_compute_hash_different_content() {
    let hash1 = compute_hash("content A");
    let hash2 = compute_hash("content B");
    assert_ne!(hash1, hash2);
}

#[test]
fn test_signal_metrics_from_sections() {
    let stable = "stable content here";
    let semi_stable = "semi-stable";
    let dynamic = "dynamic content";
    let recitation = "recitation at end";

    let metrics = SignalMetrics::from_sections(stable, semi_stable, dynamic, recitation);

    assert_eq!(metrics.stable_prefix_bytes, stable.len());
    assert_eq!(metrics.semi_stable_bytes, semi_stable.len());
    assert_eq!(metrics.dynamic_bytes, dynamic.len());
    assert_eq!(metrics.recitation_bytes, recitation.len());
    assert_eq!(
        metrics.signal_size_bytes,
        stable.len() + semi_stable.len() + dynamic.len() + recitation.len()
    );
    assert_eq!(metrics.estimated_tokens, metrics.signal_size_bytes / 4);
    assert!(!metrics.stable_prefix_hash.is_empty());
}

#[test]
fn test_generate_stable_prefix_contains_required_sections() {
    let prefix = generate_stable_prefix();

    assert!(prefix.contains("## Worktree Context"));
    assert!(prefix.contains("Isolation Boundaries"));
    assert!(prefix.contains("Path Boundaries"));
    assert!(prefix.contains("## Execution Rules"));
    assert!(prefix.contains("STAY IN THIS WORKTREE"));
    // working_dir reminder: acceptance runs from WORKTREE + working_dir
    assert!(prefix.contains("**working_dir Reminder:**"));
    // Completion sequence
    assert!(prefix.contains("When to Commit (ORCHESTRATOR ONLY"));
    assert!(prefix.contains("worktree ROOT directory"));
    // Mini adversarial code review before completion (all six dimensions)
    assert!(prefix.contains("Mini Adversarial Code Review"));
    assert!(prefix.contains("loom-code-reviewer"));
    assert!(prefix.contains("**Code quality & architecture**"));
    assert!(prefix.contains("**Idiomatic code**"));
    assert!(prefix.contains("**Security**"));
    assert!(prefix.contains("**Wiring**"));
    assert!(prefix.contains("**Dead & unnecessary code**"));
    assert!(prefix.contains("**No duplication (DRY)**"));
    assert!(prefix.contains("search the WHOLE codebase"));
    assert!(prefix.contains("tests actually exercise the change"));
    // Per-stage Knowledge Brief consumption contract
    assert!(prefix.contains("Knowledge Brief"));
    assert!(prefix.contains("loom knowledge context --stage"));
    // Subagent no-verify rule (implementation stages do not verify their own work)
    assert!(prefix.contains("VERIFICATION IS THE MAIN AGENT'S JOB - NOT YOURS"));
    assert!(prefix.contains("- Run the tests of the code YOU wrote with `loom test -- <command>`"));
    // Subagent context-ceiling doctrine (BLOCK-D): hook-reported only, never inferred
    assert!(prefix.contains("CONTEXT CEILING - HOOK-REPORTED ONLY"));
    assert!(prefix.contains("SUBAGENT CEILING REACHED"));
    // Regression guard: the IV-only carve-out must NOT leak into the standard
    // prefix. If this ever fails, the override was hoisted into the shared
    // no-verify block and every implementation subagent is now wrongly told
    // to run full build/test/lint suites.
    assert!(!prefix.contains("INTEGRATION-VERIFY OVERRIDE"));
    // Doctrine reaching the session via ~/.claude/CLAUDE.md is pointed at, not restated.
    assert!(prefix.contains("Binding rules: ~/.claude/CLAUDE.md"));
    let skill = "Skill(skill=\"loom-orchestration\")";
    assert!(prefix.contains(skill));
    assert!(generate_integration_verify_stable_prefix().contains(skill));
    assert!(!prefix.contains("Agent Teams"));
    assert!(!prefix.contains("Subagent Hierarchies"));
    assert!(!prefix.contains("loom subagents watch"));
    assert!(!prefix.contains("git add -A"));
}

#[test]
fn test_stable_prefix_is_stable() {
    let prefix1 = generate_stable_prefix();
    let prefix2 = generate_stable_prefix();
    assert_eq!(prefix1, prefix2, "Stable prefix should be deterministic");
}

#[test]
fn test_knowledge_stable_prefix_contains_required_sections() {
    let prefix = generate_knowledge_stable_prefix();

    assert!(prefix.contains("## Knowledge Stage Context"));
    assert!(prefix.contains("main repository"));
    assert!(prefix.contains("NO WORKTREE"));
    assert!(prefix.contains("COMMITS REQUIRED"));
    assert!(prefix.contains("git add"));
    assert!(prefix.contains("git commit"));
    assert!(prefix.contains("NO MERGING"));
    assert!(prefix.contains("## Execution Rules"));
    assert!(prefix.contains("loom knowledge update"));
    assert!(prefix.contains("loom stage complete"));
    // Points at CLAUDE.md rather than restating it
    assert!(prefix.contains("Binding rules: ~/.claude/CLAUDE.md"));
    assert!(!prefix.contains("Agent Teams"));
    assert!(!prefix.contains("loom subagents watch"));
    // Exhaustive mapping requirement
    assert!(prefix.contains("Exhaustively map"));
    assert!(prefix.contains("leave no major area unmapped"));
    // Per-stage Knowledge Brief consumption contract
    assert!(prefix.contains("Knowledge Brief"));
    // A knowledge write is verified by READING the file - there is no CLI
    // for it, so the prefix must hand over the paths instead of a command.
    // The retired verb is spelled with `concat!` so this file never carries
    // it contiguously: an acceptance criterion greps all of `loom/src` for
    // the deleted commands, and a guard that trips its own check is worse
    // than no guard (same reasoning as tests_doctrine.rs's RETIRED_PHRASES).
    assert!(prefix.contains("doc/loom/knowledge/<category>/<slug>.md"));
    assert!(!prefix.contains(concat!("loom knowledge ", "show")));
    // Documentation stage: emits only markdown, so NO code-review block
    assert!(!prefix.contains("Mini Adversarial Code Review"));
    // Pins the fact that this prefix never calls append_no_verify_block,
    // so it must not carry the implementation-stage no-verify rule.
    assert!(!prefix.contains("VERIFICATION IS THE MAIN AGENT'S JOB"));
    // Knowledge stages run single-agent (no subagents spawned), so the
    // subagent-only ceiling doctrine (BLOCK-D) must not appear either.
    assert!(!prefix.contains("CONTEXT CEILING - HOOK-REPORTED ONLY"));
}

#[test]
fn test_knowledge_stable_prefix_is_stable() {
    let prefix1 = generate_knowledge_stable_prefix();
    let prefix2 = generate_knowledge_stable_prefix();
    assert_eq!(
        prefix1, prefix2,
        "Knowledge stable prefix should be deterministic"
    );
}

#[test]
fn test_knowledge_distill_stable_prefix_contains_required_sections() {
    let prefix = generate_knowledge_distill_stable_prefix();

    // Knowledge distillation context
    assert!(prefix.contains("Knowledge Distillation"));
    assert!(prefix.contains("loom memory show --all"));
    assert!(prefix.contains("loom knowledge update") || prefix.contains("loom knowledge"),);
    assert!(prefix.contains("loom review"));

    // Isolation and path boundaries
    assert!(prefix.contains("Isolation Boundaries") || prefix.contains("Path Boundaries"),);

    // Must NOT contain IV-specific content
    assert!(!prefix.contains("ZERO TOLERANCE"));
    assert!(!prefix.contains("CODE REVIEW + VERIFICATION"));
    assert!(!prefix.contains("FINAL QUALITY GATE"));
    // Documentation stage: emits only markdown, so NO code-review block
    assert!(!prefix.contains("Mini Adversarial Code Review"));
    // Per-stage Knowledge Brief consumption contract
    assert!(prefix.contains("Knowledge Brief"));
    // Points at CLAUDE.md rather than restating it
    assert!(prefix.contains("Binding rules: ~/.claude/CLAUDE.md"));
    assert!(!prefix.contains("loom subagents watch"));
    // Tier routing, and the fact that the index needs no closing step: an
    // agent told it owes one but given no command will improvise, so the
    // prefix must state the regeneration is automatic.
    assert!(prefix.contains("regenerated automatically on every `loom knowledge update`"));
    assert!(prefix.contains("there is NO index step to run"));
    assert!(prefix.contains("loom knowledge annotate"));
    assert!(prefix.contains("loom knowledge check"));
    assert!(prefix.contains("Tier routing"));
    // Pins the fact that this prefix never calls append_no_verify_block,
    // so it must not carry the implementation-stage no-verify rule.
    assert!(!prefix.contains("VERIFICATION IS THE MAIN AGENT'S JOB"));
    // Distillation is single-agent (no subagents spawned), so the
    // subagent-only ceiling doctrine (BLOCK-D) must not appear either.
    assert!(!prefix.contains("CONTEXT CEILING - HOOK-REPORTED ONLY"));
    // Distill runs single-agent on sonnet: the prefix must forbid subagents
    // and must no longer carry the retired fan-out guidance.
    assert!(prefix.contains("Work single-agent — do NOT spawn subagents"));
    assert!(!prefix.contains("information-gathering subagents"));
    assert!(!prefix.contains("If you fan out"));
}

#[test]
fn test_knowledge_distill_stable_prefix_is_stable() {
    let prefix1 = generate_knowledge_distill_stable_prefix();
    let prefix2 = generate_knowledge_distill_stable_prefix();
    assert_eq!(
        prefix1, prefix2,
        "Knowledge-distill stable prefix should be deterministic"
    );
}
