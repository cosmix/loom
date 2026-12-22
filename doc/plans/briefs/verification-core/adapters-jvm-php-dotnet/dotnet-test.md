Read doc/plans/briefs/verification-core/common.md first, whole (decisions D2.5 and the rules). Then this brief. Every decision is settled below: if one is not, or the tree contradicts a statement, stop and report; change nothing on your own.

# adapters-jvm-php-dotnet / dotnet-test

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. You write `loom/src/testrun/adapters/dotnet_test/failed.rs`, its tests and the fixture files for one adapter; no other worker shares your files.

Statements about the repository were read at commit 3d7d3271f. Symbols win over descriptions: run `loom map --outline loom/src/testrun/adapters/dotnet_test.rs` and read the adapter file again at your stage base before editing. This stage runs beside four others; none shares a file with you.

## From plan 1 (in the tree)

`TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>` (default `None`) in `loom/src/testrun/mod.rs`. Check `rg -n 'fn failed_only_argv' loom/src/testrun/mod.rs`. If absent, stop and report. Do not edit `loom/src/testrun/mod.rs`, `failed.rs`, `failed_tests.rs`, `tests.rs` or `rerun*.rs`; plan 1's helper functions in `rerun_argv.rs` are private to it: write your own helpers in your `failed.rs`.

## Files you own

- loom/src/testrun/adapters/dotnet_test.rs
- loom/src/testrun/adapters/dotnet_test/failed.rs
- loom/src/testrun/adapters/dotnet_test/failed_tests.rs
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-quiet.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-quiet.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-quiet.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-minimal.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-minimal.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-minimal.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-normal.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-normal.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-normal.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-tl-on.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-tl-on.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.multi-tl-on.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.exception.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.exception.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.exception.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.theory.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.theory.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.theory.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.nested.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.nested.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.nested.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.pattern-name.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.pattern-name.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.pattern-name.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.spaces-name.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.spaces-name.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.spaces-name.meta
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.narrowed.stdout
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.narrowed.stderr
- loom/src/testrun/fixtures/dotnet-test/failed/one-fail.narrowed.meta
- loom/src/testrun/fixtures/dotnet-test/PROVENANCE.md
- loom/src/testrun/fixtures/dotnet-test/TESTS.md

## Layout (pinned)

