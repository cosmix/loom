use tempfile::TempDir;

use super::super::regenerated_store::record;
use super::super::test_support::{commit_file, init_repo, lock_dir, rev, stage_branch};
use super::super::tree::merge_tree;
use super::*;

const STAGE: &str = "s1";
const STAGE_BRANCH: &str = "loom/s1";

struct ConflictingMerge {
    repo: TempDir,
    work_dir: TempDir,
    target: String,
    branch: String,
    conflict: TreeMerge,
}

impl ConflictingMerge {
    fn new() -> Self {
        let repo = init_repo();
        let root = repo.path();
        commit_file(root, "api/spec.json", "{\"seed\":true}\n", "seed spec");
        stage_branch(
            root,
            STAGE,
            &[
                ("a.txt", "stage\n"),
                ("api/spec.json", "{\"stage\":true}\n"),
            ],
        );
        commit_file(root, "a.txt", "main\n", "change text on main");
        commit_file(
            root,
            "api/spec.json",
            "{\"main\":true}\n",
            "change spec on main",
        );
        let target = rev(root, "main");
        let branch = rev(root, STAGE_BRANCH);
        let conflict = merge_tree(root, &target, &branch).unwrap();
        assert!(matches!(&conflict, TreeMerge::Conflict { paths, .. } if paths.len() == 2));
        Self {
            repo,
            work_dir: lock_dir(),
            target,
            branch,
            conflict,
        }
    }

    fn tree(&self) -> &str {
        let TreeMerge::Conflict { tree, .. } = &self.conflict else {
            panic!("expected a conflict, got {:?}", self.conflict);
        };
        tree
    }

    fn record(&self, outcome: StoredOutcome) {
        let key = StoreKey {
            target: &self.target,
            branch: &self.branch,
            conflict: self.tree(),
        };
        record(self.work_dir.path(), key, &outcome).unwrap();
    }

    fn resolve(&self, target: &str, branch: &str) -> TreeMerge {
        resolve_conflicts(self.repo.path(), self.work_dir.path(), target, branch).unwrap()
    }
}

#[test]
fn a_stored_tree_resolves_the_exact_conflict() {
    let merge = ConflictingMerge::new();
    let tree = merge.tree().to_owned();
    merge.record(StoredOutcome::Resolved { tree: tree.clone() });
    assert_eq!(
        merge.resolve(&merge.target, &merge.branch),
        TreeMerge::Clean { tree }
    );
}

#[test]
fn a_ref_name_finds_the_entry_stored_for_its_commit_id() {
    let merge = ConflictingMerge::new();
    let tree = merge.tree().to_owned();
    merge.record(StoredOutcome::Resolved { tree: tree.clone() });
    assert_eq!(
        merge.resolve("refs/heads/main", "refs/heads/loom/s1"),
        TreeMerge::Clean { tree }
    );
}

#[test]
fn a_stored_failure_leaves_the_conflict() {
    let merge = ConflictingMerge::new();
    merge.record(StoredOutcome::Failed);
    assert_eq!(merge.resolve(&merge.target, &merge.branch), merge.conflict);
}

#[test]
fn a_stored_tree_missing_from_the_repository_is_ignored() {
    let merge = ConflictingMerge::new();
    merge.record(StoredOutcome::Resolved {
        tree: "f".repeat(40),
    });
    assert_eq!(merge.resolve(&merge.target, &merge.branch), merge.conflict);
}

#[test]
fn a_moved_target_misses() {
    let merge = ConflictingMerge::new();
    merge.record(StoredOutcome::Resolved {
        tree: merge.tree().to_owned(),
    });
    let root = merge.repo.path();
    commit_file(root, "unrelated.txt", "new on main\n", "move target");
    let target = rev(root, "main");
    let conflict = merge_tree(root, &target, &merge.branch).unwrap();
    assert!(matches!(conflict, TreeMerge::Conflict { .. }));
    assert_eq!(merge.resolve(&target, &merge.branch), conflict);
}

#[test]
fn a_clean_merge_is_returned_without_a_lookup() {
    let repo = init_repo();
    let root = repo.path();
    stage_branch(root, STAGE, &[("stage.txt", "stage\n")]);
    let target = rev(root, "main");
    let branch = rev(root, STAGE_BRANCH);
    let TreeMerge::Clean { tree } = merge_tree(root, &target, &branch).unwrap() else {
        panic!("expected a clean merge");
    };
    let work_dir = lock_dir();
    let key = StoreKey {
        target: &target,
        branch: &branch,
        conflict: &tree,
    };
    let target_tree = rev(root, "main^{tree}");
    assert_ne!(target_tree, tree);
    record(
        work_dir.path(),
        key,
        &StoredOutcome::Resolved { tree: target_tree },
    )
    .unwrap();
    assert_eq!(
        resolve_conflicts(root, work_dir.path(), &target, &branch).unwrap(),
        TreeMerge::Clean { tree }
    );
}
