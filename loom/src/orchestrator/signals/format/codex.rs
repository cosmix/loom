//! Codex implementer guidance for stage signals.

use super::native_doctrine::{self, push_unavailable_fallback, NativeLane};
use crate::codex::CodexLane;
use crate::models::stage::{Implementers, Stage};

const CODEX_LANE: NativeLane = NativeLane {
    name: "Codex",
    upper: "CODEX",
    provider: "codex",
    plugin_rule: "Never spawn the plugin's `codex:codex-rescue`. ",
};

/// Format guidance for a stage whose licensed lanes include Codex.
///
/// The caller resolves the lane. An available lane gives the native unit
/// doctrine. An unavailable lane gives the reason and how the daemon moves
/// its units.
pub(crate) fn format_codex_implementers_section(
    implementers: &Implementers,
    lane: &CodexLane,
) -> String {
    let mut content = String::new();
    content.push_str("## Codex Implementers\n\n");

    match lane {
        CodexLane::Unavailable(reason) => push_unavailable_fallback(&mut content, "codex", reason),
        CodexLane::Native => {
            native_doctrine::push_native_doctrine(&mut content, implementers, &CODEX_LANE)
        }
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
         unavailable{reason}; its Codex units move to another licensed provider or run on Claude"
    ))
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
             unavailable: no qualified sandbox; its Codex units move to another licensed provider or run on Claude"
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
        assert!(rendered.contains("another licensed provider"));
        assert!(rendered.contains("Claude at the equivalent rung"));
        assert!(!rendered.contains("loom subagents start"));
        assert!(!rendered.contains("sonnet"));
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
