Written from the runner documented output format; the runner was not installed on the plan author host. Replace with captured output when available.

Exit codes used: `one-pass` 0; `one-fail` 1; `no-match` 0; `suite` 1; `build-error` 1.

The `no-match` exit code is uncertain across Swift toolchains. Its fixture uses exit 0 and an `Executed 0 tests` summary; the parser relies on that summary to classify it.

The following scenarios were written from documented output. The runner's source and expected-output files were not read, and no upstream files were fetched.

| Scenario | Evidence | Source |
| --- | --- | --- |
| failed/two-failures | documented | XCTest console format as in one-fail, thrown-error line per swift-corelibs-xctest Tests/Functional/ErrorHandling (main, 4361bfb6e) |
| failed/multi-assertion | documented | same; XCTest counts one failure per failed assertion |
| failed/xctest-and-swift-testing | documented | XCTest section as above, Swift Testing section from the Swift Testing console format (not fetched) |
| failed/swift-testing-only | documented | same Swift Testing section, XCTest section with 0 tests |

## Unproven

The total parser counts both XCTest (`Executed N tests`) and Swift Testing (`Test run with N tests ... passed|failed after ...`). The passing Swift Testing form is written from documentation and was not captured from a run.

The failed-test parser rests on documented output. Uncovered forms include crashes or signals, `--parallel`, the macOS name form, and Swift Testing. It extracts XCTest failure names only, and returns `None` on Swift Testing failures, when a started test case or suite has no end line, or when the output reports a signal, a fatal error or a crashed program; the signal and crash wording rests on no captured run.
