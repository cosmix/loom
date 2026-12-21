Read doc/plans/briefs/tail-and-shape/common.md first.

# w6-held-sweep: the completion sweep keeps a waiting session and retires one that stopped waiting (decision A3, sweep side)

Lane: codex sol (gpt-6.2-sol), effort high. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. Estimated about 30 minutes. The row is above the floor because the keep-or-retire decision races a verdict-wait call, a daemon restart and a session that died, and its tests reach those races only through stand-in processes; the invariant (a stage never `Executing` with nobody working, never a fresh session beside a live one) spans the sweep, the hold predicate and the completion handoff. The design below is settled; the open work is proving it. If the tree contradicts a decision, stop and report. A3 is built by w5 (state: steps 1 to 3), you (the sweep: steps 4 and 6, and the tests that drive it) and w7 (steps 5, 7, 8 and 9). The step numbers are those of the whole of A3.

## Problem

When a verdict lets the daemon complete the stage itself (an accepted integrity or impact-tests dispute, a findings verdict that upholds nothing), the stage is held: `NeedsAdjudication`, every dispute applied. At the stage base the hold is derived from "no session" (`orchestrator/adjudication/requeue.rs::is_verdict_held`), so the session that waited for the verdict is retired first (`orchestrator/core/verdict_resume.rs::settle_kept_session`, the `NeedsAdjudication` arm with `unapplied_dispute_count == 0`). A completion that then fails, or that the daemon cannot start, re-queues the stage for a fresh session (`requeue.rs::hand_back_held_stage`, called from `orchestrator/core/verdict_completion.rs::start_verdict_completion` and from `host_verify/verdict_complete.rs::{hand_back, give_up}`). The fresh session pays a full boot and orientation to read one failure.

After this change (w5 builds the hold and the keep decision, you build the sweep that applies them, w7 builds the rest):

1. A verdict that holds the stage keeps the waiting session: the stage stays `NeedsAdjudication` and keeps naming it while the daemon's completion runs.
2. A passed completion completes the stage; the existing completion handling ends the session.
3. A failed completion, or one the daemon cannot start, resumes the kept session (`Stage::resume_from_verdict`) with the completion's failures in its feedback.
4. A fresh session starts only when the stage names no session.
5. A verdict that escalates (`NeedsHumanReview`), an operator hold (`stage.held`), and a kept session that stops waiting or dies, retire the session as at the stage base.

## Files you own

- `loom/src/orchestrator/core/verdict_completion.rs`
- `loom/src/orchestrator/core/verdict_completion/tests.rs`
- `loom/src/orchestrator/core/verdict_resume_tests.rs`
- `loom/src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs` (the test `a_held_verdict_retires_the_kept_session` and the module doc comment only)

Read-only for you: the stage's frozen contract file `loom/src/orchestrator/core/event_handler/verdict_keep_contract_tests.rs` (its `mod` line in `orchestrator/core/event_handler.rs` is loom's scaffold; keep it), `loom/src/orchestrator/adjudication/mod.rs` (w4 owns it: add no re-export), `requeue.rs`, `verdict_hold_tests.rs`, `verdict_resume.rs`, `verdict_apply.rs` and `monitor/heartbeat.rs` (w5), and `models/stage/**`, `host_verify/**`, `completion_handler.rs` and `feedback**` (w7).

## Read-only context

Read each named range before editing; line numbers drift.

