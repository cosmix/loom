Written from the runner documented output format; the runner was not installed on the plan author host. Replace with captured output when available.

Exit codes used:

- `0` for a passing run (one-pass): expected standard success status.
- `2` for runs with ExUnit test failures (one-fail, suite): ExUnit's default failure status; uncertain across versions or custom configuration because this output was not captured.
- `1` for `--only` with no executed test (no-match and no-match.excluded): expected since Elixir 1.12; uncertain across versions because this output was not captured.
- `1` for a compilation error (build-error): expected Mix compile failure status; unconfirmed on the plan author host.

The two no-match forms represent version-dependent summary reporting: `0 tests, 0 failures` and an all-excluded test count. Both mean that no test executed.

| Scenario | Evidence | Source |
| --- | --- | --- |
| failed/two-failures | documented | ExUnit failure format as in one-fail; header and location lines per elixir-lang/elixir formatter_test.exs (main, 1946b9379) |
| failed/two-failures-trace | documented | same, with the --trace module and test lines in the shape of killed/trace |

For both documented scenarios above, the runner's own source and expected-output files were not read, and no file was fetched.

## Unproven

The failed-test parser rests on documented output. Uncovered forms: exit or error in setup, doctest, tests sharing one line.

The total line may carry `excluded`, `skipped` and `invalid` counts after the failures, in any order; documented only, apart from `excluded`, which the top-level fixtures hold. Excluded and skipped tests did not run; an invalid test counts as failed, and its run names no test.
