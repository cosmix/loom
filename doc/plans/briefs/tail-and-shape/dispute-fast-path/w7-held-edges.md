Read doc/plans/briefs/tail-and-shape/common.md first.

# w7-held-edges: a passed completion ends the kept session, a stopped run tells it what to do, the texts A3 makes false, and the wait's held-completion text (decisions A2, A3)

Lane: agy neon (gemini-4-neon), effort medium. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. Estimated about 32 minutes. The row is above the floor because the tests of steps 7 and 9 build a daemon fixture around a stand-in process and a recorded dispute, whose setup the brief points to but cannot spell out and which converges only by running it. Every other decision below is settled; if the tree contradicts one, stop and report.

## Problem

When a verdict lets the daemon complete the stage itself (an accepted integrity or impact-tests dispute, a findings verdict that upholds nothing), the stage is held: `NeedsAdjudication`, every dispute applied. At the stage base the hold is derived from "no session" (`orchestrator/adjudication/requeue.rs::is_verdict_held`), so the session that waited for the verdict is retired first (`orchestrator/core/verdict_resume.rs::settle_kept_session`, the `NeedsAdjudication` arm with `unapplied_dispute_count == 0`). A completion that then fails, or that the daemon cannot start, re-queues the stage for a fresh session (`requeue.rs::hand_back_held_stage`, called from `orchestrator/core/verdict_completion.rs::start_verdict_completion` and from `host_verify/verdict_complete.rs::{hand_back, give_up}`). The fresh session pays a full boot and orientation to read one failure.

