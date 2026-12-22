Read doc/plans/briefs/verification-core/common.md first, whole (decision D2.5 and the rules of the plan bind this brief). Every decision is settled below; if one is not, or the tree contradicts a statement, stop and report it instead of choosing.

# adapters-native-mobile / swift-test

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. Statements about the repository were read at commit 3d7d3271f; read `loom/src/testrun/adapters/swift_test.rs` again at the stage base before editing, and `loom/src/testrun/mod.rs` for the trait method `failed_only_argv` (plan 1 added it: `fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>>`, default `None`). If that method is missing, stop and report.

The fixture directory is `loom/src/testrun/fixtures/swift-test/`; it already holds `PROVENANCE.md`, `TESTS.md`, the five documented-format scenarios and `killed/plain` (captured). Plan-time files are under `doc/plans/briefs/verification-core/fixtures/swift-test/`.

## Files you own

- `loom/src/testrun/adapters/swift_test.rs` (one `mod failed;` line after the imports and two method bodies; no other edit, no existing test touched)
- `loom/src/testrun/adapters/swift_test/failed.rs` (new, production, at most 150 lines)
- `loom/src/testrun/adapters/swift_test/failed_tests.rs` (new, tests, no length cap)
- `loom/src/testrun/fixtures/swift-test/` (new files only; no existing fixture byte changes)

No other file is yours. `testrun/failed.rs`, `testrun/failed_tests.rs`, `testrun/mod.rs`, `testrun/tests.rs`, `testrun/rerun*.rs` and the other adapters stay untouched. Dedupe names with the standard library (a `Vec` and `contains`); do not call `testrun::failed::distinct`.

## Pinned code

In `adapters/swift_test.rs`, inside `impl TestRunnerAdapter for ...`, after the existing methods:

```rust
    fn failed_tests(&self, out: &RunOutput<'_>) -> Option<Vec<String>> {
        failed::failed_tests(out, self.parse(out).failed)
    }

    fn failed_only_argv(&self, argv: &[String], failed: &[String]) -> Option<Vec<String>> {
        failed::failed_only_argv(argv, failed)
    }
```

In `adapters/swift_test/failed.rs`:

```rust
pub(super) fn failed_tests(out: &RunOutput<'_>, failed_count: Option<u64>) -> Option<Vec<String>>;
pub(super) fn failed_only_argv(argv: &[String], failed: &[String]) -> Option<Vec<String>>;

#[cfg(test)]
#[path = "failed_tests.rs"]
mod tests;
```

`failed_count` is the adapter's own `parse(out).failed`. Imports available: `crate::testrun::recognize::{pattern, strip_ansi, command_args, has_flag}`, `crate::testrun::command::regex_literal`, `crate::testrun::RunOutput`; regexes are `LazyLock<Regex>` statics built with `pattern(...)` as the adapter does. `failed_only_argv` returns `None` first when `failed` is empty or a name holds a newline or a NUL. It returns plain argv words; the caller quotes them for the shell.

Layout rule check (read at 3d7d3271f): production files are those whose path components have no stem equal to `tests`, starting with `tests_` or `test_`, or ending in `_tests` (`loom/tests/maintainability/scanner.rs`, `is_test_path`). `adapters/swift_test/failed.rs` is production (the directory stem `swift_test` ends in `_test`, which that rule does not count) and `failed_tests.rs` is a test file; the same split holds for `adapters/cargo_test/evidence.rs` and `evidence_tests.rs`.

## Evidence: unproven (D2.5 c)

No Swift toolchain is installed on the plan host, so no capture exists (rung 1 unavailable; rung 2: a worker on a macOS or Linux host that has `swift` on PATH and needs no download may capture the scenarios of `doc/plans/briefs/verification-core/fixtures/swift-test/failed/` again with `swift test` in a scratch package outside the worktree, replace the file and its PROVENANCE row by `captured`, and drop the unproven mark; a worker without `swift` does not). Rung 3 was tried: WebFetch returns summaries of the swift-corelibs-xctest functional tests (`Tests/Functional/ErrorHandling/main.swift`, `SingleFailingTestCase`, `FailingTestSuite`, `SelectedTest` at the `main` branch, commit 4361bfb6e of 2026-10-26), never their text, so nothing was copied. What the summaries and one quoted CHECK pair state is the documented source of the form: `<EXPR>:0: error: ErrorHandling.test_canAndDoesThrowErrorFromTestMethod : threw error "anError(...)"` followed by `Test Case 'ErrorHandling.test_canAndDoesThrowErrorFromTestMethod' failed (N.NNN seconds)`; those CHECK lines are regular expressions, so they are patterns, not literal output. Rung 4: the four scenarios under `doc/plans/briefs/verification-core/fixtures/swift-test/failed/` are written from that format and from the existing `one-fail` fixture:

