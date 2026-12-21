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
    let digests = digests(stage, working_dir, config, false, true);
    digests.into_iter().map(|(contract, _)| contract).collect()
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
    let digests = contract_and_execution_digests(stage, working_dir, config);
    digests
        .into_iter()
        .map(|(_, execution)| execution)
        .collect()
}

/// [`contract_digests`] and [`execution_digests`] from one preparation of each
/// criterion: per criterion, `(contract, execution)`.
pub fn contract_and_execution_digests(
    stage: &Stage,
    working_dir: Option<&Path>,
    config: &CriteriaConfig,
) -> Vec<(Option<String>, Option<String>)> {
    digests(stage, working_dir, config, true, true)
}

/// Like [`contract_and_execution_digests`], but the contract digest does not
/// depend on the pass cache accepting the command: a held gate result is keyed
/// on these digests alone (the recorded tree is not compared), so it needs no
/// list of the files the command reads. The
/// execution digest stays `None` for a criterion the pass cache refuses.
pub fn held_contract_and_execution_digests(
    stage: &Stage,
    working_dir: Option<&Path>,
    config: &CriteriaConfig,
) -> Vec<(Option<String>, Option<String>)> {
    digests(stage, working_dir, config, true, false)
}

/// Each criterion prepared once; the execution digest only when
/// `with_execution`, which hashes the executables the command names. With
/// `cacheable_only`, a command the pass cache refuses has no contract digest.
fn digests(
    stage: &Stage,
    working_dir: Option<&Path>,
    config: &CriteriaConfig,
    with_execution: bool,
    cacheable_only: bool,
) -> Vec<(Option<String>, Option<String>)> {
    let setting = RunSetting::new(stage, working_dir, config);
    let acceptance_dir = working_dir.unwrap_or(Path::new("."));
    stage
        .acceptance
        .iter()
        .enumerate()
        .map(|(index, criterion)| {
            let prepared = setting.prepare(index, criterion, config);
            let cacheable = cache::is_cacheable(&prepared.spec.to_string(), acceptance_dir);
            let contract = (cacheable || !cacheable_only)
                .then(|| prepared.contract.digest())
                .flatten();
            let execution = (with_execution && cacheable && contract.is_some())
                .then(|| execution_of(&prepared, &setting, working_dir, config))
                .flatten();
            (contract, execution)
        })
        .collect()
}

/// The digest of `prepared`'s execution identity; `None` where the pass cache
/// cannot bind it.
fn execution_of(
    prepared: &PreparedCriterion<'_>,
    setting: &RunSetting,
    working_dir: Option<&Path>,
    config: &CriteriaConfig,
) -> Option<String> {
    if config.memory_journals.is_some() {
        return None;
    }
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
}
