Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `dispatch/skeleton-surface.md` (all in that directory) first.

# dispatch / w4-tick-stage

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Wave 2: starts when w1-decide-lifecycle, w2-decide-checks and w3-attempt-files have returned, in one message with w5-tick-place, w6-executor-request-quiet, w8-check-jobs and w9-live-ports.

Statements about the tree were read at 62beb743c. Names that plan 3 of the program builds (`crate::models::stage::units::{UnitSpec, UnitFacts, RiskClass, Lane}`, `Stage.unit_record.units` (the stage record carries its units in a flattened `UnitRecord`)) are merged: they live in `loom/src/models/stage/units.rs`, and `Stage` has no `units` field of its own (write `stage.unit_record.units`). Read every range again at the stage base before editing, and anchor edits by symbol name or a sentinel phrase (`rg -F`), never by line number.

## Goal

Items DP2 (the part before placement), DP3, DP5, DP6, DP7 and DP9 as glue: for one executing daemon-run stage, read the holds and the effective owns, bind starts, read throttle marks, settle ended workers, have the checks driven (worker w8), escalate, queue reviews and list stray paths, in one write of the queue. Every decision is a function of `units::decide` (workers w1 and w2) and every file a function of `units::attempt` (worker w3); you call them and apply what they return.

## Files you own

- `loom/src/orchestrator/core/unit_dispatch/stage_pass.rs`, `loom/src/orchestrator/core/unit_dispatch/stage_pass_tests.rs`
- `loom/src/orchestrator/core/unit_dispatch/review_pass.rs`, `loom/src/orchestrator/core/unit_dispatch/review_pass_tests.rs` (created by the main agent with one doc line and the test module line)

## Read first (read-only)

- `skeleton-surface.md` section 1: `UnitTickState`, the `UnitPorts` trait, `StagePassReport`, and the signature of `stage_pass` you fill. Sections 2 and 3: `units::decide` and `units::attempt`.
- `loom/src/orchestrator/core/unit_dispatch/fake_ports.rs` (worker w3): the fake your tests drive.
- `loom/src/units/queue.rs`: `update(work_dir, stage_id, f)` (locks, loads, runs `f`, saves), `QueueEntry`, `Worker` (`Claude`, `Native`, `Unbound`).
- `loom/src/units/bind.rs`: `BindReport { bindings, give_backs, unbound, unread_rows, ended }`, `ClaudeEnd`.
- `loom/src/units/throttle.rs`: `ThrottleSignal { provider, at, source }`, `ThrottleSource`.
- `loom/src/fs/stage_admission.rs::lock_for_daemon` (waits at most 250 ms, then errors).
- `loom/src/git/worktree/checks.rs::stage_worktree_path(stage, repo_root)`.
- `loom/src/verify/review/store.rs`: `load_rounds`, `load_rulings`, `load_carried`, `open_among(&rounds, &rulings, &carried) -> Vec<OpenFinding>` (`id`, `finding { severity, file, line, claim, .. }`).
- Worker w8 fills `check_jobs::drive_checks`; its stub panics until w8 has returned.

## The change

### Two rules for the whole pass

- **No error of one entry leaves the `queue::update` closure.** An error there discards every change of the pass, and the next tick meets it again: the stage would stand still with one line in the daemon log. Each step below says what an error becomes. Use `?` in the closure for nothing that concerns one entry.
- Every warning about one entry is logged once, under a key of `state.warned`.

### stage_pass.rs

`stage_pass(ports, state, work_dir, repo_root, stage, session_id, now)`:

