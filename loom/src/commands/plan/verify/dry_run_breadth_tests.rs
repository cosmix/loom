//! Tests for the breadth check: what is observed of one command, which runs are
//! compared, and the warning's way into the dry run's report. The threshold,
//! runner and directory contracts are in `dry_run_breadth_contract_tests.rs`.

use std::path::Path;
use std::time::Duration;

use super::*;
use crate::commands::plan::verify::dry_run::run_dry_run_with;
use crate::commands::plan::verify::should_fail;
use crate::models::stage::CommandConfinement;
use crate::plan_check::report::verify_text;
use crate::test_git::TestRepo;

fn command(root: &Path, working_dir: &str, text: &str) -> DryCommand {
    DryCommand {
        stage_id: "a".to_string(),
        field: "acceptance",
        index: 0,
        command: text.to_string(),
        dir: root.join(working_dir),
        timeout: Duration::from_secs(1),
        tree_root: root.to_path_buf(),
        confinement: CommandConfinement::Inherit,
    }
}

fn cargo_output(tests: u64) -> String {
    format!(
        "running {tests} tests\n\ntest result: ok. {tests} passed; 0 failed; 0 ignored; \
         0 measured; 0 filtered out\n"
    )
}

fn ran(exit: i32, stdout: String) -> CriterionResult {
    let success = exit == 0;
    CriterionResult::new(
        String::new(),
        success,
        stdout,
        String::new(),
        Some(exit),
        Duration::ZERO,
        false,
    )
}

fn observed_in(root: &Path, working_dir: &str, text: &str) -> Option<TestRun> {
    let command = command(root, working_dir, text);
    observe(&command, StageType::Standard, &ran(0, String::new()))
}

/// A repository whose directories hold a `package.json` with the given test script.
fn packages(scripts: &[(&str, &str)]) -> TestRepo {
    let repo = TestRepo::new();
    for (dir, script) in scripts {
        let manifest = format!(r#"{{"scripts":{{"test":"{script}"}}}}"#);
        std::fs::create_dir_all(repo.path().join(dir)).unwrap();
        std::fs::write(repo.path().join(dir).join("package.json"), manifest).unwrap();
    }
    repo
}

fn run_of(stage_type: StageType, full: bool, executed: u64) -> TestRun {
    TestRun {
        stage_id: format!("{stage_type:?}"),
        stage_type,
        index: 0,
        adapter: "cargo-test",
        dir: PathBuf::from("loom"),
        full,
        executed: Some(executed),
    }
}

#[test]
fn threshold_edges_and_the_smallest_suite() {
    let compared = |suite, standard| {
        broad_runs(&[
            run_of(StageType::IntegrationVerify, true, suite),
            run_of(StageType::Standard, false, standard),
        ])
        .len()
    };
    assert_eq!(compared(200, 98), 0, "49% of the suite");
    assert_eq!(compared(200, 100), 1, "50% of the suite");
    assert_eq!(compared(199, 199), 0, "a suite under 200 tests");
    assert_eq!(compared(200, 200), 1, "a suite of 200 tests");
}

#[test]
fn the_largest_suite_wins_and_only_standard_runs_are_reported() {
    let runs = [
        run_of(StageType::IntegrationVerify, true, 300),
        run_of(StageType::IntegrationVerify, true, 1000),
        run_of(StageType::Standard, false, 400),
        run_of(StageType::Knowledge, false, 900),
        run_of(StageType::KnowledgeDistill, false, 900),
    ];
    let warnings = broad_runs(&runs);
    assert!(warnings.is_empty(), "400 of the larger suite: {warnings:?}");
}

#[test]
fn only_a_whole_output_is_counted_and_a_red_run_is_no_suite() {
    let tmp = tempfile::tempdir().unwrap();
    let command = command(tmp.path(), ".", "cargo test");
    let executed = |stage_type, result: &CriterionResult| {
        let run = observe(&command, stage_type, result).expect("cargo test is observed");
        run.executed
    };
    let green = ran(0, cargo_output(300));
    assert_eq!(executed(StageType::IntegrationVerify, &green), Some(300));
    let red = ran(101, cargo_output(300));
    assert_eq!(executed(StageType::IntegrationVerify, &red), None);
    assert_eq!(executed(StageType::Standard, &red), Some(300));
    let mut timed_out = green.clone();
    timed_out.timed_out = true;
    assert_eq!(executed(StageType::Standard, &timed_out), None);
    let mut cut = green;
    cut.output_complete = false;
    assert_eq!(executed(StageType::Standard, &cut), None);
}

#[test]
fn only_acceptance_commands_are_observed() {
    let tmp = tempfile::tempdir().unwrap();
    let mut command = command(tmp.path(), ".", "cargo test");
    command.field = "after_stage";
    let result = ran(0, cargo_output(300));
    assert_eq!(observe(&command, StageType::Standard, &result), None);
}

#[test]
fn a_cargo_manifest_path_and_a_cd_name_the_same_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = |working_dir, text| {
        let run = observed_in(tmp.path(), working_dir, text).expect(text);
        run.dir
    };
    let plain = dir("loom", "cargo test");
    assert_eq!(
        dir(".", "cargo test --manifest-path loom/Cargo.toml"),
        plain
    );
    assert_eq!(
        dir(".", "cargo test --manifest-path=loom/Cargo.toml"),
        plain
    );
    assert_eq!(dir(".", "cd loom && cargo test"), plain);
    assert_eq!(dir("loom", "cargo test --manifest-path Cargo.toml"), plain);
    assert_ne!(dir(".", "cargo test"), plain);
}

