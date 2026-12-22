# unittest fixtures: provenance of the failed-test scenarios

Runner: Python 3.14.4 (`python3 --version`), linux/amd64, plan-time capture at commit 3d7d3271f.

Fixture project: `project/` (`test_fixture.py` is the project of `TESTS.md`). Each `failed/` command was captured from the fixture project. The sources are stored with `.txt` appended to each file name (`test_multi.py.txt`, for example), so that no test runner started anywhere above them collects them or leaves build products beside them: a bare `pytest` at the repository root once compiled the Python sources of this plan's bundle into an ignored cache directory. To run a command of the table, copy `project/` to a scratch directory outside the repository, drop the `.txt` suffix there and run from the copy; never run a runner inside the repository's fixture directories.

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

## Repository captures

The capture directory path in `one-fail.stderr` and `suite.stderr` was replaced by `/home/user/project`, with every other byte preserved.

| Scenario | Type | Runner | Command | Scrubbed | Failure form |
| --- | --- | --- | --- | --- | --- |
| `one-pass` | captured | Python 3.14.4 | `python3 -m unittest test_fixture.FixtureTests.test_alpha_passes -v` (exit 0) | no project path in output | passing test |
| `one-fail` | captured | Python 3.14.4 | `python3 -m unittest test_fixture.FixtureTests.test_beta_fails -v` (exit 1) | capture project path | assertion failure |
| `suite` | captured | Python 3.14.4 | `python3 -m unittest test_fixture -v` (exit 1) | capture project path | assertion failure among passing tests |
| `no-match` | captured | Python 3.14.4 | `python3 -m unittest test_fixture.FixtureTests.test_delta_missing -v` (exit 1) | no project path in output | loader error for a missing method |
| `killed/plain` | captured | Python 3.15 | `python3 -m unittest test_hang` (exit 137) | see the [killed-run capture notes](../README.md#killed-runs-adapterkilled) | interrupted run |
| `killed/verbose` | captured | Python 3.15 | `python3 -m unittest test_hang -v` (exit 137) | see the [killed-run capture notes](../README.md#killed-runs-adapterkilled) | interrupted run |

## Documented rows

| Scenario | Type | Source | Failure form |
| --- | --- | --- | --- |
| `the_older_header_form_gives_the_class_dotted_with_the_method` | documented | [CPython `TestCase.__str__` in `Lib/unittest/case.py`](https://github.com/python/cpython/blob/main/Lib/unittest/case.py) | Python before 3.11 prints `FAIL: name (module.Class)` |

## Uncovered forms

- `unittest discover`: not captured; `failed_only_argv` returns None for it.
- `-b` (buffer) and `--locals` output: not captured.
- Pytest-style runners over unittest classes: out of scope (pytest adapter).
