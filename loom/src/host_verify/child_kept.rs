//! The kept-pass flow of host jobs (`kept`): a check records its passes; an
//! eligible completion runs every criterion without a kept pass, then the kept
//! ones that are not test-runner criteria, then its checks (`child_complete`),
//! and last the kept test-runner criteria the impact-selected tests do not
//! vouch for ([`last_phase`]). A failure holds the kept criteria not yet run.
//! The job stores its passes once its tree is known not to have moved.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;

use super::child::{run_configured, JobTree, Progress, SUMMARY_MAX_BYTES};
use super::child_progress::acceptance_label;
use super::kept::{
    self, change_set, confirm_kept, eligible, forget_selected, keeps_passes, kept_indices,
    record_passes, ChangeSet, CriterionDigest, Evidence, KeptBinding, KeptPasses,
};
use super::{store, CriterionOutcome, JobRecord, RunOrigin};
use crate::handoff::completion::policy::effective_policy_hash;
use crate::models::dispute::truncate_to_byte_limit;
use crate::models::stage::{AcceptanceCriterion, Stage};
use crate::testrun::{recognize::located_invocations, registry};
use crate::verify::contracts::changes::stage_base;
use crate::verify::criteria::{contract_and_execution_digests, CachePolicy, CriteriaConfig};

/// The summary reason of a pass held while another criterion fails.
const HELD: &str = "kept while another check fails";
/// The summary reason of a pass the impact-selected tests vouch for.
const VOUCHED: &str = "kept: the impact-selected tests cover the change since it ran";

/// What a job keys its passes on.
pub(super) struct Ledger {
    pub(super) binding: KeptBinding,
    pub(super) now: ChangeSet,
    pub(super) digests: Vec<Option<CriterionDigest>>,
}

/// What an eligible completion carries from its acceptance phases to its
/// last phase and its store.
pub(super) struct KeptRun {
    pub(super) ledger: Ledger,
    /// The ledger as the job found it.
    pub(super) stored: Option<KeptPasses>,
    pub(super) test_runner: Vec<bool>,
    pub(super) config: CriteriaConfig,
    /// The kept test-runner criteria the last phase decides.
    pub(super) pending: BTreeSet<usize>,
}

/// The last phase's decision over [`KeptRun::pending`].
#[derive(Debug, PartialEq, Eq)]
pub(super) struct LastPhase {
    pub(super) rerun: BTreeSet<usize>,
    pub(super) vouched: BTreeSet<usize>,
}

/// A check job, as its kept passes need it.
pub(super) struct CheckJob<'a> {
    pub(super) work_dir: &'a Path,
    pub(super) record: &'a JobRecord,
    pub(super) stage: &'a Stage,
    pub(super) tree: &'a JobTree,
    /// The policy the check runs under (`check_cache_policy`).
    pub(super) cache: CachePolicy,
    pub(super) config: &'a CriteriaConfig,
}

/// Run the check's acceptance and the rest of its pipeline (`run`), and keep
/// the ledger true. Before `run`, the stored pass of every criterion the check
/// selected is removed; after it, when it returned `Ok(None)` (the tree did
/// not move), the check's passes are stored. A check whose run stopped with
/// `Err` leaves the invalidated ledger; a check that cannot store its passes
/// removes the ledger before it runs.
pub(super) fn record_check_passes(
    job: &CheckJob<'_>,
    progress: &Progress,
    run: impl FnOnce() -> Result<Option<String>>,
) -> Result<Option<String>> {
    if !keeps_passes(job.stage) {
        return run();
    }
    let opened = eligible(job.stage, job.record.kind, job.cache)
        .then(|| check_ledger(job))
        .flatten();
    let (work_dir, stage_id) = (job.work_dir, job.stage.id.as_str());
    if opened.is_none() {
        // A kill mid-run must not leave the passes of the criteria it selects.
        forget_kept(work_dir, stage_id);
    }
    let checked = run();
    match (&checked, opened) {
        (Ok(None), Some((ledger, stored))) => {
            let outcomes = progress.outcomes();
            let tree = ledger.now.tree();
            let record = record_passes(stored, ledger.binding, &ledger.digests, &outcomes, tree);
            store_or_forget(work_dir, stage_id, Some(&record));
        }
        // The run stopped before the final tree comparison: no new pass, and
        // the invalidated ledger holds none of a selected criterion.
        (Err(_), Some(_)) => {}
        _ => forget_kept(work_dir, stage_id),
    }
    checked
}