After this change (w5 builds 1 to 3 and w6 builds 4 and 6; you build the edges of 2, 3 and 5 (steps 5, 7, 8 and 9), and the wait-side text (steps 10 and 11):

1. A verdict that holds the stage keeps the waiting session: the stage stays `NeedsAdjudication` and keeps naming it while the daemon's completion runs.
2. A passed completion completes the stage; the existing completion handling ends the session.
3. A failed completion, or one the daemon cannot start, resumes the kept session (`Stage::resume_from_verdict`) with the completion's failures in its feedback.
4. A fresh session starts only when the stage names no session.
5. A verdict that escalates (`NeedsHumanReview`), an operator hold (`stage.held`), and a kept session that stops waiting or dies, retire the session as at the stage base.

A3 is built by w5 (the hold and the keep decision: steps 1 to 3), w6 (the sweep: steps 4 and 6) and you. The step numbers are those of the whole of A3. You also own the two wait-side files that carry A3's text: `verdict_wait/held.rs` (the `pending` paragraph while the daemon runs a held completion) and `verdict_wait/report.rs` (the `resumed` paragraph). w3 calls `held::completion_pending` from the wait.

## Files you own

- `loom/src/models/stage/verdict_completion.rs`
- `loom/src/host_verify/verdict_complete.rs` (doc comments, and the stopped-run feedback of step 9)
- `loom/src/host_verify/verdict_complete_tests.rs` (one new test; step 9)
- `loom/src/host_verify/verdict_reuse.rs` (doc comments only)
- `loom/src/host_verify/apply.rs` (the `Applied::HandedBack` arm of `describe` only)
- `loom/src/orchestrator/adjudication/feedback/completion.rs` (`completion_failures_section` text only)
- `loom/src/orchestrator/adjudication/feedback.rs` (the inline test `completion_failures_follow_the_verdict_notice` only)
- `loom/src/orchestrator/core/completion_handler.rs` (`retire_completed_stage_session` and one test `mod` line; step 7)
- `loom/src/orchestrator/core/completion_retire_tests.rs` (new; step 7)
- `loom/src/commands/stage/verdict_wait/held.rs` (new; the orchestrator created it holding one `//!` line and declared `mod held;` in `verdict_wait.rs`)
- `loom/src/commands/stage/verdict_wait/report.rs`

Read-only for you: the stage's frozen contract file `loom/src/orchestrator/core/event_handler/verdict_keep_contract_tests.rs`, `orchestrator/adjudication/mod.rs` (w4), `requeue.rs`, `verdict_resume.rs`, `verdict_apply.rs` and `monitor/heartbeat.rs` (w5), `verdict_completion.rs`, `verdict_resume_tests.rs` and `event_handler/verdict_resume_contract_tests.rs` (w6), `verdict_wait.rs`, `disputes.rs` and `tests.rs` (w3), and `verdict_wait/{round,filings,refusals}.rs` (w1).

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

- `verdict_wait/report.rs` (383 lines at eb75f61ec): `resumed`, `pending`, `busy`, `no_open_dispute`, `worker_refusal`, `worker_out`, `retired`. `models::dispute::strip_control` strips control characters.
- `crate::host_verify::store::load_current(work_dir, stage_id)` returns the stage's current host job record; `JobKind::VerdictComplete` is the daemon's held-completion job.

## Pinned interface

w3 calls this from `verdict_wait.rs`; write it first, within about ten minutes, and compile (`cargo check --manifest-path loom/Cargo.toml --lib`):

```rust
// loom/src/commands/stage/verdict_wait/held.rs
pub(super) fn completion_pending(work_dir: &Path, stage_id: &str, secs: u64) -> String
```

It builds the text below; `<job>` is a space followed by `(host job <id>)` when `load_current(work_dir, stage_id)` returns a record of kind `JobKind::VerdictComplete`, else empty; a read error gives the empty form.

```text
pending: every dispute of stage <stage_id> has a verdict and the daemon runs the stage's completion<job>. This session is kept while it runs. Run `loom stage verdict <stage_id> --wait <secs>` again now, in the foreground; do not end your turn. A passed completion completes the stage; a failed one resumes this session with its failures.
```

(The backticks around the command are part of the text. `<secs>` is the `secs` argument, the call's own wait length, as `report::rerun` prints it for `report::pending`.)

## What to build

Steps 5, 7, 8 and 9 below, then the wait-side text (steps 10 and 11). Step 9's test and step 7's test stand on w5's step 1 (the new `is_verdict_held`) and on `hand_back_held_stage`; they pass once w5 has written them (within about twenty minutes).

**Step 5.** **A passed completion with a session** (`models/stage/verdict_completion.rs::complete_from_verdict`). Drop the `ensure!` that refuses a stage naming a session and its doc clause. The session stays named, so `completion_handler.rs::handle_stage_completed` marks its record `Completed` and kills it. Replace the inline test `verdict_completion_refuses_a_stage_naming_a_session` with `verdict_completion_completes_a_held_stage_naming_its_waiting_session` (status `Completed`, the session still named). This changes an assertion in a test at the stage base; the stage's INTEGRITY line expects it.

**Step 7.** **A passed completion ends a kept session the daemon does not track** (`completion_handler.rs::retire_completed_stage_session`). At the stage base it kills only the session in `active_sessions`; a kept session that the daemon stopped tracking (a daemon restart while the stage was held) survives a passed completion. When `active_sessions` holds none for the stage, load the stage and the session record its `session` names (`load_session_exact`); when that record is a `Stage` or `Knowledge` session, remove its signal and kill it with `self.backend.kill_session` as for a tracked one, with the same warnings. `record_completed_stage_session_reason` runs first and has already marked the record `Completed`, so do not filter on status. Test in `completion_retire_tests.rs`, declared from `completion_handler.rs` with `#[cfg(test)] #[path = "completion_retire_tests.rs"] mod retire_tests;`: `a_completed_stage_kills_the_untracked_session_it_names` (a stand-in process from `crate::test_stand_in` recorded as the stage session, not in `active_sessions`; after `handle_stage_completed` the process is gone). Build the `Orchestrator` as `event_handler/tests.rs::orchestrator_with_kill_window` does.

**Step 8.** **Texts that A3 makes false** (decision A3; each is code, so the owner of its file rewrites it):

- `feedback/completion.rs::completion_failures_section`: "so loom tried to complete the stage on the committed tree without a session. It did not complete:" becomes "so loom tried to complete the stage on the committed tree. It did not complete:". The resumed session reads this section. Update the expected text of `feedback.rs::completion_failures_follow_the_verdict_notice` to match; that changes an assertion in a test at the stage base, and the stage's INTEGRITY line expects it.
- `host_verify/apply.rs::describe`: `Applied::HandedBack(reason) => format!("handed the stage to a fresh session: {reason}")` becomes `format!("handed the stage back: {reason}")`. No test asserts that text.
- Doc comments: `host_verify/verdict_complete.rs` (module doc, `VerdictStart` variants, `hand_back`), and `host_verify/verdict_reuse.rs` (`complete_from_run`: "leaves the stage to a fresh session" becomes "hands the stage back (`hand_back_held_stage`)"; `counted_result`: "a completion without a session" becomes "the daemon's completion of a held stage"; `run_counts`: the sentence "The kept outcomes of a failed run are held passes; the verdict completion it queues reruns them, because `kept::eligible` admits only `Complete` and `Check` and `child_complete::forget_unless_eligible` drops the stored passes." describes the kept-pass ledger, which stage gate-results deletes, and becomes "The held outcomes of a failed run are passes the stage's record of results keeps; the verdict completion it queues is a continued run that holds them again and executes only the checks that failed or have no result.").

**Step 9.** **A stopped completion tells the kept session what to do** (owner's ruling on decision A3). In `host_verify/verdict_complete.rs::apply_verdict_completion` the `JobState::Cancelled | JobState::Interrupted` arm hands back with an empty failure list, so a session resumed by it would read nothing. When the loaded `stage` names a session, pass one line instead, with `<state>` the lowercase `cancelled` or `interrupted` and `<stage-id>` the stage's id:

```text
the daemon's completion run was <state>; run `loom stage complete <stage-id>` again
```

With no session the list stays empty: `verdict_complete_tests.rs::a_cancelled_run_goes_to_a_fresh_session_without_failures` pins that and stays unchanged. Build the list in one private helper beside `hand_back`, `fn stopped_run_feedback(stage: &Stage, record: &JobRecord) -> Vec<String>`; `verdict_complete.rs` is 356 lines at c24e32a81. `hand_back` then reports that line as the `HandedBack` reason, which step 8's `describe` prints.

The wait-side text:

**Step 10.** `verdict_wait/held.rs`: `completion_pending` as pinned above. Declare a test module inline (`#[cfg(test)] mod tests`) with one test, `the_pending_text_names_the_wait_command_and_says_the_session_is_kept`: the text holds `the daemon runs the stage's completion`, `This session is kept while it runs` and `loom stage verdict <stage_id> --wait 540` for `secs` 540, and names no host job when none is current.
**Step 11.** `report.rs`, `resumed`: its first paragraph ends "the signal file is being rewritten to match." That holds when a re-queueing verdict resumes the session (`orchestrator/core/verdict_resume.rs::refresh_resumed_session` rewrites the signal) but not when a failed or unstartable held completion resumes it (`hand_back_held_stage` rewrites no signal, decision A3). Drop that clause, so the paragraph reads `resumed: stage <id> is Executing again with this session. What follows replaces what your\nsignal said about these entries.` No test pins the clause (`rg -F "being rewritten" loom/src` finds only `report.rs`). Then check that `resumed` prints the stage feedback, where `append_completion_failures` (`orchestrator/adjudication/feedback/completion.rs`) puts a failed completion's failures: if it prints the feedback only for some verdicts, make it print the completion-failures section whenever the feedback holds one, and add a test `resumed_prints_the_completion_failures`. w3's test `a_failed_held_completion_resumes_the_session` reads this text.

Keep every file under 400 lines and every function under 50.

## Tests to write

In `models/stage/verdict_completion.rs` (inline): `verdict_completion_completes_a_held_stage_naming_its_waiting_session` (step 5; replaces `verdict_completion_refuses_a_stage_naming_a_session`).

In `completion_retire_tests.rs`: `a_completed_stage_kills_the_untracked_session_it_names` (step 7).

In `host_verify/verdict_complete_tests.rs`: `a_stopped_run_resumes_the_kept_session_with_one_line`: a stage verdict-held as w5's step 1 defines it while it names a session (a published dispute carrying its `applied.marker`); for a `Cancelled` and then, on a fresh fixture, an `Interrupted` `VerdictComplete` record, `apply::apply_finished` leaves the stage `Executing` naming the session, and its feedback holds exactly one line from this change, which names the state and `loom stage complete`. `a_cancelled_run_goes_to_a_fresh_session_without_failures` passes unchanged.

In `feedback.rs`: the expected text of `completion_failures_follow_the_verdict_notice` follows step 8; the stage's INTEGRITY line expects that assertion change.

In `held.rs`: the one test of step 10.

## Check before reporting

```bash
CARGO_TARGET_DIR="$TMPDIR/w7-target" cargo test --manifest-path loom/Cargo.toml --lib models::stage::verdict
CARGO_TARGET_DIR="$TMPDIR/w7-target" cargo test --manifest-path loom/Cargo.toml --lib host_verify::verdict
CARGO_TARGET_DIR="$TMPDIR/w7-target" cargo test --manifest-path loom/Cargo.toml --lib host_verify::apply
CARGO_TARGET_DIR="$TMPDIR/w7-target" cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::completion_handler
CARGO_TARGET_DIR="$TMPDIR/w7-target" cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::feedback
CARGO_TARGET_DIR="$TMPDIR/w7-target" cargo test --manifest-path loom/Cargo.toml --lib commands::stage::verdict_wait::held
CARGO_TARGET_DIR="$TMPDIR/w7-target" cargo test --manifest-path loom/Cargo.toml --test maintainability
rustfmt --edition 2021 <each file you changed>
```

`host_verify::verdict` must pass with no edit to its existing tests (its fixtures hold sessionless stages); step 9 adds one. The test profile does not compile until the workers whose items the stage's frozen contract files call have written them: w1 `expand_contract_ids` and `record_filing`, w3 its re-export of `record_filing` in verdict_wait.rs (the frozen `verdict_filing_contract_tests.rs` reaches it as `super::verdict_wait::record_filing`), w2 a `pub(crate)` `block_line` and w4 `slot_for`. Each writes that item first (within about ten minutes). Until the profile compiles, check your files with `cargo check --manifest-path loom/Cargo.toml --lib` and `rustfmt`, then run the tests. If the test profile still fails only in a file you do not own when your work is done, name the file and the first error in your report.

## Traps

- Every path that moves a stage towards `Executing` checks `held` on the fresh copy inside the write (recorded mistake (3)); `resume_from_verdict` alone does not.
- Do not edit `host_verify/verdict_complete.rs` logic beyond step 9, or `orchestrator/adjudication/mod.rs`. In `host_verify/apply.rs`, `feedback.rs`, `feedback/completion.rs`, `verdict_reuse.rs` and `completion_handler.rs` change only what steps 7 and 8 name.
- `held.rs` and `report.rs` are the only files of `commands/stage/` you touch; the wait itself (`verdict_wait.rs`) is w3's.
- `format!` with literal braces needs them doubled; a backtick-quoted CLI placeholder in a doc comment stays in backticks.

## Report

Files changed; the exact text of `completion_pending` as printed; whether `report::resumed` printed the completion failures without a change (file:line); whether a `StageCompleted` event reaches `handle_stage_completed` for a verdict-completed stage (file:line); every doc or doctrine sentence you found that this change makes false and did not rewrite; test results quoted.
