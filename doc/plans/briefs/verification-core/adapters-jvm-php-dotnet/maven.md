Read doc/plans/briefs/verification-core/common.md first, whole (decisions D2.5 and the rules). Then this brief. Every decision is settled below: if one is not, or the tree contradicts a statement, stop and report; change nothing on your own.

# adapters-jvm-php-dotnet / maven

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. You write `loom/src/testrun/adapters/maven/failed.rs`, its tests and the fixture files for one adapter; no other worker shares your files.

Statements about the repository were read at commit 3d7d3271f. Symbols win over descriptions: run `loom map --outline loom/src/testrun/adapters/maven.rs` and read the adapter file again at your stage base before editing. This stage runs beside four others; none shares a file with you.

## From plan 1 (in the tree)

`TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>` (default `None`) in `loom/src/testrun/mod.rs`. Check `rg -n 'fn failed_only_argv' loom/src/testrun/mod.rs`. If absent, stop and report. Do not edit `loom/src/testrun/mod.rs`, `failed.rs`, `failed_tests.rs`, `tests.rs` or `rerun*.rs`; plan 1's helper functions in `rerun_argv.rs` are private to it: write your own helpers in your `failed.rs`.

## Files you own

- loom/src/testrun/adapters/maven.rs
- loom/src/testrun/adapters/maven/failed.rs
- loom/src/testrun/adapters/maven/failed_tests.rs
- loom/src/testrun/fixtures/maven/failed/one-fail.methods.stdout
- loom/src/testrun/fixtures/maven/failed/one-fail.methods.stderr
- loom/src/testrun/fixtures/maven/failed/one-fail.methods.meta
- loom/src/testrun/fixtures/maven/failed/one-fail.methods-quiet.stdout
- loom/src/testrun/fixtures/maven/failed/one-fail.methods-quiet.stderr
- loom/src/testrun/fixtures/maven/failed/one-fail.methods-quiet.meta
- loom/src/testrun/fixtures/maven/PROVENANCE.md
- loom/src/testrun/fixtures/maven/TESTS.md

## Layout (pinned)