/// The check's ledger and the stored record less every selected criterion,
/// already saved; `None` when the check cannot store passes.
fn check_ledger(job: &CheckJob<'_>) -> Option<(Ledger, Option<KeptPasses>)> {
    let (stage, work_dir) = (job.stage, job.work_dir);
    let policy = effective_policy_hash(stage, work_dir);
    let ledger = open_ledger(
        stage,
        job.tree,
        work_dir,
        &job.record.session_id,
        policy,
        job.config,
    )?;
    let mut stored = load_stored(work_dir, &stage.id).filter(|s| s.binding == ledger.binding);
    if let Some(stored) = stored.as_mut() {
        forget_selected(stored, job.record.criteria.as_deref());
    }
    store_or_forget(work_dir, &stage.id, stored.as_ref());
    Some((ledger, stored))
}

/// The completion's first two phases under the stored ledger. Without a
/// binding or a change set it forgets the ledger, runs every criterion and
/// returns `None`.
pub(super) fn run_keeping(
    stage: &Stage,
    tree: &JobTree,
    work_dir: &Path,
    record: &JobRecord,
    policy: &str,
    config: CriteriaConfig,
    progress: &Progress,
) -> Result<Option<KeptRun>> {
    let stored = load_stored(work_dir, &stage.id);
    // The stored passes describe earlier jobs. A run killed before it stores its own, or whose
    // store fails, must not leave them for the next run to keep.
    forget_kept(work_dir, &stage.id);
    let policy = Ok(policy.to_string());
    let Some(ledger) = open_ledger(stage, tree, work_dir, &record.session_id, policy, &config)
    else {
        run_configured(stage, tree, &config)?;
        return Ok(None);
    };
    let kept = kept_indices(stored.as_ref(), &ledger.binding, &ledger.digests);
    let dir = tree.paths.acceptance_dir.as_deref();
    let mut run = KeptRun {
        test_runner: test_runner_flags(stage, dir),
        ledger,
        stored,
        config,
        pending: BTreeSet::new(),
    };
    run.pending = run_in_phases(stage, tree, &run, kept, progress)?;
    Ok(Some(run))
}

/// Phase one runs every criterion not in `kept`; when one fails, the kept ones
/// are held. Phase two runs the kept criteria that are not test-runner
/// criteria; when one fails, the kept test-runner criteria are held. Returns
/// the kept test-runner criteria the last phase decides, none after a failure.
fn run_in_phases(
    stage: &Stage,
    tree: &JobTree,
    run: &KeptRun,
    kept: BTreeSet<usize>,
    progress: &Progress,
) -> Result<BTreeSet<usize>> {
    let remaining = (0..stage.acceptance.len())
        .filter(|index| !kept.contains(index))
        .collect();
    // An Err partway through a phase leaves the criteria after it without an outcome, as the
    // runner always has; the job fails.
    let first = run_selected(stage, tree, &run.config, remaining);
    if first.is_err() || !confirm_kept(&progress.outcomes()) {
        record_kept(stage, &kept, HELD, progress);
        return first.map(|()| BTreeSet::new());
    }
    let (tests, others): (BTreeSet<usize>, BTreeSet<usize>) = kept
        .into_iter()
        .partition(|index| run.test_runner.get(*index) == Some(&true));
    let second = run_selected(stage, tree, &run.config, others);
    if second.is_err() || !confirm_kept(&progress.outcomes()) {
        record_kept(stage, &tests, HELD, progress);
        return second.map(|()| BTreeSet::new());
    }
    Ok(tests)
}

