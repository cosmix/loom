//! What one acceptance run shares across its criteria, and the contract and
//! execution digests it would give them. The runner, [`contract_digests`] and
//! [`execution_digests`] prepare each criterion through [`RunSetting`], so they
//! cannot drift.

use std::path::{Path, PathBuf};

use super::cache;
use super::cache_fingerprint::ExecutionIdentity;
use super::config::CriteriaConfig;
use super::confine::host::NetworkAccess;
use super::confine::{prepare_reading_journals, resolve_confinement, stage_network};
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

/// Per criterion, a digest of the execution identity the pass cache binds
/// (`ExecutionIdentity::digest`); `None` where the cache would not serve the
/// criterion: no contract digest, an identity that cannot be bound (an
/// inherited confinement, a dynamic command, a removed environment variable),
/// or granted memory journals, whose content no fingerprint holds.
pub fn execution_digests(
    stage: &Stage,
    working_dir: Option<&Path>,
    config: &CriteriaConfig,
) -> Vec<Option<String>> {
    let setting = RunSetting::new(stage, working_dir, config);
    let contracts = contract_digests(stage, working_dir, config);
    stage
        .acceptance
        .iter()
        .enumerate()
        .map(|(index, criterion)| {
            contracts.get(index)?.as_ref()?;
            if config.memory_journals.is_some() {
                return None;
            }
            let prepared = setting.prepare(index, criterion, config);
            let command = prepare_reading_journals(
                &prepared.spec,
                working_dir,
                config.tree_root.as_deref(),
                setting.confinement,
                setting.network,
                config.stage_cache.as_ref(),
                None,
            )
            .ok()?;
            ExecutionIdentity::from_prepared(&command, setting.confinement)?.digest()
        })
        .collect()
}
