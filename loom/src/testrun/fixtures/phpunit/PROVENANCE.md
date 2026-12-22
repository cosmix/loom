Written from the runner documented output format; the runner was not installed on the plan author host. Replace with captured output when available.

Exit codes used: `one-pass` 0; `one-fail` 1; `suite` 1; `no-match` 1.
The `no-match` exit code is uncertain across PHPUnit versions; this models PHPUnit 10+ with `--filter` printing `No tests executed!` and exiting 1.

## Scenarios

Type of every row: `documented`. Source: PHPUnit text result printer, as in the existing `one-fail` fixture (`There was 1 failure:` / `1) ExampleTest::testBetaFails`). The sections for errors, the `--` separator and the `with data set #1 (1, 2)` heading are written from the author's knowledge of PHPUnit 10; PHPUnit's own source and end-to-end `.phpt` expected-output files (tests/end-to-end in sebastianbergmann/phpunit, directories `data-provider`, `testdox`, `output` listed 2026-12-20) were not read and no file was fetched: their `--EXPECTF--` sections use placeholders (`%s`, `%d`) for time, memory and paths, so a parser is tested on their literal heading lines only.

| Scenario | Type | Form |
| --- | --- | --- |
| one-pass | documented | single passing test (`OK (1 test, 1 assertion)`) |
| one-fail | documented | single failing test (`There was 1 failure:`) |
| no-match | documented | no tests executed (`No tests executed!`) |
| suite | documented | three-test suite with one failure |
| failed/one-fail.multi | documented | one error and one failure, two sections |
| failed/one-fail.data-set | documented | two failing data-set rows, one numbered `#1`, one named |

Unproven: written from the documented format, no captured run and no upstream expected-output file was read or fetched. The adapter stays unproven (first doc-comment line of `failed.rs` and these rows).

Uncovered (no evidence on any rung; the parser returns `None`): `--testdox` (replaces the sections with a testdox summary); `--no-progress`/`--no-results`; `--display-warnings`, risky and deprecation sections (ignored by design); `--colors=always` (the parser strips ANSI first).

A run whose `Tests:` line reports skipped, incomplete or risky tests, warnings, notices or deprecations is never rerun by name. No test is named when an item-like `N) Class::method` line breaks the numbering of its section.
