//! Base branch selection when all dependencies have been merged.

use serial_test::serial;

use loom::git::worktree::{resolve_base_branch, ResolvedBase};

use super::helpers::*;

/// Multi-dep stages with all deps merged use main.
///
/// With progressive merge, when all dependencies are completed AND merged,
/// the dependent stage uses main as its base (since all work is there).
#[test]
#[serial]
fn test_multi_dep_all_merged_uses_main() {
    let temp_dir = init_test_repo();
    let repo_root = temp_dir.path();

    let mut graph = build_test_graph(vec![
        ("stage-a", vec![]),
        ("stage-b", vec![]),
        ("stage-c", vec!["stage-a", "stage-b"]),
    ]);

    // Mark both deps as completed AND merged
    complete_stage(&mut graph, "stage-a");
    graph.mark_merged("stage-a").expect("Should mark merged");
    complete_stage(&mut graph, "stage-b");
    graph.mark_merged("stage-b").expect("Should mark merged");

    let result = resolve_base_branch(
        "stage-c",
        &["stage-a".to_string(), "stage-b".to_string()],
        &graph,
        repo_root,
        None,
    )
    .expect("Should succeed");

    assert!(
        matches!(result, ResolvedBase::Main(_)),
        "Expected Main, got {result:?}"
    );
}
