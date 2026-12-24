//! Prepare and validate every owner before a criterion dispute is written.

use crate::models::dispute::{CriterionField, CriterionTarget, OwnerEntries};
use crate::models::stage::{Stage, StageStatus, StageType};
use std::collections::HashSet;
use std::path::Path;

/// Load all owners before taking the stage store lock, which is not reentrant.
pub(super) fn prepare(
    work_dir: &Path,
    stage_id: &str,
    mut target: CriterionTarget,
) -> (CriterionTarget, Vec<Result<usize, String>>) {
    target.criterion_indices.sort_unstable();
    target.criterion_indices.dedup();
    for owner in &mut target.more_owners {
        owner.criterion_indices.sort_unstable();
        owner.criterion_indices.dedup();
    }
    let lengths = target
        .owners()
        .iter()
        .map(|owner| owner_list_len(work_dir, stage_id, target.field, &owner.stage))
        .collect();
    (target, lengths)
}

pub(super) fn owner_refusal(
    stage: &Stage,
    target: &CriterionTarget,
    lengths: &[Result<usize, String>],
) -> Option<String> {
    let field = target.field;
    if target.criterion_indices.is_empty() {
        let owner = target
            .owner_stage
            .as_ref()
            .filter(|_| !target.more_owners.is_empty())
            .map_or_else(|| "stage".to_string(), |id| format!("stage '{id}'"));
        return index_refusal(field, &target.criterion_indices, 0, &owner);
    }
    if target.owner_stage.is_none() {
        if !target.more_owners.is_empty() {
            return Some("--owner-stage is required when naming additional owners".into());
        }
        return index_refusal(
            field,
            &target.criterion_indices,
            field.entries_in(stage),
            "stage",
        );
    }
    if stage.stage_type != StageType::IntegrationVerify {
        return Some(format!(
            "stage '{}' is not an integration-verify stage; only one re-verifies another \
             stage's wiring and reachable entries, so only one disputes them with \
             --owner-stage",
            stage.id
        ));
    }
    each_owner_refusal(field, &target.owners(), lengths)
}

/// The refusal of the first owner that is named twice, cannot be disputed or
/// has an index out of range.
fn each_owner_refusal(
    field: CriterionField,
    owners: &[OwnerEntries],
    lengths: &[Result<usize, String>],
) -> Option<String> {
    let mut seen = HashSet::new();
    for (owner, length) in owners.iter().zip(lengths) {
        if !seen.insert(&owner.stage) {
            return Some(format!(
                "stage '{}' is named more than once as an owner",
                owner.stage
            ));
        }
        let len = match length {
            Ok(len) => *len,
            Err(message) => return Some(message.clone()),
        };
        let name = format!("stage '{}'", owner.stage);
        if let Some(message) = index_refusal(field, &owner.criterion_indices, len, &name) {
            return Some(message);
        }
    }
    None
}

fn index_refusal(
    field: CriterionField,
    indices: &[usize],
    len: usize,
    owner: &str,
) -> Option<String> {
    if indices.is_empty() {
        let message = format!("--field {} needs --criterion-index", field.as_str());
        return Some(if owner == "stage" {
            message
        } else {
            format!("{message} for {owner}")
        });
    }
    indices.iter().find(|&&index| index >= len).map(|index| {
        format!(
            "criterion index {index} out of range for --field {} ({owner} has {len} entries)",
            field.as_str()
        )
    })
}

/// The length of `owner`'s `field` list, which the filing stage may dispute
/// only as the integration-verify stage whose aggregated re-verification runs
/// it (checked by admission): `owner` is another stage of the plan, already
/// `Completed` and merged, and the field is `wiring` or `reachable`. `Err` is
/// the refusal message.
fn owner_list_len(
    work_dir: &Path,
    filing_stage: &str,
    field: CriterionField,
    owner: &str,
) -> Result<usize, String> {
    if !matches!(field, CriterionField::Wiring | CriterionField::Reachable) {
        return Err(
            "--owner-stage names another stage's list; use it with --field wiring \
             or --field reachable"
                .into(),
        );
    }
    if let Err(invalid) = crate::validation::validate_id(owner) {
        return Err(format!("invalid --owner-stage: {invalid}"));
    }
    if owner == filing_stage {
        return Err("--owner-stage names the filing stage; dispute its own list without it".into());
    }
    let owner_stage = crate::fs::stage_store::load_stage(owner, work_dir)
        .map_err(|error| format!("--owner-stage '{owner}': {error:#}"))?;
    if owner_stage.status != StageStatus::Completed {
        return Err(format!(
            "stage '{owner}' is {}, not completed; aggregated re-verification runs only \
             completed stages' wiring and reachable entries",
            owner_stage.status
        ));
    }
    // An accepted verdict amends the owner's list, and amending a stage that
    // has not landed clears its `completed_commit`, which the merge needs. An
    // unmerged owner's code is not in the merged tree either, so its gap is
    // the merge's to close, never a wrong check.
    if !(owner_stage.merged || owner_stage.merge_assumed) {
        return Err(format!(
            "stage '{owner}' is completed but not merged; its entries are disputed only once \
             its work is in the merged tree"
        ));
    }
    Ok(field.entries_in(&owner_stage))
}
