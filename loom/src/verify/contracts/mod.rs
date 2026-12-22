//! Behavioural contracts of a v2 `standard` stage (DESIGN D8, D9).
//!
//! A contract session writes the contract tests first and freezes them while
//! they fail; the stage session then implements until they pass. [`store`]
//! keeps the freeze, [`frozen_set`] reads the files a freeze or an accepted
//! contract dispute's re-freeze holds, [`changes`] reads what the contract
//! session changed,
//! [`refusal`] keeps a refused freeze until the daemon files it as a
//! `freeze-refusal` dispute for an adjudicator, [`completion`] checks the frozen contracts when the
//! stage completes, [`drift`] finds frozen files the worktree changed (the completion check and
//! contract-dispute admission both refuse on it), [`run_dir`] resolves where and how a contract runs. The
//! helpers here are what the freeze CLI, the daemon's freeze handler and the
//! completion check share, so the three agree on which adapter runs a contract
//! and which paths a contract session may touch. [`collection`] derives the
//! scaffold that puts a contract file into a test target and proves the
//! frozen file is the one compiled under the contract's test name.

pub mod changes;
pub mod choices;
pub mod collection;
pub mod completion;
#[cfg(test)]
mod dispute_expand_contract_tests;
pub mod drift;
#[cfg(test)]
mod drift_contract_tests;
pub(crate) mod failed_builds;
pub mod format_gate;
pub(crate) mod freeze;
#[cfg(test)]
pub(crate) mod freeze_red_contract_tests;
pub(crate) mod freeze_site;
#[cfg(test)]
mod freeze_unresolved_contract_tests;
#[cfg(test)]
mod freeze_unresolved_guard_tests;
pub(crate) mod frozen_restore;
pub mod frozen_set;
mod record_view;
pub mod refusal;
pub mod run_dir;
#[cfg(test)]
mod run_dir_package_contract_tests;
pub mod site;
mod special_walk;
pub mod store;
#[cfg(test)]
pub(crate) mod test_support;
pub mod trial;
#[cfg(test)]
mod trial_admission_contract_tests;
#[cfg(test)]
mod trial_contract_tests;

use glob::{MatchOptions, Pattern};
use std::path::{Component, Path};

use crate::plan::schema::ContractSpec;
use crate::skills::project::{PackageDetail, ProjectProfile};
use crate::testrun::{registry, TestRunnerAdapter};

/// Outcomes eligible for a freeze. `build_failed` also requires a stage without a base.
pub const RED_OUTCOMES: [&str; 3] = ["failed", freeze::BUILD_FAILED, freeze::UNVERIFIED];

const GLOB_OPTIONS: MatchOptions = MatchOptions {
    case_sensitive: true,
    require_literal_separator: true,
    require_literal_leading_dot: false,
};

/// `path` with `.` components dropped, `/`-joined: the form paths are
/// compared, frozen and reported in.
pub fn normalize(path: &str) -> String {
    Path::new(path)
        .components()
        .filter(|component| !matches!(component, Component::CurDir))
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// Whether `path` (relative to the working directory) matches a `harness` glob.
pub fn harness_matches(path: &str, harness: &[String]) -> bool {
    harness.iter().any(|glob| {
        Pattern::new(glob).is_ok_and(|pattern| pattern.matches_with(path, GLOB_OPTIONS))
    })
}

/// Whether a contract session may change `path` (relative to the working
/// directory): a contract `file` or a `harness` match. A path leaving the
/// working directory never qualifies.
pub fn is_contract_or_harness(path: &str, contracts: &[ContractSpec], harness: &[String]) -> bool {
    store::validate_relative(path).is_ok()
        && (contracts
            .iter()
            .any(|contract| normalize(&contract.file) == path)
            || harness_matches(path, harness))
}

/// Whether the directory `dir` (relative to the working directory, `""` for it)
/// can hold, at any depth, a path [`is_contract_or_harness`] accepts.
pub(crate) fn may_hold_writer_file(
    dir: &Path,
    contracts: &[ContractSpec],
    harness: &[String],
) -> bool {
    let holds_file = |contract: &ContractSpec| {
        let file = normalize(&contract.file);
        Path::new(&file) != dir && Path::new(&file).starts_with(dir)
    };
    contracts.iter().any(holds_file) || harness.iter().any(|glob| may_hold_match(dir, glob))
}

/// Whether a match of `glob` can lie below `dir`: each component of `dir`
/// matches the glob's at the same depth, up to a `**`, and one more is left for
/// the file. A component that is no pattern of its own counts as matching.
fn may_hold_match(dir: &Path, glob: &str) -> bool {
    let mut parts = glob.split('/').filter(|part| !matches!(*part, "" | "."));
    for component in dir.components() {
        let name = component.as_os_str().to_string_lossy();
        match parts.next() {
            None => return false,
            Some("**") => return true,
            Some(part) => {
                let part = Pattern::new(part);
                if part.is_ok_and(|part| !part.matches_with(&name, GLOB_OPTIONS)) {
                    return false;
                }
            }
        }
    }
    parts.next().is_some()
}

/// The adapter that runs `contract`: its `runner` by name, else the runner
/// DESIGN D7 detects for the package owning its `file`. `package_dir` is the
/// stage's working directory, which `file` is relative to.
pub fn resolve_adapter(
    contract: &ContractSpec,
    package_dir: &Path,
) -> Option<&'static dyn TestRunnerAdapter> {
    match contract.runner.as_deref() {
        Some(name) => registry::by_name(name),
        None => {
            let profile = ProjectProfile::discover(package_dir);
            detected_adapter(&profile, package_dir, &contract.file)
        }
    }
}

