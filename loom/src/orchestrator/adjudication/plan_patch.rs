//! Normalising an adjudicator's `plan_patch` into [`AmendmentRequest`]s.
//!
//! A criterion or contract-rulings verdict's canonical `plan_patch` is
//! `{"field": ..., "patches": [{"op", "index", "value"}, ...], "reason": ...}`,
//! with the `leaves_out` list of a narrowing beside it ([`with_leaves_out`]):
//! one dispute names every failing criterion or contract, so one verdict may
//! amend several entries of one list. [`normalize`] also reads the single
//! nested `{"field", "patch": {...}}` shape and the FLAT `{"field", "op",
//! "index", "value"}` shape three adjudicator sessions emitted when the prompt
//! named the shape only as "AmendmentRequest JSON", a Rust type the model
//! cannot see; `verdict.rs` and `verdict_contract.rs` accept all three at
//! record time and record `patches`. Which field a criterion dispute may
//! amend is [`admits`], and [`accept_question`] holds what else sends one back.

use anyhow::Result;
use serde_json::{Map, Value};

use crate::context::rank_source::is_test_path;
use crate::language::registry;
use crate::models::dispute::{Citation, CriterionField, PlanPatch};
use crate::plan::amendment::{AmendmentField, AmendmentPatch, AmendmentRequest};
use crate::testrun::languages;

/// The amendments a recorded criterion verdict's `plan_patch` makes, in the
/// order they apply. Every index names the list as it stood when the dispute
/// was filed, so the patches apply by DESCENDING index: a delete or insert
/// never shifts an entry a later patch names. Patch `k` of the recorded list
/// carries `dispute_id` `"<dispute>.<k>"`, which keeps `apply_amendment`
/// idempotent per patch when an interrupted apply runs again; `dispute` is
/// the verdict's audit key (see `apply_accept::audit_key`).
pub(super) fn build_amendment_requests(
    stage_id: &str,
    plan_patch: &PlanPatch,
    dispute: &str,
) -> Result<Vec<AmendmentRequest>> {
    let (field, patches, reason) =
        normalize(&plan_patch.inner).map_err(|msg| anyhow::anyhow!(msg))?;
    let mut requests: Vec<AmendmentRequest> = patches
        .into_iter()
        .enumerate()
        .map(|(k, patch)| AmendmentRequest {
            stage_id: stage_id.to_string(),
            field,
            patch,
            reason: reason.clone(),
            dispute_id: Some(format!("{dispute}.{k}")),
        })
        .collect();
    requests.sort_by_key(|request| std::cmp::Reverse(request.patch.index()));
    Ok(requests)
}

/// Whether an accept on a dispute over `disputed`'s list may amend `field`:
/// an acceptance dispute may amend `acceptance` or `wiring`; a wiring,
/// wiring-tests or artifacts dispute only its own list.
pub(super) fn admits(disputed: CriterionField, field: AmendmentField) -> bool {
    field == disputed.amendment_field()
        || (disputed == CriterionField::Acceptance && field == AmendmentField::Wiring)
}

/// The `plan_patch.field` values an accept on a dispute over `disputed`'s
/// list may carry, as a re-prompt spells them.
pub(super) fn admitted_fields(disputed: CriterionField) -> &'static str {
    match disputed {
        CriterionField::Acceptance => "\"acceptance\"|\"wiring\"",
        CriterionField::Wiring => "\"wiring\"",
        CriterionField::WiringTests => "\"wiring-tests\"",
        CriterionField::Artifacts => "\"artifacts\"",
        CriterionField::Reachable => "\"reachable\"",
    }
}

/// The question that sends a criterion accept back, if any: its `plan_patch`
/// amends a list the dispute does not contest, patches one index twice, or
/// deletes a reachable entry without citing a test.
pub(super) fn accept_question(
    disputed: CriterionField,
    field: AmendmentField,
    patches: &[AmendmentPatch],
    citations: &[Citation],
    plan_patch_raw: &Value,
) -> Option<String> {
    if !admits(disputed, field) {
        return Some(wrong_list(disputed, plan_patch_raw));
    }
    if let Some(index) = duplicate_index(patches) {
        return Some(format!(
            "Accept verdict 'plan_patch' patches index {index} twice. Every index names the list \
             as filed; re-emit one patch per index."
        ));
    }
    reachable_delete_question(field, patches, citations)
}

