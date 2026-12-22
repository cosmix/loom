# Provenance of the `failed/` scenarios

Every scenario below was captured on 2026-12-20 on linux/x86_64 from the project in `failed/PROJECT.md`, with ctest 4.2.3, each run alone under `nice -n 19 timeout 300`. Scrubbed, and nothing else: the project directory to `/home/user/project`, the SDK directory to `/home/user/flutter`, the user name to `user`. The scenarios of the top-level directory (`one-pass`, `one-fail`, `no-match`, `suite`, `build-error`, variants) were captured earlier; see `fixtures/README.md`. The capture directory path was replaced by `/home/user/project` in `build-error.stderr`, `no-match.stdout`, `one-fail.stdout`, `one-pass.stdout` and `suite.stdout`, with all other bytes preserved. Scenarios under `failed/` are invisible to `fixture_support::scenarios`, so `every_fixture_classifies_as_expected` does not read them.

| Scenario | Type | Runner version | Command | Scrubbed |
| --- | --- | --- | --- | --- |
| failed/forms-plain | captured | ctest 4.2.3 | see its .meta | project path, user name |
| failed/forms-output-on-failure | captured | ctest 4.2.3 | see its .meta | project path, user name |
| failed/forms-verbose | captured | ctest 4.2.3 | see its .meta | project path, user name |
| failed/forms-parallel | captured | ctest 4.2.3 | see its .meta | project path, user name |

## Uncovered failure forms

No evidence on any rung:

- `--repeat`, dashboard modes (`-T`), `--output-junit`.
- `--stop-on-failure`: no capture. The parser reads the output only, so it names the tests such a run lists; `failed_only_argv` refuses the flag, and the command is never narrowed.
- A fixture-project run of `ctest` without `--test-dir` (working directory is the build directory).

## Selection runs observed (not shipped as files)

Observed 2026-12-20 with the same project and `/usr/bin/ctest --test-dir build`:

- `-R '^(x\+y|a\|b|q\[2\]|dot\.fails)$'` selected exactly the four tests.
- `-R '^x+y$'` selected only `xxy`: an unescaped `+` is a quantifier.
- `-R '^a\|b$'` selected only `a|b`.
- `-R beta -R exits` selected only `exits_one`: the last `-R` wins.

## Names with spaces and labels (not shipped as files)

Observed 2026-12-22 with ctest 4.2.3 on a scratch project. This CMake keeps a quoted `add_test(NAME "fail lbl" ...)` name whole. A test's `LABELS` follow the reason in the failed list (`2 - fail lbl (Failed)` then the labels `db slow`), padded so that they start at column 56, counted after the leading tab; a longer entry has one space before them. The parser takes the name before a padded column. It returns `None` for a line that reads two ways: an entry that ends in `)` and also has a single space after an earlier `)` at or past the column, an entry with more than one such space, or a run of two or more spaces after a `)` that ends at any other column. A long entry with none of these is named.
