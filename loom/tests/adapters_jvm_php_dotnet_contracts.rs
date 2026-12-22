//! Contracts of the failed-test names and the narrowed commands of the
//! dotnet-test, gradle, maven, sbt, phpunit and pest adapters.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use loom::testrun::{registry, RunOutput, TestRunnerAdapter};

/// One recorded run.
struct Run {
    stdout: String,
    stderr: String,
    exit: i32,
}

impl Run {
    /// Load `loom/src/testrun/fixtures/<adapter>/<scenario>.{stdout,stderr,meta}`.
    fn load(adapter: &str, scenario: &str) -> Self {
        let read = |extension: &str| {
            let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("src/testrun/fixtures")
                .join(adapter)
                .join(format!("{scenario}.{extension}"));
            fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
        };
        let exit = read("meta")
            .lines()
            .find_map(|line| line.strip_prefix("exit:"))
            .and_then(|code| code.trim().parse().ok())
            .unwrap_or_else(|| panic!("{adapter} {scenario}: no exit code in its .meta"));
        Self {
            stdout: read("stdout"),
            stderr: read("stderr"),
            exit,
        }
    }

    fn output(&self) -> RunOutput<'_> {
        RunOutput {
            stdout: &self.stdout,
            stderr: &self.stderr,
            exit_code: Some(self.exit),
        }
    }

    /// The same run with the last `from` of its stdout replaced by `to`.
    fn with_last_replaced(mut self, from: &str, to: &str) -> Self {
        let start = self
            .stdout
            .rfind(from)
            .unwrap_or_else(|| panic!("the recorded run holds no {from:?}"));
        self.stdout.replace_range(start..start + from.len(), to);
        self
    }
}

/// A failing run whose output names every failed test.
struct FailingRun {
    adapter: &'static str,
    scenario: &'static str,
    names: &'static [&'static str],
    /// The failed count as the adapter's `parse` reads it, and one higher.
    count: (&'static str, &'static str),
}

const FAILING_RUNS: [FailingRun; 6] = [
    FailingRun {
        adapter: "dotnet-test",
        scenario: "failed/one-fail.multi",
        names: &[
            "FixtureDotnet.FixtureTests.BetaFails",
            "FixtureDotnet.ErrorTests.Throws",
            "FixtureDotnet.Outer+Inner.NestedFails",
            "FixtureDotnet.TheoryTests.Adds(a: 1, b: 2)",
            "has some spaces",
            "adds (1+1) | equals = 2 & more",
            "FixtureDotnet.TheoryTests.Adds(a: 3, b: 4)",
        ],
        count: ("Failed:     7", "Failed:     8"),
    },
    FailingRun {
        adapter: "gradle",
        scenario: "failed/one-fail.multi",
        names: &[
            "sample.AlphaTest > fails()",
            "sample.AlphaTest > boom()",
            "sample.BetaTest > adds two numbers",
        ],
        count: ("3 failed", "4 failed"),
    },
    FailingRun {
        adapter: "maven",
        scenario: "failed/one-fail.methods",
        names: &["example.AlphaTest.fails", "example.AlphaTest.boom"],
        count: ("Failures: 1, Errors: 1", "Failures: 1, Errors: 2"),
    },
    FailingRun {
        adapter: "sbt",
        scenario: "failed/one-fail.scalatest",
        names: &[
            "example.FailSpec beta fails",
            "example.FailSpec delta fails",
        ],
        count: ("Failed 2", "Failed 3"),
    },
    FailingRun {
        adapter: "phpunit",
        scenario: "failed/one-fail.multi",
        names: &["ExampleTest::testBoom", "ExampleTest::testBetaFails"],
        count: ("Failures: 1", "Failures: 2"),
    },
    FailingRun {
        adapter: "pest",
        scenario: "failed/one-fail.multi",
        names: &[
            r"Tests\Feature\ExampleTest > beta fails",
            r"Tests\Feature\ExampleTest > it can add numbers",
        ],
        count: ("2 failed", "3 failed"),
    },
];

