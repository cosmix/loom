Read doc/plans/briefs/verification-core/common.md first, whole (decision D2.5 and the rules of the plan bind this brief). Every decision is settled below; if one is not, or the tree contradicts a statement, stop and report it instead of choosing.

# adapters-native-mobile / flutter-test

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. Statements about the repository were read at commit 3d7d3271f; read `loom/src/testrun/adapters/flutter_test.rs` again at the stage base before editing, and `loom/src/testrun/mod.rs` for the trait method `failed_only_argv` (plan 1 added it: `fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>`, default `None`). If that method is missing, stop and report.

The fixture directory is `loom/src/testrun/fixtures/flutter-test/`. Plan-time captures are under `doc/plans/briefs/verification-core/fixtures/flutter-test/`.

## Files you own

- `loom/src/testrun/adapters/flutter_test.rs` (one `mod failed;` line after the imports and two method bodies; no other edit, no existing test touched)
- `loom/src/testrun/adapters/flutter_test/failed.rs` (new, production, at most 150 lines)
- `loom/src/testrun/adapters/flutter_test/failed_tests.rs` (new, tests, no length cap)
- `loom/src/testrun/fixtures/flutter-test/` (new files only; no existing fixture byte changes)

No other file is yours. `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/mod.rs`, `testrun/tests.rs`, `testrun/rerun*.rs` and the other adapters stay untouched. Dedupe names with the standard library (a `Vec` and `contains`); do not call `testrun::failed::distinct`.

## Pinned code

