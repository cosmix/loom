use super::*;
use crate::models::stage::Stage;
use crate::plan::schema::CommandConfinement;
use crate::test_git::{git, TestRepo};
use serial_test::serial;
use tempfile::TempDir;

#[test]
fn test_resolve_acceptance_dir_dot_uses_worktree_root() {
    let temp_dir = TempDir::new().unwrap();
    let worktree_root = temp_dir.path();

    let result = resolve_acceptance_dir(Some(worktree_root), Some(".")).unwrap();

    assert!(result.is_some());
    assert_eq!(result.unwrap(), worktree_root.to_path_buf());
}

#[test]
fn test_resolve_acceptance_dir_subdir_uses_worktree_root_joined() {
    let temp_dir = TempDir::new().unwrap();
    let worktree_root = temp_dir.path();

    // Create the subdirectory
    let subdir_path = worktree_root.join("loom");
    std::fs::create_dir_all(&subdir_path).unwrap();

    let result = resolve_acceptance_dir(Some(worktree_root), Some("loom")).unwrap();

    assert!(result.is_some());
    // Canonicalize for comparison
    let expected = subdir_path.canonicalize().unwrap();
    assert_eq!(result.unwrap(), expected);
}

#[test]
fn test_resolve_acceptance_dir_missing_subdir_returns_error() {
    let temp_dir = TempDir::new().unwrap();
    let worktree_root = temp_dir.path();

    // Don't create the subdirectory - should return error
    let result = resolve_acceptance_dir(Some(worktree_root), Some("nonexistent"));

    assert!(result.is_err());
}

#[test]
fn test_resolve_acceptance_dir_none_working_dir_uses_worktree_root() {
    let temp_dir = TempDir::new().unwrap();
    let worktree_root = temp_dir.path();

    let result = resolve_acceptance_dir(Some(worktree_root), None).unwrap();

    assert!(result.is_some());
    assert_eq!(result.unwrap(), worktree_root.to_path_buf());
}

#[test]
fn test_resolve_acceptance_dir_no_worktree_returns_none() {
    let result = resolve_acceptance_dir(None, Some(".")).unwrap();

    assert!(result.is_none());
}

#[test]
fn test_resolve_acceptance_dir_nested_subdir() {
    let temp_dir = TempDir::new().unwrap();
    let worktree_root = temp_dir.path();

    // Create a nested subdirectory
    let subdir_path = worktree_root.join("packages/core");
    std::fs::create_dir_all(&subdir_path).unwrap();

    let result = resolve_acceptance_dir(Some(worktree_root), Some("packages/core")).unwrap();

    assert!(result.is_some());
    // Canonicalize for comparison
    let expected = subdir_path.canonicalize().unwrap();
    assert_eq!(result.unwrap(), expected);
}

#[test]
#[serial]
fn test_resolve_stage_execution_paths_prefers_stage_worktree_when_cwd_mismatched() {
    let temp_dir = TempDir::new().unwrap();
    let expected_root = temp_dir.path().join(".worktrees/expected-stage");
    let other_root = temp_dir.path().join(".worktrees/other-stage");

    real_worktree(temp_dir.path(), "expected-stage");
    git(
        temp_dir.path(),
        &[
            "worktree",
            "add",
            "-b",
            "loom/other-stage",
            ".worktrees/other-stage",
        ],
    );

    let stage = Stage {
        id: "expected-stage".into(),
        worktree: Some("expected-stage".to_string()),
        ..Default::default()
    };

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(&other_root).unwrap();

    let resolved = resolve_stage_execution_paths(&stage).unwrap();

    std::env::set_current_dir(original_dir).unwrap();

    assert_eq!(
        resolved.worktree_root.unwrap().canonicalize().unwrap(),
        expected_root.canonicalize().unwrap()
    );
}

#[test]
#[serial]
fn test_resolve_stage_execution_paths_uses_cwd_when_matching_stage_worktree() {
    let temp_dir = TempDir::new().unwrap();
    let expected_root = temp_dir.path().join(".worktrees/expected-stage");
    real_worktree(temp_dir.path(), "expected-stage");

    let stage = Stage {
        id: "expected-stage".into(),
        worktree: Some("expected-stage".to_string()),
        ..Default::default()
    };

    let original_dir = std::env::current_dir().unwrap();
    std::env::set_current_dir(&expected_root).unwrap();

    let resolved = resolve_stage_execution_paths(&stage).unwrap();

    std::env::set_current_dir(original_dir).unwrap();

    assert_eq!(
        resolved.worktree_root.unwrap().canonicalize().unwrap(),
        expected_root.canonicalize().unwrap()
    );
}

