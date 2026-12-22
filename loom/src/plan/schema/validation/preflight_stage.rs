//! Structural preflight warnings that concern a single stage.

use super::super::detect::detect_stage_type;
use super::super::types::{StageDefinition, StageType};
use super::super::validation_suite::warn_full_suite_outside_integration_verify;
use super::criterion_hazards::{self, criterion_needs_ungrantable_resource};
use super::wiring_warnings::check_wiring_pattern_quality;
use crate::fs::docs_root::DocsRoot;

pub(super) fn push_stage_warnings(
    stage: &StageDefinition,
    root: &DocsRoot,
    warnings: &mut Vec<String>,
) {
    let resolved_type = detect_stage_type(stage);
    warn_workdir_prefix_in_acceptance(stage, warnings);
    warn_ungrantable_acceptance(stage, root, warnings);
    warn_weak_wiring(stage, warnings);
    warn_unpaired_checks(stage, warnings);
    warn_missing_bookends(stage, resolved_type, warnings);
    warn_ultracode_on_knowledge_stage(stage, resolved_type, warnings);
    warn_lane_misuse(stage, resolved_type, warnings);
}

pub(super) fn push_stage_warnings_in_plan(
    stage: &StageDefinition,
    stages: &[StageDefinition],
    root: &DocsRoot,
    warnings: &mut Vec<String>,
) {
    // Stage single-stage reads the plan's stages here.
    let _ = stages;
    push_stage_warnings(stage, root, warnings);
}

fn warn_workdir_prefix_in_acceptance(stage: &StageDefinition, warnings: &mut Vec<String>) {
    if !stage.working_dir.is_empty() && stage.working_dir != "." {
        for (idx, criterion) in stage.acceptance.iter().enumerate() {
            let cmd = criterion.command();
            // Check if criterion references working_dir as a path prefix
            // Only match "{working_dir}/" to avoid false positives with CLI commands
            // that happen to share the same name (e.g. "loom" CLI vs "loom" directory)
            if cmd.starts_with(&format!("{}/", stage.working_dir))
                || cmd.contains(&format!(" {}/", stage.working_dir))
            {
                warnings.push(format!(
                    "Stage '{}': Acceptance criterion #{} may have redundant working_dir prefix '{}'. \
                     Paths in acceptance criteria are relative to working_dir.",
                    stage.id,
                    idx + 1,
                    stage.working_dir
                ));
            }
        }
    }
}

/// Warn about ungrantable-resource acceptance criteria and warning-level command hazards, then
/// delegate to the full-suite check.
///
/// `loom map` / `loom knowledge context` resolve the shared context-store cache under the main
/// project root (reached through the `.loom/work` symlink, which no `allow_write` entry can
/// cover), and tmux/docker are host daemons the command confinement does not
/// expose. Relayed `loom stage complete` runs acceptance in a confined host
/// job, outside the agent session sandbox. These criteria can fail for reasons
/// the stage's diff cannot fix, stranding a finished stage.
fn warn_ungrantable_acceptance(
    stage: &StageDefinition,
    root: &DocsRoot,
    warnings: &mut Vec<String>,
) {
    for (idx, criterion) in stage.acceptance.iter().enumerate() {
        if let Some(what) = criterion_needs_ungrantable_resource(criterion.command()) {
            warnings.push(format!(
                "Stage '{}': Acceptance criterion #{} invokes '{}', which needs a resource \
                 host command confinement cannot grant (shared .loom state reached through \
                 the worktree symlink, or a host daemon). Prove the behavior with a test \
                 that injects the root/handle, or with an artifacts/wiring check instead.",
                stage.id,
                idx + 1,
                what
            ));
        }
    }
    criterion_hazards::push_hazard_warnings(stage, root, warnings);
    warn_full_suite_outside_integration_verify(stage, detect_stage_type(stage), warnings);
}

fn warn_weak_wiring(stage: &StageDefinition, warnings: &mut Vec<String>) {
    for (idx, wiring) in stage.wiring.iter().enumerate() {
        if let Some(warning) = check_wiring_pattern_quality(&wiring.pattern) {
            warnings.push(format!(
                "Stage '{}': Wiring #{} pattern '{}': {}",
                stage.id,
                idx + 1,
                wiring.pattern,
                warning
            ));
        }
    }
}

