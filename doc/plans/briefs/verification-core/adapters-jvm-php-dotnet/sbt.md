Read doc/plans/briefs/verification-core/common.md first, whole (decisions D2.5 and the rules). Then this brief. Every decision is settled below: if one is not, or the tree contradicts a statement, stop and report; change nothing on your own.

# adapters-jvm-php-dotnet / sbt

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. You write `loom/src/testrun/adapters/sbt/failed.rs`, its tests and the fixture files for one adapter; no other worker shares your files.

Statements about the repository were read at commit 3d7d3271f. Symbols win over descriptions: run `loom map --outline loom/src/testrun/adapters/sbt.rs` and read the adapter file again at your stage base before editing. This stage runs beside four others; none shares a file with you.

## From plan 1 (in the tree)

`TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>` (default `None`) in `loom/src/testrun/mod.rs`. Check `rg -n 'fn failed_only_argv' loom/src/testrun/mod.rs`. If absent, stop and report. Do not edit `loom/src/testrun/mod.rs`, `failed.rs`, `failed_tests.rs`, `tests.rs` or `rerun*.rs`; plan 1's helper functions in `rerun_argv.rs` are private to it: write your own helpers in your `failed.rs`.

## Files you own

- loom/src/testrun/adapters/sbt.rs
- loom/src/testrun/adapters/sbt/failed.rs
- loom/src/testrun/adapters/sbt/failed_tests.rs
- loom/src/testrun/fixtures/sbt/failed/one-fail.scalatest.stdout
- loom/src/testrun/fixtures/sbt/failed/one-fail.scalatest.stderr
- loom/src/testrun/fixtures/sbt/failed/one-fail.scalatest.meta
- loom/src/testrun/fixtures/sbt/failed/one-fail.two-suites.stdout
- loom/src/testrun/fixtures/sbt/failed/one-fail.two-suites.stderr
- loom/src/testrun/fixtures/sbt/failed/one-fail.two-suites.meta
- loom/src/testrun/fixtures/sbt/PROVENANCE.md
- loom/src/testrun/fixtures/sbt/TESTS.md

## Layout (pinned)

In `loom/src/testrun/adapters/sbt.rs` add `mod failed;` after the imports, and these two methods inside `impl TestRunnerAdapter for Sbt`, after `parse`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, &self.parse(out))
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `loom/src/testrun/adapters/sbt/failed.rs`:

