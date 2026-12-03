use super::{has_option, unconsumed};
use crate::parser::shell_lex::Word;

const VALUE_OPTIONS: &[&str] = &[
    "--config",
    "-c",
    "--reporter",
    "-r",
    "--project",
    "--root",
    "--configuration",
    "--framework",
    "-f",
    "--logger",
    "-l",
    "--settings",
    "-s",
    "--test-dir",
    "-C",
    "-j",
    "--parallel",
    "-pl",
    "-p",
    "--seed",
    "--exclude",
    "-e",
    "--durations",
];

const PHP_FILTERS: &[&str] = &["--filter*", "--group*", "--exclude-group*", "--testsuite*"];
const FILTER: &[&str] = &["--filter", "--filter=*"];
const DART_FILTERS: &[&str] = &[
    "-n",
    "--name*",
    "-N",
    "--plain-name*",
    "-t",
    "--tags*",
    "-x",
    "--exclude-tags*",
];

pub(super) fn blocks(program: &str, args: &[Word]) -> bool {
    let (subcommands, ignored, filters): (&[&str], &[&str], &[&str]) = match program {
        "dotnet" | "swift" => (&["test"], &[], FILTER),
        "mvn" | "mvnw" => (
            &["test", "verify"],
            &["clean", "compile", "package", "install"],
            &["-Dtest=*"],
        ),
        "gradle" | "gradlew" => (
            &["test"],
            &["clean", "build", "check"],
            &["--tests", "--tests=*"],
        ),
        "dart" | "flutter" => (&["test"], &["run"], DART_FILTERS),
        "mix" => (&["test"], &[], &["--only", "--only=*"]),
        "node" => (
            &["--test"],
            &[],
            &[
                "--test-name-pattern",
                "--test-name-pattern=*",
                "--test-only",
            ],
        ),
        _ => return standalone_blocks(program, args),
    };
    unfiltered(args, subcommands, ignored, filters)
}

fn standalone_blocks(program: &str, args: &[Word]) -> bool {
    let (ignored, filters): (&[&str], &[&str]) = match program {
        "vitest" => (
            &["run", "watch"],
            &["-t", "--testNamePattern", "--testNamePattern=*"],
        ),
        "jest" => (
            &[],
            &[
                "-t",
                "--testNamePattern",
                "--testNamePattern=*",
                "--testPathPattern*",
            ],
        ),
        "mocha" => (&[], &["-g", "--grep", "--grep=*"]),
        "rspec" => (&[], &["-e", "--example", "--example=*", "--tag", "--tag=*"]),
        "phpunit" | "pest" => (&[], PHP_FILTERS),
        "ctest" => (&[], &["-R", "--tests-regex", "--tests-regex=*"]),
        "unittest" => (
            &["discover"],
            &[
                "-k*",
                "-s*",
                "-p*",
                "-t*",
                "--start-directory*",
                "--pattern*",
                "--top-level-directory*",
            ],
        ),
        _ => return false,
    };
    unfiltered(args, &[], ignored, filters)
}

pub(super) fn ruby_test_blocks(args: &[Word]) -> bool {
    unfiltered(args, &[], &[], &["-n*", "--name*", "TEST=*", "TESTOPTS=*"])
}

pub(super) fn sbt_blocks(args: &[Word]) -> bool {
    let has_test = args
        .iter()
        .any(|word| word.value == "test" || word.value.ends_with("/test"));
    has_test
        && !args
            .iter()
            .any(|word| word.value.contains("testOnly") || word.value.contains("testQuick"))
}

fn unfiltered(args: &[Word], subcommands: &[&str], ignored: &[&str], filters: &[&str]) -> bool {
    if has_option(args, filters) {
        return false;
    }
    let mut runs_tests = subcommands.is_empty();
    for (_, word) in unconsumed(args, VALUE_OPTIONS) {
        if subcommands.contains(&word) {
            runs_tests = true;
        } else if !word.starts_with('-') && !ignored.contains(&word) {
            return false;
        }
    }
    runs_tests
}
