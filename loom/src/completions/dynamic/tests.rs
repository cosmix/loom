//! Tests for dynamic shell completions.

use super::*;
use std::fs;
use tempfile::TempDir;

// Submodules
mod tests_commands;
mod tests_other;
mod tests_parser;
mod tests_routing;
mod tests_stage;

#[test]
fn fish_pressure_completion_falls_back_to_paths() {
    let temp = TempDir::new().unwrap();
    fs::write(temp.path().join("plan-example.md"), "").unwrap();
    let script = format!(
        "function loom; end\n{}\ncomplete -C 'loom pressure plan-ex'\n",
        crate::completions::scripts::FISH_COMPLETION
    );
    let output = match std::process::Command::new("fish")
        .args(["-c", &script])
        .current_dir(temp.path())
        .output()
    {
        Ok(output) => output,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            eprintln!("fish unavailable; skipping pressure path completion fixture");
            return;
        }
        Err(error) => panic!("failed to run fish: {error}"),
    };
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("plan-example.md"));
}

pub fn setup_test_workspace() -> TempDir {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();

    // Create doc/plans with sample files
    let plans_dir = root.join("doc/plans");
    fs::create_dir_all(&plans_dir).unwrap();
    fs::write(plans_dir.join("PLAN-0001-feature-a.md"), "content").unwrap();
    fs::write(plans_dir.join("PLAN-0002-feature-b.md"), "content").unwrap();
    fs::write(plans_dir.join("PLAN-0010-bugfix.md"), "content").unwrap();

    // Create .loom/work/stages with sample files
    let stages_dir = root.join(".loom/work/stages");
    fs::create_dir_all(&stages_dir).unwrap();
    fs::write(stages_dir.join("01-core-architecture.md"), "content").unwrap();
    fs::write(stages_dir.join("02-math-core.md"), "content").unwrap();
    fs::write(stages_dir.join("02-ui-framework.md"), "content").unwrap();
    fs::write(stages_dir.join("03-integration.md"), "content").unwrap();

    // Create .loom/work/sessions with sample files
    let sessions_dir = root.join(".loom/work/sessions");
    fs::create_dir_all(&sessions_dir).unwrap();
    fs::write(sessions_dir.join("session-001.md"), "content").unwrap();
    fs::write(sessions_dir.join("session-002.md"), "content").unwrap();
    fs::write(sessions_dir.join("session-abc.md"), "content").unwrap();

    temp_dir
}

#[test]
fn test_complete_plan_files_all() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let results = complete_plan_files(root, "").unwrap();
    assert_eq!(results.len(), 3);
    assert!(results.contains(&"doc/plans/PLAN-0001-feature-a.md".to_string()));
    assert!(results.contains(&"doc/plans/PLAN-0002-feature-b.md".to_string()));
    assert!(results.contains(&"doc/plans/PLAN-0010-bugfix.md".to_string()));
}

#[test]
fn test_complete_plan_files_with_prefix() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let results = complete_plan_files(root, "PLAN-000").unwrap();
    assert_eq!(results.len(), 2);
    assert!(results.contains(&"doc/plans/PLAN-0001-feature-a.md".to_string()));
    assert!(results.contains(&"doc/plans/PLAN-0002-feature-b.md".to_string()));
}

#[test]
fn test_complete_plan_files_no_match() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let results = complete_plan_files(root, "PLAN-9999").unwrap();
    assert_eq!(results.len(), 0);
}

#[test]
fn test_complete_plan_files_with_path_prefix() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    // Simulate user typing: loom init doc/plans/PLAN-000<tab>
    let results = complete_plan_files(root, "doc/plans/PLAN-000").unwrap();
    assert_eq!(results.len(), 2);
    assert!(results.contains(&"doc/plans/PLAN-0001-feature-a.md".to_string()));
    assert!(results.contains(&"doc/plans/PLAN-0002-feature-b.md".to_string()));
}

#[test]
fn test_complete_plan_files_with_partial_path_prefix() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    // Simulate user typing: loom init doc/plans/<tab>
    let results = complete_plan_files(root, "doc/plans/").unwrap();
    assert_eq!(results.len(), 3);
}

#[test]
fn test_complete_plan_files_under_a_docs_root() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();
    fs::create_dir_all(root.join("docs/plans")).unwrap();
    fs::write(root.join("docs/plans/PLAN-0001-feature-a.md"), "").unwrap();

    let results = complete_plan_files(root, "docs/plans/PLAN-000").unwrap();
    assert_eq!(
        results,
        vec!["docs/plans/PLAN-0001-feature-a.md".to_string()]
    );
}

