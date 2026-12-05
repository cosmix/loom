# codex-lane / chain: queued native units that the daemon starts or cancels

Read `doc/plans/briefs/stage-throughput/common.md` first (decision D7). Paths below are relative
to `loom/`. Line numbers are advisory: locate each symbol with `loom map --outline <file>`
before editing.

## Goal

`loom subagents start --provider codex ... --after codex:<unit>` admits a unit as queued. The
daemon's native runner starts it when every predecessor ended in success and a slot of the
six-unit cap is free, and cancels it, naming the predecessor, when a predecessor failed, timed
out, was cancelled or ended unproven. A queued unit never creates a boundary until it is
dequeued. This worker owns the record model, the store, admission, the runner and the daemon's
worker-control ingress. The `handoff` worker owns `src/native_worker/machine/**` and
`src/native_worker/supervisor/**`; the `cli-and-watch` worker owns the CLI, the watch and the
views.

## Shared surface (pinned; `cli-and-watch` codes against exactly this)

Do step 1 first and alone: `cli-and-watch` cannot compile until these exist.

```rust
// src/native_worker/ids.rs
/// Most queued (chained, not yet started) workers one stage holds.
pub const MAX_QUEUED_PER_STAGE: usize = 32;
/// Most `--after` predecessors one start names.
pub const MAX_PREDECESSORS: usize = 8;

// src/native_worker/model.rs (also re-export both constants in the `pub use super::ids::{..}` list)
pub enum Phase { Queued, Admitted, Starting, Running, Finalizing, Terminal } // Queued first: lowest in Ord

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Predecessor {
    pub unit_id: String,
    pub invocation_id: String,
}

// new NativeEvent variants
Queued { after: Vec<Predecessor> }, // daemon; second record of a chained invocation
Dequeued,                           // daemon; once, just before the supervisor spawn

// new NativeUnitState fields
pub after: Vec<Predecessor>,        // empty for an unchained unit
pub startable_since: DateTime<Utc>, // manifest.created_at, or the `at` of the Dequeued record

// src/native_worker/store.rs
pub fn create_queued_invocation(
    work_dir: &Path,
    manifest: &NativeManifest,
    brief: &[u8],
    after: &[Predecessor],
) -> Result<PathBuf, StoreError>;

// src/native_worker/admission.rs: StartRequest gains (unit ids, no `codex:` prefix)
pub after: Vec<String>,

// src/relay/payload.rs: WorkerControlPayload::Start gains
#[serde(default, skip_serializing_if = "Vec::is_empty")]
after: Vec<String>,
```

`NativeManifest` does not change: the predecessors live in the `Queued` event, so the 29
manifest literals across the tree stay as they are.

Pinned texts (tests and `cli-and-watch` match them):

