Read doc/plans/briefs/verification-core/common.md first, whole (decision D2.5 and the rules of the plan bind this brief). Every decision is settled below; if one is not, or the tree contradicts a statement, stop and report it instead of choosing.

# adapters-native-mobile / ctest

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. Statements about the repository were read at commit 3d7d3271f; read `loom/src/testrun/adapters/ctest.rs` again at the stage base before editing, and `loom/src/testrun/mod.rs` for the trait method `failed_only_argv` (plan 1 added it: `fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>`, default `None`). If that method is missing, stop and report.

The fixture directory is `loom/src/testrun/fixtures/ctest/`. Plan-time captures are under `doc/plans/briefs/verification-core/fixtures/ctest/`.

## Files you own

- `loom/src/testrun/adapters/ctest.rs` (one `mod failed;` line after the imports and two method bodies; no other edit, no existing test touched)
- `loom/src/testrun/adapters/ctest/failed.rs` (new, production, at most 150 lines)
- `loom/src/testrun/adapters/ctest/failed_tests.rs` (new, tests, no length cap)
- `loom/src/testrun/fixtures/ctest/` (new files only; no existing fixture byte changes)

No other file is yours. `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/mod.rs`, `testrun/tests.rs`, `testrun/rerun*.rs` and the other adapters stay untouched. Dedupe names with the standard library (a `Vec` and `contains`); do not call `testrun::failed::distinct`.

## Pinned code

