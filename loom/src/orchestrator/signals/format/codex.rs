//! Codex implementer guidance for stage signals.

use super::native_doctrine::push_unavailable_fallback;
use crate::codex::{CodexLane, CODEX_IMPLEMENTER_MODEL_SOL, CODEX_IMPLEMENTER_MODEL_TERRA};
use crate::models::stage::{Implementers, Stage};

/// Format guidance for a stage whose licensed lanes include Codex.
///
/// The caller resolves the lane. An available lane gives the main agent
/// the native launch rules. An unavailable lane gives the reason and the
/// Claude fallback.
pub(crate) fn format_codex_implementers_section(
    implementers: &Implementers,
    lane: &CodexLane,
) -> String {
    let mut content = String::new();
    content.push_str("## Codex Implementers\n\n");

    match lane {
        CodexLane::Unavailable(reason) => push_codex_unavailable_fallback(&mut content, reason),
        CodexLane::Native => codex_native::push_native_doctrine(&mut content, implementers),
    }

    content
}

/// Write [`codex_lane_warning`] for `stage` to stderr, which in the daemon
/// is the orchestrator log. Runs once per generated stage signal.
pub(crate) fn log_codex_lane_warning(stage: &Stage, lane: &CodexLane) {
    if let Some(warning) = codex_lane_warning(&stage.id, &stage.implementers, lane) {
        eprintln!("{warning}");
    }
}

/// The orchestrator-log line for a stage signal whose stage lists codex
/// while the lane is unavailable; `None` otherwise.
fn codex_lane_warning(
    stage_id: &str,
    implementers: &Implementers,
    lane: &CodexLane,
) -> Option<String> {
    let CodexLane::Unavailable(reason) = lane else {
        return None;
    };
    if !implementers.includes_codex() {
        return None;
    }
    let reason = if reason.is_empty() {
        String::new()
    } else {
        format!(": {reason}")
    };
    Some(format!(
        "Warning: stage {stage_id} lists codex in implementers but the Codex lane is \
         unavailable{reason}; its Codex work goes to Claude"
    ))
}

/// Push the fallback doctrine used when the codex lane is licensed but unavailable.
fn push_codex_unavailable_fallback(content: &mut String, reason: &str) {
    push_unavailable_fallback(
        content,
        "codex",
        CODEX_IMPLEMENTER_MODEL_TERRA,
        CODEX_IMPLEMENTER_MODEL_SOL,
        reason,
    );
}

/// Push the routing text for a mixed or single-lane stage.
fn push_codex_intro(content: &mut String, implementers: &Implementers) {
    if implementers.is_mixed() {
        content.push_str(
            "This stage MIXES lanes. Choose the lane PER SUBAGENT, not once for the whole stage -\n\
             list order means nothing. Codex takes straightforward, well-specified pieces when its\n\
             quota has room (luna: mechanical work only: scaffolding, very small and easy unit tests,\n\
             boilerplate, minor UI layout fixes; terra: implementation, integration tests and the other\n\
             unit tests; sol: a substantial well-specified unit or a terra unit that failed once;\n\
             astra: a unit the lower tiers failed, or when the user or plan asks); Claude takes the rest.\n\
             Codex for one file set and loom-software-engineer (sonnet) for another in one stage is\n\
             the intended shape, not a contradiction.\n",
        );
    } else {
        content.push_str(
            "Codex takes this stage's straightforward, well-specified pieces: luna mechanical work only\n\
             (scaffolding, very small and easy unit tests, boilerplate, minor UI layout fixes); terra\n\
             implementation, integration tests and the other unit tests; sol a substantial well-specified unit\n\
             or a terra unit that failed once; astra only after the lower tiers failed or when the user or plan asks. The\n\
             Claude escalation paths below were never implementation lanes and still apply.\n",
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{codex_lane_warning, format_codex_implementers_section};
    use crate::codex::CodexLane;
    use crate::models::stage::{Implementer, Implementers};

    #[test]
    fn unavailable_lane_warns_for_a_codex_stage() {
        let codex = Implementers::new(vec![Implementer::Codex]);
        let lane = CodexLane::Unavailable("no qualified sandbox".to_string());
        let warning = codex_lane_warning("api", &codex, &lane).expect("a warning");
        assert_eq!(
            warning,
            "Warning: stage api lists codex in implementers but the Codex lane is \
             unavailable: no qualified sandbox; its Codex work goes to Claude"
        );
    }

    #[test]
    fn no_warning_for_a_native_lane_or_a_claude_stage() {
        let codex = Implementers::new(vec![Implementer::Codex]);
        let unavailable = CodexLane::Unavailable("missing".to_string());
        assert_eq!(codex_lane_warning("api", &codex, &CodexLane::Native), None);
        let claude = Implementers::default();
        assert_eq!(codex_lane_warning("api", &claude, &unavailable), None);
    }

    #[test]
    fn unavailable_text_appends_the_reason() {
        let implementers = Implementers::new(vec![Implementer::Codex]);
        let lane = CodexLane::Unavailable("no qualified sandbox".to_string());
        let rendered = format_codex_implementers_section(&implementers, &lane);

        let unavailable_at = rendered.find("UNAVAILABLE").expect("names UNAVAILABLE");
        let reason_at = rendered
            .find("Reason: no qualified sandbox\n")
            .expect("carries the reason");
        assert!(unavailable_at < reason_at);
        assert!(rendered.contains("loom-software-engineer"));
        assert!(!rendered.contains("loom subagents start"));
        assert!(!rendered.contains("subagent_type"));
    }

    #[test]
    fn unavailable_text_with_empty_reason_has_no_reason_line() {
        let implementers = Implementers::new(vec![Implementer::Codex]);
        let lane = CodexLane::Unavailable(String::new());
        let rendered = format_codex_implementers_section(&implementers, &lane);

        assert!(rendered.contains("UNAVAILABLE"));
        assert!(!rendered.contains("Reason:"));
    }
}

#[path = "codex_native.rs"]
mod codex_native;
