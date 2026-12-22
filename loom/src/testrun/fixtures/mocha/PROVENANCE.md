# mocha fixtures: provenance of the failed-test scenarios

Pre-existing scenarios (one-pass, one-fail, suite, no-match and their `.nocolor` variants): captured, mocha 12.0.2 run through `bunx`, spec reporter on a non-terminal, recorded for plan `verification-v2` (`fixtures/README.md`); unchanged. They cover an assertion failure and a three-test suite, both top-level `it()` calls.

mocha was not installed at plan time and needs a download, so the rows below are `documented`: written by hand from the runner's own source, file `lib/reporters/base.js` (function `Base.list`, the failure summary: header `N) <title path>:` with one line per title level, each indented two spaces more) and `lib/reporters/spec.js` of the mocha 12.0.2 package, and `lib/mocha.cjs` (`Mocha.prototype.grep`: a string not of the form `/re/flags` becomes `new RegExp(string)`, tested against the full title, the title path joined by a space). Upstream URL: <https://github.com/mochajs/mocha/blob/main/lib/reporters/base.js> . WebFetch of the upstream repository returns summaries, not file bytes, so no `upstream` row exists. File locations and timings in the rows are illustrative.

| Scenario | Type | Source | Failure form |
| --- | --- | --- | --- |
| `failed/multi` | documented | `Base.list` | several failures (two assertions, one thrown TypeError) inside one `describe` |
| `failed/error` | documented | `Base.list` | error raised outside an assertion, top-level test |
| `failed/nested` | documented | `Base.list`, `spec.js` | nested `describe`: title path `outer`, `inner`, `deep_fails` |
| `failed/pattern` | documented | `Base.list` | name with spaces and pattern characters |

## Uncovered forms

- Reporters other than spec (`dot`, `min`, `list`, `progress`, `landing`, `nyan`) share the `Base.list` summary; no scenario is recorded. `tap`, `json`, `xunit`, `markdown`, `doc`, `html` print no such summary: the parser returns None.
- A hook failure (`"before each" hook for "name"`): not recorded; the parser returns None for a title that holds `"before all" hook`, `"before each" hook`, `"after all" hook` or `"after each" hook`.
- A file that fails to load: not recorded; mocha prints no `N failing` line for it, so the parser returns None.
- Unproven mark: not set. The assertion failure of a top-level test is captured; the nested and multi-failure rows are documented.

Fixture project: `project/`. The sources are stored with `.txt` appended to each file name (`test_multi.py.txt`, `multi.test.js.txt`), so that no test runner started anywhere above them collects them or leaves build products beside them: a bare `pytest` at the repository root once compiled the Python sources of this plan's bundle into an ignored cache directory. To run a command of the table, copy `project/` to a scratch directory outside the repository, drop the `.txt` suffix there and run from the copy; never run a runner inside the repository's fixture directories.
