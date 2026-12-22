Read doc/plans/briefs/verification-core/common.md first, whole (decisions D2.5 and the rules). Then this brief. Every decision is settled below: if one is not, or the tree contradicts a statement, stop and report; change nothing on your own.

# adapters-jvm-php-dotnet / gradle

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. You write `loom/src/testrun/adapters/gradle/failed.rs`, its tests and the fixture files for one adapter; no other worker shares your files.

Statements about the repository were read at commit 3d7d3271f. Symbols win over descriptions: run `loom map --outline loom/src/testrun/adapters/gradle.rs` and read the adapter file again at your stage base before editing. This stage runs beside four others; none shares a file with you.

## From plan 1 (in the tree)

`TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>` (default `None`) in `loom/src/testrun/mod.rs`. Check `rg -n 'fn failed_only_argv' loom/src/testrun/mod.rs`. If absent, stop and report. Do not edit `loom/src/testrun/mod.rs`, `failed.rs`, `failed_tests.rs`, `tests.rs` or `rerun*.rs`; plan 1's helper functions in `rerun_argv.rs` are private to it: write your own helpers in your `failed.rs`.

## Files you own

- loom/src/testrun/adapters/gradle.rs
- loom/src/testrun/adapters/gradle/failed.rs
- loom/src/testrun/adapters/gradle/failed_tests.rs
- loom/src/testrun/fixtures/gradle/failed/one-fail.multi.stdout
- loom/src/testrun/fixtures/gradle/failed/one-fail.multi.stderr
- loom/src/testrun/fixtures/gradle/failed/one-fail.multi.meta
- loom/src/testrun/fixtures/gradle/failed/one-fail.junit4.stdout
- loom/src/testrun/fixtures/gradle/failed/one-fail.junit4.stderr
- loom/src/testrun/fixtures/gradle/failed/one-fail.junit4.meta
- loom/src/testrun/fixtures/gradle/failed/one-fail.nested.stdout
- loom/src/testrun/fixtures/gradle/failed/one-fail.nested.stderr
- loom/src/testrun/fixtures/gradle/failed/one-fail.nested.meta
- loom/src/testrun/fixtures/gradle/PROVENANCE.md
- loom/src/testrun/fixtures/gradle/TESTS.md

## Layout (pinned)

In `loom/src/testrun/adapters/gradle.rs` add `mod failed;` after the imports, and these two methods inside `impl TestRunnerAdapter for Gradle`, after `parse`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, &self.parse(out))
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `loom/src/testrun/adapters/gradle/failed.rs`:

```rust
//! Unproven: written from the documented format
//! The failed tests of a Gradle test run (default console logging) and the narrowing of its command with `--tests`.
pub(super) fn failed_tests(out: &RunOutput<'_>, summary: &RunSummary) -> Option<Vec<String>>
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>
```

The first line of the file is exactly `//! Unproven: written from the documented format` (D2.5 c).

End `failed.rs` with:

