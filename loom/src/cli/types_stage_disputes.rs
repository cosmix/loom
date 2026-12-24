//! Arguments of `loom stage dispute-criteria`, `dispute-findings`,
//! `dispute-contract` and `dispute-integrity` (DESIGN D15): one request each,
//! several ids per request so one retire and respawn covers a whole review
//! round.

use crate::commands::stage::{DisputeFiling, DisputeTarget};
use crate::models::dispute::{CriterionField, CriterionTarget, OwnerEntries};
use crate::validation::{clap_description_validator, clap_id_validator};
use crate::verify::impact_tests::check_failure_id;
use anyhow::{bail, Result};
use clap::{Args, ValueEnum};
use std::path::PathBuf;

/// What `loom stage dispute-criteria` disputes.
///
/// A clap-level mirror of [`CriterionField`], the pattern `AmendField` uses,
/// plus `impact-tests`, which names failing tests rather than a plan list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum DisputeField {
    /// The stage's acceptance criteria.
    Acceptance,
    /// The stage's wiring checks.
    Wiring,
    /// The stage's wiring tests.
    WiringTests,
    /// The stage's artifact patterns.
    Artifacts,
    /// The stage's reachable entries.
    Reachable,
    /// Failing impact-selected tests the stage did not cause.
    ImpactTests,
}

impl DisputeField {
    /// The model-level list selector; `None` for `impact-tests`.
    pub fn to_field(self) -> Option<CriterionField> {
        match self {
            DisputeField::Acceptance => Some(CriterionField::Acceptance),
            DisputeField::Wiring => Some(CriterionField::Wiring),
            DisputeField::WiringTests => Some(CriterionField::WiringTests),
            DisputeField::Artifacts => Some(CriterionField::Artifacts),
            DisputeField::Reachable => Some(CriterionField::Reachable),
            DisputeField::ImpactTests => None,
        }
    }
}

#[derive(Args)]
pub struct DisputeCriteriaArgs {
    /// Stage ID (alphanumeric, dash, underscore only; max 128 characters)
    #[arg(value_parser = clap_id_validator)]
    pub stage_id: String,

    /// Which list --criterion-index indexes: `acceptance` (the default),
    /// `wiring`, `wiring-tests`, `artifacts` or `reachable`, as `loom stage
    /// complete` labels a failure `[criterion n]`, `[wiring n]`,
    /// `[wiring_tests n]`, `[artifact n]` or `[reachable n]`. `impact-tests`
    /// disputes failing impact-selected tests, named with --test.
    #[arg(long, value_enum, default_value = "acceptance")]
    pub field: DisputeField,

    /// Index (0-based) of a disputed entry in --field's list. Repeat it, or
    /// list several after one flag, to dispute every failing entry in one
    /// filing.
    #[arg(long = "criterion-index", num_args = 1..)]
    pub criterion_indices: Vec<usize>,

    /// With --field wiring or reachable, from an integration-verify stage: the
    /// completed stage whose list --criterion-index names, as the aggregated
    /// re-verification labels a failure `<stage>: [wiring n]` or
    /// `<stage>: [reachable n]`.
    #[arg(long = "owner-stage", value_parser = clap_id_validator)]
    pub owner_stage: Option<String>,

    /// For several stages failing for one cause, name each entry as <stage>:<n>.
    /// Repeat with --field wiring or --field reachable.
    #[arg(
        long = "criterion",
        conflicts_with_all = ["owner_stage", "criterion_indices"],
        value_parser = parse_criterion
    )]
    pub criteria: Vec<OwnerEntries>,

    /// With --field impact-tests: the id of a failing impact-selected test
    /// selection (`IT-<runner>:<package>`), as `loom stage complete` lists it.
    #[arg(long = "test", num_args = 1..)]
    pub tests: Vec<String>,

    /// Reason the criterion is wrong or impossible, or why the stage did not
    /// cause the failing tests (max 500 chars).
    #[arg(long, value_parser = clap_description_validator)]
    pub reason: String,

    /// Optional commit SHA cited as evidence.
    #[arg(long = "evidence-commit")]
    pub evidence_commit: Option<String>,

    /// Optional path to a captured failure-output file (truncated to 4KB).
    /// An impact-test dispute takes none: loom recorded each test's output.
    #[arg(long = "failure-output")]
    pub failure_output: Option<PathBuf>,
}

