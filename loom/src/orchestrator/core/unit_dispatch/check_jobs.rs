/// DP4 for one stage: submits, reads and judges the check jobs of every
/// entry with verdict Checking or Unconfirmed. Called inside the closure of
/// `stage_pass`. Returns the ids of entries whose check reached a final verdict.
pub(super) fn drive_checks(
    _ports: &dyn super::ports::UnitPorts,
    _warned: &mut std::collections::HashSet<String>,
    _work_dir: &std::path::Path,
    _stage: &crate::models::stage::Stage,
    _repo_root: &std::path::Path,
    _queue: &mut crate::units::queue::UnitQueue,
    _now: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<Vec<String>> {
    todo!("replaced by stage dispatch")
}
