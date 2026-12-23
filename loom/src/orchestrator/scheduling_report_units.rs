//! AD1 and CU3: one Info alert line per standing working limit or unbound unit.

use super::{Alert, SchedulingReport, Severity};

const TIME_FORMAT: &str = "%Y-%m-%dT%H:%M:%SZ";

/// One Info alert per provider on which a working limit stands.
pub(super) fn limit_alerts(report: &SchedulingReport) -> Vec<Alert> {
    report
        .provider_limits
        .iter()
        .flatten()
        .map(|entry| {
            let at = entry.signal_at.format(TIME_FORMAT);
            Alert {
                severity: Severity::Info,
                text: format!(
                    "{}: working limit {} since {at}, cut from {} after a throttle",
                    entry.provider, entry.limit, entry.cut_from
                ),
            }
        })
        .collect()
}

/// One Info alert per queue entry whose Claude start could not be tied to it.
pub(super) fn unbound_alerts(report: &SchedulingReport) -> Vec<Alert> {
    report
        .unbound_units
        .iter()
        .map(|entry| {
            let since = entry.since.format(TIME_FORMAT);
            Alert {
                severity: Severity::Info,
                text: format!(
                    "{}/{}: its {} start could not be tied to the unit since {since}; it ends when every unbound {} worker of the session has returned",
                    entry.stage_id, entry.unit_id, entry.agent_type, entry.agent_type
                ),
            }
        })
        .collect()
}

#[cfg(test)]
#[path = "scheduling_report_units_tests.rs"]
mod tests;
