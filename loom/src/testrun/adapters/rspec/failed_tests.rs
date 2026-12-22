use super::*;

use crate::testrun::fixture_support::{load, words};

fn failed_in(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

fn names(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    let cases: [(&str, &[&str]); 5] = [
        ("one-fail", &["Widget rejects an invalid value"]),
        ("suite", &["Widget rejects an invalid value"]),
        (
            "failed/multi",
            &["Multi two fails", "Multi four fails", "Multi five raises"],
        ),
        (
            "failed/nested",
            &[
                "Widget rejects an invalid value",
                "Widget when nested also fails",
            ],
        ),
        ("failed/pattern", &["Names adds (2 + 2) [x] $1 ^a|b.c*"]),
    ];
    for (scenario, expected) in cases {
        assert_eq!(
            failed_in("rspec", scenario),
            Some(names(expected)),
            "{scenario}"
        );
    }
}

#[test]
fn a_passing_no_match_load_error_or_killed_run_names_nothing() {
    for scenario in [
        "one-pass",
        "no-match",
        "failed/load-error",
        "killed/plain",
        "killed/documentation",
    ] {
        assert_eq!(failed_in("rspec", scenario), None, "{scenario}");
    }
}

#[test]
fn a_hook_failure_names_nothing() {
    for header in [
        "  1) Widget an error occurred in an `after(:context)` hook",
        "  1) An error occurred in a `before(:suite)` hook",
    ] {
        let stdout = format!(
            "Failures:\n\n{header}\n     Failure/Error: raise 'boom'\n\n\
             Finished in 0.001 seconds\n1 example, 1 failure\n"
        );
        let out = RunOutput {
            stdout: &stdout,
            stderr: "",
            exit_code: Some(1),
        };
        assert_eq!(ADAPTER.failed_tests(&out), None, "{header}");
    }
}

#[test]
fn a_count_mismatch_gives_none() {
    let (stdout, stderr, exit_code) = load("rspec", "failed/multi");
    let mismatched = stdout.replace("5 examples, 3 failures", "5 examples, 2 failures");
    assert_ne!(mismatched, stdout);
    let out = RunOutput {
        stdout: &mismatched,
        stderr: &stderr,
        exit_code,
    };
    assert_eq!(ADAPTER.failed_tests(&out), None);
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("bundle exec rspec spec/widget_spec.rb"),
            &names(&["Widget rejects an invalid value"]),
        ),
        Some(vec![
            "bundle".into(),
            "exec".into(),
            "rspec".into(),
            "spec/widget_spec.rb".into(),
            "-E".into(),
            r"\AWidget rejects an invalid value\z".into(),
        ])
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words("rspec --format documentation"),
            &names(&["A b", "C d"]),
        ),
        Some(vec![
            "rspec".into(),
            "--format".into(),
            "documentation".into(),
            "-E".into(),
            r"\AA b\z".into(),
            "-E".into(),
            r"\AC d\z".into(),
        ])
    );
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let tricky = "Names adds (2 + 2) [x] $1 ^a|b.c*";
    let narrowed = ADAPTER
        .failed_only_argv(&words("rspec spec/names_spec.rb"), &names(&[tricky]))
        .expect("narrowed tricky name");
    assert_eq!(
        narrowed.last().map(String::as_str),
        Some(r"\ANames adds \(2 \+ 2\) \[x\] \$1 \^a\|b\.c\*\z")
    );
    let regex = Regex::new(narrowed.last().unwrap()).expect("valid regex");
    assert!(regex.is_match(tricky));
    assert!(!regex.is_match(&format!("{tricky} suffix")));

    let dotted = ADAPTER
        .failed_only_argv(&words("rspec spec/a_spec.rb"), &names(&["a.b"]))
        .expect("narrowed dotted name");
    assert_eq!(dotted.last().map(String::as_str), Some(r"\Aa\.b\z"));
    let dot_regex = Regex::new(dotted.last().unwrap()).expect("valid regex");
    assert!(dot_regex.is_match("a.b"));
    assert!(!dot_regex.is_match("axb"));
}

