//! Footer tests: the "Pull more with" invocation the brief tells the reader
//! to run.
//!
//! Split out of `brief_tests.rs` (already near its own line budget) into a
//! sibling wired the same way `brief_tests_source.rs` is:
//! `#[path = "brief_tests_footer.rs"] mod footer_tests;`.

use super::super::{format_knowledge_brief, format_knowledge_brief_with, PullFooter};
use super::{item, pack};

/// `None` is the checkout-scope caller's stage (`commands::hook::user_prompt`'s
/// `DeliveryTarget::for_checkout`), which names no stage on disk — the footer
/// must fall back to a bare `--query` rather than a `--stage` flag that would
/// fail with "Stage file not found".
#[test]
fn a_checkout_scope_brief_names_no_stage_in_its_footer() {
    let rendered = format_knowledge_brief(&pack(vec![item("chunk-1", None)], 0), None, "q");

    assert!(
        rendered.contains("loom knowledge context --query \"<question>\" --budget-tokens <n>"),
        "{rendered}"
    );
    assert!(!rendered.contains("--stage"), "{rendered}");
}

/// A reader with no shell gets the brief without the command, and the
/// `Omitted: N weaker matches.` line keeps the exact text and spacing the
/// prompt hook strips by.
#[test]
fn a_hidden_footer_drops_the_command_and_keeps_the_omitted_line() {
    let pack = pack(vec![item("chunk-1", None)], 4);

    let shown = format_knowledge_brief(&pack, Some("stage-1"), "q");
    let hidden = format_knowledge_brief_with(&pack, Some("stage-1"), "q", PullFooter::Hidden);

    assert!(!hidden.contains("Pull more with:"), "{hidden}");
    assert!(!hidden.contains("loom knowledge context"), "{hidden}");
    assert!(
        hidden.ends_with("Omitted: 4 weaker matches.\n\n"),
        "{hidden}"
    );
    assert!(
        shown.starts_with(&hidden),
        "only the footer differs:\n{shown}"
    );
    assert!(shown.contains("Pull more with:"), "{shown}");
}

/// The `Literal text:` line stays for a reader with no shell: Grep runs the
/// search it names, and the status line's token estimate charges it. Only the
/// "Pull more with:" paragraph goes.
#[test]
fn a_hidden_footer_keeps_the_literal_text_line_and_drops_the_pull_paragraph() {
    let mut pack = pack(vec![item("chunk-1", None)], 4);
    pack.text_search = Some(crate::context::schema::TextSearchHint::for_pattern(
        "a quiet read",
    ));

    let shown = format_knowledge_brief(&pack, Some("stage-1"), "q");
    let hidden = format_knowledge_brief_with(&pack, Some("stage-1"), "q", PullFooter::Hidden);

    assert!(shown.contains("Literal text:"), "{shown}");
    assert!(hidden.contains("Literal text:"), "{hidden}");
    assert!(!hidden.contains("Pull more with:"), "{hidden}");
    assert!(
        shown.starts_with(&hidden),
        "only the pull paragraph differs:\n{shown}"
    );
}