/// What one `loom stage dispute-criteria` invocation files.
pub enum CriteriaDispute {
    /// Entries of a stage's acceptance, wiring, wiring-tests, artifacts or
    /// reachable list: sorted, without duplicates, never empty.
    Entry {
        stage_id: String,
        target: CriterionTarget,
        reason: String,
        evidence_commit: Option<String>,
        failure_output: Option<PathBuf>,
    },
    /// Failing impact-selected tests.
    ImpactTests(DisputeFiling),
}

impl TryFrom<DisputeCriteriaArgs> for CriteriaDispute {
    type Error = anyhow::Error;

    fn try_from(args: DisputeCriteriaArgs) -> Result<Self> {
        let Some(field) = args.field.to_field() else {
            return impact_tests_dispute(args);
        };
        if !args.tests.is_empty() {
            bail!("--test names failing impact-selected tests; use it with --field impact-tests");
        }
        let owner_list = matches!(field, CriterionField::Wiring | CriterionField::Reachable);
        if args.criterion_indices.is_empty() && args.criteria.is_empty() {
            let owned = if owner_list {
                " (or --criterion <stage>:<n>)"
            } else {
                ""
            };
            bail!("--field {} needs --criterion-index{owned}", field.as_str());
        }
        if !args.criteria.is_empty() && !owner_list {
            bail!("--criterion requires --field wiring or --field reachable");
        }
        if args.owner_stage.is_some() && !owner_list {
            bail!(
                "--owner-stage names another stage's wiring or reachable list; use it with \
                 --field wiring or --field reachable"
            );
        }
        let mut owners = group_owners(args.criteria);
        let first = if owners.is_empty() {
            None
        } else {
            Some(owners.remove(0))
        };
        let mut criterion_indices = first
            .as_ref()
            .map(|owner| owner.criterion_indices.clone())
            .unwrap_or(args.criterion_indices);
        criterion_indices.sort_unstable();
        criterion_indices.dedup();
        Ok(CriteriaDispute::Entry {
            stage_id: args.stage_id,
            target: CriterionTarget {
                field,
                criterion_indices,
                owner_stage: first.map(|o| o.stage).or(args.owner_stage),
                more_owners: owners,
            },
            reason: args.reason,
            evidence_commit: args.evidence_commit,
            failure_output: args.failure_output,
        })
    }
}

fn parse_criterion(value: &str) -> std::result::Result<OwnerEntries, String> {
    let (stage, index) = value.rsplit_once(':').ok_or("expected <stage>:<n>")?;
    let stage = clap_id_validator(stage)?;
    let index = index
        .parse::<usize>()
        .map_err(|_| "expected a non-negative criterion index")?;
    Ok(OwnerEntries {
        stage,
        criterion_indices: vec![index],
    })
}

fn group_owners(entries: Vec<OwnerEntries>) -> Vec<OwnerEntries> {
    let mut owners: Vec<OwnerEntries> = Vec::new();
    for entry in entries {
        if let Some(owner) = owners.iter_mut().find(|owner| owner.stage == entry.stage) {
            owner.criterion_indices.extend(entry.criterion_indices);
        } else {
            owners.push(entry);
        }
    }
    for owner in &mut owners {
        owner.criterion_indices.sort_unstable();
        owner.criterion_indices.dedup();
    }
    owners
}

/// The dispute `--field impact-tests` files: failing tests named by `--test`.
fn impact_tests_dispute(args: DisputeCriteriaArgs) -> Result<CriteriaDispute> {
    if !args.criterion_indices.is_empty()
        || args.failure_output.is_some()
        || args.owner_stage.is_some()
        || !args.criteria.is_empty()
    {
        bail!(
            "--field impact-tests names the failing tests with --test; it takes no \
             --criterion-index, --owner-stage, --criterion or --failure-output"
        );
    }
    if args.tests.is_empty() {
        bail!("--field impact-tests needs --test <id> for each failing selection");
    }
    for id in &args.tests {
        check_failure_id(id)?;
    }
    Ok(CriteriaDispute::ImpactTests(DisputeFiling {
        stage_id: args.stage_id,
        target: DisputeTarget::ImpactTests(args.tests),
        reason: args.reason,
        evidence_commit: args.evidence_commit,
    }))
}