In `loom/src/testrun/adapters/maven.rs` add `mod failed;` after the imports, and these three methods inside `impl TestRunnerAdapter for Maven`, after `parse`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, &self.parse(out))
    }

    fn names_every_failure(&self, _argv: &[String], out: &RunOutput<'_>, names: &[String]) -> bool {
        crate::testrun::accounting::counted(self.parse(out).failed, names.len())
            && failed::ran_every_module(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `loom/src/testrun/adapters/maven/failed.rs`:

```rust
//! Unproven: written from the documented format
//! The failed tests of a Maven Surefire run (per-method failure lines) and the narrowing of its command with `-Dtest`.
pub(super) fn failed_tests(out: &RunOutput<'_>, summary: &RunSummary) -> Option<Vec<String>>
pub(super) fn ran_every_module(out: &RunOutput<'_>) -> bool
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>
```

The first line of the file is exactly `//! Unproven: written from the documented format` (D2.5 c).

End `failed.rs` with:

```rust
#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

Child modules see the private items of the adapter file: use `super::maven_args`, `super::has_test_filter` instead of copying. Dedupe names with the standard library (`HashSet` plus first-seen order), not with `testrun::command::distinct` or `testrun/failed.rs`. Helpers that exist and are public: `crate::testrun::recognize::{command_args, has_flag, positionals, split_double_dash, strip_ansi, combined_output, pattern}` and `crate::testrun::command::{regex_literal, shell_word}`. `command_args(argv, words)` returns the words after the runner words as a suffix of `argv`; the head is `argv[..argv.len() - args.len()]`.

Count rule (D2.5), the last step of `failed_tests`: return `None` when `summary.build_failed`, when no name was found, or when `summary.failed != Some(names.len() as u64)` (the distinct names must number the failures this adapter's own `parse` counts in the same output).

Size: `failed.rs` under 400 lines, every function under 50 lines (test functions too); `failed_tests.rs` has no file cap.

## Evidence and fixtures

Rung 4 (documented format), no runner on the plan host. Copy, byte for byte, the 2 scenarios of `doc/plans/briefs/verification-core/fixtures/maven/failed/` (`.stdout`, `.stderr`, `.meta`) into `loom/src/testrun/fixtures/maven/failed/`. The existing five scenarios of `fixtures/maven/` stay as they are. Append the rows of `doc/plans/briefs/verification-core/fixtures/maven/PROVENANCE.md` to `loom/src/testrun/fixtures/maven/PROVENANCE.md` (extend; keep the existing text) and add to `TESTS.md` a section "Failure forms (failed/)" with one line per scenario naming its command and the failed tests it holds. The new scenarios sit in a subdirectory so that the existing adapter test, which counts and names the files of `fixtures/maven/`, does not see them: do not edit it.

What the existing maven fixtures hold: `one-fail.stdout` and `suite.stdout` at 3d7d3271f name the failing class only (`[INFO] Tests run: 1, Failures: 1, ... <<< FAILURE! -- in example.AlphaTest`), no method; they cannot feed a test-name parser, and stay. What Surefire 3.x prints for a failed method, as written into the new fixtures: a line `[ERROR] <fqcn>.<method> -- Time elapsed: <t> s <<< FAILURE!` (or `<<< ERROR!` for an exception) after the class line, then the throwable; then in the results block `[ERROR] Failures: ` and `[ERROR] Errors: ` each followed by `[ERROR]   <SimpleClass>.<method>:<line> <message>` lines. **These shapes were written from the author's knowledge of Surefire 3.x: the Surefire source (`DefaultReporterFactory`, `WrappedReportEntry`) was not read at plan time. The adapter is unproven and this is its least verified part.** The `-Dtest` syntax is quoted from https://maven.apache.org/surefire/maven-surefire-plugin/examples/single-test.html (read 2026-12-20).

| Form | Scenario | Evidence |
| --- | --- | --- |
| assertion failure, exception, several failures | failed/one-fail.methods | documented (unverified shape) |
| `mvn -q` | failed/one-fail.methods-quiet | documented |
| parameterised and nested JUnit 5 names, TestNG, class-level errors, flaky reruns | none | uncovered: the line rule does not match them and the count rule returns `None` |

## Parser rule: failed_tests

Text = `strip_ansi(combined_output(out))`. Line rule, one per failed method:

```text
(?m)^\[ERROR\] (\S+) -- Time elapsed: [\d.,]+ s <<< (?:FAILURE|ERROR)!\s*$
```

Matches `[ERROR] example.AlphaTest.fails -- Time elapsed: 0.011 s <<< FAILURE!` and `[ERROR] example.AlphaTest.boom -- Time elapsed: 0.002 s <<< ERROR!`. The class line (`[ERROR] Tests run: 3, ... <<< FAILURE! -- in example.AlphaTest`) does not match. Name form: capture 1, `<fully qualified class>.<method>`; it must contain a `.` (else drop it). Distinct. The `Failures:`/`Errors:` summary lines are not read.

Count: the existing `parse` reads the aggregate `Tests run: N, Failures: F, Errors: E, Skipped: S` (INFO or ERROR level) and gives `failed = F + E`. Gap on record (D2.5 f): `mvn -q` and `-Dsurefire.printSummary=false` can hide that line; `parse().failed` is then `None` and `failed_tests` returns `None` (the count rule). `failed/one-fail.methods-quiet` shows `-q` keeping the aggregate on a failing run (ERROR level), so it names its tests.

## Early stop: ran_every_module

Maven stops the reactor at the first failing module: `--fail-fast` is "the default behavior" (https://maven.apache.org/guides/mini/guide-multiple-modules.html). The modules after it never ran their tests; with `--fail-at-end` the modules that depend on the failed one are skipped too. The count rule cannot see it (the failed count and the names agree), and a rerun by name would pass the criterion without those modules. No flag shows it, so the output is judged where the names are recorded: `names_every_failure`, the trait method plan 1 added for exactly this (`loom/src/testrun/mod.rs`; `accounting::counted` is its helper, `pub(super)` in `testrun`, which the adapters reach as `jest.rs` does). The names still show in the gate report; the criterion reruns whole.

`ran_every_module` on `strip_ansi(combined_output(out))` is true only when a line matches `(?m)^\[(?:INFO|ERROR)\] BUILD FAILURE\s*$` (Maven printed its own end of the build; `-q` hides it and with it the reactor summary, so a quiet run answers false) and no line matches `(?m)^\[INFO\] .*\bSKIPPED\s*(?:\[[^\]]*\])?\s*$` (a module of the reactor summary, `[INFO] billing ........................ SKIPPED`) and no line holds `The forked VM terminated` (Surefire's message for a test JVM that died: the tests after it never ran). The reactor summary's lines and that message are written from Maven's documented output, not from a capture: say so in `PROVENANCE.md`.

Known limit: `skipAfterFailureCount` set in a `pom.xml` makes Surefire skip the tests after the count; no line this rule reads shows it. On the command line it is refused (next section).

## Narrowing rule: failed_only_argv

Source: single-test.html above: `-Dtest=Class#method`, several methods `Class#m1+m2`, several classes comma separated, fully qualified class names allowed.

1. `args = super::maven_args(argv)?`; `None` when `failed` is empty or `super::has_test_filter(&args)` (a selection exists), or when a word of `args` contains `skipAfterFailureCount` (`-Dsurefire.skipAfterFailureCount=1`: Surefire skips the tests after the count, https://maven.apache.org/surefire/maven-surefire-plugin/examples/skip-after-failure.html).
2. Each name: `rsplit_once('.')` into class and method. `class` must match `^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)*$`, `method` `^[A-Za-z_][A-Za-z0-9_]*$`. A name with `$`, `*`, `?`, `+`, `,`, `!`, `#`, `[`, `(`, a space or any other character gives `None` for the whole call: those are Surefire pattern characters or have no evidence.
3. Group the methods by class in first-seen order; selector `Class#m1+m2`; join classes with `,`.
4. Result: `args` unchanged, then the one word `-Dtest=<selector>` appended at the end of `argv`. Add no `-Dsurefire.failIfNoSpecifiedTests=false`: in a multi-module build a module without the test then stops the build with "No tests matching pattern", which `parse` reads as not selected, and the gate runs the whole command. That is no substitute for `ran_every_module`: a build that sets `failIfNoSpecifiedTests` to false passes over such a module. A selection that finds nothing never passes a stage.

| Input argv | failed | Output argv |
| --- | --- | --- |
| `mvn test -pl core` | `example.AlphaTest.fails`, `example.AlphaTest.boom`, `example.BetaTest.ok2` | `mvn test -pl core -Dtest=example.AlphaTest#fails+boom,example.BetaTest#ok2` |
| `./mvnw -q verify` | `a.B.c` | `./mvnw -q verify -Dtest=a.B#c` |
| `mvn test -Dtest=Foo` | any | `None` |
| `mvn test -D test=Foo` | any | `None` |
| `mvn test` | `a.B$C.d` | `None` |
| `mvn test` | `a.B.m*` | `None` |
| `mvn clean` | any | `None` |
| `mvn test -Dsurefire.skipAfterFailureCount=1` | any | `None` |

Caveat for the report: `Class#method` selection of JUnit Platform (Jupiter) tests needs Surefire 2.22 or later; an older plugin selects nothing and the whole command runs.

## Tests (`failed_tests.rs`, names pinned; helpers private to the file)

Load fixtures with `crate::testrun::fixture_support::load(adapter_name, "failed/<scenario>")` (returns `(stdout, stderr, exit)`).

- `each_failing_fixture_names_its_failed_tests`: `failed/one-fail.methods` and `failed/one-fail.methods-quiet` name `example.AlphaTest.fails` and `example.AlphaTest.boom`.
- `a_passing_no_match_or_build_error_run_names_none`: existing `one-pass`, `no-match`, `build-error`; and the existing `one-fail` and `suite` also give `None` (they name no method: assert it, it documents the gap).
- `a_foreign_failure_line_names_none`: `cargo-test` and `gradle` `one-fail` fixtures.
- `a_count_mismatch_names_none`: `failed/one-fail.methods` with the aggregate `Failures: 1, Errors: 1` edited to `Failures: 1, Errors: 2` gives `None`; with the aggregate line deleted (the quiet-mode gap) gives `None`; with a parameterised line `[ERROR] example.AlphaTest.adds(int)[2] -- Time elapsed: 0.001 s <<< FAILURE!` added and the aggregate raised to `Failures: 2` gives `None`.
- `narrowing_keeps_the_other_arguments`: the first two table rows.
- `a_name_with_pattern_characters_selects_only_itself`: the rows for `a.B$C.d`, `a.B.m*` and `mvn clean` give `None`; `a.b_1.C2.m_3` gives `-Dtest=a.b_1.C2#m_3`.
- `a_command_that_may_stop_early_is_not_narrowed`: `mvn test -Dsurefire.skipAfterFailureCount=1` gives `None`, `mvn test` `Some`.
- `a_reactor_that_skipped_a_module_does_not_name_every_failure`: through `ADAPTER.names_every_failure`, `failed/one-fail.methods` with its two names is true; the same text with the lines `[INFO] core ............................... FAILURE [  1.2 s]` and `[INFO] billing ............................ SKIPPED` added before `[INFO] BUILD FAILURE` is false; `failed/one-fail.methods-quiet` is false; a wrong number of names is false; the text with the line `[ERROR] The forked VM terminated without properly saying goodbye. VM crash or System.exit called?` added is false. A passed test run's `Skipped: 0` never counts as a skipped module.

## Do not break existing tests

The existing test `documented_surefire_scenarios_classify` asserts exactly five scenarios and panics on an unknown name; the new files are in `failed/`, which `scenarios()` does not list. Do not edit it.

## Commands

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/maven.rs loom/src/testrun/adapters/maven/failed.rs loom/src/testrun/adapters/maven/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::maven
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests
wc -l loom/src/testrun/adapters/maven.rs loom/src/testrun/adapters/maven/failed.rs
```

Run no other test and no lint over the whole crate: the stage's gate does.

## Report

Files written with line counts; the commands and their results; every deviation and every fixture line that did not match a rule as written; anything left undone. Sentences you found false in README, skills or doc comments of files you do not own (file and sentinel).

## If the real runner differs

This parser and this narrowing rule are written from the runner's documented format. The runner's own source and expected-output files were not read, and no file was fetched for this brief. Say so in `PROVENANCE.md`, next to the source each documented scenario was written from.

- Where real output differs from the scenarios here, the line rule matches nothing or the count rule disagrees, and `failed_tests` returns `None`: the gate reruns the whole command.
- Where the selector this rule builds is not what the runner accepts, the narrowed command selects no test, runs zero tests, fails to start or prints output the adapter cannot read, and the gate reruns the whole command in the same job (rule G4).
- Neither case reports a failed test as passed. The case this brief cannot rule out is a selector that the runner accepts and that selects other tests than the named one; the completion's own checks and integration-verify's full run are what would catch it, and it is the reason the adapter stays marked unproven.

What would prove this adapter: a captured failing run of maven recorded under `loom/src/testrun/fixtures/maven/failed/` with these tests passing on it, or, read by a person with the operator's leave, the reporter classes of the maven-surefire repository that print the per-test line and the results summary, and its integration tests' expected log lines.

At run time the adapter is in `testrun::UNPROVEN_FAILED_PARSERS` (stage `verification-skeleton`, which runs beside yours and whose list you do not edit): a rerun by name that rests on your parser is marked in the gate report and counted. Your part of the mark is the first doc-comment line of `failed.rs`, exactly `Unproven: written from the documented format`, and the `documented` rows of `PROVENANCE.md`.
