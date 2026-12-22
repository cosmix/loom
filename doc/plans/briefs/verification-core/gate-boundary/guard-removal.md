# gate-boundary / guard-removal: delete `subagent-verify-guard`

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.2 is yours). Every statement here about the tree was read at commit 3d7d3271f; read each named range again at the stage base (`loom map --outline <file>`, then the range) before editing, and anchor by symbol. This stage depends on no other stage of the plan and runs beside the skeleton, the adapter stages and `review-coverage`; none shares a file with you. A name you do not find: stop and report the name you found.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

## Files you own

- `loom/src/hooks/guard/verify/mod.rs`
- `loom/src/hooks/guard/verify/matchers/mod.rs`
- `loom/src/hooks/guard/verify/matchers/cargo.rs`
- `loom/src/hooks/guard/verify/matchers/go.rs`
- `loom/src/hooks/guard/verify/matchers/node.rs`
- `loom/src/hooks/guard/verify/matchers/runners.rs`
- `loom/src/hooks/guard/verify/matchers/tests.rs`
- `loom/src/hooks/guard/verify/subagent_verify/mod.rs`
- `loom/src/hooks/guard/verify/subagent_verify/tests.rs`
- `loom/src/hooks/guard/mod.rs`
- `loom/src/hooks/guard/registry.rs`
- `loom/src/hooks/guard/registry/interest.rs`
- `loom/src/fs/permissions/hooks/config.rs`
- `loom/src/fs/permissions/codex_hooks.rs`
- `loom/src/fs/permissions/tests/hooks_tests.rs`
- `loom/src/fs/permissions/codex_hooks_tests.rs`
- `loom/src/orchestrator/signals/tests_doctrine.rs`
- `loom/tests/integration/mod.rs`
- `loom/tests/integration/hooks_subagent_verify_guard.rs`
- `loom/tests/integration/hooks_subagent_verify_guard_cases.rs`
- `loom/tests/integration/hooks_subagent_verify_guard_carveout.rs`
- `loom/tests/integration/hooks_subagent_verify_guard_main.rs`
- `loom/tests/hook_false_positive_contracts.rs`
- `loom/tests/hook_false_positive_contracts/support.rs`
- `loom/tests/gate_dedup_contracts.rs`
- `loom/tests/gate_dedup_contracts/support.rs`
- `loom-hooks/tests/subagent-gate-payload.sh`
- `loom-hooks/tests/common-block-ledger.sh`
- `loom/maintainability-baseline.txt` (one row)

No other file. Never edit a frozen contract file of this stage (the stage signal lists them).

The stage's frozen contract file is `loom/src/fs/permissions/codex_hooks/gate_boundary_contract_tests.rs`. The contract session declares it with the plain line `#[cfg(test)] mod gate_boundary_contract_tests;` in `loom/src/fs/permissions/codex_hooks.rs`, your file: keep that line.

## Why

D2.2 (g): with `loom test` (stage `worker-tests`, which runs after this one) every worker runs its tests through the daemon, and the guard that blocked worker test runs by program name goes. The plan installs nothing between its stages, so the order of the two merges changes nothing a session sees. Settled in common.md (rules 2 and 3): this stage deletes the guard, both registrations and the tests that drive it, and removes the tie between the doctrine pin test and the guard's denial text, nothing else in the doctrine tests.

## Edits (line numbers at 3d7d3271f; find each by its text at the stage base)

