//! Contract `cached-pass-vouches-the-same-files-as-a-fresh-run`: a certified
//! pass-cache hit carries the test names the original run's adapter read, so
//! the gate vouches for exactly the tests a fresh run of the same selection
//! vouches for. A hit that returns `passed: None` vouches for no file.

use std::collections::BTreeSet;
use std::path::Path;

use anyhow::Result;
use tempfile::TempDir;

use super::runs::{Run, Selection, Site};
use crate::testrun::{registry, TestRunnerAdapter, TestTarget};
use crate::verify::criteria::{CachedRun, ProbeRun, ProbeRunner};

/// The stdout of a cargo-test run of two passing tests.
const TWO_OK: &str = "running 2 tests\n\
    test a::t1 ... ok\n\
    test a::t2 ... ok\n\n\
    test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n";

/// What a certified cache hit keeps: only an output tail, here the trailing
/// `running 0 tests` block of another test binary, so no name can be parsed
/// from it and the names must come from the record.
const KEPT_TAIL: &str = "running 0 tests\n\n\
    test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n";

fn cargo() -> &'static dyn TestRunnerAdapter {
    registry::by_name("cargo-test").expect("cargo-test adapter")
}

fn both_names() -> Vec<String> {
    vec!["a::t1".to_string(), "a::t2".to_string()]
}

/// Answers every command with a fresh, uncached run printing `TWO_OK`.
struct Fresh;

impl ProbeRunner for Fresh {
    fn run(&self, _command: &str, _package_dir: &Path) -> Result<ProbeRun> {
        Ok(ProbeRun::finished(TWO_OK, "", Some(0)))
    }
}

/// Answers every command with the certified cache hit of the same run: its
/// record counted two tests and named both.
struct Cached;

impl ProbeRunner for Cached {
    fn run(&self, _command: &str, _package_dir: &Path) -> Result<ProbeRun> {
        Ok(ProbeRun {
            cached: Some(CachedRun {
                tests_executed: Some(2),
                passed: Some(both_names()),
            }),
            ..ProbeRun::finished(KEPT_TAIL, "", Some(0))
        })
    }
}

/// A one-package cargo checkout whose lib holds module `a`, so a selection of
/// `a::t1` and `a::t2` is scoped to `--lib` and its passes can vouch.
fn scoped_checkout() -> TempDir {
    let root = TempDir::new().expect("checkout root");
    let manifest = "[package]\nname = \"fx\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";
    for (path, text) in [
        ("Cargo.toml", manifest),
        ("src/lib.rs", "mod a;\n"),
        ("src/a.rs", ""),
    ] {
        let path = root.path().join(path);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("create dir");
        std::fs::write(path, text).expect("write fixture file");
    }
    root
}

fn targets() -> Vec<TestTarget> {
    both_names()
        .into_iter()
        .map(|name| TestTarget {
            file: "src/a.rs".to_string(),
            name: Some(name),
        })
        .collect()
}

/// The names one run of the selection judged passed.
fn judged_names(root: &Path, runner: &dyn ProbeRunner) -> Option<Vec<String>> {
    let site = Site {
        root,
        runner,
        place: "the contract fixture",
    };
    match site.run_selection(Path::new(""), cargo(), &targets()) {
        Run::Passed { passed, .. } => passed,
        Run::Inconclusive(why) => panic!("expected a pass, got inconclusive: {why}"),
        Run::Failed(failure) => panic!("expected a pass, got a failure: {}", failure.output),
    }
}

/// The tests a selection run vouches for.
fn vouched(root: &Path, runner: &dyn ProbeRunner) -> BTreeSet<String> {
    let mut selection = Selection::new(root, runner, BTreeSet::new());
    selection.run_group(Path::new(""), cargo(), &targets());
    assert!(selection.failed.is_empty(), "the selection must not fail");
    selection
        .passed
        .into_iter()
        .map(|(_, _, name)| name)
        .collect()
}

#[test]
fn cached_pass_vouches_the_same_files_as_a_fresh_run() {
    let root = scoped_checkout();

    let fresh = judged_names(root.path(), &Fresh);
    let cached = judged_names(root.path(), &Cached);
    assert_eq!(fresh, Some(both_names()), "a fresh run names its passes");
    assert_eq!(
        cached, fresh,
        "a certified cache hit must carry the names the original run's adapter read"
    );

    let fresh_vouched = vouched(root.path(), &Fresh);
    let cached_vouched = vouched(root.path(), &Cached);
    let expected: BTreeSet<String> = both_names().into_iter().collect();
    assert_eq!(
        fresh_vouched, expected,
        "a fresh run vouches for both tests"
    );
    assert_eq!(
        cached_vouched, fresh_vouched,
        "a cached witness must vouch for exactly what a fresh run vouches for"
    );
}
