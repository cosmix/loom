use crate::models::stage::Implementer;
use crate::units::throttle::ThrottleSignal;

/// What one stage's pass tells the placement and the admission state.
#[derive(Debug, Clone, PartialEq, Default)]
pub(super) struct StagePassReport {
    /// Every lagging signal read on this pass.
    pub(super) signals: Vec<ThrottleSignal>,
    /// For each attempt whose worker returned on this pass (success, own
    /// failure or throttle; not lost, not a daemon stop): its provider and start.
    pub(super) ended: Vec<(Implementer, Option<chrono::DateTime<chrono::Utc>>)>,
    /// The unit-claims record could not be read: which units it holds is unknown,
    /// so nothing of this stage is placed on this tick.
    pub(super) holds_unread: bool,
}

/// One executing daemon-run stage, everything before placement (DP2), in
/// one `queue::update` under the stage admission lock.
pub(super) fn stage_pass(
    _ports: &dyn super::ports::UnitPorts,
    _state: &mut super::UnitTickState,
    _work_dir: &std::path::Path,
    _repo_root: &std::path::Path,
    _stage: &crate::models::stage::Stage,
    _session_id: &str,
    _now: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<StagePassReport> {
    todo!("replaced by stage dispatch")
}