```rust
//! Unproven: written from the documented format
//! The failed ScalaTest tests of an `sbt test` run and the narrowing of its command with `testOnly`.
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

Child modules see the private items of the adapter file: use `super::is_full_task` instead of copying. Dedupe names with the standard library (`HashSet` plus first-seen order), not with `testrun::command::distinct` or `testrun/failed.rs`. Helpers that exist and are public: `crate::testrun::recognize::{command_args, has_flag, positionals, split_double_dash, strip_ansi, combined_output, pattern}` and `crate::testrun::command::{regex_literal, shell_word}`. `command_args(argv, words)` returns the words after the runner words as a suffix of `argv`; the head is `argv[..argv.len() - args.len()]`.

Count rule (D2.5), the last step of `failed_tests`: return `None` when `summary.build_failed`, when no name was found, or when `summary.failed != Some(names.len() as u64)` (the distinct names must number the failures this adapter's own `parse` counts in the same output).

Size: `failed.rs` under 400 lines, every function under 50 lines (test functions too); `failed_tests.rs` has no file cap.

## Evidence and fixtures

Rung 4 (documented format), no runner on the plan host. Copy, byte for byte, the 2 scenarios of `doc/plans/briefs/verification-core/fixtures/sbt/failed/` (`.stdout`, `.stderr`, `.meta`) into `loom/src/testrun/fixtures/sbt/failed/`. The existing scenarios of `fixtures/sbt/` stay as they are. Append the rows of `doc/plans/briefs/verification-core/fixtures/sbt/PROVENANCE.md` to `loom/src/testrun/fixtures/sbt/PROVENANCE.md` (extend; keep the existing text) and add to `TESTS.md` a section "Failure forms (failed/)" with one line per scenario naming its command and the failed tests it holds. The new scenarios sit in a subdirectory so that the existing adapter test, which names the files of `fixtures/sbt/`, does not see them: do not edit it.

Sources: sbt documentation, Testing, https://www.scala-sbt.org/1.x/docs/Testing.html (read 2026-12-20): `testOnly <class>...`, "arguments to the test framework ... following a `--` separator". That page has no failed-run transcript. The ScalaTest line shape is that of the existing `one-fail` fixture. The `Failed tests:` block and the ScalaTest runner option `-t <exact test name>` are written from the author's knowledge; **ScalaTest's runner documentation was not read at plan time. The adapter is unproven.**

| Form | Scenario | Evidence |
| --- | --- | --- |
| assertion failure, several failures in a suite | failed/one-fail.scalatest | documented |
| failures in two suites, one in a package | failed/one-fail.two-suites | documented |
| exception outside an assertion | none | uncovered (same `*** FAILED ***` line, message differs) |
| nested scopes (FunSpec `describe`, FlatSpec subject) | none | uncovered: any `*** FAILED ***` line not of the form `[info] - <text> *** FAILED ***` gives `None` |
| JUnit (junit-interface), MUnit, specs2 | none | uncovered: no ScalaTest line, `None` |
| sbt -error / -warn verbosity | none | uncovered |

## Parser rule: failed_tests

Text = `strip_ansi(combined_output(out))`, read line by line:

1. Class list: the lines after `[error] Failed tests:` that match `^\[error\]\s+([A-Za-z_][\w.$]*)\s*$` (stop at the first line that does not): the fully qualified suite classes.
2. A suite header `^\[info\] ([A-Za-z_][\w.$]*):\s*$` (`[info] FailSpec:`) sets the current suite.
3. A failed top-level test `^\[info\] - (.+) \*\*\* FAILED \*\*\*\s*$` records (current suite, text). Any other line containing `*** FAILED ***` (an indented scope, `*** ABORTED ***` is not read) sets `nested = true`.
4. `None` when `nested`, when there is no recorded test or no class list, or when the suite of a recorded test resolves to anything but exactly one class of the list (class `== header` or ends with `.<header>`). A header whose suite holds no recorded test is ignored: a real run prints the passing suites too, and they are not in the list of failed classes.

Name form: `"<fully qualified class> <test text>"`, for example `example.FailSpec beta fails` and `example.sub.OtherSpec zeta fails` (a class holds no space, so the first space splits it). Distinct, first-seen order. Count rule: `summary.failed` (`Failed N` + `Errors M` of the `Failed: Total ...` line) equals the distinct names.

## Narrowing rule: failed_only_argv

Source: the sbt page above; the `-t` option of the ScalaTest runner (exact test name) is unverified.

1. `args = command_args(argv, &["sbt"])?`; `head = &argv[..argv.len() - args.len()]`. `None` when `failed` is empty.
2. `positionals(&args, &[])` must hold exactly one word and `super::is_full_task(word)` must hold and the word must hold no whitespace (`is_full_task` reads only the first token, so the one word `"test it/test"` would pass it): the one task is `test` or `<project>/test`. Anything else (`testOnly`, `testQuick`, a second command, a quoted multi-word command, no task) gives `None`. This is also the early-stop rule: sbt runs its command words in sequence and stops at the first that fails, so in `sbt a/test b/test` a failure in `a` leaves the tests of `b` unrun, and a rerun by name would pass the criterion without them. One `test` over an aggregate is one command.
3. Split each name at its first space into class and text. `class` must match `^[A-Za-z_][A-Za-z0-9_.]*$`; `text` must be non-empty, equal to its trim, and hold none of `"`, `\`, `;`, newline: else `None`.
4. The new task word: `<prefix>testOnly <classes> -- -t "<text1>" -t "<text2>"`, where `prefix` is the task word without its trailing `test` (`core/` or empty), `classes` the distinct classes space-joined, one `-t "<text>"` per distinct text. The word replaces the task word; every other word of `argv` stays. (sbt parses this one word as its own command line; the caller shell-quotes it.)

| Input argv | failed | Output argv |
| --- | --- | --- |
| `sbt test` | `example.FailSpec beta fails`, `example.FailSpec delta fails` | `sbt`, `testOnly example.FailSpec -- -t "beta fails" -t "delta fails"` |
| `sbt -Dx=y core/test` | `example.sub.OtherSpec zeta fails` | `sbt -Dx=y`, `core/testOnly example.sub.OtherSpec -- -t "zeta fails"` |
| `sbt testOnly example.FailSpec` | any | `None` |
| `sbt test` | `example.FailSpec say "hi"` | `None` |
| `sbt test` | `example.FailSpec a;b` | `None` |
| `sbt "project core" test` | any | `None` |
| `sbt a/test b/test` | any | `None` |