1. Take `lock_for_daemon(work_dir, &stage.id)` and hold it for the whole pass. On error return it with context: the caller logs it and the stage is passed over this tick. Every write of a stage's queue happens under this lock, so `loom stage reset` and `loom stage retry`, which drop the queue under the same lock, never race a pass. The lock order is always stage admission, then queue; never the reverse.
2. Before the write, outside the closure: `held = ports.held_units(..)` (an error: log once per stage under `state.warned`, keep the flags the queue has and set the report's `holds_unread`: a queue filled on this very tick has no flags yet, and an unread hold must place nothing), `units` = the answer of `ports.effective_units(work_dir, stage)` mapped by `decide::fill::rooted(units, stage.working_dir.as_deref())` (an error: the same, skip `apply_owns` and keep the `owns` the queue has), `worktree = stage_worktree_path(stage, repo_root)?`.
3. In one `queue::update(work_dir, &stage.id, |queue| ..)`, in this order. The order matters: a hold read now applies to this tick's placement; a start is bound before its end is read; a throttle mark is read before the end it marks is sorted; an end is settled before its check is driven; a check's verdict and its escalation come before reviews, so a unit that failed queues no review; all of it before placement, which runs over every stage at once.
   1. `decide::ready::apply_held(queue, &held)`, then `decide::ready::apply_owns(queue, &units)`: `loom stage units amend` writes the unit-claims record and never the queue, so the tick carries an amend into the entries, whatever state they are in. When the holds could not be read: each implement or lead entry in `Waiting` that is not `held` gets `refused = Some(StartRefusal { since: <the standing one's, else now>, text })` with the text `the unit-claims record cannot be read: <error>`, its start a private constant, so that the queue watch tells the session after the grace; when they were read, a `refused` whose text starts so is cleared.
   2. Bind: `report = ports.bind_starts(work_dir, &stage.id, session_id, queue, now)` (an error: warn once, use `BindReport::default()`); `ports.apply_report(queue, &report)`; `ports.give_back` for each of `report.give_backs` (warn on error); one `tracing::warn!` per `report.unread_rows` naming the stage and the agent id.
   3. Throttle marks, on every tick and before any end is settled. Claude rows: for each entry in `Started` with `Worker::Claude { agent_id }`: `ports.claude_worker(..)` (None: skip), then `ports.claude_rows(&worker, agent_id, offset)` with the offset of `state.claude_offsets[(stage, agent)]` (0 when absent). Store the returned offset; push each signal into the report's `signals`; keep the newest signal time in `state.claude_marks`. An error: warn once and keep the offset (stage throttle-signals' rule). Native marks: for each entry in `Started` with `Worker::Native { invocation_id }`, read `ports.native_unit(..)`; when `state.throttle` is `Some((at, will_retry))`, push `ThrottleSignal { provider: entry.lane.provider(), at, source }`, with the source `CodexError` when `will_retry` and `CodexTurnFailed` when not for Codex, and `AgyPromptError` for agy, whether or not the unit has ended. A repeat on the next tick is harmless: `apply_tick` drops a signal at or before the last one it applied. Without these lines no working limit is ever set for Codex or agy.
   4. Settle (a private function per kind, each under 50 lines). Claude: for each `(unit_id, end)` of `report.ended`: `throttled` is true when the entry's worker is `Claude { agent_id }` and `state.claude_marks` holds a time at or after `entry.started_at` (an `Unbound` worker has no transcript and is never marked); `end = decide::ends::claude_end(&end, throttled)`. Native: for each entry in `Started` with `Worker::Native { invocation_id }`: `ports.native_unit(..)`; `Ok(None)` (the record is gone) is `WorkerEnd::Requeue(AttemptEnd::Lost, "its native record is gone")`; an error is skipped this tick with a warning; else `decide::ends::native_end(&state, cancel.as_ref(), entry.started_at)`, None meaning not ended yet. When it is None because the state is `Terminal` with `Ownership::Unverified`, the entry stays `Started` and `refused` takes the text `its worker <invocation id> ended and its processes are not proven stopped; the operator proves and releases them with loom subagents release --stage <stage> --invocation <invocation id>` (`since` kept from a standing refusal; read the flags in `commands/subagents/native_args.rs::ReleaseArgs` at the stage base). Clear it when the ownership is `Released`: the end is then settled like any other. Nothing of the unit starts before that, its check and its review included, since its processes may still write. For each native end of any kind call `subagent_probe::audit_unit(work_dir, &stage.id, &entry.id)` once before settling, written in that path form (`use crate::native_worker::subagent_probe;`): it voids a provider's passing probe record when the ended unit's provider wrote records that no reported subagent accounts for (NS2), is inert in this worktree and returns nothing.

      For every end: record `(entry.lane.provider(), entry.started_at)` in the report's `ended` when `decide::ends::returned(&end)` (before `settle` clears `started_at`). Unless the end is `Succeeded` with a check to run, write the attempt's evidence first with `attempt::save_evidence`: `Evidence { attempt, lane, end, summary: <the end's text>, report_tail: ports.report_tail(..), output_tail: <the end's text for an own failure> }`, and pass its path to `settle` (an error: warn, pass None). Then `settle`, and act on its answer:
      - `ToCheck`: save an empty `CheckRun` with `attempt::save_check_run`: one `CheckCommand` per criterion, `confirming: false`, `void_confirmations: 0`, `lost_runs: 0`, `first_failure: None`, `worker_ended_at: now`. An error is a warning: `drive_checks` creates the record when it is absent.
      - `Requeued`: for a review entry nothing more, it keeps its `brief`; the prompt head already carries the new attempt number. For a writer the attempt brief, as below.
      - `OwnFailure(text)`: `escalate(entry, escalation(entry, None), evidence, now)`, then, when the entry is `Waiting` again, its attempt brief.
      - `Passed`: for a writer, remember the id for the reviews.

      The attempt brief, in one helper that worker w8 calls too, with exactly this signature (the main agent wrote the stub; you write the body): `pub(super) fn next_brief(work_dir: &Path, worktree: &Path, stage_id: &str, entry: &mut QueueEntry, warned: &mut HashSet<String>)`: `entry.brief` becomes the path of `attempt::write_attempt_brief(work_dir, &worktree, &stage.id, entry)`; on an error it becomes `entry.plan_brief`, with a warning naming the unit and the reason, so the next attempt starts from the unit's own brief.
   5. Changed paths: when any writer entry's worker ended in this pass, `changed = ports.changed_paths(work_dir, stage)` once (an error: warn once, and leave the stray file as it is), then `attempt::save_stray` of `decide::reviews::stray_paths(queue, &changed)` (an error: warn once, go on).
   6. When the queue holds an entry with verdict `Checking` or `Unconfirmed`: `check_jobs::drive_checks(ports, &mut state.warned, work_dir, stage, repo_root, queue, now)`, adding the ids it returns whose entry is a writer with verdict `Passed` to the passed ids. An error is a warning: the next tick drives them again. A queue with no such entry makes no call.
   7. `review_pass::queue_reviews(..)` with the passed ids.
   8. `decide::ready::note_drained(queue, now)`.
