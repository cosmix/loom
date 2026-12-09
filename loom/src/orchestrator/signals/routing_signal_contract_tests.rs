//! Frozen contract: the codex sections state the terra medium effort and the astra tier
//! beside the default `--effort high`.

use crate::codex::CodexLane;
use crate::models::stage::{Implementer, Implementers};

use super::format::format_codex_implementers_section;
use super::test_prose::collapse_whitespace;

const HARD_UNIT_SENTENCE: &str =
    "Use `--effort xhigh` only for a unit the plan marks as algorithmically hard";

fn section(implementers: Vec<Implementer>) -> String {
    collapse_whitespace(&format_codex_implementers_section(
        &Implementers::new(implementers),
        &CodexLane::Native,
    ))
}

#[test]
fn codex_signal_states_the_terra_and_astra_rules() {
    let native = section(vec![Implementer::Codex]);
    for needle in ["--effort high", "--effort medium", "gpt-6.2-astra"] {
        assert!(
            native.contains(needle),
            "the native codex section lacks `{needle}`: {native}"
        );
    }
    assert!(
        !native.replace(HARD_UNIT_SENTENCE, "").contains("xhigh"),
        "the native codex section names xhigh outside the hard-unit sentence"
    );
    let mixed = section(vec![Implementer::Codex, Implementer::Claude]);
    assert!(
        mixed.contains("astra"),
        "the mixed-lane codex section lacks astra: {mixed}"
    );
}
