//! `cargo nextest run`: recognise invocations, select tests with filtersets,
//! and read nextest's final summary from its progress output.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::command::shell_quote;
use crate::testrun::recognize::{
    cargo_could_not_compile, cargo_target_unselected, combined_output, command_args, has_flag,
    last_match, pattern, positionals,
};
use crate::testrun::{
    RunOutput, RunSummary, SelectionNames, TargetScope, TestRunnerAdapter, TestTarget,
};

pub struct CargoNextest;

pub static ADAPTER: CargoNextest = CargoNextest;

const RUN_COMMAND: &[&str] = &["cargo", "nextest", "run"];
const SHORT_COMMAND: &[&str] = &["cargo", "nextest", "r"];

/// Cargo and nextest options that take a separate value before `--`.
const VALUE_FLAGS: &[&str] = &[
    "--manifest-path",
    "-p",
    "--package",
    "--exclude",
    "--bin",
    "--test",
    "--example",
    "--bench",
    "-F",
    "--features",
    "--target",
    "--target-dir",
    "-j",
    "--jobs",
    "--build-jobs",
    "--test-threads",
    "--profile",
    "--cargo-profile",
    "--color",
    "--message-format",
    "--cargo-message-format",
    "--config",
    "--config-file",
    "--user-config-file",
    "--lockfile-path",
    "--status-level",
    "--final-status-level",
    "--failure-output",
    "--success-output",
    "--no-tests",
    "--run-ignored",
    "--retries",
    "--partition",
    "--max-fail",
    "--slow-timeout",
    "--archive-file",
    "--workspace-remap",
    "--filterset",
    "--filter-expr",
    "-E",
    "-C",
    "-Z",
];

/// Filtersets select tests by expression; `--partition` runs one shard.
const FILTER_FLAGS: &[&str] = &["-E", "--filterset", "--filter-expr", "--partition"];

/// Cargo target selectors restrict the test binaries that nextest runs.
const TARGET_FLAGS: &[&str] = &[
    "--lib",
    "--bin",
    "--bins",
    "--test",
    "--example",
    "--examples",
    "--bench",
    "--benches",
    "--doc",
];

static TOTAL: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^\s*Summary \[[^\]\r\n]+\]\s+(\d+) tests? run:"));
static PASSED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^\s*Summary \[[^\]\r\n]+\]\s+\d+ tests? run:[^\r\n]*?\b(\d+) passed\b")
});
static FAILED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^\s*Summary \[[^\]\r\n]+\]\s+\d+ tests? run:[^\r\n]*?\b(\d+) failed\b")
});
static SKIPPED: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"(?m)^\s*Summary \[[^\]\r\n]+\]\s+\d+ tests? run:[^\r\n]*?\b(\d+) skipped\b")
});
static NO_TESTS: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?i)\bno tests to run\b"));
static BUILD_ERROR: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^error(\[E\d+\])?: "));

fn nextest_args(argv: &[String]) -> Option<Vec<String>> {
    command_args(argv, RUN_COMMAND).or_else(|| command_args(argv, SHORT_COMMAND))
}