#[test]
fn existing_filters_and_locations_give_none() {
    let one = names(&["Widget fails"]);
    for command in [
        "rspec -e foo",
        "rspec -E foo",
        "rspec --example=foo",
        "rspec spec/a_spec.rb:12",
        "rspec spec/a_spec.rb[1:2]",
        "rspec --only-failures",
        "ruby x.rb",
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &one),
            None,
            "{command}"
        );
    }
    assert_eq!(
        ADAPTER.failed_only_argv(&words("rspec spec/a_spec.rb"), &[]),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("rspec spec/a_spec.rb"), &names(&["a\nb"])),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&words("rspec spec/a_spec.rb"), &names(&["a\0b"])),
        None
    );
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let one = names(&["Widget fails"]);
    for flag in ["-n", "--next-failure", "--fail-fast", "--fail-fast=3"] {
        let command = format!("rspec spec/a_spec.rb {flag}");
        assert_eq!(
            ADAPTER.failed_only_argv(&words(&command), &one),
            None,
            "{command}"
        );
    }
    assert!(ADAPTER
        .failed_only_argv(&words("rspec spec/a_spec.rb --no-fail-fast"), &one)
        .is_some());
}

fn failed_in_text(header: &str, summary: &str) -> Option<Vec<String>> {
    let stdout = format!(
        "Failures:\n\n{header}\n     Failure/Error: raise 'boom'\n\n\
         Finished in 0.001 seconds\n{summary}\n"
    );
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: "",
        exit_code: Some(1),
    })
}

#[test]
fn an_error_outside_of_examples_names_nothing() {
    for summary in [
        "3 examples, 1 failure, 1 error occurred outside of examples",
        "3 examples, 1 failure, 2 errors occurred outside of examples",
    ] {
        assert_eq!(
            failed_in_text("  1) Widget fails", summary),
            None,
            "{summary}"
        );
    }
}

#[test]
fn a_title_is_kept_exact_or_not_named() {
    let one = "1 example, 1 failure";
    assert_eq!(
        failed_in_text("  1) Widget adds ", one),
        Some(names(&["Widget adds "]))
    );
    assert_eq!(failed_in_text("  1) Widget adds\nnumbers", one), None);
    assert_eq!(failed_in_text("  1) Widget does x FIXED", one), None);
}

#[test]
fn bundled_attached_and_abbreviated_selections_are_not_narrowed() {
    let one = names(&["Widget fails"]);
    for flags in [
        "-cn",
        "-bn",
        "-wn",
        "--next",
        "-efoo",
        "-Efoo",
        "-tfast",
        "-Pglob",
        "-be foo",
        "--",
        "-- spec/b_spec.rb",
    ] {
        let command = format!("rspec spec/a_spec.rb {flags}");
        assert_eq!(
            ADAPTER.failed_only_argv(&words(&command), &one),
            None,
            "{command}"
        );
    }
    for flags in ["-b", "-fd", "-fdocumentation", "-Ilib", "--no-color"] {
        let command = format!("rspec spec/a_spec.rb {flags}");
        assert!(
            ADAPTER.failed_only_argv(&words(&command), &one).is_some(),
            "{command}"
        );
    }
}

#[test]
fn rspec_ignores_other_runners_failures() {
    let others = [
        "cargo-test",
        "cargo-nextest",
        "go-test",
        "pytest",
        "vitest",
        "jest",
        "bun-test",
        "mocha",
        "node-test",
        "minitest",
        "unittest",
    ];
    for adapter in others {
        for scenario in ["one-fail", "suite"] {
            assert_eq!(
                failed_in(adapter, scenario),
                None,
                "rspec read {adapter}/{scenario}"
            );
        }
    }
}