- `orchestrator/core/verdict_apply.rs`: `apply_one_verdict` keeps a session from `waiting_session_to_keep` instead of retiring it, applies the verdict with `kept_id`, then calls `settle_kept_session` under the same dispute claim. `apply_pending_verdicts` ends with `start_verdict_completions`.
- `orchestrator/adjudication/apply_persist.rs::persist_verdict_result`: a re-queueing verdict resumes the kept session; a holding verdict writes no status change (`hold_for_completion_or_remaining_disputes` in `requeue.rs`). Leave both unchanged.
- `orchestrator/core/verdict_resume.rs`: `waiting_session_to_keep` (alive, `Running` stage session, lease `Held`, not operator-held), `settle_kept_session`, `refresh_resume_heartbeat`.
- `orchestrator/core/verdict_completion.rs`: `start_verdict_completions`, `retire_left_session`, `is_settled_with_session`, `start_verdict_completion`, `hand_back_cause`, `hand_back`.
- `orchestrator/adjudication/requeue.rs`: `unapplied_dispute_count`, `is_verdict_held`, `is_held_for_completion`, `hand_back_held_stage`.
- `host_verify/verdict_complete.rs`: `submit_verdict_completion` (`is_verdict_held`), `not_deciding` and `bind_and_complete_held` (`is_held_for_completion`), `apply_verdict_completion`, `hand_back`, `give_up`. Its logic reads the hold only through those two predicates, so it changes with them; edit its doc comments, which say no session owns the job and that a failure goes to a fresh session, and the one arm step 9 names.
- `models/stage/verdict_completion.rs::complete_from_verdict` refuses a stage that names a session; `models/stage/verdict_resume.rs::resume_from_verdict` (NeedsAdjudication to Executing for the named session).
- `orchestrator/core/event_handler/stage_takedown.rs::{retire_disputing_agents, retire_stage_agents, retirable_agents}`: kill, confirm gone, then `release_session`.
- `orchestrator/core/completion_handler.rs::handle_stage_completed`: on `StageCompleted` it marks the stage's session record `Completed` and kills the tracked session (`retire_completed_stage_session`).
- `fs/verdict_wait_lease.rs::probe`, `orchestrator/terminal/launch::session_scratch_dir`, `orchestrator/monitor::{heartbeat_path, read_heartbeat}`, `crate::commands::stage::MAX_VERDICT_WAIT_SECS` (540).
- Knowledge: `mistakes/adjudication-autonomy-deadlock.md`, sections "Keeping a Waiting Session Opened Three Wrong Retire and Resume Paths" and "No Watchdog Covered 'Executing With Nobody Working'"; `mistakes/sessions-and-liveness.md`, section "Re-Queueing a Stage Without a CONFIRMED Kill Double-Spawns Into a Live Worktree".

## Pinned interface (w5 writes it; you call it)

```rust
// loom/src/orchestrator/adjudication/requeue.rs (w5, step 1): the formula changes, name and signature stay.
//   is_verdict_held(work_dir: &Path, stage: &Stage) -> bool   // NeedsAdjudication, no unapplied dispute, and either no session or the newest dispute carries applied.marker
//   hand_back_held_stage(work_dir: &Path, stage_id: &str, failures: &[String]) -> anyhow::Result<bool>   // resumes the named session, or re-queues a sessionless stage
// loom/src/orchestrator/core/verdict_resume.rs (w5, step 3), on Orchestrator
pub(in crate::orchestrator::core) fn kept_session_waits(&self, stage: &Stage, now: DateTime<Utc>) -> bool
// w5, step 2: settle_kept_session keeps the session at a hold that is not operator-held.
```

w5 writes step 1 first and step 3 next, within about twenty minutes. Write your code against the signatures above, compile when they exist, and write the tests meanwhile; they pass only once w5's steps 1 to 3 are in.

## What to build

**Step 4.** **The sweep** (`verdict_completion.rs::start_verdict_completions`). Replace the retire step: a stage for which `is_verdict_held` holds and that names a session is retired with `retire_left_session` only when `!self.kept_session_waits(&stage, Utc::now())`. `retire_left_session` checks the same condition again under the dispute lock. Delete `is_settled_with_session` (step 1 moved its logic). A held stage then goes to `start_verdict_completion` whether or not it names a session.

- `hand_back_cause`: `Ok(VerdictStart::Ineligible(reason))` gives `Some((reason.clone(), vec![reason]))` instead of an empty failure list. `append_completion_failures` writes nothing for an empty list (`feedback/completion.rs`), so without this a session resumed because its completion could not start reads no cause.
- In the sweep's `hand_back` (for `Ineligible`, `GatesRefused` and errors) reload the stage after `Ok(true)` and print `Stage '<id>': <reason>; the session that waited resumes with the verdict` when it is `Executing`, else the stage base's fresh-session text. Keep "once it is released" for an operator hold.

**Step 6.** **The pinned retirement test.** In `event_handler/verdict_resume_contract_tests.rs` replace `a_held_verdict_retires_the_kept_session` with `a_held_verdict_keeps_the_waiting_session`: same fixture; after `apply_pending_verdicts` the stand-in process is alive and the stage names the session; its status is `NeedsAdjudication` or `Executing` (the fixture has no `loom stage complete` run on record, so the sweep cannot start a completion and resumes the session). In the module doc comment, the clause "and a verdict that lets the daemon finish the stage itself retires the kept one" becomes "and a verdict that lets the daemon finish the stage itself keeps the one that waits". Change no other test in that file. The stage's INTEGRITY line expects this edit.

