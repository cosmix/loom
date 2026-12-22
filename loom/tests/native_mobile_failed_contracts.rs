//! Contracts for the failed-test names of ctest, dart-test, flutter-test,
//! swift-test and mix-test, and for the reruns narrowed to them.

use std::fs;
use std::path::{Path, PathBuf};

use loom::testrun::registry::by_name;
use loom::testrun::rerun::{narrowed_command, sole_runner_invocation};
use loom::testrun::{RunOutput, TestRunnerAdapter};
use tempfile::TempDir;

/// One recorded run of a test runner.
struct Recorded {
    stdout: String,
    stderr: String,
    exit_code: Option<i32>,
}

impl Recorded {
    fn load(adapter: &str, scenario: &str) -> Self {
        let base = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("src/testrun/fixtures")
            .join(adapter)
            .join("failed");
        let read = |extension: &str| {
            let path: PathBuf = base.join(format!("{scenario}.{extension}"));
            fs::read_to_string(&path).unwrap_or_else(|e| panic!("reading {}: {e}", path.display()))
        };
        let exit_code = read("meta")
            .lines()
            .find_map(|line| line.strip_prefix("exit:"))
            .and_then(|code| code.trim().parse().ok());
        assert!(
            exit_code.is_some(),
            "{adapter}/{scenario} records no exit code"
        );
        Self {
            stdout: read("stdout"),
            stderr: read("stderr"),
            exit_code,
        }
    }

    fn output(&self) -> RunOutput<'_> {
        RunOutput {
            stdout: &self.stdout,
            stderr: &self.stderr,
            exit_code: self.exit_code,
        }
    }

    /// The same run with `stdout` in place of the recorded one, which it must
    /// differ from.
    fn edited(&self, stdout: String) -> Self {
        assert_ne!(stdout, self.stdout, "the edit changed nothing");
        Self {
            stdout,
            stderr: self.stderr.clone(),
            exit_code: self.exit_code,
        }
    }

    /// The same run without the one line of stdout that holds `marker`.
    fn without_line(&self, marker: &str) -> Self {
        let lines = || self.stdout.split_inclusive('\n');
        let holding = lines().filter(|line| line.contains(marker)).count();
        assert_eq!(holding, 1, "lines holding {marker:?}");
        self.edited(lines().filter(|line| !line.contains(marker)).collect())
    }
}

fn adapter(name: &str) -> &'static dyn TestRunnerAdapter {
    by_name(name).unwrap_or_else(|| panic!("no adapter named {name}"))
}

fn failed_tests(name: &str, run: &Recorded) -> Option<Vec<String>> {
    adapter(name).failed_tests(&run.output())
}

fn words(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

/// `command` narrowed to `failed`, read as a criterion that `name`'s adapter
/// runs alone in an empty directory.
fn narrowed(name: &str, command: &str, failed: &[String]) -> Option<String> {
    let dir = TempDir::new().expect("creating a directory");
    let sole = sole_runner_invocation(command, dir.path())
        .unwrap_or_else(|| panic!("{command:?} is not one runner invocation"));
    assert_eq!(sole.adapter.name(), name, "{command:?}");
    narrowed_command(&sole, dir.path(), failed)
}

/// The word after the last `flag` of `argv` narrowed to `failed`.
fn selection(name: &str, argv: &[&str], flag: &str, failed: &[&str]) -> String {
    let argv = adapter(name)
        .failed_only_argv(&words(argv), &words(failed))
        .unwrap_or_else(|| panic!("{name} does not narrow {argv:?} to {failed:?}"));
    let at = argv
        .iter()
        .rposition(|word| word == flag)
        .unwrap_or_else(|| panic!("no {flag} in {argv:?}"));
    argv.get(at + 1)
        .unwrap_or_else(|| panic!("no word after {flag} in {argv:?}"))
        .clone()
}

/// A recorded run, the criterion that is rerun after it, and what the narrowed
/// command must hold.
struct Rerun {
    adapter: &'static str,
    scenario: &'static str,
    failures: usize,
    command: &'static str,
    kept: &'static str,
    selects: &'static [&'static str],
}

const RERUNS: [Rerun; 5] = [
    Rerun {
        adapter: "ctest",
        scenario: "forms-plain",
        failures: 9,
        command: "ctest --test-dir build",
        kept: "--test-dir build",
        selects: &[" -R ", "beta_fails", "never_built", r"q\[2\]"],
    },
    Rerun {
        adapter: "dart-test",
        scenario: "forms-compact",
        failures: 5,
        command: "dart test test/forms_test.dart",
        kept: "test/forms_test.dart",
        selects: &[" --name ", "outer inner deep fails", "times out"],
    },
    Rerun {
        adapter: "flutter-test",
        scenario: "forms-compact",
        failures: 5,
        command: "flutter test test/forms_test.dart",
        kept: "test/forms_test.dart",
        selects: &[" --name ", "outer inner deep fails", "times out"],
    },
    Rerun {
        adapter: "swift-test",
        scenario: "two-failures",
        failures: 3,
        command: "swift test --parallel",
        kept: "--parallel",
        selects: &[" --filter ", "testWrong", "testFails", "testThrows"],
    },
    Rerun {
        adapter: "mix-test",
        scenario: "two-failures",
        failures: 4,
        command: "mix test --trace",
        kept: "--trace",
        selects: &[
            "test/alpha_test.exs:10",
            "test/parser_test.exs:22",
            "test/lexer_test.exs:14",
            "test/quote_test.exs:5",
        ],
    },
];