/// An adapter, one name its narrowing rule accepts, the commands that run every
/// test, and the commands that may end before every test ran.
type EarlyStops = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

const EARLY_STOPS: [EarlyStops; 6] = [
    (
        "gradle",
        "a.B > m()",
        &["gradle :test", "gradle test --continue"],
        &["gradle test"],
    ),
    (
        "maven",
        "a.B.m",
        &["mvn test"],
        &["mvn test -Dsurefire.skipAfterFailureCount=1"],
    ),
    (
        "sbt",
        "example.FailSpec beta fails",
        &["sbt a/test"],
        &["sbt a/test b/test"],
    ),
    (
        "phpunit",
        "ExampleTest::testA",
        &["vendor/bin/phpunit tests"],
        &["vendor/bin/phpunit --stop-on-failure tests"],
    ),
    (
        "pest",
        r"A\B > it adds",
        &["vendor/bin/pest tests"],
        &[
            "vendor/bin/pest --stop-on-defect tests",
            "vendor/bin/pest --retry tests",
        ],
    ),
    (
        "dotnet-test",
        "A.B.C",
        &["dotnet test"],
        &["dotnet test -- xUnit.StopOnFail=true"],
    ),
];

fn adapter(name: &str) -> &'static dyn TestRunnerAdapter {
    registry::by_name(name).unwrap_or_else(|| panic!("no adapter is named {name}"))
}

fn owned(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| word.to_string()).collect()
}

/// Assert that the run names exactly its failed tests, each once, and that the
/// adapter's own count confirms them.
fn assert_names_its_failed_tests(case: &FailingRun) {
    let label = format!("{} {}", case.adapter, case.scenario);
    let run = Run::load(case.adapter, case.scenario);
    assert_eq!(run.exit, 1, "{label}: exit code");
    let summary = adapter(case.adapter).parse(&run.output());
    assert!(!summary.build_failed, "{label}: read as a build failure");
    assert_eq!(
        summary.failed,
        Some(case.names.len() as u64),
        "{label}: failed count"
    );

    let names = adapter(case.adapter)
        .failed_tests(&run.output())
        .unwrap_or_else(|| panic!("{label}: names no failed test"));
    let found: BTreeSet<&str> = names.iter().map(String::as_str).collect();
    let expected: BTreeSet<&str> = case.names.iter().copied().collect();
    assert_eq!(found, expected, "{label}");
    assert_eq!(names.len(), expected.len(), "{label}: a name is repeated");
}

/// `failed_only_argv` of an argv the adapter must recognise, so that a `None`
/// comes from the narrowing rule.
fn narrowed(name: &str, argv: &[&str], failed: &[&str]) -> Option<Vec<String>> {
    let argv = owned(argv);
    assert!(
        adapter(name).recognizes(&argv),
        "{name} does not recognise {argv:?}"
    );
    adapter(name).failed_only_argv(&argv, &owned(failed))
}

fn assert_narrows(name: &str, argv: &[&str], failed: &[&str], expected: &[&str]) {
    assert_eq!(
        narrowed(name, argv, failed),
        Some(owned(expected)),
        "{name}: {argv:?}"
    );
}

fn assert_refuses(name: &str, argv: &[&str], failed: &[&str]) {
    assert_eq!(
        narrowed(name, argv, failed),
        None,
        "{name}: {argv:?} must not be narrowed to {failed:?}"
    );
}

/// The names of the adapter's entry in [`FAILING_RUNS`].
fn recorded_names(name: &str) -> &'static [&'static str] {
    FAILING_RUNS
        .iter()
        .find(|case| case.adapter == name)
        .unwrap_or_else(|| panic!("no failing run for {name}"))
        .names
}

