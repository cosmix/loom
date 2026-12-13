//! Impact selection over real git repositories with a published source-graph
//! base layer; an injected runner records commands so no test runner starts.

use super::*;
use crate::context::graph_store::GraphStore;
use crate::context::refresh::{reconcile_source_graph, SourceGraphScope};
use crate::context::store::{ContextStore, CACHE_RELATIVE_DIR};
use crate::test_git::TestRepo;
use crate::verify::criteria::ProbeRun;
use crate::verify::impact_tests::base::NoBaseRunner;
use std::cell::RefCell;
use std::fs;
use tempfile::TempDir;

#[path = "impact_tests/rust_import_tests.rs"]
mod rust_import_tests;

const CARGO_TOML: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\nedition = \"2021\"\n";

/// `add`, with unit tests in `#[path]` and conventional module files.
const LIB: &str = "pub fn add(a: u32, b: u32) -> u32 {\n    a + b\n}\n\n\
                   #[cfg(test)]\n#[path = \"lib_tests.rs\"]\nmod tests;\n\
                   #[cfg(test)]\nmod add_tests;\n";

// Keep calls outside macros so the fixture does not depend on macro-argument edges.
const LIB_TESTS: &str = "use super::*;\n\n#[test]\nfn adds_in_unit() {\n    \
                         let sum = add(1, 1);\n    assert_eq!(sum, 2);\n}\n";

const ADD_TEST: &str = "use crate::add;\n\n#[test]\nfn adds_two() {\n    \
                        let sum = add(1, 2);\n    assert_eq!(sum, 3);\n}\n";

const OTHER_TEST: &str = "#[test]\nfn subtracts() {\n    assert_eq!(5 - 3, 2);\n}\n";

const CARGO_PASS: &str =
    "running 2 tests\ntest add_tests::adds_two ... ok\ntest tests::adds_in_unit ... ok\n\n\
                          test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered \
                          out; finished in 0.00s\n";

/// Records each command with its cwd instead of running it; reports a pass.
#[derive(Default)]
struct Recorder {
    commands: RefCell<Vec<(String, PathBuf)>>,
}

impl ProbeRunner for Recorder {
    fn run(&self, command: &str, package_dir: &Path) -> Result<ProbeRun> {
        let call = (command.to_string(), package_dir.to_path_buf());
        self.commands.borrow_mut().push(call);
        Ok(ProbeRun::finished(CARGO_PASS, "", Some(0)))
    }
}

/// Answers every command with exit 127 and no output, as a shell does for a
/// command it cannot find.
struct NotFound;

impl ProbeRunner for NotFound {
    fn run(&self, _command: &str, _package_dir: &Path) -> Result<ProbeRun> {
        Ok(ProbeRun::finished("", "", Some(127)))
    }
}

/// Select what reaches `changed` in the worktree at `root` with `runner`,
/// judging failures against `accepted` and an unknown base.
fn select(
    root: &Path,
    graph: &WorktreeGraph,
    changed: &[PathBuf],
    runner: &dyn ProbeRunner,
    accepted: AcceptedImpact,
) -> Report {
    let stage = Stage::default();
    let checkout = root.canonicalize().unwrap();
    let check = Check {
        stage: &stage,
        working_dir: root,
        runner,
        base: BaseProbe {
            worktree: &checkout,
            commit: Err("not under test".to_string()),
            runner: &NoBaseRunner,
        },
        accepted,
    };
    run_with(&check, graph, changed).unwrap()
}

pub(super) use crate::test_git::git;

fn write(root: &Path, path: &str, content: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

/// A repository with `manifest` and a crate whose `add` two test files call
/// and one does not, committed, with a base layer published for `HEAD`.
fn repo_with_base(manifest: (&str, &str), extra: Option<(&str, &str)>) -> TempDir {
    let temp = TempDir::new().unwrap();
    let root = temp.path();
    TestRepo::builder().no_seed().init_in(root);
    let files = [
        manifest,
        ("src/lib.rs", LIB),
        ("src/lib_tests.rs", LIB_TESTS),
        ("src/add_tests.rs", ADD_TEST),
        ("tests/other_test.rs", OTHER_TEST),
    ];
    for (path, content) in files.into_iter().chain(extra) {
        write(root, path, content);
    }
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "seed"]);
    let revision = git(root, &["rev-parse", "HEAD"]);
    let store = ContextStore::with_root(root.join(CACHE_RELATIVE_DIR));
    let graph_store = GraphStore::new(store.root(), &root.join(".loom/work"));
    let scope = SourceGraphScope::Base { revision };
    reconcile_source_graph(&store, &graph_store, root, scope).unwrap();
    temp
}

