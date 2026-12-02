# removals / G1: size gate and the rule text

Tier: sonnet (`loom-software-engineer`). Wave 1, beside C2. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

A test file loses the file-length cap and keeps the 50-line function cap; production code keeps 400 and 50. The scanner exposes `is_test_path`, `OverLimit` and `over_limit`, the ledger gate stops reporting test files as file violations, and every place that states Rule 17 says the same thing.

## Files owned

- `loom/tests/maintainability/scanner.rs`, `baseline.rs` (edit only what the steps name); `tighten.rs` and `lexer.rs` are expected to stay unchanged
- `loom/tests/maintainability.rs` (no edit expected; see Traps)
- `loom/tests/ledger_hook_contracts.rs` (no edit expected; see Traps)
- `loom/src/orchestrator/signals/contract/rules.rs`
- `loom/src/orchestrator/signals/contract_tests.rs` (sibling of `contract/`; a test file follows its code)
- `CLAUDE.md.template`, `AGENTS.md.template`, `agents/loom-software-developer.md`, `agents/loom-software-engineer.md`, `agents/loom-senior-software-engineer.md`, `CONTRIBUTING.md`

## Read only

`loom/tests/maintainability_policy_contracts.rs`: the frozen size-gate contract. It is a test target of its own that includes `maintainability/scanner.rs` and `maintainability/lexer.rs` with `#[path]` (as `maintainability.rs` does) and calls `is_test_path` and `over_limit`. It may not exist in your worktree when you start; the contract session writes it from the signatures below. Never edit it. `loom/maintainability-baseline.txt` (never edit it).

## Start from

`scan_repository`, `collect_rust_files`, `scan_file` in `loom/tests/maintainability/scanner.rs:29-80`; `current_violations` in `baseline.rs:107`; `WRITING_RULES` rule 6 in `rules.rs:18-22`; the pinned assertion at `contract_tests.rs:125`; Rule 17 at `CLAUDE.md.template:205-207`.

## Steps

