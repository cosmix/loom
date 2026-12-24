//! Rendering of the amendments an accepted verdict applied and the lists as
//! the owning stages hold them now, for both single-stage patches and
//! multi-stage `{"field": ..., "stages": [{"stage": ..., "patches": [...]}]}`
//! patches.

use std::path::Path;

use serde_json::Value;

use super::report::{indented, wire, Ruled};
use crate::fs::stage_store::load_stage;
use crate::models::dispute::{strip_control, ContractRulingKind, DisputeVerdict, PlanPatch};
use crate::models::stage::Stage;
use crate::orchestrator::adjudication::{normalize_plan_patch, split_owner_patches};
use crate::plan::amendment::{AmendmentField, AmendmentPatch};

/// A decoded `plan_patch`: either one stage's patches or several owner
/// stages' patches under `"stages"`.
enum DecodedPatch {
    Single(AmendmentField, Vec<AmendmentPatch>),
    Multi(AmendmentField, Vec<(String, Vec<AmendmentPatch>)>),
}

/// The patch a verdict applies; `None` when it amends nothing.
fn applied_patch(verdict: &DisputeVerdict) -> Option<&PlanPatch> {
    let patch = match verdict {
        DisputeVerdict::Accept { plan_patch, .. } => plan_patch,
        DisputeVerdict::ContractRulings {
            rulings,
            plan_patch,
        } if rulings
            .iter()
            .any(|ruling| ruling.ruling == ContractRulingKind::Accept) =>
        {
            plan_patch
        }
        _ => return None,
    };
    // An accepted impact-tests dispute records an empty object.
    let empty = patch.inner.as_object().is_some_and(|map| map.is_empty());
    (!empty && !patch.inner.is_null()).then_some(patch)
}

fn decode_plan_patch(inner: &Value) -> Result<DecodedPatch, String> {
    if inner.get("stages").is_none() {
        let (field, patches, _) = normalize_plan_patch(inner)?;
        return Ok(DecodedPatch::Single(field, patches));
    };
    let mut field = None;
    let mut stages = Vec::new();
    for (stage, single) in split_owner_patches(inner)? {
        let (entry_field, patches, _) =
            normalize_plan_patch(&single).map_err(|err| format!("stage '{stage}': {err}"))?;
        field = Some(entry_field);
        stages.push((stage, patches));
    }
    let field = field.ok_or("plan_patch 'stages' is empty; name at least one stage")?;
    Ok(DecodedPatch::Multi(field, stages))
}

pub(super) fn amended_lines(verdict: &DisputeVerdict) -> String {
    let Some(patch) = applied_patch(verdict) else {
        return String::new();
    };
    let decoded = match decode_plan_patch(&patch.inner) {
        Ok(decoded) => decoded,
        Err(error) => return format!("  amended: unreadable patch ({})\n", indented(&error)),
    };
    match decoded {
        DecodedPatch::Single(field, patches) => {
            let field = wire(&field);
            patches
                .iter()
                .map(|patch| patch_line("  ", &field, patch))
                .collect()
        }
        DecodedPatch::Multi(field, stages) => {
            let field = wire(&field);
            stages
                .iter()
                .map(|(owner, patches)| {
                    let mut block = format!("  stage {}:\n", strip_control(owner, &[]));
                    for patch in patches {
                        block.push_str(&patch_line("    ", &field, patch));
                    }
                    block
                })
                .collect()
        }
    }
}

fn patch_line(indent: &str, field: &str, patch: &AmendmentPatch) -> String {
    let (op, value) = match patch {
        AmendmentPatch::Replace { value, .. } => ("replace", value.as_str()),
        AmendmentPatch::Insert { value, .. } => ("insert", value.as_str()),
        AmendmentPatch::Delete { .. } => ("delete", ""),
    };
    let continuation = format!("\n{indent}  ");
    let body = strip_control(value.trim_end(), &['\n', '\t']).replace('\n', &continuation);
    let line = format!("{indent}amended {field}[{}] {op}: {body}", patch.index());
    format!("{}\n", line.trim_end())
}

/// Each amended list as the stage that owns it holds it now.
pub(super) fn current_lists(work_dir: &Path, stage: &Stage, ruled: &[Ruled]) -> String {
    let mut amended: Vec<(String, AmendmentField)> = Vec::new();
    for entry in ruled {
        let Some(patch) = applied_patch(&entry.record.verdict) else {
            continue;
        };
        let Ok(decoded) = decode_plan_patch(&patch.inner) else {
            continue;
        };
        match decoded {
            DecodedPatch::Single(field, _) => {
                let owner = entry
                    .request
                    .as_ref()
                    .map_or(stage.id.as_str(), |request| {
                        request.kind.amended_stage(&stage.id)
                    })
                    .to_string();
                push_unique(&mut amended, owner, field);
            }
            DecodedPatch::Multi(field, stages) => {
                for (owner, _) in stages {
                    push_unique(&mut amended, owner, field);
                }
            }
        }
    }
    amended
        .into_iter()
        .map(|(owner, field)| current_list(work_dir, stage, &owner, field))
        .collect()
}

fn push_unique(amended: &mut Vec<(String, AmendmentField)>, owner: String, field: AmendmentField) {
    if !amended
        .iter()
        .any(|(existing, f)| existing == &owner && *f == field)
    {
        amended.push((owner, field));
    }
}

