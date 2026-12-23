# node-test fixtures: provenance of the failed-test scenarios

Runner: node v22.18.0 (`node --version`), linux/amd64, plan-time capture at commit 3d7d3271f. Default reporter on a non-terminal stdout is TAP for this version (every scenario without `--test-reporter`). The [Node test reporter documentation](https://nodejs.org/api/test.html#test-reporters) is the reference for the spec default on non-terminal stdout from Node 23 onward recorded in the adapter brief.

The scenarios at the fixture directory root were also captured on node v22.18.0. In the four `one-fail` and `suite` `.stdout` files, including their `.nocolor` variants, the only changed bytes are the capture directory paths, replaced with `/home/user/project`.

Fixture project: `project/`. Each command runs from `project/`. The sources are stored with `.txt` appended to each file name (`test_multi.py.txt`, `multi.test.js.txt`), so that no test runner started anywhere above them collects them or leaves build products beside them: a bare `pytest` at the repository root once compiled the Python sources of this plan's bundle into an ignored cache directory. To run a command of the table, copy `project/` to a scratch directory outside the repository, drop the `.txt` suffix there and run from the copy; never run a runner inside the repository's fixture directories.

## Captured rows

| Scenario | Type | Runner | Command | Scrubbed | Failure form |
| --- | --- | --- | --- | --- | --- |
| `failed/error` | captured | node v22.18.0 | `node --test error.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | error outside an assertion |
| `failed/multi` | captured | node v22.18.0 | `node --test multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | several failures in one run |
| `failed/nested` | captured | node v22.18.0 | `node --test nested.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | nested or grouped test |
| `failed/pattern` | captured | node v22.18.0 | `node --test names.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | name with spaces and pattern characters |
| `failed/escapes` | captured | node v22.18.0 | `node --test escapes.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | names with # and backslash, skip, todo |
| `failed/spec` | captured | node v22.18.0 | `node --test --test-reporter=spec multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | spec reporter |
| `failed/spec-nested` | captured | node v22.18.0 | `node --test --test-reporter=spec nested.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | spec reporter, nested |
| `failed/dot` | captured | node v22.18.0 | `node --test --test-reporter=dot multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | dot reporter |
| `failed/junit` | captured | node v22.18.0 | `node --test --test-reporter=junit multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | junit reporter (failure lines absent or in a file) |
| `failed/load-error` | captured | node v22.18.0 | `node --test broken.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | load or syntax failure (parser returns None) |
| `failed/selected-leaf` | captured | node v22.18.0 | `node --test --test-reporter=spec --test-name-pattern='^deep_fails$' nested.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-leaf) |
| `failed/selected-subtest` | captured | node v22.18.0 | `node --test --test-reporter=spec --test-name-pattern='^child_fails$' nested.test.js` (exit 0) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-subtest) |
| `failed/selected-pattern` | captured | node v22.18.0 | see `failed/selected-pattern` below (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-pattern) |
| `failed/selected-two` | captured | node v22.18.0 | `node --test --test-reporter=spec --test-name-pattern='^two_fails$' --test-name-pattern='^four_fails$' multi.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-two) |
| `failed/selected-escapes` | captured | node v22.18.0 | `node --test --test-reporter=spec --test-name-pattern='^hash # and back\\slash$' escapes.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-escapes) |
| `failed/describe` | captured | node v22.18.0 | `node --test describe.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | nested describe/it, no t.test subtests |
| `failed/describe-spec` | captured | node v22.18.0 | `node --test --test-reporter=spec describe.test.js` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | nested describe/it, no t.test subtests |

Commands holding a `|`, which a table cell cannot show unchanged:

`failed/selected-pattern`:

```sh
node --test --test-reporter=spec --test-name-pattern='^adds \(2 \+ 2\) \[x\] \$1 \^a\\|b\.c\*$' names.test.js
```

## Uncovered forms

- Spec or dot reporter with a failing test file that cannot load: not captured (only the TAP form, `load-error`).
- Other Node versions: a version whose default non-terminal reporter is not TAP is covered only through the `spec` scenarios; its default output is not captured.
- `t.test` subtests: captured in `nested`; the parser returns None for them by design.