/// The question for an accept that deletes a reachable entry while no citation
/// names a test file: only a test that executes the path shows the entry is
/// covered without it.
fn reachable_delete_question(
    field: AmendmentField,
    patches: &[AmendmentPatch],
    citations: &[Citation],
) -> Option<String> {
    if field != AmendmentField::Reachable {
        return None;
    }
    let index = patches.iter().find_map(|patch| match patch {
        AmendmentPatch::Delete { index } => Some(*index),
        _ => None,
    })?;
    if citations
        .iter()
        .any(|citation| names_a_test(&citation.file))
    {
        return None;
    }
    Some(format!(
        "Accept verdict deletes reachable entry {index}, but no citation names a test file. \
         Delete a reachable entry only when a cited test executes the path from its `from` to \
         its `symbol`; cite that test, or replace the entry with a `from` that \
         `loom map --impact <symbol>` lists."
    ))
}

/// True for a source file that follows a test-file convention in its language:
/// a test profile's globs, a JUnit `*Test.java` outside `src/test`, or any
/// source file [`is_test_path`] places among the tests. The last alone would
/// also accept the fixtures and resources kept beside tests.
fn names_a_test(path: &str) -> bool {
    let is_source = std::path::Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| registry::by_extension(extension).is_some());
    languages::for_path(path).is_some()
        || path.ends_with("Test.java")
        || (is_source && is_test_path(path))
}

/// The question for an accept whose `plan_patch` amends a list the dispute
/// does not contest: it names the disputed list and the field to use.
fn wrong_list(disputed: CriterionField, plan_patch_raw: &Value) -> String {
    let amended = plan_patch_raw
        .get("field")
        .and_then(Value::as_str)
        .unwrap_or_default();
    format!(
        "Accept verdict 'plan_patch' amends '{amended}', but this dispute contests the \
         stage's {} list. Re-emit plan_patch with \"field\": {}.",
        disputed.as_str(),
        admitted_fields(disputed)
    )
}

/// Decode `inner` into `(field, patches, reason)`, accepting a `patches`
/// array, a nested `patch` object or the flat shape. The wiring-tests field
/// is read in its kebab or snake spelling.
///
/// Returns a human-readable error STRING rather than `anyhow::Error`:
/// `verdict.rs` needs the message verbatim inside a re-prompt question, and
/// `apply.rs` wraps it with `anyhow::anyhow!` for its own error path.
pub(crate) fn normalize(
    inner: &Value,
) -> Result<(AmendmentField, Vec<AmendmentPatch>, Option<String>), String> {
    let field = match inner.get("field").and_then(|v| v.as_str()) {
        Some("acceptance") => AmendmentField::Acceptance,
        Some("wiring") => AmendmentField::Wiring,
        Some("wiring-tests" | "wiring_tests") => AmendmentField::WiringTests,
        Some("contracts") => AmendmentField::Contracts,
        Some("artifacts") => AmendmentField::Artifacts,
        Some("reachable") => AmendmentField::Reachable,
        Some(other) => {
            return Err(format!(
                "plan_patch field '{other}' must be \
                 acceptance|wiring|wiring-tests|contracts|artifacts|reachable"
            ))
        }
        None => return Err("plan_patch missing 'field' string".to_string()),
    };
    let inner = &match field {
        AmendmentField::Reachable => with_text_values(inner.clone()),
        _ => inner.clone(),
    };
    let Some(raw) = inner.get("patches") else {
        let (patch, reason) = decode_patch(inner)?;
        return Ok((field, vec![patch], reason));
    };
    let items = raw
        .as_array()
        .ok_or("plan_patch 'patches' must be an array of {op, index, value} objects")?;
    if items.is_empty() {
        return Err("plan_patch 'patches' is empty; name at least one {op, index, value}".into());
    }
    let patches = items
        .iter()
        .enumerate()
        .map(|(k, item)| {
            serde_json::from_value(item.clone()).map_err(|e| format!("patches[{k}] malformed: {e}"))
        })
        .collect::<Result<Vec<AmendmentPatch>, String>>()?;
    Ok((field, patches, reason_of(inner)))
}