/// The last phase. When the completion checks failed, the pending criteria
/// are held. When they passed, [`last_phase`] decides: its reruns go through
/// the ordinary acceptance runner, the rest are recorded as vouched for.
pub(super) fn run_last_phase(
    run: &KeptRun,
    stage: &Stage,
    tree: &JobTree,
    progress: &Progress,
    checks_passed: bool,
    vouched: Option<BTreeSet<String>>,
) -> Result<()> {
    if !checks_passed {
        record_kept(stage, &run.pending, HELD, progress);
        return Ok(());
    }
    let decided = last_phase(run, vouched.as_ref());
    run_selected(stage, tree, &run.config, decided.rerun)?;
    record_kept(stage, &decided.vouched, VOUCHED, progress);
    Ok(())
}

/// Which pending criteria run and which the gate's `vouched` files cover.
/// `vouched` is `None` when the gate gave no conclusive answer: every pending
/// criterion then runs.
pub(super) fn last_phase(run: &KeptRun, vouched: Option<&BTreeSet<String>>) -> LastPhase {
    let rerun = match &run.stored {
        Some(stored) => kept::must_run(
            stored,
            &run.pending,
            Evidence {
                test_runner: &run.test_runner,
                digests: &run.ledger.digests,
                now: &run.ledger.now.files,
                vouched,
            },
        ),
        None => run.pending.clone(),
    };
    let vouched = run.pending.difference(&rerun).copied().collect();
    LastPhase { rerun, vouched }
}

/// Store the completion's passes on the change set it ran on. The caller has
/// checked that its tree did not move.
pub(super) fn store_passes(
    run: KeptRun,
    work_dir: &Path,
    stage_id: &str,
    outcomes: &[CriterionOutcome],
) {
    let (ledger, tree) = (&run.ledger, run.ledger.now.tree());
    let binding = ledger.binding.clone();
    let record = record_passes(run.stored, binding, &ledger.digests, outcomes, tree);
    store_or_forget(work_dir, stage_id, Some(&record));
}

/// The binding, change set and digests of a job; `None`, with a warning, when
/// the binding or the change set cannot be built or their bases differ.
fn open_ledger(
    stage: &Stage,
    tree: &JobTree,
    work_dir: &Path,
    session_id: &str,
    policy: Result<String>,
    config: &CriteriaConfig,
) -> Option<Ledger> {
    let built = policy.and_then(|policy| {
        let base = stage_base(&tree.git, work_dir)?;
        let now = change_set(&tree.git, work_dir, &base)?;
        let session_id = session_id.to_string();
        let binding = KeptBinding {
            session_id,
            policy,
            base,
        };
        Ok((binding, now))
    });
    let (binding, now) = built
        .map_err(|error| tracing::warn!(error = %format!("{error:#}"), "no pass is kept"))
        .ok()?;
    let digests = criterion_digests(stage, tree.paths.acceptance_dir.as_deref(), config);
    Some(Ledger {
        binding,
        now,
        digests,
    })
}

/// Each criterion's contract and execution digests as `config` runs it in
/// `dir`; `None` without a contract digest.
fn criterion_digests(
    stage: &Stage,
    dir: Option<&Path>,
    config: &CriteriaConfig,
) -> Vec<Option<CriterionDigest>> {
    let digests = contract_and_execution_digests(stage, dir, config);
    let digest = |(contract, execution)| {
        Some(CriterionDigest {
            contract: contract?,
            execution,
        })
    };
    digests.into_iter().map(digest).collect()
}

