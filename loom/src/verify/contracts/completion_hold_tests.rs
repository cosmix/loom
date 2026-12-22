//! Tests for the decision to hold a contract: over a runner that counts its
//! runs and gives every command one identity, and over the real criteria
//! runner with shell contracts that write a line to a file outside the
//! worktree when they run.

use std::cell::Cell;
use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::super::tests::{fixture_with, Fixture, ONE_PASS};
use super::super::{findings_holding, run, run_holding};
use super::*;
use crate::models::stage::CommandConfinement;
use crate::verify::contracts::store::{load_freeze, write_freeze};
use crate::verify::contracts::test_support::{
    write_files, CONTRACT_CONTENT, CONTRACT_FILE, CONTRACT_ID,
};
use crate::verify::criteria::ProbeRun;

type Digests = Option<(Option<String>, Option<String>)>;

/// Passes every contract, counting the runs, and answers `identity`.
struct Counting {
    runs: Cell<usize>,
    identity: Digests,
}

impl Counting {
    fn with(identity: Digests) -> Self {
        Self {
            runs: Cell::new(0),
            identity,
        }
    }

    fn known(contract: &str) -> Self {
        Self::with(Some((Some(contract.to_string()), Some("exec".to_string()))))
    }
}

impl ProbeRunner for Counting {
    fn run(&self, _command: &str, _package_dir: &Path) -> Result<ProbeRun> {
        self.runs.set(self.runs.get() + 1);
        Ok(ProbeRun::finished(ONE_PASS, "", Some(0)))
    }

    fn identity(&self, _command: &str, _package_dir: &Path) -> Digests {
        self.identity.clone()
    }
}

fn check(fx: &Fixture, runner: &Counting, rule: HoldRule<'_>) -> HoldingCheck {
    let place = (fx.worktree.as_path(), fx.worktree.as_path());
    findings_holding(&fx.stage, &fx.work_dir, place, runner, &[], rule).unwrap()
}

/// Holds whatever has a definition, as a record of a pass under it would.
fn hold_defined(id: &str, _command: &str, identity: &ContractIdentity) -> Option<String> {
    identity.definition.as_ref().map(|_| format!("held {id}"))
}

fn hold_nothing(_: &str, _: &str, _: &ContractIdentity) -> Option<String> {
    None
}

#[test]
fn a_held_contract_runs_no_command_and_still_reports_drift() {
    let fx = fixture_with(Vec::new());
    fs::write(
        fx.worktree.join(CONTRACT_FILE),
        "#[test]\nfn rejects_x() {}\n",
    )
    .unwrap();
    let runner = Counting::known("probe");

    let found = check(&fx, &runner, &hold_defined);

    assert_eq!(found.check.drift.len(), 1, "{:?}", found.check);
    assert!(found.check.drift[0].contains(CONTRACT_FILE));
    assert_eq!(found.held[CONTRACT_ID], format!("held {CONTRACT_ID}"));
    assert!(found.check.contracts.is_empty(), "{:?}", found.check);
    assert!(found.identities.contains_key(CONTRACT_ID));
    assert_eq!(runner.runs.get(), 0);
}

fn definition(fx: &Fixture, probe: &str) -> String {
    let found = check(fx, &Counting::known(probe), &hold_nothing);
    let identity = &found.identities[CONTRACT_ID];
    assert_eq!(identity.execution.as_deref(), Some("exec"));
    identity.definition.clone().expect("a definition")
}

#[test]
fn the_definition_digest_moves_with_the_spec_the_command_and_the_freeze() {
    let mut fx = fixture_with(Vec::new());
    let first = definition(&fx, "probe");
    assert_eq!(definition(&fx, "probe"), first, "the same inputs");
    assert_ne!(definition(&fx, "other"), first, "another command");

    let test = fx.stage.contracts[0]
        .test
        .replace("tests::another".to_string());
    assert_ne!(definition(&fx, "probe"), first, "another test");
    fx.stage.contracts[0].test = test;
    assert_eq!(definition(&fx, "probe"), first, "the first test again");

    let mut record = load_freeze(&fx.work_dir, "s1").unwrap().unwrap();
    record.frozen_at += chrono::Duration::hours(1);
    fs::remove_dir_all(fx.work_dir.join("contracts").join("s1")).unwrap();
    let files = [(CONTRACT_FILE.to_string(), CONTRACT_CONTENT.to_vec())];
    write_freeze(&fx.work_dir, &record, &files).unwrap();
    assert_ne!(definition(&fx, "probe"), first, "another freeze");
}

