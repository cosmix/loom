# Provenance of the `failed/` scenarios

Every scenario below was captured on 2026-12-20 on linux/x86_64 from the project in `failed/PROJECT.md`, with flutter 3.24.1, each run alone under `nice -n 19 timeout 300`. Scrubbed, and nothing else: the project directory to `/home/user/project`, the SDK directory to `/home/user/flutter`, the user name to `user`. The scenarios of the top-level directory (`one-pass`, `one-fail`, `no-match`, `suite`, `build-error`, variants) were captured earlier; see `fixtures/README.md`. The path of the capture directory is replaced by `/home/user/project` in those 9 `.stdout` files (`build-error`, `no-match`, `one-fail`, `one-pass`, `suite`, and their `.nocolor` variants), and nothing else in them changed. Scenarios under `failed/` are invisible to `fixture_support::scenarios`, so `every_fixture_classifies_as_expected` does not read them.

| Scenario | Type | Runner version | Command | Scrubbed |
| --- | --- | --- | --- | --- |
| failed/forms-compact | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/forms-expanded | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/forms-failures-only | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/forms-github | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/forms-json | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/pattern-compact | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/widget-compact | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/setup-fails | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/load-and-test-fail | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/two-files-compact | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |
| failed/two-files-expanded | captured | flutter 3.24.1, Dart 3.5.1 | see its .meta | project path, SDK path, user name |

## Uncovered failure forms

No evidence on any rung. The parser has no rule for these forms: it names the failures when the output has the known shape and the count agrees, and returns `None` otherwise.

- `--retry`, `integration_test` runs and `--platform chrome`.
- Windows quoting of the rerun line: the line is not read, and the progress lines are used where the reporter prints them.

Captured, `None`: `--reporter json` and `--reporter github`, whose output has no closing `Some tests failed.` progress line.

## Runs with a skipped test

No capture: flutter does not start where its SDK cache is read-only. The `+passed ~skipped -failed` form is reasoned from the compact reporter flutter shares with `dart test` (captured in `dart-test/skipped/`); the test feeds it as literal text.