/// Per criterion, whether it is a test-runner criterion; all `false` without
/// an acceptance directory or under a stage setup, which the gate never runs.
fn test_runner_flags(stage: &Stage, dir: Option<&Path>) -> Vec<bool> {
    stage
        .acceptance
        .iter()
        .map(|criterion| {
            dir.is_some_and(|dir| stage.setup.is_empty() && is_test_runner(criterion, dir))
        })
        .collect()
}

/// Whether the impact gate's own command stands in for `criterion`: it
/// expects only exit code 0, holds no shell expansion character, and every simple
/// command in it is one an adapter recognises, says its gate command stands in
/// for, and says runs tests of only the code the gate's graph binds
/// (`selection_closed`, asked in the directory the command runs in).
pub(super) fn is_test_runner(criterion: &AcceptanceCriterion, dir: &Path) -> bool {
    if let AcceptanceCriterion::Extended(check) = criterion {
        let expects_output = !check.stdout_contains.is_empty()
            || !check.stdout_not_contains.is_empty()
            || check.stderr_empty == Some(true);
        if expects_output || check.exit_code.is_some_and(|code| code != 0) {
            return false;
        }
    }
    let command = criterion.command();
    // An expansion (parameter, command, brace, tilde, glob) can add flags or
    // environment the gate's command lacks; any occurrence, quoted or not, disqualifies.
    if command.contains(['$', '`', '{', '}', '~', '*', '?', '[']) {
        return false;
    }
    let located = located_invocations(command, dir);
    !located.is_empty()
        && located.iter().all(|(run_dir, argv)| {
            registry::all().iter().any(|adapter| {
                adapter.recognizes(argv)
                    && adapter.selection_equivalent(argv)
                    && adapter.selection_closed(argv, run_dir)
            })
        })
}

/// Record `indexes` as passed without a run, for `why`.
fn record_kept(stage: &Stage, indexes: &BTreeSet<usize>, why: &str, progress: &Progress) {
    for index in indexes {
        let summary = format!("  ✓ passed ({why}): {}", stage.acceptance[*index].command());
        let outcome = CriterionOutcome {
            label: acceptance_label(*index),
            passed: true,
            summary: truncate_to_byte_limit(&summary, SUMMARY_MAX_BYTES),
            log: None,
            duration_ms: None,
            origin: Some(RunOrigin::Kept),
        };
        progress.record(outcome, None);
    }
}

/// Run the criteria at `only`; the runner refuses an empty selection, which
/// here has nothing to run.
fn run_selected(
    stage: &Stage,
    tree: &JobTree,
    config: &CriteriaConfig,
    only: BTreeSet<usize>,
) -> Result<()> {
    if only.is_empty() {
        return Ok(());
    }
    run_configured(stage, tree, &config.clone().with_only(Some(only)))
}

fn load_stored(work_dir: &Path, stage_id: &str) -> Option<KeptPasses> {
    store::load_kept(work_dir, stage_id).unwrap_or_else(|error| {
        tracing::warn!(error = %format!("{error:#}"), "the kept passes cannot be read");
        None
    })
}

/// Store `record`, or remove the ledger when there is none, it holds no pass
/// or it cannot be stored.
fn store_or_forget(work_dir: &Path, stage_id: &str, record: Option<&KeptPasses>) {
    let Some(record) = record.filter(|record| !record.passes.is_empty()) else {
        return forget_kept(work_dir, stage_id);
    };
    if let Err(error) = store::save_kept(work_dir, stage_id, record) {
        tracing::warn!(error = %format!("{error:#}"), "the passes were not stored");
        forget_kept(work_dir, stage_id);
    }
}

pub(super) fn forget_kept(work_dir: &Path, stage_id: &str) {
    if let Err(error) = store::remove_kept(work_dir, stage_id) {
        tracing::warn!(error = %format!("{error:#}"), "the kept passes were not removed");
    }
}

#[cfg(test)]
#[path = "child_kept_tests.rs"]
mod tests;
