# bun-test fixtures: provenance of the failed-test scenarios

Runner: bun 1.3.14 (`bun --version`), linux/amd64, plan-time capture at commit 3d7d3271f. The pre-existing scenarios (one-pass, one-fail, suite, no-match, filter-no-file, path-no-match, `.nocolor` variants, `killed/plain`) are captured (bun 1.3.14, see `fixtures/README.md`). In `one-fail.stderr`, `one-fail.nocolor.stderr`, `suite.stderr` and `suite.nocolor.stderr`, the capture directory path was replaced with `/home/user/project` and all other bytes were preserved.

Fixture project: `project/` (`fixture.test.js` is the project of `TESTS.md`). Each command runs from `project/`. The sources are stored with `.txt` appended to each file name (`test_multi.py.txt`, `multi.test.js.txt`), so that no test runner started anywhere above them collects them or leaves build products beside them: a bare `pytest` at the repository root once compiled the Python sources of this plan's bundle into an ignored cache directory. To run a command of the table, copy `project/` to a scratch directory outside the repository, drop the `.txt` suffix there and run from the copy; never run a runner inside the repository's fixture directories.

## Captured rows

| Scenario | Type | Runner | Command | Scrubbed | Failure form |
| --- | --- | --- | --- | --- | --- |
| `failed/error` | captured | bun 1.3.14 | `bun test error.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | error outside an assertion |
| `failed/multi` | captured | bun 1.3.14 | `bun test multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | several failures in one run |
| `failed/nested` | captured | bun 1.3.14 | `bun test nested.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | nested or grouped test |
| `failed/pattern` | captured | bun 1.3.14 | `bun test names.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | name with spaces and pattern characters |
| `failed/dots` | captured | bun 1.3.14 | `bun test --dots multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | dots reporter |
| `failed/only-failures` | captured | bun 1.3.14 | `bun test --only-failures multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | --only-failures output |
| `failed/junit` | captured | bun 1.3.14 | `bun test --reporter=junit --reporter-outfile=out.xml multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | junit reporter (failure lines absent or in a file) |
| `failed/load-error` | captured | bun 1.3.14 | `bun test broken.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | load or syntax failure (parser returns None) |
| `failed/color` | captured | bun 1.3.14 | `FORCE_COLOR=1 bun test multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | ANSI-coloured output |
| `failed/hook` | captured | bun 1.3.14 | `bun test hooks.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | hook failure |
| `failed/timeout` | captured | bun 1.3.14 | `bun test slow.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | test timeout |
| `failed/selected-nested` | captured | bun 1.3.14 | `bun test nested.test.js -t 'outer inner deep_fails'` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-nested) |
| `failed/selected-pattern` | captured | bun 1.3.14 | see `failed/selected-pattern` below (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-pattern) |
| `failed/ambiguous` | captured | bun 1.3.14 | `bun test ambiguous.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | a failing title that holds ` > ` beside a passing one that reads the same with a space |
| `failed/selected-ambiguous` | captured | bun 1.3.14 | `bun test ambiguous.test.js -t '^outer(?: > \| )item$'` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule: the failed test is among the selected |

Commands holding a `|`, which a table cell cannot show unchanged:

`failed/selected-pattern`:

```sh
bun test names.test.js -t '^adds \(2 \+ 2\) \[x\] \$1 \^a\\|b\.c\*$'
```

## Uncovered forms

- A `describe`-level `beforeAll` or `afterAll` failure: refused. bun 1.3.14 prints `(fail) s > (unnamed)` and counts it (observed 2026-12-22, not shipped as a file); no `-t` pattern selects that name, so `failed_tests` returns None.
- `test.each` titles with `%s` interpolation: not captured.
- `--parallel` and `--randomize` output: not captured.