In `adapters/flutter_test.rs`, inside `impl TestRunnerAdapter for ...`, after the existing methods:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, self.parse(out).failed)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/flutter_test/failed.rs`:

```rust
pub(super) fn failed_tests(out: &RunOutput<'_>, failed_count: Option<u64>) -> Option<Vec<String>>;
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>;

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

`failed_count` is the adapter's own `parse(out).failed`. Imports available: `crate::testrun::recognize::{pattern, strip_ansi, command_args, has_flag}`, `crate::testrun::command::regex_literal`, `crate::testrun::RunOutput`; regexes are `LazyLock<Regex>` statics built with `pattern(...)` as the adapter does. `failed_only_argv` returns `None` first when `failed` is empty or a name holds a newline or a NUL. It returns plain argv words; the caller quotes them for the shell.

Layout rule check (read at 3d7d3271f): production files are those whose path components have no stem equal to `tests`, starting with `tests_` or `test_`, or ending in `_tests` (`loom/tests/maintainability/scanner.rs`, `is_test_path`). `adapters/flutter_test/failed.rs` is production (the directory stem `flutter_test` ends in `_test`, which that rule does not count) and `failed_tests.rs` is a test file; the same split holds for `adapters/cargo_test/evidence.rs` and `evidence_tests.rs`.

## Evidence (rung 1: captured at plan time, flutter 3.24.1, Dart 3.5.1, linux/x86_64, 2026-12-20)

Copy `doc/plans/briefs/verification-core/fixtures/flutter-test/failed/` (every file, byte for byte, including `PROJECT.md`) to `loom/src/testrun/fixtures/flutter-test/failed/`, and `doc/plans/briefs/verification-core/fixtures/flutter-test/PROVENANCE.md` to `loom/src/testrun/fixtures/flutter-test/PROVENANCE.md` (the directory has none). Scenarios under `failed/` are invisible to `fixture_support::scenarios` and to `check_scenario`; load them with `load("flutter-test", "failed/forms-compact")`.

| Failure form | Evidence | Scenario |
| --- | --- | --- |
| assertion failure | captured | top-level `one-fail`, `suite`; `failed/forms-*` |
| error outside an assertion (thrown `StateError`), async error, timeout | captured | `failed/forms-compact` |
| several failures in one run | captured | `failed/forms-*` (5), `failed/pattern-compact` (6) |
| grouped test (`group` in `group`) | captured | `outer inner deep fails` |
| name with spaces, brackets, parens, `+ * ?`, a quote, `| { } $ ^ \\`, unicode | captured | `forms-compact`, `pattern-compact` |
| reporter compact (default), expanded, failures-only, github, json | captured | `forms-compact`, `forms-expanded`, `forms-failures-only`, `forms-github`, `forms-json` |
| several test files, compact and expanded | captured | `two-files-compact`, `two-files-expanded` |
| widget test (`testWidgets`) failure | captured | `widget-compact` |
| failing `setUpAll` | captured | `setup-fails` (`None`) |
| test file that fails to load, next to a failing test | captured | `load-and-test-fail` (`None`) |
| `--retry`, `integration_test`, Windows quoting of the rerun line | uncovered | `None` or fewer names, so the count rule gives `None` |

The parser rests on captured output: it is not unproven.

Upstream documentation of the form (package `test` 1.26.3, read from the published package): `lib/src/runner/reporter/compact.dart` writes `To run this test again: <executable> test <suite path> -p <platform> --plain-name <quoted name>` after each failed test (single quotes with `'\''` for a quote on POSIX, double quotes with `"""` on Windows); the package's own `test/runner/compact_reporter_test.dart` and `expanded_reporter_test.dart` expect `+0 -1: failure [E]` lines; `test/runner/runner_test.dart` and `name_test.dart` state that `--name` takes a regular expression and that a name or plain-name given several times must all match.

## failed_tests rule

Text: `strip_ansi(stdout)`, a newline, `strip_ansi(stderr)`.

1. Names from rerun lines: every match of `(?m)^To run this test again: .+? -p \S+ --plain-name '((?:[^']|'\\'')*)'[ \t]*\r?$`; in each capture replace `'\''` by `'`. Quoted from `failed/forms-compact.stdout` (after ANSI removal):

```text
To run this test again: /home/user/flutter/bin/cache/dart-sdk/bin/dart test test/forms_test.dart -p vm --plain-name 'name with spaces (parens) [brackets] + * ? and a '\'' quote'
```

2. Only when step 1 found no line: names from progress lines `(?m)^(?:\d{2}:\d{2}(?::\d{2})? )?\+\d+(?: ~\d+)?(?: -\d+)?: (.+) \[E\][ \t]*\r?$` (capture 1). The expanded and failures-only reporters print these; with several test files they prefix the name with the suite path and `: `.
3. Distinct names in first-seen order (a `Vec`). `None` when there are none.
4. `None` when any name starts with `loading ` (a file that failed to load), ends with ` (setUpAll)` or ` (tearDownAll)` (a failure in a group's setup, which no name filter can select), or, for names read by step 2, contains `.dart: ` (a suite prefix: the narrowed run would match nothing).
5. Count rule: `None` unless `failed_count == Some(n)`, `n` the number of distinct names. The adapter's own parse reads the last `-N` of the progress counters; the failures-only, github and json reporters print no such counter, so they give `None` (the adapter's `FAILED` pattern also misses a counter written `+1 ~1 -1:`, with a skipped test before the failure; that run gives `None`).

Flutter-only facts, from its captures: with several test files the compact reporter's rerun lines hold the suite's absolute path but the plain name only (`failed/two-files-compact`: `beta_fails`, `label widget shows a missing label`); its expanded reporter prefixes names with the absolute path (`None` by rule 4). A `testWidgets` failure also prints a long `EXCEPTION CAUGHT BY FLUTTER TEST FRAMEWORK` block; the rule ignores it. Flutter's rerun line names `dart test` and a platform `vm`; the rule reads only the `--plain-name` value. Additional returned names: `failed/widget-compact`: `label widget shows a missing label`; `failed/two-files-compact`: `beta_fails`, `label widget shows a missing label`.

Returned name: the full test name as the runner prints it, group names and test name joined by single spaces (`outer inner deep fails`). Results from the captures: `failed/forms-compact` and `forms-expanded`: `outer inner deep fails`, `name with spaces (parens) [brackets] + * ? and a ' quote`, `throws outside an assertion`, `async error`, `times out`. `failed/pattern-compact`: `pipe a|b fails`, `curly {x} {1,2} fails`, `dollar $HOME and ^caret fails`, `backslash \d and "quotes" fails`, `unicode naïve ✓ fails`, `beta_fails`. Top-level `one-fail`, `one-fail.nocolor`, `suite`, `suite.nocolor`: `["beta_fails"]`. `None`: `failed/forms-failures-only`, `forms-github`, `forms-json`, `setup-fails`, `load-and-test-fail`, `two-files-expanded`, and every top-level `one-pass`, `no-match`, `build-error` scenario.

## failed_only_argv rule

Selection from the runner's own CLI: `--name` / `-n` takes a regular expression matched against the full test name and `--plain-name` / `-N` takes a substring; given several times, a test must match all of them (https://pub.dev/packages/test, "Selecting Tests"; `flutter test --help` prints the same). A substring (`--plain-name beta_fails`) also selects `beta_fails_extra` (observed 2026-12-20), so the rule uses one anchored `--name`. Observed with flutter 3.24.1, Dart 3.5.1: `--name '^(pipe a\|b fails|curly \{x\} \{1,2\} fails|dollar \$HOME and \^caret fails|backslash \\d and "quotes" fails|unicode naïve ✓ fails|beta_fails)$'` ran exactly those six tests and no sibling.

1. `args = command_args(argv, COMMAND)?`; `head = argv[..argv.len() - args.len()]`.
2. `None` when `args` holds `--`. **Early stop:** `--fail-fast` ("Stop running tests after the first failure"), the runner's only such flag, is refused by plan 1's `stops_early` before this rule is called; add nothing for it. The stage's contract `native-early-stop-commands-are-never-narrowed` proves it for `flutter test`.
3. Pattern: `^(` + each name through `regex_literal` joined by `|` + `)$`.
4. Result: `argv` unchanged, then `--name`, then the pattern. An existing `--name`, `-n`, `--plain-name`, `-N`, `-t` or file operand stays: the runner ANDs repeated name filters, and the failed tests passed the criterion's own filters.

Cross-file note: a name that two files share selects both; the extra test runs and keeps its own result.

Worked examples (words, before shell quoting):

| argv | failed | result |
| --- | --- | --- |
| `flutter test test/forms_test.dart` | `outer inner deep fails`, `times out` | `... test/forms_test.dart --name ^(outer inner deep fails|times out)$` |
| `flutter test --no-pub --name slow -j1` | `beta_fails` | the same words, then `--name ^(beta_fails)$` |
| `env CI=1 flutter test test/a_test.dart` | `a|b` | the same words, then `--name ^(a\|b)$` |
| `flutter test -- x` | `t` | `None` |

## Tests (in `failed_tests.rs`, names pinned)

- `a_failing_fixture_names_its_failed_tests`: the names above for each named scenario, loaded with `load`; build the output as `RunOutput { stdout, stderr, exit_code }`.
- `a_passing_no_match_or_build_error_run_names_none`: top-level `one-pass`, `one-pass.nocolor`, `no-match`, `no-match.nocolor`, `build-error`.
- `a_run_with_no_count_or_an_unselectable_failure_names_none`: `failed/forms-failures-only`, `forms-github`, `forms-json`, `setup-fails`, `load-and-test-fail`, `two-files-expanded`.
- `a_foreign_failure_line_names_none`: the `one-fail` fixtures of cargo-test, go-test, pytest, vitest, jest and ctest give `None`.
- `a_count_mismatch_names_none`: `failed/forms-compact` with its last `To run this test again` line deleted gives `None`; so does the same text with one rerun line duplicated under another name.
- `narrowing_keeps_the_other_arguments`: the table rows above.
- `a_name_with_pattern_characters_selects_only_itself`: for the six names of `pattern-compact` plus `a.b`, `c(d)`, `e?f` the pattern word is `^(` + `regex_literal(name)` joined by `|` + `)$`, and a `regex::Regex` built from that pattern (Rust's dialect agrees with Dart's on these escapes) matches each name whole and matches none of `beta_fails_extra`, `pipe a`, `beta`.
- `a_selection_it_cannot_merge_gives_none`: `--`, an empty list, a name with a newline.

## Check before reporting

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/flutter_test.rs loom/src/testrun/adapters/flutter_test/failed.rs loom/src/testrun/adapters/flutter_test/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::flutter_test
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests::every_fixture_classifies_as_expected
wc -l loom/src/testrun/adapters/flutter_test.rs loom/src/testrun/adapters/flutter_test/failed.rs
```

The two `cargo test` lines need the crate to compile, which needs plan 1's trait method; if a file outside yours blocks the build, report it and stop.

## Existing recorded runs: one path replaced

The recorded runs at the top of `loom/src/testrun/fixtures/flutter-test/` (captured before this plan) hold the capture session's working directory: every path in them that ends in `runner-projects/flutter-test` starts with a temporary directory whose name carries a numeric user id and a session id. You own these 9 files for this one edit, beside the files listed under "Files you own":

- loom/src/testrun/fixtures/flutter-test/build-error.stdout
- loom/src/testrun/fixtures/flutter-test/no-match.stdout
- loom/src/testrun/fixtures/flutter-test/no-match.nocolor.stdout
- loom/src/testrun/fixtures/flutter-test/one-fail.stdout
- loom/src/testrun/fixtures/flutter-test/one-fail.nocolor.stdout
- loom/src/testrun/fixtures/flutter-test/one-pass.stdout
- loom/src/testrun/fixtures/flutter-test/one-pass.nocolor.stdout
- loom/src/testrun/fixtures/flutter-test/suite.stdout
- loom/src/testrun/fixtures/flutter-test/suite.nocolor.stdout

Do it first, before the parser:

1. `rg -n -m1 -F 'runner-projects/flutter-test' loom/src/testrun/fixtures/flutter-test/build-error.stdout` shows one occurrence. The text to replace is the whole path prefix from its first `/` up to and including `runner-projects/flutter-test`; it is the same string in every file.
2. In each of the 9 files replace every occurrence of that exact prefix with `/home/user/project`, the placeholder the runs under `failed/` use (with a replace-all that changes these bytes alone, for example `perl -pi -e 's{\Q<the prefix>\E}{/home/user/project}g' <files>`; an editor that normalises line endings is not one: carriage returns and long lines stay). Change nothing else: no line added, removed or wrapped, no escape sequence touched, the final newline kept.
3. `rg -c -F '/runner-projects/' loom/src/testrun/fixtures/flutter-test` prints nothing (the pattern starts with a slash: `TESTS.md` names the capture project as `runner-projects/flutter-test` without one, and stays as it is), and `git diff --stat -- loom/src/testrun/fixtures/flutter-test` shows as many lines added as deleted (the orchestrator runs it), and `cat loom/src/testrun/fixtures/flutter-test/*.stdout | tr -cd '\r' | wc -c` prints 47 before and after the edit: the compact reporter's carriage returns are part of the recording, and the stage's acceptance counts them.
4. Once the crate compiles, the adapter's `cargo test` lines of this brief pass on the changed text. A test that fails because it expected the old path: stop and report it with its name, and change no assertion.
5. Add one sentence to `PROVENANCE.md`, at the scenarios of the directory root: the path of the capture directory is replaced by `/home/user/project` in these 9 files and nothing else in them changed.

## Report

Files written with line counts; each command and its result; the names each fixture returned if a test failed; anything left undone; any sentence in a doc comment or README you found false. Record nothing outside your files.

## Adapter file details

`COMMAND` is a private constant of `flutter_test.rs`, reachable from the child module as `super::COMMAND`. `flutter_test.rs` is 242 lines and gains about 9; its name ends in `_test`, so test integrity and the layering contract read it as a test file (`languages.rs` glob `**/*_test.rs`): add no `#[test]` and edit no assertion in it. Flutter selects by `--name <regexp>` and `--plain-name <substring>`; repeated `--name` words AND (observed 2026-12-20: `--name '^beta_fails$' --name '^pipe'` ran no test and printed `No tests match regular expression`). Flutter's help text (`flutter test --help`) lists `--reporter` values compact, expanded, failures-only, github and json.
