# unittest fixtures: provenance of the failed-test scenarios

Runner: Python 3.14.4 (`python3 --version`), linux/amd64, plan-time capture at commit 3d7d3271f. The pre-existing scenarios are captured and unchanged. The header form `FAIL: name (module.Class)` of Python before 3.11 is documented, not captured (see "Documented rows").

Fixture project: `project/` (`test_fixture.py` is the project of `TESTS.md`). Each command runs from `project/`. The sources are stored with `.txt` appended to each file name (`test_multi.py.txt`, `multi.test.js.txt`), so that no test runner started anywhere above them collects them or leaves build products beside them: a bare `pytest` at the repository root once compiled the Python sources of this plan's bundle into an ignored cache directory. To run a command of the table, copy `project/` to a scratch directory outside the repository, drop the `.txt` suffix there and run from the copy; never run a runner inside the repository's fixture directories.

## Captured rows

| Scenario | Type | Runner | Command | Scrubbed | Failure form |
| --- | --- | --- | --- | --- | --- |
| `failed/error` | captured | Python 3.14.4 | `python3 -m unittest test_error -v` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | error outside an assertion |
| `failed/multi` | captured | Python 3.14.4 | `python3 -m unittest test_multi -v` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | several failures in one run |
| `failed/multi-quiet` | captured | Python 3.14.4 | `python3 -m unittest test_multi` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | several failures, default (non-verbose) reporter |
| `failed/nested` | captured | Python 3.14.4 | `python3 -m unittest test_nested -v` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | nested or grouped test |
| `failed/pattern` | captured | Python 3.14.4 | `python3 -m unittest test_names -v` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | name with spaces and pattern characters |
| `failed/load-error` | captured | Python 3.14.4 | `python3 -m unittest test_broken -v` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | load or syntax failure (parser returns None) |
| `failed/selected-multi` | captured | Python 3.14.4 | `python3 -m unittest test_multi.MultiTests.test_two_fails test_multi.MultiTests.test_five_raises -v` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-multi) |
| `failed/selected-nested` | captured | Python 3.14.4 | `python3 -m unittest test_nested.Outer.InnerTests.test_deep_fails -v` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-nested) |
| `failed/selected-pattern` | captured | Python 3.14.4 | `python3 -m unittest 'test_names.NamesTests.test_adds (2 + 2) [x] $1 ^a\|b.c*' -v` (exit 1) | scratch project path replaced by /home/user/project; nothing else changed | selection evidence for the narrowing rule (selected-pattern) |

## Uncovered forms

- `unittest discover`: not captured; `failed_only_argv` returns None for it.
- `-b` (buffer) and `--locals` output: not captured.
- Pytest-style runners over unittest classes: out of scope (pytest adapter).