1. Delete (the main agent stages the deletions) the whole directory `loom/src/hooks/guard/verify/` (9 files, 571 production and 775 test lines at 3d7d3271f) and the four `loom/tests/integration/hooks_subagent_verify_guard*.rs` files (1,135 lines). Delete the row `function tests/integration/hooks_subagent_verify_guard.rs run_hook_in_tree 51` from `loom/maintainability-baseline.txt` and touch no other row: the maintainability test fails on a row whose function no longer exists (`loom/tests/maintainability/baseline.rs`, "stale entry"). Then run `cargo test --manifest-path loom/Cargo.toml --test maintainability`.
2. `hooks/guard/mod.rs`: the line `pub(crate) mod verify;`.
3. `hooks/guard/registry.rs`: `verify` from the `use super::{...}` list and `verify::GUARDS,` from `GROUPS`; the array length `7` becomes `6`.
4. `hooks/guard/registry/interest.rs`: the `use ...VERIFY_PROGRAMS` line, the doc bullet `- \`subagent-verify-guard\`: ...`, the `INTERESTS` row for it, and in the test `extra_words_block_only_their_own_guard` the two `assert!`s naming it.
5. `fs/permissions/hooks/config.rs`: `("Bash", Loom("hook run subagent-verify-guard")),` from `PRE_TOOL_HOOKS`. `fs/permissions/codex_hooks.rs`: `Handler::Loom("hook run subagent-verify-guard"),` from `BASH_HOOKS`.
6. `fs/permissions/tests/hooks_tests.rs` `test_hooks_config_structure`: the guard's row of `expected_prefix`; `assert_eq!(pre_tool.len(), 42)` becomes 41 (read the current count at the stage base and subtract one: the knowledge entry "Registering a New Global PreToolUse Hook Has a Fourth Site" names this count as the site people miss). `fs/permissions/codex_hooks_tests.rs`: `guard("subagent-verify-guard"),` from `expected_bash_handlers` and its doc "The seven Bash handlers" becomes "six"; keep `"subagent-verify-guard"` in the input list of `the_script_registrations_of_the_ported_guards_are_replaced` (it now proves an obsolete loom-owned registration is removed on reinstall).
7. `orchestrator/signals/tests_doctrine.rs`: the `use crate::hooks::guard::verify::subagent_verify::SUBAGENT_VERIFY_MESSAGE;` line, the tuple `("loom hook run subagent-verify-guard", SUBAGENT_VERIFY_MESSAGE)` in `block_a_agrees_across_every_surface`, and the two module-doc lines naming its stderr. Nothing else in that file; leave `tests_doctrine_blocks.rs` and `tests_doctrine/verify_guidance.rs` (their text naming the guard is the doctrine stage's).
8. `loom/tests/integration/mod.rs`: `pub mod hooks_subagent_verify_guard;`. If `helpers::write_guard_shim` then has no caller in that target and the compiler warns, report it; do not delete helpers other targets include.
9. `loom/tests/hook_false_positive_contracts.rs` (frozen): delete `subagent_cargo_check_is_allowed`; `LEDGER_CASES` loses the guard's row (`[...; 6]` to `5`); the `"subagent-verify-guard" => SUBAGENT` arm in `ledger_cases` (if `agent` then is always `Agent::Plain`, keep the field and set it directly; if `SUBAGENT` loses its last use, remove it); the doc sentence "subagent-verify-guard runs as a subagent, every other guard as the main agent"; the `assert_report_line` for `subagent-verify-guard/subagent-verify`. `hook_false_positive_contracts/support.rs`: `"subagent-verify-guard",` from `GUARDS` (`5` to `4`).
10. `loom/tests/gate_dedup_contracts.rs` (frozen): delete `guard_blocks_main_agent_full_vitest_run` and the words "and the main-agent guard" from the module doc. `gate_dedup_contracts/support.rs`: delete `temp_dir_no_claude`, `install_guard`, `write_standard_stage` and `run_guard_as_main` when nothing else uses them (search the target first), any import or helper that then has no use (`write_executable`, `Stdio`, `Write`), and the doc line naming the guard.
11. `loom-hooks/tests/subagent-gate-payload.sh`: delete cases (d), (e), (j), the second half of (g) (`INPUT_G_VERIFY`) and `TEST_COMMAND`; rewrite the header sentence "(and its subagent-verify-guard mirror, case (e))" out and "Mirrored across both hooks" to name commit-filter alone. `loom-hooks/tests/common-block-ledger.sh`: the ledger case at line 116 records the strings `subagent-verify-guard subagent-verify`; replace them with `commit-filter no-git-commit` and the subject `"git commit -qm x"` (the test is about the ledger's `role` field, which stays).

## What `loom hook run subagent-verify-guard` does afterwards

An installed Claude settings file or Codex `hooks.json` written before the reinstall still calls it. `hooks/guard/entry.rs` `run` answers an unknown name with exit 0 and the stderr line `loom hook run: unknown hook "subagent-verify-guard"; allowing the call`, reading no stdin (test `an_unknown_name_allows_and_says_so`, `hooks/guard/tests/entry.rs`). Exit 0 allows the call; no edit is needed. The next `loom install` removes the registration (loom-owned handlers are replaced whole, `fs/permissions/hooks/ownership.rs` `remove_owned`).

## Check

`rg -n 'subagent-verify-guard|VERIFY_PROGRAMS|SUBAGENT_VERIFY_MESSAGE|subagent_verify' loom/src loom/tests loom-hooks -g '!loom/src/orchestrator/signals/**' -g '!loom/tests/fixtures/**' -g '!loom/src/fs/permissions/codex_hooks_tests.rs' -g '!loom/src/fs/permissions/codex_hooks/**'` prints nothing. The knowledge fixtures under `loom/tests/fixtures/signal_replay/knowledge/` mention `subagent-verify-guard.sh` as replayed data; leave them.

## Compile and test

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard
cargo test --manifest-path loom/Cargo.toml --lib fs::permissions
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine
cargo test --manifest-path loom/Cargo.toml --test hook_false_positive_contracts
cargo test --manifest-path loom/Cargo.toml --test gate_dedup_contracts
bash loom-hooks/tests/subagent-gate-payload.sh && bash loom-hooks/tests/common-block-ledger.sh
rustfmt --edition 2021 <each .rs file you edited>
```

Run your tests once you are confident; never the whole suite.

## Report

Files changed, lines added and deleted (production and test apart), every assumption, every name you found different from this brief, any sentence of doctrine your change makes false (file and an `rg -F` sentinel), and anything unresolved.
