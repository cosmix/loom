Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# b4-ownership: the contract writer owns its stage beside the stage session

Stage `contract-beside`, worker b4, lane opus (why: security, the freeze admission and the stale-session guards decide who may act on a stage). Builds decision D4 of the stage (ownership for relays) and the callers it reaches. Stage compiled-skeleton builds `pub(crate) fn matches_any_attempt` in `loom/src/stage_service/ownership.rs` (true when the session id equals the stage's session or its `contract_session`): you use it and never add it. Sibling stage contract-freeze owns `loom/src/stage_service/contracts.rs` and switches the freeze submission check to `matches_any_attempt` itself. Estimate 25 minutes. Wave 1, beside b1, b2, b3 and the contract session. Read at commit 62beb743c.

## Corrections to the stage design

- The ownership file is `loom/src/stage_service/ownership.rs`.
- The tree's signature is `session_owns_stage_as(work_dir: &Path, stage_id: &str, session_id: &str, allowed: &[SessionType]) -> Result<()>`. It loads the stage and the session record itself. Keep it. The record-level test is `owns_stage_as(stage, session, stage_id, session_id, allowed) -> bool`. The session type enum is `SessionType` (`Stage`, `Contract`, ...); the design's word "Implementation" names an agent kind.
- The freeze submission check in `contracts.rs` (`handle_freeze_contracts`) is stage contract-freeze's: it moves that check to `matches_any_attempt`. You do not edit `contracts.rs`. You edit `control_block.rs` and `inbox_drain/apply.rs`, as listed below.
- `matches_any_attempt` is built by stage compiled-skeleton: if it is absent from `ownership.rs` at your base, stop and report.
- `daemon/server/client.rs` `authorize_body` needs no edit: it takes the allowed kinds from `self_service::ownership_to_enforce` and calls `session_owns_stage_as`, which reads the session record, so the writer is admitted by the ownership change alone. You verify that with a test.

## Files you own

- `loom/src/stage_service/ownership.rs`
- `loom/src/stage_service/ownership_tests.rs` (stage `compiled-skeleton` created it and declared it at the end of `ownership.rs`; add your tests)
- `loom/src/stage_service/control_block.rs`
- `loom/src/orchestrator/core/inbox_drain/apply.rs` (395 lines at d1f0d20c6, limit 400: `require_owner` only) and `loom/src/orchestrator/core/inbox_drain/tests_matrix.rs`: one test added
- `loom/src/stage_service/control_block_agent_tests.rs`: one test added
- `loom/src/daemon/server/self_service_tests.rs`: `a_contract_session_may_block_its_stage_but_not_dispute` edited
- `loom/src/orchestrator/core/event_handler/freeze_refusal.rs` (346 lines at d1f0d20c6; `refusing_writer` only) and `loom/src/orchestrator/core/event_handler/freeze_refusal_tests.rs`: one test added
- `loom/src/stage_service/dispute_admission.rs` (327 lines; `check_filer` only) and `loom/src/daemon/server/dispute_freeze_refusal_tests.rs`: one test added

Test files that stay out of your hands, with the reason each stays valid (re-derived at 62beb743c by reading each fixture):

| File | Fixture | Why it stays |
|---|---|---|
| `loom/src/daemon/server/contracts_tests.rs` (contract-freeze's) | `fixture` saves a Contract session and `contract_stage(STAGE, &session.id)`, which sets `stage.session` | the writer is admitted by `owns_stage_as` on the Contract term and by `matches_any_attempt` at the freeze submission; both accept either pointer |
| `loom/src/stage_service/contracts_choices_tests.rs` | `fixture` as above | calls `contracts.rs` through the same two checks; passes on either pointer |
| `loom/src/host_verify/tests_freeze.rs` (contract-freeze's) | `over` as above; its freeze job carries the writer's id | `apply_freeze` takes `owns_stage_as(.., &[Contract])` |
| the existing tests of `loom/src/daemon/server/dispute_freeze_refusal_tests.rs`, and `dispute_kinds_tests.rs` | `contract_phase(SessionType::Contract)` sets `stage.session` to the writer | dispute is refused by kind (`DISPUTE_KINDS` = Stage) and stays on `matches_attempt`; nothing in them depends on the Contract term |
| `loom/src/stage_service/control_block_agent_tests.rs` fixture | a Stage-type session as `stage.session` | unchanged; it only gains the new test |

## Files you read only

`loom/src/stage_service/contracts.rs` (contract-freeze's), `loom/src/daemon/server/client.rs` (`authorize_body`), `loom/src/daemon/server/self_service.rs` (`ownership_to_enforce`, `BLOCK_KINDS` = Stage and Contract, `DISPUTE_KINDS` = Stage, `OBSERVE_KINDS` = Stage and Contract), `loom/src/models/stage/units.rs` (`UnitRecord`; created by stage compiled-skeleton, absent at 62beb743c), `loom/src/orchestrator/core/companion.rs` (b1's), `loom/src/host_verify/apply.rs`, `apply_retry.rs`, `loom/src/stage_service/dispute.rs`, `dispute_kinds.rs`, `loom/src/orchestrator/core/crash_handler.rs`.

## Code map (read at 62beb743c)

Stage field: `Stage.unit_record.contract_session: Option<String>` (stage compiled-skeleton, `UnitRecord` flattened into `Stage`; declared `#[serde(default, skip_serializing_if = "Option::is_none")] pub contract_session: Option<String>`). Read `loom/src/models/stage/units.rs` at the stage base for the exact path.

| File | Symbol | Today |
|---|---|---|
| ownership.rs | `matches_attempt(stage, session_id) -> bool` | non-empty id equal to `stage.session`. |
| ownership.rs | `matches_any_attempt` | built by stage compiled-skeleton: true when the id equals `stage.session` or `unit_record.contract_session`; rejects an empty id. Read the exact name at the stage base. |
| ownership.rs | `session_owns_stage_as` | validates both ids, `load_stage`, bails "is not active for stage" unless `matches_attempt`, reads the bounded session file, then bails unless `owns_stage_as`. |
| ownership.rs | `owns_stage_as` | `matches_attempt` and `session.id == session_id` and `session.stage_id == stage_id` and type in `allowed` and status Running. |

Callers, each with what it must keep doing (from `loom map --impact session_owns_stage_as` and `--impact matches_attempt`, 62beb743c):

| Caller | Uses | Must keep / change |
|---|---|---|
| `stage_service/contracts.rs` `admit` (:191) | `session_owns_stage_as(.., &[Contract])` | Admit the stage's running writer only. Unchanged code; passes after the ownership change. |
| `stage_service/contracts.rs` freeze submission (:108, inside the `update_stage` closure of `handle_freeze_contracts`) | `matches_attempt` | NOT YOURS: contract-freeze switches it to `matches_any_attempt`. Until both stages merge, the writer beside a live stage session is refused here. |
| `stage_service/control_block.rs` (:217, block with a session id) | `matches_attempt` | CHANGE to `matches_any_attempt`: `BLOCK_KINDS` admits Contract, so the writer may block its stage. |
| `stage_service/dispute.rs` (:113), `dispute_kinds.rs` (:241) | `matches_attempt` | KEEP: dispute is for the stage session only (`a_contract_session_may_block_its_stage_but_not_dispute`). Do not edit. |
| `orchestrator/core/inbox_drain/apply.rs` `require_owner` (:200) | compares `stage.session` with the relaying session's id itself | CHANGE to `matches_owner`. Every control request of a sandboxed session arrives through this relay and is refused here first: with the writer in `contract_session` its freeze and its block would never reach a handler. Its other callers (`check.rs`, `commit.rs`, `complete.rs`, `worker_control.rs`) stay closed to the writer: the relay matrix refuses those kinds from a Contract session before `require_owner` runs. |
| `host_verify/churn.rs` `update_owned_stage` (:43) | `matches_attempt` | KEEP: only Check and Complete jobs reach it (`apply.rs` `apply_finished`), and neither is ever the writer's. Do not edit. |
| `host_verify/apply.rs` `apply_freeze` (:106), `apply_retry.rs` freeze give-up (:223) | `owns_stage_as(.., &[Contract])` | Keep. They pass through the kind-aware rule below. |
| `host_verify/apply.rs` `completing_session` (:147) and `validate_active_identity` (:234) | `owns_stage_as` / `session_owns_stage_as` with `COMPLETING_SESSION_TYPES` | Keep: completion stays with the stage (and knowledge) session; the writer owns nothing for completion. |
| `orchestrator/core/crash_handler.rs` `crash_applicable` (:29) | `matches_attempt` | KEEP unchanged: a crash of the writer must never transition the stage. Stage contract-liveness routes writer crashes. |
| `daemon/server/client.rs` `authorize_body` (:164) via `self_service` re-export | `session_owns_stage_as` | No edit; behaviour: the writer passes for block and observe, is refused for dispute. |

Read the map again at the stage base before the first edit, anchor by symbol and never by line number, and report any name that moved.

## Pinned signatures

```rust
// loom/src/stage_service/ownership.rs
pub(crate) fn matches_attempt(stage: &Stage, session_id: &str) -> bool;            // unchanged: stage.session only
pub(crate) fn matches_any_attempt(stage: &Stage, session_id: &str) -> bool;        // built by compiled-skeleton: you call it, never define it
pub(crate) fn session_owns_stage_as(work_dir: &Path, stage_id: &str, session_id: &str, allowed: &[SessionType]) -> Result<()>; // unchanged signature
pub(crate) fn matches_owner(stage: &Stage, session: &Session) -> bool;             // new: a Contract record through either pointer, every other kind through stage.session
pub(crate) fn owns_stage_as(stage: &Stage, session: &Session, stage_id: &str, session_id: &str, allowed: &[SessionType]) -> bool; // unchanged signature
```

## Steps

1. `ownership.rs`: confirm `matches_any_attempt` exists (compiled-skeleton). Add nothing for it.
2. `session_owns_stage_as`: replace the `matches_attempt` pre-check with `matches_any_attempt`. The precise kind decision is made in `owns_stage_as` once the session record is read.
3. `owns_stage_as`: replace `matches_attempt(stage, session_id)` by the kind term of the new `matches_owner(stage, session)`: `session.session_type == SessionType::Contract` requires `matches_any_attempt(stage, &session.id)`; every other type requires `matches_attempt(stage, &session.id)`. Stage contract-liveness calls `matches_owner` from the monitor: keep it `pub(crate)` and free of any other test (no status, no stage id). Decision: the Contract term takes either pointer so that fixtures that set the writer as `stage.session` keep owning (contracts_tests.rs, contracts_choices_tests.rs and tests_freeze.rs belong to other stages and are not edited). A Stage-type record never owns through `contract_session`. Add a comment saying the stage invariant is that `session` is a Stage session and `contract_session` a Contract session.
4. `control_block.rs`: swap the call site in the table to `matches_any_attempt`. `inbox_drain/apply.rs`: `require_owner` tests `matches_owner(&stage, record)` instead of comparing `stage.session`; its refusal text and its doc comment name both pointers. Nothing else changes in either file, and `contracts.rs` is not edited.
5. `self_service_tests.rs`, `a_contract_session_may_block_its_stage_but_not_dispute`: keep the name and the three assertions. Change the fixture: the stage keeps a separate Stage session as `stage.session` and `stage.unit_record.contract_session = Some(session.id.clone())` for the Contract session (a local helper beside `active_pair`, which stays as it is for the other tests; save with `save_stage`).
6. A refused freeze of the companion (read at d1f0d20c6; loom files it for the writer, no session relays it). `freeze_refusal.rs` `refusing_writer` takes `stage.session` and keeps it only when its record is a Contract session of the stage, so with the writer in `contract_session` no refusal would ever be filed and the writer would wait. Read the candidate from `stage.unit_record.contract_session`, else `stage.session`; the record test that follows (Contract kind, this stage) stays, so the existing fixtures keep passing. `dispute_admission.rs` `check_filer` compares the kind with the session `stage.session` names: for `DisputeKind::FreezeRefusal` read the filer the same way (`contract_session`, else `session`); every other kind keeps `stage.session`. Update both doc comments. Change nothing after the filing: the verdict retires every agent of the stage (`retire_agents_for_verdict` through `retirable_agents`, which gathers the stage's in-progress records of both kinds) and queues the stage, and the next start launches the stage session and a fresh writer that reads the verdict. `writer_is_quiet` still reads the stage's heartbeat file: stage contract-liveness (l3-heartbeat) switches it to the writer's own.
7. Add the tests below.

## Tests

`ownership_tests.rs` (record-level, no disk; build `Stage` and `Session` values as `contracts_choices_tests.rs` does):
- `writer_owns_as_contract_only`: stage with `session = stage-sess`, `contract_session = writer`; the writer's Running Contract record owns for `&[Contract]`, not for `&[Stage]`. Rejects ownership by id without the kind term.
- `stage_session_never_owns_as_contract`: the stage session's record (type Stage) does not own for `&[Contract]`; a Stage-type record whose id equals `contract_session` owns for no kind. Rejects matching by kind alone and a Stage record admitted through the companion pointer.
- `a_contract_record_on_either_pointer_owns_as_contract`: a Contract record whose id is `stage.session` (serial fixtures) and one whose id is `contract_session` both own for `&[Contract]`. Rejects a Contract term limited to one pointer, which breaks the sibling stages' fixtures.
- `retired_writer_owns_nothing`: `contract_session = None`, `session = stage-sess`; the former writer's record owns for no kind. Rejects ownership that outlives retirement.
- `other_stage_writer_refused`: a writer record of stage B against stage A with `contract_session` equal to its id: refused because `session.stage_id` differs. Rejects skipping the stage-id check.
- `a_stopped_writer_owns_nothing`: the writer's record with status not Running is refused. Rejects dropping the status check.

`self_service_tests.rs`: `a_contract_session_may_block_its_stage_but_not_dispute` (edited, step 5) over the companion slot with a stage session also present. Rejects a block refused as stale and a dispute admitted by the companion pointer.

`control_block_agent_tests.rs`, `a_contract_writer_beside_the_stage_session_may_block`: stage `session = session-blk`, `contract_session = writer`; `handle_agent_block_for_session(.., Some(writer))` blocks the stage; the same call with an unrelated id is refused. Rejects `control_block.rs` staying on `matches_attempt`.

`tests_matrix.rs`, `the_relay_owns_a_companion_writer`: with the file's own fixture, `session` is a Running Stage session and `contract_session` the relaying Contract session: the drain applies its Block; in a second fixture its FreezeContracts is never answered with `is not the active session of stage`. In this worktree the freeze still ends one check later, in `handle_freeze_contracts` (`request belongs to a stale stage session`), which stage contract-freeze switches: assert the absence of the owner refusal and nothing about the outcome, so the test holds before and after both stages merge. A Contract session the stage names nowhere gets the owner refusal for both kinds, and a Dispute of the companion writer is refused by the matrix. Rejects a relay that knows `stage.session` only, and one that admits any Contract record of the stage. `SECTION_5` and its test stay as they are.

`freeze_refusal_tests.rs`, `a_refused_freeze_of_the_companion_writer_is_filed`: stage `session` a Running Stage session, `contract_session` the fixture's writer, a daemon record that names the writer; one tick files one freeze-refusal request and the stage is `NeedsAdjudication`; a record that names the stage session is dropped as stale. Rejects a filer that looks at `stage.session` only.

`dispute_freeze_refusal_tests.rs`, `a_freeze_refusal_is_admitted_for_the_companion_writer`: the same two sessions; `file_freeze_refusal` returns `Filed`; with `contract_session` None it is `Declined`, and a criterion dispute is still admitted for the stage session. Rejects admission by `stage.session` for this kind, and a change of the filer of any other kind.

The freeze admission test (`a_freeze_from_the_writer_beside_a_live_stage_session_is_admitted`) belongs to stage contract-freeze, worker w3-binding: the check it exercises is in `contracts.rs`.

## Checks to run

```bash
cargo check -p loom --tests
cargo test -p loom stage_service::ownership
cargo test -p loom daemon::server::self_service::tests
cargo test -p loom orchestrator::core::inbox_drain
cargo test -p loom freeze_refusal
cargo test -p loom stage_service::control_block
cargo fmt -- --check loom/src/stage_service/ownership.rs loom/src/stage_service/ownership_tests.rs
```

## Traps

- `unit_record.contract_session` exists only after stage compiled-skeleton; if `Stage` lacks the field at your base, stop and report.
- Widening `matches_attempt` itself would let a writer crash transition the stage (`crash_applicable`) and let the writer dispute: both stay on `matches_attempt`.
- `contracts.rs`, `contracts_tests.rs`, `contracts_choices_tests.rs` and `tests_freeze.rs` belong to other stages: never edit them. If one of their tests fails under your ownership change, report the test name and the line that fails.
- `session_owns_stage_as` and `owns_stage_as` take ids from the wire: keep `validate_id` before any path use.
- Must still pass unchanged: `loom/src/relay/tests_matrix.rs`, the existing tests of `loom/src/orchestrator/core/inbox_drain/tests_matrix.rs`, `loom/src/orchestrator/core/inbox_drain/commit_tests.rs` (`a_contract_session_is_refused_by_the_matrix`), and the existing tests of `loom/src/orchestrator/core/event_handler/freeze_refusal_tests.rs` and `loom/src/daemon/server/dispute_freeze_refusal_tests.rs`.
- Never reference `stage.session` as a Contract id in new code: the stage invariant is that `session` is a Stage session only and `contract_session` a Contract session only.

## Report back

Files changed; every caller you left untouched and why (`contracts.rs` freeze check: contract-freeze's); whether any test in the files you do not own failed under the Contract term; any name that moved; anything for plan 5 (knowledge text on the ownership rule); nothing for the doctrine stage.