1. `scanner.rs`: add `pub const PRODUCTION_MODULES_NAMED_LIKE_TESTS: &[&str] = &["impact_tests", "wiring_tests", "zero_tests"];` with a doc comment: three production modules (`src/verify/impact_tests`, `src/verify/goal_backward/wiring_tests.rs`, `src/verify/criteria/zero_tests.rs`) have names that end in `_tests`; a component equal to one of them is skipped by `is_test_path`; drop an entry when its module is renamed. Add `pub fn is_test_path(relative: &Path) -> bool` (relative to the crate root). It is true when SOME `Component::Normal` of the path, with a file extension removed (`Path::new(part).file_stem()`), equals `tests`, starts with `tests_` or `test_`, or ends with `_tests`, and is not one of the names in `PRODUCTION_MODULES_NAMED_LIKE_TESTS`. A component ending in `_test` (singular) does not count: the nine `src/testrun/adapters/*_test.rs` files are production adapters. A skipped component only does not count: another component of the same path can still make it a test path. Directories count: `src/context/refresh/tests_source_graph/enumeration.rs` is a test path. Match whole components after the extension is removed, never by substring. Test paths: `src/a/tests.rs`, `src/a/b_tests.rs`, `src/a/tests_x/y.rs`, `src/a/tests/fixture.rs`, `src/test_git/repo.rs`, `src/verify/impact_tests/failure_tests.rs`, `tests/e2e/x.rs`. Not test paths: `src/testrun/adapters/jest.rs`, `src/testrun/adapters/go_test.rs`, `src/verify/impact_tests/failure.rs`, `src/verify/criteria/zero_tests.rs`, `src/attestation.rs`, `src/contest.rs`, `src/native_worker/testkit/seed.rs`, `build/assets.rs`.
2. `scanner.rs`: add `pub struct OverLimit { pub path: String, pub function: Option<String>, pub lines: usize }` (derive `Debug, Clone, Eq, PartialEq`) and `pub fn over_limit(crate_root: &Path) -> Result<Vec<OverLimit>, String>` built on `scan_repository`: one entry (`function: None`, `lines` the file's line count) per file with `lines > FILE_LINE_LIMIT` whose path is not a test path, and one entry (`function: Some(name)`, the plain function name) per function with `lines() > FUNCTION_LINE_LIMIT` in any file, test paths included. Sort by path, then function. `scan_repository` keeps its signature.
3. `scanner.rs`: the contract scans a temporary crate root that holds only `src/`. `over_limit` and `scan_repository` treat a missing `build/`, `tests/` or `build.rs` as empty: in `scan_repository` skip a `NotFound` from `read_dir` for `build` and `tests` (a missing `src` stays an error, and every other error stays an error), and push `build.rs` only when it exists. Keep `use super::lexer::sanitize;` as it is: the contract target declares `mod lexer;` and `mod scanner;` at its root.
4. `baseline.rs` `current_violations`: report the file row only when `!is_test_path(Path::new(&source.path))` (import it with the existing `use super::scanner::{...}`); function rows stay for every path. Do not touch `parse_line`, `validate` or `tighten.rs`: a test-file row that stops being a violation is a stale row, which `tighten` already removes.
5. Add unit tests in `scanner.rs` `mod tests` that call `is_test_path` on the seven test paths and eight non-test paths of step 1, and `over_limit` on a `tempfile::TempDir` holding `src/big.rs` and `src/big_tests.rs` of 450 lines each, where `big_tests.rs` has one 60-line function: expect exactly one file entry (`src/big.rs`) and one function entry (`src/big_tests.rs`, `Some`, 60). Add a `baseline.rs` test that a 401-line `src/x_tests.rs` yields no violation while a 51-line function in it does. These tests also keep the new items from being dead code in the `maintainability` target.
6. `rules.rs` rule 6: replace `every file under 400 (CLAUDE.md Rule 17)` with `every production file under 400 (CLAUDE.md Rule 17; a test file has no file-length cap)`. In `contract_tests.rs:125` change the pinned phrase to `every test function under 50 lines and every production file under 400`. Keep the line-continuation backslashes in the string literal valid.
7. `CLAUDE.md.template` Rule 17 body becomes exactly `File: 400 lines (not test files) | Function: 50 | Class: 300. Exceed = refactor immediately.` (92 bytes against 87 now). Check with `wc -c CLAUDE.md.template`: it must stay at or under 20,500 bytes (20,494 now). The template carries no definition of a test file; the byte ceiling leaves no room for one, and the other surfaces of step 8 hold the definition.
8. `AGENTS.md.template:89-90`, the three agent files (`loom-software-developer.md:19`, `loom-software-engineer.md:70`, `loom-senior-software-engineer.md:70`) and `CONTRIBUTING.md:116` (`loom-software-developer.md` takes only the short form given at the end of this step): state production file 400, function 50 (test functions too), impl block 300 as a convention nothing measures, and that a test file has no file-length cap. Define a test file with the rule's words: some path component, with a file extension removed, is `tests`, or starts with `tests_` or `test_`, or ends with `_tests`; the three production modules `impact_tests`, `wiring_tests` and `zero_tests` are listed in the scanner and stay production code, and a name ending in `_test` does not count. In `CONTRIBUTING.md:116` also say the scanner skips test files for the file row only. Keep `AGENTS.md.template` under its 12,288-byte ceiling (`src/assets/mod.rs`; it is about 8.6 KB). `agents/loom-software-developer.md` is pinned under 2,000 bytes by `loom/tests/software_developer_contracts.rs` and is 1,482 bytes now, so it gets the short form only: replace `Files under 400 lines, functions under 50.` in its line 19 with `Production files under 400 lines; a test file (a path component, extension removed, that is `tests`, starts with `tests_` or `test_`, or ends with `_tests`) has no file cap; every function under 50 lines.` and add nothing else. In `CONTRIBUTING.md:116` also say that inline `#[cfg(test)]` modules still count toward their production file.
9. `AGENTS.md.template:48` and `CONTRIBUTING.md:147` name a legacy `.work` directory. Delete those clauses (`or the legacy \`.work/\`` and `(or a legacy \`.work\` symlink)`); keep the sentences otherwise.

## Traps

- `loom/tests/maintainability/baseline.rs` `current_violations` is the function the ledger gate reads (`loom/tests/maintainability.rs`); the stage gate checks that `baseline.rs` uses `is_test_path`, so step 4 is not optional even though the two contracts exercise only `is_test_path` and `over_limit`.
- `loom/maintainability-baseline.txt` still holds 9 test-file rows after your change (`src/fs/work_dir/tests.rs`, `src/orchestrator/signals/tests.rs`, `src/orchestrator/signals/tests_cache.rs`, `src/plan/schema/tests/validation_tests.rs`, `src/plan/tests/amendment.rs`, `src/sandbox/settings/tests.rs`, `src/commands/repair/tests.rs`, `tests/adjudication_e2e.rs`, `tests/integration/plan_verify.rs`). The repository test reports them stale until the main agent runs the tighten pass; you do not edit the ledger and you do not run with `LOOM_LEDGER_TIGHTEN=1`.
- The rule drops `_test`: the nine `src/testrun/adapters/*_test.rs` files are production code and stay production. Under the rule with the constant no file compiled without `cfg(test)` is a test path (checked against how each parent declares it); report any file for which that stops being true. `src/verify/impact_tests/` holds both production files and `*_tests.rs` test files: the constant exempts only the component `impact_tests`, so `failure_tests.rs` is a test path and `failure.rs` is not.
- `CLAUDE.md.template` is pinned by `src/orchestrator/signals/tests_size.rs` (`CLAUDE_MD_TEMPLATE_MAX_BYTES = 20_500`) and its heading `### 17. CODE SIZE LIMITS` by `tests_guidance_manifest.rs:56`. Do not raise the ceiling and keep the heading.
- `scanner.rs` is a path-included module in two targets (`maintainability.rs` and `maintainability_policy_contracts.rs`); do not `use crate::...` or `use super::baseline` from it. Every item must be used in both targets or covered by its own `mod tests`, because clippy runs with `-D warnings` and the contract target includes only `scanner.rs` and `lexer.rs`.
- `ledger_hook_contracts.rs` uses a fake `cargo` and fixed rows (`file src/a.rs 500`); it does not depend on the limits. `maintainability.rs` needs no `mod` line for the contract (it is a separate target). Leave both unchanged.
- Rule 6's prefix `6. Before freezing, run the repository's formatter` is pinned at `contract_tests.rs:123`; keep it.

## Done when

- `is_test_path`, `OverLimit` and `over_limit` exist with the signatures above; the contracts `test-path-predicate-is-structural` and `test-files-have-no-length-cap` (`loom/tests/maintainability_policy_contracts.rs`) pass.
- No file states 400 lines for test files; `rg -n 'under 400|400 lines|Files < 400' CLAUDE.md.template AGENTS.md.template agents CONTRIBUTING.md loom/src/orchestrator/signals/contract` shows only the new wording.

## Proof

```bash
cargo test --manifest-path loom/Cargo.toml --test maintainability -- --skip repository_maintainability_debt
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::contract::
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size
cargo test --manifest-path loom/Cargo.toml --lib assets::
cargo test --manifest-path loom/Cargo.toml --test software_developer_contracts
cargo test --manifest-path loom/Cargo.toml --test ledger_hook_contracts
```

If `loom/tests/maintainability_policy_contracts.rs` exists, also run `cargo test --manifest-path loom/Cargo.toml --test maintainability_policy_contracts`.
