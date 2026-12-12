//! The Codex lane verdict the daemon publishes in the scheduling report, so
//! the dashboards show an unavailable lane without probing the sandbox.

use super::{Alert, SchedulingReport, Severity};
use crate::codex::CodexLane;
use crate::models::stage::{Stage, StageStatus};

/// Why the Codex lane is unavailable, while a stage among `stages` that is
/// neither completed nor skipped lists codex; `None` otherwise. `lane` runs
/// only when such a stage exists.
pub fn codex_lane_note<'a>(
    stages: impl IntoIterator<Item = &'a Stage>,
    lane: impl FnOnce() -> CodexLane,
) -> Option<String> {
    let listed = stages.into_iter().any(|stage| {
        stage.implementers.includes_codex()
            && !matches!(stage.status, StageStatus::Completed | StageStatus::Skipped)
    });
    match listed.then(lane)? {
        CodexLane::Unavailable(reason) => Some(reason),
        CodexLane::Native => None,
    }
}

/// The dashboard line for a published unavailable lane.
pub(super) fn codex_lane_alert(report: &SchedulingReport) -> Option<Alert> {
    let reason = report.codex_lane_unavailable.as_deref()?;
    Some(Alert {
        severity: Severity::Warning,
        text: format!("Codex lane unavailable: {reason} — stages listing codex run on Claude"),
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

    fn unavailable() -> CodexLane {
        CodexLane::Unavailable("no qualified sandbox".to_string())
    }

    #[test]
    fn open_codex_stage_publishes_the_reason() {
        let stages = [stage(StageStatus::Queued, vec![Implementer::Codex])];
        let note = codex_lane_note(&stages, unavailable);
        assert_eq!(note.as_deref(), Some("no qualified sandbox"));
        assert_eq!(codex_lane_note(&stages, || CodexLane::Native), None);
    }

    #[test]
    fn finished_or_claude_stages_skip_the_lane_check() {
        let stages = [
            stage(StageStatus::Completed, vec![Implementer::Codex]),
            stage(StageStatus::Skipped, vec![Implementer::Codex]),
            stage(StageStatus::Executing, vec![Implementer::Claude]),
        ];
        let note = codex_lane_note(&stages, || panic!("lane checked without a codex stage"));
        assert_eq!(note, None);
    }

    #[test]
    fn published_reason_renders_one_warning() {
        let report = SchedulingReport {
            codex_lane_unavailable: Some("codex CLI not found".to_string()),
            ..SchedulingReport::default()
        };
        let alert = codex_lane_alert(&report).expect("an alert");
        assert_eq!(alert.severity, Severity::Warning);
        assert_eq!(
            alert.text,
            "Codex lane unavailable: codex CLI not found — stages listing codex run on Claude"
        );
        assert_eq!(codex_lane_alert(&SchedulingReport::default()), None);
    }
}
