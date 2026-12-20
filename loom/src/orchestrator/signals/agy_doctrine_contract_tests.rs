//! Contracts for the agy lane on the guidance surfaces: the template and the
//! orchestration skill carry its tiers and launch commands, the lead engineer may
//! not start agy units, the plan-writer routes rows to agy without ranking lanes,
//! and the README documents the agy commands and keys with no default lane.

use super::test_prose::{
    collapse_whitespace, CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL,
};
use crate::agy::{AGY_MODEL_CARBON, AGY_MODEL_HELIUM, AGY_MODEL_NEON};

const LEAD_ENGINEER_AGENT: &str = include_str!("../../../../agents/loom-lead-engineer.md");
const README: &str = include_str!("../../../../README.md");
const AGY_IMPLEMENTERS: &str =
    include_str!("../../../../skills/loom-plan-writer/references/agy-implementers.md");

/// Asserts `text`, with whitespace collapsed so hard wraps do not matter,
/// contains every needle.
fn assert_contains_all(surface: &str, text: &str, needles: &[&str]) {
    let flat = collapse_whitespace(text);
    for needle in needles {
        assert!(flat.contains(needle), "{surface} lacks {needle:?}");
    }
}

#[test]
fn doctrine_names_the_agy_lane() {
    let models = [AGY_MODEL_HELIUM, AGY_MODEL_NEON, AGY_MODEL_CARBON];
    assert_contains_all("CLAUDE.md.template", CLAUDE_MD_TEMPLATE, &models);
    assert_contains_all(
        "CLAUDE.md.template",
        CLAUDE_MD_TEMPLATE,
        &["`loom subagents start --provider codex|agy`"],
    );
    assert_contains_all(
        "skills/loom-orchestration/SKILL.md",
        ORCHESTRATION_SKILL,
        &models,
    );
    assert_contains_all(
        "skills/loom-orchestration/SKILL.md",
        ORCHESTRATION_SKILL,
        &["--worker agy:<unit-id>"],
    );
    assert_contains_all(
        "agents/loom-lead-engineer.md",
        LEAD_ENGINEER_AGENT,
        &["Never start a native Codex or agy unit"],
    );
}

#[test]
fn plan_writer_teaches_agy_tiers() {
    assert_contains_all(
        "skills/loom-plan-writer/SKILL.md",
        PLAN_WRITER_SKILL,
        &[
            "references/agy-implementers.md",
            "`agy helium`",
            "`agy neon`",
            "no lane is first or default",
        ],
    );
    assert_contains_all(
        "skills/loom-plan-writer/references/agy-implementers.md",
        AGY_IMPLEMENTERS,
        &["loom agy status", "loom agy login"],
    );
}

#[test]
fn readme_documents_agy_without_a_default_lane() {
    assert_contains_all(
        "README.md",
        README,
        &[
            "loom agy login",
            "--agy-model",
            "pressure.agy_model",
            "--backend claude|codex|agy",
            "--provider codex|agy",
            "list order means nothing",
        ],
    );
    let flat = collapse_whitespace(README);
    for banned in ["first = preferred", "summary_agy"] {
        assert!(!flat.contains(banned), "README.md still holds {banned:?}");
    }
}
