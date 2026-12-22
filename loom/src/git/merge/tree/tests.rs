use super::*;
use crate::git::merge::test_support::{
    commit_count, commit_file, git_ok, git_out, init_repo, rev, sibling_dir, stage_branch,
};

#[test]
fn merge_tree_clean_returns_the_merged_tree() {
    let repo = init_repo();
    let root = repo.path();
    stage_branch(root, "s1", &[("b.txt", "branch")]);
    commit_file(root, "c.txt", "main", "main");

    let merged = merge_tree(root, "main", "loom/s1").unwrap();

    let TreeMerge::Clean { tree } = merged else {
        panic!("expected a clean merge, got {merged:?}");
    };
    let names = git_out(root, &["ls-tree", "--name-only", &tree]);
    assert_eq!(names, "a.txt\nb.txt\nc.txt");
}

#[test]
fn merge_tree_conflict_lists_each_path_once() {
    let repo = init_repo();
    let root = repo.path();
    stage_branch(root, "s1", &[("a.txt", "branch")]);
    commit_file(root, "a.txt", "main", "main");

    let merged = merge_tree(root, "main", "loom/s1").unwrap();

    let TreeMerge::Conflict { tree, paths } = merged else {
        panic!("expected a conflict, got {merged:?}");
    };
    assert_eq!(paths, ["a.txt"]);
    // The tree is written even for a conflict: it holds the conflicted path.
    assert_eq!(git_out(root, &["ls-tree", "--name-only", &tree]), "a.txt");
}

#[test]
fn merge_tree_reports_git_errors_with_stderr() {
    let repo = init_repo();
    let error = merge_tree(repo.path(), "main", "no-such-branch").unwrap_err();
    assert!(error.to_string().contains("merge-tree"), "{error}");
}

#[test]
fn commit_merge_writes_a_two_parent_commit() {
    let repo = init_repo();
    let root = repo.path();
    stage_branch(root, "s1", &[("b.txt", "branch")]);
    commit_file(root, "c.txt", "main", "main");
    let (main, branch) = (rev(root, "main"), rev(root, "loom/s1"));
    let TreeMerge::Clean { tree } = merge_tree(root, &main, &branch).unwrap() else {
        panic!("expected a clean merge");
    };

    let commit = commit_merge(root, &tree, [&main, &branch], "Merge test").unwrap();

    let parents = git_out(root, &["rev-list", "--parents", "-n1", &commit]);
    assert_eq!(parents, format!("{commit} {main} {branch}"));
    assert_eq!(
        git_out(root, &["log", "-1", "--format=%s", &commit]),
        "Merge test"
    );
    assert_eq!(rev(root, "main"), main, "commit_merge must not move a ref");
}

/// The merge of a branch adding `b.txt` into `main`, not yet committed.
fn pending_merge(root: &Path) -> PendingMerge<'_> {
    stage_branch(root, "s1", &[("b.txt", "branch")]);
    let (old, branch) = (rev(root, "main"), rev(root, "loom/s1"));
    let TreeMerge::Clean { tree } = merge_tree(root, &old, &branch).unwrap() else {
        panic!("expected a clean merge");
    };
    PendingMerge::new(root, &tree, [&old, &branch], "m")
}

#[test]
fn pending_merge_writes_its_commit_once_and_only_when_asked() {
    let repo = init_repo();
    let root = repo.path();
    let mut pending = pending_merge(root);
    let before = commit_count(root);

    let first = pending.commit().unwrap();
    let second = pending.commit().unwrap();

    assert_eq!(first, second);
    assert_eq!(commit_count(root), before + 1);
    assert_eq!(rev(root, &format!("{first}^1")), pending.old());
}

#[test]
fn advance_with_a_stale_old_value_is_blocked_when_updating_a_ref() {
    let repo = init_repo();
    let root = repo.path();
    let mut pending = pending_merge(root);
    git_ok(root, &["checkout", "-b", "other"]);
    let new = pending.commit().unwrap();
    git_ok(root, &["branch", "-f", "main", &new]);

    let advance = advance_target(root, "main", "s1", &mut pending).unwrap();

    assert_eq!(advance, Advance::Blocked(MergeBlock::TargetMoved));
    assert_eq!(rev(root, "main"), new);
}

