//! Check a stage's unit claims before spawning, once per attempt (decision C1).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{mpsc, Arc};
use std::time::Duration;

use anyhow::{anyhow, Result};

use crate::models::stage::{Stage, UnitSpec, WaivedPath};
use crate::orchestrator::busy::{self, BusyOp};
use crate::orchestrator::tick::Phase;
use crate::plan::claims::{
    self, ClaimFailure, ClaimText, ConsumerReport, GitTree, StageUnits, TreeView,
};
use crate::plan::regenerated;
use crate::unit_claims::{self, ClaimState, UnitClaim, UnitClaims};
use crate::utils::text::single_line;
use crate::verify::contracts::normalize;

mod texts;

pub(crate) use texts::read_claim_texts;
#[cfg(test)]
use texts::MAX_CLAIM_TEXT_BYTES;

// The check reads the tree once per attempt while the gate holds the stage's
// admission lock. Revisit when stage start moves off the scheduler thread.
pub(crate) const CHECK_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_TEXT_BYTES: usize = 512;
const MAX_FAILURES: usize = 20;
const MAX_NOTES: usize = 20;

/// What ownership and waive are read from: every stage record of the plan, and
/// the regenerated globs of the init snapshot.
#[derive(Debug, Clone, Default)]
pub(crate) struct PlanContext {
    pub stages: Vec<Stage>,
    pub regenerated: Vec<String>,
}

