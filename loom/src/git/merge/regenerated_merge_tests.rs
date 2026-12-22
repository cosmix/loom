//! Merges whose conflict is confined to regenerated paths.

use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

use super::regenerated_store::{record, StoreKey, StoredOutcome};
use super::test_support::{commit_file, git_ok, git_out, init_repo, lock_dir, rev, stage_branch};
use super::{
    merge_stage, merge_tree, regenerate_conflict, MergeGate, MergeResult, Regeneration,
    RegenerationInputs, RegenerationRunner, TreeMerge,
};
use crate::models::stage::CommandConfinement;
use crate::plan::regenerated::write_snapshot;
use crate::plan::schema::{ProvisionEntry, RegeneratedPath};

/// Runs the fixture command with `sh -c` in its working directory.
struct PlainRunner;

impl RegenerationRunner for PlainRunner {
    fn provision(&self, _entry: &ProvisionEntry, _root: &Path) -> Result<(), String> {
        Ok(())
    }

    fn run(&self, command: &str, _tree: &Path, working_dir: &Path) -> Result<(), String> {
        let output = Command::new("sh")
            .args(["-c", command])
            .current_dir(working_dir)
            .output()
            .map_err(|error| error.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(format!(
                "{}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            ))
        }
    }
}

struct Fixture {
    repo: TempDir,
    work: TempDir,
    scratch: TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self {
            repo: init_repo(),
            work: lock_dir(),
            scratch: TempDir::new().unwrap(),
        }
    }

    fn merge(&self) -> MergeResult {
        merge_stage(
            "s1",
            "main",
            self.repo.path(),
            self.work.path(),
            MergeGate::Enforce,
        )
        .unwrap()
    }

    fn regenerate(&self, entries: &[RegeneratedPath]) -> String {
        let inputs = RegenerationInputs {
            repo: self.repo.path(),
            work_dir: self.work.path(),
            scratch_parent: self.scratch.path(),
            target: "refs/heads/main",
            branch: "refs/heads/loom/s1",
            entries,
            provision: &[],
            confinement: CommandConfinement::Confined,
        };
        match regenerate_conflict(&inputs, &PlainRunner) {
            Regeneration::Stored { tree } => tree,
            other => panic!("expected a stored tree, got {other:?}"),
        }
    }
}

fn conflicted_outputs() -> Fixture {
    let fixture = Fixture::new();
    let root = fixture.repo.path();
    // The leading space in b.txt separates the values when cat joins them.
    commit_file(root, "b.txt", " b0", "seed b");
    commit_file(root, "gen/out.txt", "a0 b0", "seed output");
    stage_branch(root, "s1", &[("a.txt", "a1"), ("gen/out.txt", "a1 b0")]);
    commit_file(root, "b.txt", " b1", "update b");
    commit_file(root, "gen/out.txt", "a0 b1", "update output");
    fixture
}

const JSON_A: &str = "{\"a\":1}\n";
const JSON_B: &str = "{\"b\":1}\n";
const JSON_OUTPUT: &str = "{\"a\":1}\n{\"b\":1}\n";

fn conflicted_json() -> Fixture {
    let fixture = Fixture::new();
    let root = fixture.repo.path();
    commit_file(root, "api/a.json", "{\"a\":0}\n", "seed a");
    commit_file(root, "api/b.json", "{\"b\":0}\n", "seed b");
    commit_file(
        root,
        "client/gen.json",
        "{\"a\":0}\n{\"b\":0}\n",
        "seed client",
    );
    stage_branch(
        root,
        "s1",
        &[
            ("api/a.json", JSON_A),
            ("client/gen.json", "{\"a\":1}\n{\"b\":0}\n"),
        ],
    );
    commit_file(root, "api/b.json", JSON_B, "update b");
    commit_file(
        root,
        "client/gen.json",
        "{\"a\":0}\n{\"b\":1}\n",
        "update client",
    );
    fixture
}

fn keyed(fixture: &Fixture) -> (String, String, String) {
    let root = fixture.repo.path();
    let target = rev(root, "refs/heads/main");
    let branch = rev(root, "refs/heads/loom/s1");
    // The revisions supplied to merge-tree are part of the conflict markers.
    let TreeMerge::Conflict { tree, paths } = merge_tree(root, &target, &branch).unwrap() else {
        panic!("expected the fixture to conflict");
    };
    assert_eq!(paths, ["gen/out.txt"]);
    (target, branch, tree)
}

fn record_outcome(fixture: &Fixture, outcome: &StoredOutcome) -> (String, String, String) {
    let tips = keyed(fixture);
    let (target, branch, conflict) = &tips;
    record(
        fixture.work.path(),
        StoreKey {
            target,
            branch,
            conflict,
        },
        outcome,
    )
    .unwrap();
    tips
}

fn tree_with_changes(fixture: &Fixture, files: &[(&str, &str)]) -> String {
    let root = fixture.repo.path();
    git_ok(root, &["checkout", "-b", "expected", "main"]);
    for (path, text) in files {
        commit_file(root, path, text, "expected merge contents");
    }
    let tree = git_out(root, &["rev-parse", "expected^{tree}"]);
    git_ok(root, &["checkout", "main"]);
    git_ok(root, &["branch", "-D", "expected"]);
    tree
}

fn expected_tree(fixture: &Fixture, output: &str) -> String {
    tree_with_changes(fixture, &[("a.txt", "a1"), ("gen/out.txt", output)])
}

fn text_entry() -> RegeneratedPath {
    RegeneratedPath {
        paths: vec!["gen/**".into()],
        command: "cat a.txt b.txt > gen/out.txt".into(),
        working_dir: ".".into(),
    }
}

fn assert_landed(fixture: &Fixture, tree: &str) {
    let result = fixture.merge();
    assert!(
        matches!(result, MergeResult::Success { .. }),
        "expected the stored tree to land, got {result:?}"
    );
    assert_eq!(rev(fixture.repo.path(), "main^{tree}"), tree);
}

fn assert_output_conflict(fixture: &Fixture, target: &str) {
    match fixture.merge() {
        MergeResult::Conflict { conflicting_files } => {
            assert_eq!(conflicting_files, ["gen/out.txt"]);
        }
        other => panic!("expected the generated output conflict, got {other:?}"),
    }
    assert_eq!(rev(fixture.repo.path(), "main"), target);
}

#[test]
fn merge_stage_lands_a_stored_regenerated_tree() {
    let fixture = conflicted_outputs();
    let tree = expected_tree(&fixture, "a1 b1");
    let outcome = StoredOutcome::Resolved { tree: tree.clone() };
    let (target, branch, conflict) = record_outcome(&fixture, &outcome);
    assert_ne!(tree, conflict);

    assert_landed(&fixture, &tree);
    let root = fixture.repo.path();
    let landed = rev(root, "main");
    assert_eq!(
        git_out(root, &["rev-list", "--parents", "-n1", "main"]),
        format!("{landed} {target} {branch}")
    );
    assert_eq!(rev(root, "loom/s1"), branch);
}

#[test]
fn merge_stage_with_a_moved_target_reports_the_conflict() {
    let fixture = conflicted_outputs();
    let outcome = StoredOutcome::Resolved {
        tree: expected_tree(&fixture, "a1 b1"),
    };
    let (old_target, _, _) = record_outcome(&fixture, &outcome);
    let moved = commit_file(fixture.repo.path(), "c.txt", "c", "add c");

    assert_output_conflict(&fixture, &moved);

    // Isolate the target field by recording a stale tip with the current
    // conflict tree. A store keyed by branch and conflict alone would hit.
    let (_, branch, conflict) = keyed(&fixture);
    record(
        fixture.work.path(),
        StoreKey {
            target: &old_target,
            branch: &branch,
            conflict: &conflict,
        },
        &outcome,
    )
    .unwrap();
    assert_output_conflict(&fixture, &moved);
}

#[test]
fn a_stored_failure_leaves_the_conflict() {
    let fixture = conflicted_outputs();
    let (target, _, _) = record_outcome(&fixture, &StoredOutcome::Failed);

    assert_output_conflict(&fixture, &target);
}

#[test]
fn a_stored_tree_missing_from_the_object_store_leaves_the_conflict() {
    let fixture = conflicted_outputs();
    let outcome = StoredOutcome::Resolved {
        tree: "f".repeat(40),
    };
    let (target, _, _) = record_outcome(&fixture, &outcome);

    assert_output_conflict(&fixture, &target);
}

#[test]
fn regenerate_then_merge_lands_the_command_output() {
    let fixture = conflicted_outputs();
    let expected = expected_tree(&fixture, "a1 b1");
    let tree = fixture.regenerate(&[text_entry()]);
    let root = fixture.repo.path();
    assert_eq!(tree, expected);
    assert_eq!(git_out(root, &["status", "--porcelain"]), "");

    assert_landed(&fixture, &tree);
    assert_eq!(git_out(root, &["show", "main:gen/out.txt"]), "a1 b1");
}

#[test]
fn regenerate_then_merge_over_json_inputs() {
    let fixture = conflicted_json();
    let expected = tree_with_changes(
        &fixture,
        &[("api/a.json", JSON_A), ("client/gen.json", JSON_OUTPUT)],
    );
    let tree = fixture.regenerate(&[RegeneratedPath {
        paths: vec!["client/**".into()],
        command: "cat api/a.json api/b.json > client/gen.json".into(),
        working_dir: ".".into(),
    }]);
    assert_eq!(tree, expected);

    assert_landed(&fixture, &tree);
    assert_eq!(
        git_out(fixture.repo.path(), &["show", "main:client/gen.json"]),
        JSON_OUTPUT.trim_end()
    );
}

#[test]
fn a_regenerated_merge_runs_no_command_inside_merge_stage() {
    let fixture = conflicted_outputs();
    let tree = fixture.regenerate(&[text_entry()]);

    // Landing takes no runner. If it executes the current snapshot and lands
    // that output, the resulting tree differs from the precomputed tree.
    let replacement = RegeneratedPath {
        command: "printf 'regenerated again' > gen/out.txt".into(),
        ..text_entry()
    };
    write_snapshot(fixture.work.path(), &[replacement]).unwrap();

    assert_landed(&fixture, &tree);
}
