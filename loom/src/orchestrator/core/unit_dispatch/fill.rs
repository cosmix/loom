/// DP1: writes the stage's queue from `unit_claims::effective_units` (the units as
/// the claim check amended them, their `owns` mapped to the repository root) when
/// the stage has units and no queue file exists. Ok(true) when it wrote one. The caller holds the stage
/// admission lock.
pub(in crate::orchestrator::core) fn fill_queue(
    _work_dir: &std::path::Path,
    _stage: &crate::models::stage::Stage,
) -> anyhow::Result<bool> {
    todo!("replaced by stage dispatch")
}