Texts with regex or glob characters (`a.b (x)*`) are safe: `-t` is an exact match, no pattern.

## Tests (`failed_tests.rs`, names pinned; helpers private to the file)

Load fixtures with `crate::testrun::fixture_support::load(adapter_name, "failed/<scenario>")` (returns `(stdout, stderr, exit)`).

- `each_failing_fixture_names_its_failed_tests`: `failed/one-fail.scalatest` names `example.FailSpec beta fails`, `example.FailSpec delta fails`; `failed/one-fail.two-suites` names `example.FailSpec beta fails`, `example.sub.OtherSpec zeta fails`.
- `a_passing_no_match_or_build_error_run_names_none`: existing `one-pass`, `no-match`, `build-error`; the existing `one-fail` and `suite` give `None` (no `Failed tests:` block: assert it).
- `a_foreign_failure_line_names_none`: `cargo-test` and `maven` `one-fail`.
- `a_count_mismatch_names_none`: `failed/one-fail.scalatest` with `Failed 2` edited to `Failed 3`; with one `*** FAILED ***` line deleted; with an added `[info]   - inner *** FAILED ***` line and `Failed 3` (nested): each `None`.
- `a_passing_suite_beside_the_failed_one_is_ignored`: `failed/one-fail.scalatest` with the lines `[info] PassSpec:` and `[info] - alpha passes` inserted before the first `[info] FailSpec:` line still gives its two names.
- `narrowing_keeps_the_other_arguments`: the first two table rows.
- `a_name_with_pattern_characters_selects_only_itself`: the four `None` rows from `sbt testOnly` to `sbt "project core" test` hold; `example.FailSpec a.b (x)*` gives `testOnly example.FailSpec -- -t "a.b (x)*"`.
- `a_command_that_may_stop_early_is_not_narrowed`: `sbt a/test b/test` and `sbt test it/test` give `None`; `sbt a/test` gives `Some`.

## Do not break existing tests

The existing test `documented_sbt_scenarios_parse_and_classify` asserts exactly five scenarios and panics on an unknown name; the new files are in `failed/`, which `scenarios()` does not list. Do not edit it.

## Commands

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/sbt.rs loom/src/testrun/adapters/sbt/failed.rs loom/src/testrun/adapters/sbt/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::sbt
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests
wc -l loom/src/testrun/adapters/sbt.rs loom/src/testrun/adapters/sbt/failed.rs
```

Run no other test and no lint over the whole crate: the stage's gate does.

## Report

Files written with line counts; the commands and their results; every deviation and every fixture line that did not match a rule as written; anything left undone. Sentences you found false in README, skills or doc comments of files you do not own (file and sentinel).

## If the real runner differs

This parser and this narrowing rule are written from the runner's documented format. The runner's own source and expected-output files were not read, and no file was fetched for this brief. Say so in `PROVENANCE.md`, next to the source each documented scenario was written from.

- Where real output differs from the scenarios here, the line rule matches nothing or the count rule disagrees, and `failed_tests` returns `None`: the gate reruns the whole command.
- Where the selector this rule builds is not what the runner accepts, the narrowed command selects no test, runs zero tests, fails to start or prints output the adapter cannot read, and the gate reruns the whole command in the same job (rule G4).
- Neither case reports a failed test as passed. The case this brief cannot rule out is a selector that the runner accepts and that selects other tests than the named one; the completion's own checks and integration-verify's full run are what would catch it, and it is the reason the adapter stays marked unproven.

What would prove this adapter: a captured failing run of sbt recorded under `loom/src/testrun/fixtures/sbt/failed/` with these tests passing on it, or, read by a person with the operator's leave, the runner argument documentation in the scalatest repository (the options that select one test) and a recorded sbt test run.

At run time the adapter is in `testrun::UNPROVEN_FAILED_PARSERS` (stage `verification-skeleton`, which runs beside yours and whose list you do not edit): a rerun by name that rests on your parser is marked in the gate report and counted. Your part of the mark is the first doc-comment line of `failed.rs`, exactly `Unproven: written from the documented format`, and the `documented` rows of `PROVENANCE.md`.
