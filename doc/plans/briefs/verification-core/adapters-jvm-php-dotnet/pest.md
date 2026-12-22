Read doc/plans/briefs/verification-core/common.md first, whole (decisions D2.5 and the rules). Then this brief. Every decision is settled below: if one is not, or the tree contradicts a statement, stop and report; change nothing on your own.

# adapters-jvm-php-dotnet / pest

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. You write `loom/src/testrun/adapters/pest/failed.rs`, its tests and the fixture files for one adapter; no other worker shares your files.

Statements about the repository were read at commit 3d7d3271f. Symbols win over descriptions: run `loom map --outline loom/src/testrun/adapters/pest.rs` and read the adapter file again at your stage base before editing. This stage runs beside four others; none shares a file with you.

## From plan 1 (in the tree)

`TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>` (default `None`) in `loom/src/testrun/mod.rs`. Check `rg -n 'fn failed_only_argv' loom/src/testrun/mod.rs`. If absent, stop and report. Do not edit `loom/src/testrun/mod.rs`, `failed.rs`, `failed_tests.rs`, `tests.rs` or `rerun*.rs`; plan 1's helper functions in `rerun_argv.rs` are private to it: write your own helpers in your `failed.rs`.

## Files you own

- loom/src/testrun/adapters/pest.rs
- loom/src/testrun/adapters/pest/failed.rs
- loom/src/testrun/adapters/pest/failed_tests.rs
- loom/src/testrun/fixtures/pest/failed/one-fail.multi.stdout
- loom/src/testrun/fixtures/pest/failed/one-fail.multi.stderr
- loom/src/testrun/fixtures/pest/failed/one-fail.multi.meta
- loom/src/testrun/fixtures/pest/failed/one-fail.data-set.stdout
- loom/src/testrun/fixtures/pest/failed/one-fail.data-set.stderr
- loom/src/testrun/fixtures/pest/failed/one-fail.data-set.meta
- loom/src/testrun/fixtures/pest/PROVENANCE.md
- loom/src/testrun/fixtures/pest/TESTS.md

## Layout (pinned)

In `loom/src/testrun/adapters/pest.rs` add `mod failed;` after the imports, and these two methods inside `impl TestRunnerAdapter for Pest`, after `parse`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, &self.parse(out))
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `loom/src/testrun/adapters/pest/failed.rs`:

