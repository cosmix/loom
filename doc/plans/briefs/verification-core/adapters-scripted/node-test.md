Read doc/plans/briefs/verification-core/common.md first (decision D2.5 and the rules of the plan). A decision there or here is settled: if the tree contradicts one, stop and report; change nothing on your own.

# adapters-scripted / node-test

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. You write two files, a test file and one mod line plus two method bodies in the adapter file. You design nothing: every rule below is settled.

Statements about the repository were read at commit 3d7d3271f (plan 1 has since changed `testrun/`, adding `rerun.rs`, `rerun_argv.rs`, `accounting.rs` and the trait methods `failed_only_argv`, `names_every_failure` and `counted_tests`; this adapter's file is unchanged). The stage base also holds plan 1's work. Before editing, read `loom/src/testrun/adapters/node_test.rs` again (`loom map --outline`, then the ranges), and check that `fn failed_only_argv` exists in `loom/src/testrun/mod.rs` (default `None`). If it is missing, or the adapter already defines `failed_tests` or `failed_only_argv`, stop and report what you found.

## Files you own

- loom/src/testrun/adapters/node_test.rs (the `mod failed;` line and two method bodies only; 219 lines at 3d7d3271f, it stays under 400)
- loom/src/testrun/adapters/node_test/failed.rs (new, production, target about 170 lines)
- loom/src/testrun/adapters/node_test/failed_tests.rs (new, tests; its name ends in `_tests`, so it is a test file with no length cap)
- loom/src/testrun/fixtures/node-test/failed/** , loom/src/testrun/fixtures/node-test/project/** , loom/src/testrun/fixtures/node-test/PROVENANCE.md (copied, see "Fixtures")

No other file is yours. Do not edit `testrun/mod.rs`, `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/tests.rs`, `testrun/rerun*.rs`, `fixture_support.rs` or another adapter. Do not edit any existing fixture file.

## Pinned signatures

In `adapters/node_test.rs`, next to the other `mod`/`use` lines add `mod failed;` (the adapter `cargo_test.rs` declares `mod evidence;` the same way) and inside `impl TestRunnerAdapter for NodeTest`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/node_test/failed.rs`:

```rust
//! Names the failed tests of a `node --test` run (TAP or spec reporter) and narrows its argv to them.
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

1. **Count agreement.** `failed_tests` returns `Some(names)` only when `names` is not empty and `ADAPTER.parse(out).failed == Some(names.len() as u64)`, where `ADAPTER` is the static of the adapter file (`super::ADAPTER`). Otherwise `None`. Read the adapter's `parse` to see what it counts: `# fail N` (TAP) or `ℹ fail N` (spec, dot) counts failed TESTS; a failed `describe` suite is not counted, but a test that failed only because its `t.test()` subtests failed is counted.
2. **Head words.** `failed_only_argv` copies the words in front of the command verbatim (prefixes such as `env`, `bundle exec`, `uv run`, `bunx`) and never adds or removes one. Compute them once: `let args = command_args(argv, WORDS)?; let head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();` (`args` is a suffix of `argv`). It returns `None` when `failed` is empty or a name holds a newline or a NUL.

## Fixtures

Copy, byte for byte, the whole directory `doc/plans/briefs/verification-core/fixtures/node-test/` into `loom/src/testrun/fixtures/node-test/` (the `failed/` scenarios, the `project/` sources, `PROVENANCE.md`); the PROVENANCE rows are `captured` (node v22.18.0), so the adapter is not unproven. The scenarios sit in a `failed/` subdirectory on purpose: `fixture_support::scenarios` reads only the top of the directory, so `every_fixture_classifies_as_expected` in `testrun/tests.rs` does not see them and needs no edit. Load them in tests with `fixture_support::load("node-test", "failed/multi")`. Never edit a copied byte. The captures are on node v22.18.0, whose default reporter on a non-terminal is TAP. Scenarios without `--test-reporter` are TAP; `failed/spec`, `failed/spec-nested`, `failed/describe-spec`, `failed/dot` and the `failed/selected-*` runs use the spec or dot reporter. For other versions see the documentation: https://nodejs.org/api/test.html#test-reporters (state in PROVENANCE which default your reading of that page gives; do not guess). The files under `project/` carry `.txt` after their own name on purpose (no runner collects them): copy them as they are and never rename them in the repository. Run no test runner inside `loom/src/testrun/fixtures/` or inside the plan's bundle; a recapture runs on a copy in a scratch directory outside the repository, with the suffix dropped there.

## Parser rule: `failed_tests`

Two readers; use the TAP reader when the text has a line `TAP version`, else the section reader.

**TAP reader** (`failed/error`, `multi`, `nested`, `pattern`, `escapes`, `describe`, `load-error`, `one-fail`, `suite`). Walk the lines. A candidate is a line matching `^( *)not ok [0-9]+ - (.+?)\s*$` whose name does not end with ` # TODO` or ` # SKIP`. Its YAML block is the lines after it up to the line that is the same indent plus `  ...`. The candidate is a failed test when the block holds a line `type: 'test'` and no line `failureType: 'subtestsFailed'`:
- `not ok 2 - beta_fails` with `type: 'test'` and `failureType: 'testCodeFailure'` gives `beta_fails` (the thrown-error test `boom_throws` of `failed/error` has the same block).
- `not ok 1 - inner` (`type: 'suite'`) and `not ok 2 - parent_with_subtests` (`failureType: 'subtestsFailed'`) are skipped.
- Any block with an `exitCode:` line is a test FILE that crashed or failed to load (`failed/load-error`: `not ok 1 - broken.test.js`, `exitCode: 1`): the whole result is `None`. A name ending in `.js`, `.cjs`, `.mjs`, `.ts`, `.jsx` or `.tsx` gives `None` for the whole result too (a file wrapper, never selectable).
- A name holding a backslash gives `None` for the whole result: node's TAP writer escapes `#` and `\` in names (`failed/escapes`: `hash \# and back\\slash`) and the escape of a newline is unproven.

**Section reader** (`failed/spec`, `failed/describe-spec`): the lines after the first line equal to `✖ failing tests:`. The dot reporter prints no `tests` and `fail` count, so `parse` counts nothing and count agreement refuses every name: read no names from it. In that section a name is the first capture of `^✖ (.+?) \([0-9.]+m?s\)\s*$`. Same file-extension rule as above. `failed/spec` gives the three names of `multi`; `failed/describe-spec` gives `["deep_fails","shallow_fails"]`.

- Form of a returned name: the test's own title (the leaf), never the describe path: both reporters print the leaf in the failure list. Distinct, first-seen order.
- Expected: `one-fail`, `suite` `["beta_fails"]`; `failed/error` `["boom_throws"]`; `failed/multi`, `failed/spec` `["two_fails","four_fails","five_throws"]`; `failed/pattern` `["adds (2 + 2) [x] $1 ^a|b.c*","has a \"quote\" and an it's"]`; `failed/describe`, `failed/describe-spec` `["deep_fails","shallow_fails"]`.
- `None`: `failed/dot` (no count line), `failed/nested` and `failed/spec-nested` (a `t.test` parent is counted by `# fail 4`, only 3 leaves are named: count agreement), `failed/escapes` (backslash), `failed/load-error`, `failed/junit` (XML, no `not ok` line), every passing or `no-match` scenario, `killed/plain`.

## Narrowing rule: `failed_only_argv`

Selector, from the runner's help (`node --help`: `--test-name-pattern=...  run tests whose name matches this regular expression`) and its documentation https://nodejs.org/api/test.html#filtering-tests-by-name. Captured proof on node v22.18.0 (spec reporter): `failed/selected-leaf` (`^deep_fails$` selects the `it` inside two `describe` blocks: 1 test run), `failed/selected-pattern` (the escaped name: 1 test), `failed/selected-two` (two `--test-name-pattern` flags select two tests: the flags combine as OR).

- `WORDS = ["node"]` and the argv must hold the word `--test` after the head (find the first word equal to `--test` at or after `head.len()`); else `None`. `None` when `args` has `--test-name-pattern` (bare or `=value`, `has_flag`), `--test-only` or `--watch`. `None` when a name holds a backslash.
- **Reporter.** The gate reads `parse(...).executed` to decide that every named test ran, and only TAP output shows a file in which the pattern matched nothing (it prints `1..0`, which `parse` subtracts); the spec reporter counts that file as one passing test. Observed on v22.18.0: `node --test --test-reporter=spec --test-name-pattern=^gone$ fixture.test.js` prints `tests 1`, `pass 1` and exits 0, so a test renamed or deleted since the failed run would pass by name. So: `None` when `args` has `--test-reporter-destination`, or a `--test-reporter` whose value (the next word or after `=`) is not `tap`; with no `--test-reporter`, insert the word `--test-reporter=tap` immediately after `--test`, in front of the pattern words (from version 23 on the default without a terminal is spec).
- **Early stop.** `node --test` has no flag that ends a run at a failure (`node --help`, v22.18.0): nothing to refuse.
- Per name: the word `--test-name-pattern=^` + `regex_literal(name)` + `$`. Insert the words, in name order, immediately AFTER the `--test` word (after the `--test-reporter=tap` word when the rule above adds one): node passes every word after the script file to the script, so a flag placed last would select nothing and node would report the file as one passing test (`failed/selected-subtest` shows exactly that: `tests 1`, `pass 1`, exit 0).
- Every other word stays in place.
- Examples:
  - `node --test fixture.test.js` with `["beta_fails"]` gives `node --test --test-reporter=tap --test-name-pattern=^beta_fails$ fixture.test.js`.
  - `node --import ./setup.mjs --test --test-reporter=tap a.test.js` with `["x","y z"]` gives `node --import ./setup.mjs --test --test-name-pattern=^x$ --test-name-pattern=^y z$ --test-reporter=tap a.test.js`.
  - `node --test --test-reporter=spec a.test.js`, the same with `--test-reporter dot`, and any argv with `--test-reporter-destination` give `None`.
  - the name `adds (2 + 2) [x] $1 ^a|b.c*` gives the word `--test-name-pattern=^adds \(2 \+ 2\) \[x\] \$1 \^a\|b\.c\*$`.
  - `node --test --test-name-pattern=a f.js`, `node f.js` (no `--test`), a name `a\b` and an empty list give `None`.

## Tests (file `failed_tests.rs`, first line `use super::*;`; each test function under 50 lines)

- `each_failing_fixture_names_its_failed_tests`: every scenario listed under "Expected" (also the `.nocolor` variants of `one-fail` and `suite`).
- `a_suite_a_subtest_parent_a_file_or_an_escaped_name_names_nothing`: `failed/nested`, `failed/spec-nested`, `failed/escapes`, `failed/load-error`, `failed/junit`, `failed/dot` give `None`.
- `a_passing_or_unselected_run_names_nothing`: `one-pass`, `no-match`, `killed/plain`, `failed/selected-subtest` (a passing wrapper) give `None`.
- `a_count_mismatch_gives_none`: `failed/multi` with `# fail 3` changed to `# fail 2` (owned String) gives `None`.
- `a_todo_failure_is_not_a_failed_test`: a TAP string built in the test with one `not ok 1 - t # TODO` block (`type: 'test'`) and `# fail 0` gives `None`.
- `narrowing_puts_the_flags_right_after_test_and_keeps_the_rest`: the examples above.
- `a_reporter_that_hides_an_empty_selection_is_not_narrowed`: the `None` examples for `--test-reporter`; `node --test a.test.js` gains `--test-reporter=tap`; and `ADAPTER.parse` of a TAP text with one `1..0` line, `# tests 1`, `# pass 1`, `# fail 0` has `executed == Some(0)` while `failed/selected-subtest` (spec) has `Some(1)`: the reason for the rule.
- `a_name_with_pattern_characters_selects_only_itself`: the pattern word of the example above, and `a.b` gives `--test-name-pattern=^a\.b$`.

Foreign output: test `node_ignores_other_runners_failures` loads `one-fail` and `suite` of each of these adapters (`cargo-test`, `cargo-nextest`, `go-test`, `pytest`, `vitest`, `jest`, `bun-test`, `mocha`, `node-test`, `minitest`, `rspec`, `unittest`, minus this adapter) and asserts `failed_tests` is `None` for each.

## Commands (scoped; run nothing wider)

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/node_test.rs loom/src/testrun/adapters/node_test/failed.rs loom/src/testrun/adapters/node_test/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::node_test
wc -l loom/src/testrun/adapters/node_test.rs loom/src/testrun/adapters/node_test/failed.rs
```

Run the `cargo test` line when the code compiles. If a fixture does not give the result this brief states, the parser is wrong, not the fixture: fix the parser, or stop and report the line you could not match.

## Traps

- `# fail` counts tests, not suites; a parent test with failing `t.test()` subtests counts as a failure and cannot be selected by name (the pattern never selects a subtest). Count agreement returns `None` for it; keep that.
- A narrowing that selects nothing does not look like one to the gate: node reports the test FILE as one passing test and exits 0 (`failed/selected-subtest`). Plan 1's fallback for a narrowed run that selected no test reads `parse(...).executed` and sees 1 in the spec reporter, 0 in TAP. That is why the narrowed command always reports in TAP (rule **Reporter**), and why this rule never names something the TAP or section reader did not read from a real `not ok` or `✖` test line.
- The TAP `type:` line is inside the YAML block at indent + 2; read the block lines, do not search the whole text.
- Begin no comment line of `failed.rs` with the word `TODO`, also not after `#`: the file is an artifact of the stage, and loom's artifact check reads such a line as a stub marker (`verify/goal_backward/artifacts/stubs.rs`). Write "a directive `# TODO` ...".
- Do not read `stack:` lines: they hold paths with the words `not ok` only by accident.

## Existing recorded runs: one path replaced

The recorded runs at the top of `loom/src/testrun/fixtures/node-test/` (captured before this plan) hold the capture session's working directory: every path in them that ends in `runner-projects/node-test` starts with a temporary directory whose name carries a numeric user id and a session id. You own these 4 files for this one edit, beside the files listed under "Files you own":

- loom/src/testrun/fixtures/node-test/one-fail.stdout
- loom/src/testrun/fixtures/node-test/one-fail.nocolor.stdout
- loom/src/testrun/fixtures/node-test/suite.stdout
- loom/src/testrun/fixtures/node-test/suite.nocolor.stdout

Do it first, before the parser:

1. `rg -n -m1 -F 'runner-projects/node-test' loom/src/testrun/fixtures/node-test/one-fail.stdout` shows one occurrence. The text to replace is the whole path prefix from its first `/` up to and including `runner-projects/node-test`; it is the same string in every file.
2. In each of the 4 files replace every occurrence of that exact prefix with `/home/user/project`, the placeholder the runs under `failed/` use (with a replace-all that changes these bytes alone, for example `perl -pi -e 's{\Q<the prefix>\E}{/home/user/project}g' <files>`; an editor that normalises line endings is not one: carriage returns and long lines stay). Change nothing else: no line added, removed or wrapped, no escape sequence touched, the final newline kept.
3. `rg -c -F '/runner-projects/' loom/src/testrun/fixtures/node-test` prints nothing (the pattern starts with a slash: `TESTS.md` names the capture project as `runner-projects/node-test` without one, and stays as it is), and `git diff --stat -- loom/src/testrun/fixtures/node-test` shows as many lines added as deleted.
4. Once the crate compiles, the adapter's `cargo test` lines of this brief pass on the changed text. A test that fails because it expected the old path: stop and report it with its name, and change no assertion.
5. Add one sentence to `PROVENANCE.md`, at the scenarios of the directory root: the path of the capture directory is replaced by `/home/user/project` in these 4 files and nothing else in them changed.

## Report

Files written with line counts; the three commands and their results; each place the tree differed from this brief; anything you did not do. Doctrine or README sentences you found false: list file and sentinel (do not edit them).
