//! Contracts for the logic prober: its agent definition is read-only plus
//! Bash on opus at high effort, the version 2 review gate tells the
//! orchestrator to spawn it on the first review round, and the reviewer turns
//! each confirmed probe into a finding.

use std::collections::BTreeSet;
use std::path::Path;

use super::test_prose::{collapse_whitespace, CODE_REVIEWER_AGENT};
use super::v2_section::append_v2_section;
use crate::models::stage::{Stage, StageType};

/// Read at run time: the file does not exist when the contracts freeze, and a
/// missing `include_str!` target would stop the whole lib test target.
fn prober_definition() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../agents/loom-logic-prober.md");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|err| panic!("{} must exist: {err}", path.display()))
}

/// The value of `key` in the YAML frontmatter delimited by `---` lines.
fn frontmatter_value(text: &str, key: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    lines
        .take_while(|line| line.trim() != "---")
        .find_map(|line| {
            let (k, v) = line.split_once(':')?;
            (k.trim() == key).then(|| v.trim().trim_matches(['"', '\'']).to_string())
        })
}

#[test]
fn prober_has_no_edit_tools() {
    let text = prober_definition();
    let tools = frontmatter_value(&text, "tools")
        .expect("the prober frontmatter must set `tools`; an absent key grants every tool");
    let actual: BTreeSet<&str> = tools
        .split(',')
        .map(str::trim)
        .filter(|tool| !tool.is_empty())
        .collect();
    let expected: BTreeSet<&str> = ["Read", "Glob", "Grep", "Bash"].into_iter().collect();
    assert_eq!(
        actual, expected,
        "prober tools must be exactly Read, Glob, Grep, Bash"
    );
    assert_eq!(frontmatter_value(&text, "model").as_deref(), Some("opus"));
    assert_eq!(frontmatter_value(&text, "effort").as_deref(), Some("high"));
}

/// The `## Review Gate` section of a version 2 stage's rendered signal.
fn review_gate(stage_type: StageType) -> String {
    let stage = Stage {
        id: "s".into(),
        plan_version: 2,
        stage_type,
        ..Stage::default()
    };
    let work_dir = tempfile::tempdir().expect("create a temporary work dir");
    let mut content = String::new();
    append_v2_section(&mut content, &stage, work_dir.path());
    let start = content
        .find("## Review Gate")
        .unwrap_or_else(|| panic!("{stage_type:?} signal has no `## Review Gate`"));
    let rest = &content[start..];
    let end = rest[1..].find("\n## ").map_or(rest.len(), |i| i + 1);
    rest[..end].to_string()
}

#[test]
fn review_gate_spawns_prober() {
    for stage_type in [StageType::Standard, StageType::IntegrationVerify] {
        let gate = review_gate(stage_type);
        let lines: Vec<&str> = gate
            .lines()
            .filter(|line| line.contains("loom-logic-prober"))
            .collect();
        assert_eq!(
            lines.len(),
            1,
            "{stage_type:?} review gate must have exactly one line naming loom-logic-prober:\n{gate}"
        );
        for needle in [
            "spawn ONE `loom-logic-prober` BY AGENT TYPE",
            "`INVARIANTS:`",
            "`## Probe Report`",
            "first review round",
            "never on a re-review",
        ] {
            assert!(
                lines[0].contains(needle),
                "{stage_type:?} prober bullet lacks `{needle}`: {}",
                lines[0]
            );
        }
    }
}

#[test]
fn reviewer_turns_confirmed_probes_into_findings() {
    let heading = "\n## Probe Report\n";
    let start = CODE_REVIEWER_AGENT
        .find(heading)
        .expect("loom-code-reviewer.md must have a `## Probe Report` section");
    let rest = &CODE_REVIEWER_AGENT[start + heading.len() - 1..];
    let body = rest.find("\n## ").map_or(rest, |end| &rest[..end]);
    let body = collapse_whitespace(body);
    for needle in ["Each `### Confirmed` entry becomes a finding", "file:line"] {
        assert!(
            body.contains(needle),
            "reviewer `## Probe Report` section lacks `{needle}`: {body}"
        );
    }
}
