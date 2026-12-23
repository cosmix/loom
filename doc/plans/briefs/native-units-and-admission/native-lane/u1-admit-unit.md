Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `native-lane/skeleton-surface.md` first.

# native-lane / u1-admit-unit

Lane: opus (agent loom-senior-software-engineer), about 25 minutes. Wave 1: starts in one message with c1, g2 and r1.

## Goal

Items NL1 and NL2. Fill `admit_unit`, the daemon's admission of one native unit: the checks of `admit_start` that assume no session asked, on brief bytes that may come from any file, and the narrowed provider check (a unit id moves to another provider once every earlier invocation under it ended and released).

## Files you own

- `loom/src/native_worker/admission_unit.rs` (created by the skeleton with `UnitStart` and a stub `admit_unit`)
- `loom/src/native_worker/admission_unit_tests.rs` (created by the skeleton with one doc line)

Read-only: `admission.rs` (worker d1 deletes `admit_start` and the chain from it in wave 2; you only call its private helpers), `admission_brief.rs`, `index.rs`, `store.rs`, `model.rs`, `ids.rs`.

## Read first (at 3d7d3271f; read again at the stage base, anchor by symbol)

- `native_worker/admission.rs`: `admit_start` (the check order you keep), `check_request` (model and effort lists per provider and the two refusal texts), `check_lane`, `check_not_unverified`, `check_unit_provider`, `check_running_unit`, `check_stage_id`, `check_id`, `unreadable`, `AdmissionOutcome`. Your module is a child of `admission`, so it calls the private `super::check_lane`, `super::check_not_unverified`, `super::check_stage_id`, `super::check_id` and `super::unreadable` directly. Do not call `check_request`, `check_unit_provider` or `check_running_unit`: they take `&StartRequest`, which d1 deletes.
- `native_worker/admission_brief.rs`: `canonical_worktree(work_dir, stage)` (made `pub(super)` by the skeleton; reach it as `super::brief::canonical_worktree`).
- `native_worker/index.rs`: `stage_units(work_dir, stage_id)` (every record, newest first, each a `Result`), `unit_state(work_dir, stage_id, unit_id)` (newest invocation of the unit, any provider).
- `native_worker/store.rs`: `create_invocation(work_dir, &NativeManifest, brief: &[u8])` validates ids, size and sha and copies the bytes to `brief.md`.
- `native_worker/model.rs`: `NativeManifest` (keep every field, including the skeleton's `subagents` and `subagents_off`; `v: 1`)
- `native_worker/subagent_gate.rs` (skeleton): `launch_decision(provider) -> SubagentLaunch { on, off_reason }`, `Phase`, `Ownership`, `MAX_BRIEF_BYTES`, `NATIVE_DEADLINE_SECS`; `ids::mint_invocation_id`, `ids::validate_unit_id`; `crate::codex::{CODEX_MODELS, CODEX_EFFORTS}`, `crate::agy::{AGY_MODELS, agy_efforts}`; `crate::utils::sha256_hex`.
- The test fixture to copy: `native_worker/admission_tests.rs` `fx()`, `Fx::end`, `released()` and `agy_fx()` (a temp repo with `.loom/work` and `.worktrees/<stage>`, a `Stage` with `worktree` and `implementers`).

## The change

`admit_unit(work_dir, stage, unit)` runs, in this order, the first failure being the `Err` text and nothing written:

1. `super::check_stage_id(&stage.id)?`; `super::check_id("unit", &unit.unit_id, validate_unit_id)?`; the model and effort against the provider's lists, with the texts of `check_request` (`model '<m>' is not one of <list>`, `effort '<e>' is not one of <list>`). Write this as a private `check_unit_request(unit: &UnitStart) -> Result<(), String>`.
2. `super::check_lane(stage, unit.provider)?`.
3. A private `check_brief(unit)`: `unit.brief.len() as u64 > MAX_BRIEF_BYTES` gives `the brief is longer than <MAX_BRIEF_BYTES> bytes`; non-UTF-8 gives `the brief is not valid UTF-8`; a relative `shown_brief_path` gives `the shown brief path '<path>' is not absolute`. Then `let workspace_root = super::brief::canonical_worktree(work_dir, stage)?;`. The bytes are never compared with a file: they may come from outside the worktree.
4. `super::check_not_unverified(work_dir, &stage.id)?`.
5. `check_unit_provider(work_dir, &stage.id, unit)?`, narrowed (NL2): refuse when a record of another provider under the same unit id is not ended and released, that is, `!(state.phase == Phase::Terminal && state.ownership != Ownership::Held)`. Read records with `index::stage_units(..).into_iter().filter_map(Result::ok)` (check 4 already refused an unreadable stage). Text: `unit '<id>' still runs on provider <p> in stage '<stage>' as <invocation>; it may start on another provider once that invocation ended and released its processes`. Doc comment: a unit id runs on one provider at a time; D4.7 moves a unit to another provider only after its own attempt ended.
6. `check_running_unit(work_dir, &stage.id, unit, &sha)` where `sha = sha256_hex(&unit.brief)`: the newest record (`index::unit_state`, error through `super::unreadable`); none, or Terminal with ownership not Held, gives `Ok(None)`; equal `brief_sha256`, `model`, `effort` and `provider` gives `Ok(Some(invocation_id))` (the daemon retrying after a restart); Terminal and Held gives `unit <id> ended as <invocation> and still holds its processes; admit it again once ownership is released`; anything else gives `unit <id> is already running as <invocation> with a different request`.
7. Read the subagent launch decision, then build the manifest. The line, exactly (stage `native-subagents` checks for it with a wiring pattern that greps `subagent_gate::launch_decision` in this file):

```rust
let launch = crate::native_worker::subagent_gate::launch_decision(unit.provider);
```

   In your worktree `launch_decision` is the skeleton's stub: it answers off, `SubagentLaunch { on: false, off_reason: Some("no probe yet") }`; stage `native-subagents` fills it. Do not branch on its answer: write it into the manifest as it comes. Build `NativeManifest { v: 1, stage_id, unit_id, invocation_id: mint_invocation_id()..., owner_session_id: unit.owner_session_id.clone(), workspace_root, brief_path: unit.shown_brief_path.clone(), brief_sha256: sha, model, effort, deadline_secs: NATIVE_DEADLINE_SECS, created_at: Utc::now(), provider, subagents: launch.on, subagents_off: launch.off_reason }` (the last two fields are the skeleton's, read at the stage base) and call `store::create_invocation(work_dir, &manifest, &unit.brief)`, mapping the error with `super::unreadable(&stage.id, &error)`. Return `AdmissionOutcome::Admitted { invocation_id }`, or `AlreadyAdmitted` from step 6.

