impl crate::orchestrator::core::Orchestrator {
    /// DP11: the stages-at-once bound for this tick.
    pub(in crate::orchestrator::core) fn stages_at_once(&self) -> usize {
        todo!("replaced by stage dispatch")
    }
    /// DP8: a stage the bound held back has started; records its wait.
    pub(in crate::orchestrator::core) fn note_stage_started(&mut self, _stage_id: &str) {
        todo!("replaced by stage dispatch")
    }
}

/// The scheduling report's working-limit lines from `admission.json`.
pub(in crate::orchestrator::core) fn provider_limits(
    _work_dir: &std::path::Path,
) -> Option<Vec<crate::orchestrator::scheduling_report::ProviderLimit>> {
    todo!("replaced by stage dispatch")
}

/// The scheduling report's lines for entries whose worker is `Worker::Unbound`.
pub(in crate::orchestrator::core) fn unbound_units(
    _work_dir: &std::path::Path,
) -> Vec<crate::orchestrator::scheduling_report::UnboundUnit> {
    todo!("replaced by stage dispatch")
}
