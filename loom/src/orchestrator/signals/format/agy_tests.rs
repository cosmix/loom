//! Tests for the agy Implementers section and its lane warning.

use super::agy::{agy_lane_warning, format_agy_implementers_section};
use super::format_signal_content;
use crate::agy::{AgyLane, AGY_MODELS};
use crate::codex::CodexLane;
use crate::models::stage::{Implementer, Implementers, Stage};
use crate::orchestrator::signals::generate::build_embedded_context_with_stage;
use crate::orchestrator::signals::tests::{
    create_test_session, create_test_stage, create_test_worktree,
};
use crate::orchestrator::signals::types::EmbeddedContext;

fn agy_stage(lanes: &[Implementer]) -> Stage {
    let mut stage = create_test_stage();
    stage.id = "api".to_string();
    stage.implementers = Implementers::new(lanes.to_vec());
    stage
}

fn unavailable(reason: &str) -> AgyLane {
    AgyLane::Unavailable(reason.to_string())
}

#[test]
fn warning_names_the_stage_and_the_reason() {
    let stage = agy_stage(&[Implementer::Agy]);
    let warning = agy_lane_warning(&stage, &unavailable("agy CLI not found")).expect("a warning");
    assert_eq!(
        warning,
        "Warning: stage api lists agy in implementers but the agy lane is \
         unavailable: agy CLI not found; its agy work goes to Claude"
    );
    let bare = agy_lane_warning(&stage, &unavailable("")).expect("a warning");
    assert_eq!(
        bare,
        "Warning: stage api lists agy in implementers but the agy lane is \
         unavailable; its agy work goes to Claude"
    );
}

#[test]
fn no_warning_for_a_native_lane_or_a_stage_without_agy() {
    let agy = agy_stage(&[Implementer::Agy]);
    assert_eq!(agy_lane_warning(&agy, &AgyLane::Native), None);
    let claude = agy_stage(&[Implementer::Claude]);
    assert_eq!(agy_lane_warning(&claude, &unavailable("missing")), None);
}

#[test]
fn unavailable_form_without_a_reason_has_no_reason_line() {
    let implementers = Implementers::new(vec![Implementer::Agy]);
    let text = format_agy_implementers_section(&implementers, &unavailable(""), &CodexLane::Native);
    assert!(text.contains("UNAVAILABLE"));
    assert!(!text.contains("Reason:"));
}

#[test]
fn full_form_start_line_carries_the_implementer_effort() {
    let implementers = Implementers::new(vec![Implementer::Agy]);
    let text = format_agy_implementers_section(&implementers, &AgyLane::Native, &CodexLane::Native);
    let start = text
        .lines()
        .find(|line| line.starts_with("- START each unit"))
        .expect("a START line");
    assert!(start.contains("--provider agy"));
    assert!(start.contains("--effort high"));
    assert!(text.contains("WAIT with ONE background"));
}

#[test]
fn short_form_holds_no_wait_bullet() {
    let implementers = Implementers::new(vec![Implementer::Codex, Implementer::Agy]);
    let text = format_agy_implementers_section(&implementers, &AgyLane::Native, &CodexLane::Native);
    assert!(text.contains("follow every rule of the Codex Implementers section"));
    assert!(!text.contains("WAIT with ONE background"));
}

#[test]
fn ultracode_signal_names_every_agy_model() {
    let mut stage = agy_stage(&[Implementer::Claude]);
    stage.ultracode = true;
    let context = EmbeddedContext {
        implementers: stage.implementers.clone(),
        ultracode: true,
        ..EmbeddedContext::default()
    };
    let text = format_signal_content(
        &create_test_session(),
        &stage,
        &create_test_worktree(),
        &[],
        None,
        None,
        &context,
    );
    for model in AGY_MODELS {
        assert!(text.contains(model), "ultracode text lacks {model}");
    }
}

#[test]
fn context_resolves_the_agy_lane() {
    let temp_dir = tempfile::TempDir::new().unwrap();
    let work_dir = temp_dir.path().join(".loom").join("work");
    std::fs::create_dir_all(&work_dir).unwrap();
    let context = build_embedded_context_with_stage(&work_dir, None, None);
    assert_eq!(context.agy_lane, crate::agy::agy_lane());
}
