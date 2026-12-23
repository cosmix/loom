# native-skeleton / n3-other-literals

Lane: agy helium, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

The literal construction sites outside `loom/src/native_worker/` that worker n1's new fields break (merge list: n3). A floor-lane mechanical job: every site is listed; no choice is open.

## Files you own

- `loom/src/tokens/discover_agy/contract_tests.rs`, `loom/src/tokens/tests_fixture.rs`, `loom/src/tokens/agy_line/contract_tests.rs`, `loom/src/tokens/agy_line_tests.rs`, `loom/src/tokens/discover_agy_tests.rs`, `loom/src/tokens/accumulate_tests_models.rs`
- `loom/src/status/data/codex_jobs_tests.rs`, `loom/src/host_verify/submit_native_hold_tests.rs`, `loom/src/orchestrator/core/inbox_drain/test_support.rs`
- `loom/src/commands/usage/agy_provider_tests.rs`, `loom/src/commands/usage/native_threads_tests.rs`, `loom/src/commands/usage/agy_contract_tests.rs`
- `loom/src/commands/subagents/wait/native_tests.rs`, `loom/src/commands/subagents/wait/native_contract_tests.rs`, `loom/src/commands/subagents/native_cli_tests.rs`, `loom/src/commands/subagents/render_native_tests.rs`
- `loom/src/commands/stage/human_review_tests.rs`, `loom/src/commands/stage/native_gate_contract_tests.rs`
- `loom/tests/queued_native_wait_contracts.rs`, `loom/tests/test_support/native_thread.rs`, `loom/tests/integration/subagents_dispatch_e2e.rs`, `loom/tests/subagent_owned_wait/native_progress.rs`, `loom/tests/usage_accounting_contracts/support.rs`

Sites at 92a48901c: manifest: `tokens/discover_agy/contract_tests.rs:25`, `tokens/tests_fixture.rs:178`, `status/data/codex_jobs_tests.rs:14`, `host_verify/submit_native_hold_tests.rs:13`, `inbox_drain/test_support.rs:303`, `commands/usage/agy_provider_tests.rs:16`, `native_threads_tests.rs:63`, `commands/usage/agy_contract_tests.rs:20`, `wait/native_tests.rs:67`, `wait/native_contract_tests.rs:22`, `native_cli_tests.rs:140`, `render_native_tests.rs:14`, `human_review_tests.rs:491`, `native_gate_contract_tests.rs:23`, `loom/tests/queued_native_wait_contracts.rs:26`, `test_support/native_thread.rs:10`, `integration/subagents_dispatch_e2e.rs:248`, `subagent_owned_wait/native_progress.rs:16`, `usage_accounting_contracts/support.rs:214`. Unit state: `wait/native_contract_tests.rs` (the literal at line 21 and the helpers `terminal` and others that build one). Usage: `tokens/agy_line/contract_tests.rs:22`, `tokens/agy_line_tests.rs:18`, `tokens/discover_agy/contract_tests.rs:51`, `tokens/discover_agy_tests.rs:17`, `tokens/accumulate_tests_models.rs:253`, `commands/usage/agy_provider_tests.rs:34`, `native_threads_tests.rs:84`, `commands/usage/agy_contract_tests.rs:41`, `loom/tests/usage_accounting_contracts/support.rs:236`. Patterns with `..` that stay: `tokens/agy_line.rs:29`, `commands/subagents/wait/native.rs:143`.

## The edits, exactly

- Every struct literal `NativeManifest { .. }` that lists its fields (no `..base` spread) gains, after its last field: `subagents: false,` and `subagents_off: None,`.
- Every struct literal `NativeUnitState { .. }` without a spread gains `throttle: None,` and `children: Vec::new(),`.
- Every construction of `NativeEvent::Usage { .. }` (an expression, not a pattern) gains `child: None,` after `thought`. A pattern that ends in `..` (`matches!(e, NativeEvent::Usage { .. })`, `let NativeEvent::Usage { model, .. } = ..`) is left alone. A pattern without `..` gains `child: _,` and you report it.
- Nothing else changes in these files: no reformatting, no renamed helper, no new import (`None` and `Vec::new()` need none).

Find every site by text, file by file, with the commands below, and do not rely on the compiler alone: some test files are compiled only on one operating system (`#[cfg(target_os = ...)]`) and the compiler on your machine skips them. After the edits the compiler reports no `E0063 missing fields` in your files.

## Read first

Worker n1's report (the field names) and `loom/src/native_worker/model.rs` after n1.

## Check before reporting

```bash
rg -n "NativeManifest \{|NativeUnitState \{|NativeEvent::Usage \{" loom/src loom/tests --glob '!loom/src/native_worker/**' --glob '!loom/tests/agy_acp_contracts.rs'
cargo check --manifest-path loom/Cargo.toml --tests
cargo test --manifest-path loom/Cargo.toml --lib tokens::
cargo test --manifest-path loom/Cargo.toml --lib commands::usage
```

For each hit of the first command, open the literal and confirm it carries the new fields, a spread, or is a pattern ending in `..`. Compile errors in the files of workers n2, n4 and n5 are expected while they work and are theirs. Confirm that no error names a file you own, and report the commands that could not pass; the main agent runs them after every worker has returned.

## Report

Files changed; every site edited (file:line); lines added (all in tests or test support).
