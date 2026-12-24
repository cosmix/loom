//! Applying a verdict by the kind of dispute it answers (DESIGN D15).
//!
//! A criterion dispute keeps `apply.rs`'s rules exactly. The other kinds never
//! send the stage to a human by their own verdict: each records what was
//! decided, tells the agent in `feedback.md`, and re-queues the stage through
//! [`requeue_or_hold_for_remaining_disputes`], so sibling disputes still hold
//! it until every one has a verdict.
//!
//! Three verdicts change nothing the agent must act on, so as the last open
//! dispute they hold the stage in `NeedsAdjudication` with no session for the
//! daemon's completion run instead
//! ([`hold_for_completion_or_remaining_disputes`]): an integrity `accept`, an
//! impact-tests `accept`, and findings `rulings` that are non-empty and all
//! close (dismiss or defer). Every other verdict re-queues.
//!
//! * findings `rulings`: appended to `reviews/<stage>/rulings.json`; each
//!   `defer` also carries its finding to `reviews/<target>/carried.json`. A
//!   `defer` whose target is missing, completed or not downstream of the
//!   stage, or any `defer` from an integration-verify stage (integration-verify
//!   never defers), turns the verdict into `NeedsMoreEvidence` naming why.
//! * contract `contract-rulings`: with an accept, amends `contracts` by the
//!   verdict's patches, writes the replacement files the rulings admit, then
//!   re-freezes the stage's frozen set; with none, feedback that every
//!   contract stands (`apply_contract_rulings.rs`). A plain `accept` or
//!   `reject` on a contract dispute is an error: recording refuses it.
//! * integrity `accept`: records each event in `reviews/<stage>/integrity.json`
//!   with the counts and hashes the adjudicator judged; `reject`: feedback to
//!   revert the changes behind the events.
//! * impact-tests `accept`: records each failure in `reviews/<stage>/impact.json`
//!   as the dispute's evidence showed it; `reject`: feedback that the failures
//!   stand (`apply_impact.rs`).
//! * freeze-refusal: every verdict hands a fresh contract writer its notice;
//!   `accept` amends contracts, harness or a format-check criterion first
//!   (`apply_freeze_refusal.rs`).

use anyhow::{bail, Context, Result};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use crate::fs::stage_store::list_all_stages;
use crate::models::dispute::{
    DisputeKind, DisputeVerdict, DisputeVerdictRecord, FindingRuling, FindingSnapshot, PlanPatch,
};
use crate::models::review::RulingKind;
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::utils::text::single_line;
use crate::verify::review::store::{CarriedFinding, Ruling};
use crate::verify::review::verdict_records;

use super::apply::{apply_needs_more_evidence, apply_reject};
use super::apply_accept::{apply_accept, apply_accept_owners};
use super::requeue::{
    hold_for_completion_or_remaining_disputes, requeue_or_hold_for_remaining_disputes,
};
use super::{apply_contract_rulings, apply_freeze_refusal, apply_impact, feedback};

#[path = "apply_integrity.rs"]
mod integrity;
use integrity::{apply_integrity_accept, integrity_reject_notice};

/// Apply `record` to `stage` by the kind of the dispute it answers.
pub(super) fn apply_by_kind(
    work_dir: &Path,
    stage: &mut Stage,
    record: &DisputeVerdictRecord,
    kind: &DisputeKind,
) -> Result<()> {
    let dispute = record.id;
    match &record.verdict {
        DisputeVerdict::NeedsMoreEvidence { questions } => {
            apply_questions(work_dir, stage, questions, kind)
        }
        DisputeVerdict::Rulings { rulings } => {
            apply_rulings(work_dir, stage, dispute, rulings, kind)
        }
        DisputeVerdict::ContractRulings {
            rulings,
            plan_patch,
        } => apply_contract_rulings::apply(work_dir, stage, dispute, kind, (rulings, plan_patch)),
        DisputeVerdict::Accept { .. } | DisputeVerdict::Reject { .. }
            if matches!(kind, DisputeKind::Contract { .. }) =>
        {
            bail!(
                "dispute {dispute} of stage '{}' is a contract dispute, whose verdict is \
                 contract-rulings",
                stage.id
            )
        }
        DisputeVerdict::Accept {
            plan_patch,
            reasoning,
            ..
        } => apply_accept_by_kind(work_dir, stage, record.id, (plan_patch, reasoning), kind),
        DisputeVerdict::Reject {
            reasoning,
            citations,
        } => apply_rejection(work_dir, stage, dispute, reasoning, citations, kind),
    }
}

