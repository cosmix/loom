//! Byte-for-byte pins of the Codex Implementers section for four lane lists and states.

use super::format_codex_implementers_section;
use crate::codex::CodexLane;
use crate::models::stage::{Implementer, Implementers};

fn render(lanes: &[Implementer], lane: &CodexLane) -> String {
    format_codex_implementers_section(&Implementers::new(lanes.to_vec()), lane)
}

fn unqualified() -> CodexLane {
    CodexLane::Unavailable("native worker boundary is unqualified".into())
}

#[test]
fn native_only_rendering_is_pinned() {
    let text = render(&[Implementer::Codex], &CodexLane::Native);
    assert_eq!(text, include_str!("fixtures/codex_native_only.txt"));
}

#[test]
fn native_codex_first_rendering_is_pinned() {
    let text = render(
        &[Implementer::Codex, Implementer::Claude],
        &CodexLane::Native,
    );
    assert_eq!(text, include_str!("fixtures/codex_native_codex_first.txt"));
}

#[test]
fn native_claude_first_rendering_is_pinned() {
    let text = render(
        &[Implementer::Claude, Implementer::Codex],
        &CodexLane::Native,
    );
    assert_eq!(text, include_str!("fixtures/codex_native_claude_first.txt"));
}

#[test]
fn unavailable_rendering_is_pinned() {
    let text = render(&[Implementer::Codex], &unqualified());
    assert_eq!(text, include_str!("fixtures/codex_unavailable.txt"));
}
