//! Checks `loom plan verify` runs once the plan schema validates.

use std::path::Path;

use super::report::{VerifyError, VerifyStageLevel, VerifyWarnings};
use crate::models::levels::compute_all_levels;
use crate::orchestrator::OrchestratorConfig;
use crate::plan::schema::{
    check_knowledge_recommendations, check_sandbox_recommendations, detect_stage_type, plan_shape,
    split_lint_findings, v2_lints, validate_structural_preflight_with, LoomMetadata, PlanShape,
    StageDefinition, StageType,
};

/// Sandbox, lint and DAG hard errors go to `hard_errors`, skipped-check notes
/// to `notes`; returns the soft warnings, the execution levels and the plan shape.
pub(super) fn soft_checks(
    metadata: &LoomMetadata,
    repo_root: Option<&Path>,
    hard_errors: &mut Vec<VerifyError>,
    notes: &mut Vec<String>,
) -> (
    VerifyWarnings,
    Vec<Vec<VerifyStageLevel>>,
    Option<PlanShape>,
) {
    let stages = &metadata.loom.stages;
    hard_errors.extend(sandbox_policy_errors(metadata));
    let context = v2_lints::LintContext {
        metadata,
        repo_root,
    };
    let lints = v2_lints::run(&context, notes);
    let (lint_errs, lint_warns) = split_lint_findings(metadata.loom.version, lints);
    hard_errors.extend(lint_errs.into_iter().map(VerifyError::from));
    let mut warnings = VerifyWarnings {
        structural: validate_structural_preflight_with(
            stages,
            repo_root,
            &metadata.loom.regenerated,
        ),
        knowledge: check_knowledge_recommendations(stages, repo_root),
        sandbox: check_sandbox_recommendations(metadata, repo_root),
        baseline: Vec::new(),
        consumers: Vec::new(),
    };
    warnings.structural.extend(lint_warns);
    let mut levels = Vec::new();
    let mut shape = None;
    match dag_levels(stages) {
        Ok(by_level) => {
            levels = by_level;
            shape = Some(shape_of(metadata, repo_root));
        }
        Err(error) => hard_errors.push(error),
    }
    (warnings, levels, shape)
}

/// The plan's shape. The -p default is the orchestrator's own, so the verify output never
/// disagrees with what `loom run` does.
fn shape_of(metadata: &LoomMetadata, repo_root: Option<&Path>) -> PlanShape {
    let default_parallel = repo_root
        .and_then(|root| crate::fs::work_dir::WorkDir::new(root).ok())
        .map(|work| crate::user_config::ceilings::max_parallel_in_force(work.root(), None))
        .unwrap_or_else(|| OrchestratorConfig::default().max_parallel_sessions);
    plan_shape(
        &metadata.loom.stages,
        default_parallel,
        &metadata.loom.regenerated,
    )
}

/// Sandbox policy hard errors: run the SAME merge + validation that
/// `loom init` and stage spawn use (crate::sandbox::merge_config /
/// validate_config / validate_emittable), so a plan `loom init` would refuse
/// is not reported clean here. These are errors, not warnings — init already
/// rejects these plans outright.
fn sandbox_policy_errors(metadata: &LoomMetadata) -> Vec<VerifyError> {
    use crate::plan::schema::stage_host_path_errors;
    let mut errors = Vec::new();
    for stage in &metadata.loom.stages {
        let merged = crate::sandbox::merge_config(
            &metadata.loom.sandbox,
            &stage.sandbox,
            detect_stage_type(stage),
            &crate::fs::docs_root::DocsRoot::default(),
        );
        let mut messages = stage_host_path_errors(stage, &merged.filesystem.allow_write);
        if let Err(e) = crate::sandbox::validate_config(&merged) {
            messages.push(e.to_string());
        }
        if let Err(e) = crate::sandbox::validate_emittable(&merged) {
            messages.push(e.to_string());
        }
        errors.extend(messages.into_iter().map(|message| VerifyError {
            stage_id: Some(stage.id.clone()),
            message,
        }));
    }
    errors
}

/// DAG cycle detection, then the stages grouped by execution level.
fn dag_levels(stages: &[StageDefinition]) -> Result<Vec<Vec<VerifyStageLevel>>, VerifyError> {
    if let Err(e) = crate::plan::graph::ExecutionGraph::build(stages.to_vec()) {
        return Err(VerifyError {
            stage_id: None,
            message: e.to_string(),
        });
    }
    let levels_map = compute_all_levels(stages, |s| s.id.as_str(), |s| &s.dependencies);
    Ok(build_levels_output(stages, &levels_map))
}

fn stage_type_label(st: StageType) -> &'static str {
    match st {
        StageType::Standard => "standard",
        StageType::Knowledge => "knowledge",
        StageType::IntegrationVerify => "integration-verify",
        StageType::KnowledgeDistill => "knowledge-distill",
    }
}

fn build_levels_output(
    stages: &[StageDefinition],
    levels_map: &std::collections::HashMap<String, usize>,
) -> Vec<Vec<VerifyStageLevel>> {
    let max_level = levels_map.values().copied().max().unwrap_or(0);
    let mut result = Vec::new();
    for level_num in 0..=max_level {
        let mut level_stages: Vec<&StageDefinition> = stages
            .iter()
            .filter(|s| levels_map.get(&s.id).copied().unwrap_or(0) == level_num)
            .collect();
        level_stages.sort_by(|a, b| a.id.cmp(&b.id));
        let json_stages = level_stages
            .iter()
            .map(|s| VerifyStageLevel {
                id: s.id.clone(),
                name: s.name.clone(),
                stage_type: stage_type_label(detect_stage_type(s)).to_string(),
                dependencies: s.dependencies.clone(),
            })
            .collect();
        result.push(json_stages);
    }
    result
}