In `loom/src/testrun/adapters/dotnet_test.rs` add `mod failed;` after the imports, and these three methods inside `impl TestRunnerAdapter for DotnetTest`, after `parse`:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, &self.parse(out))
    }

    fn names_every_failure(&self, _argv: &[String], out: &RunOutput<'_>, names: &[String]) -> bool {
        crate::testrun::accounting::counted(self.parse(out).failed, names.len())
            && failed::ran_to_the_end(out)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `loom/src/testrun/adapters/dotnet_test/failed.rs`:

```rust
//! The failed tests of a `dotnet test` run (VSTest console logger with xUnit.net) and the narrowing of its command.
pub(super) fn failed_tests(out: &RunOutput<'_>, summary: &RunSummary) -> Option<Vec<String>>
pub(super) fn ran_to_the_end(out: &RunOutput<'_>) -> bool
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>
```

The adapter is not unproven: its parser rests on captured runs (rung 1).

End `failed.rs` with:

```rust
#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

Child modules see the private items of the adapter file: use `super::vstest_escape` and `super::COMMAND` instead of copying. Dedupe names with the standard library (`HashSet` plus first-seen order), not with `testrun::command::distinct` or `testrun/failed.rs`. Helpers that exist and are public: `crate::testrun::recognize::{command_args, has_flag, positionals, split_double_dash, strip_ansi, combined_output, pattern}` and `crate::testrun::command::{regex_literal, shell_word}`. `command_args(argv, words)` returns the words after the runner words as a suffix of `argv`; the head is `argv[..argv.len() - args.len()]`.

Count rule (D2.5), the last step of `failed_tests`: return `None` when `summary.build_failed`, when no name was found, or when `summary.failed != Some(names.len() as u64)` (the distinct names must number the failures this adapter's own `parse` counts in the same output).

Size: `failed.rs` under 400 lines, every function under 50 lines (test functions too); `failed_tests.rs` has no file cap.

## Evidence and fixtures

Rung 1: captured at plan time, offline, on .NET SDK 10.0.116 (VSTest 18.0.2, xunit 2.9.3, xunit.runner.visualstudio 3.1.4, Microsoft.NET.Test.Sdk 17.14.1), from a project of three test files. Copy, byte for byte, every file of `doc/plans/briefs/verification-core/fixtures/dotnet-test/failed/` (11 scenarios: `.stdout`, `.stderr`, `.meta`) into `loom/src/testrun/fixtures/dotnet-test/failed/` (a subdirectory: `fixture_support::scenarios` does not list it, so the existing classification test and `recorded_scenarios_parse_and_classify` do not see it and need no edit; the names are `one-fail.<variant>`, which `check_scenario` accepts if a later change lists them). Copy `doc/plans/briefs/verification-core/fixtures/dotnet-test/PROVENANCE.md` to `loom/src/testrun/fixtures/dotnet-test/PROVENANCE.md` (new file). Append to `loom/src/testrun/fixtures/dotnet-test/TESTS.md` a section "Failure forms (failed/)" holding the three project sources from `doc/plans/briefs/verification-core/fixtures/dotnet-test/project-FixtureDotnet.csproj.txt`, `project-UnitTest1.cs.txt` and `project-Forms.cs.txt` as fenced `xml` and `csharp` blocks, and the table scenario to command from PROVENANCE.md. Add no other file.

Capture recipe if you must re-capture (not needed): the runner needs no download when the packages above are in the local NuGet cache; restore with `--source <global-packages directory>`.

| Form (D2.5 d) | Scenario | Evidence |
| --- | --- | --- |
| assertion failure | one-fail.multi (BetaFails) | captured |
| exception outside an assertion | one-fail.exception | captured |
| several failures in one run | one-fail.multi (7 of 10) | captured |
| theory rows | one-fail.theory | captured: name `Ns.Class.Method(a: 3, b: 4)` |
| nested class | one-fail.nested | captured: `FixtureDotnet.Outer+Inner.NestedFails` |
| name with spaces, with filter operators | one-fail.spaces-name, one-fail.pattern-name | captured (xUnit `DisplayName`) |
| -v q | one-fail.multi-quiet | captured: names only on stderr (`[xUnit.net ..] name [FAIL]`), `Failed!` summary on stdout |
| -v m (default), --tl:off | one-fail.multi, one-fail.multi-minimal | captured |
| -v n | one-fail.multi-normal | captured: no `Failed!` line, so the count is unread and the result is `None` |
| terminal logger (--tl:on on a pipe) | one-fail.multi-tl-on | captured: no `Failed!` line: `None` |
| -v d, MSTest, NUnit, Microsoft.Testing.Platform | none | uncovered: `None` |

## Parser rule: failed_tests

Text = `strip_ansi(stdout)` + newline + `strip_ansi(stderr)`. Line rule (the xUnit.net runner prints one per failed test at every console verbosity, on stderr in the default run, on stdout under the terminal logger):

```text
(?m)^\[xUnit\.net \d+:\d+:\d+(?:\.\d+)?\]\s+(.+?) \[FAIL\]\s*$
```

Matches, from `failed/one-fail.multi.stderr`: `[xUnit.net 00:00:00.21]     FixtureDotnet.ErrorTests.Throws [FAIL]`, `...     FixtureDotnet.TheoryTests.Adds(a: 1, b: 2) [FAIL]`, `...     has some spaces [FAIL]`, `...     adds (1+1) | equals = 2 & more [FAIL]`. Name form: capture 1, the test's xUnit display name exactly as printed (`Namespace.Class.Method`, with `(arg: value)` for a theory row, `Outer+Inner` for a nested class, the `DisplayName` text when the test sets one). Distinct, first-seen order. Not matched: `Failed <name> [5 ms]` lines (stdout, absent at `-v q`), `Failed!  - Failed: 7 ...`.

`None` for: a passing run, `no-match`, `build-error` (existing root fixtures: no `[FAIL]` line); output of another runner; a run whose `parse` reads no failed count (`-v n`, `--tl:on`: the count rule returns `None`); a count mismatch.

Gap on record: the existing `parse` reads only the `Failed!  - Failed: N` line, so `-v n` and the terminal logger give `None`. Do not change `parse`.

## Narrowing rule: failed_only_argv

Selector: the VSTest filter property `DisplayName`, which xUnit.net supports and which equals the printed name (captured: `--filter 'DisplayName=FixtureDotnet.TheoryTests.Adds\(a: 3, b: 4\)'` ran that one row; `DisplayName=FixtureDotnet.Outer+Inner.NestedFails`, `DisplayName=has some spaces` and `DisplayName=adds \(1+1\) \| equals \= 2 \& more` each ran one test; two names joined by `|` ran both: `failed/one-fail.narrowed`; `(FullyQualifiedName~TheoryTests)&(DisplayName=..|DisplayName=..)` combined, captured at plan time). Source of the filter syntax: https://learn.microsoft.com/dotnet/core/testing/selective-unit-tests (operators `=`, `!=`, `~`, `&`, `|`, parentheses; escape with a backslash).

Steps:
1. `args = command_args(argv, super::COMMAND)?`; `head = &argv[..argv.len() - args.len()]`.
2. `None` when `failed` is empty, a name is empty or holds `\n`, `\r` or NUL, or `args` has `--list-tests` or `-t` (`has_flag`). **Early stop:** also `None` when a word of `args`, lower-cased, contains `stoponfail` or `stoponerror` (the run settings `xUnit.StopOnFail=true`, https://xunit.net/docs/config-runsettings, and `NUnit.StopOnError=true`, https://docs.nunit.org/articles/vs-test-adapter/Tips-And-Tricks.html, given after `--`; refused whatever the value), or when `args` has `--stop-on-fail` or `--maximum-failed-tests`: the tests after the stop never ran, and a rerun by name would pass the criterion without them. Known limit: the same settings in a `.runsettings` or `xunit.runner.json` file.
3. `selector = failed.map(|n| format!("DisplayName={}", super::vstest_escape(n))).join("|")` (`vstest_escape` escapes `\ ( ) & | = ! ~`; keep it as is).
4. Only words before the first bare `--` of `args` are options of `dotnet test`; later words are run-settings arguments and stay. Count the words equal to `--filter` or starting `--filter=` before `--`: more than one gives `None`; a trailing `--filter` with no value gives `None`.
5. No `--filter`: insert `--filter` and `selector` as two words just before the first `--`, else at the end.
6. One `--filter V`: replace `V` by `(V)&(selector)`; one `--filter=V`: replace the word by `--filter=(V)&(selector)`. Every other word stays in place.

Worked examples (argv words; the caller quotes them):

| Input argv | failed | Output argv |
| --- | --- | --- |
| `dotnet test -v q` | `FixtureDotnet.ErrorTests.Throws`, `FixtureDotnet.TheoryTests.Adds(a: 3, b: 4)` | `dotnet test -v q --filter DisplayName=FixtureDotnet.ErrorTests.Throws|DisplayName=FixtureDotnet.TheoryTests.Adds\(a: 3, b: 4\)` |
| `DOTNET_NOLOGO=1 dotnet test X.csproj -- RunConfiguration.MaxCpuCount=1` | `A.B.C` | `DOTNET_NOLOGO=1 dotnet test X.csproj --filter DisplayName=A.B.C -- RunConfiguration.MaxCpuCount=1` |
| `dotnet test --filter Category=Unit` | `A.B.C` | `dotnet test --filter (Category=Unit)&(DisplayName=A.B.C)` |
| `dotnet test --filter=Category=Unit` | `A.B.C` | `dotnet test --filter=(Category=Unit)&(DisplayName=A.B.C)` |
| `dotnet test --list-tests` | any | `None` |
| `dotnet test --filter a --filter b` | any | `None` |
| `dotnet build` | any | `None` |
| `dotnet test -- xUnit.StopOnFail=true` | any | `None` |

A name holding the filter operators: `Ns.C.M(x: 1) | a=b & c!d~e\f` gives `DisplayName=Ns.C.M\(x: 1\) \| a\=b \& c\!d\~e\\f` (backslash doubled, as `vstest_escape` writes it).

Name form note: a name that came from a non-xUnit run never reaches here (the parser only names `[xUnit.net` lines), so the rule needs no framework check.

## Tests (`failed_tests.rs`, names pinned; helpers private to the file)

Load fixtures with `crate::testrun::fixture_support::load(adapter_name, "failed/<scenario>")` (returns `(stdout, stderr, exit)`).

- `each_failing_fixture_names_its_failed_tests`: `one-fail.multi`, `one-fail.multi-quiet`, `one-fail.multi-minimal` name the same seven names (compare as sets: BetaFails, ErrorTests.Throws, Outer+Inner.NestedFails, Adds(a: 1, b: 2), Adds(a: 3, b: 4), `has some spaces`, `adds (1+1) | equals = 2 & more`); `one-fail.exception` one name; `one-fail.theory` two rows; `one-fail.nested`; `one-fail.pattern-name`; `one-fail.spaces-name` one name each; `one-fail.narrowed` two names.
- `normal_verbosity_and_the_terminal_logger_name_none`: `one-fail.multi-normal` and `one-fail.multi-tl-on` give `None`.
- `a_passing_no_match_or_build_error_run_names_none`: the root fixtures `one-pass`, `no-match`, `build-error` of `dotnet-test` give `None`.
- `the_root_failing_fixtures_name_beta_fails`: the root fixtures `one-fail`, `suite` and their `.nocolor` variants name exactly `FixtureDotnet.FixtureTests.BetaFails` (their stderr holds the `[xUnit.net ...] ... [FAIL]` line, their stdout `Failed:     1`).
- `a_foreign_failure_line_names_none`: `cargo-test` `one-fail` and `pytest` `one-fail` fixtures give `None`.
- `a_count_mismatch_names_none`: `one-fail.multi` with one `[xUnit.net ...] ... [FAIL]` stderr line removed gives `None`; with the `Failed!  - Failed:     7` count edited to `8` gives `None`.
- `a_crashed_test_host_does_not_name_every_failure`: through `ADAPTER.names_every_failure` (plan 1's trait method; `accounting::counted` is its helper), `one-fail.multi` with its seven names is true; the same output with the line `The active test run was aborted. Reason: Test host process crashed` added to stderr is false; with a line `Test Run Aborted.` added to stdout false; a wrong number of names false. `ran_to_the_end` on `strip_ansi(combined_output(out))` is true unless a line holds `test run was aborted` or `Test Run Aborted` (compare without case). A crashed test host still prints the failures it saw and their count, so the count rule agrees while the tests after the crash never ran (D2.5 j); the two texts are the VSTest console's own, written from the author's knowledge and not captured: say so in `PROVENANCE.md`.
- `narrowing_keeps_the_other_arguments`: every row of the table above, asserted as argv vectors.
- `a_name_with_pattern_characters_selects_only_itself`: the escaping example above; plus a round trip: the names of `one-fail.pattern-name` narrow `dotnet test` to `--filter DisplayName=adds \(1+1\) \| equals \= 2 \& more`, the exact filter of `one-fail.pattern-name.meta`'s command.
- `a_command_that_may_stop_early_is_not_narrowed`: `dotnet test` with each of `-- xUnit.StopOnFail=true`, `-- NUnit.StopOnError=true`, `--maximum-failed-tests 1` added gives `None`; without, `Some`.

## Do not break existing tests

Existing tests in `dotnet_test.rs` list `fixture_support::scenarios("dotnet-test")`, which does not descend into `failed/`; leave them alone. `dotnet_test.rs` is classed as test code by `loom/tests/layering_contracts.rs` and by the test-integrity language profile (its stem ends in `_test`); the directory `adapters/dotnet_test/` and `failed.rs` are production, `failed_tests.rs` is test code under every rule (checked at 3d7d3271f). Do not remove any assertion of the existing tests.

## Commands

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/dotnet_test.rs loom/src/testrun/adapters/dotnet_test/failed.rs loom/src/testrun/adapters/dotnet_test/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::dotnet_test
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests
wc -l loom/src/testrun/adapters/dotnet_test.rs loom/src/testrun/adapters/dotnet_test/failed.rs
```

Run no other test and no lint over the whole crate: the stage's gate does.

## Existing recorded runs: one path replaced

The recorded runs at the top of `loom/src/testrun/fixtures/dotnet-test/` (captured before this plan) hold the capture session's working directory: every path in them that ends in `runner-projects/dotnet-test` starts with a temporary directory whose name carries a numeric user id and a session id. You own these 9 files for this one edit, beside the files listed under "Files you own":

- loom/src/testrun/fixtures/dotnet-test/build-error.stdout
- loom/src/testrun/fixtures/dotnet-test/no-match.stdout
- loom/src/testrun/fixtures/dotnet-test/no-match.nocolor.stdout
- loom/src/testrun/fixtures/dotnet-test/one-fail.stdout
- loom/src/testrun/fixtures/dotnet-test/one-fail.nocolor.stdout
- loom/src/testrun/fixtures/dotnet-test/one-pass.stdout
- loom/src/testrun/fixtures/dotnet-test/one-pass.nocolor.stdout
- loom/src/testrun/fixtures/dotnet-test/suite.stdout
- loom/src/testrun/fixtures/dotnet-test/suite.nocolor.stdout

Do it first, before the parser:

1. `rg -n -m1 -F 'runner-projects/dotnet-test' loom/src/testrun/fixtures/dotnet-test/build-error.stdout` shows one occurrence. The text to replace is the whole path prefix from its first `/` up to and including `runner-projects/dotnet-test`; it is the same string in every file.
2. In each of the 9 files replace every occurrence of that exact prefix with `/home/user/project`, the placeholder the runs under `failed/` use (with a replace-all that changes these bytes alone, for example `perl -pi -e 's{\Q<the prefix>\E}{/home/user/project}g' <files>`; an editor that normalises line endings is not one: carriage returns and long lines stay). Change nothing else: no line added, removed or wrapped, no escape sequence touched, the final newline kept.
3. `rg -c -F '/runner-projects/' loom/src/testrun/fixtures/dotnet-test` prints nothing (the pattern starts with a slash: `TESTS.md` names the capture project as `runner-projects/dotnet-test` without one, and stays as it is), and `git diff --stat -- loom/src/testrun/fixtures/dotnet-test` shows as many lines added as deleted.
4. Once the crate compiles, the adapter's `cargo test` lines of this brief pass on the changed text. A test that fails because it expected the old path: stop and report it with its name, and change no assertion.
5. Add one sentence to `PROVENANCE.md`, at the scenarios of the directory root: the path of the capture directory is replaced by `/home/user/project` in these 9 files and nothing else in them changed.

## Report

Files written with line counts; the commands and their results; every deviation and every fixture line that did not match a rule as written; anything left undone. Sentences you found false in README, skills or doc comments of files you do not own (file and sentinel).
