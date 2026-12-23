//! Cross-surface consistency tests for the emitted STABLE PREFIX / signal
//! text - as opposed to `tests_doctrine.rs`'s BLOCK-A/BLOCK-B pinning, which
//! covers the static guidance surfaces (CLAUDE.md.template, agent
//! definitions, the plan-writer skill). Split out of `tests_doctrine.rs` (see
//! that file's module doc) purely to keep both files under the line-count
//! ceiling - this is the same doctrine-pinning mechanism, just scoped to what
//! `cache.rs` and `generate.rs` actually emit at runtime.

use std::fs;

use tempfile::TempDir;

use super::cache::{
    generate_integration_verify_stable_prefix, generate_knowledge_distill_stable_prefix,
    generate_stable_prefix, KNOWLEDGE_CONSUMPTION_CONTRACT,
};
use super::generate::generate_signal_with_metrics;
use super::helpers::GATE_FAILURE_RULE;
use super::test_prose::{stable_prefix_generators, CLAUDE_MD_TEMPLATE};
use super::tests::{create_test_session, create_test_stage, create_test_worktree};

/// The "settled stage" completion doctrine (`is the LAST act of your
/// session` / `post-completion work is LOST WORK`) must reach every stable
/// prefix, not just the two surfaces `cache.rs`'s own unit tests happen to
/// pin - a fourth generator added later gets no coverage from those two.
#[test]
fn settled_completion_doctrine_present_in_all_stable_prefixes() {
    for (name, generator) in stable_prefix_generators() {
        let prefix = generator();
        assert!(
            prefix.contains("is the LAST act of your session"),
            "{name} must frame `loom stage complete` as the session's LAST act"
        );
        assert!(
            prefix.contains("post-completion work is LOST WORK"),
            "{name} must warn that post-completion work is LOST WORK"
        );
    }
}

/// Every stage type lists review and a passing gate among its commit conditions
/// and sends gate failures that need edits through fix and review.
#[test]
fn every_stable_prefix_lists_review_and_gate_commit_conditions() {
    for (name, generator) in stable_prefix_generators() {
        let prefix = generator();
        assert!(
            prefix.contains(GATE_FAILURE_RULE),
            "{name} must send gate failures through fix and review"
        );
        let review = prefix.find("\n2. ").expect("review condition");
        let gate = prefix
            .find("\n3. The gate passed on the complete tree")
            .expect("gate condition");
        assert!(review < gate, "{name} must list review before the gate");
    }
}

/// The standard prefix carries the gate paragraph. Integration-verify keeps
/// its own gate paragraph.
#[test]
fn only_the_standard_prefix_carries_the_loom_check_gate_block() {
    let needle = "The gate runs itself";
    assert!(
        generate_stable_prefix().contains(needle),
        "the standard stable prefix must say the daemon starts the gate"
    );
    assert!(
        !generate_integration_verify_stable_prefix().contains(needle),
        "integration-verify keeps its own gate; the gate block must not reach its prefix"
    );
}

/// The subagent-response-budget block must frame the timeout as a check-in
/// cadence, not a deadline that licenses taking over a live subagent's work.
#[test]
fn subagent_budget_is_cadence_not_deadline_in_emitted_signal() {
    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().join(".loom").join("work");
    fs::create_dir_all(&work_dir).unwrap();

    let session = create_test_session();
    let worktree = create_test_worktree();
    let mut budgeted_stage = create_test_stage();
    budgeted_stage.subagent_timeout_secs = Some(900);

    let (signal_path, _) = generate_signal_with_metrics(
        &session,
        &budgeted_stage,
        &worktree,
        &[],
        None,
        None,
        &work_dir,
    )
    .unwrap();
    let content = fs::read_to_string(&signal_path).unwrap();

    assert!(
        content.contains("never a deadline on the subagent's own work"),
        "the block must say the budget is the idle threshold for a stall, never a \
         deadline on the subagent's own work"
    );
    assert!(
        content.contains("a stall is no proof of death"),
        "the block must describe idle time as a stall signal, matching the \
         orchestration skill, since the runtime proves death with separate probes"
    );
    assert!(
        content.contains("loom subagents watch"),
        "the signal must point the session at the sanctioned checking command, \
         not a hand-rolled poll loop"
    );
    assert!(
        !content.contains("report back within"),
        "the retired takeover doctrine must not resurface in the emitted block"
    );
    assert!(
        !content.contains("take the work over"),
        "the retired takeover doctrine must not resurface in the emitted block"
    );
}

