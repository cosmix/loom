/// The admission state from the tick's signals and ends (AD1), then one placement
/// over the ready entries of every listed stage (AD4). `stages` pairs each stage whose pass
/// succeeded with its holds read with its session id; `reports` are the reports of every pass that
/// returned one.
#[allow(clippy::too_many_arguments)]
pub(super) fn place_pass(
    _ports: &dyn super::ports::UnitPorts,
    _state: &mut super::UnitTickState,
    _work_dir: &std::path::Path,
    _repo_root: &std::path::Path,
    _plan_id: &str,
    _stages: &[(crate::models::stage::Stage, String)],
    _reports: &[super::stage_pass::StagePassReport],
    _now: chrono::DateTime<chrono::Utc>,
) -> anyhow::Result<()> {
    todo!("replaced by stage dispatch")
}
