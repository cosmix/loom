//! Agy implementer guidance for stage signals.
//!
//! The doctrine comes from `native_doctrine`, shared with Codex.

use super::native_doctrine::{push_native_doctrine, push_unavailable_fallback, NativeLane};
use crate::agy::AgyLane;
use crate::models::stage::{Implementers, Stage};

const AGY_LANE: NativeLane = NativeLane {
    name: "agy",
    upper: "AGY",
    provider: "agy",
    plugin_rule: "",
};

/// Format guidance for a stage whose licensed lanes include agy.
///
/// The caller resolves the lane. An unavailable lane gives the reason and how
/// the daemon moves its units; a native lane gives the native unit doctrine.
pub(crate) fn format_agy_implementers_section(
    implementers: &Implementers,
    agy_lane: &AgyLane,
) -> String {
    let mut content = String::from("## Agy Implementers\n\n");
    match agy_lane {
        AgyLane::Unavailable(reason) => push_unavailable_fallback(&mut content, "agy", reason),
        AgyLane::Native => push_native_doctrine(&mut content, implementers, &AGY_LANE),
    }
    content
}

/// Write the lane warning for `stage` to stderr, which in the daemon is the
/// orchestrator log. Runs once per generated stage signal.
pub(crate) fn log_agy_lane_warning(stage: &Stage, lane: &AgyLane) {
    if let Some(warning) = agy_lane_warning(stage, lane) {
        eprintln!("{warning}");
    }
}

/// The orchestrator-log line for a stage that lists agy while the lane is
/// unavailable; `None` otherwise.
pub(super) fn agy_lane_warning(stage: &Stage, lane: &AgyLane) -> Option<String> {
    let AgyLane::Unavailable(reason) = lane else {
        return None;
    };
    if !stage.implementers.includes_agy() {
        return None;
    }
    let reason = if reason.is_empty() {
        String::new()
    } else {
        format!(": {reason}")
    };
    Some(format!(
        "Warning: stage {} lists agy in implementers but the agy lane is \
         unavailable{reason}; its agy units move to another licensed provider or run on Claude",
        stage.id
    ))
}
