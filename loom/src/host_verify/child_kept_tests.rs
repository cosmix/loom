//! The last phase's decision (`last_phase`) and which criteria are
//! test-runner criteria (`is_test_runner`).

use std::collections::BTreeSet;
use std::fs;

use super::*;
use crate::host_verify::kept::{KeptPass, TreeFiles};
use crate::models::stage::TruthCheck;

const ALPHA: &str = "src/alpha.rs";

fn digest(contract: &str, execution: &str) -> Option<CriterionDigest> {
    Some(CriterionDigest {
        contract: contract.to_string(),
        execution: Some(execution.to_string()),
    })
}

fn files(entries: &[(&str, &str)]) -> TreeFiles {
    entries
        .iter()
        .map(|(path, value)| (path.to_string(), value.to_string()))
        .collect()
}

/// Criteria 0 and 1 are kept test-runner criteria and 2 a kept criterion
/// that is not, which phase two already ran. Every pass ran on t1, where
/// `src/alpha.rs` was `h1`; now it is `h2`.
fn state(now: TreeFiles) -> KeptRun {
    let binding = KeptBinding {
        session_id: "s1".to_string(),
        policy: "p1".to_string(),
        base: "b1".to_string(),
    };
    let digests = vec![digest("c0", "e0"), digest("c1", "e1"), digest("c2", "e2")];
    let passes = (0..3)
        .map(|index| {
            let digest = digests[index].clone().expect("a digest");
            let tree = "t1".to_string();
            (index, KeptPass { digest, tree })
        })
        .collect();
    let then = files(&[(ALPHA, "100644:h1")]);
    let stored = KeptPasses {
        binding: binding.clone(),
        passes,
        trees: [("t1".to_string(), then)].into(),
    };
    KeptRun {
        ledger: Ledger {
            binding,
            now: ChangeSet {
                id: "t2".to_string(),
                files: now,
            },
            digests,
        },
        stored: Some(stored),
        test_runner: vec![true, true, false],
        config: CriteriaConfig::default(),
        pending: [0, 1].into(),
    }
}

fn fixed() -> TreeFiles {
    files(&[(ALPHA, "100644:h2")])
}

fn paths(paths: &[&str]) -> BTreeSet<String> {
    paths.iter().map(|path| path.to_string()).collect()
}

fn decision(rerun: &[usize], vouched: &[usize]) -> LastPhase {
    LastPhase {
        rerun: rerun.iter().copied().collect(),
        vouched: vouched.iter().copied().collect(),
    }
}

#[test]
fn a_vouched_fix_reruns_no_kept_test_criterion() {
    let run = state(fixed());
    let vouched = paths(&[ALPHA]);
    assert_eq!(last_phase(&run, Some(&vouched)), decision(&[], &[0, 1]));
}

#[test]
fn an_inconclusive_gate_reruns_every_kept_test_criterion() {
    let run = state(fixed());
    assert_eq!(last_phase(&run, None), decision(&[0, 1], &[]));
}

#[test]
fn an_unvouched_second_drift_path_reruns_every_kept_test_criterion() {
    let run = state(files(&[(ALPHA, "100644:h2"), ("src/beta.rs", "100644:h3")]));
    let vouched = paths(&[ALPHA]);
    assert_eq!(last_phase(&run, Some(&vouched)), decision(&[0, 1], &[]));
}

#[test]
fn a_changed_execution_digest_reruns_its_criterion() {
    let mut run = state(fixed());
    run.ledger.digests[1] = digest("c1", "e1-moved");
    let vouched = paths(&[ALPHA]);
    assert_eq!(last_phase(&run, Some(&vouched)), decision(&[1], &[0]));
}

#[test]
fn no_stored_ledger_reruns_every_pending_criterion() {
    let mut run = state(fixed());
    run.stored = None;
    let vouched = paths(&[ALPHA]);
    assert_eq!(last_phase(&run, Some(&vouched)), decision(&[0, 1], &[]));
}

fn simple(command: &str) -> AcceptanceCriterion {
    AcceptanceCriterion::Simple(command.to_string())
}

fn extended(change: impl FnOnce(&mut TruthCheck)) -> AcceptanceCriterion {
    let mut check = TruthCheck {
        command: "cargo test --lib a::".to_string(),
        stdout_contains: Vec::new(),
        stdout_not_contains: Vec::new(),
        stderr_empty: None,
        exit_code: None,
        timeout_secs: None,
        description: None,
    };
    change(&mut check);
    AcceptanceCriterion::Extended(check)
}

const PACKAGE: &str = "[package]\nname = \"p\"\nversion = \"0.1.0\"\n";

/// A temporary directory holding a plain package: the one directory in which
/// a `cargo test --lib` command stays within code the gate's graph binds.
fn package_dir(manifest: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    fs::write(dir.path().join("Cargo.toml"), manifest).expect("write the manifest");
    dir
}

fn test_runner(criterion: &AcceptanceCriterion) -> bool {
    let dir = package_dir(PACKAGE);
    is_test_runner(criterion, dir.path())
}

#[test]
fn a_scoped_cargo_test_is_a_test_runner_criterion() {
    assert!(test_runner(&simple("cargo test --lib a::")));
}

#[test]
fn a_compound_with_a_formatter_is_not() {
    assert!(!test_runner(&simple("cargo fmt --check && cargo test")));
}