| Where | Text |
| --- | --- |
| ledger note, queued start | `native worker {unit} queued as {invocation} after codex:{a}, codex:{b}` |
| Terminal reason, predecessor ended | `predecessor codex:{unit} ({invocation}) ended {outcome}: {reason}` (`{outcome}` snake_case: `failed`, `cancelled`, `timed_out`, `unknown`; `{reason}` the predecessor's `outcome_reason`, else `no reason recorded`) |
| Terminal reason, success unproven | `predecessor codex:{unit} ({invocation}) succeeded but its processes were not proven stopped` |
| Terminal reason, record gone | `predecessor codex:{unit} ({invocation}) has no record in this stage` |
| Terminal reason, cancel file | `cancelled while queued: {reason}` |
| Terminal reason, daemon stop | `daemon stopped while the unit was queued` |
| refusal, unknown unit | `--after codex:{u} names a unit never admitted in stage '{stage}'` |
| refusal, other owner | `--after codex:{u} was admitted by another session` |
| refusal, ended | `--after codex:{u} ({inv}) already ended {outcome}; a unit queued after it could never start` |
| refusal, self | `--after codex:{u} names the unit being started` |
| refusal, duplicate | `--after codex:{u} is given twice` |
| refusal, count | `at most 8 --after predecessors may be named` (interpolate `MAX_PREDECESSORS`) |
| refusal, queue full | `stage '{stage}' already has 32 queued native Codex workers; wait for one to start or cancel one` |
| refusal, message to queued | `codex:{unit} ({invocation}) is queued after codex:{a}, codex:{b}; message it once it starts` |

## Files owned

New:
- `src/native_worker/index_fold.rs` (fold moved out of `index.rs`)
- `src/native_worker/admission_chain.rs` (declared from `admission.rs` with `#[path]`, like `admission_brief.rs`)
- `src/native_worker/runner_chain.rs` (declared from `runner.rs` with `#[path]`, like `runner_recover.rs`)
- `src/native_worker/runner_chain_tests.rs`

Changed:
- `src/native_worker/ids.rs`, `src/native_worker/ids_tests.rs`
- `src/native_worker/model.rs`, `src/native_worker/model_tests.rs`
- `src/native_worker/index.rs`, `src/native_worker/index_tests.rs`
- `src/native_worker/index_jobs.rs`, `src/native_worker/index_tests_jobs.rs`
- `src/native_worker/store.rs`, `src/native_worker/store_tests.rs`
- `src/native_worker/admission.rs`, `src/native_worker/admission_tests.rs`
- `src/native_worker/ingress_contract_tests.rs` (only `after: Vec::new()` in its `StartRequest` literal)
- `src/native_worker/runner.rs`, `src/native_worker/runner_recover.rs`, `src/native_worker/runner_tests.rs`
- `src/relay/payload.rs`, `src/relay/payload_tests.rs`
- `src/orchestrator/core/inbox_drain/worker_control.rs`, `src/orchestrator/core/inbox_drain/worker_control_tests.rs`

Read-only: `src/native_worker/supervisor/**`, `src/native_worker/machine/**` (owned by `handoff`),
`src/native_worker/runner_recover_contract_tests.rs`, `src/native_worker/testkit/**`,
`src/commands/subagents/**`, `src/models/stage/**`, `src/fs/stage_admission.rs`. Frozen
contract file, written by the contract session with its plain `mod` line in `src/native_worker/mod.rs`
(`doc/plans/briefs/stage-throughput/codex-lane/contracts.md` items 1 to 6 list what it asserts):
`src/native_worker/chain_contract_tests.rs`. It compiles against `Predecessor`, `Phase::Queued`,
`NativeEvent::{Queued, Dequeued}`, `store::create_queued_invocation`, `StartRequest::after` and
`NativeUnitState::after` exactly as pinned above, all `pub`; the integration contract
`tests/queued_native_wait_contracts.rs` (frozen too; the `cli-and-watch` brief covers it) imports
`create_queued_invocation` and `Predecessor` from the `loom` crate, so they must stay `pub` in `pub` modules.

## Changes

### 1. Shared types (do this first)

- `ids.rs:7-36`: add the two constants above beside `MAX_ACTIVE_PER_STAGE`.
- `model.rs:32-40`: insert `Queued` as the first `Phase` variant. `Phase` derives `Ord` and the
  fold takes `max`, so `Queued` must sort lowest.
- `model.rs:86-130`: add `Queued { after: Vec<Predecessor> }` and `Dequeued`. Add `Predecessor`
  next to `CancelRequest`. Neither new variant is a settlement event (`is_settlement` stays).
- `model.rs:235-247`: add `after` and `startable_since` to `NativeUnitState`.
- `admission.rs:36-44`: add `after` to `StartRequest`; `payload.rs:239-246`: add `after` to
  `Start` with the serde attributes above, so a start without `--after` serializes byte for byte
  as today. Fix the `StartRequest` literals in `admission_tests.rs`, `ingress_contract_tests.rs`
  and the `Start` literals in `worker_control_tests.rs` with an empty list.
- `worker_control.rs:57-79`: destructure `after` and pass it on.

Check: `cargo build` compiles (the fold does not set the new fields yet; give them the
unchained values in `fold` so it builds).

### 2. Fold (`index.rs:63-154` moved to `index_fold.rs`)

`index.rs` is 398 lines; move `fold`, `event_phase`, `apply_event` and `fold_message` into
`src/native_worker/index_fold.rs` (`#[path = "index_fold.rs"] mod fold_impl; pub use fold_impl::fold;`)
so `index::fold` keeps its path.

- Initial state: `after: Vec::new()`, `startable_since: manifest.created_at`.
- `event_phase`: `Dequeued => Phase::Admitted`; the catch-all arm becomes `_ => Phase::Queued`
  (lowest, so `max` leaves the phase alone; today it is `Admitted`, which is the starting phase
  and equally inert).
- `apply_event` (pass the record so it sees `at`): `Queued { after }` while the phase is
  `Admitted` sets `phase = Queued` and `after`; `Dequeued` sets `startable_since = record.at`.
  The fold loop still assigns `last_progress_at = record.at` for every record.

Pattern: the existing `Terminal { .. } if state.outcome.is_none()` guard. Do not copy: a
`Queued` record seen after any later-phase record must not lower the phase.

Check: `cargo test --lib native_worker::index`.

### 3. Store (`store.rs:296-330`)

Factor the body of `create_invocation` into a private `create_with(work_dir, manifest, brief,
queued: Option<&[Predecessor]>)`. `create_queued_invocation` refuses an empty `after`
(`StoreError::Corrupt("a queued invocation names no predecessor")`) and appends
`NativeEvent::Queued { after }` through the same `EventLog` right after `Admitted`, inside the
temp directory, before `safe_rename_in_workdir`. The runner therefore never sees a chained
record without its `Queued` event. `store.rs` stays under 400 lines.

Check: `cargo test --lib native_worker::store`.

### 4. Admission (`admission.rs:74-201`, new `admission_chain.rs`)

Order of checks after the change (the first failure is the refusal):

1. `check_request` plus `chain::check_after_shape(payload)`: each `after` id passes
   `validate_unit_id`; at most `MAX_PREDECESSORS`; no duplicate; none equal to `unit_id`.
2. `check_lane`. 3. `brief::read_brief`. 4. `check_not_unverified`.
5. `check_running_unit` (`admission.rs:155-179`): an identical request also has the same set of
   `after` unit ids as the running or queued invocation's `state.after` (order ignored);
   otherwise it is the existing "different request" refusal.
6. Unchained: `check_capacity` counts units whose phase is neither `Terminal` nor `Queued`.
   Chained: `chain::resolve_predecessors(work_dir, stage_id, owner_session_id, payload) ->
   Result<Vec<Predecessor>, String>` resolves each unit to its newest invocation with
   `index::unit_state`; `None` is the unknown-unit refusal; a manifest whose
   `owner_session_id` differs is the other-owner refusal; a terminal predecessor whose outcome
   is not `Succeeded`, or whose ownership is `Unverified`, is the ended refusal; anything else
   (queued, running, or succeeded) is accepted. Then `chain::check_queue_capacity` refuses when
   `MAX_QUEUED_PER_STAGE` units are already `Queued`. The six-unit cap is not checked.
7. `create_record` calls `create_invocation` or `create_queued_invocation`.

`admit_start` returns `AdmissionOutcome::Admitted` for a queued unit as well; do not add an
enum variant (the ingress contract tests match the enum exhaustively).

`accept_message` (`admission.rs:204-240`): after `running_invocation`, a unit whose phase is
`Queued` gets the message-to-queued refusal. `accept_cancel` stays as it is: it writes
`control/cancel.json` for a queued unit and the runner settles it.

`worker_control.rs::apply_start` (`:108-129`): for an `Admitted` outcome with a non-empty
`request.after`, the note is the queued ledger note.

Pattern: `admission_brief.rs` (a `#[path]` submodule with `pub(super)` functions). Do not copy:
`check_capacity`'s `matches!(unit, Ok(state) if ...)` counting is fine, but the new count must
exclude `Queued`. Keep `admit_start` under 50 lines.

Check: `cargo test --lib -- native_worker::admission native_worker::ingress_contract_tests inbox_drain::worker_control`.

### 5. Runner (`runner.rs:82-140`, `runner_recover.rs:249-325`, new `runner_chain.rs`)

`runner_chain.rs`:

```rust
pub(super) struct Dequeued { pub(super) invocation_id: String, pub(super) dir: PathBuf }
/// Cancels or dequeues the queued units of every stage; returns the ones to spawn now.
pub(super) fn advance_queues(work_dir: &Path) -> Vec<Dequeued>;
/// Settles every queued unit Cancelled with `reason`; returns their invocation ids.
pub(super) fn cancel_queued(work_dir: &Path, reason: &str) -> Vec<String>;
enum Verdict { Wait, Ready, Cancel(String) }
/// Pure: what `unit`'s predecessors, found among `units` by invocation id, allow.
fn verdict(unit: &NativeUnitState, units: &[NativeUnitState]) -> Verdict;
```

Per stage (`index::stages`), `advance_queues` loads `index::stage_units`; a stage with any
unreadable record is skipped (the recovery pass already warns about it). `active` counts units
whose phase is neither `Terminal` nor `Queued`. Queued units are visited oldest first
(`created_at`, then `invocation_id`; `stage_units` returns newest first). For each:

1. `store::read_cancel(dir)` returns a request: settle with `cancelled while queued: {reason}`.
2. `verdict`: any predecessor missing, terminal with an outcome other than `Succeeded`, or
   `Succeeded` with ownership `Unverified` gives `Cancel` (texts above; the first offending
   predecessor in `after` order is named). All predecessors `Terminal`, `Succeeded` and
   `Released` gives `Ready`. Anything else gives `Wait` (a `Succeeded` predecessor still
   `Held` waits for its release, so the successor never edits beside a live boundary).
3. `Ready` and `active < MAX_ACTIVE_PER_STAGE`: append `Dequeued` with `EventLog::open(dir)`,
   `active += 1`, return it. `Ready` with no slot: leave it queued. Admission order holds
   because the visit is oldest first.

Settling a queued unit (`settle_queued(dir, reason)`): `recover::tombstone(dir)` first (make it
`pub(super)` reachable from the sibling module; it creates `supervisor.json` naming pid 0 with
`O_EXCL`), then `Terminal { outcome: Cancelled, reason }`, then `OwnershipReleased { by:
"daemon" }`. When the tombstone cannot be created, append nothing and log a warning.

`runner.rs::tick`: reap, the existing pass and its spawns, then
`for d in chain::advance_queues(&self.work_dir) { self.start(d.invocation_id, d.dir) }`.
`cancel_all`: after writing the cancel files, call `chain::cancel_queued(&self.work_dir,
"daemon stopped while the unit was queued")` and log each id. `recover_after_restart` does not
advance queues: a daemon that crashed leaves queued units queued and the next daemon's first
tick advances them.

`runner_recover.rs`:
- `pass_stage` (`:262-269`): after the settled/held checks, `continue` for `Phase::Queued`.
  A queued record has no `supervisor.json`, and without this it would be tombstoned and settled
  `Unknown` once `CLAIM_GRACE` passed.
- `decide` (`:309`): the claim-grace age counts from `state.startable_since`, not
  `manifest.created_at`, so a unit dequeued long after admission is still young.
- `runner_recover.rs` is 393 lines: keep the edit to these lines; put everything new in
  `runner_chain.rs`.

Pattern: `settle_lost_supervisor` and `fail_start` for tombstone-then-append. Do not copy:
`settle_lost_supervisor` runs `prove_and_reclaim`; a queued unit never had a boundary, so it
needs no proof, and the release is unconditional.

Check: `cargo test --lib native_worker::runner`.

### 6. Jobs projection (`index_jobs.rs:41`)

`started_at: unit.startable_since`, so time spent queued does not count against the deadline
in `loom status`.

Check: `cargo test --lib native_worker::index`.

## INVARIANTS

- A queued unit is admitted with `Admitted` then `Queued { after }` in one atomic record
  publish; no reader ever sees a chained record without `Queued`.
- Only the daemon writes a queued record's `events.jsonl`; no supervisor exists for it until
  `Dequeued` is appended and the runner spawns one.
- `Dequeued` is appended at most once per invocation (only while the folded phase is `Queued`),
  and the spawn after it is guarded by the existing `supervisor.json` `O_EXCL` claim and the
  runner's `spawned` set, so a daemon restart never starts a unit twice.
- A queued unit that is cancelled never creates a boundary: it gets a tombstone, a `Terminal {
  Cancelled }` and `OwnershipReleased { by: "daemon" }`, and no `boundary.pending`.
- A queued unit starts only when every predecessor is `Terminal`, `Succeeded` and `Released`;
  it is cancelled when any predecessor is terminal otherwise or unproven.
- Queued units hold no slot of `MAX_ACTIVE_PER_STAGE`; a stage holds at most
  `MAX_QUEUED_PER_STAGE` queued units; a ready unit waits for a free slot and ready units start
  oldest first.
- Every predecessor was admitted before its successor in the same stage by the same owner
  session, so no cycle can form.
- A queued unit counts as active for `stage_disposition`, so every gate that refuses while a
  worker runs also refuses while one is queued.
- A cascade (a cancelled unit that is itself a predecessor) settles one hop per runner tick.

## Tests to add

| Test (file) | Setup | Assertion | Wrong implementation it fails on |
| --- | --- | --- | --- |
| `fold_queued_then_dequeued` (`index_tests.rs`) | manifest; events `Admitted`, `Queued{[a]}`, `Dequeued` | after `Queued`: phase `Queued`, `after` set, `startable_since == created_at`; after `Dequeued`: phase `Admitted`, `startable_since` is the record's `at` | `Queued` folded by `max`, which leaves the phase `Admitted` |
| `queued_then_terminal_is_terminal` (`index_tests.rs`) | `Admitted`, `Queued`, `Terminal{Cancelled}`, `OwnershipReleased` | phase `Terminal`, outcome `Cancelled`, ownership `Released` | catch-all phase arm returning `Admitted` above `Queued` breaking terminal detection |
| `queued_invocation_is_published_with_its_predecessors` (`store_tests.rs`) | `create_queued_invocation` | `read_events` gives exactly `[Admitted, Queued{after}]`; an empty `after` is refused and leaves no directory | `Queued` appended after the rename |
| `start_after_unknown_unit_is_refused` (`admission_tests.rs`) | no record of `ghost` | refusal text, no invocation directory | admitting a unit that can never start |
| `a_predecessor_id_with_a_path_component_is_refused` (`admission_tests.rs`; the frozen contract of the same name covers the frozen shape) | `after: ["../unit-a"]` | `Err`, no directory created anywhere, refused by `check_after_shape` through `validate_unit_id` before any read | an `after` id joined into a path unvalidated |
| `a_ready_unit_is_spawned_once_across_ticks` (frozen contract, `chain_contract_tests.rs`; not yours) | ready queued unit, two ticks and a second runner | one `calls.log` line, one `Dequeued` | re-spawning per tick or per runner; your `dequeue_happens_once` covers the log side |
| `start_after_other_session_unit_is_refused`, `start_after_failed_unit_is_refused`, `start_after_itself_or_twice_is_refused`, `more_than_eight_predecessors_are_refused` | as named | pinned refusal texts | missing check |
| `start_after_succeeded_unit_is_queued` | predecessor `Terminal{Succeeded}` + released | `Admitted`, phase `Queued` | starting it unchained past the cap |
| `queued_units_do_not_count_against_the_cap` | six admitted units, a seventh with `after` | seventh queued; an eighth without `after` refused with the six-unit text | counting queued units, or lifting the cap for unchained starts |
| `thirty_third_queued_unit_is_refused` | 32 queued units | queue-full text | no queue bound |
| `identical_chained_start_is_already_admitted` | same request twice; then a different `after` | `AlreadyAdmitted`, then the different-request refusal | ignoring `after` in idempotency |
| `message_to_queued_unit_is_refused`, `cancel_of_queued_unit_writes_cancel_file` | queued unit | refusal text; `control/cancel.json` exists | delivering into a unit that has no thread |
| `verdict_*` (`runner_chain_tests.rs`) | in-memory states | `Ready` only for all `Succeeded`+`Released`; `Wait` for `Held` or non-terminal; `Cancel` naming unit, invocation and `timed_out` for a timed-out predecessor; `Cancel` for `Unverified`, `Failed`, `Cancelled`, `Unknown`, missing | starting on any terminal state |
| `ready_unit_waits_for_a_slot_and_starts_oldest_first` | six non-terminal admitted units, two ready queued | `advance_queues` returns nothing; after one active unit settles it returns only the older queued unit | lifting the cap; admission order lost |
| `cancel_file_settles_a_queued_unit_without_a_boundary` | queued unit, `write_cancel` | `Terminal{Cancelled}` with `cancelled while queued:`, `Released`, tombstone `supervisor.json`, no `boundary.pending` | spawning before honouring the cancel |
| `dequeue_happens_once` | ready unit; `advance_queues` twice | one `Dequeued` record | re-appending on every tick |
| `cancel_queued_settles_every_queued_unit` | two queued units | both `Cancelled` with the daemon-stop reason | queued units left behind at daemon stop |
| `old_queued_record_is_not_settled_as_lost` (`runner_tests.rs`) | queued record with `created_at` 60 s ago, running predecessor; `runner.tick()` | still `Queued`, no `supervisor.json`, no spawn | recovery pass tombstoning a queued record after `CLAIM_GRACE` |
| `dequeued_record_is_spawned_by_the_same_tick` (`runner_tests.rs`) | succeeded+released predecessor, queued successor created 60 s ago, stand-in program | `calls.log` names the successor's dir once | claim grace measured from `created_at` |
| `queued_start_ledger_note` (`worker_control_tests.rs`) | start with `after` | `Settle::Applied(Some("native worker unit-b queued as inv-... after codex:unit-a"))` | the unchained note |
| `start_without_after_serializes_as_before` (`payload_tests.rs`) | `Start` with empty `after` | JSON has no `after` key; a JSON with `after` round-trips | breaking older tickets in flight |

Existing tests that change: the `StartRequest`/`Start` literals named in step 1; `index_tests_jobs.rs`
if it asserts `started_at == created_at` for a dequeued unit (it does not today).

## Traps

- `Phase::Queued` must be the first variant, and the fold's catch-all must be the lowest phase.
- `runner_recover::decide` spawns any young `Admitted` record without a claim: a queued record
  must never reach it (skip `Queued` in `pass_stage`).
- `index::stage_units` sorts newest first; the queue is visited oldest first.
- Predecessors are invocation ids: a unit restarted later is a new invocation and is not the
  predecessor the queued unit names.
- `MAX_RECORD_BYTES - SETTLEMENT_RESERVE_BYTES` caps non-settlement appends; `Queued` with eight
  predecessors is far below it.
- The admission lock is held by the inbox drain; the runner tick runs on the same daemon thread
  (`orchestrator/core/run.rs::run_tick`, `drain_session_inboxes` then `tick_native_workers`), so
  admission and dequeue never race on the cap.
- No new public enum variant on `AdmissionOutcome`.
- Files stay under 400 lines and functions under 50.

## Test filters

```bash
cargo test --lib -- native_worker::index native_worker::store native_worker::admission
cargo test --lib -- native_worker::runner native_worker::ingress_contract_tests native_worker::model
cargo test --lib native_worker::chain_contract_tests
cargo test --lib -- inbox_drain::worker_control relay::payload
```
