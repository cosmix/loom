# swift-totals: count Swift Testing tests

Read `common.md` beside this file first.

**Defect.** `loom/src/testrun/adapters/swift_test.rs` reads only XCTest's `Executed N tests` line. A package using Swift Testing prints `Executed 0 tests` and a separate `Test run with N tests` line, so loom reports that no test ran and fails the stage.

**Owns:** `loom/src/testrun/adapters/swift_test.rs`, `loom/src/testrun/adapters/swift_test/failed.rs`, `loom/src/testrun/adapters/swift_test/failed_tests.rs`, `loom/src/testrun/fixtures/swift-test/PROVENANCE.md`, `skills/loom-swift/SKILL.md`.

1. The run line, with any leading symbol, since glyphs differ by platform: `(?m)^(?:[^\sA-Za-z]+[ \t]+)?Test run with (\d+) tests?(?: in \d+ suites?)? (passed|failed) after`, followed by a space.
2. The failed-test line: `(?m)^(?:[^\sA-Za-z]+[ \t]+)?Test (.+?) failed after`, followed by a space, ignoring captures that start with `run with`. Issue counts are not test counts.
3. `fn testing_counts(text: &str) -> Option<(u64, u64)>`: total over all run lines; failed is the number of failed-test lines, at least 1 when a run line says `failed`, never above the total.
4. `parse` adds these to the last XCTest total; either source alone is enough. Zero in both is still zero tests. When the output has `Test run started`, no run line and an XCTest total of 0, report no counts: the run died, and "selected nothing" would be wrong.
5. `failed.rs`: behaviour unchanged. Correct the comment that says the total ignores Swift Testing.
6. `single_test_command` stays as it is: how its filter matches Swift Testing identifiers is unknown here.
7. `PROVENANCE.md` and the adapter section of `skills/loom-swift/SKILL.md`: loom counts both libraries; keep the advice to write contract tests in XCTest, now because the single-test filter is proven only for XCTest identifiers. State that the passing form is written from documentation and was not captured from a run.

**Tests.** `Executed 0 tests, with 0 failures` plus `✔ Test run with 2 tests passed after 0.001 seconds.` and exit 0 is a pass of 2; the `swift-testing-only` fixture gives 1 executed and 1 failed; the mixed fixture gives 2 and 2; zero in both is not selected.

**Contract file (never write):** `loom/src/testrun/adapters/swift_test/totals_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib testrun::` passes.
