//! What one acceptance run shares across its criteria, and the contract
//! digests it would give them. The runner and [`contract_digests`] prepare each
//! criterion through [`RunSetting`], so the two cannot drift.

use std::path::{Path, PathBuf};

use super::cache;
use super::config::CriteriaConfig;
use super::confine::host::NetworkAccess;
use super::confine::{resolve_confinement, stage_network};
use super::runner::{expanded_setup, prepare_criterion, PreparedCriterion};
use crate::models::stage::{AcceptanceCriterion, CommandConfinement, Stage};
use crate::verify::context::CriteriaContext;

/// The part of a run's configuration every criterion is prepared with.
pub(super) struct RunSetting {
    pub(super) confinement: CommandConfinement,
    pub(super) network: NetworkAccess,
    context: CriteriaContext,
    setup: Option<String>,
    zero_test_guard: bool,
}

impl RunSetting {
    pub(super) fn new(stage: &Stage, working_dir: Option<&Path>, config: &CriteriaConfig) -> Self {
        let default_dir = PathBuf::from(".");
        let dir = working_dir.unwrap_or(&default_dir);
        let context = CriteriaContext::with_stage_id(dir, &stage.id);
        Self {
            confinement: resolve_confinement(
                stage.sandbox.command_confinement,
                config.plan_confinement,
            ),
            network: stage_network(stage, config.plan_local_binding),
            setup: expanded_setup(stage, &context),
            zero_test_guard: stage.plan_version == 2,
            context,
        }
    }

    pub(super) fn prepare<'a>(
        &self,
        index: usize,
        criterion: &'a AcceptanceCriterion,
        config: &CriteriaConfig,
    ) -> PreparedCriterion<'a> {
        prepare_criterion(
            index,
            criterion,
            self.setup.as_deref(),
            &self.context,
            config,
            self.confinement,
            self.zero_test_guard,
        )
    }
}

/// The contract digest of every acceptance criterion as this config would run
/// it, by index; `None` for a criterion the pass cache refuses because its
/// result depends on something outside the tree.
pub fn contract_digests(
    stage: &Stage,
    working_dir: Option<&Path>,
    config: &CriteriaConfig,
) -> Vec<Option<String>> {
    let setting = RunSetting::new(stage, working_dir, config);
    let acceptance_dir = working_dir.unwrap_or(Path::new("."));
    stage
        .acceptance
        .iter()
        .enumerate()
        .map(|(index, criterion)| {
            let prepared = setting.prepare(index, criterion, config);
            cache::is_cacheable(&prepared.spec.to_string(), acceptance_dir)
                .then(|| prepared.contract.digest())
                .flatten()
        })
        .collect()
}
