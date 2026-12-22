# Provenance of the `failed/` scenarios

Every scenario below was captured on 2026-12-20 on linux/x86_64 from the project in `failed/PROJECT.md`, with dart 3.5.1, each run alone under `nice -n 19 timeout 300`. Scrubbed, and nothing else: the project directory to `/home/user/project`, the SDK directory to `/home/user/flutter`, the user name to `user`. The scenarios of the top-level directory (`one-pass`, `one-fail`, `no-match`, `suite`, `build-error`, variants) were captured earlier; see `fixtures/README.md`. Scenarios under `failed/` are invisible to `fixture_support::scenarios`, so `every_fixture_classifies_as_expected` does not read them.

| Scenario | Type | Runner version | Command | Scrubbed |
| --- | --- | --- | --- | --- |
| failed/forms-compact | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |
| failed/forms-expanded | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |
| failed/forms-failures-only | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |
| failed/forms-github | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |
| failed/forms-json | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |
| failed/pattern-compact | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |
| failed/setup-fails | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |
| failed/load-and-test-fail | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |
| failed/two-files-compact | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |
| failed/two-files-expanded | captured | dart 3.5.1, test 1.26.3 | see its .meta | project path, SDK path, user name |

## Uncovered failure forms

No evidence on any rung. The parser has no rule for these forms: it names the failures when the output has the known shape and the count agrees, and returns `None` otherwise.

- `--retry` runs (a test that fails and then passes).
- Windows quoting of the rerun line (`--plain-name "name"`): the line is not read, and the progress lines are used where the reporter prints them.
- A test file path with spaces under a multi-file expanded run.

Captured, `None`: `--reporter json` and `--reporter github` name failures, but their output has no closing `Some tests failed.` progress line.

## Runs with a skipped test (`skipped/`)

The compact reporter prints `+passed ~skipped -failed`. Captured on 2026-12-22 on linux/x86_64 with dart 3.5.1 and test 1.25.7, from two files of a scratch package; scrubbed, and nothing else: the SDK directory to `/home/user/flutter`. `test/a_test.dart` holds, in order, a passing test, a skipped one, a failing one (`gamma fails`) and a passing one; `test/b_test.dart` holds the skipped and the failing test only.

| Scenario | Type | Runner version | Command | Scrubbed |
| --- | --- | --- | --- | --- |
| skipped/skip-and-fail | captured | dart 3.5.1, test 1.25.7 | see its .meta | SDK path |
| skipped/skip-only-fail | captured | dart 3.5.1, test 1.25.7 | see its .meta | SDK path |