fn warn_unpaired_checks(stage: &StageDefinition, warnings: &mut Vec<String>) {
    if !stage.before_stage.is_empty() && stage.after_stage.is_empty() {
        warnings.push(format!(
            "Stage '{}': has before_stage checks but no after_stage checks. \
             Consider adding after_stage checks to verify post-conditions.",
            stage.id
        ));
    }
    if stage.before_stage.is_empty() && !stage.after_stage.is_empty() {
        warnings.push(format!(
            "Stage '{}': has after_stage checks but no before_stage checks. \
             Consider adding before_stage checks to verify pre-conditions.",
            stage.id
        ));
    }
}

fn warn_missing_bookends(
    stage: &StageDefinition,
    resolved_type: StageType,
    warnings: &mut Vec<String>,
) {
    // Recommend before/after checks for feature stages that have artifacts and acceptance
    // criteria but no before_stage/after_stage checks.
    if matches!(resolved_type, StageType::Standard)
        && !stage.artifacts.is_empty()
        && !stage.acceptance.is_empty()
        && stage.before_stage.is_empty()
        && stage.after_stage.is_empty()
    {
        warnings.push(format!(
            "Stage '{}': feature stage with artifacts and acceptance criteria has no \
             before_stage/after_stage checks. Consider adding them to capture pre/post \
             conditions (e.g., a failing test before, a passing test after).",
            stage.id
        ));
    }
}

fn warn_ultracode_on_knowledge_stage(
    stage: &StageDefinition,
    resolved_type: StageType,
    warnings: &mut Vec<String>,
) {
    // ultracode on knowledge-type stages is likely unintended: those stages
    // explore/curate rather than fan out over many homogeneous work units.
    if stage.ultracode {
        let type_name = match resolved_type {
            StageType::Knowledge => Some("knowledge"),
            StageType::KnowledgeDistill => Some("knowledge-distill"),
            _ => None,
        };
        if let Some(type_name) = type_name {
            warnings.push(format!(
                "Stage '{}': ultracode: true on a {} stage is likely unintended. \
                 Ultracode targets massive decomposable work (audits, migrations, sweeps) \
                 or adversarial verification gates, not knowledge stages.",
                stage.id, type_name
            ));
        }
    }
}

fn warn_lane_misuse(stage: &StageDefinition, resolved_type: StageType, warnings: &mut Vec<String>) {
    // Licensing a worker lane on a knowledge-shaped or verification-gate stage is
    // likely unintended: those stages lean on Claude-native `loom memory`/`loom
    // knowledge` curation and adversarial review judgment, not routine delegated
    // implementation. Warn on each lane being licensed at all, wherever it is listed —
    // an available lane on such a stage is an invitation to misroute the work.
    let type_name = match resolved_type {
        StageType::Knowledge => Some("knowledge"),
        StageType::KnowledgeDistill => Some("knowledge-distill"),
        StageType::IntegrationVerify => Some("integration-verify"),
        _ => None,
    };
    let Some(type_name) = type_name else {
        return;
    };
    if stage.implementers.includes_codex() {
        warnings.push(format!(
            "Stage '{}': listing codex in implementers on a {} stage is likely \
             unintended. Codex handles routine implementation work, not knowledge \
             curation or adversarial verification judgment.",
            stage.id, type_name
        ));
    }
    if stage.implementers.includes_agy() {
        warnings.push(format!(
            "Stage '{}': listing agy in implementers on a {} stage is likely \
             unintended. Agy handles routine implementation work, not knowledge \
             curation or adversarial verification judgment.",
            stage.id, type_name
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::stage::AcceptanceCriterion;
    use crate::plan::schema::tests::make_stage;

    #[test]
    fn the_plan_aware_entry_matches_the_old_one_for_two_stages() {
        let root = DocsRoot::default();
        for command in ["cargo test", "pytest", "go test ./..."] {
            let mut a = make_stage("a", "Stage A");
            a.dependencies = vec!["b".into()];
            a.acceptance = vec![AcceptanceCriterion::Simple(command.into())];
            let stages = [a, make_stage("b", "Stage B")];

            for stage in &stages {
                let mut expected = Vec::new();
                push_stage_warnings(stage, &root, &mut expected);
                let mut actual = Vec::new();
                push_stage_warnings_in_plan(stage, &stages, &root, &mut actual);
                assert_eq!(actual, expected, "{} with {command}", stage.id);
                if stage.id == "a" {
                    assert!(!actual.is_empty(), "{command}");
                }
            }
        }
    }
}
