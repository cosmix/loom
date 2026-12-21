Read doc/plans/briefs/tail-and-shape/common.md first.

# w5-held-state: a stage that holds for the daemon's completion may name its waiting session (decision A3, state side)

Lane: codex sol (gpt-6.2-sol), effort high. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. Estimated about 28 minutes. The row is above the floor because the invariant it protects, a stage never `Executing` with nobody working and never a fresh session beside a live one, crosses the hold predicate, the resume path and the heartbeat, and races that unit tests reach only through stand-in processes. The design below is settled; the open work is proving the state machine with tests. If the tree contradicts a decision, stop and report. A3 is built by three workers with disjoint files: you (the hold and the keep decision: steps 1 to 3), w6 (the sweep that applies it: steps 4 and 6) and w7 (the passed-completion kill, the stopped-run feedback and the texts: steps 5, 7, 8 and 9). The step numbers below are the numbers of the whole of A3 and stay the same in the three briefs.

## Problem

When a verdict lets the daemon complete the stage itself (an accepted integrity or impact-tests dispute, a findings verdict that upholds nothing), the stage is held: `NeedsAdjudication`, every dispute applied. At the stage base the hold is derived from "no session" (`orchestrator/adjudication/requeue.rs::is_verdict_held`), so the session that waited for the verdict is retired first (`orchestrator/core/verdict_resume.rs::settle_kept_session`, the `NeedsAdjudication` arm with `unapplied_dispute_count == 0`). A completion that then fails, or that the daemon cannot start, re-queues the stage for a fresh session (`requeue.rs::hand_back_held_stage`, called from `orchestrator/core/verdict_completion.rs::start_verdict_completion` and from `host_verify/verdict_complete.rs::{hand_back, give_up}`). The fresh session pays a full boot and orientation to read one failure.

After this change (you build 1 and the keep decision behind 5; w6 and w7 build the rest):

1. A verdict that holds the stage keeps the waiting session: the stage stays `NeedsAdjudication` and keeps naming it while the daemon's completion runs.
2. A passed completion completes the stage; the existing completion handling ends the session.
3. A failed completion, or one the daemon cannot start, resumes the kept session (`Stage::resume_from_verdict`) with the completion's failures in its feedback.
4. A fresh session starts only when the stage names no session.
5. A verdict that escalates (`NeedsHumanReview`), an operator hold (`stage.held`), and a kept session that stops waiting or dies, retire the session as at the stage base.

## Files you own

- `loom/src/orchestrator/adjudication/requeue.rs`
- `loom/src/orchestrator/adjudication/verdict_hold_tests.rs`
- `loom/src/orchestrator/core/verdict_apply.rs` (doc comments of `apply_pending_verdicts` and `apply_one_verdict` only)
- `loom/src/orchestrator/core/verdict_resume.rs`
- `loom/src/orchestrator/monitor/heartbeat.rs` (one new free function; step 1)

Read-only for you: the stage's frozen contract file `loom/src/orchestrator/core/event_handler/verdict_keep_contract_tests.rs` (its `mod` line in `orchestrator/core/event_handler.rs` is loom's scaffold; keep it; it sits beside `verdict_resume_contract_tests.rs` so it can reach the `pub(super)` fixtures of `event_handler/tests.rs` and `governor_tests.rs`), `loom/src/orchestrator/adjudication/mod.rs` (w4 owns it: add no re-export, so every new function stays private to its file or is reached through a name `mod.rs` already re-exports), and everything under `loom/src/commands/` (w1, w2, w3, w7). The files of w6 and w7 are not yours: `verdict_completion.rs`, `verdict_resume_tests.rs`, `event_handler/verdict_resume_contract_tests.rs` (w6); `models/stage/verdict_completion.rs`, `host_verify/**`, `completion_handler.rs`, `feedback**` (w7).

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

## Pinned interface (w6 and w7 build on it)

```rust
// loom/src/orchestrator/adjudication/requeue.rs
// is_verdict_held keeps its name, its signature and its visibility; only the formula changes (step 1).
// hand_back_held_stage(work_dir: &Path, stage_id: &str, failures: &[String]) -> anyhow::Result<bool>: signature unchanged.

// loom/src/orchestrator/core/verdict_resume.rs (impl Orchestrator)
pub(in crate::orchestrator::core) fn kept_session_waits(&self, stage: &Stage, now: DateTime<Utc>) -> bool
```

