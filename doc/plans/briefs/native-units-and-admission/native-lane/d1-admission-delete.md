Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `native-lane/skeleton-surface.md` first.

# native-lane / d1-admission-delete

Lane: codex terra, effort high; common.md rule 13 binds you (deletions and mechanical test ports), about 25 minutes. Wave 2: spawned when u1, c1, g2 and r1 have returned. At that point no production code calls `admit_start` (g2 rewired the daemon arm) and `admit_unit` has its body (u1). Your tree compiles alone: you remove the chain's users in the admission files; m1 deletes the items in wave 3.

## Goal

Item NL3, the admission side. `admit_start`, `StartRequest`, `refuse_held_unit` and the `--after` chain admission go (the fixed cap of six and `check_capacity` are already gone from the tree). The tests that pinned them go or move to `admit_unit` and `read_worktree_brief`.

## Files you own

- `loom/src/native_worker/admission.rs`
- `loom/src/native_worker/admission_chain.rs` (deleted, 156 lines)
- `loom/src/native_worker/admission_control.rs`
- `loom/src/native_worker/admission_tests.rs`
- `loom/src/native_worker/ingress_contract_tests.rs`, `provider_contract_tests.rs` (frozen contract files of earlier plans; your edits are expected integrity events)
- `loom/src/native_worker/chain_contract_tests.rs` (deleted, 321 lines)
- `loom/src/unit_claims/contract_tests.rs` (a frozen contract file of an earlier plan; the edit of step 5 only, an expected integrity event)
- `loom/src/native_worker/mod.rs` (the `#[cfg(test)] mod chain_contract_tests;` pair only; the plan moves this line here)

Read-only: `admission_unit.rs` (u1), `admission_brief.rs` (the skeleton gave it `read_worktree_brief`), `unit_admission_contract_tests.rs` (frozen).

## The change (read each file again at the stage base; anchor by symbol)

1. `admission.rs`: delete `mod chain` with its `#[path]`, `pub use chain::unit_list;`, `StartRequest`, `admit_start`, `check_request`, `check_unit_provider`, `check_running_unit` and `create_record`, and every import they alone used (`Predecessor`, `mint_invocation_id`, `NativeManifest`, `NATIVE_DEADLINE_SECS`, the model lists, `Utc`, `PathBuf`, `UnitSpec`, `waits_for`, `UnitClaims`, `single_line` as the compiler shows). Plan 3 leaves `refuse_held_unit` with its test file `loom/src/native_worker/admission_held_tests.rs`: delete the file and its `mod` line with the function (a held entry is never placed, so nothing admits it; the plan's acceptance checks the file is gone). `refuse_held_unit` is in `admission.rs`, called from `admit_start`; its private helpers `started_units`, `unreadable_claims` and `first_failure` go with it. `loom/src/unit_claims/contract_tests.rs` imports it too: step 5. Keep `AdmissionOutcome`, `check_lane`, `check_not_unverified`, `check_stage_id`, `check_id`, `unreadable` (u1's module calls them) and the module lines and re-exports of `brief`, `control`, `unit`. Module doc: `Daemon-side admission of native units (admit_unit, NL1) and of stage-session message and cancel commands. Runs on the poll thread with the stage admission lock held; nothing in a request is trusted.`
2. Delete `admission_chain.rs`.
3. `admission_control.rs`: delete `use super::chain;` and the `if state.phase == Phase::Queued { return Err(chain::queued_message_refusal(&state)); }` block in `accept_message`.
4. `mod.rs`: delete the `#[cfg(test)]` and `mod chain_contract_tests;` lines; delete `chain_contract_tests.rs`.
5. `loom/src/unit_claims/contract_tests.rs`: delete the import of `refuse_held_unit`, the helper `Fixture::start`, the test `held_native_unit_refused_released_admitted` with its doc comment, and any import or constant the compiler then reports unused; in the module doc drop `the refusal of a held unit`. Every other test stays byte for byte. What replaces the test: a held entry is never placed (`a_held_entry_is_not_placed` of stage `dispatch`), and the spawn guard admits only what the queue admitted (stage `claude-units`).

## Tests