| Failure form | Evidence | Scenario |
| --- | --- | --- |
| assertion failure | documented | top-level `one-fail`, `suite` (existing, documented-format); `failed/two-failures` |
| thrown error from a test method | documented (corelibs-xctest `ErrorHandling` CHECK lines) | `failed/two-failures` (`testThrows`) |
| several failed tests, two classes | documented | `failed/two-failures` |
| one test with two failed assertions | documented | `failed/multi-assertion` (`None`: XCTest counts assertion failures) |
| Swift Testing failure | documented, format not fetched | `failed/xctest-and-swift-testing`, `failed/swift-testing-only` (`None`) |
| crash, signal | uncovered | the run prints no `failed` line and no total; parse reads no count, so `None` |
| `--parallel` | uncovered | XCTest output is reordered by process; the rule reads each `failed` line independently and the count rule guards it |
| macOS name form `-[Module.Class method]` | uncovered | the name pattern does not match it; `None` |

Gap on record: the adapter reads XCTest output only. A Swift Testing failure prints `✘ Test ... recorded an issue` and `✘ Test run with N tests ... failed` lines (format taken from the Swift Testing console output as the repository documents it; not fetched at plan time). `swift test` runs both libraries in one command, and the adapter's `parse` counts XCTest only, so an XCTest-only count would hide a Swift Testing failure. The rule therefore returns `None` for any output with a Swift Testing failure line.

Copy the four scenarios from `doc/plans/briefs/verification-core/fixtures/swift-test/failed/` to `loom/src/testrun/fixtures/swift-test/failed/` (new directory). Append these rows to the existing `PROVENANCE.md` (extend, never replace; keep its first lines):

```text
| failed/two-failures | documented | XCTest console format as in one-fail, thrown-error line per swift-corelibs-xctest Tests/Functional/ErrorHandling (main, 4361bfb6e) |
| failed/multi-assertion | documented | same; XCTest counts one failure per failed assertion |
| failed/xctest-and-swift-testing | documented | XCTest section as above, Swift Testing section from the Swift Testing console format (not fetched) |
| failed/swift-testing-only | documented | same Swift Testing section, XCTest section with 0 tests |
```

Then add a section `## Unproven` saying: the failed-test parser rests on documented output; uncovered forms: crash or signal, `--parallel`, macOS name form, Swift Testing (the adapter reads XCTest only).

First doc-comment line of `failed.rs` (exactly): `//! Unproven: written from the documented format of XCTest output.`

## failed_tests rule

Text: `strip_ansi(stdout)`, a newline, `strip_ansi(stderr)`.

1. `None` when the text matches `✘ Test ` or `Test run with \d+ tests?(?: in \d+ suites?)? failed` (a Swift Testing failure).
2. Names: capture 1 of every `(?m)^Test Case '([^'\s]+)' failed \(` (quoted line: `Test Case 'ModuleTests.FooTests.testFails' failed (0.001 seconds).`). A name is `Module.Class.method` in a package test bundle and `Class.method` in a bare executable.
3. Distinct names in first-seen order (a `Vec`). `None` when there are none.
4. Count rule: `None` unless `failed_count == Some(n)`, `n` the number of distinct names. The adapter's parse reads the last `Executed N tests, with M failures` line, and XCTest counts failed assertions: a test with two failed assertions gives `2` against one name, so `None`.

Results (checked against the four scenarios and the existing ones): top-level `one-fail` and `suite`: `["ModuleTests.FooTests.testFails"]`; `failed/two-failures`: `ModuleTests.BarTests.testWrong`, `ModuleTests.FooTests.testFails`, `ModuleTests.FooTests.testThrows`; `None`: `failed/multi-assertion`, `xctest-and-swift-testing`, `swift-testing-only`, `one-pass`, `no-match`, `build-error`, `killed/plain`.

## failed_only_argv rule

Selection from the runner's own CLI: `swift test --filter <regex>` runs test cases matching a regular expression; the SwiftPM help text reads "Run test cases that match a regular expression" and documents the form `<test-target>.<test-case>` or `<test-target>.<test-case>/<test>` (source: `Sources/Commands/SwiftTestCommand.swift` in swift-package-manager, `main`, as summarised by WebFetch; `--filter` is repeatable and the patterns are OR'd; `--skip` is repeatable). The summary says the match runs against `<test-case>/<test>` without the target; the adapter's own `single_test_command` and the help text use the target-qualified form. This difference is unverified and is the reason the adapter is unproven. The rule uses the form the adapter already uses.

1. `args = command_args(argv, &["swift", "test"])?`; `head = argv[..argv.len() - args.len()]`.
   **Early stop:** `swift test` has no flag in its documentation that ends a run at a failure; a crash prints no total and gives no names (above). Nothing to refuse.