```rust
#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

Child modules see the private items of the adapter file: use `super::gradle_args`, `super::VALUE_FLAGS`, `super::is_test_task` instead of copying. Dedupe names with the standard library (`HashSet` plus first-seen order), not with `testrun::command::distinct` or `testrun/failed.rs`. Helpers that exist and are public: `crate::testrun::recognize::{command_args, has_flag, positionals, split_double_dash, strip_ansi, combined_output, pattern}` and `crate::testrun::command::{regex_literal, shell_word}`. `command_args(argv, words)` returns the words after the runner words as a suffix of `argv`; the head is `argv[..argv.len() - args.len()]`.

Count rule (D2.5), the last step of `failed_tests`: return `None` when `summary.build_failed`, when no name was found, or when `summary.failed != Some(names.len() as u64)` (the distinct names must number the failures this adapter's own `parse` counts in the same output).

Size: `failed.rs` under 400 lines, every function under 50 lines (test functions too); `failed_tests.rs` has no file cap.

## Evidence and fixtures

Rung 4 (documented format), no runner on the plan host. Copy, byte for byte, the 3 scenarios of `doc/plans/briefs/verification-core/fixtures/gradle/failed/` (`.stdout`, `.stderr`, `.meta`) into `loom/src/testrun/fixtures/gradle/failed/`. The existing five scenarios of `fixtures/gradle/` stay as they are. Append the rows of `doc/plans/briefs/verification-core/fixtures/gradle/PROVENANCE.md` to `loom/src/testrun/fixtures/gradle/PROVENANCE.md` (extend; keep the existing text) and add to `TESTS.md` a section "Failure forms (failed/)" with one line per scenario naming its command and the failed tests it holds. The new scenarios sit in a subdirectory so that the existing adapter test, which counts and names the files of `fixtures/gradle/`, does not see them: do not edit it.

Source of the format: Gradle user manual, Testing in Java and JVM projects, https://docs.gradle.org/current/userguide/java_testing.html (LIFECYCLE log level prints test failures, exception format SHORT); TestLoggingContainer, https://docs.gradle.org/current/dsl/org.gradle.api.tasks.testing.logging.TestLoggingContainer.html (`displayGranularity` 2 shows `org.someClass > org.someMethod`); `AbstractTestLogger.getEventPath` in gradle/gradle (names joined by ` > `, event name `FAILED`). Read 2026-12-20.

| Form | Scenario | Evidence |
| --- | --- | --- |
| assertion failure | existing one-fail; failed/one-fail.multi | documented |
| exception outside an assertion | failed/one-fail.multi (boom) | documented |
| several failures | failed/one-fail.multi | documented |
| JUnit 4 name | failed/one-fail.junit4 | documented |
| nested class | failed/one-fail.nested | documented |
| display name with spaces | failed/one-fail.multi | documented; narrowing refuses it |
| --info / --debug, parameterised tests, custom testLogging | none | uncovered: the parser returns `None` when its count disagrees |
| captured run | none | none exists: **unproven** |

## Parser rule: failed_tests

Text = `strip_ansi(combined_output(out))`. Line rule (unindented, so the indented exception lines never match; `> Task :test FAILED` has no later ` > `):

```text
(?m)^(\S[^\r\n]*? > [^\r\n]+?) FAILED[ \t]*\r?$
```

Matches: `sample.AlphaTest > fails() FAILED` (name `sample.AlphaTest > fails()`), `sample.OldTest > fails FAILED`, `sample.BetaTest > adds two numbers FAILED`, `sample.OuterTest$InnerTest > inner() FAILED`, and the existing `AlphaTest > fails() FAILED`. Name form: the printed event path (capture 1): `<class> > <test display name>`. Distinct, first-seen order. `None` for a passing run, `no-match`, `build-error`, other runners' output, and when `summary.failed` (from `N tests completed, M failed`) differs from the distinct names.

## Narrowing rule: failed_only_argv

CLI source: https://docs.gradle.org/current/userguide/java_testing.html, "Test filtering": `--tests` takes a class or method pattern, `*` is the only wildcard, several `--tests` options all apply, and the option belongs to the task before it (`gradle test --tests X`).

1. `args = super::gradle_args(argv)?`; `head = &argv[..argv.len() - args.len()]`.
2. `None` when `failed` is empty or `has_flag(&args, "--tests")` (a selection exists; adding to it would widen it).
   **One name only:** `None` when step 3 leaves more than one distinct selector. A passing Gradle run prints no test count (`parse` answers `executed: Some(1)`, a lower bound), so the gate, which wants as many executed tests as names, could never hold a pass over two names, and with several `--tests` a name that matched nothing would not show. With one name an unmatched filter ends the build (`No tests found for given includes`), which `parse` reads as nothing selected, and the whole command runs.
3. Each name must be `<class> > <test>` (`split_once(" > ")`, test holds no further ` > `). `class` must match `^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)*$` (no `$`, no `*`); `test` must match `^[A-Za-z_][A-Za-z0-9_]*(\(\))?$`, the method is `test` without a trailing `()`. Any other name (display name with spaces, parameterised invocation, nested class) gives `None` for the whole call. The selector is `class.method`; dedupe.
4. Find the task word: walk `args` skipping the value after each flag of `super::VALUE_FLAGS` and every word that starts with `-`; the words left are task names. Exactly one of them must satisfy `super::is_test_task` and every other one must be `clean`, else `None` (another task could run other tests whole, or a failing narrowed task would hide behind it). Let `i` be the index in `args` of the test task.
   **Early stop:** `None` unless the test task is a path that starts with `:` or `args` has `--continue` (and no `--no-continue`). "By default, Gradle aborts execution and fails the build when any task fails" (https://docs.gradle.org/current/userguide/command_line_interface.html), and a bare `test` names the test task of every project under the current directory: after a failure in the first, the tests of the others never ran, the output does not say that they exist, and a rerun by name would pass the criterion without them. A path names one task; with `--continue` the other projects' test tasks still run. A bare `gradle test` therefore reruns whole. `--fail-fast` is refused by plan 1's `stops_early`. Known limits: `failFast = true` in a build script, and with `--continue` a test task the build makes depend on the failed one.
5. Result: `head + args[..=i] + ["--tests", s1] + args[i+1..]`.

| Input argv | failed | Output argv |
| --- | --- | --- |
| `./gradlew test --continue --info` | `sample.AlphaTest > fails()` | `./gradlew test --tests sample.AlphaTest.fails --continue --info` |
| `./gradlew test --continue --info` | `sample.AlphaTest > fails()`, `sample.AlphaTest > boom()` | `None` |
| `gradle clean :app:test -p svc` | `sample.OldTest > fails` | `gradle clean :app:test --tests sample.OldTest.fails -p svc` |
| `gradle :test --tests X` | any | `None` |
| `gradle :test --tests=X` | any | `None` |
| `gradle :test` | `sample.BetaTest > adds two numbers` | `None` |
| `gradle :test` | `sample.OuterTest$InnerTest > inner()` | `None` |
| `gradle :test integrationTest` | any | `None` |
| `gradle :test` | `a.B > m*()` | `None` |
| `./gradlew test`, `gradle clean test -p svc` | `a.B > m()` | `None` |

A name holds no pattern character after step 3, so a selector matches only that method.

## Tests (`failed_tests.rs`, names pinned; helpers private to the file)

Load fixtures with `crate::testrun::fixture_support::load(adapter_name, "failed/<scenario>")` (returns `(stdout, stderr, exit)`).

- `each_failing_fixture_names_its_failed_tests`: `failed/one-fail.multi` names `sample.AlphaTest > fails()`, `sample.AlphaTest > boom()`, `sample.BetaTest > adds two numbers`; `failed/one-fail.junit4` `sample.OldTest > fails`; `failed/one-fail.nested` `sample.OuterTest$InnerTest > inner()`; the existing `one-fail` and `suite` name `AlphaTest > fails()`.
- `a_passing_no_match_or_build_error_run_names_none`: existing `one-pass`, `no-match`, `build-error`.
- `a_foreign_failure_line_names_none`: `cargo-test` and `pytest` `one-fail` give `None`.
- `a_count_mismatch_names_none`: `failed/one-fail.multi` with the count line `3 failed` edited to `4 failed`, and with one `FAILED` event line removed, give `None`.
- `narrowing_keeps_the_other_arguments`: the first and the third table rows.
- `two_names_are_not_narrowed_because_a_pass_prints_no_count`: the second table row; and `ADAPTER.parse` of `> Task :test\n\nBUILD SUCCESSFUL in 1s\n` (exit 0) has `executed == Some(1)` while `ADAPTER.counted_tests` of two names is 2.
- `a_name_with_pattern_characters_selects_only_itself`: the four rows for a name with spaces, a nested class, a second test task and `m*()` give `None`; on `gradle :test` a fully-qualified name with digits and underscores (`a.b_1.C2 > m_3()`) gives `a.b_1.C2.m_3`.
- `a_command_that_may_stop_early_is_not_narrowed`: `a.B > m()` on `gradle test`, `./gradlew clean test`, `gradle test --no-continue` gives `None`; on `gradle :test`, `gradle :app:test`, `gradle test --continue` it gives `Some`.

## Do not break existing tests

The existing test `documented_gradle_scenarios_classify` asserts exactly five scenarios and panics on an unknown name; the new files are in `failed/`, which `scenarios()` does not list. Do not edit it.

## Commands

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/gradle.rs loom/src/testrun/adapters/gradle/failed.rs loom/src/testrun/adapters/gradle/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::gradle
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests
wc -l loom/src/testrun/adapters/gradle.rs loom/src/testrun/adapters/gradle/failed.rs
```

