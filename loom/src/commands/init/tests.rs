//! Tests for loom init command.

use super::cleanup::{cleanup_work_directory, prune_stale_worktrees};
use super::plan_setup::{
    create_stage_from_definition, initialize_with_plan, preflight_plan, tmux_advisory,
};
use crate::fs::stage_store::serialize_stage_to_markdown;
use crate::fs::work_dir::WorkDir;
use crate::git::target_guard::test_support::repo;
use crate::models::stage::{Implementer, Implementers, PlanIdentity, Stage, StageStatus};
use crate::plan::schema::{AcceptanceCriterion, LoomConfig, LoomMetadata, StageDefinition};
use serial_test::serial;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

/// Helper to create a minimal valid plan file
fn create_test_plan(dir: &Path, stages: Vec<StageDefinition>) -> PathBuf {
    let metadata = LoomMetadata {
        loom: LoomConfig {
            version: 1,
            context_ceiling_tokens: Some(160_000),
            subagent_ceiling_tokens: Some(110_000),
            stages,
            ..Default::default()
        },
    };

    let yaml = crate::yaml::to_string(&metadata).unwrap();
    let plan_content = format!(
        "# Test Plan\n\n## Overview\n\nTest plan for unit tests\n\n<!-- loom METADATA -->\n```yaml\n{yaml}```\n<!-- END loom METADATA -->\n"
    );

    let plan_path = dir.join("test-plan.md");
    fs::write(&plan_path, plan_content).unwrap();
    plan_path
}

/// Helper to create a stage definition with every optional field left empty
fn minimal_stage_definition(id: &str, name: &str) -> StageDefinition {
    StageDefinition {
        id: id.to_string(),
        name: name.to_string(),
        working_dir: ".".to_string(),
        ..Default::default()
    }
}

/// Initialize a state directory from a plan holding `stages`, against a
/// scratch repository and base branch `main`.
fn init_from_stages(stages: Vec<StageDefinition>) -> (TempDir, WorkDir) {
    let temp_dir = TempDir::new().unwrap();
    let work_dir = WorkDir::new(temp_dir.path()).unwrap();
    work_dir.initialize().unwrap();
    let plan_path = create_test_plan(temp_dir.path(), stages);
    let preflighted = preflight_plan(&plan_path).unwrap();
    initialize_with_plan(&work_dir, &preflighted, &repo().root, "main").unwrap();
    (temp_dir, work_dir)
}

#[test]
fn tmux_advisory_warns_only_when_tmux_is_missing() {
    let warning = tmux_advisory(|| false).expect("a missing tmux warns");
    assert_eq!(
        warning,
        format!(
            "warning: {}",
            crate::orchestrator::terminal::TMUX_MISSING_MESSAGE
        )
    );
    assert_eq!(tmux_advisory(|| true), None);
}

/// Identity of a v1 plan with no ratchet files
fn v1_plan(id: &str) -> PlanIdentity<'_> {
    PlanIdentity {
        id,
        version: 1,
        ratchet_files: &[],
    }
}

#[test]
fn test_create_stage_from_definition_no_dependencies() {
    let stage_def = StageDefinition {
        description: Some("Test stage".to_string()),
        acceptance: vec![AcceptanceCriterion::Simple("cargo test".to_string())],
        files: vec!["src/*.rs".to_string()],
        ..minimal_stage_definition("stage-1", "Stage 1")
    };

    let stage = create_stage_from_definition(&stage_def, &v1_plan("plan-001"));

    assert_eq!(stage.id, "stage-1");
    assert_eq!(stage.name, "Stage 1");
    assert_eq!(stage.status, StageStatus::Queued);
    assert_eq!(stage.plan_id, Some("plan-001".to_string()));
    assert_eq!(stage.dependencies.len(), 0);
    assert_eq!(stage.acceptance.len(), 1);
    assert!(!stage.ultracode, "ultracode defaults to false");
}