/// The adapter detection picks for `file` (relative to `package_dir`) in `profile`, which is
/// `ProjectProfile::discover(package_dir)`: what [`resolve_adapter`] answers for a contract
/// without a `runner`. Discovery walks the whole checkout, so a caller resolving many contracts
/// of one package discovers once and passes the profile here.
pub fn detected_adapter(
    profile: &ProjectProfile,
    package_dir: &Path,
    file: &str,
) -> Option<&'static dyn TestRunnerAdapter> {
    detected_runner(profile, package_dir, file).and_then(registry::by_name)
}

fn detected_runner(
    profile: &ProjectProfile,
    package_dir: &Path,
    file: &str,
) -> Option<&'static str> {
    let target = package_dir.canonicalize().ok()?.join(normalize(file));
    let owned = target.strip_prefix(&profile.root).ok()?;
    let packages = profile.package_details();
    owning_package(&packages, owned).and_then(|package| package.runner)
}

/// The innermost package containing `path` (relative to the checkout root).
pub(in crate::verify) fn owning_package<'p>(
    packages: &'p [PackageDetail],
    path: &Path,
) -> Option<&'p PackageDetail> {
    packages
        .iter()
        .filter(|package| path.starts_with(&package.path))
        .max_by_key(|package| package.path.components().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contract(file: &str) -> ContractSpec {
        ContractSpec {
            id: "rejects-x".to_string(),
            file: file.to_string(),
            test: Some("tests::rejects_x".to_string()),
            runner: Some("cargo-test".to_string()),
            cwd: None,
            scenario: "s".to_string(),
            rejects: "r".to_string(),
        }
    }

    #[test]
    fn only_contract_files_and_harness_matches_qualify() {
        let contracts = [contract("./tests/x_contract.rs")];
        let harness = ["tests/fixtures/**".to_string(), "tests/*.json".to_string()];
        assert!(is_contract_or_harness(
            "tests/x_contract.rs",
            &contracts,
            &harness
        ));
        assert!(is_contract_or_harness(
            "tests/fixtures/a/b.txt",
            &contracts,
            &harness
        ));
        assert!(is_contract_or_harness(
            "tests/data.json",
            &contracts,
            &harness
        ));
        assert!(!is_contract_or_harness(
            "tests/sub/data.json",
            &contracts,
            &harness
        ));
        assert!(!is_contract_or_harness("src/lib.rs", &contracts, &harness));
        assert!(!is_contract_or_harness(
            "../tests/fixtures/a",
            &contracts,
            &harness
        ));
    }

    #[test]
    fn only_directories_on_the_way_to_a_writer_file_may_hold_one() {
        let contracts = [contract("./crates/a/x_contract.rs")];
        let harness = ["tests/*/data/**".to_string(), "conf/*.json".to_string()];
        let may_hold = |dir: &str| may_hold_writer_file(Path::new(dir), &contracts, &harness);
        for dir in [
            "",
            "crates",
            "crates/a",
            "tests",
            "tests/x",
            "tests/x/data",
            "tests/x/data/deep/er",
            "conf",
        ] {
            assert!(may_hold(dir), "{dir:?}");
        }
        for dir in [
            "wip",
            "crates/b",
            "crates/a/x_contract.rs",
            "tests/x/other",
            "conf/sub",
        ] {
            assert!(!may_hold(dir), "{dir:?}");
        }
        let anywhere = ["**/*.json".to_string()];
        assert!(may_hold_writer_file(Path::new("wip/deep"), &[], &anywhere));
    }
}
