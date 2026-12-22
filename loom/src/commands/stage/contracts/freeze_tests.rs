use super::*;
use crate::models::stage::{AcceptanceCriterion, Stage, TruthCheck};
use crate::testrun::registry;
use crate::verify::contracts::test_support::{
    contract, contract_worktree, liquidmon_contract, pinned, shell_contract_worktree, write_files,
    write_liquidmon, CONTRACT_FILE,
};

fn spec() -> ContractSpec {
    ContractSpec {
        id: "no-follow".to_string(),
        file: "tests/no_follow.rs".to_string(),
        test: Some("no_follow::rejects_symlink".to_string()),
        runner: Some("cargo-test".to_string()),
        cwd: None,
        scenario: "a symlink planted in the path".to_string(),
        rejects: "an open that follows symlinks".to_string(),
    }
}

fn cargo_test() -> Option<&'static dyn TestRunnerAdapter> {
    registry::by_name("cargo-test")
}

fn ran(executed: u64, failed: u64) -> RunSummary {
    RunSummary {
        executed: Some(executed),
        passed: Some(executed - failed),
        failed: Some(failed),
        ..RunSummary::default()
    }
}

#[test]
fn freeze_rejects_passing_contract() {
    assert_eq!(classify(&ran(1, 0), Some(0)), RunOutcome::Passed);
    let error =
        judge_run(&spec(), cargo_test(), ran(1, 0), Some(0), None, false, true).expect_err("green");
    assert!(error.contains("passes before implementation"), "{error}");
}

#[test]
fn freeze_rejects_unselected_contract() {
    let error = judge_run(&spec(), cargo_test(), ran(0, 0), Some(0), None, false, true)
        .expect_err("unselected");
    assert!(error.contains("did not select"), "{error}");
}

#[test]
fn freeze_reports_failing_and_unverified_runs() {
    let report = judge_run(
        &spec(),
        cargo_test(),
        ran(1, 1),
        Some(101),
        None,
        false,
        true,
    )
    .expect("red run");
    assert_eq!(report.outcome, "failed");
    assert_eq!(report.adapter.as_deref(), Some("cargo-test"));
    assert_eq!(report.exit_code, Some(101));

    let report = judge_run(
        &spec(),
        None,
        RunSummary::default(),
        Some(2),
        None,
        false,
        true,
    )
    .expect("exit 2");
    assert_eq!(report.outcome, UNVERIFIED);
    assert!(judge_run(
        &spec(),
        None,
        RunSummary::default(),
        Some(0),
        None,
        false,
        true
    )
    .is_err());
}

#[test]
fn an_unparsed_run_without_an_exit_code_is_refused() {
    let error = judge_run(
        &spec(),
        None,
        RunSummary::default(),
        None,
        None,
        false,
        true,
    )
    .expect_err("a signal-killed run");
    assert!(error.contains("without an exit code"), "{error}");
}

/// What a failed attempt leaves for the operator: a refusal's own
/// problems, not its instructions, else the whole error.
#[test]
fn a_failed_attempt_lists_its_problems_for_the_operator() {
    let problems = vec!["src/lib.rs is neither a contract file".to_string()];
    let error = refuse("s1", problems.clone(), "Revert it, then").unwrap_err();
    assert!(error.to_string().contains("contracts freeze s1` again"));
    assert_eq!(listed_problems(&error), problems);

    let error = anyhow::anyhow!("no merge base").context("cannot find the stage base");
    assert_eq!(
        listed_problems(&error),
        ["cannot find the stage base: no merge base"]
    );
    assert!(refuse("s1", Vec::new(), "unused").is_ok());
}

/// A site whose working directory holds `tests/no_follow.rs` with `source`, and
/// whose acceptance is one `rustfmt --check` over that file.
/// Callers share the environment-test lock because toolchain lookup reads HOME/PATH.
fn site_checking_formatting_of(source: &str) -> (tempfile::TempDir, ContractSite) {
    let temp = tempfile::TempDir::new().unwrap();
    let dir = temp.path().canonicalize().unwrap();
    std::fs::create_dir(dir.join("tests")).unwrap();
    std::fs::write(dir.join("tests/no_follow.rs"), source).unwrap();
    let stage = Stage {
        id: "s1".to_string(),
        acceptance: vec![AcceptanceCriterion::Simple(
            "rustfmt --check tests/no_follow.rs".to_string(),
        )],
        ..Stage::default()
    };
    let site = ContractSite {
        work_dir: dir.join(".loom/work"),
        stage,
        worktree_root: dir.clone(),
        working_dir: dir,
    };
    (temp, site)
}

/// A frozen file cannot change, so the freeze is refused while a contract file
/// fails the stage's own formatter check; the refusal names the check's command,
/// and with it the file.
#[test]
#[serial_test::serial]
fn freeze_refuses_a_contract_file_that_fails_the_formatter_check() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let _env = crate::test_cache_env::CacheEnv::pin();
    let _toolchain = crate::verify::test_support::ToolchainReadRoot::from_runner();
    let (_temp, site) = site_checking_formatting_of("pub fn  add(a:u32,b:u32)->u32{a+b}\n");
    let absolute = site.working_dir.join("tests/no_follow.rs");
    let written = vec![
        "tests/no_follow.rs".to_string(),
        absolute.to_string_lossy().into_owned(),
    ];

    let error = check_formatting(&site, CommandConfinement::Confined, &written, true)
        .expect_err("unformatted");

    let message = error.to_string();
    assert!(message.contains("Contracts not frozen"), "{message}");
    assert!(
        message.contains("`rustfmt --check tests/no_follow.rs`"),
        "{message}"
    );
    assert!(message.contains("contracts freeze s1` again"), "{message}");
    assert_eq!(listed_problems(&error).len(), 1, "{message}");
}

