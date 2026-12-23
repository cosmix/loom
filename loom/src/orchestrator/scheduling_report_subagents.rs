//! NS3: one alert line per native provider's subagent state.

use super::{Alert, SchedulingReport, Severity};

/// The `native_subagents` lines as alerts.
pub(super) fn subagent_alerts(report: &SchedulingReport) -> Vec<Alert> {
    report
        .native_subagents
        .iter()
        .cloned()
        .map(|text| Alert {
            severity: Severity::Info,
            text,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_line_is_one_info_alert() {
        let lines = vec![
            "codex subagents: on".to_owned(),
            "agy subagents: off: no probe yet".to_owned(),
        ];
        let report = SchedulingReport {
            native_subagents: lines.clone(),
            ..SchedulingReport::default()
        };
        let alerts = subagent_alerts(&report);
        assert_eq!(
            alerts,
            vec![
                Alert {
                    severity: Severity::Info,
                    text: lines[0].clone(),
                },
                Alert {
                    severity: Severity::Info,
                    text: lines[1].clone(),
                },
            ]
        );
    }

    #[test]
    fn no_lines_no_alerts() {
        assert!(subagent_alerts(&SchedulingReport::default()).is_empty());
    }
}
