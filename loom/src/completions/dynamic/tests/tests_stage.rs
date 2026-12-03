//! Tests for stage subcommand completions

use super::super::stages::complete_stage_ids_filtered;
use super::super::*;
use super::setup_test_workspace;
use std::fs;
use tempfile::TempDir;

// Status-filtered stage completion tests

#[test]
fn test_complete_stage_ids_filtered_executing() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();
    let stages_dir = root.join(".loom/work/stages");
    fs::create_dir_all(&stages_dir).unwrap();

    fs::write(
        stages_dir.join("01-build.md"),
        "---\nstatus: executing\n---\n",
    )
    .unwrap();
    fs::write(
        stages_dir.join("02-test.md"),
        "---\nstatus: completed\n---\n",
    )
    .unwrap();
    fs::write(
        stages_dir.join("03-deploy.md"),
        "---\nstatus: blocked\n---\n",
    )
    .unwrap();

    let results = complete_stage_ids_filtered(root, "", &["executing"]).unwrap();
    assert_eq!(results.len(), 1);
    assert!(results.contains(&"build".to_string()));
}

#[test]
fn test_complete_stage_ids_filtered_multiple_statuses() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();
    let stages_dir = root.join(".loom/work/stages");
    fs::create_dir_all(&stages_dir).unwrap();

    fs::write(
        stages_dir.join("01-build.md"),
        "---\nstatus: executing\n---\n",
    )
    .unwrap();
    fs::write(
        stages_dir.join("02-test.md"),
        "---\nstatus: completed\n---\n",
    )
    .unwrap();
    fs::write(
        stages_dir.join("03-deploy.md"),
        "---\nstatus: blocked\n---\n",
    )
    .unwrap();

    let results = complete_stage_ids_filtered(root, "", &["executing", "blocked"]).unwrap();
    assert_eq!(results.len(), 2);
    assert!(results.contains(&"build".to_string()));
    assert!(results.contains(&"deploy".to_string()));
}

#[test]
fn test_complete_stage_ids_filtered_empty_returns_all() {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();
    let stages_dir = root.join(".loom/work/stages");
    fs::create_dir_all(&stages_dir).unwrap();

    fs::write(
        stages_dir.join("01-build.md"),
        "---\nstatus: executing\n---\n",
    )
    .unwrap();
    fs::write(
        stages_dir.join("02-test.md"),
        "---\nstatus: completed\n---\n",
    )
    .unwrap();
    fs::write(
        stages_dir.join("03-deploy.md"),
        "---\nstatus: blocked\n---\n",
    )
    .unwrap();

    let results = complete_stage_ids_filtered(root, "", &[]).unwrap();
    assert_eq!(results.len(), 3);
    assert!(results.contains(&"build".to_string()));
    assert!(results.contains(&"test".to_string()));
    assert!(results.contains(&"deploy".to_string()));
}

#[test]
fn stage_completion_reads_status_through_the_frontmatter_splitter_after_a_byte_order_mark() {
    let results = complete_executing_stage("\u{FEFF}---\nstatus: executing\n---\n");
    assert_eq!(results, vec!["build"]);
}

#[test]
fn stage_completion_reads_status_through_the_frontmatter_splitter_ignores_an_indented_key() {
    let results = complete_executing_stage("---\nmetadata:\n  status: executing\n---\n");
    assert!(results.is_empty());
}

#[test]
fn stage_completion_reads_status_through_the_frontmatter_splitter_ignores_an_unclosed_block() {
    let results = complete_executing_stage("---\nstatus: executing\n");
    assert!(results.is_empty());
}

#[test]
fn stage_completion_reads_status_through_the_frontmatter_splitter_ignores_a_body_rule() {
    let results = complete_executing_stage("Stage notes\n---\nstatus: executing\n---");
    assert!(results.is_empty());
}

#[test]
fn stage_completion_reads_status_through_the_frontmatter_splitter_accepts_a_quoted_value() {
    let results = complete_executing_stage("---\nstatus: \"executing\"\n---\n");
    assert_eq!(results, vec!["build"]);
}

fn complete_executing_stage(content: &str) -> Vec<String> {
    let temp_dir = TempDir::new().unwrap();
    let root = temp_dir.path();
    let stages_dir = root.join(".loom/work/stages");
    fs::create_dir_all(&stages_dir).unwrap();
    fs::write(stages_dir.join("01-build.md"), content).unwrap();

    complete_stage_ids_filtered(root, "", &["executing"]).unwrap()
}

#[test]
fn field_values_complete_for_dispute_criteria() {
    let choices = complete_flag_choices(&["stage", "dispute-criteria"], "field", "wi").unwrap();
    assert_eq!(choices, vec!["wiring", "wiring-tests"]);

    let routed = complete_flag_value(
        Path::new("."),
        "wi",
        "--field",
        &["stage", "dispute-criteria"],
        "loom stage dispute-criteria s1 --field wi",
    )
    .unwrap();
    assert_eq!(routed, Some(choices));
}

#[test]
fn test_complete_dynamic_stage_hold() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage hold".to_string(),
        current_word: "core".to_string(),
        prev_word: "hold".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_release() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage release".to_string(),
        current_word: "".to_string(),
        prev_word: "release".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_skip() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage skip".to_string(),
        current_word: "ui".to_string(),
        prev_word: "skip".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_retry() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage retry".to_string(),
        current_word: "".to_string(),
        prev_word: "retry".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_merge() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage merge".to_string(),
        current_word: "".to_string(),
        prev_word: "merge".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_resume() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage resume".to_string(),
        current_word: "".to_string(),
        prev_word: "resume".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_output_set() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage output set".to_string(),
        current_word: "".to_string(),
        prev_word: "set".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_output_get() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage output get".to_string(),
        current_word: "math".to_string(),
        prev_word: "get".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_output_list() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage output list".to_string(),
        current_word: "".to_string(),
        prev_word: "list".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}

#[test]
fn test_complete_dynamic_stage_output_remove() {
    let temp_dir = setup_test_workspace();
    let root = temp_dir.path();

    let ctx = CompletionContext {
        cwd: root.to_string_lossy().to_string(),
        shell: "bash".to_string(),
        cmdline: "loom stage output remove".to_string(),
        current_word: "ui".to_string(),
        prev_word: "remove".to_string(),
    };

    assert!(complete_dynamic(&ctx).is_ok());
}
