use crate::testrun::{fixture_support, RunOutput, TestRunnerAdapter};

use super::super::ADAPTER;

const BETA_FAILS: &str = "FixtureDotnet.FixtureTests.BetaFails";
const THROWS: &str = "FixtureDotnet.ErrorTests.Throws";
const NESTED: &str = "FixtureDotnet.Outer+Inner.NestedFails";
const THEORY_FIRST: &str = "FixtureDotnet.TheoryTests.Adds(a: 1, b: 2)";
const THEORY_SECOND: &str = "FixtureDotnet.TheoryTests.Adds(a: 3, b: 4)";
const SPACES: &str = "has some spaces";
const PATTERN: &str = "adds (1+1) | equals = 2 & more";

fn words(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn fixture_names(adapter: &str, scenario: &str) -> Option<Vec<String>> {
    let (stdout, stderr, exit_code) = fixture_support::load(adapter, scenario);
    ADAPTER.failed_tests(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    })
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    let multi = [
        BETA_FAILS,
        THROWS,
        NESTED,
        THEORY_FIRST,
        SPACES,
        PATTERN,
        THEORY_SECOND,
    ];
    let cases: &[(&str, &[&str])] = &[
        ("one-fail.multi", &multi),
        ("one-fail.multi-quiet", &multi),
        ("one-fail.multi-minimal", &multi),
        ("one-fail.exception", &[THROWS]),
        ("one-fail.theory", &[THEORY_FIRST, THEORY_SECOND]),
        ("one-fail.nested", &[NESTED]),
        ("one-fail.pattern-name", &[PATTERN]),
        ("one-fail.spaces-name", &[SPACES]),
        ("one-fail.narrowed", &[THROWS, THEORY_SECOND]),
    ];
    for (scenario, expected) in cases {
        let mut actual = fixture_names(ADAPTER.name(), &format!("failed/{scenario}"))
            .unwrap_or_else(|| panic!("no names from {scenario}"));
        let mut expected = words(expected);
        actual.sort_unstable();
        expected.sort_unstable();
        assert_eq!(actual, expected, "{scenario}");
    }
}

#[test]
fn normal_verbosity_and_the_terminal_logger_name_none() {
    for scenario in [
        "failed/one-fail.multi-normal",
        "failed/one-fail.multi-tl-on",
    ] {
        assert_eq!(fixture_names(ADAPTER.name(), scenario), None, "{scenario}");
    }
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    for scenario in ["one-pass", "no-match", "build-error"] {
        assert_eq!(fixture_names(ADAPTER.name(), scenario), None, "{scenario}");
    }
}

#[test]
fn the_root_failing_fixtures_name_beta_fails() {
    for scenario in ["one-fail", "one-fail.nocolor", "suite", "suite.nocolor"] {
        assert_eq!(
            fixture_names(ADAPTER.name(), scenario),
            Some(words(&[BETA_FAILS])),
            "{scenario}"
        );
    }
}

#[test]
fn a_foreign_failure_line_names_none() {
    for adapter in ["cargo-test", "pytest"] {
        assert_eq!(fixture_names(adapter, "one-fail"), None, "{adapter}");
    }
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit_code) =
        fixture_support::load(ADAPTER.name(), "failed/one-fail.multi");
    let (_, short_stderr) = stderr.split_once('\n').unwrap();
    let bigger_count = stdout.replace("Failed!  - Failed:     7", "Failed!  - Failed:     8");
    assert_ne!(stdout, bigger_count);
    for (stdout, stderr) in [
        (stdout.as_str(), short_stderr),
        (bigger_count.as_str(), stderr.as_str()),
    ] {
        assert_eq!(
            ADAPTER.failed_tests(&RunOutput {
                stdout,
                stderr,
                exit_code,
            }),
            None
        );
    }
}

#[test]
fn failure_names_keep_first_seen_order_across_streams() {
    let (stdout, stderr, exit_code) =
        fixture_support::load(ADAPTER.name(), "failed/one-fail.narrowed");
    let theory = stderr
        .lines()
        .find(|line| line.contains(THEORY_SECOND))
        .unwrap();
    let stdout = format!("{stdout}\n\x1b[31m{theory}\x1b[0m\n");
    assert_eq!(
        ADAPTER.failed_tests(&RunOutput {
            stdout: &stdout,
            stderr: &stderr,
            exit_code,
        }),
        Some(words(&[THEORY_SECOND, THROWS]))
    );
}

#[test]
fn a_crashed_test_host_does_not_name_every_failure() {
    let (stdout, stderr, exit_code) =
        fixture_support::load(ADAPTER.name(), "failed/one-fail.multi");
    let output = RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code,
    };
    let names = ADAPTER.failed_tests(&output).unwrap();
    let argv = words(&["dotnet", "test"]);
    assert!(ADAPTER.names_every_failure(&argv, &output, &names));
    assert!(!ADAPTER.names_every_failure(&argv, &output, &names[..6]));
    let aborted_stderr =
        format!("{stderr}\nThe active test run was aborted. Reason: Test host process crashed\n");
    let aborted_stdout = format!("{stdout}\nTest Run Aborted.\n");
    for (stdout, stderr) in [
        (stdout.as_str(), aborted_stderr.as_str()),
        (aborted_stdout.as_str(), stderr.as_str()),
    ] {
        let aborted = RunOutput {
            stdout,
            stderr,
            exit_code,
        };
        assert!(!ADAPTER.names_every_failure(&argv, &aborted, &names));
    }
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    let cases: &[(&[&str], &[&str])] = &[
        (
            &["dotnet", "test", "--filter", "Category=Unit"],
            &[
                "dotnet",
                "test",
                "--filter",
                "(Category=Unit)&(DisplayName=A.B.C)",
            ],
        ),
        (
            &["dotnet", "test", "--filter=Category=Unit"],
            &[
                "dotnet",
                "test",
                "--filter=(Category=Unit)&(DisplayName=A.B.C)",
            ],
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(input), &words(&["A.B.C"])),
            Some(words(expected)),
            "{input:?}"
        );
    }
    let expected = [
        "dotnet",
        "test",
        "-v",
        "q",
        "--filter",
        r"DisplayName=FixtureDotnet.ErrorTests.Throws|DisplayName=FixtureDotnet.TheoryTests.Adds\(a: 3, b: 4\)",
    ];
    assert_eq!(
        ADAPTER.failed_only_argv(
            &words(&["dotnet", "test", "-v", "q"]),
            &words(&[THROWS, THEORY_SECOND])
        ),
        Some(words(&expected))
    );
}

