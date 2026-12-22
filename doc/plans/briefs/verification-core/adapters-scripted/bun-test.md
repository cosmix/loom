Read doc/plans/briefs/verification-core/common.md first (decision D2.5 and the rules of the plan). A decision there or here is settled: if the tree contradicts one, stop and report; change nothing on your own.

# adapters-scripted / bun-test

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. You write two files, a test file and one mod line plus two method bodies in the adapter file. You design nothing: every rule below is settled.

Statements about the repository were read at commit 3d7d3271f (plan 1 has since changed `testrun/`, adding `rerun.rs`, `rerun_argv.rs`, `accounting.rs` and the trait methods `failed_only_argv`, `names_every_failure` and `counted_tests`; this adapter's file is unchanged). The stage base also holds plan 1's work. Before editing, read `loom/src/testrun/adapters/bun_test.rs` again (`loom map --outline`, then the ranges), and check that `fn failed_only_argv` exists in `loom/src/testrun/mod.rs` (default `None`). If it is missing, or the adapter already defines `failed_tests` or `failed_only_argv`, stop and report what you found.

## Files you own

- loom/src/testrun/adapters/bun_test.rs (the `mod failed;` line and two method bodies only; 355 lines at 3d7d3271f, it stays under 400)
- loom/src/testrun/adapters/bun_test/failed.rs (new, production, target about 110 lines)
- loom/src/testrun/adapters/bun_test/failed_tests.rs (new, tests; its name ends in `_tests`, so it is a test file with no length cap)
- loom/src/testrun/fixtures/bun-test/failed/** , loom/src/testrun/fixtures/bun-test/project/** , loom/src/testrun/fixtures/bun-test/PROVENANCE.md (copied, see "Fixtures")

No other file is yours. Do not edit `testrun/mod.rs`, `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/tests.rs`, `testrun/rerun*.rs`, `fixture_support.rs` or another adapter. Do not edit any existing fixture file.

## Pinned signatures

In `adapters/bun_test.rs`, next to the other `mod`/`use` lines add `mod failed;` (the adapter `cargo_test.rs` declares `mod evidence;` the same way) and inside `impl TestRunnerAdapter for BunTest`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/bun_test/failed.rs`:

```rust
//! Names the failed tests of a `bun test` run and narrows its argv to them.
pub(super) fn failed_tests(out: &RunOutput<'_>) -> Option<Vec<String>>;
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>;
```

and at the end of the file (the pattern of `testrun/failed.rs`):

```rust
#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

Use only: `crate::testrun::recognize::{combined_output, command_args, has_flag, pattern}`, `crate::testrun::command::regex_literal`, `command::regex_literal` only, `regex::Regex`, `std::sync::LazyLock`, `super::ADAPTER` with `use crate::testrun::TestRunnerAdapter;`. Dedupe names with `Vec::contains` (no helper from another module). Every function stays under 50 lines.

Two rules shared by every function of this stage:

1. **Count agreement.** `failed_tests` returns `Some(names)` only when `names` is not empty and `ADAPTER.parse(out).failed == Some(names.len() as u64)`, where `ADAPTER` is the static of the adapter file (`super::ADAPTER`). Otherwise `None`. Read the adapter's `parse` to see what it counts: bun prints `N fail` once; `parse(...).failed` is that number (a load error prints `1 fail` and `1 error` but no `(fail)` line, so the names do not number it and the result is `None`).
2. **Head words.** `failed_only_argv` copies the words in front of the command verbatim (prefixes such as `env`, `bundle exec`, `uv run`, `bunx`) and never adds or removes one. Compute them once: `let args = command_args(argv, WORDS)?; let head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();` (`args` is a suffix of `argv`). It returns `None` when `failed` is empty or a name holds a newline or a NUL.

## Fixtures

Copy, byte for byte, the whole directory `doc/plans/briefs/verification-core/fixtures/bun-test/` into `loom/src/testrun/fixtures/bun-test/` (the `failed/` scenarios, the `project/` sources, `PROVENANCE.md`); the PROVENANCE rows are `captured` (bun 1.3.14), so the adapter is not unproven. The scenarios sit in a `failed/` subdirectory on purpose: `fixture_support::scenarios` reads only the top of the directory, so `every_fixture_classifies_as_expected` in `testrun/tests.rs` does not see them and needs no edit. Load them in tests with `fixture_support::load("bun-test", "failed/multi")`. Never edit a copied byte. The nine runs of `failed/` are plan-time captures on bun 1.3.14; the pre-existing top-level scenarios stay as they are. The files under `project/` carry `.txt` after their own name on purpose (no runner collects them): copy them as they are and never rename them in the repository. Run no test runner inside `loom/src/testrun/fixtures/` or inside the plan's bundle; a recapture runs on a copy in a scratch directory outside the repository, with the suffix dropped there.

## Parser rule: `failed_tests`

Source of every line: the fixtures named here (bun prints all of it on stderr; `combined_output` joins both streams and strips ANSI codes).

- Line rule, one regex: `(?m)^(?:\(fail\)|✗) (.+?) \[[0-9.]+ ?(?:ms|s|µs|us|ns)\]\s*$`, first capture.
  - `(fail) beta_fails [0.34ms]` (`one-fail`, `suite`) gives `beta_fails`.
  - `(fail) outer > inner > deep_fails [0.12ms]` (`failed/nested`) gives `outer > inner > deep_fails`: a test in a `describe` is named by its describe titles and its own title joined with ` > `.
  - `(fail) adds (2 + 2) [x] $1 ^a|b.c* [0.13ms]` (`failed/pattern`): the lazy capture ends at the last ` [<time>]`, so brackets inside the name survive.
  - `(fail) too_slow [20.37ms]` (`failed/timeout`, the next line `  ^ this test timed out after 20ms.` is not matched) and `(fail) with_hook > hooked [0.09ms]` (`failed/hook`, a `beforeEach` that throws).
  - With `FORCE_COLOR=1` (`failed/color`) bun prints `✗ two_fails [0.11ms]` inside ANSI codes; after the strip the same regex reads it through its `✗` alternative.
  - `--dots` (`failed/dots`), `--only-failures` and `--reporter=junit --reporter-outfile=...` (`failed/junit`) print the same `(fail) ...` lines.
- Form of a returned name: the text exactly as printed (describe titles joined by ` > `), distinct, in first-seen order.
- `None` when: no line matches (a passing run, `no-match`, `path-no-match`, `filter-no-file`, `killed/plain`, a load error: `failed/load-error` prints `# Unhandled error between tests` and no `(fail)` line); count agreement fails; `(skip)` and `(todo)` lines never match.
- Expected results: `one-fail` and `suite` `["beta_fails"]`; `failed/error` `["boom_throws"]`; `failed/multi`, `failed/dots`, `failed/only-failures`, `failed/junit`, `failed/color` `["two_fails","four_fails","five_throws"]`; `failed/nested` `["outer > inner > deep_fails","outer > shallow_fails"]`; `failed/pattern` `["adds (2 + 2) [x] $1 ^a|b.c*","has a \"quote\" and an it's"]`; `failed/hook` `["with_hook > hooked"]`; `failed/ambiguous` and `failed/selected-ambiguous` `["outer > item"]`; `failed/timeout` `["too_slow"]`; `failed/load-error` `None`.

## Narrowing rule: `failed_only_argv`

Selector, from bun's own help (`bun test --help`, https://bun.com/docs/cli/test): `-t, --test-name-pattern=<val>  Run only tests with a name that matches the given regex.` The regex is tested against the full name, describe titles joined by a space. Captured proof on bun 1.3.14: `failed/selected-nested` (`-t 'outer inner deep_fails'` ran 1 test, 2 filtered out) and `failed/selected-pattern` (the escaped, anchored name of `failed/pattern` ran 1 test, 2 filtered out).

- `WORDS = ["bun","test"]`. `None` when `args` has `-t` or `--test-name-pattern` (`has_flag` covers `--flag=value`): an existing selection is not merged.
- **Early stop.** `--bail` and `--bail=<n>` (bun's only such flag, `bun test --help` of 1.3.14) are refused by plan 1's `stops_early` before this rule is called; add nothing for them. The stage's contract `scripted-early-stop-commands-are-never-narrowed` proves it. Known limit: a `bail` set in `bunfig.toml`.
- Name to pattern: split the name on ` > `, escape each part with `regex_literal`, join the parts with `(?: > | )`, wrap in `^` and `$`. The printed ` > ` is either the mark between two titles, which bun matches as one space, or text of a title, which it matches as written, and the output does not say which. The pattern takes both readings, so the test that failed is always among the selected. Join the patterns of all names with `|` into one word.
- Result: `argv` unchanged, then `-t`, then the pattern word (every other argument, the file operands included, stays).
- Why a plain space is wrong: a file with a failing test titled `outer > item` and a passing one titled `outer item` answers `-t '^outer item$'` with `1 pass`, exit 0 (seen on bun 1.3.14), and the gate would hold a pass for a test that still fails. `failed/ambiguous` is that file's whole run; `failed/selected-ambiguous` is the run with the pattern of this rule: both tests ran, `1 pass`, `1 fail`, exit 1. The other test the pattern can select costs one more test and never hides the failed one.
- Examples:
  - `bun test fixture.test.js` with `["beta_fails"]` gives `bun test fixture.test.js -t ^beta_fails$`.
  - `env CI=1 bun test src` with `["outer > inner > deep_fails","outer > shallow_fails"]` gives `env CI=1 bun test src -t ^outer(?: > | )inner(?: > | )deep_fails$|^outer(?: > | )shallow_fails$` (the last word holds spaces; the caller quotes it).
  - `bun test names.test.js` with `["adds (2 + 2) [x] $1 ^a|b.c*"]` gives the pattern word `^adds \(2 \+ 2\) \[x\] \$1 \^a\|b\.c\*$`, the one captured in `failed/selected-pattern`.
  - `bun test x.test.js -t foo`, `bun test --test-name-pattern=foo`, `bun run build` and an empty `failed` give `None`.

## Tests (file `failed_tests.rs`, first line `use super::*;`; each test function under 50 lines)

- `each_failing_fixture_names_its_failed_tests`: every failing scenario listed under "Parser rule", each with its expected vector (also `.nocolor` variants of `one-fail` and `suite`).
- `a_passing_no_match_or_load_failure_names_nothing`: `one-pass`, `no-match`, `path-no-match`, `filter-no-file`, `killed/plain`, `failed/load-error` give `None`.
- `a_count_mismatch_gives_none`: take `failed/multi` text, replace `3 fail` with `2 fail` in an owned String, expect `None`; take `one-fail` stderr, remove the `(fail)` line, expect `None`.
- `narrowing_keeps_the_other_arguments`: the examples above, as argv words.
- `a_name_with_pattern_characters_selects_only_itself`: the pattern word for `adds (2 + 2) [x] $1 ^a|b.c*` equals the literal given above (the selector captured in `failed/selected-pattern`), and the name `a.b` gives `^a\.b$` (the dot is escaped, so `aXb` is not selected).
- `an_ambiguous_title_selects_the_failed_test`: the pattern word for `outer > item` is `^outer(?: > | )item$`; compiled with the regex crate it matches `outer > item` and `outer item` and not `outer items`; the summary of `failed/selected-ambiguous` classifies as `Failed`.
- `an_existing_selection_or_foreign_command_gives_none`.

Foreign output: test `bun_ignores_other_runners_failures` loads `one-fail` and `suite` of each of these adapters (`cargo-test`, `cargo-nextest`, `go-test`, `pytest`, `vitest`, `jest`, `bun-test`, `mocha`, `node-test`, `minitest`, `rspec`, `unittest`, minus this adapter) and asserts `failed_tests` is `None` for each.

## Commands (scoped; run nothing wider)

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/bun_test.rs loom/src/testrun/adapters/bun_test/failed.rs loom/src/testrun/adapters/bun_test/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::bun_test
wc -l loom/src/testrun/adapters/bun_test.rs loom/src/testrun/adapters/bun_test/failed.rs
```

Run the `cargo test` line when the code compiles. If a fixture does not give the result this brief states, the parser is wrong, not the fixture: fix the parser, or stop and report the line you could not match.

## Traps

- bun prints failures on stderr; do not read stdout only.
- `-t` is a regex search, unanchored unless you anchor it; always emit `^` and `$`.
- The pattern word contains spaces and `$`; do not shell-quote it yourself (`narrowed_command` of plan 1 quotes every word).
- `✗` can occur in a test's own console output; count agreement is the guard, keep it.

## Existing recorded runs: one path replaced

The recorded runs at the top of `loom/src/testrun/fixtures/bun-test/` (captured before this plan) hold the capture session's working directory: every path in them that ends in `runner-projects/bun-test` starts with a temporary directory whose name carries a numeric user id and a session id. You own these 4 files for this one edit, beside the files listed under "Files you own":

- loom/src/testrun/fixtures/bun-test/one-fail.stderr
- loom/src/testrun/fixtures/bun-test/one-fail.nocolor.stderr
- loom/src/testrun/fixtures/bun-test/suite.stderr
- loom/src/testrun/fixtures/bun-test/suite.nocolor.stderr

Do it first, before the parser:

1. `rg -n -m1 -F 'runner-projects/bun-test' loom/src/testrun/fixtures/bun-test/one-fail.stderr` shows one occurrence. The text to replace is the whole path prefix from its first `/` up to and including `runner-projects/bun-test`; it is the same string in every file.
2. In each of the 4 files replace every occurrence of that exact prefix with `/home/user/project`, the placeholder the runs under `failed/` use (with a replace-all that changes these bytes alone, for example `perl -pi -e 's{\Q<the prefix>\E}{/home/user/project}g' <files>`; an editor that normalises line endings is not one: carriage returns and long lines stay). Change nothing else: no line added, removed or wrapped, no escape sequence touched, the final newline kept.
3. `rg -c -F '/runner-projects/' loom/src/testrun/fixtures/bun-test` prints nothing (the pattern starts with a slash: `TESTS.md` names the capture project as `runner-projects/bun-test` without one, and stays as it is), and `git diff --stat -- loom/src/testrun/fixtures/bun-test` shows as many lines added as deleted.
4. Once the crate compiles, the adapter's `cargo test` lines of this brief pass on the changed text. A test that fails because it expected the old path: stop and report it with its name, and change no assertion.
5. Add one sentence to `PROVENANCE.md`, at the scenarios of the directory root: the path of the capture directory is replaced by `/home/user/project` in these 4 files and nothing else in them changed.

## Report

Files written with line counts; the three commands and their results; each place the tree differed from this brief; anything you did not do. Doctrine or README sentences you found false: list file and sentinel (do not edit them).
