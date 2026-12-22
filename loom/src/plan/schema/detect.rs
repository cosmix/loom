//! Stage type detection from plan definitions.

use super::types::{StageDefinition, StageType};

/// Detect the stage type from a definition.
///
/// `StageDefinition::stage_type` is `Option<StageType>`. Consults it first:
/// `Some(_)` is the plan author's final answer and is returned as-is, even
/// when it is `standard` and the id/name would otherwise match a heuristic
/// below. Only `stage_type.is_none()` (the field was omitted) falls back to
/// detecting stage type based on ID or name patterns (case-insensitive):
/// - "knowledge-distill" -> KnowledgeDistill (checked first)
/// - "knowledge" -> Knowledge
/// - "integration-verify" or "integration verify" -> IntegrationVerify
pub fn detect_stage_type(stage_def: &StageDefinition) -> StageType {
    if let Some(explicit) = stage_def.stage_type {
        return explicit;
    }

    detect_stage_type_from_id_name(&stage_def.id, &stage_def.name)
}

/// Detect the stage type from an id and name alone, using the same id/name
/// pattern heuristics as [`detect_stage_type`].
///
/// This is the heuristic half of detection — it does NOT consider an explicit
/// `stage_type` field (callers that have a full definition should use
/// [`detect_stage_type`]). It exists so that paths which only have a stage id
/// and name (e.g. reconstructing a stage from a graph node when its file is
/// missing) can still classify a knowledge / knowledge-distill / integration-verify
/// stage correctly instead of defaulting everything to Standard.
pub fn detect_stage_type_from_id_name(id: &str, name: &str) -> StageType {
    let id_lower = id.to_lowercase();
    let name_lower = name.to_lowercase();

    if id_lower.contains("knowledge-distill")
        || name_lower.contains("knowledge-distill")
        || name_lower.contains("knowledge distill")
    {
        return StageType::KnowledgeDistill;
    }

    if id_lower.contains("knowledge") || name_lower.contains("knowledge") {
        return StageType::Knowledge;
    }

    if id_lower.contains("integration-verify")
        || name_lower.contains("integration-verify")
        || name_lower.contains("integration verify")
    {
        return StageType::IntegrationVerify;
    }

    StageType::Standard
}

/// Whether `own` is the plan's only standard stage, in a plan with no
/// integration-verify stage. `all` holds the type of every stage of the plan.
pub fn is_sole_standard_stage(own: StageType, all: impl IntoIterator<Item = StageType>) -> bool {
    if own != StageType::Standard {
        return false;
    }
    let mut standard = 0_usize;
    for stage_type in all {
        match stage_type {
            StageType::IntegrationVerify => return false,
            StageType::Standard => standard += 1,
            _ => {}
        }
    }
    standard == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_lone_standard_stage_without_integration_verify_is_sole() {
        use StageType::{IntegrationVerify, Knowledge, Standard};

        assert!(is_sole_standard_stage(Standard, [Knowledge, Standard]));
        assert!(!is_sole_standard_stage(Knowledge, [Knowledge, Standard]));
        assert!(!is_sole_standard_stage(Standard, [Standard, Standard]));
        assert!(!is_sole_standard_stage(
            Standard,
            [Standard, IntegrationVerify]
        ));
        assert!(!is_sole_standard_stage(Standard, [Knowledge]));
    }

    #[test]
    fn sole_standard_stage_ignores_bookends_and_rejects_non_standard_own() {
        use StageType::{IntegrationVerify, Knowledge, KnowledgeDistill, Standard};

        let bookended = [Knowledge, Standard, KnowledgeDistill];
        assert!(is_sole_standard_stage(Standard, bookended));
        assert!(!is_sole_standard_stage(KnowledgeDistill, bookended));
        assert!(!is_sole_standard_stage(IntegrationVerify, bookended));
        assert!(!is_sole_standard_stage(Standard, std::iter::empty()));
    }
}