fn assert_flags_survive_the_narrowing() {
    assert_narrows(
        "dotnet-test",
        &["dotnet", "test", "-v", "q"],
        recorded_names("dotnet-test"),
        &[
            "dotnet",
            "test",
            "-v",
            "q",
            "--filter",
            concat!(
                r"DisplayName=FixtureDotnet.FixtureTests.BetaFails",
                r"|DisplayName=FixtureDotnet.ErrorTests.Throws",
                r"|DisplayName=FixtureDotnet.Outer+Inner.NestedFails",
                r"|DisplayName=FixtureDotnet.TheoryTests.Adds\(a: 1, b: 2\)",
                r"|DisplayName=has some spaces",
                r"|DisplayName=adds \(1+1\) \| equals \= 2 \& more",
                r"|DisplayName=FixtureDotnet.TheoryTests.Adds\(a: 3, b: 4\)",
            ),
        ],
    );
    assert_narrows(
        "gradle",
        &["./gradlew", ":test", "--info"],
        &["sample.AlphaTest > fails()"],
        &[
            "./gradlew",
            ":test",
            "--tests",
            "sample.AlphaTest.fails",
            "--info",
        ],
    );
    assert_narrows(
        "maven",
        &["mvn", "test", "-pl", "core"],
        recorded_names("maven"),
        &[
            "mvn",
            "test",
            "-pl",
            "core",
            "-Dtest=example.AlphaTest#fails+boom",
        ],
    );
}

fn assert_flags_survive_the_narrowing_of_sbt_and_php() {
    assert_narrows(
        "sbt",
        &["sbt", "-Dx=y", "test"],
        recorded_names("sbt"),
        &[
            "sbt",
            "-Dx=y",
            r#"testOnly example.FailSpec -- -t "beta fails" -t "delta fails""#,
        ],
    );
    assert_narrows(
        "phpunit",
        &["vendor/bin/phpunit", "--colors=always"],
        recorded_names("phpunit"),
        &[
            "vendor/bin/phpunit",
            "--filter",
            r"~\A(?:ExampleTest::testBoom|ExampleTest::testBetaFails)\z~",
            "--colors=always",
        ],
    );
    assert_narrows(
        "pest",
        &["vendor/bin/pest", "--compact"],
        recorded_names("pest"),
        &[
            "vendor/bin/pest",
            "--filter",
            concat!(
                r"~\A(?:Tests\\Feature\\ExampleTest::beta fails",
                r"|Tests\\Feature\\ExampleTest::it can add numbers)\z~",
            ),
            "--compact",
        ],
    );
}

fn assert_a_second_selection_is_refused() {
    let gradle = "sample.AlphaTest > fails()";
    let selected: [(&str, &[&str], &[&str]); 6] = [
        (
            "phpunit",
            &["vendor/bin/phpunit", "--colors=always", "--filter", "x"],
            recorded_names("phpunit"),
        ),
        (
            "pest",
            &["vendor/bin/pest", "--compact", "--filter", "x"],
            recorded_names("pest"),
        ),
        (
            "gradle",
            &["./gradlew", ":test", "--tests", "X", "--info"],
            &[gradle],
        ),
        (
            "maven",
            &["mvn", "test", "-pl", "core", "-Dtest=Foo"],
            recorded_names("maven"),
        ),
        (
            "sbt",
            &["sbt", "-Dx=y", "testOnly", "example.FailSpec"],
            recorded_names("sbt"),
        ),
        (
            "sbt",
            &["sbt", "-Dx=y", "testOnly example.FailSpec"],
            recorded_names("sbt"),
        ),
    ];
    for (name, argv, failed) in selected {
        assert_refuses(name, argv, failed);
    }
    assert_refuses(
        "gradle",
        &["./gradlew", ":test", "--info"],
        &[gradle, "sample.AlphaTest > boom()"],
    );
}