/// Change `add` in the worktree, then select what reaches it.
fn select_after_changing_add(root: &Path, recorder: &Recorder) -> ImpactOutcome {
    write(root, "src/lib.rs", &LIB.replace("a + b", "b + a"));
    let graph = build_for_worktree(root).unwrap();
    assert_eq!(graph.degraded, None);
    assert_eq!(graph.changed, vec![PathBuf::from("src/lib.rs")]);
    select(
        root,
        &graph,
        &graph.changed,
        recorder,
        AcceptedImpact::default(),
    )
    .outcome
}

#[test]
fn impact_selection_runs_reached_tests() {
    let temp = repo_with_base(("Cargo.toml", CARGO_TOML), None);
    let root = temp.path().canonicalize().unwrap();
    let recorder = Recorder::default();

    let outcome = select_after_changing_add(&root, &recorder);

    let graph = build_for_worktree(&root).unwrap();
    let candidates = vouchable(&graph, &root, &graph.changed, &BTreeSet::new());
    assert!(candidates.contains_key("src/lib.rs"));
    assert_eq!(outcome.vouched, Some(candidates.into_keys().collect()));

    let commands = recorder.commands.into_inner();
    assert_eq!(commands.len(), 1, "{commands:?}");
    let (command, package_dir) = &commands[0];
    assert!(
        command.starts_with("cargo test --lib -- --exact "),
        "{command}"
    );
    assert!(command.contains("add_tests::adds_two"), "{command}");
    assert!(command.contains("tests::adds_in_unit"), "{command}");
    assert!(!command.contains("subtracts"), "{command}");
    assert_eq!(package_dir.canonicalize().unwrap(), root);
    assert_eq!(outcome.ran, vec![command.clone()]);
    assert!(outcome.notes.is_empty(), "{:?}", outcome.notes);
}

#[test]
fn impact_selection_skips_unsupported_adapters() {
    let cmake = "cmake_minimum_required(VERSION 3.20)\n";
    let temp = repo_with_base(("CMakeLists.txt", cmake), None);
    let root = temp.path().canonicalize().unwrap();
    let recorder = Recorder::default();

    let outcome = select_after_changing_add(&root, &recorder);

    assert!(recorder.commands.borrow().is_empty());
    assert!(outcome.ran.is_empty());
    let note = format!("ctest cannot select tests by file; {FULL_SUITE}");
    assert_eq!(outcome.notes, vec![note]);
}

const VITEST_MANIFEST: &str = r#"{"devDependencies":{"vitest":"^3.2.0"}}"#;

/// A vitest test file with one named function, so the extractor gives it a node.
const WEB_TEST: &str = "import { test } from \"vitest\";\n\
                        function boom() { throw new Error(\"boom\") }\n\
                        test(\"x\", boom);\n";

/// A committed seed, then an uncommitted `web` package holding `manifest` and
/// one test file; returns the repository and the test file's path.
fn web_repo(manifest: &str) -> (TempDir, PathBuf) {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    TestRepo::builder().no_seed().init_in(&root);
    write(&root, "README.md", "probe\n");
    git(&root, &["add", "."]);
    git(&root, &["commit", "-m", "seed"]);
    write(&root, "web/package.json", manifest);
    write(&root, "web/src/a.test.ts", WEB_TEST);
    (temp, root)
}

/// Select from the changed `web/src/a.test.ts` of the repository at `root`.
fn select_web(root: &Path, runner: &dyn ProbeRunner) -> ImpactOutcome {
    let graph = build_for_worktree(root).unwrap();
    let changed = [PathBuf::from("web/src/a.test.ts")];
    select(root, &graph, &changed, runner, AcceptedImpact::default()).outcome
}