#[test]
fn stage_definition_preserves_runtime_options() {
    let stage_def = minimal_stage_definition("stage-1", "Stage 1");
    let stage = create_stage_from_definition(&stage_def, &v1_plan("plan-001"));
    // The ultracode license propagates from the definition to the stage model
    let ultracode_def = StageDefinition {
        ultracode: true,
        ..stage_def.clone()
    };
    let ultracode_stage = create_stage_from_definition(&ultracode_def, &v1_plan("plan-001"));
    assert!(ultracode_stage.ultracode);

    // The implementer lanes propagate from the definition to the stage model,
    // preserving preference ORDER — the first lane is what routine work reaches
    // for, so a reordering here would silently retarget every stage's subagents.
    assert_eq!(
        stage.implementers.first_listed(),
        Implementer::Claude,
        "implementers defaults to the Claude lane"
    );
    assert!(!stage.implementers.includes_codex());

    let mixed_def = StageDefinition {
        implementers: Implementers::new(vec![Implementer::Codex, Implementer::Claude]),
        ..stage_def.clone()
    };
    let mixed_stage = create_stage_from_definition(&mixed_def, &v1_plan("plan-001"));
    assert!(
        mixed_stage.implementers.includes_codex(),
        "a mixed lane list must survive definition → stage"
    );
    assert_eq!(mixed_stage.implementers.first_listed(), Implementer::Codex);
    assert!(mixed_stage.implementers.includes_claude());

    // The subagent response budget propagates the same way. Omitted stays None
    // so the built-in default applies; an explicit value reaches the runtime
    // Stage, which is what the orchestrator measures the session against.
    assert_eq!(
        stage.subagent_timeout_secs, None,
        "subagent_timeout_secs defaults to None"
    );
    let budgeted_def = StageDefinition {
        subagent_timeout_secs: Some(1800),
        ..stage_def
    };
    let budgeted_stage = create_stage_from_definition(&budgeted_def, &v1_plan("plan-001"));
    assert_eq!(budgeted_stage.subagent_timeout_secs, Some(1800));
}

#[test]
fn test_create_stage_from_definition_with_dependencies() {
    let stage_def = StageDefinition {
        dependencies: vec!["stage-1".to_string()],
        parallel_group: Some("core".to_string()),
        setup: vec!["cargo build".to_string()],
        ..minimal_stage_definition("stage-2", "Stage 2")
    };

    let stage = create_stage_from_definition(&stage_def, &v1_plan("plan-002"));

    assert_eq!(stage.id, "stage-2");
    assert_eq!(stage.status, StageStatus::WaitingForDeps);
    assert_eq!(stage.dependencies, vec!["stage-1".to_string()]);
    assert_eq!(stage.parallel_group, Some("core".to_string()));
}

#[test]
fn test_serialize_stage_to_markdown_minimal() {
    let stage = Stage {
        id: "test-stage".to_string(),
        name: "Test Stage".to_string(),
        status: StageStatus::Queued,
        ..Stage::default()
    };

    let content = serialize_stage_to_markdown(&stage).unwrap();

    assert!(content.starts_with("---\n"));
    assert!(content.contains("# Stage: Test Stage"));
    assert!(content.contains("**Status**: Queued"));
}

#[test]
fn test_serialize_stage_to_markdown_with_all_fields() {
    let stage = Stage {
        id: "full-stage".to_string(),
        name: "Full Stage".to_string(),
        description: Some("Detailed description".to_string()),
        status: StageStatus::Executing,
        dependencies: vec!["dep1".to_string(), "dep2".to_string()],
        parallel_group: Some("group1".to_string()),
        acceptance: vec![
            AcceptanceCriterion::Simple("test1".to_string()),
            AcceptanceCriterion::Simple("test2".to_string()),
        ],
        files: vec!["file1.rs".to_string(), "file2.rs".to_string()],
        plan_id: Some("plan-123".to_string()),
        ..Stage::default()
    };

    let content = serialize_stage_to_markdown(&stage).unwrap();

    assert!(content.contains("## Dependencies"));
    assert!(content.contains("- dep1"));
    assert!(content.contains("- dep2"));
    assert!(content.contains("## Acceptance Criteria"));
    assert!(content.contains("- [ ] test1"));
    assert!(content.contains("- [ ] test2"));
    assert!(content.contains("## Files"));
    assert!(content.contains("- `file1.rs`"));
    assert!(content.contains("- `file2.rs`"));
}