/// Apply an accept verdict `(plan_patch, reasoning)` by the kind of the
/// dispute it answers.
fn apply_accept_by_kind(
    work_dir: &Path,
    stage: &mut Stage,
    dispute: u32,
    (plan_patch, reasoning): (&PlanPatch, &str),
    kind: &DisputeKind,
) -> Result<()> {
    match kind {
        DisputeKind::Integrity {
            event_ids,
            evidence,
        } => apply_integrity_accept(work_dir, stage, dispute, event_ids, evidence),
        DisputeKind::ImpactTests { test_ids, evidence } => {
            let body = apply_impact::accept(work_dir, stage, dispute, test_ids, evidence)?;
            notify_and_hold(work_dir, stage, &body)
        }
        DisputeKind::FreezeRefusal { .. } => {
            apply_freeze_refusal::accept(work_dir, stage, dispute, plan_patch, reasoning)
        }
        _ => {
            let owners = kind.owners();
            if owners.len() > 1 {
                let verdict = (plan_patch, reasoning);
                return apply_accept_owners(work_dir, stage, verdict, &owners, dispute);
            }
            let amended = kind.amended_stage(&stage.id).to_string();
            apply_accept(work_dir, stage, &amended, plan_patch, dispute, reasoning)
        }
    }
}

/// Ask the agent the verdict's questions, in the words its dispute kind calls
/// for; a freeze refusal's writer has its own round.
fn apply_questions(
    work_dir: &Path,
    stage: &mut Stage,
    questions: &[String],
    kind: &DisputeKind,
) -> Result<()> {
    if matches!(kind, DisputeKind::FreezeRefusal { .. }) {
        return apply_freeze_refusal::needs_more_evidence(work_dir, stage, questions);
    }
    let action = feedback::evidence_action(&stage.id, kind);
    apply_needs_more_evidence(work_dir, stage, questions, &action)
}

/// Apply a rejecting verdict by the kind of the dispute it answers.
fn apply_rejection(
    work_dir: &Path,
    stage: &mut Stage,
    dispute: u32,
    reasoning: &str,
    citations: &[crate::models::dispute::Citation],
    kind: &DisputeKind,
) -> Result<()> {
    match kind {
        DisputeKind::Integrity { event_ids, .. } => {
            let body = integrity_reject_notice(&stage.id, event_ids, reasoning);
            notify_and_requeue(work_dir, stage, &body)
        }
        DisputeKind::ImpactTests { test_ids, .. } => {
            let body = apply_impact::reject_notice(test_ids, reasoning);
            notify_and_requeue(work_dir, stage, &body)
        }
        DisputeKind::FreezeRefusal { .. } => {
            let body = apply_freeze_refusal::reject_notice(&stage.id, reasoning);
            notify_and_requeue(work_dir, stage, &body)
        }
        _ => apply_reject(work_dir, stage, dispute, reasoning, citations, kind),
    }
}

pub(super) fn notify_and_requeue(work_dir: &Path, stage: &mut Stage, body: &str) -> Result<()> {
    feedback::write_notice(work_dir, &stage.id, body)?;
    requeue_or_hold_for_remaining_disputes(work_dir, stage)
}

fn notify_and_hold(work_dir: &Path, stage: &mut Stage, body: &str) -> Result<()> {
    feedback::write_notice(work_dir, &stage.id, body)?;
    hold_for_completion_or_remaining_disputes(work_dir, stage)
}

fn apply_rulings(
    work_dir: &Path,
    stage: &mut Stage,
    dispute: u32,
    rulings: &[FindingRuling],
    kind: &DisputeKind,
) -> Result<()> {
    let DisputeKind::Findings { evidence, .. } = kind else {
        bail!(
            "dispute {dispute} of stage '{}' is not a findings dispute, so it takes no rulings",
            stage.id
        );
    };
    if let Some(question) = refused_defer(work_dir, stage, rulings)? {
        let action = feedback::evidence_action(&stage.id, kind);
        return apply_needs_more_evidence(work_dir, stage, &[question], &action);
    }
    for (target, carried) in carried_by_target(&stage.id, dispute, rulings, evidence)? {
        verdict_records::append_carried(work_dir, &target, &carried)?;
    }
    let recorded: Vec<Ruling> = rulings
        .iter()
        .map(|ruling| Ruling {
            finding: ruling.finding.clone(),
            ruling: ruling.ruling,
            target_stage: ruling.target_stage.clone(),
            dispute,
        })
        .collect();
    verdict_records::append_rulings(work_dir, &stage.id, &recorded)?;
    let body = rulings_notice(rulings);
    // An empty list upholds nothing only vacuously, so it re-queues.
    if !rulings.is_empty() && rulings.iter().all(|r| r.ruling.closes()) {
        notify_and_hold(work_dir, stage, &body)
    } else {
        notify_and_requeue(work_dir, stage, &body)
    }
}

/// Every `defer` ruling with its target stage.
fn defers(rulings: &[FindingRuling]) -> impl Iterator<Item = (&FindingRuling, &str)> {
    rulings
        .iter()
        .filter(|ruling| ruling.ruling == RulingKind::Defer)
        .filter_map(|ruling| Some((ruling, ruling.target_stage.as_deref()?)))
}

