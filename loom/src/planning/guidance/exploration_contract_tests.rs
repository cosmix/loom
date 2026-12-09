//! Contracts for delegated exploration in planning: the session brief carries a
//! "Finding out how the code works" section and the plan-writer skill states the
//! same rule.

use std::fs;

use tempfile::TempDir;

use super::{brief, AuthoringStart};
use crate::assets::PLAN_PLUGIN;
use crate::planning::project::Project;

const PLAN_WRITER_SKILL: &str = include_str!("../../../../skills/loom-plan-writer/SKILL.md");
const SECTION: &str = "## Finding out how the code works";

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn common_brief() -> String {
    let temp: TempDir = tempfile::tempdir().unwrap();
    fs::create_dir(temp.path().join("doc")).unwrap();
    let project = Project::load(temp.path()).unwrap();
    brief::common_brief(
        &AuthoringStart::Message { paths: Vec::new() },
        &project,
        None,
    )
    .unwrap()
}

/// The lines from the line equal to `heading` up to the next line starting `end`.
fn block(text: &str, heading: &str, end: &str, label: &str) -> String {
    let mut lines = text.lines().skip_while(|line| line.trim_end() != heading);
    assert!(lines.next().is_some(), "{label} has no {heading:?} line");
    let body: Vec<_> = lines.take_while(|line| !line.starts_with(end)).collect();
    collapse_whitespace(&body.join("\n"))
}

fn line_index(lines: &[&str], heading: &str) -> usize {
    lines
        .iter()
        .position(|line| line.trim_end() == heading)
        .unwrap_or_else(|| panic!("the common brief has no {heading:?} line"))
}

#[test]
fn the_session_brief_delegates_exploration() {
    let text = common_brief();
    let lines: Vec<&str> = text.lines().collect();
    let questions = line_index(&lines, "## Questions and background work");
    let section = line_index(&lines, SECTION);
    let documents = line_index(&lines, "## The documents are the truth");
    assert!(
        questions < section && section < documents,
        "{SECTION:?} must sit after \"## Questions and background work\" and before \
         \"## The documents are the truth\""
    );
    let body = block(&text, SECTION, "## ", "the common brief");
    for needle in [
        "loom knowledge context --query",
        "loom map",
        "`Explore`",
        "model: haiku",
        "model: sonnet",
        "effort: medium",
        "Never sweep the codebase yourself",
    ] {
        assert!(body.contains(needle), "{SECTION:?} lacks {needle:?}");
    }
}

#[test]
fn the_plan_writer_states_the_same_rule() {
    let label = "skills/loom-plan-writer/SKILL.md";
    let explore = block(PLAN_WRITER_SKILL, "### Explore first", "### ", label);
    for needle in [
        "loom knowledge context --query",
        "loom map",
        "model: haiku",
        "effort: medium",
        "never sweeps the codebase itself",
    ] {
        assert!(
            explore.contains(needle),
            "\"### Explore first\" lacks {needle:?}"
        );
    }
    let section_one = block(
        PLAN_WRITER_SKILL,
        "## 1. Ground Every Claim (READ THE SEAM)",
        "## ",
        label,
    );
    assert!(
        section_one.contains("counts as the read"),
        "Section 1 lacks \"counts as the read\""
    );
    assert!(
        !section_one.contains("read the complete relevant behavior"),
        "Section 1 still tells the planner to read the complete relevant behavior itself"
    );
    let plan_step = PLAN_PLUGIN
        .iter()
        .find_map(|&(path, text)| (path == "skills/plan/SKILL.md").then_some(text))
        .expect("missing embedded asset: skills/plan/SKILL.md");
    assert!(
        collapse_whitespace(plan_step).contains("Finding out how the code works"),
        "skills/plan/SKILL.md never points at the brief's \"Finding out how the code works\""
    );
}
