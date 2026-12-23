# native-skeleton / n2-native-literals

Lane: agy helium, effort high; common.md rule 13 binds you.

Read `doc/plans/briefs/native-units-and-admission/common.md` (rule 10, SK1 to SK8), `queue-skeleton/shared-types.md` and `queue-skeleton/merge-list.md` first. The merge list's settlements S1 to S9 bind you. Statements about the tree were read at 62beb743c: read each file again at your stage base and anchor every edit by symbol name or a sentinel for `rg -F`, never by line number. A declaration that does not compile against the base is reported, never bent.

## Goal

The literal construction sites under `loom/src/native_worker/` that worker n1's new fields break (merge list: n2). A floor-lane mechanical job: every site is listed; no choice is open.

## Files you own

`loom/src/native_worker/`: `gate_tests.rs`, `runner_recover_contract_tests.rs`, `runner_recover_tests.rs`, `runner_repair_tests.rs`, `runner_tests.rs`, `runner_chain_tests.rs`, `chain_contract_tests.rs`, `handoff_contract_tests.rs`, `ingress_contract_tests.rs`, `provider_contract_tests.rs`, `store_tests.rs`, `store_contract_tests.rs`, `core_contract_tests.rs`, `index_tests_jobs.rs`, `testkit/mod.rs`, `testkit/seed.rs`, `supervisor/control_tests.rs`, `supervisor/claim_tests.rs`, `supervisor/lifecycle_tests.rs`.

Sites at 92a48901c (file:line of the literal's first line): manifest: `gate_tests.rs:12`, `runner_recover_contract_tests.rs:20`, `testkit/seed.rs:10`, `testkit/mod.rs:61`, `handoff_contract_tests.rs:47`, `ingress_contract_tests.rs:249`, `provider_contract_tests.rs:162`, `supervisor/control_tests.rs:14`, `supervisor/claim_tests.rs:16`, `supervisor/lifecycle_tests.rs:95`, `store_tests.rs:11`, `chain_contract_tests.rs:83`, `runner_chain_tests.rs:20`, `runner_recover_tests.rs:17`, `runner_repair_tests.rs:97`, `store_contract_tests.rs:17`, `core_contract_tests.rs:28`, `runner_tests.rs:70` and `:328`. Unit state (functions returning one; edit the literal inside when there is one): `runner_tests.rs` (`state`, `tick_until_settled`, `unit_b`), `runner_repair_tests.rs` (`folded`), `chain_contract_tests.rs` (`state`), `runner_chain_tests.rs` (four helpers). Usage: `index_tests_jobs.rs:60`.

## The edits, exactly

- Every struct literal `NativeManifest { .. }` that lists its fields (no `..base` spread) gains, after its last field: `subagents: false,` and `subagents_off: None,`.
- Every struct literal `NativeUnitState { .. }` without a spread gains `throttle: None,` and `children: Vec::new(),`.
- Every construction of `NativeEvent::Usage { .. }` (an expression, not a pattern) gains `child: None,` after `thought`. A pattern that ends in `..` (`matches!(e, NativeEvent::Usage { .. })`, `let NativeEvent::Usage { model, .. } = ..`) is left alone. A pattern without `..` gains `child: _,` and you report it.
- Nothing else changes in these files: no reformatting, no renamed helper, no new import (`None` and `Vec::new()` need none).

Find every site by text, file by file, with the commands below, and do not rely on the compiler alone: some test files are compiled only on one operating system (`#[cfg(target_os = ...)]`) and the compiler on your machine skips them. After the edits the compiler reports no `E0063 missing fields` in your files.

## Read first

Worker n1's report (the field names) and `loom/src/native_worker/model.rs` after n1. The rules of `queue-skeleton/merge-list.md` do not change anything else here.

## Check before reporting

```bash
rg -n "NativeManifest \{|NativeUnitState \{|NativeEvent::Usage \{" loom/src/native_worker --glob '!model*.rs' --glob '!index_fold.rs' --glob '!index_jobs.rs' --glob '!index_tests.rs'
cargo check --manifest-path loom/Cargo.toml --tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::store
```

For each hit of the first command, open the literal and confirm it carries the new fields or a spread. The second command compiles the crate's tests; errors in files of workers n3, n4 and n5 are expected while they work and are theirs. Confirm that no error names a file you own, and report the commands that could not pass; the main agent runs them after every worker has returned.

## Traps

- `runner_chain_tests.rs` and `chain_contract_tests.rs` are deleted later by stage `native-lane`; edit them anyway, the tree must compile now.

## Report

Files changed; every site edited (file:line); any pattern that needed `child: _`; lines added (no lines outside tests are expected besides `testkit/`, which is test support).