#[test]
fn narrowing_inserts_the_filter_before_run_settings() {
    let cases: &[(&[&str], &[&str])] = &[
        (
            &[
                "DOTNET_NOLOGO=1",
                "dotnet",
                "test",
                "X.csproj",
                "--",
                "RunConfiguration.MaxCpuCount=1",
            ],
            &[
                "DOTNET_NOLOGO=1",
                "dotnet",
                "test",
                "X.csproj",
                "--filter",
                "DisplayName=A.B.C",
                "--",
                "RunConfiguration.MaxCpuCount=1",
            ],
        ),
        (
            &["dotnet", "test", "--", "--filter=run-setting"],
            &[
                "dotnet",
                "test",
                "--filter",
                "DisplayName=A.B.C",
                "--",
                "--filter=run-setting",
            ],
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(input), &words(&["A.B.C"])),
            Some(words(expected)),
            "{input:?}"
        );
    }
}

#[test]
fn narrowing_refuses_invalid_invocations_and_names() {
    let invalid: &[&[&str]] = &[
        &["dotnet", "test", "--list-tests"],
        &["dotnet", "test", "-t"],
        &["dotnet", "test", "--filter", "a", "--filter", "b"],
        &["dotnet", "test", "--filter", "a", "--filter=b"],
        &["dotnet", "test", "--filter"],
        &["dotnet", "test", "--filter", "--"],
        &["dotnet", "test", "--filter="],
        &["dotnet", "build"],
    ];
    for input in invalid {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(input), &words(&["A.B.C"])),
            None
        );
    }
    let argv = words(&["dotnet", "test"]);
    for names in [&[][..], &[""], &["one\ntwo"], &["one\rtwo"], &["one\0two"]] {
        assert_eq!(ADAPTER.failed_only_argv(&argv, &words(names)), None);
    }
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    let argv = words(&["dotnet", "test"]);
    for (names, filter) in [
        (
            words(&[r"Ns.C.M(x: 1) | a=b & c!d~e\f"]),
            r"DisplayName=Ns.C.M\(x: 1\) \| a\=b \& c\!d\~e\\f",
        ),
        (
            fixture_names(ADAPTER.name(), "failed/one-fail.pattern-name").unwrap(),
            r"DisplayName=adds \(1+1\) \| equals \= 2 \& more",
        ),
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&argv, &names),
            Some(words(&["dotnet", "test", "--filter", filter]))
        );
    }
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    let argv = words(&["dotnet", "test"]);
    let names = words(&["A.B.C"]);
    assert!(ADAPTER.failed_only_argv(&argv, &names).is_some());
    let stops: &[&[&str]] = &[
        &["--", "xUnit.StopOnFail=true"],
        &["--", "NUnit.StopOnError=true"],
        &["--", "XUNIT.STOPONFAIL=false"],
        &["--stop-on-fail"],
        &["--maximum-failed-tests", "1"],
    ];
    for args in stops {
        let mut argv = argv.clone();
        argv.extend(words(args));
        assert_eq!(ADAPTER.failed_only_argv(&argv, &names), None, "{args:?}");
    }
}

#[test]
fn a_stop_option_anywhere_or_with_a_colon_refuses_the_narrowing() {
    for command in [
        &["dotnet", "test", "--", "--stop-on-fail", "on"][..],
        &["dotnet", "test", "--", "--maximum-failed-tests", "1"],
        &["dotnet", "test", "--maximum-failed-tests:1"],
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &words(&["A.B.C"])),
            None,
            "{command:?}"
        );
    }
}

#[test]
fn the_colon_form_of_filter_is_an_existing_selection() {
    let names = words(&["A.B.C"]);
    let argv = words(&["dotnet", "test", "--filter:Category=Unit"]);
    assert!(!ADAPTER.is_full_run(&argv));
    assert_eq!(
        ADAPTER.failed_only_argv(&argv, &names),
        Some(words(&[
            "dotnet",
            "test",
            "--filter:(Category=Unit)&(DisplayName=A.B.C)",
        ]))
    );
    for command in [
        &["dotnet", "test", "--filter:a", "--filter", "b"][..],
        &["dotnet", "test", "--filter:"],
    ] {
        assert_eq!(
            ADAPTER.failed_only_argv(&words(command), &names),
            None,
            "{command:?}"
        );
    }
}

#[test]
fn a_compile_error_beside_a_test_failure_names_none() {
    let (stdout, stderr, exit_code) =
        fixture_support::load(ADAPTER.name(), "failed/one-fail.multi");
    for error in [
        "/p/Other.cs(3,9): error CS0103: The name 'x' does not exist [/p/Other.csproj]",
        "MSBUILD : error MSB1009: Project file does not exist.",
    ] {
        let stdout = format!("{error}\n{stdout}");
        let output = RunOutput {
            stdout: &stdout,
            stderr: &stderr,
            exit_code,
        };
        assert_eq!(ADAPTER.failed_tests(&output), None, "{error}");
    }
}