```rust
//! Unproven: written from the documented format
//! The failed tests of a Pest run (default printer) and the narrowing of its command with `--filter`.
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

Child modules see the private items of the adapter file: use `super::pest_args`, `super::FILTER_FLAGS` instead of copying. Dedupe names with the standard library (`HashSet` plus first-seen order), not with `testrun::command::distinct` or `testrun/failed.rs`. Helpers that exist and are public: `crate::testrun::recognize::{command_args, has_flag, positionals, split_double_dash, strip_ansi, combined_output, pattern}` and `crate::testrun::command::{regex_literal, shell_word}`. `command_args(argv, words)` returns the words after the runner words as a suffix of `argv`; the head is `argv[..argv.len() - args.len()]`.

Count rule (D2.5), the last step of `failed_tests`: return `None` when `summary.build_failed`, when no name was found, or when `summary.failed != Some(names.len() as u64)` (the distinct names must number the failures this adapter's own `parse` counts in the same output).

Size: `failed.rs` under 400 lines, every function under 50 lines (test functions too); `failed_tests.rs` has no file cap.

## Evidence and fixtures

Rung 4 (documented format), no runner on the plan host. Copy, byte for byte, the 2 scenarios of `doc/plans/briefs/verification-core/fixtures/pest/failed/` (`.stdout`, `.stderr`, `.meta`) into `loom/src/testrun/fixtures/pest/failed/`. The existing scenarios of `fixtures/pest/` stay as they are. Append the rows of `doc/plans/briefs/verification-core/fixtures/pest/PROVENANCE.md` to `loom/src/testrun/fixtures/pest/PROVENANCE.md` (extend; keep the existing text) and add to `TESTS.md` a section "Failure forms (failed/)" with one line per scenario naming its command and the failed tests it holds. The new scenarios sit in a subdirectory so that the existing adapter test, which names the files of `fixtures/pest/`, does not see them: do not edit it.

Sources: the existing `one-fail` fixture (`FAILED  Tests\Feature\ExampleTest > beta fails`). Pest's own output snapshot `tests/.snapshots/success.txt` in pestphp/pest (175,492 bytes, listed 2026-12-20) was **not** fetched: no upstream copy exists in this plan. **Unproven.**

| Form | Scenario | Evidence |
| --- | --- | --- |
| assertion failure | existing one-fail; failed/one-fail.multi | documented |
| several failures | failed/one-fail.multi | documented |
| title with spaces | failed/one-fail.multi | documented |
| dataset row | failed/one-fail.data-set | documented; narrowing refuses it |
| `describe` blocks, `--compact`, exceptions outside an assertion | none | uncovered |

## Parser rule: failed_tests

Text = `strip_ansi(combined_output(out))`. Line rule (the failure block heading, indented):

```text
(?m)^[ \t]+FAILED[ \t]+(\S.*?)\s*$
```

Matches `   FAILED  Tests\Feature\ExampleTest > beta fails`; the suite header `   FAIL  Tests\Feature\ExampleTest` and the `⨯ beta fails` list lines do not. Name form: capture 1, `<class> > <title>`. Distinct. Count: `parse().failed` (`Tests:    2 failed, 1 passed`) equals the names. `None` for a passing run, `no-match` (`No tests found`), other runners' output, `--compact` (no evidence; its output is expected to fail the count or match no line) and a mismatch.

## Narrowing rule: failed_only_argv

Gap on record (D2.5 f): how Pest's `--filter` treats a multi-word title is **unverified** by a run. The tree already settled the form: Pest matches its filter against the printable name `<class>::<title>`, spaces kept and without the `P\\` prefix, and not against the generated method name `__pest_evaluable_...` (`loom/src/testrun/mod.rs`, the doc comment of `single_test_command`; the test `named_pest_test_uses_printable_full_description_and_file` in `adapters/pest.rs`). The rule builds the same form. If the pattern selects nothing, `parse` reads `No tests found` as not selected and the gate runs the whole command; if it selects more than the named tests, the run still includes them. A narrowed run never turns a failure into a pass.

1. `args = super::pest_args(argv)?`; `head = &argv[..argv.len() - args.len()]`. `None` when `failed` is empty or any of `super::FILTER_FLAGS` is present (`has_flag`). **Early stop:** also `None` when `args` has `--bail` or `--retry`, or a word that starts with `--stop-on` (https://pestphp.com/docs/cli-api-reference: `--retry` runs the non-passing tests first and stops at the first failure): the tests after the stop never ran, and a rerun by name would pass the criterion without them. Known limit: `stopOnFailure="true"` in `phpunit.xml` shows in neither the command nor the output.
2. Each name: `split_once(" > ")` into class and title (title holds no further ` > `). `class` must match `^[A-Za-z_][A-Za-z0-9_]*(\\[A-Za-z_][A-Za-z0-9_]*)*$`; `title` must match `^[A-Za-z0-9]+( [A-Za-z0-9]+)*$`. Anything else (a dataset name, quotes, punctuation, a `describe` path) gives `None` for the whole call.
3. Per name: `regex_literal(class)` + `::` + `regex_literal(title)`. Pattern: `~\A(?:` those joined by `|` `)\z~`.
4. Result: `head + ["--filter", pattern] + args`.

| Input argv | failed | Output argv |
| --- | --- | --- |
| `vendor/bin/pest tests/Feature` | `Tests\Feature\ExampleTest > beta fails` | `vendor/bin/pest --filter ~\A(?:Tests\\Feature\\ExampleTest::beta fails)\z~ tests/Feature` |
| `php vendor/bin/pest --compact` | `A\B > it can add numbers` | `php vendor/bin/pest --filter ~\A(?:A\\B::it can add numbers)\z~ --compact` |
| `vendor/bin/pest --filter x` | any | `None` |
| `vendor/bin/pest` | `Tests\Unit\ExampleTest > it adds with data set "(1, 2)"` | `None` |
| `vendor/bin/pest` | `Tests\Unit\ExampleTest > a (b)+` | `None` |

(Each backslash of a class is doubled in the pattern word, as `regex_literal` writes it.)

## Tests (`failed_tests.rs`, names pinned; helpers private to the file)

Load fixtures with `crate::testrun::fixture_support::load(adapter_name, "failed/<scenario>")` (returns `(stdout, stderr, exit)`).

- `each_failing_fixture_names_its_failed_tests`: `failed/one-fail.multi` names `Tests\Feature\ExampleTest > beta fails` and `Tests\Feature\ExampleTest > it can add numbers`; `failed/one-fail.data-set` one name; existing `one-fail` and `suite` `Tests\Feature\ExampleTest > beta fails`.
- `a_passing_no_match_or_build_error_run_names_none`: existing `one-pass`, `no-match`.
- `a_foreign_failure_line_names_none`: `cargo-test` and `phpunit` `one-fail`.
- `a_count_mismatch_names_none`: `failed/one-fail.multi` with `2 failed` edited to `3 failed`; with one `FAILED` block heading deleted.
- `narrowing_keeps_the_other_arguments`: the first two table rows.
- `a_name_with_pattern_characters_selects_only_itself`: the last two table rows give `None`; a class `A\B+C` gives `None` (the class rule), `A\B` is escaped by `regex_literal`.
- `a_command_that_may_stop_early_is_not_narrowed`: `vendor/bin/pest tests/Feature` with each of `--bail`, `--retry`, `--stop-on-failure`, `--stop-on-defect` added gives `None`; without, `Some`.

## Do not break existing tests

The existing test `pest_fixtures_parse_and_classify` names every scenario of `fixtures/pest/` and panics on an unknown one; the new files are in `failed/`, which `scenarios()` does not list. Do not edit it.

## Commands

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/pest.rs loom/src/testrun/adapters/pest/failed.rs loom/src/testrun/adapters/pest/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::pest
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests
wc -l loom/src/testrun/adapters/pest.rs loom/src/testrun/adapters/pest/failed.rs
```