Write step 1 first (w6's sweep and w7's stopped-run test rest on the new `is_verdict_held` and on `hand_back_held_stage`), then step 3 (`kept_session_waits`), then step 2, then the tests. w6 starts beside you and calls `kept_session_waits`; it compiles once step 3 exists, within about twenty minutes.

## What to build

**Step 1.** **The hold may name a session** (`requeue.rs`).

- Take the "newest published dispute carries `applied.marker`" check from `verdict_completion.rs::is_settled_with_session` (w6 deletes that function in step 4; you do not edit that file) into a private `fn settled_by_verdict(work_dir: &Path, stage: &Stage) -> bool` in `requeue.rs`, unchanged (it skips orphaned ids with `dispute_is_orphaned`).
- `is_verdict_held(work_dir, stage)` becomes: `NeedsAdjudication`, `unapplied_dispute_count == 0`, and either no session or `settled_by_verdict`. A stage whose newest dispute a reset closed unjudged, naming a session, is not held (recorded mistake (1)). `is_held_for_completion` keeps its formula. Rewrite both doc comments and the module doc ("no session" goes).
- `hand_back_held_stage(work_dir, stage_id, failures) -> Result<bool>` keeps its signature and lock. Inside the one `update_stage` write, on a stage still `NeedsAdjudication`: no session gives `try_transition(Queued)` as at the stage base; a session and `!s.held` gives `s.resume_from_verdict(&session)`; a session and an operator hold changes nothing (the sweep retires that session first, step 4). It returns true when the saved stage is `Queued`, or `Executing` naming the session it resumed. The failures are appended after either move, as at the stage base. Log `resumed the waiting session with the verdict completion's failures` for a resume and keep the stage base's line for a re-queue.
- After a resume, `hand_back_held_stage` refreshes the stage heartbeat for the resumed session, as the verdict-apply resume does (`verdict_resume.rs::refresh_resume_heartbeat`): the resumed session is usually inside a 540 s wait whose heartbeat can be older than the 300 s hung timeout (`models/stage/mod.rs::DEFAULT_HUNG_TIMEOUT_SECS`), and the stage is `Executing` again. One copy of that logic: move the body of `refresh_resume_heartbeat` into a free function in `orchestrator/monitor/heartbeat.rs` (a `pub mod`, so both callers reach it without a re-export), `pub fn refresh_for_resume(work_dir: &Path, stage_id: &str, session_id: &str, activity: &str) -> anyhow::Result<()>`, reading and writing through `super::heartbeat_store`. The method keeps its name and its warning and calls it with `"resumed after a verdict"`; `hand_back_held_stage` calls it with `"resumed after a failed verdict completion"` after the stage write and logs a failure with `tracing::warn!` without failing. `heartbeat.rs` is 367 lines at the stage base; stay under 400.

**Step 3.** **Whether a kept session still waits** (`verdict_resume.rs`). Add

```rust
/// How long a kept session may go without holding the verdict-wait lease
/// before the sweep retires it: one full wait call plus a model turn.
const KEPT_WAIT_GRACE_SECS: i64 = MAX_VERDICT_WAIT_SECS as i64 + 120;

/// The session the stage names, kept through a verdict hold, still waits:
/// the stage is not operator-held, the record is a Running Stage session,
/// backend.is_session_alive is Ok(true), and its lease probes Held or its
/// stage heartbeat names it and is younger than KEPT_WAIT_GRACE_SECS at
/// now. Every error counts as "does not wait".
pub(in crate::orchestrator::core) fn kept_session_waits(&self, stage: &Stage, now: DateTime<Utc>) -> bool
```

The visibility is pinned: `verdict_resume.rs` is the child module `resume` of `verdict_apply` (`#[path = "verdict_resume.rs"] mod resume;`), so `pub(super)` would stop at `core::verdict_apply`, and step 4 calls the method from `core::verdict_completion`, a sibling. `event_handler/stage_takedown.rs::retire_stage_agents` uses the same spelling for the same reason.

Reuse `waiting_session_to_keep`'s checks by extracting the shared part (record type, status, liveness) into one private helper; do not copy it.

**Step 2.** **Keep the session at the hold** (`verdict_resume.rs::settle_kept_session`). For `NeedsAdjudication` with `unapplied_dispute_count == 0` and `!stage.held`: call `refresh_resume_heartbeat` and return `None` without retiring. `NeedsAdjudication` with `stage.held`, `NeedsHumanReview` and `Queued` retire as at the stage base. Update the doc comments of `settle_kept_session`, the module, and `apply_one_verdict` and `apply_pending_verdicts` in `verdict_apply.rs`.