Keep every file under 400 lines and every function under 50.

## Tests to write

The plan's integration-verify stage requires `the_sweep_retires_a_kept_session_that_died` by name (its acceptance checks `the_sweep_retires_a_kept_session_that_died ... ok`): the name is pinned there and must not change.

In `verdict_resume_tests.rs`, with its stand-in fixtures (`disputing_stage`, `take_lease`, `run_verdict_pass`):

- `a_held_verdict_keeps_a_session_that_holds_the_lease_across_sweeps`: accepted integrity verdict, lease held; run the verdict pass twice; the session is alive and named after both.
- `the_sweep_retires_a_kept_session_that_died`: kill the stand-in after the hold; the next pass releases `stage.session` and leaves the stage `NeedsAdjudication` with no session, or `Queued` after the hand-back; never `Executing`.
- `the_sweep_keeps_a_kept_session_between_wait_calls`: lease free, heartbeat naming the session 60 s old: kept. `the_sweep_retires_a_kept_session_past_the_grace`: lease free, heartbeat 700 s old: retired, `stage.session` released.
- `an_operator_hold_during_the_held_completion_retires_the_session`: hold the stage after the verdict pass; the next pass retires the session; the stage ends `Queued` and held.
- Keep `the_sweep_retires_a_survivor_behind_a_closed_orphan` and `the_sweep_retires_a_session_left_on_a_settled_stage` passing unchanged: they pin recorded mistake (1) and the no-lease, no-heartbeat case.

In `verdict_completion/tests.rs`: `an_unstartable_completion_resumes_the_waiting_session` (named session, no `Complete` run on record: `Executing` naming it, feedback names "no `loom stage complete` request").

## Check before reporting

```bash
CARGO_TARGET_DIR="$TMPDIR/w6-target" cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::verdict
CARGO_TARGET_DIR="$TMPDIR/w6-target" cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::verdict
CARGO_TARGET_DIR="$TMPDIR/w6-target" cargo test --manifest-path loom/Cargo.toml --test maintainability
rustfmt --edition 2021 <each file you changed>
```

The second command runs the frozen `event_handler::verdict_keep_contract_tests`; they must pass. The test profile does not compile until the workers whose items the stage's frozen contract files call have written them: w1 `expand_contract_ids` and `record_filing`, w3 its re-export of `record_filing` in verdict_wait.rs (the frozen `verdict_filing_contract_tests.rs` reaches it as `super::verdict_wait::record_filing`), w2 a `pub(crate)` `block_line` and w4 `slot_for`. Each writes that item first (within about ten minutes). Until the profile compiles, check your files with `cargo check --manifest-path loom/Cargo.toml --lib` and `rustfmt`, then run the tests. If the test profile still fails only in a file you do not own when your work is done, name the file and the first error in your report.

## Traps

- Every path that moves a stage towards `Executing` checks `held` on the fresh copy inside the write (recorded mistake (3)); `resume_from_verdict` alone does not.
- `hand_back_held_stage` runs in host-job application, where no backend is reachable: it never probes liveness. The sweep's `kept_session_waits` is the only liveness gate; it runs every tick, so a session that stopped waiting is retired at most one tick after its grace ends. A resumed session that turns out dead is the crash path's (`crash_handler.rs::crash_applicable` accepts `Executing`) and `coherence.rs::reconcile_executing_stages`'s.
- `retire_stage_agents` releases `stage.session` only after a confirmed kill; a survivor stays named and the next sweep tries again. Never clear `stage.session` by hand.
- `flock` descriptors in one process conflict: `hand_back_held_stage` takes the dispute lock, so never call it while holding it (see the lock-order doc in `verdict_completion.rs`).
- A crash between the verdict write and `settle_kept_session` leaves a held stage naming a live session: that is now the kept state, and the sweep keeps or retires it by `kept_session_waits`.
- Do not edit `requeue.rs`, `verdict_resume.rs`, `verdict_apply.rs` or `heartbeat.rs` (w5), `orchestrator/adjudication/mod.rs` (w4), or anything under `host_verify/`, `models/stage/` and `feedback` (w7).

## Report

Files changed; the final sweep decision in `start_verdict_completions`; whether a `StageCompleted` event reaches `handle_stage_completed` for a verdict-completed stage (file:line); every doc or doctrine sentence you found that this change makes false and did not rewrite; test results quoted.
