//! Contracts for the delegation doctrine: the lead rule reads the same on every
//! guidance surface, a lead delegates its reading, the coordinator preamble names
//! agent types only as `name = tier` pairs, and the byte caps hold.

use super::test_prose::{
    collapse_whitespace, CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL,
};

const LEAD_ENGINEER_AGENT: &str = include_str!("../../../../agents/loom-lead-engineer.md");
const ADVISOR_AGENT: &str = include_str!("../../../../agents/loom-advisor.md");
const README: &str = include_str!("../../../../README.md");
const AUTHORING_DETAIL: &str =
    include_str!("../../../../skills/loom-plan-writer/references/authoring-detail.md");
const PARALLELIZATION: &str =
    include_str!("../../../../skills/loom-plan-writer/references/parallelization.md");

const CLAUDE_MD_TEMPLATE_CAP: usize = 21_000;
const ORCHESTRATION_SKILL_CAP: usize = 25_600;
const LEAD_RULE: &str = "share a design decision";
const NEGATIONS: [&str; 4] = ["not", "never", "no", "don't"];

/// True when some occurrence of `phrase` in `text` has no negation word in the
/// 40 characters before it.
fn has_positive_occurrence(text: &str, phrase: &str) -> bool {
    text.match_indices(phrase).any(|(at, _)| {
        let before: Vec<char> = text[..at].chars().collect();
        let window: String = before[before.len().saturating_sub(40)..].iter().collect();
        !window
            .split(|c: char| !(c.is_alphanumeric() || c == '\''))
            .any(|word| NEGATIONS.contains(&word.to_lowercase().as_str()))
    })
}

/// The fenced block of the orchestration skill that opens the coordinator preamble.
fn coordinator_preamble() -> String {
    let mut blocks = Vec::new();
    let mut current: Option<Vec<&str>> = None;
    for line in ORCHESTRATION_SKILL.lines() {
        match current.as_mut() {
            None if line.trim_start().starts_with("```") => current = Some(Vec::new()),
            None => {}
            Some(_) if line.trim_start().starts_with("```") => {
                blocks.push(current.take().unwrap().join("\n"));
            }
            Some(body) => body.push(line),
        }
    }
    blocks
        .into_iter()
        .find(|block| {
            block.starts_with("CLAUDE.md is already in your context")
                && block.contains("COORDINATOR ROLE")
        })
        .expect("skills/loom-orchestration/SKILL.md has no coordinator preamble block")
}

#[test]
fn the_lead_rule_agrees_on_every_surface() {
    let surfaces = [
        ("CLAUDE.md.template", CLAUDE_MD_TEMPLATE),
        ("skills/loom-orchestration/SKILL.md", ORCHESTRATION_SKILL),
        ("skills/loom-plan-writer/SKILL.md", PLAN_WRITER_SKILL),
        (
            "skills/loom-plan-writer/references/authoring-detail.md",
            AUTHORING_DETAIL,
        ),
        ("agents/loom-lead-engineer.md", LEAD_ENGINEER_AGENT),
        ("README.md", README),
    ];
    for (label, raw) in surfaces {
        let text = collapse_whitespace(raw);
        assert!(text.contains(LEAD_RULE), "{label} lacks {LEAD_RULE:?}");
        for retired in [
            "design and integration need one owner",
            "one design and integration owner",
            "needing one design owner",
        ] {
            assert!(
                !text.contains(retired),
                "{label} still states the older lead condition {retired:?}"
            );
        }
        assert!(
            has_positive_occurrence(&text, LEAD_RULE),
            "{label} states {LEAD_RULE:?} only in a negated clause"
        );
    }
}

#[test]
fn a_lead_delegates_its_reading() {
    let lead = collapse_whitespace(LEAD_ENGINEER_AGENT);
    for needle in [
        "never sweep the codebase yourself",
        "loom knowledge context --query",
        "`Explore`",
        "still delegates it to one typed member",
    ] {
        assert!(
            lead.contains(needle),
            "agents/loom-lead-engineer.md lacks {needle:?}"
        );
    }
    let spawn_line = ADVISOR_AGENT
        .lines()
        .find(|line| line.starts_with("- Spawn only `Explore`"))
        .expect("agents/loom-advisor.md has no line starting \"- Spawn only `Explore`\"");
    assert!(
        spawn_line.contains("effort: medium"),
        "the advisor spawns Explore without `effort: medium`: {spawn_line:?}"
    );
    let preamble = coordinator_preamble();
    assert!(preamble.contains("Explore"), "preamble never names Explore");
    let role = "COORDINATOR ROLE - YOU ARE A SUBAGENT COORDINATING WORKERS (ONE LEVEL ONLY):";
    assert!(
        preamble.lines().any(|line| line.trim() == role),
        "preamble lost its line {role:?}"
    );
    for agent in [
        "loom-software-developer",
        "loom-software-engineer",
        "loom-senior-software-engineer",
        "loom-lead-engineer",
    ] {
        for (at, _) in preamble.match_indices(agent) {
            let rest = preamble[at + agent.len()..].trim_start_matches(' ');
            assert!(
                rest.starts_with('='),
                "preamble names {agent} bare, not as `{agent} = tier`: {:?}",
                &preamble[at..(at + agent.len() + 20).min(preamble.len())]
            );
        }
    }
    assert!(
        collapse_whitespace(PARALLELIZATION).contains("waves of at most three"),
        "parallelization.md lacks \"waves of at most three\""
    );
}

#[test]
fn byte_caps_hold() {
    assert!(
        CLAUDE_MD_TEMPLATE.len() <= CLAUDE_MD_TEMPLATE_CAP,
        "CLAUDE.md.template is {} bytes, over {CLAUDE_MD_TEMPLATE_CAP}",
        CLAUDE_MD_TEMPLATE.len()
    );
    assert!(
        collapse_whitespace(CLAUDE_MD_TEMPLATE).contains("never sweeps the codebase itself"),
        "CLAUDE.md.template lacks the no-sweep rule"
    );
    assert!(
        ORCHESTRATION_SKILL.len() <= ORCHESTRATION_SKILL_CAP,
        "skills/loom-orchestration/SKILL.md is {} bytes, over {ORCHESTRATION_SKILL_CAP}",
        ORCHESTRATION_SKILL.len()
    );
    assert!(
        collapse_whitespace(ORCHESTRATION_SKILL).contains(LEAD_RULE),
        "skills/loom-orchestration/SKILL.md lacks {LEAD_RULE:?}"
    );
}
