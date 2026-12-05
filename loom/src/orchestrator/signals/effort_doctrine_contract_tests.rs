//! Frozen contract: codex units launch at `--effort high`; `xhigh` is named only for a unit the
//! plan marks as algorithmically hard.

use crate::codex::{CodexLane, CODEX_IMPLEMENTER_EFFORT};
use crate::models::stage::{Implementer, Implementers};

use super::format::format_codex_implementers_section;
use super::test_prose::collapse_whitespace;

const HARD_UNIT_SENTENCE: &str =
    "Use `--effort xhigh` only for a unit the plan marks as algorithmically hard";

#[test]
fn the_codex_section_states_effort_high() {
    assert_eq!(CODEX_IMPLEMENTER_EFFORT, "high");
    let implementers = Implementers::new(vec![Implementer::Codex]);
    for (name, lane) in [("native", CodexLane::Native), ("legacy", CodexLane::Legacy)] {
        let section = collapse_whitespace(&format_codex_implementers_section(&implementers, &lane));
        assert!(
            section.contains("--effort high"),
            "the {name} codex section lacks `--effort high`"
        );
        let rest = section.replace(HARD_UNIT_SENTENCE, "");
        assert!(
            !rest.contains("xhigh"),
            "the {name} codex section names xhigh outside the hard-unit sentence"
        );
    }
}