Run no other test and no lint over the whole crate: the stage's gate does.

## Report

Files written with line counts; the commands and their results; every deviation and every fixture line that did not match a rule as written; anything left undone. Sentences you found false in README, skills or doc comments of files you do not own (file and sentinel).

## If the real runner differs

This parser and this narrowing rule are written from the runner's documented format. The runner's own source and expected-output files were not read, and no file was fetched for this brief. Say so in `PROVENANCE.md`, next to the source each documented scenario was written from.

- Where real output differs from the scenarios here, the line rule matches nothing or the count rule disagrees, and `failed_tests` returns `None`: the gate reruns the whole command.
- Where the selector this rule builds is not what the runner accepts, the narrowed command selects no test, runs zero tests, fails to start or prints output the adapter cannot read, and the gate reruns the whole command in the same job (rule G4).
- Neither case reports a failed test as passed. The case this brief cannot rule out is a selector that the runner accepts and that selects other tests than the named one; the completion's own checks and integration-verify's full run are what would catch it, and it is the reason the adapter stays marked unproven.

What would prove this adapter: a captured failing run of gradle recorded under `loom/src/testrun/fixtures/gradle/failed/` with these tests passing on it, or, read by a person with the operator's leave, the test logger source of the gradle repository (the class that prints a test's event path and FAILED) and its documentation samples with expected output.

At run time the adapter is in `testrun::UNPROVEN_FAILED_PARSERS` (stage `verification-skeleton`, which runs beside yours and whose list you do not edit): a rerun by name that rests on your parser is marked in the gate report and counted. Your part of the mark is the first doc-comment line of `failed.rs`, exactly `Unproven: written from the documented format`, and the `documented` rows of `PROVENANCE.md`.