#[test]
#[serial]
fn missing_assigned_real_worktree_never_runs_commands_in_another_stage() {
    let repo = TempDir::new().unwrap();
    let root = repo.path();
    TestRepo::builder().no_seed().init_in(root);
    git(root, &["commit", "--allow-empty", "-qm", "init"]);
    git(root, &["worktree", "add", "-b", "loom/a", ".worktrees/a"]);
    git(root, &["worktree", "add", "-b", "loom/b", ".worktrees/b"]);
    std::fs::remove_dir_all(root.join(".worktrees/a")).unwrap();
    struct CwdGuard(std::path::PathBuf);
    impl Drop for CwdGuard {
        fn drop(&mut self) {
            std::env::set_current_dir(&self.0).unwrap();
        }
    }
    let _cwd = CwdGuard(std::env::current_dir().unwrap());
    std::env::set_current_dir(root.join(".worktrees/b")).unwrap();
    let stage = Stage {
        id: "a".into(),
        worktree: Some("a".into()),
        ..Default::default()
    };
    let result = resolve_stage_execution_paths(&stage).and_then(|paths| {
        std::process::Command::new("sh")
            .args(["-c", "touch marker"])
            .current_dir(paths.acceptance_dir.unwrap())
            .status()?;
        Ok(())
    });
    assert!(format!("{:#}", result.unwrap_err()).contains("Assigned worktree"));
    assert!(!root.join(".worktrees/b/marker").exists());
}

fn real_worktree(root: &std::path::Path, id: &str) {
    TestRepo::builder().no_seed().init_in(root);
    git(root, &["commit", "--allow-empty", "-qm", "init"]);
    git(
        root,
        &[
            "worktree",
            "add",
            "-b",
            &format!("loom/{id}"),
            &format!(".worktrees/{id}"),
        ],
    );
}

/// The acceptance configuration of `stage_id` with `confinement` as its override.
fn config_for(work_dir: &Path, confinement: CommandConfinement) -> CriteriaConfig {
    let mut stage = Stage::new("cache-stage".to_string(), None);
    stage.sandbox.command_confinement = Some(confinement);
    let paths = StageExecutionPaths {
        worktree_root: None,
        acceptance_dir: None,
    };
    acceptance_config(&stage, "cache-stage", work_dir, &paths).unwrap()
}

#[test]
#[serial]
fn a_confined_stage_runs_with_its_stage_cache() {
    let env = crate::test_cache_env::CacheEnv::pin();
    let (repo, work_dir) = crate::test_cache_env::repo_with_work_dir();

    let config = config_for(&work_dir, CommandConfinement::Confined);

    let cache = config.stage_cache.expect("a confined run shares the cache");
    assert_eq!(cache.root(), env.root_of(repo.path(), "cache-stage"));
}

/// `<root>/.loom/work` as a link to a missing directory: no repository root
/// resolves above it.
fn dangling_state_dir(root: &Path) -> std::path::PathBuf {
    std::fs::create_dir_all(root.join(".loom")).unwrap();
    let work_dir = root.join(".loom").join("work");
    std::os::unix::fs::symlink(root.join("missing"), &work_dir).unwrap();
    work_dir
}

/// A cache cannot resolve for this state directory (a link to nothing, so it
/// has no main repository), as with no resolvable `HOME`, and the test leaves
/// the process environment alone.
#[test]
fn an_inherited_stage_resolves_no_cache_where_none_could_resolve() {
    let unresolvable = tempfile::tempdir().unwrap();
    let work_dir = dangling_state_dir(unresolvable.path());
    assert!(
        crate::verify::criteria::confined_stage_cache(
            &work_dir,
            "cache-stage",
            CommandConfinement::Confined
        )
        .is_err(),
        "control: a confined stage cannot resolve a cache here"
    );

    let config = config_for(&work_dir, CommandConfinement::Inherit);

    assert!(config.stage_cache.is_none());
}

/// `loom stage complete` and `loom check` grant a knowledge-distill stage's
/// criteria the plan's memory journals, and no other stage's.
#[test]
#[serial]
fn only_a_distill_stage_runs_with_the_memory_journals() {
    use crate::models::stage::StageType;
    let _env = crate::test_cache_env::CacheEnv::pin();
    let (_repo, work_dir) = crate::test_cache_env::repo_with_work_dir();
    std::fs::create_dir_all(work_dir.join("memory")).unwrap();
    let paths = StageExecutionPaths {
        worktree_root: None,
        acceptance_dir: None,
    };
    let stage = |stage_type| {
        let mut stage = Stage::new("journal-stage".to_string(), None);
        stage.stage_type = stage_type;
        stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
        stage
    };
    let config = |stage: &Stage| {
        acceptance_config(stage, "journal-stage", &work_dir, &paths)
            .unwrap()
            .memory_journals
    };

    let distill = stage(StageType::KnowledgeDistill);
    let grant = crate::verify::criteria::memory_journals_grant(&distill, &work_dir).unwrap();
    assert!(grant.is_some(), "the state root holds journals");
    assert_eq!(config(&distill), grant);
    assert_eq!(config(&stage(StageType::Standard)), None);
}