#[test]
fn test_initialize_with_plan_nonexistent_file() {
    let temp_dir = TempDir::new().unwrap();
    let nonexistent_path = temp_dir.path().join("nonexistent.md");

    let result = preflight_plan(&nonexistent_path);

    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("does not exist"));
}

#[test]
#[serial]
fn test_initialize_with_plan_creates_config() {
    let stage_def = StageDefinition {
        acceptance: vec![AcceptanceCriterion::Simple("echo ok".to_string())],
        ..minimal_stage_definition("test-stage", "Test Stage")
    };
    let (_temp_dir, work_dir) = init_from_stages(vec![stage_def]);
    let config_path = work_dir.root().join("config.toml");
    assert!(config_path.exists());
    let config_content = fs::read_to_string(config_path).unwrap();
    assert!(
        config_content.contains("source_path")
            && config_content.contains("plan_id")
            && config_content.contains("[context]")
            && config_content.contains("ceiling_tokens = 160000")
            && config_content.contains("subagent_ceiling_tokens = 110000")
    );
}

#[test]
#[serial]
fn test_initialize_with_plan_creates_stage_files() {
    let stages = vec![
        StageDefinition {
            description: Some("First stage".to_string()),
            acceptance: vec![AcceptanceCriterion::Simple("cargo test".to_string())],
            ..minimal_stage_definition("stage-1", "Stage One")
        },
        StageDefinition {
            dependencies: vec!["stage-1".to_string()],
            acceptance: vec![AcceptanceCriterion::Simple("echo ok".to_string())],
            ..minimal_stage_definition("stage-2", "Stage Two")
        },
    ];
    let (_temp_dir, work_dir) = init_from_stages(stages);

    let stages_dir = work_dir.root().join("stages");
    assert!(stages_dir.exists());

    let stage_files: Vec<_> = fs::read_dir(stages_dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|s| s.to_str()) == Some("md"))
        .collect();

    assert_eq!(stage_files.len(), 2);
}

#[test]
fn test_cleanup_work_directory_removes_existing() {
    let temp_dir = TempDir::new().unwrap();
    // No config.toml anywhere under `temp_dir`, so `cleanup_work_directory`'s internal
    // `resolve_state_dir` resolves to the nested fallback root.
    let work_dir = temp_dir.path().join(".loom").join("work");

    fs::create_dir_all(&work_dir).unwrap();
    fs::write(work_dir.join("test.txt"), "content").unwrap();

    assert!(work_dir.exists());

    let result = cleanup_work_directory(temp_dir.path());

    assert!(result.is_ok());
    assert!(!work_dir.exists());
}

#[test]
fn test_cleanup_work_directory_nonexistent_ok() {
    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().join(".loom").join("work");

    assert!(!work_dir.exists());

    let result = cleanup_work_directory(temp_dir.path());

    assert!(result.is_ok());
}

/// A plan that fails preflight must leave no trace: `loom init` runs
/// `preflight_plan` before it ever creates the state directory, precisely so
/// a rejected plan needs no cleanup.
#[test]
fn test_initialize_with_plan_invalid_yaml() {
    let temp_dir = TempDir::new().unwrap();

    let invalid_plan = temp_dir.path().join("invalid.md");
    fs::write(
        &invalid_plan,
        "# Invalid Plan\n\n<!-- loom METADATA -->\n```yaml\ninvalid: yaml: content:\n```\n",
    )
    .unwrap();

    let result = preflight_plan(&invalid_plan);

    assert!(result.is_err());
    assert!(result.unwrap_err().to_string().contains("parse"));
    assert!(
        !temp_dir.path().join(".loom").join("work").exists(),
        "a rejected plan must never create the state directory"
    );
}