/// `dotnet test` is the one runner here whose filter syntax can intersect the
/// criterion's selection with the failed names.
fn assert_dotnet_intersects_its_filter() {
    let failed = ["A.B.C"];
    assert_narrows(
        "dotnet-test",
        &["dotnet", "test", "--filter", "Category=Unit"],
        &failed,
        &[
            "dotnet",
            "test",
            "--filter",
            "(Category=Unit)&(DisplayName=A.B.C)",
        ],
    );
    assert_narrows(
        "dotnet-test",
        &["dotnet", "test", "--filter=Category=Unit"],
        &failed,
        &[
            "dotnet",
            "test",
            "--filter=(Category=Unit)&(DisplayName=A.B.C)",
        ],
    );
    assert_refuses(
        "dotnet-test",
        &[
            "dotnet",
            "test",
            "--filter",
            "Category=Unit",
            "--filter",
            "Category=Fast",
        ],
        &failed,
    );
}

/// Maven stops its reactor at the first failing module without a flag, so the
/// output decides whether the names account for every failure.
fn assert_maven_judges_the_reactor() {
    let maven = adapter("maven");
    let argv = owned(&["mvn", "test"]);
    let names = owned(recorded_names("maven"));
    let whole = Run::load("maven", "failed/one-fail.methods");
    assert!(
        maven.names_every_failure(&argv, &whole.output(), &names),
        "a build that ran to its end names every failure"
    );

    let skipped = whole.with_last_replaced(
        "[INFO] BUILD FAILURE",
        "[INFO] core .... FAILURE [  1.2 s]\n[INFO] billing .... SKIPPED\n[INFO] BUILD FAILURE",
    );
    let quiet = Run::load("maven", "failed/one-fail.methods-quiet");
    for (label, run) in [("a skipped module", skipped), ("a quiet run", quiet)] {
        assert_eq!(
            maven.parse(&run.output()).failed,
            Some(names.len() as u64),
            "{label}: the count alone must not refuse it"
        );
        assert!(
            !maven.names_every_failure(&argv, &run.output(), &names),
            "{label} hides tests that never ran"
        );
    }
}

#[test]
fn jvm_php_dotnet_adapters_name_their_failed_tests() {
    for case in &FAILING_RUNS {
        assert_names_its_failed_tests(case);
        for scenario in ["one-pass", "no-match"] {
            let run = Run::load(case.adapter, scenario);
            assert_eq!(
                adapter(case.adapter).failed_tests(&run.output()),
                None,
                "{} {scenario} has no failed test",
                case.adapter
            );
        }
    }
}

#[test]
fn a_count_that_disagrees_with_the_names_narrows_nothing() {
    for case in &FAILING_RUNS {
        assert_names_its_failed_tests(case);

        let (count, raised) = case.count;
        let run = Run::load(case.adapter, case.scenario).with_last_replaced(count, raised);
        let summary = adapter(case.adapter).parse(&run.output());
        assert_eq!(
            summary.failed,
            Some(case.names.len() as u64 + 1),
            "{}: the edit must raise the count the adapter reads",
            case.adapter
        );
        assert_eq!(
            adapter(case.adapter).failed_tests(&run.output()),
            None,
            "{}: one failed test has no name",
            case.adapter
        );
    }
}

#[test]
fn a_narrowed_argv_keeps_the_criterions_arguments_and_refuses_a_second_selection() {
    assert_flags_survive_the_narrowing();
    assert_flags_survive_the_narrowing_of_sbt_and_php();
    assert_a_second_selection_is_refused();
    assert_dotnet_intersects_its_filter();
}

#[test]
fn jvm_php_dotnet_early_stops_are_never_narrowed() {
    for (name, failed, complete, stopping) in EARLY_STOPS {
        for command in complete {
            let argv: Vec<&str> = command.split(' ').collect();
            assert!(
                narrowed(name, &argv, &[failed]).is_some(),
                "{command} runs every test and must be narrowed to {failed:?}"
            );
        }
        for command in stopping {
            let argv: Vec<&str> = command.split(' ').collect();
            assert_refuses(name, &argv, &[failed]);
        }
    }
    assert_maven_judges_the_reactor();
}