#[test]
fn a_scoped_or_build_only_cargo_run_is_not_the_whole_suite() {
    let tmp = tempfile::tempdir().unwrap();
    let full = |text| observed_in(tmp.path(), ".", text).expect(text).full;
    assert!(full("cargo test --all-targets"));
    for text in [
        "cargo test -p core",
        "cargo test -pcore",
        "cargo test -p=core",
        "cargo test --package core",
        "cargo test --no-run",
    ] {
        assert!(!full(text), "{text}");
    }
}

#[test]
fn a_package_script_runs_in_the_directory_of_its_package() {
    let repo = packages(&[("a", "vitest run"), ("b", "vitest run")]);
    let dir = |working_dir, text| {
        let run = observed_in(repo.path(), working_dir, text).expect(text);
        assert_eq!(run.adapter, "vitest", "{text}");
        run.dir
    };
    let a = dir(".", "cd a && bun run test");
    assert_ne!(a, dir(".", "cd b && bun run test"));
    assert_eq!(a, dir("a", "bun run test"));
    assert_eq!(a, dir(".", "cd a && bun run test src/x"));

    let nested = packages(&[("a", "cd sub && vitest run")]);
    let run = observed_in(nested.path(), ".", "cd a && bun run test").expect("nested cd");
    assert_eq!(run.dir, nested.path().join("a/sub"));
}

#[test]
fn an_ambiguous_or_reconfigured_command_is_not_observed() {
    let repo = packages(&[("a", "vitest run"), ("b", "vitest run")]);
    for text in [
        "cd a && bun run test && cd ../b && bun run test",
        "vitest run --config other.ts",
        "vitest run --config=other.ts",
        "vitest run -c other.ts",
        "cargo nextest run --config-file ci.toml",
    ] {
        assert_eq!(observed_in(repo.path(), ".", text), None, "{text}");
    }
}

const BROAD_PLAN: &str = r#"# PLAN: Breadth Fixture

---

<!-- loom METADATA -->

```yaml
loom:
  version: 1
  stages:
    - id: wide
      name: "wide"
      stage_type: standard
      working_dir: "."
      dependencies: []
      summary: "Stage wide."
      description: "Stage wide."
      acceptance:
        - "cargo test --lib"
    - id: verify
      name: "verify"
      stage_type: integration-verify
      working_dir: "."
      dependencies: ["wide"]
      summary: "Stage verify."
      description: "Stage verify."
      acceptance:
        - "cargo test --all-targets"
```

<!-- END loom METADATA -->
"#;

#[test]
fn a_broad_standard_criterion_warns_and_fails_a_strict_verify() {
    let repo = TestRepo::new();
    let path = repo.path().canonicalize().unwrap().join("PLAN.md");
    repo.commit_file("PLAN.md", BROAD_PLAN, "plan");
    let mut report = verify_text(None, &path, BROAD_PLAN);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    let before = report.warnings.total();

    run_dry_run_with(&path, &mut report, &mut |command: &DryCommand| {
        // The standard run is red, so no other dry-run warning is raised.
        let result = match command.command.as_str() {
            "cargo test --lib" => ran(101, cargo_output(600)),
            _ => ran(0, cargo_output(1000)),
        };
        Ok((result, Vec::new()))
    })
    .unwrap();

    assert_eq!(report.warnings.total(), before + 1);
    assert!(
        report.warnings.baseline.iter().any(|warning| warning
            .starts_with("dry run: stage `wide` acceptance #1 ran 600 of the 1000 tests")),
        "{:?}",
        report.warnings.baseline
    );
    assert!(report.errors.is_empty(), "{:?}", report.errors);
    assert!(should_fail(0, report.warnings.total(), true));
}