The daemon stores an `Err` text on the queue entry and the stage session reads it as `- <id>: cannot start: <text>`, so each text is one line that says what is wrong without the surrounding code.

There is no capacity check: the lane holds no count. Whether a unit starts is the unit queue's decision (common.md AD2), and no provider has a count bound by default. Keep every function under 50 lines and the file under 400. Module doc: NL1 and NL2, the lock the caller holds (copy the skeleton's doc of `admit_unit`).

## Tests (in `admission_unit_tests.rs`)

Copy the fixture of `admission_tests.rs` (`fx`, `agy_fx` or a fixture taking implementers, `end`, `released`). The fixture also holds `crate::user_config::redirect_user_config(<temp dir>.join("config.toml"))` for the whole test, so what the gate reads and records stays under the temp dir. A helper `unit(id, provider, model, effort, brief: &[u8])` builds a `UnitStart` whose `shown_brief_path` is `/attempts/<id>.md` style absolute path under the temp dir and `owner_session_id` `"session-lead"`.

- `a_brief_from_outside_the_worktree_is_admitted`: bytes written nowhere in the worktree; `Admitted`; `brief.md` of the record equals the bytes. Rejects an admission that still reads or contains the brief path.
- `a_unit_admitted_while_the_gate_answers_off_records_the_reason`: under the fixture's redirect, call `launch_decision(Provider::Codex)` in the test and compare the manifest's `subagents` with its `on` and `subagents_off` with its `off_reason`. Never compare with a literal reason: stage `native-subagents` changes what the gate answers. Rejects an `admit_unit` that ignores the gate or writes fixed values.
- `the_manifest_records_the_unit`: `workspace_root` is the canonical worktree, `brief_path` the shown path, `brief_sha256` the bytes' sha, `owner_session_id` the given one, model, effort and provider as given.
- `an_identical_unit_is_already_admitted_and_a_changed_one_refused`: same `UnitStart` twice gives the same id; another model while running is refused naming the invocation; one record exists.
- `a_unit_failed_and_released_on_codex_is_admitted_on_agy`: stage licensing Codex and agy; admit on Codex, end it `Failed` and release; the same id on agy (`gemini-helium`, `high`) is `Admitted` with a new invocation. Rejects the unnarrowed check.
- `a_unit_still_running_on_another_provider_is_refused` and `a_unit_ended_but_held_on_another_provider_is_refused`: the text contains `still runs on provider codex`; no second record.
- `a_unit_ended_and_released_climbs_on_its_own_provider`: Codex terra, end Failed and release, Codex sol is `Admitted`.
- `a_held_unit_on_its_own_provider_is_refused_until_released`: text contains `still holds its processes`.
- `invalid_ids_are_refused`: unit `a/b`, a stage id with a slash; nothing written.
- `models_and_efforts_are_judged_by_the_provider`: a Codex model on agy and `xhigh` on `gemini-4-carbon` are refused (copy the cases of `each_provider_needs_its_own_lane` and `models_and_efforts_are_judged_by_the_provider` in `admission_tests.rs`).
- `an_unlicensed_lane_is_refused`: text `does not license the agy lane`.
- `an_unverified_stage_is_refused`: copy `unverified_stage_blocks_start`.
- `an_oversized_non_utf8_or_relative_brief_is_refused`: three cases, nothing written.
- `seven_units_of_one_stage_are_admitted`: rejects a count of native workers per stage in the lane.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib native_worker::admission::unit
rustfmt --edition 2021 --check loom/src/native_worker/admission_unit.rs loom/src/native_worker/admission_unit_tests.rs
wc -l loom/src/native_worker/admission_unit.rs
```

## Traps

- Do not edit `admission.rs`: d1 owns it in wave 2 and keeps the helpers you call (`check_lane`, `check_not_unverified`, `check_stage_id`, `check_id`, `unreadable`).
- `index::unit_state` returns the newest invocation of any provider; the provider check must run first.
- `check_not_unverified` refuses a stage with any unverified record, so the provider check never sees `Ownership::Unverified`.

## Report

Files changed with line counts; the commands above and their results; production lines added (expected about 130); any refusal text you changed and why.