#[test]
fn a_feature_flag_is_not() {
    assert!(!test_runner(&simple("cargo test --features slow")));
}

#[test]
fn ignored_tests_are_not() {
    assert!(!test_runner(&simple("cargo test -- --ignored")));
}

#[test]
fn an_environment_prefix_is_not() {
    assert!(!test_runner(&simple("RUN_E2E=1 cargo test")));
}

/// The commands above fail on their missing `--lib` alone; each of these has
/// it and fails on its own option.
#[test]
fn a_lib_command_with_an_option_the_gate_lacks_is_not() {
    assert!(test_runner(&simple("cargo test --lib")));
    for command in [
        "cargo test --lib --features slow",
        "cargo test --lib -- --ignored",
        "cargo test --lib -- --include-ignored",
        "RUN_E2E=1 cargo test --lib",
        "env CI=1 cargo test --lib",
    ] {
        assert!(!test_runner(&simple(command)), "{command}");
    }
}

#[test]
fn an_output_expectation_is_not() {
    let expects = extended(|check| check.stdout_contains = vec!["test result: ok".to_string()]);
    assert!(!test_runner(&expects));
    let timed = extended(|check| check.timeout_secs = Some(60));
    assert!(test_runner(&timed), "a timeout alone does not disqualify");
}

/// A run that expects the output to be free of a word or of stderr reads what
/// the gate's command prints, which is not what the criterion's run printed.
#[test]
fn an_output_prohibition_is_not() {
    let forbids = extended(|check| check.stdout_not_contains = vec!["warning".to_string()]);
    assert!(!test_runner(&forbids));
    let quiet = extended(|check| check.stderr_empty = Some(true));
    assert!(!test_runner(&quiet));
    let noisy_ok = extended(|check| check.stderr_empty = Some(false));
    assert!(test_runner(&noisy_ok), "stderr_empty false expects nothing");
}

#[test]
fn a_nonzero_exit_code_is_not() {
    assert!(!test_runner(&extended(|check| check.exit_code = Some(1))));
    assert!(test_runner(&extended(|check| check.exit_code = Some(0))));
}

#[test]
fn a_command_no_adapter_recognises_is_not() {
    assert!(!test_runner(&simple("sh run.sh")));
}

#[test]
fn a_shell_expansion_is_not() {
    assert!(!test_runner(&simple("cargo test $FLAGS")));
}

/// `sh` may be bash, which brace-expands, tilde-expands and globs a word the
/// gate's command would pass through untouched.
#[test]
fn a_brace_tilde_or_glob_expansion_is_not() {
    for command in [
        "cargo test --lib {--release,}",
        "cargo test --lib a::{b,c}",
        "cargo test --lib --manifest-path ~/x/Cargo.toml",
        "cargo test --lib ~",
        "cargo test --lib a::*",
        "cargo test --lib a?::b",
        "cargo test --lib a::[bc]",
    ] {
        assert!(!test_runner(&simple(command)), "{command}");
    }
}

#[test]
fn a_stage_setup_makes_no_criterion_a_test_runner() {
    let dir = package_dir(PACKAGE);
    let mut stage = Stage {
        acceptance: vec![simple("cargo test --lib a::")],
        ..Default::default()
    };
    assert_eq!(test_runner_flags(&stage, Some(dir.path())), [true]);
    stage.setup = vec!["export RUN_E2E=1".to_string()];
    assert_eq!(test_runner_flags(&stage, Some(dir.path())), [false]);
    assert_eq!(test_runner_flags(&stage, None), [false]);
}

/// `cargo test --lib` at a workspace root, in a member or in a package with a
/// path dependency also runs tests of other packages, whose cross-package
/// calls the gate's graph never binds.
#[test]
fn a_cargo_test_that_can_reach_another_package_is_not() {
    let criterion = simple("cargo test --lib a::");
    let workspace = package_dir("[workspace]\nmembers = [\"a\"]\n");
    assert!(!is_test_runner(&criterion, workspace.path()));
    let member = workspace.path().join("a");
    fs::create_dir_all(&member).expect("create the member");
    fs::write(member.join("Cargo.toml"), PACKAGE).expect("write the member");
    assert!(!is_test_runner(&criterion, &member));
    let path_dependent = package_dir(&format!(
        "{PACKAGE}[dev-dependencies]\nsibling = {{ path = \"../sibling\" }}\n"
    ));
    assert!(!is_test_runner(&criterion, path_dependent.path()));
    let plain = package_dir(PACKAGE);
    assert!(is_test_runner(&criterion, plain.path()));
}

/// The directory a `cd` moves to decides: the package is asked there.
#[test]
fn the_directory_of_the_command_decides() {
    let workspace = package_dir("[workspace]\nmembers = [\"pkg\"]\n");
    let pkg = workspace.path().join("pkg");
    fs::create_dir_all(&pkg).expect("create the member");
    fs::write(pkg.join("Cargo.toml"), PACKAGE).expect("write the member");
    let plain = package_dir(PACKAGE);
    fs::create_dir_all(plain.path().join("sub")).expect("create sub");
    let in_sub = simple("cd sub && cargo test --lib");
    assert!(is_test_runner(&in_sub, plain.path()));
    let into_workspace = simple(&format!(
        "cd {} && cargo test --lib",
        workspace.path().display()
    ));
    assert!(!is_test_runner(&into_workspace, plain.path()));
}