In `adapters/ctest.rs`, inside `impl TestRunnerAdapter for ...`, after the existing methods:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, self.parse(out).failed)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/ctest/failed.rs`:

```rust
pub(super) fn failed_tests(out: &RunOutput<'_>, failed_count: Option<u64>) -> Option<Vec<String>>;
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>;

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

`failed_count` is the adapter's own `parse(out).failed`. Imports available: `crate::testrun::recognize::{pattern, strip_ansi, command_args, has_flag}`, `crate::testrun::command::regex_literal`, `crate::testrun::RunOutput`; regexes are `LazyLock<Regex>` statics built with `pattern(...)` as the adapter does. `failed_only_argv` returns `None` first when `failed` is empty or a name holds a newline or a NUL. It returns plain argv words; the caller quotes them for the shell.

Layout rule check (read at 3d7d3271f): production files are those whose path components have no stem equal to `tests`, starting with `tests_` or `test_`, or ending in `_tests` (`loom/tests/maintainability/scanner.rs`, `is_test_path`). `adapters/ctest/failed.rs` is production (its directory stem `ctest` has no test word) and `failed_tests.rs` is a test file; the same split holds for `adapters/cargo_test/evidence.rs` and `evidence_tests.rs`.

## Evidence (rung 1: captured at plan time, ctest 4.2.3, linux/x86_64, 2026-12-20)

Copy `doc/plans/briefs/verification-core/fixtures/ctest/failed/` (every file, byte for byte, including `PROJECT.md`) to `loom/src/testrun/fixtures/ctest/failed/`, and copy `doc/plans/briefs/verification-core/fixtures/ctest/PROVENANCE.md` to `loom/src/testrun/fixtures/ctest/PROVENANCE.md` (the directory has none). Scenarios under `failed/` are invisible to `fixture_support::scenarios`, so the existing classification tests do not read them; load them with `load("ctest", "failed/forms-plain")`. Scenario names stay in that directory because `check_scenario` in `testrun/tests.rs` accepts only the five base names.

| Failure form | Evidence | Scenario |
| --- | --- | --- |
| assertion abort (`Subprocess aborted`) | captured | top-level `one-fail`, `suite`; `failed/forms-*` |
| non-zero exit (`Failed`) | captured | `failed/forms-*` |
| signal (`SEGFAULT`), timeout (`Timeout`), `Not Run` | captured | `failed/forms-*` |
| several failures in one run | captured | `failed/forms-*` (9) |
| without and with `--output-on-failure`, `-V`, `-j4` | captured | `forms-plain`, `forms-output-on-failure`, `forms-verbose`, `forms-parallel` |
| name with pattern characters (`x+y`, `a|b`, `q[2]`, `dot.fails`) | captured | `failed/forms-*` |
| skipped and disabled tests | captured, not failures | listed under `The following tests did not run:`, absent from the failed count |
| names with spaces | uncovered | this CMake splits them in `CTestTestfile.cmake`; no run shows one |
| `--repeat`, `-T` dashboard runs | uncovered | parser returns `None` when its count rule fails |
| `--stop-on-failure`, `--stop-time`, `--preset` | uncovered | the parser names the failed tests and their count agrees: the count rule cannot see the tests that never ran. The narrowing rule refuses these flags (step 2) |

The parser rests on captured output: it is not unproven. Nothing to mark in `failed.rs`.

PROVENANCE: the copied file already has one row per `failed/` scenario. Add nothing else.

## failed_tests rule

Source of the form: ctest prints a block at the end of a run, quoted from `failed/forms-plain.stdout`:

```text
The following tests FAILED:
	  2 - beta_fails (Subprocess aborted)
	  4 - exits_one (Failed)
	  7 - never_built (Not Run)
	 14 - x+y (Failed)
```

1. Text: `strip_ansi(stdout)`, a newline, `strip_ansi(stderr)`.
2. Find the LAST line matching `(?m)^The following tests FAILED:[ \t]*\r?$` (a line at the start of a line: with `-V` the same text appears as `13: The following tests FAILED:` inside a test's own output and does not match).
3. Read the lines after it while each matches `^[ \t]+\d+ - (.+) \(([^()]*)\)[ \t]*\r?$`; stop at the first line that does not. Capture 1 is the name: the test name as ctest prints it, no number, no reason.
4. Distinct names in first-seen order (a `Vec`). `None` when there is no header or no name.
5. Count rule: `None` unless `failed_count == Some(n)` where `n` is the number of distinct names. The adapter's own parse reads `N tests failed out of M`; `Not Run` tests count as failed there (captured: 9 failed, 9 names). A name listed twice (same name in two directories) gives `n` below the count and so `None`.
6. `None` for a passing run (no block), `no-match`, `build-error`, a killed run, and any output without the header.

Returned names, from `failed/forms-plain` (order of the block): `beta_fails`, `exits_one`, `crashes`, `runs_too_long`, `never_built`, `dot.fails`, `x+y`, `a|b`, `q[2]`. Top-level `one-fail` and `suite` give `["beta_fails"]`.

## failed_only_argv rule

Selection from the runner's own CLI documentation (https://cmake.org/cmake/help/latest/manual/ctest.1.html): `-R <regex>` runs tests whose names match the regular expression (a search, not a full match, so the rule anchors). Observed 2026-12-20 with ctest 4.2.3: a backslash escapes `+ | [ ] .` in the pattern; `-R '^x+y$'` selected `xxy` and not `x+y`; a second `-R` replaces the first (`-R beta -R exits` ran only `exits_one`). One alternation therefore selects several names.

1. `args = command_args(argv, &["ctest"])?`; `head = argv[..argv.len() - args.len()]` (prefix words stay).
2. `None` when `args` holds `--rerun-failed`, `-I`, `--tests-information`, `-N` or `--show-only` (use `has_flag`; also a word starting `-I` with a value attached). **Early stop:** `None` also for `--stop-on-failure` ("Stop running the tests when the first failure happens"), `--stop-time`, and `--preset`, whose `execution.stopOnFailure` does the same from `CMakePresets.json` (https://cmake.org/cmake/help/latest/manual/cmake-presets.7.html): the tests after the stop never ran, and a rerun by name would pass the criterion without them.
3. Drop each `-R` and `--tests-regex` with the word after it, each `--tests-regex=<v>` word, and each word that starts with `-R` and is longer than `-R` (the joined form `-Rname`). A failed test passed the old filter, so the new one selects a subset of it. Keep every other word, in order: `--test-dir`, `-j`, `--output-on-failure`, `-E`, `-L`, `-LE` and the rest.
4. Pattern: `^(` + each name through `regex_literal` joined by `|` + `)$`.
5. Result: `head + kept + ["-R", pattern]`.

Gap on record: ctest needs a configured build directory and does not build. The rule keeps `--test-dir` and the working directory as the argv has them; a criterion of the form `cmake --build build && ctest ...` is more than one invocation, so the caller never narrows it.

Worked examples (words, before shell quoting):

| argv | failed | result |
| --- | --- | --- |
| `ctest --test-dir build --output-on-failure` | `beta_fails`, `x+y` | `ctest --test-dir build --output-on-failure -R ^(beta_fails|x\+y)$` |
| `ctest -R unit -j4 --test-dir build` | `a|b` | `ctest -j4 --test-dir build -R ^(a\|b)$` |
| `env CI=1 /usr/bin/ctest -Runit` | `q[2]` | `env CI=1 /usr/bin/ctest -R ^(q\[2\])$` |
| `ctest --rerun-failed` | `t` | `None` |
| `ctest --test-dir build --stop-on-failure` | `t` | `None` |
| `ctest --test-dir build` | none | `None` |

## Tests (in `failed_tests.rs`, names pinned; helper functions of at most 50 lines)

- `a_failing_fixture_names_its_failed_tests`: `failed/forms-plain`, `forms-output-on-failure`, `forms-verbose`, `forms-parallel` give the nine names above; top-level `one-fail` and `suite` give `["beta_fails"]`. Build the `RunOutput` from `load`, and call `ADAPTER.failed_tests`.
- `a_passing_no_match_or_build_error_run_names_none`: `one-pass`, `no-match`, `build-error`, `killed/plain`, `killed/parallel` give `None`.
- `a_foreign_failure_line_names_none`: the `one-fail` fixtures of cargo-test, go-test, pytest, vitest, jest give `None`; and a made-up output that holds `The following tests FAILED:` inside a `13: `-prefixed line only gives `None`.
- `a_count_mismatch_names_none`: `forms-plain` with its last name line deleted, and with its `x+y` line replaced by a copy of the `a|b` line (8 distinct names, 9 failed), give `None`.
- `narrowing_keeps_the_other_arguments`: the table rows above, including the one with an `-R` that is replaced and the `None` rows.
- `a_name_with_pattern_characters_selects_only_itself`: for `x+y`, `a|b`, `q[2]`, `dot.fails`, `a.b`, `c(d)`, `e{1}`, `f^g`, `h$i` (names built in the test) the pattern word equals `^(` + `regex_literal(name)` + `)$`, and no unescaped metacharacter of the name survives (check each of `+ | [ ] . ( ) { } ^ $` is preceded by a backslash in the name part).
- `a_selection_it_cannot_merge_gives_none`: `--rerun-failed`, `-I 1,3`, `-N`.
- `a_command_that_may_stop_early_is_not_narrowed`: `ctest --test-dir build` with each of `--stop-on-failure`, `--stop-time 07:00:00`, `--preset ci`, `--preset=ci` added gives `None`; without, `Some`.

## Check before reporting

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/ctest.rs loom/src/testrun/adapters/ctest/failed.rs loom/src/testrun/adapters/ctest/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::ctest
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests::every_fixture_classifies_as_expected
wc -l loom/src/testrun/adapters/ctest.rs loom/src/testrun/adapters/ctest/failed.rs
```

The two `cargo test` lines need the crate to compile, which needs plan 1's trait method; if a file outside yours blocks the build, report it and stop.

## Existing recorded runs: one path replaced

The recorded runs at the top of `loom/src/testrun/fixtures/ctest/` (captured before this plan) hold the capture session's working directory: every path in them that ends in `runner-projects/ctest` starts with a temporary directory whose name carries a numeric user id and a session id. You own these 5 files for this one edit, beside the files listed under "Files you own":

- loom/src/testrun/fixtures/ctest/build-error.stderr
- loom/src/testrun/fixtures/ctest/no-match.stdout
- loom/src/testrun/fixtures/ctest/one-fail.stdout
- loom/src/testrun/fixtures/ctest/one-pass.stdout
- loom/src/testrun/fixtures/ctest/suite.stdout

Do it first, before the parser:

1. `rg -n -m1 -F 'runner-projects/ctest' loom/src/testrun/fixtures/ctest/build-error.stderr` shows one occurrence. The text to replace is the whole path prefix from its first `/` up to and including `runner-projects/ctest`; it is the same string in every file.
2. In each of the 5 files replace every occurrence of that exact prefix with `/home/user/project`, the placeholder the runs under `failed/` use (with a replace-all that changes these bytes alone, for example `perl -pi -e 's{\Q<the prefix>\E}{/home/user/project}g' <files>`; an editor that normalises line endings is not one: carriage returns and long lines stay). Change nothing else: no line added, removed or wrapped, no escape sequence touched, the final newline kept.
3. `rg -c -F '/runner-projects/' loom/src/testrun/fixtures/ctest` prints nothing (the pattern starts with a slash: `TESTS.md` names the capture project as `runner-projects/ctest` without one, and stays as it is), and `git diff --stat -- loom/src/testrun/fixtures/ctest` shows as many lines added as deleted.
4. Once the crate compiles, the adapter's `cargo test` lines of this brief pass on the changed text. A test that fails because it expected the old path: stop and report it with its name, and change no assertion.
5. Add one sentence to `PROVENANCE.md`, at the scenarios of the directory root: the path of the capture directory is replaced by `/home/user/project` in these 5 files and nothing else in them changed.

## Report

Files written with line counts; each command and its result; the names each fixture returned if a test failed; anything left undone; any sentence in a doc comment or README you found false. Record nothing outside your files.
