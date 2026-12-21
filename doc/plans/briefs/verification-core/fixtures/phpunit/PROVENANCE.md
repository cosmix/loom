# phpunit: provenance rows for the failed-test scenarios

Append these rows to `loom/src/testrun/fixtures/phpunit/PROVENANCE.md` (extend the file; keep its existing text and rows). Scenarios live in `failed/` beside the existing ones: `failed/<scenario>.{stdout,stderr,meta}`, copied byte for byte from this directory.

Type of every row: `documented`. Source: PHPUnit text result printer, as in the existing `one-fail` fixture (`There was 1 failure:` / `1) ExampleTest::testBetaFails`). The sections for errors, the `--` separator and the `with data set #1 (1, 2)` heading are written from the author's knowledge of PHPUnit 10; PHPUnit's end-to-end `.phpt` files (tests/end-to-end in sebastianbergmann/phpunit, directories `data-provider`, `testdox`, `output` listed 2026-12-20) were NOT fetched: their `--EXPECTF--` sections use placeholders (`%s`, `%d`) for time, memory and paths, so a parser is tested on their literal heading lines only.

| Scenario | Type | Form |
| --- | --- | --- |
| failed/one-fail.multi | documented | one error and one failure, two sections |
| failed/one-fail.data-set | documented | two failing data-set rows, one numbered `#1`, one named |

Unproven: written from the documented format, no captured run and no upstream expected-output file was fetched. The adapter stays unproven (first doc-comment line of `failed.rs` and these rows).

Uncovered (no evidence on any rung; the parser returns `None`): `--testdox` (replaces the sections with a testdox summary); `--no-progress`/`--no-results`; `--display-warnings`, risky and deprecation sections (ignored by design); `--colors=always` (the parser strips ANSI first).
