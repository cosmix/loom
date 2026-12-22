Read doc/plans/briefs/verification-core/common.md first, whole (decisions D2.5 and the rules). Then this brief. Every decision is settled below: if one is not, or the tree contradicts a statement, stop and report; change nothing on your own.

# adapters-jvm-php-dotnet / phpunit

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. You write `loom/src/testrun/adapters/phpunit/failed.rs`, its tests and the fixture files for one adapter; no other worker shares your files.

Statements about the repository were read at commit 3d7d3271f. Symbols win over descriptions: run `loom map --outline loom/src/testrun/adapters/phpunit.rs` and read the adapter file again at your stage base before editing. This stage runs beside four others; none shares a file with you.

## From plan 1 (in the tree)

`TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>` (default `None`) in `loom/src/testrun/mod.rs`. Check `rg -n 'fn failed_only_argv' loom/src/testrun/mod.rs`. If absent, stop and report. Do not edit `loom/src/testrun/mod.rs`, `failed.rs`, `failed_tests.rs`, `tests.rs` or `rerun*.rs`; plan 1's helper functions in `rerun_argv.rs` are private to it: write your own helpers in your `failed.rs`.

## Files you own

- loom/src/testrun/adapters/phpunit.rs
- loom/src/testrun/adapters/phpunit/failed.rs
- loom/src/testrun/adapters/phpunit/failed_tests.rs
- loom/src/testrun/fixtures/phpunit/failed/one-fail.multi.stdout
- loom/src/testrun/fixtures/phpunit/failed/one-fail.multi.stderr
- loom/src/testrun/fixtures/phpunit/failed/one-fail.multi.meta
- loom/src/testrun/fixtures/phpunit/failed/one-fail.data-set.stdout
- loom/src/testrun/fixtures/phpunit/failed/one-fail.data-set.stderr
- loom/src/testrun/fixtures/phpunit/failed/one-fail.data-set.meta
- loom/src/testrun/fixtures/phpunit/PROVENANCE.md
- loom/src/testrun/fixtures/phpunit/TESTS.md

## Layout (pinned)

In `loom/src/testrun/adapters/phpunit.rs` add `mod failed;` after the imports, and these two methods inside `impl TestRunnerAdapter for Phpunit`, after `parse`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, &self.parse(out))
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `loom/src/testrun/adapters/phpunit/failed.rs`:

```rust
//! Unproven: written from the documented format
//! The failed tests of a PHPUnit run (text result printer) and the narrowing of its command with `--filter`.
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

Child modules see the private items of the adapter file: use `super::phpunit_args`, `super::FILTER_FLAGS` instead of copying. Dedupe names with the standard library (`HashSet` plus first-seen order), not with `testrun::command::distinct` or `testrun/failed.rs`. Helpers that exist and are public: `crate::testrun::recognize::{command_args, has_flag, positionals, split_double_dash, strip_ansi, combined_output, pattern}` and `crate::testrun::command::{regex_literal, shell_word}`. `command_args(argv, words)` returns the words after the runner words as a suffix of `argv`; the head is `argv[..argv.len() - args.len()]`.

Count rule (D2.5), the last step of `failed_tests`: return `None` when `summary.build_failed`, when no name was found, or when `summary.failed != Some(names.len() as u64)` (the distinct names must number the failures this adapter's own `parse` counts in the same output).

Size: `failed.rs` under 400 lines, every function under 50 lines (test functions too); `failed_tests.rs` has no file cap.

## Evidence and fixtures

Rung 4 (documented format), no runner on the plan host. Copy, byte for byte, the 2 scenarios of `doc/plans/briefs/verification-core/fixtures/phpunit/failed/` (`.stdout`, `.stderr`, `.meta`) into `loom/src/testrun/fixtures/phpunit/failed/`. The existing scenarios of `fixtures/phpunit/` stay as they are. Append the rows of `doc/plans/briefs/verification-core/fixtures/phpunit/PROVENANCE.md` to `loom/src/testrun/fixtures/phpunit/PROVENANCE.md` (extend; keep the existing text) and add to `TESTS.md` a section "Failure forms (failed/)" with one line per scenario naming its command and the failed tests it holds. The new scenarios sit in a subdirectory so that the existing adapter test, which names the files of `fixtures/phpunit/`, does not see them: do not edit it.

Sources: the existing `one-fail` fixture (`There was 1 failure:` / `1) ExampleTest::testBetaFails`); PHPUnit's `--filter` is documented in `phpunit --help` and in the existing doc comment of `single_test_command` (`Class::method` plus ` with data set "name"`). The error section, the `--` separator and the `with data set #1 (1, 2)` heading are written from the author's knowledge of PHPUnit 10. PHPUnit's own end-to-end `.phpt` files (sebastianbergmann/phpunit, `tests/end-to-end/`, directories `data-provider`, `output`, `testdox` listed 2026-12-20) were **not** fetched; their `--EXPECTF--` sections use placeholders (`%s`, `%d`) for time, memory and paths, so a later parser test may use their literal heading lines only. **Unproven.**