Run no other test and no lint over the whole crate: the stage's gate does.

## Report

Files written with line counts; the commands and their results; every deviation and every fixture line that did not match a rule as written; anything left undone. Sentences you found false in README, skills or doc comments of files you do not own (file and sentinel).

## If the real runner differs

This parser and this narrowing rule are written from the runner's documented format. The runner's own source and expected-output files were not read, and no file was fetched for this brief. Say so in `PROVENANCE.md`, next to the source each documented scenario was written from.

- Where real output differs from the scenarios here, the line rule matches nothing or the count rule disagrees, and `failed_tests` returns `None`: the gate reruns the whole command.
- Where the selector this rule builds is not what the runner accepts, the narrowed command selects no test, runs zero tests, fails to start or prints output the adapter cannot read, and the gate reruns the whole command in the same job (rule G4).
- Neither case reports a failed test as passed. The case this brief cannot rule out is a selector that the runner accepts and that selects other tests than the named one; the completion's own checks and integration-verify's full run are what would catch it, and it is the reason the adapter stays marked unproven.

What would prove this adapter: a captured failing run of pest recorded under `loom/src/testrun/fixtures/pest/failed/` with these tests passing on it, or, read by a person with the operator's leave, the console snapshots under tests/.snapshots of the pest repository and the code that builds its generated method names.

At run time the adapter is in `testrun::UNPROVEN_FAILED_PARSERS` (stage `verification-skeleton`, which runs beside yours and whose list you do not edit): a rerun by name that rests on your parser is marked in the gate report and counted. Your part of the mark is the first doc-comment line of `failed.rs`, exactly `Unproven: written from the documented format`, and the `documented` rows of `PROVENANCE.md`.