/// A frozen stage of unconfined commands whose one contract, which no adapter
/// recognises, is the shell command `test`.
fn shell_fixture(test: &str) -> Fixture {
    let mut fx = fixture_with(Vec::new());
    fs::remove_file(fx.worktree.join("Cargo.toml")).unwrap();
    fx.stage.sandbox.command_confinement = Some(CommandConfinement::Inherit);
    fx.stage.contracts[0].runner = None;
    fx.stage.contracts[0].test = Some(test.to_string());
    fx
}

fn holding(fx: &Fixture, rule: HoldRule<'_>) -> HoldingCheck {
    let root = &fx.worktree;
    run_holding(&fx.stage, &fx.work_dir, root, root, None, rule).unwrap()
}

fn lines(marker: &Path) -> usize {
    fs::read_to_string(marker).map_or(0, |text| text.lines().count())
}

#[test]
fn a_contract_the_pass_cache_refuses_is_still_held() {
    let outside = TempDir::new().unwrap();
    let marker = outside.path().join("marker");
    let write = format!("echo ran >> {}", marker.display());
    for command in [format!("test -n \"$HOME\" && {write}"), write] {
        let _ = fs::remove_file(&marker);
        let fx = shell_fixture(&command);
        let first = holding(&fx, &hold_nothing);
        assert!(first.check.passed(), "{:?}", first.check);
        assert_eq!(lines(&marker), 1);
        let recorded = first.identities[CONTRACT_ID].clone();
        assert!(recorded.definition.is_some(), "{command}: {recorded:?}");

        let rule = |_: &str, resolved: &str, identity: &ContractIdentity| {
            (*identity == recorded).then(|| resolved.to_string())
        };
        let second = holding(&fx, &rule);

        assert_eq!(second.held[CONTRACT_ID], command);
        assert_eq!(lines(&marker), 1, "a held contract runs no command");
    }
}

#[test]
fn a_contract_without_an_identity_is_never_held() {
    let fx = fixture_with(Vec::new());
    for identity in [None, Some((None, Some("exec".to_string())))] {
        let runner = Counting::with(identity);
        let found = check(&fx, &runner, &hold_defined);

        assert!(found.held.is_empty(), "{:?}", found.held);
        assert_eq!(found.check.contracts.len(), 1);
        assert_eq!(found.identities[CONTRACT_ID].definition, None);
        assert_eq!(runner.runs.get(), 1);
    }
}

#[test]
fn a_contract_with_collection_problems_is_never_held() {
    let mut fx = fixture_with(Vec::new());
    write_files(
        &fx.worktree,
        &[
            (
                "src/lib.rs",
                "#[path = \"elsewhere.rs\"]\nmod contract_tests;\n",
            ),
            ("src/contract_tests.rs", "#[test]\nfn rejects_x() {}\n"),
        ],
    );
    fx.stage.contracts[0].file = "src/contract_tests.rs".to_string();
    fx.stage.contracts[0].test = Some("contract_tests::rejects_x".to_string());

    let found = check(&fx, &Counting::known("probe"), &hold_defined);

    assert!(found.held.is_empty(), "{:?}", found.held);
    let failures = &found.check.contracts[0].failures;
    assert!(failures[0].contains("#[path]"), "{failures:?}");
}

#[test]
fn run_holds_nothing() {
    let outside = TempDir::new().unwrap();
    let marker = outside.path().join("marker");
    let fx = shell_fixture(&format!("echo ran >> {}", marker.display()));
    let held = holding(&fx, &hold_defined);
    assert_eq!(held.held.len(), 1);
    assert_eq!(lines(&marker), 0);

    let root = &fx.worktree;
    let found = run(&fx.stage, &fx.work_dir, root, root, &[], None).unwrap();

    assert!(found.passed(), "{found:?}");
    assert_eq!(found.contracts.len(), 1);
    assert_eq!(lines(&marker), 1);
}
