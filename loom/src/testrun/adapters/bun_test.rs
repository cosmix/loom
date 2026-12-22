//! `bun test` command selection and result-summary parsing.

use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::testrun::command::{
    distinct_files, exact_regex_literal, shell_quote, shell_word, shell_words,
};
use crate::testrun::recognize::{
    combined_output, command_args, has_flag, last_match, pattern, positionals, summary_from_counts,
};
use crate::testrun::{environment, RunOutput, RunSummary, TestRunnerAdapter, TestTarget};

mod failed;

/// The Bun built-in test runner.
pub struct BunTest;

pub static ADAPTER: BunTest = BunTest;

const COMMAND: &[&str] = &["bun", "test"];

/// Bun options whose following word is a value rather than a test path.
const VALUE_FLAGS: &[&str] = &[
    "-t",
    "--test-name-pattern",
    "--timeout",
    "--preload",
    "--root",
    "--coverage-reporter",
    "--coverage-dir",
    "--reporter",
    "--reporter-outfile",
];

/// Bun prints these aggregate lines on stderr, including zero counts.
static PASSED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^[ \t]*(\d+)[ \t]+pass\b"));
static FAILED: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^[ \t]*(\d+)[ \t]+fail\b"));
static SKIPPED: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?m)^[ \t]*(\d+)[ \t]+skip(?:ped)?\b"));

/// Bun's "nothing to run" reports, all exit 1: a name regex that matched no
/// test, a filter that matched no file, and a path filter with no matches.
static NO_MATCH: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"matched 0 tests\b|did not match any test files|(?m)^Test filter .* had no matches\b")
});

/// `file` as a path operand: bun treats an operand without a leading `./`,
/// `../` or `/` as a substring filter, which a nested file does not match.
fn path_filter(file: &str) -> String {
    if file.starts_with("./") || file.starts_with("../") || file.starts_with('/') {
        file.to_string()
    } else {
        format!("./{file}")
    }
}