| Form | Scenario | Evidence |
| --- | --- | --- |
| assertion failure | existing one-fail; failed/one-fail.multi | documented |
| error outside an assertion | failed/one-fail.multi (section "There was 1 error:") | documented |
| several failures | failed/one-fail.multi, failed/one-fail.data-set | documented |
| data provider rows (numbered, named) | failed/one-fail.data-set | documented; narrowing refuses them |
| --testdox | none | uncovered: no "There was" section, `None` |
| risky, warning, deprecation sections | synthesised in a test | ignored by design |

## Parser rule: failed_tests

Text = `strip_ansi(combined_output(out))`, read line by line with a state `section` (none) and `next` (1):

- A header `^There (?:was|were) \d+ (?:failure|failures|error|errors):\s*$` starts a counted section (`next = 1`).
- Any other header `^There (?:was|were) \d+ ` (risky, warning, skipped, incomplete, deprecation) ends the counted section.
- `^(?:FAILURES!|ERRORS!|WARNINGS!|OK)` ends it.
- In a counted section a line `^(\d+)\) (.+?)\s*$` whose number equals `next` records the text as a name and increments `next`.

Names, from the fixtures: `ExampleTest::testBoom`, `ExampleTest::testBetaFails`; `Tests\Unit\ExampleTest::testAdds with data set #1 (1, 2)`, `Tests\Unit\ExampleTest::testAdds with data set "two" (2, 3)`. Name form: the heading text as printed. Distinct, first-seen order. The count is `parse`'s `Failures + Errors` of the `Tests:` line. `None` for a passing run, `no-match` (`No tests executed!`), other runners' output, `--testdox` output, and a count mismatch.

## Narrowing rule: failed_only_argv

Source: PHPUnit `--filter <pattern>` takes a regular expression; delimiters make it explicit (the helper `command::exact_phpunit_regex` already relies on this).

