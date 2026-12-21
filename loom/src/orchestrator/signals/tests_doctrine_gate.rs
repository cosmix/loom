//! The daemon starts a standard stage's gate. The stable prefix and skill
//! describe how to read its result and how completion verifies every criterion.

use std::path::Path;

use super::cache::generate_stable_prefix;
use super::test_prose::{
    collapse_whitespace, CLAUDE_MD_TEMPLATE, CODE_REVIEWER_AGENT as CODE_REVIEWER,
    ORCHESTRATION_SKILL,
};
use super::v2_section::append_v2_section;
use crate::codex::limits::UNIT_DEADLINE_MS;
use crate::fs::permissions::constants::HOOK_SUBAGENT_PREAMBLE;
use crate::models::stage::{Stage, StageType};

const PLAN_TEMPLATE: &str =
    include_str!("../../../../skills/loom-plan-writer/references/plan-template.md");

/// Assembled so this file never contains the retired agent name as a literal.
const RETIRED_AGENT: &str = concat!("loom-", "verifier");

#[test]
fn the_retired_agent_definition_does_not_exist() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../agents/{RETIRED_AGENT}.md"));
    assert!(!path.exists(), "{} must stay deleted", path.display());
}

#[test]
fn no_gate_surface_names_the_retired_agent() {
    let prefix = generate_stable_prefix();
    for (label, text) in [
        ("standard stable prefix gate block", prefix.as_str()),
        ("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        ("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
        ("loom-hooks/_subagent-preamble.txt", HOOK_SUBAGENT_PREAMBLE),
        ("references/plan-template.md", PLAN_TEMPLATE),
    ] {
        assert!(
            !text.contains(RETIRED_AGENT),
            "{label} still assigns the daemon's gate to {RETIRED_AGENT}"
        );
    }
}

#[test]
fn gate_block_and_orchestration_skill_state_the_check_flow() {
    let prefix = generate_stable_prefix();
    for (label, text) in [
        ("standard stable prefix gate block", prefix.as_str()),
        ("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
    ] {
        for needle in ["loom check", "The gate runs itself"] {
            assert!(text.contains(needle), "{label} lost `{needle}`");
        }
    }
}

/// The standard signal and the orchestration skill both say that completion
/// verifies every criterion itself.
#[test]
fn signal_and_skill_state_that_completion_verifies_every_criterion() {
    let sentence = "verifies every criterion itself";
    let retired = concat!("no `loom check` ", "runs between");
    for (label, text) in [
        ("standard stable prefix", generate_stable_prefix().as_str()),
        ("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
    ] {
        assert!(text.contains(sentence), "{label} lost `{sentence}`");
        assert!(
            !text.contains(retired),
            "{label} still forbids a check before completion"
        );
    }
}

#[test]
fn gate_block_keeps_the_full_suite_behind_loom_check() {
    let prefix = generate_stable_prefix();
    assert!(
        prefix.contains("The full suite runs only through `loom check`"),
        "the standard prefix must send the full suite through `loom check`"
    );
    assert!(
        !prefix.contains("Never re-run what the check covers"),
        "the retired re-run ban must not return: a repeated check is cheap, not refused"
    );
}

#[test]
fn code_reviewer_judges_criteria_intent() {
    assert!(
        CODE_REVIEWER.contains("acceptance criterion") && CODE_REVIEWER.contains("intent"),
        "loom-code-reviewer must judge the diff against each acceptance criterion's intent"
    );
}

/// The reviewer is read-only and never sees the stage signal, so the criteria it
/// judges reach it only through the orchestrator's brief.
#[test]
fn orchestrator_pastes_the_acceptance_criteria_into_the_reviewer_brief() {
    let work_dir = tempfile::tempdir().expect("create a temporary work dir");
    let stage = Stage {
        id: "gate".to_string(),
        plan_version: 2,
        stage_type: StageType::Standard,
        ..Stage::default()
    };
    let mut gate = String::new();
    append_v2_section(&mut gate, &stage, work_dir.path());
    let needle =
        "paste the stage's acceptance criteria (with `exit_code` and `stdout_contains` where set)";

    for (label, text) in [
        ("the rendered review gate", gate.as_str()),
        ("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
    ] {
        let one_line = collapse_whitespace(text);
        assert!(
            one_line.contains(needle),
            "{label} must tell the orchestrator to `{needle}` into every reviewer brief"
        );
    }
    assert!(
        CODE_REVIEWER.contains("acceptance criterion in your brief"),
        "loom-code-reviewer must take the criteria from its brief, not a signal it never sees"
    );
}

#[test]
fn codex_job_doctrine_pins_sizing_and_brief_handoff() {
    use super::format::format_codex_implementers_section;
    use crate::models::stage::{Implementer, Implementers};

    let text = format_codex_implementers_section(
        &Implementers::new(vec![Implementer::Codex]),
        &crate::codex::CodexLane::Native,
    );
    let text = collapse_whitespace(&text);
    let unit_deadline = UNIT_DEADLINE_MS.to_string();
    for needle in [
        "ONE CONCERN",
        "250,000",
        "23,000",
        "gpt-6.1-terra",
        "50,000",
        "20,000",
        unit_deadline.as_str(),
        "only for a unit the plan marks as algorithmically hard",
        "pass its absolute path to `--brief`",
        "Loom copies the file at admission",
    ] {
        assert!(text.contains(needle), "codex doctrine lost {needle:?}");
    }
}

#[test]
fn orchestration_review_loop_names_the_reviewer_model_key() {
    let needle = "models.code_reviewer_model";
    assert!(
        ORCHESTRATION_SKILL.contains(needle),
        "review loop lost {needle:?}"
    );
}