- Every fixture that calls `admit_unit` (`admission_tests.rs`, `ingress_contract_tests.rs`, `provider_contract_tests.rs`) holds `crate::user_config::redirect_user_config(<temp dir>.join("config.toml"))` for the whole test, so what the gate reads and records stays under the temp dir.
- `admission_tests.rs` (the module doc: `Tests of the shared admission checks through admit_unit, of read_worktree_brief, and of accept_message and accept_cancel.`): the fixture keeps its layout; `Fx::admitted(unit)` creates a record through `admit_unit` with a `UnitStart` (Codex, `gpt-6.1-terra`, `xhigh`, the brief bytes, an absolute shown path, owner `session-lead`). Delete every test of a check u1 covers or of the chain: `repeated_start_returns_same_invocation_and_changed_request_is_refused`, `unchained_starts_beyond_six_are_all_admitted`, `check_order_first_failure_wins`, `invalid_unit_id_is_refused`, `stage_without_codex_is_refused`, `admitted_manifest_names_the_canonical_worktree`, `unverified_stage_blocks_start`, the helpers `chained`, `admitted_queued`, `phase_of`, and every test from `start_after_unknown_unit_is_refused` to `cancel_of_queued_unit_writes_cancel_file`, `each_provider_needs_its_own_lane`, `models_and_efforts_are_judged_by_the_provider`, `agy_start_keeps_a_non_default_pair`, `a_unit_id_belongs_to_one_provider_running_or_ended`, `an_identical_agy_request_returns_the_existing_invocation`, `a_chained_agy_start_after_codex_names_the_predecessor_provider`, `an_after_selector_is_judged_by_the_daemon_alone`, `wrong_provider_message_to_a_queued_unit_names_the_provider`. Port the brief tests to `read_worktree_brief(work_dir, stage, path, sha)`, same names and assertions: `brief_outside_worktree_or_relative_is_refused`, `brief_symlink_is_refused`, `symlinked_parent_directory_is_refused`, `hard_linked_brief_is_refused`, `oversized_brief_is_refused`, `non_utf8_brief_is_refused`, `wrong_sha_is_refused`, and add `a_contained_brief_is_read_with_the_canonical_worktree`. Port `admission_accepts_every_loom_stage_id_shape` to `admit_unit`. Keep the message and cancel tests, their records made by `Fx::admitted`.
- `ingress_contract_tests.rs`: `repeated_start_returns_same_invocation` and `changed_request_for_running_unit_is_refused` call `admit_unit` (same assertions); `a_seventh_worker_is_admitted` calls `admit_unit` through the same fixture; `brief_outside_worktree_is_refused` and `brief_symlink_is_refused` call `read_worktree_brief` and assert no record exists; doc line 2 becomes `admission (idempotence, conflict, brief containment)`. Names unchanged.
- `provider_contract_tests.rs`: the fixture builds `UnitStart`; `admission_requires_the_agy_lane` calls `admit_unit`; `unit_id_keeps_its_provider` keeps its first half with the text `still runs on provider codex` and loses the chained half; `codex_record_bytes_have_no_provider_key` loses the `Queued` event and creates both records with `create_invocation`. Doc line 3 becomes `a unit id runs on one provider at a time`. Names unchanged.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::admission
cargo test --manifest-path loom/Cargo.toml --lib native_worker::ingress_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::provider_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib native_worker::unit_admission_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib unit_claims::contract_tests
rg -n "admit_start|StartRequest|check_capacity|admission_chain|refuse_held_unit" loom/src
wc -l loom/src/native_worker/admission.rs
```

The `rg` prints nothing except, possibly, the unrelated `plan_session::bridge::StartRequest` and `plan_session::bridge::gate::check_capacity`: name what remains.

## Traps

- `StartRequest` also names a type of `plan_session::bridge`; leave it alone.
- Keep the helpers u1 calls; a deleted one breaks `admission_unit.rs`.
- No compatibility code: a record written by a chain before this merge is not read specially.

## Report

Files changed with line counts; the commands above and their results; production lines deleted (expected about 200 in `admission.rs` and `admission_control.rs`, plus 156 for `admission_chain.rs`) and added (about 5).