#[test]
fn a_js_package_without_node_modules_is_a_note() {
    let (_temp, root) = web_repo(VITEST_MANIFEST);
    let recorder = Recorder::default();

    let mut outcome = select_web(&root, &recorder);
    // `web_repo` publishes no base layer, so the graph reports itself degraded;
    // that note depends on the environment, not on the selection under test.
    outcome
        .notes
        .retain(|note| !note.starts_with("the source graph is degraded"));

    assert!(recorder.commands.borrow().is_empty());
    assert!(outcome.ran.is_empty());
    let note = format!(
        "`web` has no node_modules in this worktree (a plan `provision` entry installs it); \
         {FULL_SUITE}"
    );
    assert_eq!(outcome.notes, vec![note]);
}

#[test]
fn a_js_package_with_node_modules_in_an_ancestor_runs() {
    let (_temp, root) = web_repo(VITEST_MANIFEST);
    fs::create_dir_all(root.join("node_modules")).unwrap();
    let recorder = Recorder::default();

    select_web(&root, &recorder);

    let commands = recorder.commands.into_inner();
    assert_eq!(commands.len(), 1, "{commands:?}");
    assert!(commands[0].0.contains("vitest run"), "{}", commands[0].0);
}

#[test]
fn a_dependency_free_node_test_package_still_runs() {
    let (_temp, root) = web_repo(r#"{"scripts":{"test":"node --test"}}"#);
    let recorder = Recorder::default();

    select_web(&root, &recorder);

    let commands = recorder.commands.into_inner();
    assert_eq!(commands.len(), 1, "{commands:?}");
    assert!(
        commands[0].0.starts_with("node --test"),
        "{}",
        commands[0].0
    );
}

#[test]
fn exit_127_is_a_note() {
    let temp = repo_with_base(("Cargo.toml", CARGO_TOML), None);
    let root = temp.path().canonicalize().unwrap();
    write(&root, "src/lib.rs", &LIB.replace("a + b", "b + a"));
    let graph = build_for_worktree(&root).unwrap();

    let report = select(
        &root,
        &graph,
        &graph.changed,
        &NotFound,
        AcceptedImpact::default(),
    );
    let outcome = report.outcome;

    assert!(outcome.vouched.is_none());
    assert!(outcome.ran.is_empty(), "{:?}", outcome.ran);
    let notes = outcome.notes.join("\n");
    assert!(notes.contains("could not start (exit 127)"), "{notes}");
    assert!(notes.contains(FULL_SUITE), "{notes}");
}

fn stage(id: &str) -> Stage {
    Stage {
        id: id.to_string(),
        ..Stage::default()
    }
}

/// A repository on `main` with `web/src/a.test.ts` committed, then a `loom/s`
/// branch carrying one more commit that edits it.
fn committed_stage_repo() -> (TempDir, PathBuf) {
    let temp = TempDir::new().unwrap();
    let root = temp.path().canonicalize().unwrap();
    TestRepo::builder().no_seed().init_in(&root);
    write(&root, "web/package.json", VITEST_MANIFEST);
    write(&root, "web/src/a.test.ts", WEB_TEST);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-m", "A"]);
    let work = root.join(".loom/work");
    fs::create_dir_all(&work).unwrap();
    crate::git::worktree::capture_main_identity(&root, &work).unwrap();
    git(&root, &["checkout", "-b", "loom/s"]);
    write(
        &root,
        "web/src/a.test.ts",
        &format!("{WEB_TEST}// edited\n"),
    );
    git(&root, &["commit", "-am", "the stage's commit"]);
    (temp, root)
}

#[test]
fn run_selects_the_committed_stage_diff() {
    let (temp, root) = committed_stage_repo();
    let work = temp.path().join(".loom/work");

    let outcome = run(
        &stage("s"),
        &work,
        &root,
        &CriteriaConfig::default(),
        "main",
    )
    .unwrap();

    assert!(outcome.vouched.is_none());
    assert!(outcome.ran.is_empty(), "{:?}", outcome.ran);
    assert!(
        outcome
            .notes
            .iter()
            .any(|note| note.contains("has no node_modules")),
        "{:?}",
        outcome.notes
    );
}

/// A test that cannot be selected is a note, never a failure: an unresolvable
/// target falls back to the files changed since the published base.
#[test]
fn an_unresolvable_target_is_a_note_not_a_failure() {
    let (temp, root) = committed_stage_repo();
    let work = temp.path().join(".loom/work");

    let outcome = run(
        &stage("s"),
        &work,
        &root,
        &CriteriaConfig::default(),
        "no-such-branch",
    )
    .unwrap();

    assert!(outcome.vouched.is_none());
    assert!(
        outcome.notes.iter().any(|note| note.starts_with(
            "the stage's changes since its merge base with `no-such-branch` could not be listed"
        )),
        "{:?}",
        outcome.notes
    );
}

struct Output<'a> {
    stdout: &'a str,
    cached: bool,
}

