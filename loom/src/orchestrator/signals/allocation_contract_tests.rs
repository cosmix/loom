//! Contracts for the model-allocation doctrine: opus runs at effort medium and
//! implements escalated work itself, the orchestration skill teaches that tier,
//! both review surfaces carry the frontend rules, and the signal's codex
//! doctrine names the sol tier beside terra and luna.

use super::format::format_codex_implementers_section;
use super::test_prose::{
    collapse_whitespace, CLAUDE_MD_TEMPLATE, CODE_REVIEWER_AGENT, ORCHESTRATION_SKILL,
    PLAN_WRITER_SKILL,
};
use crate::codex::{CodexLane, CODEX_IMPLEMENTER_EFFORT, CODEX_IMPLEMENTER_MODEL_SOL};
use crate::models::stage::{Implementer, Implementers};

const SENIOR_ENGINEER_AGENT: &str =
    include_str!("../../../../agents/loom-senior-software-engineer.md");
const LEAD_ENGINEER_AGENT: &str = include_str!("../../../../agents/loom-lead-engineer.md");
const CODE_REVIEW_SKILL: &str = include_str!("../../../../skills/loom-code-review/SKILL.md");

/// The lines between the first two `---` lines of a markdown file.
fn frontmatter_lines(text: &str) -> Vec<&str> {
    let mut lines = text.lines().skip_while(|line| line.trim() != "---");
    assert!(lines.next().is_some(), "file has no opening --- line");
    lines.take_while(|line| line.trim() != "---").collect()
}

/// The text from the `## <heading>` line up to the next `## ` heading.
fn section<'a>(text: &'a str, heading: &str, label: &str) -> Vec<&'a str> {
    let wanted = format!("## {heading}");
    let mut lines = text.lines().skip_while(|line| line.trim_end() != wanted);
    assert!(
        lines.next().is_some(),
        "{label} has no `{wanted}` heading line"
    );
    lines.take_while(|line| !line.starts_with("## ")).collect()
}

#[test]
fn senior_engineer_runs_at_medium_effort_and_implements() {
    let frontmatter = frontmatter_lines(SENIOR_ENGINEER_AGENT);
    assert!(
        frontmatter.iter().any(|line| line.trim() == "effort: medium"),
        "agents/loom-senior-software-engineer.md frontmatter must set `effort: medium`; got {frontmatter:?}"
    );
    for retired in ["not the implementer", "hand it to `loom-software-engineer`"] {
        assert!(
            !SENIOR_ENGINEER_AGENT.contains(retired),
            "agents/loom-senior-software-engineer.md still contains {retired:?}: an escalated \
             opus implementer must implement the work itself"
        );
    }
}

/// The lead is the one typed implementer that spawns: opus at medium, the
/// `Agent` tool, a team cap of 3, the orchestration skill loaded first, and no
/// recursion into another lead.
#[test]
fn lead_engineer_is_an_opus_orchestrator_of_a_small_team() {
    let frontmatter = frontmatter_lines(LEAD_ENGINEER_AGENT);
    for line in ["model: opus", "effort: medium", "maxTurns: 1000"] {
        assert!(
            frontmatter.iter().any(|l| l.trim() == line),
            "agents/loom-lead-engineer.md frontmatter must set `{line}`; got {frontmatter:?}"
        );
    }
    let tools = frontmatter
        .iter()
        .find_map(|l| l.strip_prefix("tools:"))
        .expect("agents/loom-lead-engineer.md declares its tools");
    assert!(
        tools.split(',').any(|tool| tool.trim() == "Agent"),
        "the lead spawns its team, so its tools must list Agent; got {tools:?}"
    );
    let body = collapse_whitespace(LEAD_ENGINEER_AGENT);
    for needle in [
        "Skill(skill=\"loom-orchestration\")",
        "At most 3 subagents out at once",
        "Never** spawn `loom-lead-engineer` (no recursion)",
        "Never run `loom subagents watch`",
    ] {
        assert!(
            body.contains(needle),
            "agents/loom-lead-engineer.md must carry {needle:?}"
        );
    }
}

/// Every surface that routes agent types names the lead.
#[test]
fn routing_surfaces_name_the_lead_engineer() {
    for (label, text) in [
        ("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
        ("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        ("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL),
    ] {
        assert!(
            text.contains("`loom-lead-engineer`"),
            "{label} must name `loom-lead-engineer`"
        );
    }
    assert!(
        CLAUDE_MD_TEMPLATE.contains("| `loom-lead-engineer` | Opus (effort medium) |"),
        "CLAUDE.md.template Rule 7 must carry the lead's table row"
    );
}

#[test]
fn orchestration_skill_names_opus_at_medium_effort() {
    let skill = collapse_whitespace(ORCHESTRATION_SKILL);
    assert!(
        skill.contains("OPUS (loom-senior-software-engineer, effort medium)"),
        "skills/loom-orchestration/SKILL.md must name `OPUS (loom-senior-software-engineer, \
         effort medium)` in Rule 7"
    );
    assert!(
        !skill.contains("`effort: xhigh`"),
        "skills/loom-orchestration/SKILL.md still teaches `effort: xhigh` for opus spawns"
    );
}

#[test]
fn both_review_surfaces_carry_the_frontend_rules() {
    let surfaces = [
        ("agents/loom-code-reviewer.md", CODE_REVIEWER_AGENT),
        ("skills/loom-code-review/SKILL.md", CODE_REVIEW_SKILL),
    ];
    for (label, text) in surfaces {
        let body = section(text, "Frontend changes", label).join("\n");
        for word in ["duplicate", "convention"] {
            assert!(
                body.contains(word),
                "{label}'s `## Frontend changes` section must contain {word:?}; got:\n{body}"
            );
        }
    }
}

#[test]
fn codex_section_names_the_sol_spawn_form() {
    assert_eq!(CODEX_IMPLEMENTER_MODEL_SOL, "gpt-6.2-sol");
    let implementers = Implementers::new(vec![Implementer::Codex, Implementer::Claude]);
    let section = format_codex_implementers_section(&implementers, &CodexLane::Native);
    let start_form = format!(
        "loom subagents start --provider codex --unit-id <unit-id> --brief <absolute brief path> --model <model> --effort {CODEX_IMPLEMENTER_EFFORT}"
    );
    let sol_option =
        format!("`--model {CODEX_IMPLEMENTER_MODEL_SOL}` for a substantial well-specified unit");
    assert!(
        section.contains(&start_form) && section.contains(&sol_option),
        "the Codex Implementers section must give the native start command and the sol tier rule:\n{section}"
    );
}