#[test]
fn advance_with_a_stale_old_value_is_blocked_in_the_checkout() {
    let repo = init_repo();
    let root = repo.path();
    let mut pending = pending_merge(root);
    commit_file(root, "c.txt", "moved", "main moved");
    let moved = rev(root, "main");
    let before = commit_count(root);

    let advance = advance_target(root, "main", "s1", &mut pending).unwrap();

    assert_eq!(advance, Advance::Blocked(MergeBlock::TargetMoved));
    assert_eq!(rev(root, "main"), moved);
    assert!(!root.join("b.txt").exists());
    assert_eq!(
        commit_count(root),
        before,
        "a blocked advance writes no commit"
    );
}

#[test]
fn advance_updates_the_ref_and_logs_the_stage() {
    let repo = init_repo();
    let root = repo.path();
    let mut pending = pending_merge(root);
    git_ok(root, &["checkout", "-b", "other"]);

    let advance = advance_target(root, "main", "s1", &mut pending).unwrap();

    assert_eq!(advance, Advance::Advanced);
    assert_eq!(rev(root, "main"), pending.commit().unwrap());
    let reflog = git_out(root, &["reflog", "show", "main", "-1", "--format=%gs"]);
    assert_eq!(reflog, "loom: merge loom/s1");
}

#[test]
fn advance_is_blocked_when_another_worktree_has_the_target() {
    let repo = init_repo();
    let root = repo.path();
    let mut pending = pending_merge(root);
    git_ok(root, &["checkout", "-b", "other"]);
    let (_keep, second) = sibling_dir();
    git_ok(root, &["worktree", "add", second.to_str().unwrap(), "main"]);
    let before = commit_count(root);

    let advance = advance_target(root, "main", "s1", &mut pending).unwrap();

    assert!(matches!(
        advance,
        Advance::Blocked(MergeBlock::TargetCheckedOutElsewhere { .. })
    ));
    assert_eq!(rev(root, "main"), pending.old());
    assert_eq!(
        commit_count(root),
        before,
        "a blocked advance writes no commit"
    );
}

#[test]
fn a_deleted_worktree_does_not_hold_the_target() {
    let repo = init_repo();
    let root = repo.path();
    let mut pending = pending_merge(root);
    git_ok(root, &["checkout", "-b", "other"]);
    let (_keep, second) = sibling_dir();
    git_ok(root, &["worktree", "add", second.to_str().unwrap(), "main"]);
    std::fs::remove_dir_all(&second).unwrap();

    let advance = advance_target(root, "main", "s1", &mut pending).unwrap();

    assert_eq!(advance, Advance::Advanced);
    assert_eq!(rev(root, "main"), pending.commit().unwrap());
}