#[test]
fn test_complete_plan_files_missing_dir() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();

    let results = complete_plan_files(root, "").unwrap();
    assert_eq!(results.len(), 0);
}

#[test]
fn test_complete_stage_ids_all() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let results = complete_stage_ids(root, "").unwrap();
    assert_eq!(results.len(), 4);
    assert!(results.contains(&"core-architecture".to_string()));
    assert!(results.contains(&"math-core".to_string()));
    assert!(results.contains(&"ui-framework".to_string()));
    assert!(results.contains(&"integration".to_string()));
}

#[test]
fn test_complete_stage_ids_with_prefix() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let results = complete_stage_ids(root, "core").unwrap();
    assert_eq!(results.len(), 1);
    assert!(results.contains(&"core-architecture".to_string()));
}

#[test]
fn test_complete_stage_ids_missing_dir() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();

    let results = complete_stage_ids(root, "").unwrap();
    assert_eq!(results.len(), 0);
}

#[test]
fn test_complete_session_ids_all() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let results = complete_session_ids(root, "").unwrap();
    assert_eq!(results.len(), 3);
    assert!(results.contains(&"session-001".to_string()));
    assert!(results.contains(&"session-002".to_string()));
    assert!(results.contains(&"session-abc".to_string()));
}

#[test]
fn test_complete_session_ids_with_prefix() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let results = complete_session_ids(root, "session-00").unwrap();
    assert_eq!(results.len(), 2);
    assert!(results.contains(&"session-001".to_string()));
    assert!(results.contains(&"session-002".to_string()));
}

#[test]
fn test_complete_session_ids_missing_dir() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();

    let results = complete_session_ids(root, "").unwrap();
    assert_eq!(results.len(), 0);
}

#[test]
fn test_complete_stage_or_session_ids() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let results = complete_stage_or_session_ids(root, "").unwrap();
    // 4 stages + 3 sessions = 7 total
    assert_eq!(results.len(), 7);
    assert!(results.contains(&"core-architecture".to_string()));
    assert!(results.contains(&"session-001".to_string()));
}

#[test]
fn test_completion_context_from_args() {
    let args = vec![
        "/home/user/project".to_string(),
        "loom init PLAN".to_string(),
        "PLAN-001".to_string(),
        "init".to_string(),
    ];

    let ctx = CompletionContext::from_args("bash", &args);

    assert_eq!(ctx.cwd, "/home/user/project");
    assert_eq!(ctx.shell, "bash");
    assert_eq!(ctx.cmdline, "loom init PLAN");
    assert_eq!(ctx.current_word, "PLAN-001");
    assert_eq!(ctx.prev_word, "init");
}

#[test]
fn test_completion_context_from_args_empty() {
    let args: Vec<String> = Vec::new();
    let ctx = CompletionContext::from_args("zsh", &args);

    assert_eq!(ctx.cwd, ".");
    assert_eq!(ctx.shell, "zsh");
    assert_eq!(ctx.cmdline, "");
    assert_eq!(ctx.current_word, "");
    assert_eq!(ctx.prev_word, "");
}

#[test]
fn test_removed_stage_verify_has_no_dynamic_route() {
    let temp_dir = setup_test_workspace();
    let stage_path = temp_dir
        .path()
        .join(".loom/work/stages/01-core-architecture.md");
    fs::write(stage_path, "---\nstatus: executing\n---\n").unwrap();

    let results = complete_after_subcommand(temp_dir.path(), "", "stage", "verify").unwrap();

    assert!(
        results.is_empty(),
        "removed stage verify must not suggest IDs"
    );
}

#[test]
fn test_complete_dynamic_init() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom init".to_string(),
        current_word: "PLAN".to_string(),
        prev_word: "init".to_string(),
    };

    // complete_dynamic prints to stdout, so we can't easily test the output
    // but we can verify it doesn't error
    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_check() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom check".to_string(),
        current_word: "core".to_string(),
        prev_word: "check".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_sessions_kill() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom sessions kill".to_string(),
        current_word: "".to_string(),
        prev_word: "kill".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_complete() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage complete".to_string(),
        current_word: "".to_string(),
        prev_word: "complete".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_no_match() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom status".to_string(),
        current_word: "".to_string(),
        prev_word: "status".to_string(),
    };

    // Should not error, just return empty results
    assert!(complete_dynamic(&ctx).is_ok());
}