impl TestRunnerAdapter for CargoNextest {
    fn name(&self) -> &'static str {
        "cargo-nextest"
    }

    fn language(&self) -> &'static str {
        "rust"
    }

    fn selection_names(&self) -> SelectionNames {
        SelectionNames::LibtestPaths {
            is_crate_root: super::cargo_test::is_crate_root,
        }
    }

    /// Cargo finds its package from the cwd upward and builds the one it is in.
    fn run_root_markers(&self) -> &'static [&'static str] {
        &["Cargo.toml"]
    }

    fn recognizes(&self, argv: &[String]) -> bool {
        nextest_args(argv).is_some()
    }

    /// Positional names, filtersets, partitions and Cargo target selectors
    /// narrow a run.
    fn is_full_run(&self, argv: &[String]) -> bool {
        let Some(args) = nextest_args(argv) else {
            return false;
        };
        let filtered = FILTER_FLAGS.iter().any(|flag| has_flag(&args, flag));
        let targeted = TARGET_FLAGS.iter().any(|flag| has_flag(&args, flag));
        !filtered && !targeted && positionals(&args, VALUE_FLAGS).is_empty()
    }

    fn single_test_command(&self, _file: &str, test: &str, _package_dir: &Path) -> String {
        let filter = shell_quote(&format!("test(={test})"));
        format!("cargo nextest run -E {filter}")
    }

    /// Builds only the target holding the test.
    fn scoped_test_command(
        &self,
        scope: &TargetScope,
        _file: &str,
        test: &str,
        _package_dir: &Path,
    ) -> String {
        let filter = shell_quote(&format!("test(={test})"));
        format!("cargo nextest run {} -E {filter}", scope.cargo_flags())
    }

    fn select_command(&self, targets: &[TestTarget], _package_dir: &Path) -> Option<String> {
        let filters: Vec<String> = targets
            .iter()
            .filter_map(|target| target.name.as_deref())
            .map(|name| format!("test(={name})"))
            .collect();
        if filters.is_empty() {
            return None;
        }
        let filter = shell_quote(&filters.join(" or "));
        Some(format!("cargo nextest run -E {filter}"))
    }

    /// The final `Summary` gives executed tests; nextest may omit zero-valued
    /// passed, failed or skipped counts. A compiler error is a build failure
    /// only when no summary says tests ran; a target cargo does not know ran
    /// nothing.
    fn parse(&self, out: &RunOutput<'_>) -> RunSummary {
        let text = combined_output(out);
        let total = last_match(&TOTAL, &text);
        if let Some(executed) = total {
            return RunSummary {
                executed: Some(executed),
                passed: Some(last_match(&PASSED, &text).unwrap_or(0)),
                failed: Some(last_match(&FAILED, &text).unwrap_or(0)),
                skipped: Some(last_match(&SKIPPED, &text).unwrap_or(0)),
                build_failed: false,
            };
        }
        if NO_TESTS.is_match(&text) || cargo_target_unselected(&text) {
            return RunSummary {
                executed: Some(0),
                ..RunSummary::default()
            };
        }
        RunSummary {
            build_failed: BUILD_ERROR.is_match(&text),
            ..RunSummary::default()
        }
    }

    /// Only cargo's `could not compile` is a rejection; a killed rustc or a
    /// missing `cargo nextest` also sets `build_failed` and must not be shared.
    fn compile_rejected(&self, out: &RunOutput<'_>) -> bool {
        self.parse(out).build_failed && cargo_could_not_compile(&combined_output(out))
    }

    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        crate::testrun::failed::read_both(out, crate::testrun::failed::nextest)
    }

    fn names_every_failure(&self, _argv: &[String], out: &RunOutput<'_>, names: &[String]) -> bool {
        crate::testrun::accounting::nextest(&self.parse(out), out, names.len())
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        crate::testrun::rerun_argv::nextest(argv, failed, VALUE_FLAGS, FILTER_FLAGS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testrun::command::{assert_one_word, HOSTILE_NAME};
    use crate::testrun::fixture_support::words;
    use crate::testrun::{classify, fixture_support, RunOutcome};

    fn target(name: Option<&str>) -> TestTarget {
        TestTarget {
            file: "src/lib.rs".to_string(),
            name: name.map(str::to_string),
        }
    }

    #[test]
    fn scoped_command_names_the_target_and_keeps_the_filterset() {
        let dir = Path::new(".");
        let lib = ADAPTER.scoped_test_command(&TargetScope::Lib, "src/lib.rs", "a::b", dir);
        assert_eq!(lib, "cargo nextest run --lib -E 'test(=a::b)'");
        let scope = TargetScope::Test("it".into());
        let command = ADAPTER.scoped_test_command(&scope, "tests/it.rs", "a::b", dir);
        assert_eq!(command, "cargo nextest run --test it -E 'test(=a::b)'");
        assert!(ADAPTER.recognizes(&words(&command)));
        assert!(!ADAPTER.is_full_run(&words(&command)));
    }

    #[test]
    fn only_a_compile_rejection_is_shared() {
        let out = |stderr| RunOutput {
            stdout: "",
            stderr,
            exit_code: Some(101),
        };
        let rejected = out("error[E0425]: no `x`\nerror: could not compile `fx` (lib)\n");
        assert!(ADAPTER.compile_rejected(&rejected));
        let missing = out("error: no such command: `nextest`\n");
        assert!(ADAPTER.parse(&missing).build_failed);
        assert!(!ADAPTER.compile_rejected(&missing));
    }

    #[test]
    fn single_test_command_uses_exact_filterset() {
        let command =
            ADAPTER.single_test_command("src/lib.rs", "plan::tests::works", Path::new("."));
        assert_eq!(command, "cargo nextest run -E 'test(=plan::tests::works)'");
    }

    #[test]
    fn recognizes_nextest_run_and_short_form() {
        for command in [
            "cargo nextest run",
            "cargo +nightly nextest run --manifest-path loom/Cargo.toml",
            "env CI=1 cargo nextest r",
        ] {
            assert!(ADAPTER.recognizes(&words(command)), "{command}");
        }
        assert!(!ADAPTER.recognizes(&words("cargo test")));
    }

    #[test]
    fn full_run_requires_no_name_filter_or_target() {
        for command in [
            "cargo nextest run",
            "cargo +nightly nextest r --manifest-path loom/Cargo.toml --workspace",
        ] {
            assert!(ADAPTER.is_full_run(&words(command)), "{command}");
        }
        for command in [
            "cargo nextest run plan::tests::works",
            "cargo nextest run -E 'test(=works)'",
            "cargo nextest run --filterset test(=works)",
            "cargo nextest run --filter-expr test(=works)",
            "cargo nextest run --test integration",
            "cargo nextest run --partition count:1/2",
            "cargo nextest run --partition=hash:2/3",
        ] {
            assert!(!ADAPTER.is_full_run(&words(command)), "{command}");
        }
    }

    #[test]
    fn hostile_test_name_stays_one_filterset_word() {
        let command = ADAPTER.single_test_command("src/lib.rs", HOSTILE_NAME, Path::new("."));
        assert_one_word(&command, &format!("test(={HOSTILE_NAME})"));
        let selected = ADAPTER.select_command(&[target(Some(HOSTILE_NAME))], Path::new("."));
        assert_one_word(
            &selected.expect("a named target"),
            &format!("test(={HOSTILE_NAME})"),
        );
    }

    #[test]
    fn select_command_unites_named_targets() {
        let targets = [target(Some("a::x")), target(None), target(Some("b::y"))];
        assert_eq!(
            ADAPTER.select_command(&targets, Path::new(".")).as_deref(),
            Some("cargo nextest run -E 'test(=a::x) or test(=b::y)'")
        );
        assert_eq!(
            ADAPTER.select_command(&[target(None)], Path::new(".")),
            None
        );
    }

    /// Nextest runs cargo, which refuses an unknown target with this text
    /// before building anything.
    #[test]
    fn a_target_cargo_does_not_know_selected_nothing() {
        for stderr in [
            "error: no test target named `.x` in default-run packages\n",
            "error: no bin target named `no_such_target` in default-run packages\n",
            "error: no library targets found in package `pk`\n",
        ] {
            let out = RunOutput {
                stdout: "",
                stderr,
                exit_code: Some(101),
            };
            let summary = ADAPTER.parse(&out);
            assert!(!summary.build_failed, "{stderr}");
            assert_eq!(classify(&summary, out.exit_code), RunOutcome::NotSelected);
        }
    }

    #[test]
    fn fixture_scenarios_have_expected_outcomes() {
        let scenarios = fixture_support::scenarios(ADAPTER.name());
        assert_eq!(scenarios.len(), 5);
        for scenario in scenarios {
            let (stdout, stderr, exit_code) = fixture_support::load(ADAPTER.name(), &scenario);
            let summary = ADAPTER.parse(&RunOutput {
                stdout: &stdout,
                stderr: &stderr,
                exit_code,
            });
            let expected = match scenario.as_str() {
                "build-error" => RunOutcome::BuildFailed,
                "no-match" => RunOutcome::NotSelected,
                "one-pass" => RunOutcome::Passed,
                "one-fail" | "suite" => RunOutcome::Failed,
                other => panic!("unknown fixture: {other}"),
            };
            assert_eq!(classify(&summary, exit_code), expected, "{scenario}");
            if scenario == "suite" {
                assert_eq!((summary.executed, summary.failed), (Some(3), Some(1)));
            }
        }
    }
}
