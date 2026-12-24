# Test Runner Adapters

> Failed-test parsers, unproven mark

## Failed-Test Names

Every registered adapter implements `failed_tests` and `failed_only_argv` (`testrun/adapters/<runner>/failed.rs`), used by the [rerun by name](kept-pass-reuse.md#failed-tests-by-name). `names_every_failure` is the guard: names count only with evidence that the run reached its end and every other test passed (`testrun/accounting.rs`). A parser answers `None` on a partial run (compile failure in another project, errored suite, a summary reporting skipped, risky or incomplete tests where the runner uses that for a dependency), which reruns the whole command.

Eight parsers rest on documented formats alone (`testrun::UNPROVEN_FAILED_PARSERS`): rspec, gradle, maven, sbt, phpunit, pest, swift-test, mix-test. `failed_tests_proven()` answers false for them; a rerun resting on one ends its report line `(rerun by name, unproven parser)` and is counted (`GateStats.reruns_unproven`). The mark blocks nothing. A captured failing run in `testrun/fixtures/<runner>/` with the parser's tests passing on it clears it, together with the doc comment in `failed.rs` and the `PROVENANCE.md` row.

## Writing a Parser

- A count that agrees with the names proves nothing about the run's end: progress counters and per-class totals survive a runner that dies midway. Require the runner's end marker (dart and flutter closing line, swift started/ended balance, one ExUnit summary per run).
- Enumerate the runner's other failure counters (hook failures, errors outside examples, error lines) and every option-parser spelling of a refused flag, bundled and attached values included.
- Check multi-module or multi-project output: most adapters read the last aggregate while `failed_tests` sums every module.
- ctest prints a test's LABELS after `(reason)`, padded to column 56; label parentheses are not the reason.

## Open Limits

Reviewer suggestions not implemented; each fails safe (no names, or a wasted narrowed run) unless noted.

- maven: a class-level error line is read as a test method (`adapters/maven/failed.rs`). `names_every_failure` compares against the last module's aggregate while `failed_tests` sums all modules, so a reactor failing in two modules never qualifies.
- sbt: `parse()` reads the last project total while `failed_tests` sums every total, so a two-project failure is never rerun by name.
- pest reads the same `phpunit.xml` `failOnRisky`/`failOnWarning` settings as phpunit; whether its `Tests:` line needs the same refusal is unchecked.
- dotnet: `-- RunConfiguration.TestCaseFilter=...` is not treated as an existing selection; the failed tests still execute.
- mix: `--color` is listed as taking a value, which keeps the old file operand in `mix test --color test/a_test.exs`; the value of an unlisted option (`--export-coverage default`) is dropped, so the option takes the first location; an umbrella app that dies before `Running ExUnit with seed:` is not counted as unaccounted.
- rspec: a passing pending example is titled `<description> FIXED`, which `-E` cannot select; a bare ``An error occurred in an `after(:context)` hook.`` outside `Failures:` is detected only through the outside-of-examples count.
- node: the TAP reader requires `type: 'test'`; a Node release older than the captured 22.18 that omits it gives no names.
- flutter's `failed_only_argv` refuses a `\r` in a name and dart's does not (`adapters/dart_test/failed.rs`).
- dart and flutter name a `setUpAll` outside any group `(setUpAll)`, and `-r expanded` over several platforms prefixes `[VM, Kernel]`; `--name` selects neither.
- gradle: a one-word JUnit 5 `@DisplayName` may narrow to a different method; unconfirmed, needs a captured run.

## Swift: Two Summaries

`swift test` can print an XCTest total (`Executed N tests`) and a Swift Testing total (`Test run with N tests`). The adapter adds them (`testrun/adapters/swift_test.rs`); XCTest's skipped tests stay in the executed count, so an all-skipped suite is not read as nothing selected. The patterns rest on documented output.
