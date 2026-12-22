Written from the runner documented output format; the runner was not installed on the plan author host. Replace with captured output when available.

Exit codes used: `one-pass` 0, `one-fail` 1, `suite` 1, `no-match` 0.
The `no-match` exit code is uncertain: Pest versions may exit 0 or 1 when a filter finds no tests. The other exit codes follow the documented success/failure convention.

## Failed-test scenarios (`failed/`)

Type of every row: `documented`. Source: Pest console output as in the existing `one-fail` fixture (`FAILED  Tests\Feature\ExampleTest > beta fails`). The runner's own source and expected-output files were not read, and no file was fetched for this brief; Pest's own snapshot `tests/.snapshots/success.txt` in `pestphp/pest` (175,492 bytes, listed 2026-12-20) was not fetched, so no upstream copy exists. A later plan-time fetch could replace these rows with `upstream` rows.

| Scenario | Type | Form |
| --- | --- | --- |
| failed/one-fail.multi | documented | two failures in one file, `FAILED  <class> > <title>` blocks |
| failed/one-fail.data-set | documented | a failing dataset row |

Unproven: written from the documented format, no captured run and no upstream expected-output file was fetched. The adapter stays unproven (first doc-comment line of `failed.rs` and these rows).

Uncovered (no evidence on any rung; the parser returns `None` or narrowing refuses): `--compact` output; `describe` blocks (printed path unknown); exceptions outside an assertion; whether `--filter` with a multi-word title selects (the narrowing rule is built on the printable name `<class>::<title>`, the form `single_test_command` uses, and is unverified by a run); datasets (names refused for narrowing).

A heading that carries the exception class after two or more spaces (`FAILED  <class> > <title>      ExpectationFailedException`) has no capture, upstream copy or fixture: it is an unproven form. The parser strips one trailing word that starts with an upper-case letter, and returns `None` for a name that still holds two spaces in a row.

A run whose `Tests:` line reports skipped, incomplete or risky tests, warnings, notices or deprecations is never rerun by name.
