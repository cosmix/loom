# pest: provenance rows for the failed-test scenarios

Append these rows to `loom/src/testrun/fixtures/pest/PROVENANCE.md` (extend the file; keep its existing text and rows). Scenarios live in `failed/` beside the existing ones: `failed/<scenario>.{stdout,stderr,meta}`, copied byte for byte from this directory.

Type of every row: `documented`. Source: Pest console output as in the existing `one-fail` fixture (`FAILED  Tests\\Feature\\ExampleTest > beta fails`). Pest's own snapshot `tests/.snapshots/success.txt` in pestphp/pest (175,492 bytes, listed 2026-12-20) was NOT fetched, so the worker has no upstream copy; a later plan-time fetch could replace these rows with `upstream` rows.

| Scenario | Type | Form |
| --- | --- | --- |
| failed/one-fail.multi | documented | two failures in one file, `FAILED  <class> > <title>` blocks |
| failed/one-fail.data-set | documented | a failing dataset row |

Unproven: written from the documented format, no captured run and no upstream expected-output file was fetched. The adapter stays unproven (first doc-comment line of `failed.rs` and these rows).

Uncovered (no evidence on any rung; the parser returns `None`): `--compact` output; `describe` blocks (printed path unknown); the `P\\` class prefix in the filter; whether `--filter` with a multi-word title selects (the narrowing rule is built on the generated method name `__pest_evaluable_<title with spaces as _>` and is unverified); datasets (names refused for narrowing).