4. Return the report.

### review_pass.rs (DP6)

`pub(super) fn queue_reviews(ports, warned, work_dir, stage, queue, passed: &[String], now)`, private helpers under 50 lines:

1. For each passed writer id, in queue order: `due = ports.due_files(work_dir, stage)`, read once per pass (an error: warn once and queue no scoped review this pass; the unscoped review covers the files); `decide::reviews::scoped_review(queue, entry, &due)`; when Some, write its brief with `attempt::write_review_brief`, set `brief` and `plan_brief` to the path and push it.
2. `decide::reviews::unscoped_review(queue)`: when Some, write its brief with `stray: attempt::load_stray(..)`, push it and set `queue.unscoped_review_queued = true`. One per stage attempt. From then on the stage session runs its own re-reviews (once `drained_at` is set the guard passes a `loom-code-reviewer` spawn, CU2).
3. A review whose brief cannot be written is not pushed: warn once. The unscoped one is tried again on the next tick, because its flag stays false.

The brief (`ReviewBrief`), so that a reviewer can judge the change and close findings without asking:

- `unit_id`, `scope`; `description: stage.description.clone()`; `acceptance`: the command of each criterion of `stage.acceptance`;
- `open_findings`: from `open_among` over the stage's rounds, rulings and carried findings (an error: warn once, none): one line each, `<id> (<severity>) <file>:<line>: <claim>`, each on one line; for a scoped review those whose file is in its scope, for the unscoped review all;
- for every writer entry, whatever lane it passed on, `family: ports.family_record(work_dir, stage, entry, &changed)`, with `changed` the stage's changed paths the unit owns by `decide::reviews::owned`. The operator's condition for native subagents is that a Claude reviewer knows and reviews what they wrote: the family record goes into the brief whenever the port returns one, the scope holds every due path the unit owns, whoever of its family wrote it, and a path a child changed outside every unit's `owns` is a stray path of the unscoped review. A unit whose first attempt ran natively with subagents and whose second passed on Claude still has their work in its files, so the port reads every attempt. The unscoped review's `family` joins, in queue order, a line `Unit <id>:` and the record of each writer entry that has one: a unit with no scoped review (nothing due, or more than a hundred files) is reviewed there alone. The section comes whole from `native_worker::index::family_record` (stage native-subagents), which says when the provider reported the children incompletely.

