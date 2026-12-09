//! Frozen contract: the orchestration skill's Session start section sends the orchestrator to the
//! knowledge index and the code graph first, and delegates exploration instead of sweeping.

use super::test_prose::{collapse_whitespace, ORCHESTRATION_SKILL};

const REQUIRED: [&str; 9] = [
    "knowledge `INDEX.md`",
    "unless the project configures another docs root",
    "loom knowledge context --query",
    "loom map --outline|--find-all|--impact",
    "`Explore` subagent",
    "`model: haiku`",
    "sonnet",
    "`effort: medium`",
    "never sweeps the codebase itself",
];

/// The body of the `## Session start` section, up to the next `## ` heading.
fn session_start() -> &'static str {
    let marker = "\n## Session start\n";
    let start = ORCHESTRATION_SKILL
        .find(marker)
        .expect("the orchestration skill has a `## Session start` section")
        + marker.len();
    let body = &ORCHESTRATION_SKILL[start..];
    let end = body.find("\n## ").unwrap_or(body.len());
    &body[..end]
}

#[test]
fn session_start_names_knowledge_the_graph_and_delegation() {
    let section = collapse_whitespace(session_start());
    for phrase in REQUIRED {
        assert!(
            section.contains(phrase),
            "Session start lacks {phrase:?}: {section}"
        );
    }
    let index = section
        .find("knowledge `INDEX.md`")
        .expect("Session start names the knowledge INDEX.md");
    let signals = section
        .find(".loom/work/signals/")
        .expect("Session start names .loom/work/signals/");
    assert!(
        index < signals,
        "the knowledge INDEX.md comes before the signal file"
    );
}