/// A grep proves presence, never agreement - pin `KNOWLEDGE_CONSUMPTION_CONTRACT`
/// byte-for-byte against `CLAUDE.md.template`'s `## KNOWLEDGE-FIRST` section.
#[test]
fn knowledge_consumption_contract_agrees_with_claude_md_template() {
    let heading = "## KNOWLEDGE-FIRST";
    let start = CLAUDE_MD_TEMPLATE
        .find(heading)
        .expect("template needs a ## KNOWLEDGE-FIRST section")
        + heading.len();
    let rest = &CLAUDE_MD_TEMPLATE[start..];
    let end = rest
        .find("\n---")
        .expect("## KNOWLEDGE-FIRST must be followed by ---");
    let block = rest[..end].trim();
    assert_eq!(block, KNOWLEDGE_CONSUMPTION_CONTRACT.trim(), "CLAUDE.md.template's ## KNOWLEDGE-FIRST body must match cache::KNOWLEDGE_CONSUMPTION_CONTRACT byte-for-byte (see doc/loom/knowledge/mistakes/doctrine-and-acceptance.md)");
}

#[test]
fn integration_verify_prefix_retains_required_quality_and_isolation_guards() {
    let prefix = generate_integration_verify_stable_prefix();

    for needle in [
        "## Integration Verification Context",
        "FINAL QUALITY GATE",
        "ZERO TOLERANCE",
        "pre-existing",
        "too trivial",
        "Isolation Boundaries",
        "Path Boundaries",
        "## Execution Rules",
        "knowledge-distill stage",
        "worktree ROOT directory",
        "Exit code 0 does NOT mean success",
        "warnings even when tests pass",
        "is a BLOCKER, not a workaround",
        "every finding FIXED",
        "Build/test/sandbox",
        "Knowledge Brief",
        "Binding rules: ~/.claude/CLAUDE.md",
        "INTEGRATION-VERIFY OVERRIDE",
        "does NOT apply here",
        "ALL",
        "NOTHING",
    ] {
        assert!(
            prefix.contains(needle),
            "IV prefix lost required guard: {needle}"
        );
    }
}

#[test]
fn integration_verify_prefix_retains_required_review_and_doctrine_guards() {
    let prefix = generate_integration_verify_stable_prefix();

    for needle in [
        "REVIEW",
        "loom-security-audit",
        "spawn these as PARALLEL subagents",
        "OWASP Top 10",
        "**Performance**",
        "**Build/test/sandbox** — spawn this one as `loom-software-engineer`",
        "**Functional** — spawn this one as `loom-software-engineer`",
        "Mini Adversarial Code Review",
        "search the WHOLE codebase",
    ] {
        assert!(
            prefix.contains(needle),
            "IV prefix lost review guard: {needle}"
        );
    }
    for dimension in [
        "**Code quality & architecture**",
        "**Idiomatic code**",
        "**Security**",
        "**Wiring**",
        "**Dead & unnecessary code**",
        "**No duplication (DRY)**",
    ] {
        assert!(
            prefix.contains(dimension),
            "IV prefix lost review dimension: {dimension}"
        );
    }
    assert!(
        prefix.contains("review it against the plan's stage briefs"),
        "IV prefix lost the plan-wide briefs instruction of the Performance dimension"
    );
    assert!(!prefix.contains("Knowledge Distillation (MANDATORY)"));
    assert!(!prefix.contains("Agent Teams"));
    assert!(!prefix.contains("loom subagents watch"));
}

