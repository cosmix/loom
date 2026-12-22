use super::super::ADAPTER;
use super::ran_every_module;
use crate::testrun::fixture_support::{load, words};
use crate::testrun::{RunOutput, TestRunnerAdapter};

const METHODS: &str = "failed/one-fail.methods";
const QUIET_METHODS: &str = "failed/one-fail.methods-quiet";
const NAMES: &str = "example.AlphaTest.fails example.AlphaTest.boom";
const AGGREGATE: &str = "[ERROR] Tests run: 3, Failures: 1, Errors: 1, Skipped: 0";

fn failed_names(stdout: &str, stderr: &str, exit_code: Option<i32>) -> Option<Vec<String>> {
    ADAPTER.failed_tests(&RunOutput {
        stdout,
        stderr,
        exit_code,
    })
}

fn narrow(command: &str, names: &str) -> Option<Vec<String>> {
    ADAPTER.failed_only_argv(&words(command), &words(names))
}

#[test]
fn each_failing_fixture_names_its_failed_tests() {
    for scenario in [METHODS, QUIET_METHODS] {
        let (stdout, stderr, exit) = load(ADAPTER.name(), scenario);
        assert_eq!(
            failed_names(&stdout, &stderr, exit),
            Some(words(NAMES)),
            "{scenario}"
        );
    }
}

#[test]
fn duplicate_colored_failure_lines_keep_first_seen_order() {
    let (stdout, _, exit) = load(ADAPTER.name(), METHODS);
    let stderr = "[ERROR] example.AlphaTest.fails -- Time elapsed: 0.011 s <<< FAILURE!";
    let stdout = stdout.replace(stderr, &format!("\x1b[31m{stderr}\x1b[0m"));
    assert_eq!(failed_names(&stdout, stderr, exit), Some(words(NAMES)));
}

#[test]
fn a_passing_no_match_or_build_error_run_names_none() {
    for scenario in ["one-pass", "no-match", "build-error", "one-fail", "suite"] {
        let (stdout, stderr, exit) = load(ADAPTER.name(), scenario);
        assert_eq!(failed_names(&stdout, &stderr, exit), None, "{scenario}");
    }
}

#[test]
fn a_foreign_failure_line_names_none() {
    for adapter in ["cargo-test", "gradle"] {
        let (stdout, stderr, exit) = load(adapter, "one-fail");
        assert_eq!(failed_names(&stdout, &stderr, exit), None, "{adapter}");
    }
}

#[test]
fn a_count_mismatch_names_none() {
    let (stdout, stderr, exit) = load(ADAPTER.name(), METHODS);
    let parameterized = concat!(
        "[ERROR] example.AlphaTest.adds(int)[2] -- Time elapsed: 0.001 s <<< FAILURE!\n",
        "[ERROR] Tests run: 3, Failures: 2, Errors: 1, Skipped: 0"
    );
    for replacement in [
        "[ERROR] Tests run: 3, Failures: 1, Errors: 2, Skipped: 0",
        "",
        parameterized,
    ] {
        let modified = stdout.replace(&format!("{AGGREGATE}\n"), &format!("{replacement}\n"));
        assert_ne!(modified, stdout);
        assert_eq!(
            failed_names(&modified, &stderr, exit),
            None,
            "{replacement}"
        );
    }
}

#[test]
fn narrowing_keeps_the_other_arguments() {
    for names in [
        "example.AlphaTest.fails example.AlphaTest.boom example.BetaTest.ok2",
        "example.AlphaTest.fails example.BetaTest.ok2 example.AlphaTest.boom",
    ] {
        assert_eq!(
            narrow("mvn test -pl core", names),
            Some(words(
                "mvn test -pl core -Dtest=example.AlphaTest#fails+boom,example.BetaTest#ok2"
            ))
        );
    }
    assert_eq!(
        narrow("./mvnw -q verify", "a.B.c"),
        Some(words("./mvnw -q verify -Dtest=a.B#c"))
    );
}

#[test]
fn a_name_with_pattern_characters_selects_only_itself() {
    assert_eq!(narrow("mvn test", "a.B$C.d"), None);
    assert_eq!(narrow("mvn test", "a.B.m*"), None);
    assert_eq!(narrow("mvn test", "a.B.good a.B.m*"), None);
    assert_eq!(narrow("mvn clean", "a.B.c"), None);
    assert_eq!(
        narrow("mvn test", "a.b_1.C2.m_3"),
        Some(words("mvn test -Dtest=a.b_1.C2#m_3"))
    );
}

