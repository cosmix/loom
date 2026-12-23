//! NS3: one alert line per native provider's subagent state.

use super::{Alert, SchedulingReport};

/// The `native_subagents` lines as alerts.
/// Inert: no line until replaced by stage native-subagents.
pub(super) fn subagent_alerts(report: &SchedulingReport) -> Vec<Alert> {
    let _ = report;
    Vec::new()
}