impl ProbeRunner for Output<'_> {
    fn run(&self, _command: &str, _dir: &Path) -> Result<ProbeRun> {
        let mut run = ProbeRun::finished(self.stdout, "", Some(0));
        if self.cached {
            run.cached = Some(crate::verify::criteria::CachedRun {
                tests_executed: Some(1),
                passed: None,
            });
        }
        Ok(run)
    }
}

fn selected(root: &Path, paths: &[&str], runner: &dyn ProbeRunner) -> ImpactOutcome {
    let graph = build_for_worktree(root).unwrap();
    let changed = paths.iter().map(PathBuf::from).collect::<Vec<_>>();
    select(root, &graph, &changed, runner, AcceptedImpact::default()).outcome
}

#[test]
fn exit_only_and_zero_tests_vouch_for_nothing() {
    let repo = repo_with_base(("Cargo.toml", CARGO_TOML), None);
    for stdout in ["", "running 0 tests\n"] {
        let runner = Output {
            stdout,
            cached: false,
        };
        assert_eq!(
            selected(repo.path(), &["src/lib.rs"], &runner).vouched,
            None
        );
    }
}

#[test]
fn cached_pass_keeps_only_the_changed_test_file() {
    let repo = repo_with_base(("Cargo.toml", CARGO_TOML), None);
    let runner = Output {
        stdout: CARGO_PASS,
        cached: true,
    };
    let source_only = selected(repo.path(), &["src/lib.rs"], &runner);
    assert_eq!(source_only.vouched, Some(BTreeSet::new()));
    let changed = ["src/lib.rs", "src/lib_tests.rs"];
    let result = selected(repo.path(), &changed, &runner);
    // A cached pass reports no test names, so no changed test file has a witness.
    assert_eq!(result.vouched, Some(BTreeSet::new()));
}

#[test]
fn no_group_vouches_for_nothing() {
    let repo = repo_with_base(("Cargo.toml", CARGO_TOML), Some(("README.md", "demo")));
    let result = selected(repo.path(), &["README.md"], &Recorder::default());
    assert!(result.ran.is_empty());
    assert_eq!(result.vouched, None);
}

#[test]
fn an_undeclared_test_module_invalidates_otherwise_passing_groups() {
    let repo = repo_with_base(
        ("Cargo.toml", CARGO_TOML),
        Some(("src/orphan_tests.rs", OTHER_TEST)),
    );
    let changed = ["src/lib.rs", "src/orphan_tests.rs"];
    let result = selected(repo.path(), &changed, &Recorder::default());
    assert!(!result.ran.is_empty());
    assert!(result
        .notes
        .iter()
        .any(|s| s.contains("libtest path cannot be derived")));
    assert_eq!(result.vouched, None);
}

#[test]
fn a_package_without_a_runner_invalidates_otherwise_passing_groups() {
    let repo = repo_with_base(
        ("Cargo.toml", CARGO_TOML),
        Some(("web/tsconfig.json", "{}")),
    );
    write(repo.path(), "web/src/extra_tests.rs", OTHER_TEST);
    let changed = ["src/lib.rs", "web/src/extra_tests.rs"];
    let result = selected(repo.path(), &changed, &Recorder::default());
    assert!(!result.ran.is_empty());
    assert!(result.notes.iter().any(|s| s.contains("no test runner")));
    assert_eq!(result.vouched, None);
}

#[test]
fn an_unpublished_graph_vouches_for_nothing() {
    let repo = TempDir::new().unwrap();
    let root = repo.path();
    TestRepo::builder().no_seed().init_in(root);
    for (path, content) in [
        ("Cargo.toml", CARGO_TOML),
        ("src/lib.rs", LIB),
        ("src/lib_tests.rs", LIB_TESTS),
        ("src/add_tests.rs", ADD_TEST),
    ] {
        write(root, path, content);
    }
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "seed"]);
    let graph = build_for_worktree(root).unwrap();
    assert!(graph.degraded.is_some());
    let report = select(
        root,
        &graph,
        &["src/lib.rs".into()],
        &Recorder::default(),
        AcceptedImpact::default(),
    );
    assert!(!report.outcome.ran.is_empty());
    assert_eq!(report.outcome.vouched, None);
}