/// `inner` with every mapping `value`, in any of its three shapes, replaced by
/// its JSON text. A reachable entry is a mapping, which a judge may write as one
/// although [`AmendmentPatch`] carries YAML text; JSON text reads as YAML.
fn with_text_values(mut inner: Value) -> Value {
    fn as_text(patch: &mut Value) {
        if let Some(value) = patch.get_mut("value").filter(|value| value.is_object()) {
            *value = Value::String(value.to_string());
        }
    }
    as_text(&mut inner);
    if let Some(patch) = inner.get_mut("patch") {
        as_text(patch);
    }
    if let Some(patches) = inner.get_mut("patches").and_then(Value::as_array_mut) {
        patches.iter_mut().for_each(as_text);
    }
    inner
}

/// The first index two of `patches` both name, if any.
pub(super) fn duplicate_index(patches: &[AmendmentPatch]) -> Option<usize> {
    let mut seen = std::collections::HashSet::new();
    patches
        .iter()
        .map(AmendmentPatch::index)
        .find(|index| !seen.insert(*index))
}

/// Decode the single patch and reason of `inner`, in the nested or flat
/// shape, leaving its `field` to the caller (a freeze-refusal patch entry
/// names its own).
pub(super) fn decode_patch(inner: &Value) -> Result<(AmendmentPatch, Option<String>), String> {
    let patch: AmendmentPatch = if let Some(patch_obj) = inner.get("patch") {
        serde_json::from_value(patch_obj.clone())
            .map_err(|e| format!("nested 'patch' object malformed: {e}"))?
    } else if inner.get("op").and_then(|v| v.as_str()).is_some() {
        // Collect the sibling op/index/value keys into a fresh object and
        // decode THAT through the same AmendmentPatch deserializer, rather
        // than matching op names by hand — this keeps op-name handling and
        // error messages identical between the two shapes.
        let mut map = Map::new();
        for key in ["op", "index", "value"] {
            if let Some(value) = inner.get(key) {
                map.insert(key.to_string(), value.clone());
            }
        }
        serde_json::from_value(Value::Object(map))
            .map_err(|e| format!("flat 'op'/'index'/'value' shape malformed: {e}"))?
    } else {
        return Err(
            "plan_patch has neither a 'patches' array, a nested 'patch' object nor a top-level \
             'op'; expected {\"field\": \"acceptance\", \"patches\": [{\"op\": \"replace\", \
             \"index\": 0, \"value\": \"<YAML>\"}]}"
                .to_string(),
        );
    };
    Ok((patch, reason_of(inner)))
}

fn reason_of(inner: &Value) -> Option<String> {
    inner
        .get("reason")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

/// The canonical criterion `plan_patch`: `{"field", "patches": [...],
/// "reason"}`, whichever shape the adjudicator emitted.
pub(super) fn canonical_patches_inner(
    field: AmendmentField,
    patches: &[AmendmentPatch],
    reason: Option<&str>,
) -> Value {
    let patches = serde_json::to_value(patches).expect("AmendmentPatch always serializes");
    canonical(field, "patches", patches, reason)
}

/// `canonical` with the `leaves_out` list of `raw`, the plan_patch the judge
/// emitted, when it has one: the tests a narrowing leaves out are recorded
/// beside the patches, and read again when the verdict applies.
pub(super) fn with_leaves_out(mut canonical: Value, raw: &Value) -> Value {
    if let (Some(map), Some(leaves_out)) = (canonical.as_object_mut(), raw.get("leaves_out")) {
        map.insert("leaves_out".to_string(), leaves_out.clone());
    }
    canonical
}

fn canonical(field: AmendmentField, key: &str, patch: Value, reason: Option<&str>) -> Value {
    let mut map = Map::new();
    map.insert(
        "field".to_string(),
        serde_json::to_value(field).expect("AmendmentField always serializes"),
    );
    map.insert(key.to_string(), patch);
    if let Some(reason) = reason {
        map.insert("reason".to_string(), Value::String(reason.to_string()));
    }
    Value::Object(map)
}

#[cfg(test)]
#[path = "plan_patch_tests.rs"]
mod tests;