/// The signature of [`crate::plan::claims::resolve_claims`].
type ResolveFn =
    fn(&dyn TreeView, &[StageUnits<'_>], Option<&str>, &[ClaimText]) -> Result<Vec<ClaimFailure>>;
/// The signature of [`crate::plan::claims::unowned_consumers`].
type ConsumersFn =
    fn(&dyn TreeView, &[StageUnits<'_>], Option<&str>, &[String]) -> Result<ConsumerReport>;

/// The claim functions the check calls; tests inject their own.
#[derive(Clone, Copy)]
pub(crate) struct CheckFns {
    pub resolve: ResolveFn,
    pub consumers: ConsumersFn,
}

impl CheckFns {
    pub(crate) const REAL: CheckFns = CheckFns {
        resolve: claims::resolve_claims,
        consumers: claims::unowned_consumers,
    };
}

pub(crate) fn run_once(work_dir: &Path, stage: &Stage, worktree: &Path) {
    if stage.unit_record.units.is_empty() {
        return;
    }
    busy::while_busy(
        work_dir,
        Phase::Spawning,
        BusyOp::UnitClaims,
        &stage.id,
        || match GitTree::at_head(worktree) {
            Ok(tree) => run_with(
                work_dir,
                stage,
                worktree,
                Arc::new(tree),
                CheckFns::REAL,
                CHECK_TIMEOUT,
            ),
            Err(error) if needs_check(work_dir, stage) => record_unchecked(work_dir, stage, &error),
            Err(_) => {}
        },
    );
}

pub(crate) fn run_with(
    work_dir: &Path,
    stage: &Stage,
    worktree: &Path,
    tree: Arc<dyn TreeView + Send + Sync>,
    check: CheckFns,
    timeout: Duration,
) {
    if !needs_check(work_dir, stage) {
        return;
    }

    let (tx, rx) = mpsc::channel();
    let scan_stage = stage.clone();
    let scan_work_dir = work_dir.to_path_buf();
    let scan_worktree = worktree.to_path_buf();
    let spawned = std::thread::Builder::new().spawn(move || {
        let units = &scan_stage.unit_record.units;
        let result = read_plan_context(&scan_work_dir).and_then(|plan| {
            let texts = read_claim_texts(&scan_work_dir, &scan_worktree, units)?;
            let stage = &scan_stage;
            Ok(check_units(&*tree, &plan, stage, units, &texts, check))
        });
        let _ = tx.send(result);
    });
    if let Err(error) = spawned {
        record_unchecked(work_dir, stage, &error.into());
        return;
    }

    // Only the caller writes the record, so a late scan result is discarded.
    match rx.recv_timeout(timeout) {
        Ok(Ok(claims)) => record(work_dir, claims),
        Ok(Err(error)) => record_unchecked(work_dir, stage, &error),
        Err(error) => record_unchecked(work_dir, stage, &receive_error(error, timeout)),
    }
}

fn receive_error(error: mpsc::RecvTimeoutError, timeout: Duration) -> anyhow::Error {
    let message = match error {
        mpsc::RecvTimeoutError::Timeout => {
            format!("unit claim check timed out after {} s", timeout.as_secs())
        }
        mpsc::RecvTimeoutError::Disconnected => "unit claim check stopped without an answer".into(),
    };
    anyhow!(message)
}

fn needs_check(work_dir: &Path, stage: &Stage) -> bool {
    if stage.unit_record.units.is_empty() {
        return false;
    }
    match unit_claims::load(work_dir, &stage.id) {
        Ok(claims) => claims.is_none(),
        Err(error) => {
            eprintln!(
                "Warning: cannot read the unit claims of stage '{}': {}",
                single_line(&stage.id),
                single_line(&format!("{error:#}"))
            );
            false
        }
    }
}

fn record_unchecked(work_dir: &Path, stage: &Stage, error: &anyhow::Error) {
    let claims = all_unchecked(stage, &stage.unit_record.units, error);
    record(work_dir, claims);
}

fn record(work_dir: &Path, mut claims: UnitClaims) {
    unit_claims::fit(&mut claims);
    let id = single_line(&claims.stage_id);
    if let Err(error) = unit_claims::save(work_dir, &claims) {
        eprintln!(
            "Warning: cannot record the unit claims of stage '{id}': {}",
            single_line(&format!("{error:#}"))
        );
        return;
    }
    let (mut resolved, mut held, mut unchecked) = (0, 0, 0);
    for claim in claims.units.values() {
        match claim.state {
            ClaimState::Resolved => resolved += 1,
            ClaimState::Held => held += 1,
            ClaimState::Unchecked => unchecked += 1,
        }
    }
    println!("  Unit claims of '{id}': {resolved} resolved, {held} held, {unchecked} unchecked");
}

pub(crate) fn read_plan_context(work_dir: &Path) -> Result<PlanContext> {
    let mut stages = crate::fs::stage_store::list_all_stages(work_dir)?;
    for stage in &mut stages {
        stage.unit_record.units = unit_claims::effective_units(work_dir, stage)?;
    }
    let regenerated = regenerated::read_snapshot(work_dir)?
        .into_iter()
        .flat_map(|entry| entry.paths)
        .collect();
    Ok(PlanContext {
        stages,
        regenerated,
    })
}

pub(crate) fn check_units(
    tree: &dyn TreeView,
    plan: &PlanContext,
    stage: &Stage,
    units: &[UnitSpec],
    texts: &[ClaimText],
    check: CheckFns,
) -> UnitClaims {
    let inputs = std::iter::once((stage, units)).chain(
        plan.stages
            .iter()
            .filter(|other| other.id != stage.id)
            .map(|other| (other, other.unit_record.units.as_slice())),
    );
    let mapped: Vec<_> = inputs
        .map(|(owner, units)| {
            let units = map_units(owner, units);
            (owner, units, map_waive(owner), exemptions(owner, plan))
        })
        .collect();
    let stages: Vec<_> = mapped
        .iter()
        .map(|(owner, units, waive, exempt_paths)| StageUnits {
            stage_id: &owner.id,
            units,
            waive,
            exempt_paths,
        })
        .collect();
    let excluded: Vec<_> = texts.iter().map(|text| text.source.clone()).collect();
    let failures = match (check.resolve)(tree, &stages, Some(&stage.id), texts) {
        Ok(failures) => failures,
        Err(error) => return all_unchecked(stage, units, &error),
    };
    let report = match (check.consumers)(tree, &stages, Some(&stage.id), &excluded) {
        Ok(report) => report,
        Err(error) => return all_unchecked(stage, units, &error),
    };
    resolved_claims(stage, units, failures, report)
}

/// Paths are spelled as `loom plan verify` spells them: from the root, without `.`.
fn map_units(stage: &Stage, units: &[UnitSpec]) -> Vec<UnitSpec> {
    let working_dir = stage.working_dir.as_deref().unwrap_or(".");
    let mut mapped = units.to_vec();
    for unit in &mut mapped {
        for entry in &mut unit.owns {
            *entry = regenerated::from_root(working_dir, entry);
        }
        unit.brief = normalize(&unit.brief);
    }
    mapped
}

fn map_waive(stage: &Stage) -> Vec<WaivedPath> {
    let mut waive = stage.unit_record.waive.clone();
    for waived in &mut waive {
        waived.path = normalize(&waived.path);
    }
    waive
}

fn exemptions(stage: &Stage, plan: &PlanContext) -> Vec<String> {
    let working_dir = stage.working_dir.as_deref().unwrap_or(".");
    stage
        .contracts
        .iter()
        .map(|contract| &contract.file)
        .chain(&stage.harness)
        .map(|entry| regenerated::from_root(working_dir, entry))
        .chain(plan.regenerated.iter().map(|glob| normalize(glob)))
        .collect()
}

fn resolved_claims(
    stage: &Stage,
    units: &[UnitSpec],
    failures: Vec<ClaimFailure>,
    report: ConsumerReport,
) -> UnitClaims {
    let mut claims = UnitClaims {
        stage_id: stage.id.clone(),
        units: unit_entries(units, ClaimState::Resolved, &[]),
        notes: Vec::new(),
    };
    let findings = failures
        .into_iter()
        .map(|finding| (finding.unit_id, finding.claim, finding.reason));
    let warnings = report
        .warnings
        .into_iter()
        .map(|finding| (finding.unit_id, finding.claim, finding.reason));
    for (unit_id, claim, reason) in findings.chain(warnings) {
        apply_finding(&mut claims, &unit_id, &claim, &reason);
    }
    let remaining = MAX_NOTES - claims.notes.len();
    claims
        .notes
        .extend(report.notes.iter().take(remaining).map(|note| clean(note)));
    claims
}

fn apply_finding(claims: &mut UnitClaims, unit_id: &str, claim: &str, reason: &str) {
    if let Some(unit) = claims.units.get_mut(unit_id) {
        unit.state = ClaimState::Held;
        if unit.failures.len() < MAX_FAILURES {
            // A reason that does not name its claim says nothing to amend.
            unit.failures.push(if reason.contains(claim) {
                clean(reason)
            } else {
                clean(&format!("{claim}: {reason}"))
            });
        }
    } else if claims.notes.len() < MAX_NOTES {
        claims.notes.push(clean(&format!("{claim}: {reason}")));
    }
}

fn clean(text: &str) -> String {
    let mut line = single_line(text);
    line.truncate(line.floor_char_boundary(MAX_TEXT_BYTES));
    line
}

pub(crate) fn all_unchecked(
    stage: &Stage,
    units: &[UnitSpec],
    error: &anyhow::Error,
) -> UnitClaims {
    let reason = clean(&format!("{error:#}"));
    UnitClaims {
        stage_id: stage.id.clone(),
        units: unit_entries(units, ClaimState::Unchecked, &[reason]),
        notes: Vec::new(),
    }
}

fn unit_entries(
    units: &[UnitSpec],
    state: ClaimState,
    failures: &[String],
) -> BTreeMap<String, UnitClaim> {
    let mut entries = BTreeMap::new();
    for unit in units {
        let entry = UnitClaim {
            state,
            failures: failures.to_vec(),
            amended: None,
            brief: normalize(&unit.brief),
        };
        entries.insert(unit.id.clone(), entry);
    }
    entries
}

#[cfg(test)]
#[path = "unit_claims_check_tests.rs"]
mod tests;