Keep every file under 400 lines and every function under 50.

## Tests to write

In `verdict_hold_tests.rs`:

- `hand_back_resumes_the_session_a_held_stage_names`: `Executing`, same session, feedback lists the failures after the notice, and the stage heartbeat names the session with a timestamp no older than the call.
- `hand_back_leaves_an_operator_held_stage_with_a_session_alone`: `Ok(false)`, stage file byte for byte unchanged.
- `a_session_on_a_stage_whose_newest_dispute_was_closed_unjudged_is_not_verdict_held`.
- `a_session_on_a_stage_whose_newest_dispute_carries_its_applied_marker_is_verdict_held`: the same stage with the marker is held, with the session still named.

The sweep tests that exercise your steps 2 and 3 through a stand-in process (`the_sweep_keeps_a_kept_session_between_wait_calls` and its siblings) are w6's, in `verdict_resume_tests.rs`. They compile and pass only once your steps 1 to 3 are in; run the tests below when they are.

## Check before reporting

```bash
CARGO_TARGET_DIR="$TMPDIR/w5-target" cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::verdict_hold
CARGO_TARGET_DIR="$TMPDIR/w5-target" cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::
CARGO_TARGET_DIR="$TMPDIR/w5-target" cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::verdict
CARGO_TARGET_DIR="$TMPDIR/w5-target" cargo test --manifest-path loom/Cargo.toml --test maintainability
rustfmt --edition 2021 <each file you changed>
```

The third command runs w6's sweep tests and the frozen `event_handler::verdict_keep_contract_tests` as well; a failure in a file you do not own is w6's or w7's to fix: name the test and the first error in your report. The test profile does not compile until the workers whose items the stage's frozen contract files call have written them: w1 `expand_contract_ids` and `record_filing`, w3 its re-export of `record_filing` in verdict_wait.rs (the frozen `verdict_filing_contract_tests.rs` reaches it as `super::verdict_wait::record_filing`), w2 a `pub(crate)` `block_line` and w4 `slot_for`. Each writes that item first (within about ten minutes). Until the profile compiles, check your files with `cargo check --manifest-path loom/Cargo.toml --lib` and `rustfmt`, then run the tests. If the test profile still fails only in a file you do not own when your work is done, name the file and the first error in your report.

## Traps

- Every path that moves a stage towards `Executing` checks `held` on the fresh copy inside the write (recorded mistake (3)); `resume_from_verdict` alone does not.
- `hand_back_held_stage` runs in host-job application, where no backend is reachable: it never probes liveness. The sweep's `kept_session_waits` is the only liveness gate; it runs every tick, so a session that stopped waiting is retired at most one tick after its grace ends. A resumed session that turns out dead is the crash path's (`crash_handler.rs::crash_applicable` accepts `Executing`) and `coherence.rs::reconcile_executing_stages`'s.
- `retire_stage_agents` releases `stage.session` only after a confirmed kill; a survivor stays named and the next sweep tries again. Never clear `stage.session` by hand.
- `flock` descriptors in one process conflict: `hand_back_held_stage` takes the dispute lock, so never call it while holding it (see the lock-order doc in `verdict_completion.rs`).
- A crash between the verdict write and `settle_kept_session` leaves a held stage naming a live session: that is now the kept state, and the sweep keeps or retires it by `kept_session_waits`.
- Do not edit `orchestrator/adjudication/mod.rs` (w4), `host_verify/**`, `completion_handler.rs` or `models/stage/**` (w7), or `verdict_completion.rs` (w6).

## Report

Files changed; the final `is_verdict_held` and `kept_session_waits` bodies; every doc or doctrine sentence you found that this change makes false and did not rewrite; test results quoted.

## Settled by the orchestrator (supersedes the constant's path above)

`MAX_VERDICT_WAIT_SECS` now lives in `crate::models::constants::MAX_VERDICT_WAIT_SECS` (`pub const`, 540). `commands::stage` re-exports it. Import it from `crate::models::constants` in orchestrator code, never from `crate::commands` (the layering contract forbids it). The earlier stop on this point is resolved: do the whole brief. `verdict_completion.rs` (w6) already calls `kept_session_waits`; write it first so the crate compiles.
