//! The agy lane verdict the daemon publishes in the scheduling report, so
//! the dashboards show an unavailable lane without probing the sandbox.

use super::{Alert, SchedulingReport, Severity};
use crate::agy::AgyLane;
use crate::models::stage::{Stage, StageStatus};

/// Why the agy lane is unavailable, while a stage among `stages` that is
/// neither completed nor skipped lists agy; `None` otherwise. `lane` runs
/// only when such a stage exists.
pub fn agy_lane_note<'a>(
    stages: impl IntoIterator<Item = &'a Stage>,
    lane: impl FnOnce() -> AgyLane,
) -> Option<String> {
    let listed = stages.into_iter().any(|stage| {
        stage.implementers.includes_agy()
            && !matches!(stage.status, StageStatus::Completed | StageStatus::Skipped)
    });
    match listed.then(lane)? {
        AgyLane::Unavailable(reason) => Some(reason),
        AgyLane::Native => None,
    }
}

/// The dashboard line for a published unavailable lane.
pub(super) fn agy_lane_alert(report: &SchedulingReport) -> Option<Alert> {
    let reason = report.agy_lane_unavailable.as_deref()?;
    Some(Alert {
        severity: Severity::Warning,
        text: format!("Agy lane unavailable: {reason} — stages listing agy run on Claude"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::stage::{Implementer, Implementers};

    fn stage(status: StageStatus, implementers: Vec<Implementer>) -> Stage {
        let mut stage = Stage::new("api".to_string(), None);
        stage.status = status;
        stage.implementers = Implementers::new(implementers);
        stage
    }

    fn unavailable() -> AgyLane {
        AgyLane::Unavailable("no qualified sandbox".to_string())
    }

    #[test]
    fn open_agy_stage_publishes_the_reason() {
        let stages = [stage(StageStatus::Queued, vec![Implementer::Agy])];
        let note = agy_lane_note(&stages, unavailable);
        assert_eq!(note.as_deref(), Some("no qualified sandbox"));
        assert_eq!(agy_lane_note(&stages, || AgyLane::Native), None);
    }

    #[test]
    fn finished_or_claude_stages_skip_the_lane_check() {
        let stages = [
            stage(StageStatus::Completed, vec![Implementer::Agy]),
            stage(StageStatus::Skipped, vec![Implementer::Agy]),
            stage(StageStatus::Executing, vec![Implementer::Claude]),
        ];
        let note = agy_lane_note(&stages, || panic!("lane checked without an agy stage"));
        assert_eq!(note, None);
    }

    #[test]
    fn published_reason_renders_one_warning() {
        let report = SchedulingReport {
            agy_lane_unavailable: Some("agy CLI not found".to_string()),
            ..SchedulingReport::default()
        };
        let alert = agy_lane_alert(&report).expect("an alert");
        assert_eq!(alert.severity, Severity::Warning);
        assert_eq!(
            alert.text,
            "Agy lane unavailable: agy CLI not found — stages listing agy run on Claude"
        );
        assert_eq!(agy_lane_alert(&SchedulingReport::default()), None);
    }
}