fn current_list(work_dir: &Path, stage: &Stage, owner: &str, field: AmendmentField) -> String {
    let name = wire(&field);
    if owner == stage.id {
        return format!("{name} now:\n{}", entries(stage, field));
    }
    let heading = format!("{name} of stage {} now:\n", strip_control(owner, &[]));
    match load_stage(owner, work_dir) {
        Ok(owner) => heading + &entries(&owner, field),
        Err(error) => format!("{heading}  (could not be read: {error:#})\n"),
    }
}

fn entries(stage: &Stage, field: AmendmentField) -> String {
    let list = match field {
        AmendmentField::Acceptance => serde_json::to_value(&stage.acceptance),
        AmendmentField::Wiring => serde_json::to_value(&stage.wiring),
        AmendmentField::WiringTests => serde_json::to_value(&stage.wiring_tests),
        AmendmentField::Contracts => serde_json::to_value(&stage.contracts),
        AmendmentField::Harness => serde_json::to_value(&stage.harness),
        AmendmentField::Artifacts => serde_json::to_value(&stage.artifacts),
        AmendmentField::Reachable => serde_json::to_value(&stage.reachable),
    };
    let Ok(Value::Array(items)) = list else {
        return "  (could not be rendered)\n".to_string();
    };
    items
        .iter()
        .enumerate()
        .map(|(index, item)| {
            let text = match item {
                Value::String(text) => indented(text),
                other => indented(&other.to_string()),
            };
            format!("  [{index}] {text}\n")
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::stage_store::save_stage;
    use crate::models::dispute::DisputeVerdictRecord;
    use crate::models::stage::WiringCheck;
    use serde_json::json;

    fn accept(inner: Value) -> DisputeVerdict {
        DisputeVerdict::Accept {
            reasoning: "shared cause".to_string(),
            citations: Vec::new(),
            plan_patch: PlanPatch { inner },
        }
    }

    fn wiring(pattern: &str) -> WiringCheck {
        WiringCheck {
            source: "src/lib.rs".to_string(),
            pattern: pattern.to_string(),
            description: format!("{pattern} is wired"),
            literal: false,
        }
    }

    fn stage_with_wiring(id: &str, patterns: &[&str]) -> Stage {
        Stage {
            id: id.to_string(),
            name: id.to_string(),
            wiring: patterns.iter().map(|pattern| wiring(pattern)).collect(),
            ..Stage::default()
        }
    }

    #[test]
    fn two_stage_patch_prints_one_block_per_stage_and_both_current_lists() {
        let tmp = tempfile::tempdir().unwrap();
        save_stage(&stage_with_wiring("a", &["new_a"]), tmp.path()).unwrap();
        save_stage(&stage_with_wiring("b", &["kept_b"]), tmp.path()).unwrap();
        let iv = stage_with_wiring("iv", &[]);

        let verdict = accept(json!({
            "field": "wiring",
            "stages": [
                {
                    "stage": "a",
                    "patches": [{"op": "replace", "index": 0, "value": "source: src/lib.rs\npattern: new_a"}]
                },
                {
                    "stage": "b",
                    "patches": [{"op": "delete", "index": 1}]
                }
            ]
        }));
        let lines = amended_lines(&verdict);
        assert_eq!(
            lines,
            "  stage a:\n    amended wiring[0] replace: source: src/lib.rs\n      pattern: new_a\n\
             \x20 stage b:\n    amended wiring[1] delete:\n"
        );

        let ruled = vec![Ruled {
            id: 1,
            request: None,
            record: DisputeVerdictRecord {
                id: 1,
                stage_id: "iv".to_string(),
                verdict,
                adjudicator_attempt_count: 1,
                created_at: chrono::Utc::now(),
                model: "test".to_string(),
                session_id: None,
            },
        }];
        let lists = current_lists(tmp.path(), &iv, &ruled);
        assert!(lists.contains("wiring of stage a now:\n  [0] "), "{lists}");
        assert!(lists.contains("new_a"), "{lists}");
        assert!(lists.contains("wiring of stage b now:\n  [0] "), "{lists}");
        assert!(lists.contains("kept_b"), "{lists}");
    }

    #[test]
    fn single_stage_patch_prints_as_before() {
        let verdict = accept(json!({
            "field": "wiring",
            "patches": [{"op": "replace", "index": 0, "value": "only"}]
        }));
        assert_eq!(
            amended_lines(&verdict),
            "  amended wiring[0] replace: only\n"
        );
    }

    #[test]
    fn empty_stages_patch_is_reported_as_unreadable() {
        let verdict = accept(json!({
            "field": "wiring",
            "stages": []
        }));
        assert!(
            amended_lines(&verdict).contains("unreadable patch"),
            "{}",
            amended_lines(&verdict)
        );
    }

    #[test]
    fn control_chars_in_stage_id_are_stripped() {
        let verdict = accept(json!({
            "field": "wiring",
            "stages": [
                {
                    "stage": "a\nb",
                    "patches": [{"op": "delete", "index": 0}]
                }
            ]
        }));
        let lines = amended_lines(&verdict);
        assert!(lines.starts_with("  stage ab:\n"), "{lines:?}");
    }
}