#[test]
fn integration_verify_prefix_assigns_one_canonical_gate_owner() {
    let prefix = generate_integration_verify_stable_prefix();

    for needle in [
        "`loom check integration-verify` carries the COMPLETE suite",
        "every full run goes through `loom check integration-verify [--criterion <n>]`, never a bare test runner",
        "immutable tree, environment, and criterion contract",
        "Give the build/test verifier the check summaries and evidence pointers",
        "Reviewers inspect independently and run no check",
        "those are additional evidence, never a substitute",
        "command, real exit, criterion verdict, input/contract identity, elapsed time",
        "evidence pointer when available",
        "A missing receipt means run the check",
        "orchestrator re-evaluates invalidated checks",
        "only the failed checks run again",
        "stale evidence never waives a failing gate",
        "its verdict can list criteria it did not select",
        "The daemon starts that gate with the session",
        "runs nothing on an unchanged tree",
    ] {
        assert!(
            prefix.contains(needle),
            "IV ownership doctrine lost: {needle}"
        );
    }
    assert!(prefix.contains("every acceptance criterion the plan gives this stage"));
    assert!(
        !prefix.contains("Give reviewers the check summaries"),
        "reviewers run before the gate is read and get no check summaries"
    );
    assert!(
        !prefix.contains("cargo clippy"),
        "the IV prefix names no language's gate commands"
    );
    assert!(
        !prefix.contains(concat!("AT MOST ONE ", "narrowly")),
        "IV carries no standard-stage test rule"
    );
    assert!(
        !prefix.contains("tell every build/test/sandbox or functional verifier you spawn"),
        "the retired blanket verifier assignment must not return"
    );
}

/// The subagent preamble reaches every typed spawn, integration-verify reviewers
/// included: it exempts them from the test rule and routes their full runs
/// through `loom check integration-verify`.
#[test]
fn subagent_preamble_routes_iv_full_runs_through_loom_check() {
    use crate::fs::permissions::constants::HOOK_SUBAGENT_PREAMBLE;

    for needle in [
        "- EXCEPTION - integration-verify stages are exempt from the test rule",
        "through `loom check integration-verify [--criterion <n>]`, never as a",
        "- A subagent never runs the stage's full gate; in integration-verify stages",
    ] {
        assert!(
            HOOK_SUBAGENT_PREAMBLE.contains(needle),
            "the subagent preamble lost: {needle}"
        );
    }
    assert!(
        !HOOK_SUBAGENT_PREAMBLE.contains("if you were spawned to review or"),
        "the preamble must not restore the retired blanket verifier assignment"
    );
    assert!(
        !HOOK_SUBAGENT_PREAMBLE.contains(concat!("reviewers run only ", "targeted checks")),
        "the preamble must not limit integration-verify reviewers to targeted checks"
    );
    assert!(
        generate_integration_verify_stable_prefix().contains("loom check integration-verify"),
        "the integration-verify prefix must route full suite runs through loom check"
    );
}

/// Step 1 of the distillation workflow must tell the agent to work the
/// grouped pending list (`loom memory pending --group`) before it reaches
/// step 2's loose `loom memory show --all` review, per the memory-grouping
/// contract `append_pending_group_step` implements
/// (`orchestrator/signals/cache/distill_ordering.rs`).
#[test]
fn knowledge_distill_prefix_runs_pending_group_before_step_two() {
    let prefix = generate_knowledge_distill_stable_prefix();

    let group_step = prefix.find("loom memory pending --group");
    let step_two = prefix.find("RECORD your findings");

    assert!(
        group_step.is_some(),
        "distill prefix must instruct the agent to run `loom memory pending --group`"
    );
    assert!(
        step_two.is_some(),
        "distill prefix must still contain step 2's RECORD your findings text"
    );
    assert!(
        group_step.unwrap() < step_two.unwrap(),
        "the pending-group step must appear before step 2, got prefix: {prefix}"
    );
}

#[test]
fn integration_verify_prefix_is_stable() {
    assert_eq!(
        generate_integration_verify_stable_prefix(),
        generate_integration_verify_stable_prefix(),
        "Integration-verify stable prefix should be deterministic"
    );
}