Every production function stays under 50 lines and each file under 400.

## Tests to write

Use `FakePorts` and a temp work directory holding `.loom/work` and a stage worktree directory; build the `Stage` with `Stage::new` and set `id`, `worktree` and `status` as `stage_executor_tests.rs` does. Fill a queue with `queue::update` and entries from `decide::fill::entry_for` (plan 3's `UnitSpec`).

`stage_pass_tests.rs`:

- `a_bound_start_moves_its_entry_to_started` and `a_give_back_is_passed_on`.
- `an_unbound_entry_that_ended_settles_as_a_returned_worker`: `report.unbound` then `report.ended` with `Returned` for it: verdict `Passed` (no check).
- `a_held_entry_is_flagged_and_released_on_the_next_tick`.
- `an_amend_reaches_the_entry_on_the_next_tick`: a held entry with owns `[a]`; `FakePorts.units` then gives the unit owns `[b]` and `held` is emptied: after one pass the entry is not held and owns `[b]`; it passes, and its scoped review names `b`. Rejects a queue that keeps the owns of the fill.
- `owns_are_mapped_from_the_working_directory`: a stage with `working_dir: Some("web")` and a unit that owns `src/cart/**`; due file `web/src/cart/a.ts`: the entry's owns are `web/src/cart/**` and its scoped review names the file. Rejects a pass that compares paths of two roots.
- `a_success_without_a_check_passes_and_queues_its_review` (due files set: one `review-1` entry with the unit's files and a brief file).
- `an_own_failure_is_queued_one_rung_up_with_its_evidence`: native `Failed` on `codex terra`: `Waiting` on `codex sol`, attempt 2, `brief` the attempt brief, which holds the report tail of `FakePorts.reports`. One case per rung of the three ladders, driven through the pass. Rejects a pass that settles without escalating.
- `an_attempt_ended_by_a_throttle_is_queued_on_the_same_rung`: a native unit with `throttle: Some((t, false))`, and a Claude worker whose transcript row was read on the same tick as its `Failed` end. Rejects a pass that reads rows after settling.
- `a_running_native_units_throttle_reaches_the_report`: a Codex unit still `Running` with `throttle: Some((t, true))`: one signal with source `CodexError`; an agy unit with `Some((t, false))`: `AgyPromptError`. Rejects a pass that reads marks of Claude workers or of ended units only.
- `a_top_rung_failure_queues_the_exception`: `opus` fails: kind `Lead`, agent `loom-senior-software-engineer`, effort `high`.
- `a_daemon_stop_requeues_without_a_clean_end`: the report's `ended` is empty for it.
- `a_lost_record_is_requeued`.
- `an_unreadable_claims_record_places_nothing`: `held_units` errs on the first tick of a fresh queue: `holds_unread` is true and the waiting entry carries the refusal; with the record readable again both are gone. Rejects a pass that takes an unread hold for no hold. (Give `FakePorts.held` an error by a wrapper in the test that delegates every other method.)
- `a_worker_with_unproven_processes_settles_after_the_release`: a native state `Terminal`, `Succeeded` and `Unverified`: the entry stays `Started` with `refused` naming the invocation, no check is saved and no review queued; the state then `Released`: it settles and `refused` is None. Rejects a pass that starts the next writer beside a live one.
- `one_entrys_unreadable_brief_does_not_stop_the_pass`: two native entries end `Failed`; the first one's plan brief does not exist: both are `Waiting` one rung up, the first with `brief == plan_brief`, and the pass returns Ok. Rejects a closure that errs for one entry.
- `a_lost_reviewer_is_queued_again_with_its_brief`: a started review entry whose end is `Lost`: `Waiting`, attempt 2, `brief` unchanged, and the pass returns Ok.
- `a_stage_whose_lock_is_held_is_passed_over`: hold `crate::fs::stage_admission::lock` in the test: `stage_pass` errors and the queue file is unchanged.
- With a check, once worker w8 has returned (`rg -F 'replaced by stage dispatch' loom/src/orchestrator/core/unit_dispatch/check_jobs.rs` prints nothing): `a_native_success_with_a_check_goes_to_checking`. When w8 is still out at your end, report this test as not run; do not wait.

`review_pass_tests.rs`:

- `the_unscoped_review_is_queued_once_with_the_stray_paths`: two writers passed, `changed` holds a path neither owns: one `review-final` entry whose brief names that path; a second pass queues none.
- `a_family_survives_an_escalation_to_claude`: an entry with a native attempt record that passed as a Claude lead, `families` set for it: its scoped brief and the unscoped one hold the record; with 101 due files there is no scoped review and the unscoped brief holds it. Rejects a brief that asks for native entries only.
- `no_review_is_queued_after_the_unscoped_one`: a fix entry passes after `unscoped_review_queued`: no review entry, and `drained_at` is set again. Rejects a daemon that queues reviews beside the session's own.
- `a_review_brief_carries_the_purpose_and_the_open_findings`: a recorded round with one open finding on `src/a` and one on `src/b`: the scoped review of the unit that owns `src/a` names the first id only, the unscoped one names both, and both briefs hold the stage description and an acceptance command.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::stage_pass
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::review_pass
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/orchestrator/core/unit_dispatch/stage_pass.rs loom/src/orchestrator/core/unit_dispatch/review_pass.rs loom/src/orchestrator/core/unit_dispatch/stage_pass_tests.rs loom/src/orchestrator/core/unit_dispatch/review_pass_tests.rs
wc -l loom/src/orchestrator/core/unit_dispatch/stage_pass.rs loom/src/orchestrator/core/unit_dispatch/review_pass.rs
```

## Traps

- No production file outside `commands` and `cli` may import `crate::commands` (`loom/tests/layering_contracts.rs`).
- Every call into another stage's behaviour goes through `ports`; a direct call reaches a stub in this worktree. The one exception is `subagent_probe::audit_unit`, which is inert here.
- The tick is the one writer of the queue, on the daemon's one thread; keep every write inside the one `queue::update` of the pass.
- A restart loses `UnitTickState`: nothing in it may be the only record of a unit's state. Offsets restart at 0 and a throttle row read twice is harmless (it carries its own time).

## Report

Files changed with line counts; the commands and their results; each test not run and why; lines added and deleted outside tests.