impl TestRunnerAdapter for BunTest {
    fn name(&self) -> &'static str {
        "bun-test"
    }

    fn language(&self) -> &'static str {
        "javascript"
    }

    fn required_environment(&self, root: &Path, package_dir: &Path) -> Option<&'static str> {
        environment::node_modules(root, package_dir)
    }

    fn recognizes(&self, argv: &[String]) -> bool {
        command_args(argv, COMMAND).is_some()
    }

    /// A path operand or a name-pattern option selects only part of the suite.
    fn is_full_run(&self, argv: &[String]) -> bool {
        let Some(args) = command_args(argv, COMMAND) else {
            return false;
        };
        !has_flag(&args, "-t")
            && !has_flag(&args, "--test-name-pattern")
            && positionals(&args, VALUE_FLAGS).is_empty()
    }

    /// Bun reads `bunfig.toml` only from its cwd.
    fn run_root_markers(&self) -> &'static [&'static str] {
        &["bunfig.toml"]
    }

    fn single_test_command(&self, file: &str, test: &str, _package_dir: &Path) -> String {
        let file = path_filter(file);
        let file = shell_word(&file);
        let name = shell_quote(&exact_regex_literal(test));
        format!("bun test {file} -t {name}")
    }

    /// One invocation runs every distinct selected file.
    fn select_command(&self, targets: &[TestTarget], _package_dir: &Path) -> Option<String> {
        let files = distinct_files(targets);
        if files.is_empty() {
            return None;
        }
        let paths: Vec<String> = files.into_iter().map(path_filter).collect();
        Some(format!(
            "bun test {}",
            shell_words(paths.iter().map(String::as_str))
        ))
    }

    /// Count tests from Bun's aggregate lines; a regex with no matches ran zero.
    /// `filtered out` does not count as a skipped or executed test.
    fn parse(&self, out: &RunOutput<'_>) -> RunSummary {
        let text = combined_output(out);
        if NO_MATCH.is_match(&text) {
            return summary_from_counts(Some(0), Some(0), None);
        }
        let mut summary = summary_from_counts(
            last_match(&PASSED, &text),
            last_match(&FAILED, &text),
            last_match(&SKIPPED, &text),
        );
        if summary.executed.is_none() && summary.skipped.is_some() {
            summary.executed = Some(0);
        }
        summary
    }

    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::sandbox_probe::skip_unless;
    use crate::testrun::command::{assert_one_word, HOSTILE_NAME};
    use crate::testrun::fixture_support::words;
    use crate::testrun::{classify, fixture_support, RunOutcome};

    #[test]
    fn command_selects_a_full_bun_test_name() {
        let command = ADAPTER.single_test_command(
            "tests/math.test.ts",
            "math adds two numbers",
            Path::new("."),
        );
        assert_eq!(
            command,
            "bun test ./tests/math.test.ts -t '^math adds two numbers$'"
        );
    }

    fn collision_fixture(exact: &str) -> String {
        format!(
            r#"
import {{ describe, test, expect }} from "bun:test";
describe("suite", () => {{
  test{exact}("value (a)+", () => expect(true).toBe(true));
  test("value (a)+ suffix", () => expect(true).toBe(false));
  test("prefix value (a)+", () => expect(true).toBe(false));
}});
"#
        )
    }

    fn run_collision_fixture(dir: &Path, exact: &str) -> (RunSummary, Option<i32>, String) {
        std::fs::write(dir.join("collision.test.ts"), collision_fixture(exact)).unwrap();
        let command = ADAPTER.single_test_command("collision.test.ts", "suite value (a)+", dir);
        let output = std::process::Command::new("sh")
            .args(["-c", &command])
            .current_dir(dir)
            .output()
            .expect("run bun");
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        let parsed = ADAPTER.parse(&RunOutput {
            stdout: &stdout,
            stderr: &stderr,
            exit_code: output.status.code(),
        });
        (parsed, output.status.code(), stderr.into_owned())
    }

    /// Whether the installed bun matches `-t '^suite a$'` against the full name of a nested
    /// test: bun 1.2.0 does not (the pattern selects nothing), later releases do.
    fn bun_anchors_name_patterns(dir: &Path) -> bool {
        let fixture = "import { describe, test, expect } from \"bun:test\";\n\
            describe(\"suite\", () => { test(\"a\", () => expect(1).toBe(1)); });\n";
        std::fs::write(dir.join("anchor.test.ts"), fixture).expect("write anchor fixture");
        std::process::Command::new("bun")
            .args(["test", "anchor.test.ts", "-t", "^suite a$"])
            .current_dir(dir)
            .output()
            .map(|out| String::from_utf8_lossy(&out.stderr).contains("1 pass"))
            .unwrap_or(false)
    }

    #[test]
    fn bun_selects_only_the_exact_nested_name_when_available() {
        if std::process::Command::new("bun")
            .arg("--version")
            .output()
            .is_err()
        {
            return;
        }
        let dir = tempfile::tempdir().expect("temporary project");
        let anchors = bun_anchors_name_patterns(dir.path());
        let why = "this bun does not anchor a --test-name-pattern at the start of the full name";
        if skip_unless(
            anchors,
            "bun_selects_only_the_exact_nested_name_when_available",
            why,
        ) {
            return;
        }
        let (parsed, exit_code, stderr) = run_collision_fixture(dir.path(), "");
        assert_eq!(classify(&parsed, exit_code), RunOutcome::Passed, "{stderr}");
        assert_eq!(parsed.passed, Some(1));

        let (parsed, exit_code, stderr) = run_collision_fixture(dir.path(), ".skip");
        assert_eq!(
            classify(&parsed, exit_code),
            RunOutcome::NotSelected,
            "{stderr}"
        );
        assert_eq!(parsed.failed, Some(0), "a sibling was selected: {stderr}");

        // Both siblings would fail, yet neither satisfies the freeze's red phase.
        let spec = crate::plan::schema::ContractSpec {
            file: "collision.test.ts".to_string(),
            test: Some("suite value (a)+".to_string()),
            runner: Some("bun-test".to_string()),
            ..crate::verify::contracts::test_support::contract()
        };
        let refused = crate::verify::contracts::freeze::judge_run(
            &spec,
            Some(&ADAPTER),
            parsed,
            exit_code,
            None,
            false,
            true,
        )
        .expect_err("a failing sibling must not stand in for the missing exact test");
        assert!(refused.contains("did not select"), "{refused}");
    }

    #[test]
    fn files_are_path_operands_not_filters() {
        for (file, operand) in [
            ("a/b.test.ts", "./a/b.test.ts"),
            ("./a.test.ts", "./a.test.ts"),
            ("../a.test.ts", "../a.test.ts"),
            ("/abs/a.test.ts", "/abs/a.test.ts"),
            ("my dir/a.test.ts", "'./my dir/a.test.ts'"),
        ] {
            let command = ADAPTER.single_test_command(file, "t", Path::new("."));
            assert_eq!(command, format!("bun test {operand} -t '^t$'"), "{file}");
        }
    }

    #[test]
    fn marker_is_the_bun_config_file() {
        assert_eq!(ADAPTER.run_root_markers(), ["bunfig.toml"]);
    }

    #[test]
    fn hostile_test_name_stays_one_escaped_pattern() {
        let command = ADAPTER.single_test_command("a.test.ts", HOSTILE_NAME, Path::new("."));
        assert_one_word(&command, &exact_regex_literal(HOSTILE_NAME));
    }

    #[test]
    fn identifies_direct_and_environment_prefixed_bun_tests() {
        for command in [
            "bun test",
            "CI=1 bun test tests/math.test.ts",
            "env CI=1 bun test",
        ] {
            assert!(ADAPTER.recognizes(&words(command)), "{command}");
        }
        for command in [
            "bun run build",
            "bun run test",
            "bunx vitest",
            "echo bun test",
        ] {
            assert!(!ADAPTER.recognizes(&words(command)), "{command}");
        }
    }

    #[test]
    fn suite_detection_checks_file_and_name_filters() {
        for command in ["bun test", "env CI=1 bun test --timeout 1000"] {
            assert!(ADAPTER.is_full_run(&words(command)), "{command}");
        }
        for command in [
            "bun test tests/math.test.ts",
            "bun test -t adds",
            "bun test --test-name-pattern=adds",
            "bun run build",
        ] {
            assert!(!ADAPTER.is_full_run(&words(command)), "{command}");
        }
    }

    #[test]
    fn selection_runs_each_file_once() {
        let targets = [
            TestTarget {
                file: "a.test.ts".into(),
                name: Some("alpha".into()),
            },
            TestTarget {
                file: "b.test.ts".into(),
                name: None,
            },
            TestTarget {
                file: "a.test.ts".into(),
                name: Some("beta".into()),
            },
        ];
        assert_eq!(
            ADAPTER.select_command(&targets, Path::new(".")).as_deref(),
            Some("bun test ./a.test.ts ./b.test.ts")
        );
        assert_eq!(ADAPTER.select_command(&[], Path::new(".")), None);
    }

    #[test]
    fn recorded_bun_runs_have_the_expected_outcomes() {
        let scenarios = fixture_support::scenarios(ADAPTER.name());
        assert!(!scenarios.is_empty(), "missing bun-test fixtures");
        for scenario in scenarios {
            let (stdout, stderr, exit_code) = fixture_support::load(ADAPTER.name(), &scenario);
            let summary = ADAPTER.parse(&RunOutput {
                stdout: &stdout,
                stderr: &stderr,
                exit_code,
            });
            let base = scenario.split('.').next().unwrap_or(&scenario);
            let expected = match base {
                "one-pass" => RunOutcome::Passed,
                "one-fail" | "suite" => RunOutcome::Failed,
                "no-match" | "filter-no-file" | "path-no-match" => RunOutcome::NotSelected,
                other => panic!("unexpected bun-test fixture: {other}"),
            };
            assert_eq!(
                classify(&summary, exit_code),
                expected,
                "{scenario}: {summary:?}"
            );
            if base == "suite" {
                assert_eq!((summary.executed, summary.failed), (Some(3), Some(1)));
            }
        }
    }
}
