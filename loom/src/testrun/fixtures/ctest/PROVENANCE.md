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

- `--repeat`, `--stop-on-failure`, dashboard modes (`-T`), `--output-junit`. The parser reads the output only and names the tests of a `--stop-on-failure` run; `failed_only_argv` refuses that flag.
- Test names with spaces: this CMake splits them in `CTestTestfile.cmake`, so no run shows one.
- A fixture-project run of `ctest` without `--test-dir` (working directory is the build directory).

## Selection runs observed (not shipped as files)

Observed 2026-12-20 with the same project and `/usr/bin/ctest --test-dir build`:

- `-R '^(x\+y|a\|b|q\[2\]|dot\.fails)$'` selected exactly the four tests.
- `-R '^x+y$'` selected only `xxy`: an unescaped `+` is a quantifier.
- `-R '^a\|b$'` selected only `a|b`.
- `-R beta -R exits` selected only `exits_one`: the last `-R` wins.
