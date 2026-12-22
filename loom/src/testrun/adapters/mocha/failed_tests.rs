use super::*;
use crate::testrun::fixture_support;

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_string()).collect()
}

fn names(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

fn run_fixture(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = fixture_support::load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

fn has_unescaped_char(body: &str, target: char) -> bool {
    let mut escaped = false;
    for ch in body.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        if ch == '\\' {
            escaped = true;
            continue;
        }
        if ch == target {
            return true;
        }
    }
    false
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    let cases: &[(&str, &[&str])] = &[
        ("one-fail", &["beta_fails"]),
        ("one-fail.nocolor", &["beta_fails"]),
        ("suite", &["beta_fails"]),
        ("suite.nocolor", &["beta_fails"]),
        (
            "failed/multi",
            &["suite two_fails", "suite four_fails", "suite five_throws"],
        ),
        ("failed/error", &["boom_throws"]),
        (
            "failed/nested",
            &["outer inner deep_fails", "outer shallow_fails"],
        ),
        ("failed/pattern", &["adds (2 + 2) [x] $1 ^a|b.c*"]),
    ];
    for (scenario, expected) in cases {
        assert_eq!(
            run_fixture("mocha", scenario),
            Some(names(expected)),
            "{scenario}"
        );
    }
}

#[test]
fn a_passing_or_unloaded_run_names_nothing() {
    for scenario in ["one-pass", "no-match"] {
        assert_eq!(run_fixture("mocha", scenario), None, "{scenario}");
    }
    let syntax_error = "\
/path/to/broken.test.js:3
  const x = (;
            ^
SyntaxError: Unexpected token ';'
    at wrapSafe (node:internal/modules/cjs/loader:1281:20)
";
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: "",
            stderr: syntax_error,
            exit_code: Some(1),
        }),
        None
    );
}

#[test]
fn a_hook_failure_names_nothing() {
    let stdout = "\
  0 passing (2ms)
  1 failing

  1) suite
       \"before each\" hook for \"x\":
     Error: hook failed
      at Context.<anonymous> (hook.test.js:4:11)
";
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout,
            stderr: "",
            exit_code: Some(1),
        }),
        None
    );
}

#[test]
fn a_count_mismatch_gives_none() {
    let (stdout, stderr, exit_code) = fixture_support::load("mocha", "failed/multi");
    let altered = stdout.replace("3 failing", "2 failing");
    assert_ne!(altered, stdout);
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: &altered,
            stderr: &stderr,
            exit_code,
        }),
        None
    );
}

#[test]
fn the_tree_lines_before_the_summary_are_not_headers() {
    let (stdout, _, _) = fixture_support::load("mocha", "failed/nested");
    assert!(stdout.contains("    2) shallow_fails"));
    assert_eq!(
        run_fixture("mocha", "failed/nested"),
        Some(names(&["outer inner deep_fails", "outer shallow_fails"]))
    );
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    assert_eq!(
        ADAPTER.failed_only_argv(
            &argv(&["bunx", "mocha", "fixture.test.js"]),
            &names(&["beta_fails"]),
        ),
        Some(argv(&[
            "bunx",
            "mocha",
            "fixture.test.js",
            "--grep",
            "^(?:beta_fails)$",
        ]))
    );
    assert_eq!(
        ADAPTER.failed_only_argv(
            &argv(&["npx", "mocha", "spec/a.js", "--reporter", "spec"]),
            &names(&["suite two_fails", "suite four_fails"]),
        ),
        Some(argv(&[
            "npx",
            "mocha",
            "spec/a.js",
            "--reporter",
            "spec",
            "--grep",
            "^(?:suite two_fails|suite four_fails)$",
        ]))
    );
}

