Written from the runner documented output format; the runner was not installed on the plan author host. Replace with captured output when available.

Exit codes used: 0 for one-pass and no-match; 1 for one-fail and suite. Uncertain exit codes: none.

The adapter stays unproven: every row is `documented`. Source of the format: the rspec-core text formatters (`RSpec::Core::Formatters::BaseTextFormatter#dump_failures`, `ExceptionPresenter`) as shown in the existing fixtures of this directory, and the rspec-core feature pages <https://rspec.info/features/3-13/rspec-core/command-line/format-option/> (progress and documentation formats, `(FAILED - N)` marker) and <https://rspec.info/features/3-13/rspec-core/command-line/example-name-option/> (`--example`: full description, repeatable; one-liner examples with generated descriptions cannot be selected). The `--example-matches` option is the regex form (<https://rspec.info/features/3-13/rspec-core/command-line/example-matches-name-option/>). The runner's own source and expected-output files were not read, and no file was fetched for this brief. WebFetch returns summaries of those pages, not their bytes, so no `upstream` row exists. File locations and timings in the rows are illustrative. rspec was not installed at plan time.

| Scenario | Type | Source | Failure form |
| --- | --- | --- | --- |
| `failed/multi` | documented | format pages above | several failures, one raised error, progress format |
| `failed/nested` | documented | format pages above | nested `describe`, documentation format |
| `failed/pattern` | documented | format pages above | description with spaces and pattern characters |
| `failed/load-error` | documented | format pages above | `error occurred outside of examples`: parser returns None |

## Uncovered forms

- `--format json`, `html`, `junit` and custom formatters: no `Failures:` section; parser returns None.
- Aggregate failures (`1.1)` sub-headers) and `after(:context)` hook failures: parser returns None for a header holding `error occurred in`.
- Shared examples and one-liner examples (generated descriptions): not recorded.

Fixture project: `project/`. The sources are stored with `.txt` appended to each file name (`test_multi.py.txt`, `multi.test.js.txt`), so that no test runner started anywhere above them collects them or leaves build products beside them: a bare `pytest` at the repository root once compiled the Python sources of this plan's bundle into an ignored cache directory. To run a command of the table, copy `project/` to a scratch directory outside the repository, drop the `.txt` suffix there and run from the copy; never run a runner inside the repository's fixture directories.