#[test]
fn merge_block_serializes_with_a_kind_tag() {
    let block = MergeBlock::UncommittedOverlap {
        paths: vec!["a.txt".to_string()],
    };
    let json = serde_json::to_string(&block).unwrap();
    assert_eq!(json, r#"{"kind":"uncommitted_overlap","paths":["a.txt"]}"#);
    assert_eq!(serde_json::from_str::<MergeBlock>(&json).unwrap(), block);
    assert!(block.to_string().contains("a.txt"));
}

#[test]
fn the_new_blocks_serialize_and_explain_themselves() {
    let refused = MergeBlock::FastForwardRefused {
        detail: "odd".to_string(),
    };
    let incomplete = MergeBlock::CheckoutRestoreIncomplete {
        quarantine: PathBuf::from("/q/s1-1"),
        failures: vec![RestoreFailure {
            path: "path.txt".to_string(),
            reason: "destination occupied".to_string(),
        }],
        detail: None,
    };
    for block in [&refused, &incomplete] {
        let json = serde_json::to_string(block).unwrap();
        assert_eq!(&serde_json::from_str::<MergeBlock>(&json).unwrap(), block);
    }
    assert!(refused.to_string().contains("odd"));
    let text = incomplete.to_string();
    assert!(
        text.contains("path.txt") && text.contains("/q/s1-1"),
        "{text}"
    );
}

#[test]
fn a_held_quarantine_states_its_remedy_once() {
    let block = MergeBlock::CheckoutRestoreIncomplete {
        quarantine: PathBuf::from("/q/s1-1"),
        failures: Vec::new(),
        detail: Some("move each back, then delete the quarantine directory".to_string()),
    };

    let text = block.to_string();

    assert!(text.contains("/q/s1-1") && !text.contains("()"), "{text}");
    assert_eq!(text.matches("delete the").count(), 1, "{text}");
    assert!(!text.contains("inspect each"), "{text}");
}

#[test]
fn target_held_serializes_and_names_both_tips() {
    let block = MergeBlock::TargetHeld {
        target: "main".to_string(),
        accepted: "a".repeat(40),
        observed: "b".repeat(40),
    };
    let json = serde_json::to_string(&block).unwrap();
    assert!(
        json.starts_with(r#"{"kind":"target_held","target":"main""#),
        "{json}"
    );
    assert_eq!(serde_json::from_str::<MergeBlock>(&json).unwrap(), block);
    let text = block.to_string();
    assert!(
        text.contains(&"a".repeat(12)) && !text.contains(&"a".repeat(13)),
        "{text}"
    );
    assert!(text.contains(&"b".repeat(12)) && text.contains("loom target status"));
}

#[test]
fn target_held_without_an_accepted_tip_says_the_record_could_not_be_read() {
    let block = MergeBlock::TargetHeld {
        target: "main".to_string(),
        accepted: String::new(),
        observed: "b".repeat(40),
    };

    let text = block.to_string();

    assert!(text.contains("record could not be read"), "{text}");
    assert!(
        text.contains(&"b".repeat(12)) && !text.contains(&"b".repeat(13)),
        "{text}"
    );
    assert!(
        !text.contains("moved outside loom") && !text.contains('→'),
        "{text}"
    );
}

#[test]
fn target_held_without_an_observed_tip_prints_unknown_in_both_forms() {
    let unreadable_record = MergeBlock::TargetHeld {
        target: "main".to_string(),
        accepted: String::new(),
        observed: String::new(),
    }
    .to_string();
    let unreadable_tip = MergeBlock::TargetHeld {
        target: "main".to_string(),
        accepted: "a".repeat(40),
        observed: String::new(),
    }
    .to_string();

    assert!(
        unreadable_record.contains("record could not be read")
            && unreadable_record.contains("held at unknown;"),
        "{unreadable_record}"
    );
    assert!(
        unreadable_tip.contains(&format!("({} → unknown)", "a".repeat(12))),
        "{unreadable_tip}"
    );
}

/// Whether the merge of `loom/s1` into `main` holds a conflict no listed path
/// carries, after each side ran its script over `base`.
fn unlisted_conflict(base: &str, branch: &str, main: &str) -> bool {
    let repo = init_repo();
    let root = repo.path();
    let commit = |script: &str| {
        let status = std::process::Command::new("sh")
            .args(["-c", script])
            .current_dir(root)
            .status()
            .unwrap();
        assert!(status.success(), "{script}");
        git_ok(root, &["add", "--all"]);
        git_ok(root, &["commit", "-q", "-m", script]);
    };
    commit(base);
    git_ok(root, &["checkout", "-q", "-b", "loom/s1"]);
    commit(branch);
    git_ok(root, &["checkout", "-q", "main"]);
    commit(main);
    let (merged, unlisted) = merge_tree_with_messages(root, "main", "loom/s1").unwrap();
    assert!(matches!(merged, TreeMerge::Conflict { .. }), "{merged:?}");
    unlisted
}

const DIRS: &str =
    "mkdir d e; for i in 1 2 3; do seq $i$i 1$i$i > d/p$i; seq 5$i$i 9$i$i > e/q$i; done";

#[test]
fn a_conflict_in_listed_files_is_carried_by_the_paths() {
    for (branch, main) in [
        ("echo s > d/p1", "echo m > d/p1"),
        ("echo s > d/p1", "rm d/p1"),
        ("mv d/p1 s", "mv d/p1 m"),
        ("mv d/p1 s", "rm d/p1"),
        ("echo s > new", "echo m > new"),
        // git suggests a place for the added file, which it lists
        ("echo s > d/new", "mv d moved"),
    ] {
        assert!(!unlisted_conflict(DIRS, branch, main), "{branch} / {main}");
    }
}

#[test]
fn a_directory_rename_git_could_not_follow_is_no_listed_conflict() {
    for (branch, main) in [
        // one directory split in two
        ("echo s > d/new", "mkdir x y; mv d/p1 x; mv d/p2 y; rm d/p3"),
        // two directories merged, each with a new file of the same name
        ("echo s > d/new; echo t > e/new", "mkdir x; mv d/* e/* x"),
    ] {
        assert!(unlisted_conflict(DIRS, branch, main), "{branch} / {main}");
    }
}
