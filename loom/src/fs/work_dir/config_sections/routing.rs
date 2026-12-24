use std::path::Path;

use super::models_config::{
    read_models_config, resolve_code_reviewer_from, strict_models_config, ModelsConfig,
};
use crate::claude::CLAUDE_MODELS;
use crate::models::dispute::AdjudicationSlot;
use crate::models::stage::{StageType, ALLOWED_REASONING_EFFORTS};
use crate::user_config::UserConfig;

fn at_least<'a>(value: &'a str, floor: &'a str, order: &[&str]) -> &'a str {
    if order
        .iter()
        .skip_while(|&&item| item != floor)
        .any(|&item| item == value)
    {
        value
    } else {
        floor
    }
}

/// Resolve the configured merge pair and apply the retry floors from attempt two.
pub fn resolve_merge_from(
    project: &ModelsConfig,
    user: &UserConfig,
    attempt: u32,
) -> (String, String) {
    let mut model = project.merge_model().unwrap_or_else(|| user.merge_model());
    let mut effort = project
        .merge_effort()
        .unwrap_or_else(|| user.merge_effort());
    if attempt >= 2 {
        model = at_least(model, "opus", CLAUDE_MODELS);
        effort = at_least(effort, "high", ALLOWED_REASONING_EFFORTS);
    }
    (model.to_owned(), effort.to_owned())
}

pub fn resolve_merge_model_effort(work_dir: &Path, attempt: u32) -> (String, String) {
    use super::resolve_merge_from;

    resolve_merge_from(&read_models_config(work_dir), &UserConfig::load(), attempt)
}

/// Resolve each key from the pair assigned to this dispute slot.
pub fn resolve_adjudication_from(
    project: &ModelsConfig,
    user: &UserConfig,
    slot: AdjudicationSlot,
) -> (String, String) {
    let (model, effort) = match slot {
        AdjudicationSlot::General => (
            project
                .adjudication_model()
                .unwrap_or_else(|| user.adjudication_model()),
            project
                .adjudication_effort()
                .unwrap_or_else(|| user.adjudication_effort()),
        ),
        AdjudicationSlot::AssertionEdit => (
            project
                .adjudication_edit_model()
                .unwrap_or_else(|| user.adjudication_edit_model()),
            project
                .adjudication_edit_effort()
                .unwrap_or_else(|| user.adjudication_edit_effort()),
        ),
    };
    (model.to_owned(), effort.to_owned())
}

pub fn resolve_adjudication_model_effort(
    work_dir: &Path,
    slot: AdjudicationSlot,
) -> (String, String) {
    use super::resolve_adjudication_from;

    resolve_adjudication_from(&read_models_config(work_dir), &UserConfig::load(), slot)
}

/// Use the standard-stage override only for a standard first review round.
pub fn resolve_first_round_reviewer_from(
    project: &ModelsConfig,
    user: &UserConfig,
    stage_type: Option<StageType>,
) -> (String, String) {
    let (mut model, mut effort) = resolve_code_reviewer_from(project, user);
    if stage_type == Some(StageType::Standard) {
        if let Some(standard) = project
            .standard_code_reviewer_model()
            .or_else(|| user.configured_standard_code_reviewer_model())
        {
            model = standard.to_owned();
        }
        if let Some(standard) = project
            .standard_code_reviewer_effort()
            .or_else(|| user.configured_standard_code_reviewer_effort())
        {
            effort = standard.to_owned();
        }
    }
    (model, effort)
}

pub fn resolve_first_round_reviewer_model_effort(
    work_dir: Option<&Path>,
    stage_type: Option<StageType>,
) -> anyhow::Result<(String, String)> {
    use super::resolve_first_round_reviewer_from;

    Ok(resolve_first_round_reviewer_from(
        &strict_models_config(work_dir)?,
        &UserConfig::load_strict()?,
        stage_type,
    ))
}