#[test]
fn failed_tests_of_five_native_runners_rerun_by_name() {
    for case in &RERUNS {
        let run = Recorded::load(case.adapter, case.scenario);
        let failed = failed_tests(case.adapter, &run)
            .unwrap_or_else(|| panic!("{} names no failed test", case.adapter));
        assert_eq!(failed.len(), case.failures, "{}: {failed:?}", case.adapter);

        let rerun = narrowed(case.adapter, case.command, &failed)
            .unwrap_or_else(|| panic!("{:?} is not narrowed", case.command));
        for part in [&[case.kept], case.selects].concat() {
            assert!(rerun.contains(part), "no {part:?} in {rerun:?}");
        }
    }
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself_in_native_runners() {
    assert_eq!(
        selection(
            "ctest",
            &["ctest", "--test-dir", "build"],
            "-R",
            &["x+y", "a|b", "q[2]"]
        ),
        r"^(x\+y|a\|b|q\[2\])$"
    );

    let names = ["pipe a|b fails", "curly {x} {1,2} fails"];
    for (name, program) in [("dart-test", "dart"), ("flutter-test", "flutter")] {
        assert_eq!(
            selection(name, &[program, "test"], "--name", &names),
            r"^(pipe a\|b fails|curly \{x\} \{1,2\} fails)$",
            "{name}"
        );
    }

    assert_eq!(
        selection("swift-test", &["swift", "test"], "--filter", &["M.C.a|b"]),
        r"^(M\.C/a\|b)$"
    );
}

#[test]
fn an_output_that_names_fewer_tests_than_failed_narrows_nothing() {
    // The unedited runs are named, so each `None` below comes from its edit or
    // from its scenario.
    for case in &RERUNS {
        let run = Recorded::load(case.adapter, case.scenario);
        let named = failed_tests(case.adapter, &run).map(|names| names.len());
        assert_eq!(named, Some(case.failures), "{}", case.adapter);
    }

    let ctest = Recorded::load("ctest", "forms-plain");
    let dart = Recorded::load("dart-test", "forms-compact");
    let mix = Recorded::load("mix-test", "two-failures");
    let five = mix.stdout.replace("4 failures", "5 failures");
    let unnamed = [
        ("ctest", ctest.without_line(" - exits_one (Failed)")),
        ("dart-test", dart.without_line("--plain-name 'times out'")),
        ("mix-test", mix.edited(five)),
        (
            "swift-test",
            Recorded::load("swift-test", "multi-assertion"),
        ),
        (
            "swift-test",
            Recorded::load("swift-test", "xctest-and-swift-testing"),
        ),
        ("dart-test", Recorded::load("dart-test", "setup-fails")),
    ];
    for (name, run) in &unnamed {
        assert_eq!(failed_tests(name, run), None, "{name}:\n{}", run.stdout);
    }
}

#[test]
fn native_early_stop_commands_are_never_narrowed() {
    let location = "test/alpha_test.exs:10";
    for (name, command, failed) in [
        ("ctest", "ctest --test-dir build", "beta_fails"),
        ("mix-test", "mix test", location),
        ("dart-test", "dart test", "beta_fails"),
        ("flutter-test", "flutter test", "beta_fails"),
    ] {
        let rerun = narrowed(name, command, &words(&[failed]));
        assert!(rerun.is_some(), "{command:?} is not narrowed");
    }
    for (name, command, failed) in [
        (
            "ctest",
            "ctest --test-dir build --stop-on-failure",
            "beta_fails",
        ),
        ("ctest", "ctest --preset ci", "beta_fails"),
        ("mix-test", "mix test --max-failures 1", location),
        ("mix-test", "mix test --max-failures=1", location),
        ("dart-test", "dart test --fail-fast", "beta_fails"),
        ("flutter-test", "flutter test --fail-fast", "beta_fails"),
    ] {
        let rerun = narrowed(name, command, &words(&[failed]));
        assert_eq!(rerun, None, "{command:?}");
    }

    let whole = Recorded::load("mix-test", "two-failures");
    let aborted = whole.edited(whole.stdout.replace(
        "Finished in",
        "--max-failures reached, aborting test suite\nFinished in",
    ));
    let names = failed_tests("mix-test", &whole).expect("mix-test names its failed tests");
    assert_eq!(names.len(), 4, "{names:?}");
    let argv = words(&["mix", "test"]);
    let every =
        |run: &Recorded| adapter("mix-test").names_every_failure(&argv, &run.output(), &names);
    assert!(every(&whole), "a finished run");
    assert!(!every(&aborted), "an aborted run");
}