#[test]
#[serial_test::serial]
fn freeze_goes_on_when_the_contract_files_are_formatted() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let _env = crate::test_cache_env::CacheEnv::pin();
    let _toolchain = crate::verify::test_support::ToolchainReadRoot::from_runner();
    let (_temp, site) =
        site_checking_formatting_of("pub fn add(a: u32, b: u32) -> u32 {\n    a + b\n}\n");

    assert!(check_formatting(&site, CommandConfinement::Confined, &[], true).is_ok());
}

/// A formatter check in `after_stage` only, with no formatter in acceptance,
/// still refuses the freeze when it names a file the writer wrote.
#[test]
#[serial_test::serial]
fn freeze_refuses_an_unformatted_writer_file_named_by_an_after_stage_formatter() {
    if !crate::process::sandbox_probe::confined_commands_runnable() {
        return;
    }
    let _env = crate::test_cache_env::CacheEnv::pin();
    let _toolchain = crate::verify::test_support::ToolchainReadRoot::from_runner();
    let (_temp, mut site) = site_checking_formatting_of("pub fn  add(a:u32,b:u32)->u32{a+b}\n");
    site.stage.acceptance.clear();
    site.stage.after_stage = vec![TruthCheck {
        command: "rustfmt --check tests/no_follow.rs".to_string(),
        stdout_contains: Vec::new(),
        stdout_not_contains: Vec::new(),
        stderr_empty: None,
        exit_code: None,
        timeout_secs: None,
        description: None,
        exclusive: false,
    }];
    let absolute = site.working_dir.join("tests/no_follow.rs");
    let written = vec![
        "tests/no_follow.rs".to_string(),
        absolute.to_string_lossy().into_owned(),
    ];

    let error = check_formatting(&site, CommandConfinement::Confined, &written, true)
        .expect_err("the writer's file is unformatted");

    let problems = listed_problems(&error);
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].contains("after_stage criterion `rustfmt --check"),
        "{problems:?}"
    );
    assert!(problems[0].contains("tests/no_follow.rs"), "{problems:?}");
    let unwritten = check_formatting(&site, CommandConfinement::Confined, &[], true);
    assert!(
        unwritten.is_ok(),
        "a failure naming no written file is left to completion"
    );
}

/// A liquidmon-shaped stage over a real repository: `site` plus its git.
struct Liquidmon {
    _temp: tempfile::TempDir,
    site: ContractSite,
    repo: WorktreeGit,
}

fn liquidmon() -> Liquidmon {
    let temp = tempfile::TempDir::new().unwrap();
    let repo_root = temp.path().join("repo");
    let worktree = contract_worktree(&repo_root, "s1");
    write_liquidmon(&worktree);
    let workspace = crate::fs::work_dir::WorkDir::new(&repo_root).unwrap();
    workspace.adopt_existing().unwrap();
    let root = worktree.canonicalize().unwrap();
    let stage = Stage {
        id: "s1".to_string(),
        contracts: vec![liquidmon_contract()],
        ..Stage::default()
    };
    let site = ContractSite {
        work_dir: workspace.root().to_path_buf(),
        stage,
        worktree_root: root.clone(),
        working_dir: root,
    };
    let repo = pinned(&worktree);
    Liquidmon {
        _temp: temp,
        site,
        repo,
    }
}

#[test]
fn liquidmon_scaffold_passes_freeze_check() {
    let fx = liquidmon();
    let base = stage_base(&fx.repo, &fx.site.work_dir).unwrap();

    let edits = check_contract_files(&fx.site, &fx.repo, &base).unwrap();

    assert_eq!(edits.len(), 2);
}

#[test]
fn an_edit_beyond_the_declaration_is_accepted() {
    let fx = liquidmon();
    write_files(
        &fx.site.working_dir,
        &[
            ("src/lib.rs", "mod device_lock;\npub fn helper() {}\n"),
            (
                "src/device_lock/mod.rs",
                "#[cfg(test)]\nmod contract_tests;\npub fn implementation() {}\n",
            ),
        ],
    );
    let base = stage_base(&fx.repo, &fx.site.work_dir).unwrap();

    check_contract_files(&fx.site, &fx.repo, &base).unwrap();
}

#[test]
fn a_missing_contract_file_is_refused() {
    for python in [false, true] {
        let temp = tempfile::tempdir().unwrap();
        let repo_root = temp.path().join("repo");
        let (root, spec) = if python {
            let root = shell_contract_worktree(&repo_root, "s1");
            write_files(&root, &[("pytest.ini", "[pytest]\n")]);
            let spec = ContractSpec {
                file: "tests/test_contract.py".to_string(),
                test: Some("tests/test_contract.py::test_rejects_x".to_string()),
                runner: Some("pytest".to_string()),
                ..contract()
            };
            (root, spec)
        } else {
            let root = contract_worktree(&repo_root, "s1");
            std::fs::remove_file(root.join(CONTRACT_FILE)).unwrap();
            (root, contract())
        };
        let workspace = crate::fs::work_dir::WorkDir::new(&repo_root).unwrap();
        workspace.adopt_existing().unwrap();
        let stage = Stage {
            id: "s1".to_string(),
            contracts: vec![spec.clone()],
            ..Stage::default()
        };
        let repo = pinned(&root);
        let work_dir = workspace.root().to_path_buf();
        let base = stage_base(&repo, &work_dir).unwrap();
        let site = ContractSite::resolved(work_dir, stage, root.clone(), root);

        let error = check_contract_files(&site, &repo, &base).unwrap_err();

        assert!(listed_problems(&error).contains(&format!(
            "contract `{}`: {} does not exist",
            spec.id, spec.file
        )));
    }
}
