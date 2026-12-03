//! Shared fixtures for the signal prose tests: the embedded template and skill
//! texts, whitespace-insensitive comparison, and the stable-prefix generators.

use super::cache::{
    generate_integration_verify_stable_prefix, generate_knowledge_distill_stable_prefix,
    generate_knowledge_stable_prefix, generate_stable_prefix,
};

pub(super) const CLAUDE_MD_TEMPLATE: &str = include_str!("../../../../CLAUDE.md.template");
pub(super) const ORCHESTRATION_SKILL: &str =
    include_str!("../../../../skills/loom-orchestration/SKILL.md");
pub(super) const PLAN_WRITER_SKILL: &str =
    include_str!("../../../../skills/loom-plan-writer/SKILL.md");
pub(super) const CODE_REVIEWER_AGENT: &str =
    include_str!("../../../../agents/loom-code-reviewer.md");

/// Collapse whitespace so prose assertions can ignore hard wraps.
pub(super) fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) type PrefixGenerator = fn() -> String;

pub(super) fn stable_prefix_generators() -> [(&'static str, PrefixGenerator); 4] {
    [
        ("generate_stable_prefix", generate_stable_prefix),
        (
            "generate_integration_verify_stable_prefix",
            generate_integration_verify_stable_prefix,
        ),
        (
            "generate_knowledge_distill_stable_prefix",
            generate_knowledge_distill_stable_prefix,
        ),
        (
            "generate_knowledge_stable_prefix",
            generate_knowledge_stable_prefix,
        ),
    ]
}
