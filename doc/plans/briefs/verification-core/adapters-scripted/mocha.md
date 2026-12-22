Read doc/plans/briefs/verification-core/common.md first (decision D2.5 and the rules of the plan). A decision there or here is settled: if the tree contradicts one, stop and report; change nothing on your own.

# adapters-scripted / mocha

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. You write two files, a test file and one mod line plus two method bodies in the adapter file. You design nothing: every rule below is settled.

Statements about the repository were read at commit 3d7d3271f (plan 1 has since changed `testrun/`, adding `rerun.rs`, `rerun_argv.rs`, `accounting.rs` and the trait methods `failed_only_argv`, `names_every_failure` and `counted_tests`; this adapter's file is unchanged). The stage base also holds plan 1's work. Before editing, read `loom/src/testrun/adapters/mocha.rs` again (`loom map --outline`, then the ranges), and check that `fn failed_only_argv` exists in `loom/src/testrun/mod.rs` (default `None`). If it is missing, or the adapter already defines `failed_tests` or `failed_only_argv`, stop and report what you found.

## Files you own

- loom/src/testrun/adapters/mocha.rs (the `mod failed;` line and two method bodies only; 312 lines at 3d7d3271f, it stays under 400)
- loom/src/testrun/adapters/mocha/failed.rs (new, production, target about 130 lines)
- loom/src/testrun/adapters/mocha/failed_tests.rs (new, tests; its name ends in `_tests`, so it is a test file with no length cap)
- loom/src/testrun/fixtures/mocha/failed/** , loom/src/testrun/fixtures/mocha/project/** , loom/src/testrun/fixtures/mocha/PROVENANCE.md (copied, see "Fixtures")

No other file is yours. Do not edit `testrun/mod.rs`, `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/tests.rs`, `testrun/rerun*.rs`, `fixture_support.rs` or another adapter. Do not edit any existing fixture file.

## Pinned signatures

In `adapters/mocha.rs`, next to the other `mod`/`use` lines add `mod failed;` (the adapter `cargo_test.rs` declares `mod evidence;` the same way) and inside `impl TestRunnerAdapter for Mocha`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/mocha/failed.rs`:

```rust
//! Names the failed tests of a `mocha` run from its failure summary and narrows its argv to them.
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

1. **Count agreement.** `failed_tests` returns `Some(names)` only when `names` is not empty and `ADAPTER.parse(out).failed == Some(names.len() as u64)`, where `ADAPTER` is the static of the adapter file (`super::ADAPTER`). Otherwise `None`. Read the adapter's `parse` to see what it counts: mocha prints `N failing` once; `parse(...).failed` is that number.
2. **Head words.** `failed_only_argv` copies the words in front of the command verbatim (prefixes such as `env`, `bundle exec`, `uv run`, `bunx`) and never adds or removes one. Compute them once: `let args = command_args(argv, WORDS)?; let head = argv.get(..argv.len().checked_sub(args.len())?)?.to_vec();` (`args` is a suffix of `argv`). It returns `None` when `failed` is empty or a name holds a newline or a NUL.

## Fixtures

Copy, byte for byte, the whole directory `doc/plans/briefs/verification-core/fixtures/mocha/` into `loom/src/testrun/fixtures/mocha/` (the `failed/` scenarios, the `project/` sources, `PROVENANCE.md`); the new rows are `documented`. The directory already holds captured top-level scenarios, so the adapter is not marked unproven, but the rows of `failed/` are documented and say so. The scenarios sit in a `failed/` subdirectory on purpose: `fixture_support::scenarios` reads only the top of the directory, so `every_fixture_classifies_as_expected` in `testrun/tests.rs` does not see them and needs no edit. Load them in tests with `fixture_support::load("mocha", "failed/multi")`. Never edit a copied byte. The pre-existing one-fail and suite scenarios are captured (mocha 12.0.2); the four `failed/` scenarios are hand-written from the runner source named in PROVENANCE.md (mocha is not installed at plan time and needs a download). File locations and timings in them are illustrative. The files under `project/` carry `.txt` after their own name on purpose (no runner collects them): copy them as they are and never rename them in the repository. Run no test runner inside `loom/src/testrun/fixtures/` or inside the plan's bundle; a recapture runs on a copy in a scratch directory outside the repository, with the suffix dropped there.

## Parser rule: `failed_tests`

Read only the failure summary: the text after the last line matching `^\s*[0-9]+ failing\b`. (The test tree printed before it also holds `  1) beta_fails` lines; they are not summary headers.) Source: mocha's `Base.list` (`lib/reporters/base.js` of mocha 12.0.2): for each failure it prints `  N) ` + the title path, one title per line, each level indented two more spaces than the one above, and `:` after the last title. Every reporter that extends the base (spec, dot, list, min, progress, landing, nyan) ends with this summary.

Algorithm for one summary entry: a header line matches `^  ([0-9]+)\) (.*)$` (exactly two leading spaces). Titles = [capture 2]. While the next line begins with exactly `5 + 2 * titles.len()` spaces and then a non-space character, push that line's text (after the spaces) onto titles. Strip one trailing `:` from the last title. The name is the titles joined with one space (mocha's full title, the text its `--grep` is tested against).
- `  1) beta_fails:` (`one-fail`, `suite`, captured) gives `beta_fails`.
- `  1) suite` / `       two_fails:` (`failed/multi`) gives `suite two_fails`.
- `  1) outer` / `       inner` / `         deep_fails:` (`failed/nested`) gives `outer inner deep_fails`.
- `  1) boom_throws:` followed by `     Error: boom` (`failed/error`): the message line has 5 spaces, fewer than the 7 a title line needs, so it is not a title.
- `  1) adds (2 + 2) [x] $1 ^a|b.c*:` (`failed/pattern`) gives the name unchanged.

- Form of a returned name: the full title (titles joined by a space), distinct, first-seen order.
- `None` when: there is no `N failing` line (passing run, `no-match`, a file that failed to load: mocha prints no such line); no header is read; any name contains ` hook for "` (a failed `before`/`after` hook, `"before each" hook for "x"`, is not a test that can be selected); count agreement fails.
- Expected: `one-fail`, `suite` `["beta_fails"]`; `failed/multi` `["suite two_fails","suite four_fails","suite five_throws"]`; `failed/error` `["boom_throws"]`; `failed/nested` `["outer inner deep_fails","outer shallow_fails"]`; `failed/pattern` `["adds (2 + 2) [x] $1 ^a|b.c*"]`.

## Narrowing rule: `failed_only_argv`

Selector, from mocha's own source (`lib/mocha.cjs`, `Mocha.prototype.grep`): a `--grep` value that is not of the form `/re/flags` becomes `new RegExp(value)` and is tested against the full title; the CLI documents it at https://mochajs.org/#-grep-regexp-g-regexp . So an exact selection is `^<escaped full title>$`, and a name that has a `describe` parent only matches with its parents in front of it. The value must not start with `/`; ours starts with `^`.

- `WORDS = ["mocha"]`. `None` when `args` has `--grep`, `-g`, `--fgrep`, `-f`, `--invert` or `-i` (`has_flag`). 
- **Early stop.** `None` when `args` has `--bail` or a word that matches `^-[A-Za-z]*b` (`-b`, a short cluster such as `-cb`): mocha then stops after the first failure (https://mochajs.org/running/cli/, `--bail, -b`), the tests after it never ran, and a rerun by name would pass the criterion without them. `--no-bail` stays allowed. Plan 1's own list (`stops_early` in `testrun/rerun.rs`) reads `-b` for jest only. Known limit: `bail: true` in a mocha configuration file shows in neither the command nor the output.
- Pattern: `^(?:` + the names, each through `regex_literal`, joined by `|` + `)$`. One name still gets the group.
- Result: `argv` unchanged, then `--grep`, then the pattern word. The file operands stay, so the run is bounded by them as before.
- Examples:
  - `bunx mocha fixture.test.js` with `["beta_fails"]` gives `bunx mocha fixture.test.js --grep ^(?:beta_fails)$`.
  - `npx mocha spec/a.js --reporter spec` with `["suite two_fails","suite four_fails"]` gives `npx mocha spec/a.js --reporter spec --grep ^(?:suite two_fails|suite four_fails)$`.
  - the name `suite value (a)+` (the `collision.test.cjs` fixture of this directory) gives the pattern word `^(?:suite value \(a\)\+)$`, which does not select `suite value (a)+ suffix` or `prefix value (a)+`.
  - `mocha -g x`, `mocha --invert`, a non-mocha command and an empty list give `None`.

## Tests (file `failed_tests.rs`, first line `use super::*;`; each test function under 50 lines)

- `each_failing_fixture_names_its_failed_tests`: every scenario under "Expected" (also the `.nocolor` variants of `one-fail` and `suite`).
- `a_passing_or_unloaded_run_names_nothing`: `one-pass`, `no-match` give `None`; a string with a `SyntaxError` trace and no `failing` line gives `None`.
- `a_hook_failure_names_nothing`: a built string with `1 failing` and the entry `  1) suite` / `       "before each" hook for "x":` gives `None`.
- `a_count_mismatch_gives_none`: `failed/multi` with `3 failing` changed to `2 failing` gives `None`.
- `the_tree_lines_before_the_summary_are_not_headers`: `failed/nested` returns exactly two names although `    2) shallow_fails` also appears in the tree.
- `narrowing_keeps_the_other_arguments`: the examples above.
- `a_command_that_may_stop_early_is_not_narrowed`: `mocha spec/a.js` with each of `-b`, `-cb`, `--bail` added gives `None`; with `--no-bail` `Some`.
- `a_name_with_pattern_characters_selects_only_itself`: the `value (a)+` example, and a Rust-side check that the pattern word contains no unescaped `(`, `+` or `.` of the name.

Foreign output: test `mocha_ignores_other_runners_failures` loads `one-fail` and `suite` of each of these adapters (`cargo-test`, `cargo-nextest`, `go-test`, `pytest`, `vitest`, `jest`, `bun-test`, `mocha`, `node-test`, `minitest`, `rspec`, `unittest`, minus this adapter) and asserts `failed_tests` is `None` for each.

## Commands (scoped; run nothing wider)

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/mocha.rs loom/src/testrun/adapters/mocha/failed.rs loom/src/testrun/adapters/mocha/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::mocha
wc -l loom/src/testrun/adapters/mocha.rs loom/src/testrun/adapters/mocha/failed.rs
```

Run the `cargo test` line when the code compiles. If a fixture does not give the result this brief states, the parser is wrong, not the fixture: fix the parser, or stop and report the line you could not match.

## Traps

- A fixture row is `documented`: keep its PROVENANCE type, do not relabel it `captured`.
- `single_test_command` of the adapter (not yours) builds `--grep ^name$` from the bare name; a nested test needs the full title. Do not copy that.
- The plan-1 test `a_runner_without_failed_test_names_gets_the_tail` (stage `gate-evidence`) uses the mocha fixture to prove that a runner without failed-test names gets the failure tail. Once `failed_tests` exists for mocha that premise is false. Before anything else run `rg -n a_runner_without_failed_test_names_gets_the_tail loom/src loom/tests` at the stage base. If it is found, do NOT edit it: name the file and line in your report.
- Mocha's summary also prints stack lines that start with five spaces; only the title-level rule (exact indent, two more per level) may read a title.

## Report

Files written with line counts; the three commands and their results; each place the tree differed from this brief; anything you did not do. Doctrine or README sentences you found false: list file and sentinel (do not edit them).
