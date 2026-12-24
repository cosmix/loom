//! The verdict on a dispute that names several owner stages. Its `plan_patch`
//! is `{"field", "stages": [{"stage", "patches"}], "reason"}`; each entry of
//! `stages` is read as the ordinary single-stage `plan_patch` of that owner and
//! passes the same normalising and unfiled-patch checks. A verdict may amend a
//! subset of the owners.

use serde_json::{json, Value};

use crate::models::dispute::{CriterionField, DisputeVerdict, OwnerEntries, PlanPatch};

use super::verdict::{
    classify_and_validate, grounding, needs_more_evidence, verdict_tag, ValidationOutcome,
};
use super::verdict_indices::{disputed_list_patches, unfiled_patch, unfiled_question};

/// The keys of a single-stage `plan_patch`, which `stages` replaces.
const SINGLE_STAGE_KEYS: [&str; 3] = ["patches", "patch", "op"];

/// `plan_patch` as one single-stage `{"field", "patches", "reason"}` per entry
/// of its `stages` list, in the order listed. `Err` names what would otherwise
/// be dropped or applied twice.
pub(crate) fn split(plan_patch: &Value) -> Result<Vec<(String, Value)>, String> {
    if let Some(key) = SINGLE_STAGE_KEYS
        .iter()
        .find(|key| plan_patch.get(**key).is_some())
    {
        return Err(format!(
            "plan_patch of a dispute over several stages carries '{key}' beside 'stages'; put \
             every patch in the `patches` of its stage's entry"
        ));
    }
    let stages = plan_patch
        .get("stages")
        .and_then(Value::as_array)
        .filter(|stages| !stages.is_empty())
        .ok_or(
            "plan_patch of a dispute over several stages needs a non-empty 'stages' list of \
             {\"stage\", \"patches\"} objects",
        )?;
    let mut parts: Vec<(String, Value)> = Vec::with_capacity(stages.len());
    for entry in stages {
        let (stage, part) = single_stage(plan_patch, entry)?;
        if parts.iter().any(|(listed, _)| *listed == stage) {
            return Err(format!("plan_patch 'stages' lists stage '{stage}' twice"));
        }
        parts.push((stage, part));
    }
    Ok(parts)
}

/// The owner one `stages` entry names, with its single-stage `plan_patch`.
fn single_stage(plan_patch: &Value, entry: &Value) -> Result<(String, Value), String> {
    let stage = entry
        .get("stage")
        .and_then(Value::as_str)
        .ok_or("every entry of plan_patch 'stages' needs a 'stage' string")?;
    let unread = entry.as_object().and_then(|entry| {
        entry
            .keys()
            .find(|key| !matches!(key.as_str(), "stage" | "patches"))
    });
    if let Some(key) = unread {
        return Err(format!(
            "the 'stages' entry of stage '{stage}' carries '{key}'; an entry holds only 'stage' \
             and 'patches'"
        ));
    }
    let patches = entry
        .get("patches")
        .and_then(Value::as_array)
        .ok_or_else(|| format!("stage '{stage}' needs a 'patches' array"))?;
    if patches.iter().any(|patch| patch.get("stage").is_some()) {
        return Err(format!(
            "a patch of stage '{stage}' carries a 'stage' key; only the entry of 'stages' names \
             the stage"
        ));
    }
    let mut part = json!({ "field": plan_patch.get("field"), "patches": patches });
    if let Some(reason) = plan_patch.get("reason") {
        part["reason"] = reason.clone();
    }
    Ok((stage.to_string(), part))
}

/// [`ValidationOutcome`] of the verdict `json` on a dispute over the `disputed`
/// lists of `owners`. `Err` refuses a stage the dispute did not name, a
/// malformed `stages` list, or a patch of an entry nobody filed.
pub(super) fn check(
    json: Value,
    disputed: CriterionField,
    owners: &[OwnerEntries],
) -> Result<ValidationOutcome, String> {
    let plan_patch = json.get("plan_patch").filter(|patch| !patch.is_null());
    let (Some("accept"), Some(plan_patch)) = (verdict_tag(&json).as_deref(), plan_patch) else {
        return Ok(classify_and_validate(json, disputed));
    };
    let (reasoning, citations) = match grounding(&json, "Accept") {
        Ok(grounded) => grounded,
        Err(coerced) => return Ok(coerced),
    };
    let mut stages = Vec::new();
    let mut combined = json!({});
    for (stage, part) in split(plan_patch)? {
        let owner = named(owners, &stage)?;
        let mut one = json.clone();
        one["plan_patch"] = part;
        let outcome = classify_and_validate(one, disputed);
        refuse_unfiled(&outcome, disputed, owner)?;
        let ValidationOutcome::Verdict(DisputeVerdict::Accept { plan_patch, .. }) = outcome else {
            return Ok(for_stage(outcome, &stage));
        };
        let mut canonical = plan_patch.inner;
        stages.push(json!({ "stage": stage, "patches": canonical["patches"].take() }));
        combined = canonical;
    }
    if let Some(map) = combined.as_object_mut() {
        map.remove("patches");
        map.insert("stages".to_string(), Value::Array(stages));
    }
    Ok(ValidationOutcome::Verdict(DisputeVerdict::Accept {
        plan_patch: PlanPatch { inner: combined },
        citations,
        reasoning,
    }))
}

/// The dispute's entry for `stage`.
fn named<'a>(owners: &'a [OwnerEntries], stage: &str) -> Result<&'a OwnerEntries, String> {
    owners
        .iter()
        .find(|owner| owner.stage == stage)
        .ok_or_else(|| {
            let names: Vec<&str> = owners.iter().map(|owner| owner.stage.as_str()).collect();
            format!(
                "plan_patch 'stages' names '{stage}', which this dispute does not; it names: {}",
                names.join(", ")
            )
        })
}

/// The unfiled-patch check of one owner's patches against the indices filed for
/// that owner.
fn refuse_unfiled(
    outcome: &ValidationOutcome,
    disputed: CriterionField,
    owner: &OwnerEntries,
) -> Result<(), String> {
    let filed = &owner.criterion_indices;
    match disputed_list_patches(outcome, disputed)
        .and_then(|patches| unfiled_patch(&patches, filed))
    {
        Some(index) => Err(format!(
            "Stage '{}': {}",
            owner.stage,
            unfiled_question(index, filed)
        )),
        None => Ok(()),
    }
}

/// `outcome`'s questions, each naming the `stages` entry they are about.
fn for_stage(outcome: ValidationOutcome, stage: &str) -> ValidationOutcome {
    let ValidationOutcome::Verdict(DisputeVerdict::NeedsMoreEvidence { questions }) = outcome
    else {
        return outcome;
    };
    needs_more_evidence(format!(
        "In the plan_patch.stages entry of '{stage}' (keep the 'stages' list): {}",
        questions.join(" ")
    ))
}
