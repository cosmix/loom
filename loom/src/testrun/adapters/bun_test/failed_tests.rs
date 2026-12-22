use super::*;
use crate::testrun::fixture_support::{load, words};
use crate::testrun::{classify, RunOutcome};

const PATTERN_NAME: &str = "adds (2 + 2) [x] $1 ^a|b.c*";
const ESCAPED_PATTERN: &str = r"^adds \(2 \+ 2\) \[x\] \$1 \^a\|b\.c\*$";

fn fixture_names(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    let beta = &["beta_fails"];
    let multi = &["two_fails", "four_fails", "five_throws"];
    let ambiguous = &["outer > item"];
    let cases: &[(&str, &[&str])] = &[
        ("one-fail", beta),
        ("one-fail.nocolor", beta),
        ("suite", beta),
        ("suite.nocolor", beta),
        ("failed/error", &["boom_throws"]),
        ("failed/multi", multi),
        ("failed/dots", multi),
        ("failed/only-failures", multi),
        ("failed/junit", multi),
        ("failed/color", multi),
        (
            "failed/nested",
            &["outer > inner > deep_fails", "outer > shallow_fails"],
        ),
        (
            "failed/pattern",
            &[PATTERN_NAME, "has a \"quote\" and an it's"],
        ),
        ("failed/hook", &["with_hook > hooked"]),
        ("failed/ambiguous", ambiguous),
        ("failed/selected-ambiguous", ambiguous),
        ("failed/selected-nested", &["outer > inner > deep_fails"]),
        ("failed/selected-pattern", &[PATTERN_NAME]),
        ("failed/timeout", &["too_slow"]),
    ];
    for (scenario, expected) in cases {
        assert_eq!(
            fixture_names("bun-test", scenario),
            Some(expected.iter().map(|name| name.to_string()).collect()),
            "{scenario}"
        );
    }
}

#[test]
fn a_passing_no_match_or_load_failure_names_nothing() {
    for scenario in [
        "one-pass",
        "no-match",
        "path-no-match",
        "filter-no-file",
        "killed/plain",
        "failed/load-error",
    ] {
        assert_eq!(fixture_names("bun-test", scenario), None, "{scenario}");
    }
}

#[test]
fn a_count_mismatch_gives_none() {
    let (stdout, stderr, exit_code) = load("bun-test", "failed/multi");
    for changed in [
        stderr.replace("3 fail", "2 fail"),
        stderr.replace("four_fails [", "two_fails ["),
    ] {
        assert_ne!(stderr, changed);
        assert_eq!(
            ADAPTER.failed_tests(&RunOutput {
                stdout: &stdout,
                stderr: &changed,
                exit_code,
            }),
            None
        );
    }

    let (stdout, stderr, exit_code) = load("bun-test", "one-fail.nocolor");
    let without_failure = stderr
        .lines()
        .filter(|line| !line.starts_with("(fail)"))
        .collect::<Vec<_>>()
        .join("\n");
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: &stdout,
            stderr: &without_failure,
            exit_code,
        }),
        None
    );
}

fn narrowed(command: &str, names: &[&str]) -> Option<Vec<String>> {
    let failed: Vec<_> = names.iter().map(|name| name.to_string()).collect();
    ADAPTER.failed_only_argv(&words(command), &failed)
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    let cases: &[(&str, &[&str], &str)] = &[
        ("bun test fixture.test.js", &["beta_fails"], "^beta_fails$"),
        (
            "env CI=1 bun test src",
            &["outer > inner > deep_fails", "outer > shallow_fails"],
            "^outer(?: > | )inner(?: > | )deep_fails$|^outer(?: > | )shallow_fails$",
        ),
        ("bun test names.test.js", &[PATTERN_NAME], ESCAPED_PATTERN),
        (
            "env CI=1 bunx bun test --timeout 100 --reporter=junit --reporter-outfile out.xml src",
            &["beta_fails"],
            "^beta_fails$",
        ),
    ];
    for (command, names, selector) in cases {
        let mut expected = words(command);
        expected.extend(["-t".to_string(), selector.to_string()]);
        assert_eq!(narrowed(command, names), Some(expected), "{command}");
    }
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    for (name, expected, other) in [
        (PATTERN_NAME, ESCAPED_PATTERN, "adds 2 + 2 x 1"),
        ("a.b", r"^a\.b$", "aXb"),
    ] {
        let argv = narrowed("bun test names.test.js", &[name]).expect("narrowed Bun argv");
        let selector = argv.last().expect("Bun selector");
        assert_eq!(selector, expected);
        let regex = Regex::new(selector).expect("valid selector");
        assert!(regex.is_match(name));
        assert!(!regex.is_match(other));
        assert!(!regex.is_match(&format!("{name} suffix")));
    }
}