#[test]
fn narrowing_rejects_filtered_foreign_empty_or_invalid_inputs() {
    for blocked in [
        &["mocha", "-g", "x"][..],
        &["mocha", "--grep", "x"],
        &["mocha", "--fgrep", "x"],
        &["mocha", "-f", "x"],
        &["mocha", "--invert"],
        &["mocha", "-i"],
        &["jest", "spec/a.js"],
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&argv(blocked), &names(&["beta_fails"])),
            None,
            "{blocked:?}"
        );
    }
    assert_eq!(
        ADAPTER.failed_only_argv(&argv(&["mocha", "spec/a.js"]), &[]),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&argv(&["mocha", "spec/a.js"]), &names(&["a\nb"])),
        None
    );
    assert_eq!(
        ADAPTER.failed_only_argv(&argv(&["mocha", "spec/a.js"]), &names(&["a\0b"])),
        None
    );
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let failed = names(&["beta_fails"]);
    for flag in ["-b", "-cb", "--bail"] {
        assert_eq!(
            ADAPTER.failed_only_argv(&argv(&["mocha", "spec/a.js", flag]), &failed),
            None,
            "{flag}"
        );
    }
    assert_eq!(
        ADAPTER.failed_only_argv(&argv(&["mocha", "spec/a.js", "--no-bail"]), &failed),
        Some(argv(&[
            "mocha",
            "spec/a.js",
            "--no-bail",
            "--grep",
            "^(?:beta_fails)$",
        ]))
    );
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let collision = "suite value (a)+";
    let narrowed = ADAPTER
        .failed_only_argv(
            &argv(&["mocha", "collision.test.cjs"]),
            &names(&[collision]),
        )
        .expect("narrowed argv");
    let word = narrowed.last().expect("pattern word");
    assert_eq!(word, r"^(?:suite value \(a\)\+)$");
    let re = Regex::new(word).expect("valid pattern");
    assert!(re.is_match(collision));
    assert!(!re.is_match("suite value (a)+ suffix"));
    assert!(!re.is_match("prefix value (a)+"));

    let special = "adds (2 + 2) [x] $1 ^a|b.c*";
    let special_argv = ADAPTER
        .failed_only_argv(&argv(&["mocha", "names.test.js"]), &names(&[special]))
        .expect("narrowed special argv");
    let special_word = special_argv.last().expect("special pattern word");
    let body = special_word
        .strip_prefix("^(?:")
        .and_then(|rest| rest.strip_suffix(")$"))
        .expect("anchored group");
    for ch in ['(', '+', '.'] {
        assert!(
            !has_unescaped_char(body, ch),
            "unescaped {ch:?} in {special_word}"
        );
    }
    let special_re = Regex::new(special_word).expect("valid special pattern");
    assert!(special_re.is_match(special));
    assert!(!special_re.is_match("adds (2 + 2) [x] $1 ^a|bXc*"));
}

fn failed_in_entry(entry: &str) -> Option<Vec<String>> {
    let stdout = format!("  0 passing (2ms)\n  1 failing\n\n{entry}");
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: "",
        exit_code: Some(1),
    })
}

#[test]
fn a_hook_in_marker_names_nothing() {
    for hook in [
        "\"after all\" hook in \"{root}\"",
        "\"before all\" hook in \"suite\"",
    ] {
        let entry = format!("  1) {hook}:\n\n      Error: hook failed\n");
        assert_eq!(failed_in_entry(&entry), None, "{hook}");
    }
}

#[test]
fn a_named_hook_names_nothing() {
    for hook in [
        "\"before all\" hook: setup in \"suite\"",
        "\"after each\" hook: resetDb for \"x\"",
    ] {
        let entry = format!("  1) suite\n       {hook}:\n\n      Error: hook failed\n");
        assert_eq!(failed_in_entry(&entry), None, "{hook}");
    }
}

#[test]
fn a_title_that_is_cut_or_ambiguous_names_nothing() {
    for entry in [
        "  1) suite\n       adds\nnumbers:\n\n      Error: x\n",
        "  1) suite\n       adds:\nnumbers:\n\n      Error: x\n",
        "  1) Config:\n       loads:\n\n      Error: x\n",
        "  1) suite\n       adds:\n         Error: x\n",
        "  1) suite\n       adds\n\n      Error: x\n",
    ] {
        assert_eq!(failed_in_entry(entry), None, "{entry}");
    }
    assert_eq!(
        failed_in_entry("  1) suite\n       adds :\n\n      Error: x\n"),
        Some(names(&["suite adds "]))
    );
}

#[test]
fn an_attached_filter_or_a_double_dash_is_not_narrowed() {
    let one = names(&["suite adds"]);
    for flags in ["-gfoo", "-ffoo", "-bgfoo", "-- a.test.js", "--"] {
        let mut command = argv(&["mocha"]);
        command.extend(flags.split(' ').map(str::to_string));
        assert_eq!(ADAPTER.failed_only_argv(&command, &one), None, "{flags}");
    }
}

#[test]
fn mocha_ignores_other_runners_failures() {
    let others = [
        "cargo-test",
        "cargo-nextest",
        "go-test",
        "pytest",
        "vitest",
        "jest",
        "bun-test",
        "node-test",
        "minitest",
        "rspec",
        "unittest",
    ];
    for other in others {
        for scenario in ["one-fail", "suite"] {
            assert_eq!(
                run_fixture(other, scenario),
                None,
                "mocha should ignore {other}/{scenario}"
            );
        }
    }
}
