Read doc/plans/briefs/verification-core/common.md first (decision D2.5 and the rules of the plan). A decision there or here is settled: if the tree contradicts one, stop and report; change nothing on your own.

# adapters-scripted / rspec

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. You write two files, a test file and one mod line plus two method bodies in the adapter file. You design nothing: every rule below is settled.

Statements about the repository were read at commit 3d7d3271f (plan 1 has since changed `testrun/`, adding `rerun.rs`, `rerun_argv.rs`, `accounting.rs` and the trait methods `failed_only_argv`, `names_every_failure` and `counted_tests`; this adapter's file is unchanged). The stage base also holds plan 1's work. Before editing, read `loom/src/testrun/adapters/rspec.rs` again (`loom map --outline`, then the ranges), and check that `fn failed_only_argv` exists in `loom/src/testrun/mod.rs` (default `None`). If it is missing, or the adapter already defines `failed_tests` or `failed_only_argv`, stop and report what you found.

## Files you own

- loom/src/testrun/adapters/rspec.rs (the `mod failed;` line and two method bodies only; 328 lines at 3d7d3271f, it stays under 400)
- loom/src/testrun/adapters/rspec/failed.rs (new, production, target about 100 lines)
- loom/src/testrun/adapters/rspec/failed_tests.rs (new, tests; its name ends in `_tests`, so it is a test file with no length cap)
- loom/src/testrun/fixtures/rspec/failed/** , loom/src/testrun/fixtures/rspec/project/** , loom/src/testrun/fixtures/rspec/PROVENANCE.md (copied, see "Fixtures")

No other file is yours. Do not edit `testrun/mod.rs`, `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/tests.rs`, `testrun/rerun*.rs`, `fixture_support.rs` or another adapter. Do not edit any existing fixture file.

## Pinned signatures

In `adapters/rspec.rs`, next to the other `mod`/`use` lines add `mod failed;` (the adapter `cargo_test.rs` declares `mod evidence;` the same way) and inside `impl TestRunnerAdapter for Rspec`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/rspec/failed.rs`:

```rust
//! Unproven: written from the documented format
//! Names the failed examples of an `rspec` run (full descriptions) and narrows its argv to them.
pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>>;
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>;
```

and at the end of the file (the pattern of `testrun/failed.rs`):

```rust
#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

Use only: `crate::testrun::recognize::{combined_output, command_args, has_flag, pattern, positionals}`, `crate::testrun::command::{exact_ruby_regex, regex_literal}`, `regex::Regex`, `std::sync::LazyLock`, `super::ADAPTER` with `use crate::testrun::TestRunnerAdapter;`. Dedupe names with `Vec::contains` (no helper from another module). Every function stays under 50 lines.

Two rules shared by every function of this stage:

1. **Count agreement.** `failed_tests` returns `Some(names)` only when `names` is not empty and `ADAPTER.parse(out).failed == Some(names.len() as u64)`, where `ADAPTER` is the static of the adapter file (`super::ADAPTER`). Otherwise `None`. Read the adapter's `parse` to see what it counts: `parse(...).failed` is the `F` of `N examples, F failures`; a load error prints `0 examples, 0 failures, 1 error occurred outside of examples`.
2. **Head words.** `failed_only_argv` copies the words in front of the command verbatim (prefixes such as `env`, `bundle exec`, `uv run`, `bunx`) and never adds or removes one. Compute them once: `let args = command_args(argv, WORDS)?; let head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();` (`args` is a suffix of `argv`). It returns `None` when `failed` is empty or a name holds a newline or a NUL.

## Fixtures

Copy, byte for byte, the whole directory `doc/plans/briefs/verification-core/fixtures/rspec/` into `loom/src/testrun/fixtures/rspec/` (the `failed/` scenarios, the `project/` sources, `PROVENANCE.md`). The directory already has a `PROVENANCE.md` (the first lines say the fixtures are written from the documented format): do not overwrite it; append the table and the "Uncovered forms" list of the copied file to it. The adapter is UNPROVEN. The scenarios sit in a `failed/` subdirectory on purpose: `fixture_support::scenarios` reads only the top of the directory, so `every_fixture_classifies_as_expected` in `testrun/tests.rs` does not see them and needs no edit. Load them in tests with `fixture_support::load("rspec", "failed/multi")`. Never edit a copied byte. Every `failed/` scenario is hand-written from the documented format, as are the existing ones (rspec is not installed at plan time and needs a download; `killed/*` were captured on rspec 3.13 but only for unfinished-test reading). The mark lives in the first doc line of `failed.rs` and in the PROVENANCE rows (type `documented`). The files under `project/` carry `.txt` after their own name on purpose (no runner collects them): copy them as they are and never rename them in the repository. Run no test runner inside `loom/src/testrun/fixtures/` or inside the plan's bundle; a recapture runs on a copy in a scratch directory outside the repository, with the suffix dropped there.

## Parser rule: `failed_tests`

Source: the `Failures:` section both the progress and the documentation format print (https://rspec.info/features/3-13/rspec-core/command-line/format-option/ and the existing `one-fail` fixture). Take the text between the line `Failures:` and the next line that starts with `Finished in`. In it, a header is a line matching `(?m)^  [0-9]+\) (.+?)\s*$` (exactly two leading spaces; the `1.1)` sub-headers of aggregated failures and the 5-space `Failure/Error:` lines do not match). The name is the first capture: the full description (group titles and example title joined by spaces).
- `  1) Widget rejects an invalid value` (`one-fail`, `suite`) gives `Widget rejects an invalid value`.
- `  2) Widget when nested also fails` (`failed/nested`, documentation format, which also prints `rejects an invalid value (FAILED - 1)` in the tree; the tree is outside the section).
- `  3) Multi five raises` followed by `TypeError:` (`failed/multi`): an error raised outside an expectation has the same header.
- `  1) Names adds (2 + 2) [x] $1 ^a|b.c*` (`failed/pattern`).
- Form of a returned name: the full description as printed, distinct, first-seen order.
- `None`: no `Failures:` section (a passing run, `no-match`, `failed/load-error`: `error occurred outside of examples`, `killed/*`); any name containing `error occurred in` or starting with `An error occurred` (a failed `before(:all)`/`after(:context)` hook); count agreement fails.
- Expected: `one-fail`, `suite` `["Widget rejects an invalid value"]`; `failed/multi` `["Multi two fails","Multi four fails","Multi five raises"]`; `failed/nested` `["Widget rejects an invalid value","Widget when nested also fails"]`; `failed/pattern` `["Names adds (2 + 2) [x] $1 ^a|b.c*"]`.

## Narrowing rule: `failed_only_argv`

Selector, rspec's own documentation: `-E, --example-matches REGEX` runs examples whose full nested name matches the regex, and can be repeated (https://rspec.info/features/3-13/rspec-core/command-line/example-matches-name-option/); `-e` is a substring match (https://rspec.info/features/3-13/rspec-core/command-line/example-name-option/), so it cannot be anchored. The adapter's `single_test_command` already uses `-E` with `exact_ruby_regex`. No selection was run (rspec is not installed): the rule is unproven.

- `WORDS = ["rspec"]`. `None` when any word of `args` is one of `super::FILTER_FLAGS` (`-e`, `-E`, `--example`, `--example-matches`, `-t`, `--tag`, `--only-failures`, `--next-failure`, `--pattern`, `-P`, `--exclude-pattern`, `--bisect`; use `has_flag`), or when an operand (`positionals(&args, super::VALUE_FLAGS)`) holds `:` followed by a digit or a `[` (a location or id selector that rspec combines with the example filter in a way not verified here).
- **Early stop.** `None` when `args` has `-n` (the short form of `--next-failure`, which `FILTER_FLAGS` lists in its long form only) or a word that starts with `--fail-f` (`--fail-fast`, `--fail-fast=3`): the run ends at the first or the third failure (https://rspec.info/features/3-13/rspec-core/command-line/fail-fast/), the examples after it never ran, and a rerun by name would pass the criterion without them. `--no-fail-fast` stays allowed. Known limit: `--fail-fast` in a `.rspec` file shows in neither the command nor the output.
- Per name: the two words `-E` and `crate::testrun::command::exact_ruby_regex(name)` (`\A` + escaped name + `\z`). One pair per name, in order, appended after `argv`.
- Every other word stays, `--format documentation` and the file operands included. A one-liner example with a generated description cannot be selected by its description; the run then executes 0 examples and the gate falls back to the whole command.
- Examples:
  - `bundle exec rspec spec/widget_spec.rb` with `["Widget rejects an invalid value"]` gives `bundle exec rspec spec/widget_spec.rb -E \AWidget rejects an invalid value\z`.
  - `rspec --format documentation` with `["A b","C d"]` gives `rspec --format documentation -E \AA b\z -E \AC d\z`.
  - the name `Names adds (2 + 2) [x] $1 ^a|b.c*` gives the word `\ANames adds \(2 \+ 2\) \[x\] \$1 \^a\|b\.c\*\z`.
  - `rspec -e foo`, `rspec spec/a_spec.rb:12`, `rspec --only-failures`, `ruby x.rb` and an empty list give `None`.

## Tests (file `failed_tests.rs`, first line `use super::*;`; each test function under 50 lines)

- `each_failing_fixture_names_its_failed_tests`: every scenario under "Expected".
- `a_passing_no_match_load_error_or_killed_run_names_nothing`: `one-pass`, `no-match`, `failed/load-error`, `killed/plain`, `killed/documentation` give `None`.
- `a_hook_failure_names_nothing`: a built string with `Failures:`, `  1) Widget an error occurred in an \`after(:context)\` hook` and `1 example, 1 failure` gives `None`.
- `a_count_mismatch_gives_none`: `failed/multi` with `5 examples, 3 failures` changed to `5 examples, 2 failures` gives `None`.
- `narrowing_keeps_the_other_arguments`: the examples above.
- `a_name_with_pattern_characters_selects_only_itself`: the pattern word above; `a.b` gives `\Aa\.b\z`.
- `existing_filters_and_locations_give_none`.
- `a_command_that_may_stop_early_is_not_narrowed`: `rspec spec/a_spec.rb` with each of `-n`, `--next-failure`, `--fail-fast`, `--fail-fast=3` added gives `None`; with `--no-fail-fast` `Some`.

Foreign output: test `rspec_ignores_other_runners_failures` loads `one-fail` and `suite` of each of these adapters (`cargo-test`, `cargo-nextest`, `go-test`, `pytest`, `vitest`, `jest`, `bun-test`, `mocha`, `node-test`, `minitest`, `rspec`, `unittest`, minus this adapter) and asserts `failed_tests` is `None` for each.

## Commands (scoped; run nothing wider)

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/rspec.rs loom/src/testrun/adapters/rspec/failed.rs loom/src/testrun/adapters/rspec/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::rspec
wc -l loom/src/testrun/adapters/rspec.rs loom/src/testrun/adapters/rspec/failed.rs
```

Run the `cargo test` line when the code compiles. If a fixture does not give the result this brief states, the parser is wrong, not the fixture: fix the parser, or stop and report the line you could not match.

## Traps

- The adapter is unproven: the first line of the doc comment of `failed.rs` is exactly `//! Unproven: written from the documented format`, and every PROVENANCE row you add says `documented`. Do not relabel anything.
- Do not touch the pre-existing rspec fixtures or their PROVENANCE text.
- File locations in the documented scenarios are illustrative; do not read them.
- The tree of the documentation format holds `(FAILED - 1)` lines; the section bound keeps them out.

## Report

Files written with line counts; the three commands and their results; each place the tree differed from this brief; anything you did not do. Doctrine or README sentences you found false: list file and sentinel (do not edit them).

## If the real runner differs

This parser and this narrowing rule are written from the runner's documented format. The runner's own source and expected-output files were not read, and no file was fetched for this brief. Say so in `PROVENANCE.md`, next to the source each documented scenario was written from.

- Where real output differs from the scenarios here, the line rule matches nothing or the count rule disagrees, and `failed_tests` returns `None`: the gate reruns the whole command.
- Where the selector this rule builds is not what the runner accepts, the narrowed command selects no test, runs zero tests, fails to start or prints output the adapter cannot read, and the gate reruns the whole command in the same job (rule G4).
- Neither case reports a failed test as passed. The case this brief cannot rule out is a selector that the runner accepts and that selects other tests than the named one; the completion's own checks and integration-verify's full run are what would catch it, and it is the reason the adapter stays marked unproven.

What would prove this adapter: a captured failing run of rspec recorded under `loom/src/testrun/fixtures/rspec/failed/` with these tests passing on it, or, read by a person with the operator's leave, the expected-output sections of the feature files in the rspec-core repository.

At run time the adapter is in `testrun::UNPROVEN_FAILED_PARSERS` (stage `verification-skeleton`, which runs beside yours and whose list you do not edit): a rerun by name that rests on your parser is marked in the gate report and counted. Your part of the mark is the first doc-comment line of `failed.rs`, exactly `Unproven: written from the documented format`, and the `documented` rows of `PROVENANCE.md`.