1. `args = super::phpunit_args(argv)?` (also `php vendor/bin/phpunit`); `head = &argv[..argv.len() - args.len()]` (it ends with the phpunit word).
2. `None` when `failed` is empty, a name holds a newline or NUL, a name lacks `::`, a name holds ` with data set ` (the printed data-set text does not equal the filter's, so it cannot be selected unambiguously), or any of `super::FILTER_FLAGS` is present (`has_flag`: a selection exists).
   **Early stop:** also `None` when a word of `args` starts with `--stop-on` (`--stop-on-defect`, `-error`, `-failure`, `-warning`, `-risky`, `-deprecation`, `-notice`, `-skipped`, `-incomplete`; https://docs.phpunit.de/en/11.5/textui.html): the tests after the stop never ran, and a rerun by name would pass the criterion without them. Known limit: `stopOnFailure="true"` and its siblings in `phpunit.xml` show in neither the command nor the text this parser reads.
3. Pattern: `~\A(?:` + each name through `regex_literal` with every `~` then written `\~`, joined by `|` + `)\z~`.
4. Result: `head + ["--filter", pattern] + args`.

| Input argv | failed | Output argv |
| --- | --- | --- |
| `vendor/bin/phpunit --colors=always tests/Unit` | `Tests\Unit\ExampleTest::testA` | `vendor/bin/phpunit --filter ~\A(?:Tests\\Unit\\ExampleTest::testA)\z~ --colors=always tests/Unit` |
| `php vendor/bin/phpunit` | `ExampleTest::testBoom`, `ExampleTest::testBetaFails` | `php vendor/bin/phpunit --filter ~\A(?:ExampleTest::testBoom|ExampleTest::testBetaFails)\z~` |
| `vendor/bin/phpunit --filter x` | any | `None` |
| `vendor/bin/phpunit --group slow` | any | `None` |
| `vendor/bin/phpunit --stop-on-failure tests/Unit` | any | `None` |
| `vendor/bin/phpunit` | `T::testAdds with data set #1 (1, 2)` | `None` |

(In the first row the pattern word holds each backslash of the class doubled, as `regex_literal` writes it.) A name holding pattern characters, `ExampleTest::test.a|b+c(1)~`, becomes `ExampleTest::test\.a\|b\+c\(1\)\~` inside the anchors, so it matches only itself.

## Tests (`failed_tests.rs`, names pinned; helpers private to the file)

Load fixtures with `crate::testrun::fixture_support::load(adapter_name, "failed/<scenario>")` (returns `(stdout, stderr, exit)`).

- `each_failing_fixture_names_its_failed_tests`: `failed/one-fail.multi` (two names), `failed/one-fail.data-set` (two names), the existing `one-fail` and `suite` (`ExampleTest::testBetaFails`).
- `a_passing_no_match_or_build_error_run_names_none`: existing `one-pass`, `no-match`.
- `a_foreign_failure_line_names_none`: `cargo-test` and `pest` `one-fail` fixtures.
- `a_count_mismatch_names_none`: `failed/one-fail.multi` with `Errors: 1, Failures: 1` edited to `Errors: 1, Failures: 2`; with the error section deleted; each `None`.
- `risky_and_warning_sections_are_not_failures`: `failed/one-fail.multi` with an added section `There was 1 risky test:` holding `1) ExampleTest::testRisky` and nothing else changed still names the same two tests.
- `narrowing_keeps_the_other_arguments`: the first two table rows.
- `a_name_with_pattern_characters_selects_only_itself`: the pattern-character example above; the `--filter`, `--group` and data-set rows give `None`.
- `a_command_that_may_stop_early_is_not_narrowed`: `vendor/bin/phpunit tests/Unit` with each of the nine `--stop-on-*` flags above added gives `None`; without, `Some`.

## Do not break existing tests

The existing test `phpunit_fixture_outcomes_match_the_scenarios` names every scenario of `fixtures/phpunit/` and panics on an unknown one; the new files are in `failed/`, which `scenarios()` does not list. Do not edit it.

## Commands

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/phpunit.rs loom/src/testrun/adapters/phpunit/failed.rs loom/src/testrun/adapters/phpunit/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::phpunit
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests
wc -l loom/src/testrun/adapters/phpunit.rs loom/src/testrun/adapters/phpunit/failed.rs
```

Run no other test and no lint over the whole crate: the stage's gate does.

## Report

Files written with line counts; the commands and their results; every deviation and every fixture line that did not match a rule as written; anything left undone. Sentences you found false in README, skills or doc comments of files you do not own (file and sentinel).

## If the real runner differs

This parser and this narrowing rule are written from the runner's documented format. The runner's own source and expected-output files were not read, and no file was fetched for this brief. Say so in `PROVENANCE.md`, next to the source each documented scenario was written from.

- Where real output differs from the scenarios here, the line rule matches nothing or the count rule disagrees, and `failed_tests` returns `None`: the gate reruns the whole command.
- Where the selector this rule builds is not what the runner accepts, the narrowed command selects no test, runs zero tests, fails to start or prints output the adapter cannot read, and the gate reruns the whole command in the same job (rule G4).
- Neither case reports a failed test as passed. The case this brief cannot rule out is a selector that the runner accepts and that selects other tests than the named one; the completion's own checks and integration-verify's full run are what would catch it, and it is the reason the adapter stays marked unproven.

What would prove this adapter: a captured failing run of phpunit recorded under `loom/src/testrun/fixtures/phpunit/failed/` with these tests passing on it, or, read by a person with the operator's leave, the end-to-end test expectations of the phpunit repository.

At run time the adapter is in `testrun::UNPROVEN_FAILED_PARSERS` (stage `verification-skeleton`, which runs beside yours and whose list you do not edit): a rerun by name that rests on your parser is marked in the gate report and counted. Your part of the mark is the first doc-comment line of `failed.rs`, exactly `Unproven: written from the documented format`, and the `documented` rows of `PROVENANCE.md`.
