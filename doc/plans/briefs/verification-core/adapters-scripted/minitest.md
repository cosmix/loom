Read doc/plans/briefs/verification-core/common.md first (decision D2.5 and the rules of the plan). A decision there or here is settled: if the tree contradicts one, stop and report; change nothing on your own.

# adapters-scripted / minitest

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. You write two files, a test file and one mod line plus two method bodies in the adapter file. You design nothing: every rule below is settled.

Statements about the repository were read at commit 3d7d3271f (plan 1 has since changed `testrun/`, adding `rerun.rs`, `rerun_argv.rs`, `accounting.rs` and the trait methods `failed_only_argv`, `names_every_failure` and `counted_tests`; this adapter's file is unchanged). The stage base also holds plan 1's work. Before editing, read `loom/src/testrun/adapters/minitest.rs` again (`loom map --outline`, then the ranges), and check that `fn failed_only_argv` exists in `loom/src/testrun/mod.rs` (default `None`). If it is missing, or the adapter already defines `failed_tests` or `failed_only_argv`, stop and report what you found.

## Files you own

- loom/src/testrun/adapters/minitest.rs (the `mod failed;` line and two method bodies only; 276 lines at 3d7d3271f, it stays under 400)
- loom/src/testrun/adapters/minitest/failed.rs (new, production, target about 120 lines)
- loom/src/testrun/adapters/minitest/failed_tests.rs (new, tests; its name ends in `_tests`, so it is a test file with no length cap)
- loom/src/testrun/fixtures/minitest/failed/** , loom/src/testrun/fixtures/minitest/project/** , loom/src/testrun/fixtures/minitest/PROVENANCE.md (copied, see "Fixtures")

No other file is yours. Do not edit `testrun/mod.rs`, `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/tests.rs`, `testrun/rerun*.rs`, `fixture_support.rs` or another adapter. Do not edit any existing fixture file.

## Pinned signatures

In `adapters/minitest.rs`, next to the other `mod`/`use` lines add `mod failed;` (the adapter `cargo_test.rs` declares `mod evidence;` the same way) and inside `impl TestRunnerAdapter for Minitest`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/minitest/failed.rs`:

```rust
//! Names the failed tests of a Minitest run (`Class#method`) and narrows a `ruby` test-file argv to them.
pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>>;
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>;
```

and at the end of the file (the pattern of `testrun/failed.rs`):

```rust
#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

Use only: `crate::testrun::recognize::{combined_output, command_args, has_flag, pattern}`, `crate::testrun::command::regex_literal`, `regex::Regex`, `std::sync::LazyLock`, `super::ADAPTER` with `use crate::testrun::TestRunnerAdapter;`. Dedupe names with `Vec::contains` (no helper from another module). Every function stays under 50 lines.

Two rules shared by every function of this stage:

1. **Count agreement.** `failed_tests` returns `Some(names)` only when `names` is not empty and `ADAPTER.parse(out).failed == Some(names.len() as u64)`, where `ADAPTER` is the static of the adapter file (`super::ADAPTER`). Otherwise `None`. Read the adapter's `parse` to see what it counts: `parse(...).failed` is `failures + errors` of the line `N runs, N assertions, F failures, E errors, S skips`; skips are not counted.
2. **Head words.** `failed_only_argv` copies the words in front of the command verbatim (prefixes such as `env`, `bundle exec`, `uv run`, `bunx`) and never adds or removes one. Compute them once: `let args = command_args(argv, WORDS)?; let head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();` (`args` is a suffix of `argv`). It returns `None` when `failed` is empty or a name holds a newline or a NUL.

## Fixtures

Copy, byte for byte, the whole directory `doc/plans/briefs/verification-core/fixtures/minitest/` into `loom/src/testrun/fixtures/minitest/` (the `failed/` scenarios, the `project/` sources, `PROVENANCE.md`); the PROVENANCE rows are `captured` (ruby 3.3.8, minitest 5.20.0), so the adapter is not unproven. The scenarios sit in a `failed/` subdirectory on purpose: `fixture_support::scenarios` reads only the top of the directory, so `every_fixture_classifies_as_expected` in `testrun/tests.rs` does not see them and needs no edit. Load them in tests with `fixture_support::load("minitest", "failed/multi")`. Never edit a copied byte. Plan-time captures on ruby 3.3.8 and minitest 5.20.0. The spec DSL (`describe`/`it`) is part of Minitest itself, so `nested` and `pattern` hold both styles. The files under `project/` carry `.txt` after their own name on purpose (no runner collects them): copy them as they are and never rename them in the repository. Run no test runner inside `loom/src/testrun/fixtures/` or inside the plan's bundle; a recapture runs on a copy in a scratch directory outside the repository, with the suffix dropped there.

## Parser rule: `failed_tests`

Source: the failure blocks that follow `Finished in ...`. One regex over the combined text: `(?m)^ *[0-9]+\) (?:Failure|Error):\n(.+?)(?: \[[^\]\n]*:[0-9]+\])?:[ \t]*$`, first capture. A failure block has the title line `  1) Failure:` and then `Class#method [file:line]:`; an error block has `  1) Error:` and then `Class#method:` with no location. A `Skipped:` block never matches.
- `FixtureTest#test_beta_fails [fixture_test.rb:13]:` (`one-fail`, `suite`) gives `FixtureTest#test_beta_fails`.
- `ErrorTest#test_boom_raises:` (`failed/error`) gives `ErrorTest#test_boom_raises`.
- `Widget::when nested#test_0001_also fails [test/nested_test.rb:26]:` (`failed/nested`, a `describe` inside a `describe`) gives `Widget::when nested#test_0001_also fails`; `Outer::InnerTest#test_deep_fails` is a namespaced class.
- `Names (spec)#test_0001_adds (2 + 2) [x] $1 ^a|b.c* and has "quotes" [test/names_test.rb:15]:` (`failed/pattern`): the optional location group only takes a trailing ` [path:digits]`, so the `[x]` stays in the name.
- `-v` (`failed/verbose`) prints `MultiTest#test_two_fails = 0.00 s = F` lines, which never match; the blocks are the same.
- Form of a returned name: `Class#method` exactly as printed, distinct, first-seen order. The names are valid in minitest's `-n` filter, which matches `Class#method` as well as the bare method name (`failed/selected-*`).
- `None`: `one-pass`, `no-match`, `killed/*`, `failed/load-error` (a `SyntaxError` on stderr, no run), count agreement fails.
- Expected: `failed/multi` `["MultiTest#test_five_raises","MultiTest#test_four_fails","MultiTest#test_two_fails"]` (the order of the blocks; one skip is ignored); `failed/verbose` `["MultiTest#test_five_raises","MultiTest#test_two_fails","MultiTest#test_four_fails"]`; `failed/nested` `["Widget::when nested#test_0001_also fails","Outer::InnerTest#test_deep_fails","Widget#test_0001_rejects an invalid value"]`; `failed/pattern` `["Names (spec)#test_0001_adds (2 + 2) [x] $1 ^a|b.c* and has \"quotes\"","NamesTest#test_adds (2 + 2) [x] $1 ^a|b.c*"]`; the `failed/selected-*` scenarios name what they ran.

## Narrowing rule: `failed_only_argv`

Selector, minitest's `-n, --name PATTERN` option (`ruby test/x_test.rb --help`, https://github.com/minitest/minitest#readme): "Filter run on /regexp/ or string", tested against the method name and against `Class#method`. Captured proof on minitest 5.20.0: `failed/selected-multi` (two names, 2 runs), `failed/selected-pattern` (the escaped name, 1 run), `failed/selected-spec` and `failed/selected-spec-pattern` (spec names with spaces and `::`, 1 and 2 runs). Only the last `-n` counts, so all names go into one regex.

- Recognised argv: the `ruby` form only (`super::ruby_test_args(argv).is_some()`). `rake test` and `rails test` give `None`: `TESTOPTS` quoting and the rails flag are unproven here (revisit when a captured run exists). Use `super::has_name_filter` and `super::has_test_assignment`: either true gives `None`.
- **Early stop.** `None` when the words after the test file hold `-f` or a word that starts with `--fail-fast`: minitest itself has no such option, and the plugins that add one end the run at the first failure, so the tests after it never ran and a rerun by name would pass the criterion without them. A plugin switched on from Ruby code shows nowhere in the command: known limit.
- `WORDS = ["ruby"]` for the head. Pattern word: `/^(?:` + names through `regex_literal` joined by `|` + `)$/` (a name keeps its `#`, spaces and `::`).
- Result: `argv` unchanged, then `-n`, then the pattern word. `bundle exec` stays in the head as written: this rule never adds `bundle exec` and never removes it (gap on record: the criterion runs the way its author wrote it; `single_test_command` picks `bundle exec` from a `Gemfile`, this rule does not look at the directory).
- Examples:
  - `ruby -Itest test/multi_test.rb` with `["MultiTest#test_two_fails","MultiTest#test_five_raises"]` gives `ruby -Itest test/multi_test.rb -n /^(?:MultiTest#test_two_fails|MultiTest#test_five_raises)$/` (the captured command).
  - `bundle exec ruby -Itest test/a_test.rb -v` with one name gives `bundle exec ruby -Itest test/a_test.rb -v -n /^(?:A#test_x)$/`.
  - `NamesTest#test_adds (2 + 2) [x] $1 ^a|b.c*` gives the selector (the captured one of `failed/selected-pattern`, with the group added) `/^(?:NamesTest#test_adds \(2 \+ 2\) \[x\] \$1 \^a\|b\.c\*)$/`.
  - `rake test`, `rails test`, `ruby -Itest f_test.rb -n x`, `ruby -Itest f_test.rb -nx`, `TESTOPTS=-v ruby ...` and an empty list give `None`.

## Tests (file `failed_tests.rs`, first line `use super::*;`; each test function under 50 lines)

- `each_failing_fixture_names_its_failed_tests`: `one-fail`, `suite` and every `failed/*` scenario under "Expected" (for the `failed/selected-*` runs: `selected-multi`, `selected-pattern`, `selected-spec`, `selected-spec-pattern`, `selected-method-only` the names its block prints).
- `a_passing_no_match_or_load_failure_names_nothing`: `one-pass`, `no-match`, `killed/plain`, `killed/verbose`, `failed/load-error` give `None`.
- `a_count_mismatch_gives_none`: `failed/multi` with `2 failures, 1 errors` changed to `1 failures, 1 errors` gives `None`.
- `a_skip_is_not_a_failure`: `failed/verbose` has a `Skipped:` block and does not name `test_six_skips`.
- `narrowing_keeps_the_other_arguments`: the examples above, `bundle exec` kept.
- `a_name_with_pattern_characters_selects_only_itself`: the `NamesTest#test_adds ...` example; `A#b.c` gives `/^(?:A#b\.c)$/`.
- `rake_rails_and_existing_filters_give_none`.
- `a_command_that_may_stop_early_is_not_narrowed`: `ruby -Itest test/a_test.rb` with `-f` or `--fail-fast` added gives `None`, without it `Some`.

Foreign output: test `minitest_ignores_other_runners_failures` loads `one-fail` and `suite` of each of these adapters (`cargo-test`, `cargo-nextest`, `go-test`, `pytest`, `vitest`, `jest`, `bun-test`, `mocha`, `node-test`, `minitest`, `rspec`, `unittest`, minus this adapter) and asserts `failed_tests` is `None` for each.

## Commands (scoped; run nothing wider)

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/minitest.rs loom/src/testrun/adapters/minitest/failed.rs loom/src/testrun/adapters/minitest/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::minitest
wc -l loom/src/testrun/adapters/minitest.rs loom/src/testrun/adapters/minitest/failed.rs
```

Run the `cargo test` line when the code compiles. If a fixture does not give the result this brief states, the parser is wrong, not the fixture: fix the parser, or stop and report the line you could not match.

## Traps

- `Error:` blocks print no `[file:line]`; `Failure:` blocks do.
- Names selected by `-n` that exist nowhere run 0 tests: `0 runs, 0 assertions, 0 failures, 0 errors, 0 skips`, exit 0, which the adapter's `parse` reads as `executed 0` (nothing selected), so the gate falls back to the whole command.
- The `ruby_test_args`, `has_name_filter` and `has_test_assignment` helpers are private to `minitest.rs`; a child module may call them as `super::name`.

## Report

Files written with line counts; the three commands and their results; each place the tree differed from this brief; anything you did not do. Doctrine or README sentences you found false: list file and sentinel (do not edit them).
