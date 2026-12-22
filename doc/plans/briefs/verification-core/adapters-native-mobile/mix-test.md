Read doc/plans/briefs/verification-core/common.md first, whole (decision D2.5 and the rules of the plan bind this brief). Every decision is settled below; if one is not, or the tree contradicts a statement, stop and report it instead of choosing.

# adapters-native-mobile / mix-test

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. Statements about the repository were read at commit 3d7d3271f; read `loom/src/testrun/adapters/mix_test.rs` again at the stage base before editing, and `loom/src/testrun/mod.rs` for the trait method `failed_only_argv` (plan 1 added it: `fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>`, default `None`). If that method is missing, stop and report.

The fixture directory is `loom/src/testrun/fixtures/mix-test/`; it already holds `PROVENANCE.md`, `TESTS.md`, the documented-format scenarios and `killed/` (captured on Mix 1.20.5). Plan-time files are under `doc/plans/briefs/verification-core/fixtures/mix-test/`.

## Files you own

- `loom/src/testrun/adapters/mix_test.rs` (one `mod failed;` line after the imports and three method bodies; no other edit, no existing test touched)
- `loom/src/testrun/adapters/mix_test/failed.rs` (new, production, at most 150 lines)
- `loom/src/testrun/adapters/mix_test/failed_tests.rs` (new, tests, no length cap)
- `loom/src/testrun/fixtures/mix-test/` (new files only; no existing fixture byte changes)

No other file is yours. `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/mod.rs`, `testrun/tests.rs`, `testrun/rerun*.rs` and the other adapters stay untouched. Dedupe names with the standard library (a `Vec` and `contains`); do not call `testrun::failed::distinct`.

## Pinned code