#[test]
fn test_prune_stale_worktrees_does_not_fail() {
    let temp_dir = TempDir::new().unwrap();

    let result = prune_stale_worktrees(temp_dir.path());

    assert!(result.is_ok());
}

#[test]
fn test_cleanup_orphaned_sessions_does_not_fail() {
    use super::cleanup::{cleanup_orphaned_sessions, SessionReapMode};

    let temp_dir = TempDir::new().unwrap();

    let result = cleanup_orphaned_sessions(temp_dir.path(), SessionReapMode::OrphansOnly);

    assert!(result.is_ok());
}

#[path = "session_cleanup_tests.rs"]
mod session_cleanup_tests;

#[test]
fn test_remove_work_directory_on_failure_removes_directory() {
    use super::cleanup::remove_work_directory_on_failure;

    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().join(".loom").join("work");

    fs::create_dir_all(&work_dir).unwrap();
    fs::write(work_dir.join("test.txt"), "content").unwrap();

    assert!(work_dir.exists());

    remove_work_directory_on_failure(temp_dir.path());

    assert!(!work_dir.exists());
}

#[test]
fn test_remove_work_directory_on_failure_nonexistent_ok() {
    use super::cleanup::remove_work_directory_on_failure;

    let temp_dir = TempDir::new().unwrap();
    let work_dir = temp_dir.path().join(".loom").join("work");

    assert!(!work_dir.exists());

    remove_work_directory_on_failure(temp_dir.path());

    assert!(!work_dir.exists());
}

fn init_v2_with_regenerated(
    regenerated: Vec<crate::plan::schema::RegeneratedPath>,
) -> (TempDir, WorkDir) {
    let mut stage = minimal_stage_definition("knowledge-bootstrap", "Knowledge");
    stage.stage_type = Some(crate::plan::schema::StageType::Knowledge);
    let metadata = LoomMetadata {
        loom: LoomConfig {
            version: 2,
            regenerated,
            stages: vec![stage],
            ..Default::default()
        },
    };
    let yaml = crate::yaml::to_string(&metadata).unwrap();
    let content = format!(
        "# Test Plan\n\n<!-- loom METADATA -->\n```yaml\n{yaml}```\n<!-- END loom METADATA -->\n"
    );
    let temp_dir = TempDir::new().unwrap();
    let plan_path = temp_dir.path().join("test-plan.md");
    fs::write(&plan_path, content).unwrap();
    let work_dir = WorkDir::new(temp_dir.path()).unwrap();
    work_dir.initialize().unwrap();
    let preflighted = preflight_plan(&plan_path).unwrap();
    initialize_with_plan(&work_dir, &preflighted, &repo().root, "main").unwrap();
    (temp_dir, work_dir)
}

#[test]
fn init_snapshots_the_regenerated_entries() {
    let entries = vec![
        crate::plan::schema::RegeneratedPath {
            paths: vec!["src/gen/**/*.py".to_string(), "uv.lock".to_string()],
            command: "uv lock".to_string(),
            working_dir: ".".to_string(),
        },
        crate::plan::schema::RegeneratedPath {
            paths: vec!["web/dist/**".to_string()],
            command: "bun run build".to_string(),
            working_dir: "web".to_string(),
        },
    ];

    let (_dir, work_dir) = init_v2_with_regenerated(entries.clone());
    assert_eq!(
        crate::plan::regenerated::read_snapshot(work_dir.root()).unwrap(),
        entries
    );

    let (_empty_dir, empty_work) = init_v2_with_regenerated(Vec::new());
    assert!(crate::plan::regenerated::read_snapshot(empty_work.root())
        .unwrap()
        .is_empty());
}
