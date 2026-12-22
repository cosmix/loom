//! [`run_v2`] for an integration-verify stage re-verifies every completed
//! stage's `reachable` checks on the merged tree: a real git repository with
//! no published base layer, so its graph is extracted from scratch.

use super::VerificationChecks;
use crate::fs::stage_store::save_stage;
use crate::models::stage::{Stage, StageStatus, StageType};
use crate::test_git::{git, TestRepo};
use crate::verify::completion::complete_verification_v2::run_v2;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

/// The merged tree: `main` calls `run`; nothing calls `orphan` any more.
const MAIN_RS: &str = "fn main() {\n    run();\n}\n\nfn run() {}\n\nfn orphan() {}\n";

/// Each completed stage and the symbol its `reachable` check names.
const COMPLETED: [(&str, &str); 2] = [("wire-run", "run"), ("wire-orphan", "orphan")];

const IV_STAGE: &str = "integration-verify";

const PLAN_FILE: &str = "PLAN-reachable.md";

/// The merged worktree on `main` with everything committed, plus a `docs`
/// directory standing in for the integration stage's resolved
/// `acceptance_dir`: a graph built from there would find no symbol at all.
fn merged_worktree() -> TempDir {
    let repo = TempDir::new().unwrap();
    let root = repo.path();
    fs::create_dir_all(root.join("src")).unwrap();
    fs::create_dir_all(root.join("docs")).unwrap();
    fs::write(root.join("src/main.rs"), MAIN_RS).unwrap();
    fs::write(root.join("docs/README.md"), "# Docs\n").unwrap();
    TestRepo::builder().no_seed().init_in(root);
    git(root, &["add", "src/main.rs", "docs/README.md"]);
    git(
        root,
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "-q",
            "-m",
            "merged",
        ],
    );
    repo
}

/// A v2 `standard` stage whose one `reachable` check names `symbol`.
fn stage_yaml(id: &str, symbol: &str) -> String {
    format!(
        "    - id: {id}
      name: \"{id}\"
      stage_type: standard
      working_dir: \".\"
      dependencies: []
      units:
        - id: {id}-work
          owns: []
          brief: doc/plans/briefs/reverification/{id}.md
          lane: haiku
      contracts:
        - id: {id}-runs
          file: \"tests/{id}.rs\"
          test: \"runs\"
          runner: cargo-test
          scenario: \"the program starts\"
          rejects: \"a program that never calls {symbol}\"
      reachable:
        - symbol: {symbol}
          from: main
          description: \"{symbol} is wired into main\"
      acceptance:
        - \"cargo test\"
"
    )
}

/// A work directory whose plan holds the completed stages and the
/// integration stage, with each completed stage recorded as `Completed`.
fn work_dir_with_plan() -> TempDir {
    let work = TempDir::new().unwrap();
    let stages: String = COMPLETED
        .iter()
        .map(|&(id, symbol)| stage_yaml(id, symbol))
        .collect();
    let plan = format!(
        "# PLAN: Reachable re-verification

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  stages:
{stages}    - id: {IV_STAGE}
      name: \"Integration\"
      stage_type: integration-verify
      working_dir: \".\"
      dependencies: [\"wire-run\", \"wire-orphan\"]
      acceptance:
        - \"cargo test\"
```

<!-- END loom METADATA -->
"
    );
    let plan_path = work.path().join(PLAN_FILE);
    fs::write(&plan_path, plan).unwrap();
    let config = format!(
        "[plan]\nsource_path = \"{}\"\nplan_id = \"reachable\"\nplan_name = \"Reachable\"\n\
         base_branch = \"main\"\n",
        plan_path.display()
    );
    fs::write(work.path().join("config.toml"), config).unwrap();
    for (id, _) in COMPLETED {
        let stage = Stage {
            id: id.to_string(),
            name: id.to_string(),
            status: StageStatus::Completed,
            plan_version: 2,
            ..Stage::default()
        };
        save_stage(&stage, work.path()).unwrap();
    }
    work
}

/// Verify the integration-verify stage of the plan in `work` against the merged
/// tree at `root`. `daemon_gates` is the daemon's host job, which leaves test
/// integrity and the review gate to the daemon.
fn verify_iv(root: &Path, work: &Path, daemon_gates: bool) -> anyhow::Result<()> {
    let iv = Stage {
        id: IV_STAGE.to_string(),
        name: "Integration".to_string(),
        status: StageStatus::Executing,
        stage_type: StageType::IntegrationVerify,
        plan_version: 2,
        ..Stage::default()
    };
    let acceptance_dir = root.join("docs");
    let checks = VerificationChecks {
        stage: &iv,
        stage_id: IV_STAGE,
        acceptance_dir: Some(acceptance_dir.as_path()),
        worktree_root: Some(root),
        daemon_gates,
        fail_closed: false,
        cache: None,
        expected_policy: None,
        emit: |_, _| {},
        work_dir: work,
    };
    run_v2(&checks, "main", &mut |_, checked| checked)
}

fn failure_of(root: &Path, work: &Path, daemon_gates: bool) -> String {
    let error =
        verify_iv(root, work, daemon_gates).expect_err("an unreachable symbol must fail the stage");
    format!("{error:#}")
}

#[test]
fn aggregated_reachable_reverified_in_iv() {
    let (repo, work) = (merged_worktree(), work_dir_with_plan());
    let message = failure_of(repo.path(), work.path(), false);

    assert!(
        message.contains("stage 'wire-orphan': [reachable 0] orphan is not reachable from main"),
        "{message}"
    );
    assert!(
        message.contains("--field reachable --owner-stage wire-orphan"),
        "{message}"
    );
    assert!(!message.contains("wire-run"), "{message}");
}

#[test]
fn an_amended_reachable_entry_is_what_the_next_verification_runs() {
    let (repo, work) = (merged_worktree(), work_dir_with_plan());
    failure_of(repo.path(), work.path(), true);

    let plan_path = work.path().join(PLAN_FILE);
    let plan = fs::read_to_string(&plan_path).unwrap();
    let amended = plan.replace("- symbol: orphan\n", "- symbol: run\n");
    assert_ne!(amended, plan);
    fs::write(&plan_path, amended).unwrap();

    verify_iv(repo.path(), work.path(), true).unwrap();
}

#[test]
fn a_graph_that_cannot_be_built_fails_every_reachable_entry() {
    let (not_a_repository, work) = (TempDir::new().unwrap(), work_dir_with_plan());

    let message = failure_of(not_a_repository.path(), work.path(), true);

    for owner in ["wire-run", "wire-orphan"] {
        let line = format!("stage '{owner}': [reachable 0] could not be evaluated");
        assert!(message.contains(&line), "missing {line:?}: {message}");
    }
}