#[derive(Args)]
pub struct DisputeFindingsArgs {
    /// Stage ID (alphanumeric, dash, underscore only; max 128 characters)
    #[arg(value_parser = clap_id_validator)]
    pub stage_id: String,

    /// Id of an open finding (`F-<round>-<n>`, or `<stage>/F-<round>-<n>` when
    /// carried), as `loom stage review status` lists it.
    #[arg(long = "finding", required = true, num_args = 1..)]
    pub findings: Vec<String>,

    /// Why the findings are wrong (max 500 chars).
    #[arg(long, value_parser = clap_description_validator)]
    pub reason: String,

    /// Optional commit SHA cited as evidence.
    #[arg(long = "evidence-commit")]
    pub evidence_commit: Option<String>,
}

#[derive(Args)]
pub struct DisputeContractArgs {
    /// Stage ID (alphanumeric, dash, underscore only; max 128 characters)
    #[arg(value_parser = clap_id_validator)]
    pub stage_id: String,

    /// Id of a frozen contract, as `loom stage contracts show` lists it.
    /// Optional when a `--replacement` is given: loom adds every contract a replaced file holds.
    #[arg(long = "contract", required_unless_present = "replacement", num_args = 1..)]
    pub contract: Vec<String>,

    /// Why the contract is wrong (max 500 chars).
    #[arg(long, value_parser = clap_description_validator)]
    pub reason: String,

    /// Optional commit SHA cited as evidence.
    #[arg(long = "evidence-commit")]
    pub evidence_commit: Option<String>,

    /// `<frozen-file>=<path>`: the frozen file, as `loom stage contracts show`
    /// lists it, and a file holding its complete replacement, outside the
    /// stage worktree (max 32 KiB, UTF-8). Repeat for each frozen file
    /// replaced. An accept writes each into the worktree.
    #[arg(long, action = clap::ArgAction::Append, num_args = 1)]
    pub replacement: Vec<String>,
}

#[derive(Args)]
pub struct DisputeIntegrityArgs {
    /// Stage ID (alphanumeric, dash, underscore only; max 128 characters)
    #[arg(value_parser = clap_id_validator)]
    pub stage_id: String,

    /// Id of a current test-integrity event, as `loom stage review integrity`
    /// lists it.
    #[arg(long = "event", required = true, num_args = 1..)]
    pub events: Vec<String>,

    /// Why the change behind the events is sound (max 500 chars).
    #[arg(long, value_parser = clap_description_validator)]
    pub reason: String,

    /// Optional commit SHA cited as evidence.
    #[arg(long = "evidence-commit")]
    pub evidence_commit: Option<String>,
}

impl From<DisputeFindingsArgs> for DisputeFiling {
    fn from(args: DisputeFindingsArgs) -> Self {
        Self {
            stage_id: args.stage_id,
            target: DisputeTarget::Findings(args.findings),
            reason: args.reason,
            evidence_commit: args.evidence_commit,
        }
    }
}

impl From<DisputeContractArgs> for DisputeFiling {
    fn from(args: DisputeContractArgs) -> Self {
        Self {
            stage_id: args.stage_id,
            target: DisputeTarget::Contract {
                contract_ids: args.contract,
                replacements: args.replacement,
            },
            reason: args.reason,
            evidence_commit: args.evidence_commit,
        }
    }
}

impl From<DisputeIntegrityArgs> for DisputeFiling {
    fn from(args: DisputeIntegrityArgs) -> Self {
        Self {
            stage_id: args.stage_id,
            target: DisputeTarget::Integrity(args.events),
            reason: args.reason,
            evidence_commit: args.evidence_commit,
        }
    }
}

#[cfg(test)]
#[path = "types_stage_disputes_tests.rs"]
mod tests;
