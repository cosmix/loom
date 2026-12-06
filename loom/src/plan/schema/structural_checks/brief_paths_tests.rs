//! Brief-path extraction: which tokens of free-form plan text name a brief.

use super::*;

#[test]
fn placeholder_brief_paths_are_not_references() {
    let text = "under `doc/plans/briefs/v2/<stage-id>/` and \
                (`doc/plans/briefs/v2/fixtures/<adapter>/`, see doc/plans/briefs/v2/NOTES.md)";
    assert_eq!(
        extract_brief_paths(text, &DocsRoot::default()),
        vec!["doc/plans/briefs/v2/NOTES.md"]
    );
}

#[test]
fn regex_alternatives_are_not_references() {
    let text = "! grep -nE 'doc/x\\.md|doc/plans/briefs/feat-planner-|doc/plans/PLAN-' doc/plans \
                | doc/plans/briefs/v2/a.md | b |";
    assert_eq!(
        extract_brief_paths(text, &DocsRoot::default()),
        vec!["doc/plans/briefs/v2/a.md"]
    );
}

#[test]
fn links_in_compact_table_rows_are_references() {
    assert_eq!(
        extract_brief_paths(
            "|worker|[brief](doc/plans/briefs/shared/nested.md#details)|",
            &DocsRoot::default()
        ),
        vec!["doc/plans/briefs/shared/nested.md"]
    );
    assert_eq!(
        extract_brief_paths(
            "|[a](doc/plans/briefs/x/a.md)|[b](doc/plans/briefs/x/b.md)|",
            &DocsRoot::default()
        ),
        vec!["doc/plans/briefs/x/a.md", "doc/plans/briefs/x/b.md"]
    );
}

#[test]
fn markdown_after_a_code_span_is_not_part_of_the_path() {
    let text = "**Briefs live outside `doc/plans/briefs/`.** See `doc/plans/briefs/v2/a.md`.**";
    assert_eq!(
        extract_brief_paths(text, &DocsRoot::default()),
        vec!["doc/plans/briefs/v2/a.md"]
    );
}

#[test]
fn prefixed_paths_find_product_sections_in_prose() {
    let text = "See doc/product/section_01.md for the specification.";
    assert_eq!(
        extract_prefixed_paths(text, "doc/"),
        vec!["doc/product/section_01.md"]
    );
}

#[test]
fn brief_prefix_preserves_extraction_rules() {
    let text = "See `doc/plans/briefs/v2/a.md#heading` and doc/plans/briefs/<stage>/";
    let expected = vec!["doc/plans/briefs/v2/a.md"];
    assert_eq!(extract_prefixed_paths(text, "doc/plans/briefs/"), expected);
    assert_eq!(extract_brief_paths(text, &DocsRoot::default()), expected);
}

#[test]
fn feature_brief_paths_preserve_token_rules_and_order() {
    let text = "See (`doc/plans/feature-1/briefs/run/a.md#heading`), \
                doc/plans/briefs/shared/b.md. Then \
                **`doc/plans/2nd-feature/briefs/run/c.md`.** \
                Layout: doc/plans/feature-1/briefs/<stage-id>/ \
                and `doc/plans/feature-1/briefs/`.";
    assert_eq!(
        extract_brief_paths(text, &DocsRoot::default()),
        vec![
            "doc/plans/feature-1/briefs/run/a.md",
            "doc/plans/briefs/shared/b.md",
            "doc/plans/2nd-feature/briefs/run/c.md",
        ]
    );
}

#[test]
fn invalid_feature_names_are_not_brief_references() {
    let text = "doc/plans/Bad_Name/briefs/run/a.md \
                doc/plans/-bad/briefs/run/a.md \
                doc/plans/plans/briefs/run/a.md \
                doc/plans/overview/briefs/run/a.md \
                doc/plans/archive/briefs/run/a.md";
    assert!(extract_brief_paths(text, &DocsRoot::default()).is_empty());
}

#[test]
fn reserved_names_keep_their_standalone_brief_meaning() {
    let text = "doc/plans/briefs/briefs/a.md doc/plans/briefs/archive/b.md";
    assert_eq!(
        extract_brief_paths(text, &DocsRoot::default()),
        vec![
            "doc/plans/briefs/briefs/a.md",
            "doc/plans/briefs/archive/b.md"
        ]
    );
}

#[test]
fn a_docs_root_reads_its_own_brief_links_only() {
    let docs = DocsRoot::parse("docs").unwrap();
    let text = "See docs/plans/briefs/v2/a.md, docs/plans/f/briefs/run/b.md and \
                doc/plans/briefs/v2/c.md.";
    assert_eq!(
        extract_brief_paths(text, &docs),
        vec!["docs/plans/briefs/v2/a.md", "docs/plans/f/briefs/run/b.md"]
    );
}