In `adapters/mix_test.rs`, inside `impl TestRunnerAdapter for ...`, after the existing methods:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, self.parse(out).failed)
    }

    fn names_every_failure(&self, _argv: &[String], out: &RunOutput<'_>, names: &[String]) -> bool {
        crate::testrun::accounting::counted(self.parse(out).failed, names.len())
            && crate::testrun::accounting::none_unfinished(self.unfinished_tests(out))
            && !failed::stopped_early(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/mix_test/failed.rs`:

```rust
pub(super) fn failed_tests(out: &RunOutput<'_>, failed_count: Option<u64>) -> Option<Vec<String>>;
pub(super) fn stopped_early(out: &RunOutput<'_>) -> bool;
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>;

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

`failed_count` is the adapter's own `parse(out).failed`. Imports available: `crate::testrun::recognize::{pattern, strip_ansi, command_args, has_flag}`, `crate::testrun::command::regex_literal`, `crate::testrun::RunOutput`; regexes are `LazyLock<Regex>` statics built with `pattern(...)` as the adapter does. `failed_only_argv` returns `None` first when `failed` is empty or a name holds a newline or a NUL. It returns plain argv words; the caller quotes them for the shell.

Layout rule check (read at 3d7d3271f): production files are those whose path components have no stem equal to `tests`, starting with `tests_` or `test_`, or ending in `_tests` (`loom/tests/maintainability/scanner.rs`, `is_test_path`). `adapters/mix_test/failed.rs` is production (the directory stem `mix_test` ends in `_test`, which that rule does not count) and `failed_tests.rs` is a test file; the same split holds for `adapters/cargo_test/evidence.rs` and `evidence_tests.rs`.

## Evidence: unproven (D2.5 c)

No Elixir is installed on the plan host. Rung 3: WebFetch returns summaries, never file text, so no upstream file was copied; what it returned and the brief relies on: the ExUnit formatter test (`lib/ex_unit/test/ex_unit/formatter_test.exs`, elixir-lang/elixir `main`, commit 1946b9379, 2026-12-20) expects a failure as `1) world (Hello)` with `test/ex_unit/formatter_test.exs:1` on the next line (the test named "formats test errors"); the Mix.Tasks.Test documentation (https://mix.hexdocs.pm/Mix.Tasks.Test.html) states that `mix test test/some/particular/file_test.exs:12:24` runs the tests at those lines, that a line which starts a `describe` includes every test in it, that a line filter equals `--exclude test --include line:12`, that exclusions are computed before inclusions, and that the exit status on failure is 2 by default. Rung 4: two scenarios under `doc/plans/briefs/verification-core/fixtures/mix-test/failed/` are written from that format and from the existing `one-fail` and `suite`; the `--trace` per-test line shape (`  * test fast (0.00ms) [L#4]`) is taken from the captured `killed/trace`.

| Failure form | Evidence | Scenario |
| --- | --- | --- |
| assertion failure | documented | top-level `one-fail`, `suite`; `failed/two-failures` |
| raised exception in a test | documented | `failed/two-failures` (`** (RuntimeError) boom`) |
| several failures, several files | documented | `failed/two-failures` |
| failure in a `describe` | documented | `failed/two-failures` (`test lexer splits on spaces`: describe name then test name) |
| name with spaces, quotes, brackets, parens, `+` | documented | `failed/two-failures` (4th) |
| `--trace` | documented, shape from captured `killed/trace` | `failed/two-failures-trace` |
| exit or error in `setup`/`setup_all`, doctest failure, several tests on one line | uncovered | header may carry no `.exs` location or share a line; the location rule or the count rule gives `None` |

Copy both scenarios (and nothing else) from `doc/plans/briefs/verification-core/fixtures/mix-test/failed/` to `loom/src/testrun/fixtures/mix-test/failed/`. Append these rows to the existing `PROVENANCE.md` (extend, never replace):

```text
| failed/two-failures | documented | ExUnit failure format as in one-fail; header and location lines per elixir-lang/elixir formatter_test.exs (main, 1946b9379) |
| failed/two-failures-trace | documented | same, with the --trace module and test lines in the shape of killed/trace |
```

Then add a section `## Unproven`: the failed-test parser rests on documented output; uncovered forms: exit or error in setup, doctest, tests sharing one line.

First doc-comment line of `failed.rs` (exactly): `//! Unproven: written from the documented format of ExUnit output.`

## failed_tests rule

Text: `strip_ansi(stdout)`, a newline, `strip_ansi(stderr)`. Read it line by line.

1. A header line matches `^\s*\d+\) (.+) \(([\w.]+)\)\s*$` (`  1) test alpha fails (AlphaTest)`). The name is the location on the NEXT line: it must match `^\s+(\S+\.exs):(\d+)\s*$` (`     test/alpha_test.exs:10`); the name is `<file>:<line>`. A header whose next line has no such location makes the whole result `None` (a doctest or a setup failure).
2. Distinct names in first-seen order (a `Vec`). `None` when there are none.
3. Count rule: `None` unless `failed_count == Some(n)`, `n` the number of distinct names. The parse reads `N tests, M failures` (an output with doctests starts that line `1 doctest, ...`, which the parse does not read: `None`). Two failed tests on one line give `n` below `M`, so `None`.
4. `None` for a passing run, `no-match`, `build-error`, `killed/*`.

Results: `one-fail`, `suite`: `["test/alpha_test.exs:10"]`; `failed/two-failures`: `test/alpha_test.exs:10`, `test/parser_test.exs:22`, `test/lexer_test.exs:14`, `test/quote_test.exs:5`; `failed/two-failures-trace`: `test/alpha_test.exs:10`, `test/parser_test.exs:22`.

## stopped_early rule

`--max-failures <n>`, on the command line or set in `ExUnit.start`/`ExUnit.configure`, ends the suite once `n` tests failed (Mix.Tasks.Test documentation above). The tests after it never ran, the failed count and the names still agree, and a rerun by name would pass the criterion without them. ExUnit then writes `--max-failures reached, aborting test suite` (`lib/ex_unit/lib/ex_unit/cli_formatter.ex`, `handle_cast(:max_failures_reached, ..)`, elixir-lang/elixir `main`, read 2026-12-22), with no newline after it. `stopped_early` is whether the text of the parser rule contains `--max-failures reached, aborting test suite`. It is judged in `names_every_failure`, the trait method plan 1 added for a stop the command does not show: the names still show in the gate report, and the criterion reruns whole.

## failed_only_argv rule

Selection from the runner's own CLI: `mix test <file>:<line>[:<line>]` (Mix.Tasks.Test documentation above). The adapter's own `single_test_command` selects by `--only test:<name>`; the rule does not use it, because a name can repeat across modules and a location cannot.

1. `args = command_args(argv, &["mix", "test"])?`; `head = argv[..argv.len() - args.len()]`.
2. `None` when `args` holds `--`, `--only`, `--include`, `--exclude`, `--failed` or `--stale` (use `has_flag`): a line filter is an inclusion that overrides exclusions, and it cannot merge with the others. **Early stop:** `None` also for `--max-failures` (both `--max-failures 1` and `--max-failures=1`).
3. Each name must match `^([^:\s]+):(\d+)$`, else `None`. Group the names by file in first-seen order; a file's lines join as `<file>:<l1>:<l2>`.
4. Drop every operand of `args` (a word that does not start with `-` and is not the value after an option of this list: `--seed`, `--max-cases`, `--timeout`, `--slowest`, `--formatter`, `--partitions`, `--partition`, `--exit-status`, `--color`; `--opt=value` takes no following word; copy the list as a private constant in `failed.rs`). Keep every other word.
5. Result: `head + kept + grouped`.

| argv | failed | result |
| --- | --- | --- |
| `mix test` | `test/a_test.exs:10`, `test/b_test.exs:5`, `test/a_test.exs:22` | `mix test test/a_test.exs:10:22 test/b_test.exs:5` |
| `mix test --trace test/a_test.exs test/b_test.exs --seed 0` | `test/a_test.exs:10` | `mix test --trace --seed 0 test/a_test.exs:10` |
| `env MIX_ENV=test mix test` | `test/a_test.exs:10` | `env MIX_ENV=test mix test test/a_test.exs:10` |
| `mix test --only slow` | `test/a_test.exs:10` | `None` |
| `mix test --max-failures 1` | `test/a_test.exs:10` | `None` |
| `mix test` | `not a location` | `None` |

A file path holding `:` or a space cannot be named: `None` (the name regex fails).

## Tests (in `failed_tests.rs`, names pinned)

- `a_failing_fixture_names_its_failed_tests`: the results above.
- `a_passing_no_match_or_build_error_run_names_none`: `one-pass`, `no-match`, `no-match.excluded`, `build-error`, `killed/plain`, `killed/trace`.
- `a_foreign_failure_line_names_none`: the `one-fail` fixtures of cargo-test, go-test, pytest, vitest, jest, swift-test and ctest.
- `a_count_mismatch_names_none`: `failed/two-failures` with its `4 failures` line changed to `5 failures`; a header with no location line under it; two headers with the same location.
- `narrowing_keeps_the_other_arguments`: the table rows.
- `a_name_with_pattern_characters_selects_only_itself`: the location form has no pattern: assert that `test/it's [x] (y) + z_test.exs:5` gives `None` (a space) and that `test/a+b_test.exs:5` is passed through as one word unchanged, with no escape character added.
- `a_selection_it_cannot_merge_gives_none`: `--only`, `--include`, `--exclude`, `--failed`, `--stale`, `--`, an empty list.
- `a_command_that_may_stop_early_is_not_narrowed`: `mix test` with `--max-failures 1`, `--max-failures=3` gives `None`, `mix test --max-cases 1` `Some`; and `ADAPTER.names_every_failure` is true for `failed/two-failures` with its four names and false for the same text with `--max-failures reached, aborting test suite` added before the `Finished in` line.

## Check before reporting

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/mix_test.rs loom/src/testrun/adapters/mix_test/failed.rs loom/src/testrun/adapters/mix_test/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::mix_test
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests::every_fixture_classifies_as_expected
wc -l loom/src/testrun/adapters/mix_test.rs loom/src/testrun/adapters/mix_test/failed.rs
```

The two `cargo test` lines need the crate to compile, which needs plan 1's trait method; if a file outside yours blocks the build, report it and stop.

## Report

Files written with line counts; each command and its result; the names each fixture returned if a test failed; anything left undone; any sentence in a doc comment or README you found false. Record nothing outside your files.

`mix_test.rs` is 209 lines and gains about 9; its name ends in `_test`, so test integrity and the layering contract read it as a test file: add no `#[test]`, edit no assertion.

## If the real runner differs

This parser and this narrowing rule are written from the runner's documented format. The runner's own source and expected-output files were not read, and no file was fetched for this brief. Say so in `PROVENANCE.md`, next to the source each documented scenario was written from.

- Where real output differs from the scenarios here, the line rule matches nothing or the count rule disagrees, and `failed_tests` returns `None`: the gate reruns the whole command.
- Where the selector this rule builds is not what the runner accepts, the narrowed command selects no test, runs zero tests, fails to start or prints output the adapter cannot read, and the gate reruns the whole command in the same job (rule G4).
- Neither case reports a failed test as passed. The case this brief cannot rule out is a selector that the runner accepts and that selects other tests than the named one; the completion's own checks and integration-verify's full run are what would catch it, and it is the reason the adapter stays marked unproven.

What would prove this adapter: a captured failing run of mix-test recorded under `loom/src/testrun/fixtures/mix-test/failed/` with these tests passing on it, or, read by a person with the operator's leave, the formatter tests of ExUnit in the elixir repository.

At run time the adapter is in `testrun::UNPROVEN_FAILED_PARSERS` (stage `verification-skeleton`, which runs beside yours and whose list you do not edit): a rerun by name that rests on your parser is marked in the gate report and counted. Your part of the mark is the first doc-comment line of `failed.rs`, exactly `Unproven: written from the documented format`, and the `documented` rows of `PROVENANCE.md`.