#[test]
fn an_existing_selection_or_empty_failure_list_is_not_narrowed() {
    assert_eq!(narrow("mvn test -Dtest=Foo", NAMES), None);
    assert_eq!(narrow("mvn test -D test=Foo", NAMES), None);
    assert_eq!(narrow("mvn test", ""), None);
}

#[test]
fn a_command_that_may_stop_early_is_not_narrowed() {
    assert_eq!(
        narrow("mvn test -Dsurefire.skipAfterFailureCount=1", NAMES),
        None
    );
    assert!(narrow("mvn test", NAMES).is_some());
}

#[test]
fn a_reactor_that_skipped_a_module_does_not_name_every_failure() {
    let argv = words("mvn test");
    let names = words(NAMES);
    let (stdout, stderr, exit_code) = load(ADAPTER.name(), METHODS);
    let accounts_for = |stdout, stderr, names: &[String]| {
        ADAPTER.names_every_failure(
            &argv,
            &RunOutput {
                stdout,
                stderr,
                exit_code,
            },
            names,
        )
    };
    assert!(accounts_for(&stdout, &stderr, &names));
    assert!(!accounts_for(&stdout, &stderr, &names[..1]));

    let skipped = stdout.replace(
        "[INFO] BUILD FAILURE",
        concat!(
            "[INFO] core ............................... FAILURE [  1.2 s]\n",
            "[INFO] billing ............................ SKIPPED\n",
            "[INFO] BUILD FAILURE"
        ),
    );
    assert!(!accounts_for(&skipped, &stderr, &names));

    let (quiet, quiet_stderr, _) = load(ADAPTER.name(), QUIET_METHODS);
    assert!(!accounts_for(&quiet, &quiet_stderr, &names));
    let crash = "[ERROR] The forked VM terminated without properly saying goodbye. VM crash or System.exit called?";
    assert!(!accounts_for(&stdout, crash, &names));
}

#[test]
fn a_test_count_with_skipped_tests_is_not_a_skipped_module() {
    let (passed, stderr, _) = load(ADAPTER.name(), "one-pass");
    let stdout = format!("{passed}\n[INFO] BUILD FAILURE\n");
    assert!(ran_every_module(&RunOutput {
        stdout: &stdout,
        stderr: &stderr,
        exit_code: Some(1),
    }));
}

/// One module of a reactor: a failed test line and the module's aggregate.
fn module(test: &str) -> String {
    format!(
        "[ERROR] {test} -- Time elapsed: 0.001 s <<< FAILURE!\n\
         [ERROR] Tests run: 1, Failures: 1, Errors: 0, Skipped: 0\n"
    )
}

#[test]
fn a_reactor_counts_the_failures_of_every_module() {
    let (stdout, stderr, exit) = load(ADAPTER.name(), METHODS);
    let both = stdout.clone() + &module("example.BetaTest.other");
    assert_eq!(
        failed_names(&both, &stderr, exit),
        Some(words(&format!("{NAMES} example.BetaTest.other")))
    );
    let unnamed = "[ERROR] Tests run: 1, Failures: 1, Errors: 0, Skipped: 0\n";
    let beside = unnamed.to_owned() + &stdout;
    assert_eq!(failed_names(&beside, &stderr, exit), None);
}

#[test]
fn an_unselectable_failed_method_in_another_module_names_none() {
    let (stdout, stderr, exit) = load(ADAPTER.name(), METHODS);
    for test in [
        "example.core.MathTest.adds(int)[1]",
        "example.core.MathTest.adds(int, int)[1]",
        "a.Outer$Inner.m",
    ] {
        let beside = module(test) + &stdout;
        assert_eq!(failed_names(&beside, &stderr, exit), None, "{test}");
    }
}

#[test]
fn a_class_level_error_line_names_none() {
    let (stdout, stderr, exit) = load(ADAPTER.name(), METHODS);
    let class_level = stdout.replace(
        "example.AlphaTest.boom -- Time",
        "example.AlphaTest -- Time",
    );
    assert_ne!(class_level, stdout);
    assert_eq!(failed_names(&class_level, &stderr, exit), None);
}

#[test]
fn a_compile_error_beside_a_test_failure_names_none() {
    let (stdout, stderr, exit) = load(ADAPTER.name(), METHODS);
    let beside = format!("{stdout}[ERROR] COMPILATION ERROR : \n");
    assert_eq!(failed_names(&beside, &stderr, exit), None);
}
