Read doc/plans/briefs/verification-core/common.md first (decision D2.5 and the rules of the plan). A decision there or here is settled: if the tree contradicts one, stop and report; change nothing on your own.

# adapters-scripted / unittest

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. You write two files, a test file and one mod line plus two method bodies in the adapter file. You design nothing: every rule below is settled.

Statements about the repository were read at commit 3d7d3271f (plan 1 has since changed `testrun/`, adding `rerun.rs`, `rerun_argv.rs`, `accounting.rs` and the trait methods `failed_only_argv`, `names_every_failure` and `counted_tests`; this adapter's file is unchanged). The stage base also holds plan 1's work. Before editing, read `loom/src/testrun/adapters/unittest.rs` again (`loom map --outline`, then the ranges), and check that `fn failed_only_argv` exists in `loom/src/testrun/mod.rs` (default `None`). If it is missing, or the adapter already defines `failed_tests` or `failed_only_argv`, stop and report what you found.

## Files you own

- loom/src/testrun/adapters/unittest.rs (the `mod failed;` line and two method bodies only; 239 lines at 3d7d3271f, it stays under 400)
- loom/src/testrun/adapters/unittest/failed.rs (new, production, target about 130 lines)
- loom/src/testrun/adapters/unittest/failed_tests.rs (new, tests; its name ends in `_tests`, so it is a test file with no length cap)
- loom/src/testrun/fixtures/unittest/failed/** , loom/src/testrun/fixtures/unittest/project/** , loom/src/testrun/fixtures/unittest/PROVENANCE.md (copied, see "Fixtures")

No other file is yours. Do not edit `testrun/mod.rs`, `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/tests.rs`, `testrun/rerun*.rs`, `fixture_support.rs` or another adapter. Do not edit any existing fixture file.

## Pinned signatures

In `adapters/unittest.rs`, next to the other `mod`/`use` lines add `mod failed;` (the adapter `cargo_test.rs` declares `mod evidence;` the same way) and inside `impl TestRunnerAdapter for Unittest`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/unittest/failed.rs`:

```rust
//! Names the failed tests of a `python -m unittest` run (dotted ids) and narrows its argv to them.
pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>>;
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>;
```

and at the end of the file (the pattern of `testrun/failed.rs`):

```rust
#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

Use only: `crate::testrun::recognize::{combined_output, command_args, has_flag, last_match, pattern, positionals}`, `crate::testrun::command::regex_literal`, `regex::Regex`, `std::sync::LazyLock`, `super::ADAPTER` with `use crate::testrun::TestRunnerAdapter;`. Dedupe names with `Vec::contains` (no helper from another module). Every function stays under 50 lines.

Two rules shared by every function of this stage:

1. **Count agreement.** `failed_tests` returns `Some(names)` only when `names` is not empty and `ADAPTER.parse(out).failed == Some(names.len() as u64)`, where `ADAPTER` is the static of the adapter file (`super::ADAPTER`). Otherwise `None`. Read the adapter's `parse` to see what it counts: `parse(...).failed` is `failures + errors` of the `FAILED (failures=F, errors=E, ...)` line minus loader errors (`_FailedTest`). At the stage base it miscounts when the line also holds `expected failures=`: the pattern `FAILURES` in `unittest.rs` is greedy and reads the last `failures=` of the line, so `FAILED (failures=2, errors=1, skipped=1, expected failures=1, ...)` counts 1 + 1. Correct it, the one change you make outside the `mod` line and the two method bodies: `(?m)^FAILED \((?:[^\n)]*, )?failures=(\d+)` (a `failures=` that starts an item of the list). Add the test `expected_failures_are_not_counted_as_failures` to the `tests` module of `unittest.rs`: `parse` of a text `Ran 5 tests in 0.1s` with `FAILED (failures=2, errors=1, expected failures=1)` has `failed == Some(3)`, and with `FAILED (errors=1, expected failures=1)` has `Some(1)`.
2. **Head words.** `failed_only_argv` copies the words in front of the command verbatim (prefixes such as `env`, `bundle exec`, `uv run`, `bunx`) and never adds or removes one. Compute them once: `let args = command_args(argv, WORDS)?; let head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();` (`args` is a suffix of `argv`). It returns `None` when `failed` is empty or a name holds a newline or a NUL.

## Fixtures

Copy, byte for byte, the whole directory `doc/plans/briefs/verification-core/fixtures/unittest/` into `loom/src/testrun/fixtures/unittest/` (the `failed/` scenarios, the `project/` sources, `PROVENANCE.md`); the PROVENANCE rows are `captured` (Python 3.14.4), so the adapter is not unproven. The scenarios sit in a `failed/` subdirectory on purpose: `fixture_support::scenarios` reads only the top of the directory, so `every_fixture_classifies_as_expected` in `testrun/tests.rs` does not see them and needs no edit. Load them in tests with `fixture_support::load("unittest", "failed/multi")`. Never edit a copied byte. Plan-time captures on Python 3.14.4. unittest writes everything to stderr. The older header form `FAIL: name (module.Class)` (Python before 3.11) is not captured: write its test from a string in the test file and name it `documented` in the PROVENANCE row you add (source: the `TestCase.__str__` of CPython `Lib/unittest/case.py`, https://github.com/python/cpython/blob/main/Lib/unittest/case.py ). The files under `project/` carry `.txt` after their own name on purpose (no runner collects them): copy them as they are and never rename them in the repository. Run no test runner inside `loom/src/testrun/fixtures/` or inside the plan's bundle; a recapture runs on a copy in a scratch directory outside the repository, with the suffix dropped there.

## Parser rule: `failed_tests`

Source: the failure headers between the `====` rules, present with and without `-v`. One regex over the combined text: `(?m)^(?:FAIL|ERROR): ([A-Za-z_][A-Za-z0-9_]*) \(([A-Za-z0-9_.]+)\)(?: \(.*\))?$`. Capture 1 is the method, capture 2 the dotted path. The id is capture 2 when it ends with `.` + the method, else capture 2 + `.` + the method (Python before 3.11 prints `(module.Class)`).
- `FAIL: test_beta_fails (test_fixture.FixtureTests.test_beta_fails)` (`one-fail`, `suite`) gives `test_fixture.FixtureTests.test_beta_fails`.
- `ERROR: test_boom_raises (test_error.ErrorTests.test_boom_raises)` (`failed/error`) gives `test_error.ErrorTests.test_boom_raises`: a raised error is an `ERROR:` block.
- `FAIL: test_with_subtests (...) (i=1)` (`failed/nested`): the optional trailing group takes the subTest parameters; the same id from several subTests counts once (and then disagrees with the failure count, so `None`).
- `skipped` lines never match.
- Whole result `None` when the last `FAILED (` line holds `unexpected successes=`: such a test failed the run, no `FAIL:` or `ERROR:` header names it and `parse` does not count it, so a rerun of the named tests would pass over it (`failed/multi`, `failed/multi-quiet`).
- Whole result `None` when an id's method is `setUpClass`, `tearDownClass`, `setUpModule` or `tearDownModule` (`failed/nested`: `ERROR: setUpClass (test_nested.FixtureBroken)`), or a dotted path starts with `unittest.loader.` (a module that failed to import under `discover`, and the `no-match` fixture), or a header does not match the regex (`failed/pattern`: a name with spaces and pattern characters: the method group needs identifier characters, so the failure is not read and count agreement gives `None`). Also `None` for `failed/load-error` (a traceback, no header) and every passing or `no-match` scenario.
- Form of a returned name: the dotted id, distinct, first-seen order.
- Expected: `one-fail`, `suite` `["test_fixture.FixtureTests.test_beta_fails"]`; `failed/multi`, `failed/multi-quiet` `None` as captured (an unexpected success); each with the text `, unexpected successes=1` removed (an owned String in the test) `["test_multi.MultiTests.test_five_raises","test_multi.MultiTests.test_four_fails","test_multi.MultiTests.test_two_fails"]`; `failed/selected-multi` `["test_multi.MultiTests.test_five_raises","test_multi.MultiTests.test_two_fails"]`; `failed/selected-nested` `["test_nested.Outer.InnerTests.test_deep_fails"]`; `failed/selected-pattern` `None` (a loader error).

## Narrowing rule: `failed_only_argv`

Selector, unittest's own command line (`python3 -m unittest -h`): "tests: a list of any number of test modules, classes and test methods", e.g. `python3 -m unittest module.Class.test_method` (https://docs.python.org/3/library/unittest.html#command-line-interface). Dotted ids select exactly one method; there is no pattern syntax, so nothing is escaped. Captured proof on Python 3.14.4: `failed/selected-multi` (two ids, 2 tests), `failed/selected-nested` (an id through a nested class), `failed/selected-pattern` (a method name holding spaces and a dot cannot be selected: it ends as a loader `ERROR`; this is why the parser returns `None` for such a name).

- `WORDS = ["unittest"]` (`command_args` also strips `python3 -m` and `uv run python -m`, which stay in the head). `None` when the operands (`recognize::positionals(&args, super::VALUE_FLAGS)`) include `discover`, or `args` has `-s`, `--start-directory`, `-p`, `--pattern`, `-t` or `--top-level-directory` (the ids would not import from the start directory), or `args` holds `--`.
- **Early stop.** `None` when `args` may end the run at the first failure (the tests after it never ran, and a rerun by name would pass the criterion without them): a word that starts with `--f` (`--failfast`; argparse accepts any unique prefix, so `--fail` and `--f` too), or a word that matches `^-[A-Za-z]*f` (`-f`, and a short cluster such as `-vf`; `-kfoo` is refused with them, which costs one whole run). Source: `python3 -m unittest -h`, `-f, --failfast  Stop on first fail or error`. Plan 1's own list (`stops_early` in `testrun/rerun.rs`) knows `--failfast` and neither `-f` nor a prefix.
- Each id must match `^[A-Za-z_][A-Za-z0-9_]*(\.[A-Za-z_][A-Za-z0-9_]*)+$`, else `None`.
- Result: the head, then every word of `args` that is an option or an option value (`-v`, `-k x`, `-b`, `--durations 3`: walk `args`, drop a word only when it is an operand, using `super::VALUE_FLAGS` to know which words are values), then the ids. The old operands (modules, paths) are replaced by the ids, which are narrower.
- Examples:
  - `python3 -m unittest test_multi -v` with `["test_multi.MultiTests.test_two_fails","test_multi.MultiTests.test_five_raises"]` gives `python3 -m unittest -v test_multi.MultiTests.test_two_fails test_multi.MultiTests.test_five_raises`.
  - `uv run python -m unittest tests/test_x.py -k fast -q` with one id gives `uv run python -m unittest -k fast -q <id>`.
  - `python3 -m unittest discover`, `python3 -m unittest discover -s tests`, `python3 -m unittest -s x a`, an id with a space and an empty list give `None`.

## Tests (file `failed_tests.rs`, first line `use super::*;`; each test function under 50 lines)

- `each_failing_fixture_names_its_failed_tests`: every scenario under "Expected".
- `a_class_fixture_loader_or_pattern_failure_names_nothing`: `failed/nested`, `failed/pattern`, `failed/load-error`, `failed/selected-pattern`, `no-match` give `None`.
- `a_passing_run_names_nothing`: `one-pass`, `killed/plain`, `killed/verbose`.
- `an_unexpected_success_names_nothing`: `failed/multi` and `failed/multi-quiet` as captured give `None`.
- `a_count_mismatch_gives_none`: `failed/multi` with `, unexpected successes=1` removed names three tests; the same text with `failures=2, errors=1` changed to `failures=1, errors=1` gives `None`.
- `the_older_header_form_gives_the_class_dotted_with_the_method`: a string `FAIL: test_x (mod.Cls)` with `FAILED (failures=1)` and `Ran 1 test` gives `["mod.Cls.test_x"]`.
- `narrowing_replaces_the_operands_and_keeps_the_options`: the examples above.
- `discover_and_start_directory_give_none`.
- `a_command_that_may_stop_early_is_not_narrowed`: `python3 -m unittest test_multi` with each of `-f`, `-vf`, `--failfast`, `--fail` added gives `None`; without it, and with `-v -b`, `Some`.
- `a_name_with_pattern_characters_gives_none`: an id with a space, a `(` or a dot inside the method gives `None`.

Foreign output: test `unittest_ignores_other_runners_failures` loads `one-fail` and `suite` of each of these adapters (`cargo-test`, `cargo-nextest`, `go-test`, `pytest`, `vitest`, `jest`, `bun-test`, `mocha`, `node-test`, `minitest`, `rspec`, `unittest`, minus this adapter) and asserts `failed_tests` is `None` for each.

## Commands (scoped; run nothing wider)

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/unittest.rs loom/src/testrun/adapters/unittest/failed.rs loom/src/testrun/adapters/unittest/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::unittest
wc -l loom/src/testrun/adapters/unittest.rs loom/src/testrun/adapters/unittest/failed.rs
```

Run the `cargo test` line when the code compiles. If a fixture does not give the result this brief states, the parser is wrong, not the fixture: fix the parser, or stop and report the line you could not match.

## Traps

- `positionals` counts the value of a flag that is not in `VALUE_FLAGS` as an operand: use the adapter's own constant and test `-k fast` and `--durations 3`.
- Method names with a dot or a space can only come from `setattr`; they cannot be selected (see `failed/selected-pattern`), so `failed_tests` must not return them.
- A subTest id may appear in several headers; keep it once.

## Existing recorded runs: one path replaced

The recorded runs at the top of `loom/src/testrun/fixtures/unittest/` (captured before this plan) hold the capture session's working directory: every path in them that ends in `runner-projects/unittest` starts with a temporary directory whose name carries a numeric user id and a session id. You own these 2 files for this one edit, beside the files listed under "Files you own":

- loom/src/testrun/fixtures/unittest/one-fail.stderr
- loom/src/testrun/fixtures/unittest/suite.stderr

Do it first, before the parser:

1. `rg -n -m1 -F 'runner-projects/unittest' loom/src/testrun/fixtures/unittest/one-fail.stderr` shows one occurrence. The text to replace is the whole path prefix from its first `/` up to and including `runner-projects/unittest`; it is the same string in every file.
2. In each of the 2 files replace every occurrence of that exact prefix with `/home/user/project`, the placeholder the runs under `failed/` use (with a replace-all that changes these bytes alone, for example `perl -pi -e 's{\Q<the prefix>\E}{/home/user/project}g' <files>`; an editor that normalises line endings is not one: carriage returns and long lines stay). Change nothing else: no line added, removed or wrapped, no escape sequence touched, the final newline kept.
3. `rg -c -F '/runner-projects/' loom/src/testrun/fixtures/unittest` prints nothing (the pattern starts with a slash: `TESTS.md` names the capture project as `runner-projects/unittest` without one, and stays as it is), and `git diff --stat -- loom/src/testrun/fixtures/unittest` shows as many lines added as deleted.
4. Once the crate compiles, the adapter's `cargo test` lines of this brief pass on the changed text. A test that fails because it expected the old path: stop and report it with its name, and change no assertion.
5. Add one sentence to `PROVENANCE.md`, at the scenarios of the directory root: the path of the capture directory is replaced by `/home/user/project` in these 2 files and nothing else in them changed.

## Report

Files written with line counts; the three commands and their results; each place the tree differed from this brief; anything you did not do. Doctrine or README sentences you found false: list file and sentinel (do not edit them).