2. Each name: split at its LAST `.` into `<Module.Class>` and `<method>`; `None` when there is no `.`, the method or class part is empty, or the name holds `/`. Selector: `regex_literal(class) + "/" + regex_literal(method)`; when the class part holds no `.` (the name has no module), put `([^/]*\.)?` in front: XCTest on Linux is believed to print `Class.method` without the module (author's knowledge, no capture), while `--filter` matches the target-qualified `Module.Class/method`, so `^(Class/method)$` alone would select nothing there. A class of the same name in two targets then runs in both, which includes the failed one.
3. Pattern: `^(` + selectors joined by `|` + `)$`.
4. Remove each `--filter` with the word after it and each `--filter=<v>` word (a failed test matched the old filter). Keep `--skip`, `--parallel`, `--skip-build`, `--configuration` and every other word.
5. Result: `head + kept + ["--filter", pattern]`.

| argv | failed | result |
| --- | --- | --- |
| `swift test` | `ModuleTests.FooTests.testFails`, `ModuleTests.BarTests.testWrong` | `swift test --filter ^(ModuleTests\.FooTests/testFails|ModuleTests\.BarTests/testWrong)$` |
| `swift test --parallel --filter FooTests --skip Slow` | `M.C.t` | `swift test --parallel --skip Slow --filter ^(M\.C/t)$` |
| `env CI=1 swift test` | `C.m` | `env CI=1 swift test --filter ^(([^/]*\.)?C/m)$` |
| `swift test` | `NoDot` | `None` |

## Tests (in `failed_tests.rs`, names pinned)

- `a_failing_fixture_names_its_failed_tests`: the results above.
- `a_passing_no_match_or_build_error_run_names_none`: `one-pass`, `no-match`, `build-error`, `killed/plain`.
- `a_swift_testing_failure_names_none`: `failed/xctest-and-swift-testing` and `failed/swift-testing-only`.
- `a_foreign_failure_line_names_none`: the `one-fail` fixtures of cargo-test, go-test, pytest, vitest, jest, mix-test and ctest.
- `a_count_mismatch_names_none`: `failed/multi-assertion`, and `two-failures` with one `Test Case ... failed` line deleted.
- `narrowing_keeps_the_other_arguments`: the table rows.
- `a_name_with_pattern_characters_selects_only_itself`: names `M.C+.t`, `M.C.t(1)`, `M.C.a|b`, `M.C.x[1]`: each selector word equals the name with `regex_literal` applied to class and method and a literal `/`; the pattern is anchored.
- `a_selection_it_cannot_make_gives_none`: empty list, a name with a newline, a name without a dot.

## Check before reporting

```bash
rustfmt --edition 2021 loom/src/testrun/adapters/swift_test.rs loom/src/testrun/adapters/swift_test/failed.rs loom/src/testrun/adapters/swift_test/failed_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib testrun::adapters::swift_test
cargo test --manifest-path loom/Cargo.toml --lib testrun::tests::every_fixture_classifies_as_expected
wc -l loom/src/testrun/adapters/swift_test.rs loom/src/testrun/adapters/swift_test/failed.rs
```

The two `cargo test` lines need the crate to compile, which needs plan 1's trait method; if a file outside yours blocks the build, report it and stop.

## Report

Files written with line counts; each command and its result; the names each fixture returned if a test failed; anything left undone; any sentence in a doc comment or README you found false. Record nothing outside your files.

`swift_test.rs` is 179 lines and gains about 9; its name ends in `_test`, so test integrity and the layering contract read it as a test file: add no `#[test]`, edit no assertion.

## If the real runner differs

This parser and this narrowing rule are written from the runner's documented format. The runner's own source and expected-output files were not read, and no file was fetched for this brief. Say so in `PROVENANCE.md`, next to the source each documented scenario was written from.

- Where real output differs from the scenarios here, the line rule matches nothing or the count rule disagrees, and `failed_tests` returns `None`: the gate reruns the whole command.
- Where the selector this rule builds is not what the runner accepts, the narrowed command selects no test, runs zero tests, fails to start or prints output the adapter cannot read, and the gate reruns the whole command in the same job (rule G4).
- Neither case reports a failed test as passed. The case this brief cannot rule out is a selector that the runner accepts and that selects other tests than the named one; the completion's own checks and integration-verify's full run are what would catch it, and it is the reason the adapter stays marked unproven.

What would prove this adapter: a captured failing run of swift-test recorded under `loom/src/testrun/fixtures/swift-test/failed/` with these tests passing on it, or, read by a person with the operator's leave, the functional tests of the swift-corelibs-xctest repository, whose sources hold the expected console lines, and the documented console output of Swift Testing.

At run time the adapter is in `testrun::UNPROVEN_FAILED_PARSERS` (stage `verification-skeleton`, which runs beside yours and whose list you do not edit): a rerun by name that rests on your parser is marked in the gate report and counted. Your part of the mark is the first doc-comment line of `failed.rs`, exactly `Unproven: written from the documented format`, and the `documented` rows of `PROVENANCE.md`.