#[test]
fn a_helper_or_ignored_witness_cannot_vouch_for_its_source() {
    let source = (
        "src/extra.rs",
        "pub fn isolated_source_value() -> u32 { 3 }\n",
    );
    let repo = repo_with_base(("Cargo.toml", CARGO_TOML), Some(source));
    let root = repo.path();
    write(root, "src/lib.rs", &format!("mod extra;\n{LIB}"));
    let paths = ["src/lib.rs", "src/extra.rs"];
    for (attributes, line) in [
        ("", ""),
        (
            "#[test]\n#[ignore]\n",
            "test tests::extra_case ... ignored\n",
        ),
    ] {
        write(root, "src/lib_tests.rs", &format!(
            "{LIB_TESTS}\n{attributes}fn extra_case() {{\n    let _ = crate::extra::isolated_source_value();\n}}\n"
        ));
        let graph = build_for_worktree(root).unwrap();
        let candidates = vouchable(&graph, root, &paths.map(PathBuf::from), &BTreeSet::new());
        assert!(candidates.contains_key("src/extra.rs"), "{candidates:?}");
        let stdout = format!("running 2 tests\ntest tests::adds_in_unit ... ok\n{line}");
        let runner = Output {
            stdout: &stdout,
            cached: false,
        };
        let result = selected(root, &paths, &runner);
        assert_eq!(result.vouched, Some(BTreeSet::from(["src/lib.rs".into()])));
    }
}

#[test]
fn a_group_without_pass_names_cannot_borrow_names_from_another_group() {
    let repo = repo_with_base(("Cargo.toml", CARGO_TOML), None);
    let root = repo.path();
    write(
        root,
        "nested/Cargo.toml",
        &CARGO_TOML.replace("demo", "nested"),
    );
    write(root, "nested/.config/nextest.toml", "");
    let lib = LIB
        .replace("add(", "nested_value(")
        .replace("#[cfg(test)]\nmod add_tests;\n", "");
    write(root, "nested/src/lib.rs", &lib);
    write(
        root,
        "nested/src/lib_tests.rs",
        &LIB_TESTS.replace("add(", "nested_value("),
    );
    let graph = build_for_worktree(root).unwrap();
    let changed = ["src/lib.rs", "nested/src/lib.rs"].map(PathBuf::from);
    let candidates = vouchable(&graph, root, &changed, &BTreeSet::new());
    assert_eq!(candidates.len(), 2, "{candidates:?}");
    let stdout = format!("{CARGO_PASS}\nSummary [0.01s] 1 test run: 1 passed, 0 skipped\n");
    let runner = Output {
        stdout: &stdout,
        cached: false,
    };
    let report = select(root, &graph, &changed, &runner, AcceptedImpact::default());
    assert_eq!(report.outcome.ran.len(), 2);
    assert_eq!(
        report.outcome.vouched,
        Some(BTreeSet::from(["src/lib.rs".into()]))
    );
}

const ONE_PASS: &str = "running 1 test\ntest tests::adds_in_unit ... ok\n\n\
                        test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered \
                        out; finished in 0.00s\n";

/// The group passes on `tests::adds_in_unit`; the changed file's own function,
/// `add_tests::adds_two`, is run by the group and not reported.
#[test]
fn a_changed_test_file_whose_functions_the_output_does_not_report_is_not_vouched() {
    let repo = repo_with_base(("Cargo.toml", CARGO_TOML), None);
    let runner = Output {
        stdout: ONE_PASS,
        cached: false,
    };

    let result = selected(repo.path(), &["src/add_tests.rs"], &runner);

    assert!(!result.ran.is_empty());
    assert_eq!(result.vouched, Some(BTreeSet::new()));
}

#[test]
fn a_changed_test_file_whose_function_the_output_reports_is_vouched() {
    let repo = repo_with_base(("Cargo.toml", CARGO_TOML), None);
    let runner = Output {
        stdout: CARGO_PASS,
        cached: false,
    };

    let result = selected(repo.path(), &["src/add_tests.rs"], &runner);

    assert_eq!(
        result.vouched,
        Some(BTreeSet::from(["src/add_tests.rs".to_owned()]))
    );
}