/// Why a `defer` cannot stand, as the question for the next round, or `None`
/// when every one can.
fn refused_defer(
    work_dir: &Path,
    stage: &Stage,
    rulings: &[FindingRuling],
) -> Result<Option<String>> {
    let Some((first, _)) = defers(rulings).next() else {
        return Ok(None);
    };
    if stage.stage_type == StageType::IntegrationVerify {
        return Ok(Some(format!(
            "The ruling on '{}' defers it, but '{}' is an integration-verify stage and \
             integration-verify never defers: rule the finding uphold or dismiss.",
            first.finding, stage.id
        )));
    }
    let stages = list_all_stages(work_dir)?;
    for (ruling, target) in defers(rulings) {
        if let Some(why) = defer_target_problem(&stages, &stage.id, target) {
            return Ok(Some(format!(
                "The ruling on '{}' cannot defer it to '{target}': {why}. Defer only to a \
                 stage that transitively depends on '{}' and has not completed, or rule the \
                 finding uphold or dismiss.",
                ruling.finding, stage.id
            )));
        }
    }
    Ok(None)
}

fn defer_target_problem(stages: &[Stage], origin: &str, target: &str) -> Option<&'static str> {
    let Some(found) = stages.iter().find(|stage| stage.id == target) else {
        return Some("no such stage exists");
    };
    if found.status == StageStatus::Completed {
        return Some("that stage has already completed");
    }
    if !depends_on(stages, target, origin) {
        return Some("that stage does not depend on this one");
    }
    None
}

/// Whether `stage_id` transitively depends on `ancestor`.
fn depends_on(stages: &[Stage], stage_id: &str, ancestor: &str) -> bool {
    let dependencies: HashMap<&str, &[String]> = stages
        .iter()
        .map(|stage| (stage.id.as_str(), stage.dependencies.as_slice()))
        .collect();
    let mut seen: HashSet<&str> = HashSet::new();
    let mut queue = vec![stage_id];
    while let Some(current) = queue.pop() {
        for dependency in dependencies.get(current).copied().unwrap_or_default() {
            let dependency = dependency.as_str();
            if dependency == ancestor {
                return true;
            }
            if seen.insert(dependency) {
                queue.push(dependency);
            }
        }
    }
    false
}

/// The deferred findings as their targets' carried findings. A finding the
/// stage raised itself gets the id `<stage>/F-<round>-<k>`; one it carried
/// from an earlier stage keeps that stage as its origin, and its id.
fn carried_by_target(
    stage_id: &str,
    dispute: u32,
    rulings: &[FindingRuling],
    evidence: &[FindingSnapshot],
) -> Result<BTreeMap<String, Vec<CarriedFinding>>> {
    let mut by_target: BTreeMap<String, Vec<CarriedFinding>> = BTreeMap::new();
    for (ruling, target) in defers(rulings) {
        let snapshot = evidence
            .iter()
            .find(|snapshot| snapshot.id == ruling.finding)
            .with_context(|| {
                format!(
                    "dispute {dispute} holds no evidence for finding '{}'",
                    ruling.finding
                )
            })?;
        let (id, origin_stage) = match &snapshot.origin_stage {
            Some(origin) => (snapshot.id.clone(), origin.clone()),
            None => (format!("{stage_id}/{}", snapshot.id), stage_id.to_string()),
        };
        by_target
            .entry(target.to_string())
            .or_default()
            .push(CarriedFinding {
                id,
                origin_stage,
                finding: snapshot.finding.clone(),
                dispute,
            });
    }
    Ok(by_target)
}

/// Feedback listing the upheld findings to fix, then the closed ones.
fn rulings_notice(rulings: &[FindingRuling]) -> String {
    let mut body = String::from("The adjudicator ruled on your disputed review findings.\n\n");
    let (upheld, closed): (Vec<_>, Vec<_>) = rulings.iter().partition(|r| !r.ruling.closes());
    let action = if upheld.is_empty() {
        "Action: none of the disputed findings needs a change.\n"
    } else {
        "Action: fix every upheld finding and have the fix re-reviewed.\n"
    };
    for (heading, group) in [
        ("Upheld: fix these", upheld),
        ("Closed: no change needed", closed),
    ] {
        if group.is_empty() {
            continue;
        }
        body.push_str(&format!("### {heading}\n\n"));
        for ruling in group {
            let outcome = match ruling.ruling {
                RulingKind::Uphold => "upheld".to_string(),
                RulingKind::Dismiss => "dismissed".to_string(),
                RulingKind::Defer => format!(
                    "deferred to {}",
                    ruling.target_stage.as_deref().unwrap_or_default()
                ),
            };
            let reasoning = single_line(&ruling.reasoning);
            body.push_str(&format!("- {} {outcome}: {reasoning}\n", ruling.finding));
        }
        body.push('\n');
    }
    body.push_str(action);
    body
}
