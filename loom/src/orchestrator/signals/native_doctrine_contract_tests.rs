//! Contract tests for the native Codex and agy Implementers signal text.
//!
//! The formatter uses the resolved lane to state the daemon-started unit rules
//! or explain how the daemon places units when a lane is unavailable.

use super::format::{format_codex_implementers_section, format_semi_stable_section};
use super::types::EmbeddedContext;
use crate::agy::AgyLane;
use crate::codex::CodexLane;
use crate::models::stage::{Implementer, Implementers, StageType};

fn mixed_implementers() -> Implementers {
    Implementers::new(vec![Implementer::Codex, Implementer::Claude])
}

#[test]
fn native_lane_signal_names_the_queue_and_the_fix_request() {
    let implementers = mixed_implementers();

    let native = format_codex_implementers_section(&implementers, &CodexLane::Native);
    for needle in [
        "THE DAEMON STARTS EVERY CODEX UNIT",
        "loom subagents watch --queue",
        "loom subagents start --unit-id <unit-id> --brief",
        "loom subagents probe --provider codex",
        "loom subagents status --worker codex:<unit-id>",
    ] {
        assert!(
            native.contains(needle),
            "native text must name {needle:?}:\n{native}"
        );
    }
    for forbidden in [
        "--provider codex --unit-id",
        "--model",
        "--effort",
        "--after",
        "subagent_type",
    ] {
        assert!(
            !native.contains(forbidden),
            "native text must not contain {forbidden:?}:\n{native}"
        );
    }
}

#[test]
fn unavailable_native_boundary_reports_unavailability() {
    let reason = "bubblewrap cannot create a pid namespace";
    let lane = CodexLane::Unavailable(reason.to_string());

    let text = format_codex_implementers_section(&mixed_implementers(), &lane);
    for needle in [reason, "UNAVAILABLE", "another licensed provider"] {
        assert!(
            text.contains(needle),
            "unavailable text must contain {needle:?}:\n{text}"
        );
    }
    for forbidden in [
        "loom subagents start",
        "loom-software-engineer",
        "subagent_type",
    ] {
        assert!(
            !text.contains(forbidden),
            "unavailable text must not contain {forbidden:?}:\n{text}"
        );
    }
}

#[test]
fn agy_section_is_the_same_text_with_agy_names() {
    let context = EmbeddedContext {
        implementers: Implementers::new(vec![Implementer::Agy]),
        agy_lane: AgyLane::Native,
        ..EmbeddedContext::default()
    };
    let text = format_semi_stable_section(&context, StageType::Standard, "api");
    for needle in [
        "THE DAEMON STARTS EVERY AGY UNIT",
        "--worker agy:<unit-id>",
        "loom subagents probe --provider agy",
    ] {
        assert!(
            text.contains(needle),
            "agy text must contain {needle:?}:\n{text}"
        );
    }
    for forbidden in ["Codex", "codex"] {
        assert!(
            !text.contains(forbidden),
            "agy text must not contain {forbidden:?}:\n{text}"
        );
    }
}
