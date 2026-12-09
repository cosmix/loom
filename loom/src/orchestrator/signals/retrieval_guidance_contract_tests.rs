//! Contracts for the retrieval guidance in the embedded CLAUDE.md template: the
//! KNOWLEDGE-FIRST section says which search each `loom map` view stands in for,
//! and Rule 8's tools table routes a definition or caller search to the graph.

use super::test_prose::collapse_whitespace;
use crate::assets::CLAUDE_MD_TEMPLATE;

/// The text from `## KNOWLEDGE-FIRST` up to the next horizontal rule.
fn knowledge_first_section() -> &'static str {
    let start = CLAUDE_MD_TEMPLATE
        .find("## KNOWLEDGE-FIRST")
        .expect("the template has a KNOWLEDGE-FIRST section");
    let rest = &CLAUDE_MD_TEMPLATE[start..];
    let end = rest
        .find("\n---\n")
        .expect("a horizontal rule closes the KNOWLEDGE-FIRST section");
    &rest[..end]
}

/// The table rows (lines starting with `|`) under `### 8. NATIVE TOOLS AND
/// CODE FORMATTING`, up to the first non-table line after the table.
fn rule_8_rows() -> Vec<&'static str> {
    let start = CLAUDE_MD_TEMPLATE
        .find("### 8. NATIVE TOOLS AND CODE FORMATTING")
        .expect("the template has Rule 8");
    CLAUDE_MD_TEMPLATE[start..]
        .lines()
        .skip(1)
        .skip_while(|line| !line.trim_start().starts_with('|'))
        .take_while(|line| line.trim_start().starts_with('|'))
        .collect()
}

#[test]
fn knowledge_first_says_what_each_lookup_stands_in_for() {
    let section = collapse_whitespace(knowledge_first_section());
    assert!(
        section.contains("`--find-all` for a repository-wide search for a definition"),
        "KNOWLEDGE-FIRST lists the loom map views without saying which search \
         `--find-all` stands in for:\n{section}"
    );
}

#[test]
fn rule_8_routes_definition_searches_to_the_graph() {
    let rows = rule_8_rows();
    assert!(!rows.is_empty(), "Rule 8 has no tools table");
    assert!(
        rows.iter()
            .any(|row| row.contains("for a definition or its callers")
                && row.contains("`loom map --find-all`")),
        "no Rule 8 row routes a definition or caller search to `loom map --find-all`:\n{}",
        rows.join("\n")
    );
}