#[test]
fn an_ambiguous_title_selects_the_failed_test() {
    let argv =
        narrowed("bun test ambiguous.test.js", &["outer > item"]).expect("narrowed Bun argv");
    let selector = argv.last().expect("Bun selector");
    assert_eq!(selector, "^outer(?: > | )item$");
    let regex = Regex::new(selector).expect("valid selector");
    assert!(regex.is_match("outer > item"));
    assert!(regex.is_match("outer item"));
    assert!(!regex.is_match("outer items"));

    let (stdout, stderr, exit_code) = load("bun-test", "failed/selected-ambiguous");
    let summary = ADAPTER.parse(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    });
    assert_eq!(classify(&summary, exit_code), RunOutcome::Failed);
}

#[test]
fn an_existing_selection_or_foreign_command_gives_none() {
    for command in [
        "bun test x.test.js -t foo",
        "bun test -t=foo",
        "bun test --test-name-pattern foo",
        "bun test --test-name-pattern=foo",
        "bun run build",
    ] {
        assert_eq!(narrowed(command, &["fails"]), None, "{command}");
    }
    assert_eq!(narrowed("bun test", &[]), None);
    assert_eq!(narrowed("bun test", &["first\nsecond"]), None);
    assert_eq!(narrowed("bun test", &["first\0second"]), None);
}

#[test]
fn an_error_outside_of_a_test_names_nothing() {
    for errors in [" 1 error", " 2 errors"] {
        let stderr = format!("(fail) fails [0.10ms]\n\n 0 pass\n 1 fail\n{errors}\n");
        assert_eq!(
            ADAPTER.failed_tests(&RunOutput {
                stdout: "",
                stderr: &stderr,
                exit_code: Some(1),
            }),
            None,
            "{errors}"
        );
    }
}

#[test]
fn attached_selections_and_a_double_dash_are_not_narrowed() {
    for command in [
        "bun test -tfoo",
        "bun test -utfoo",
        "bun test -- x.test.js",
        "bun test x.test.js --",
    ] {
        assert_eq!(narrowed(command, &["fails"]), None, "{command}");
    }
}

#[test]
fn bun_ignores_other_runners_failures() {
    for adapter in [
        "cargo-test",
        "cargo-nextest",
        "go-test",
        "pytest",
        "vitest",
        "jest",
        "mocha",
        "node-test",
        "minitest",
        "rspec",
        "unittest",
    ] {
        for scenario in ["one-fail", "suite"] {
            assert_eq!(
                fixture_names(adapter, scenario),
                None,
                "{adapter}/{scenario}"
            );
        }
    }
}

/// Bun 1.3.14 reports a describe-level `beforeAll` or `afterAll` failure as
/// the test `(unnamed)`, which no `-t` pattern selects.
#[test]
fn a_describe_level_hook_failure_names_none() {
    for title in ["s > (unnamed)", "(unnamed)"] {
        let stderr = format!(
            "(fail) {title} [0.07ms]\n\n 1 pass\n 1 fail\nRan 2 tests across 1 file. [9.00ms]\n"
        );
        let out = RunOutput {
            stdout: "",
            stderr: &stderr,
            exit_code: Some(1),
        };
        assert_eq!(ADAPTER.failed_tests(&out), None, "{title}");
    }
}
