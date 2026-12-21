Read doc/plans/briefs/tail-and-shape/common.md first.

# w3-verdict-wait: the verdict wait covers a filing still on its way and a held completion (decisions A2, A3)

Lane: agy neon (gemini-4-neon), effort medium. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. Estimated about 30 minutes. The row is above the floor because the wait's resume, refuse and hold order against relayed filings and a held completion is a stateful protocol whose fixture tests must be run and iterated to converge.

## Problem

In a stage session every `loom stage dispute-*` command travels as a relay ticket that the PostToolUse hook files after the command has exited (`relay/emit.rs::emit_ticket`, `commands/stage/dispute_transport.rs::send_via_relay`). `loom stage verdict --wait` refuses with "no open dispute" until the daemon has applied that filing, so a session must run `loom request status <id> --wait 90` in between, and one that skips it, or whose filing the daemon refused, is told to end its turn and is replaced. After this change the dispute command records its relayed filing in the verdict-wait round file (w2 adds the call; w1 writes the record and its reader), and the wait treats a recorded filing still in flight as something to wait for, reports a refused one with the reason and the complete command to run again, and never prints `resumed` while a filing is in flight.

A3 changes the hold (w6 builds the daemon side): when a verdict lets the daemon complete the stage itself, the waiting session is kept. The stage then stays `NeedsAdjudication`, still names this session, and every dispute has a verdict while the daemon's completion runs. At the stage base the wait reads that state as retirement ("the daemon completes the stage without this session"). After this change it keeps waiting, reports `pending` with a completion text at its deadline, reports `resumed` when a failed completion hands the stage back to this session (`Executing`, its feedback holding the completion's failures), and reports a completed stage as the end of this session. The Stop hook (w2) asks whether this session has a recorded filing in flight; w1 writes that query and you re-export it.

This worker is the wait protocol. Split off from it: w1 writes the round file's record of filings, `record_filing`, `has_filing_in_flight`, `check_filings` and the two refusal texts (`round.rs`, `filings.rs`, `refusals.rs`); w7 writes `held.rs` (the held-completion `pending` text) and the `resumed` text change in `report.rs`.

## Files you own

- `loom/src/commands/stage/verdict_wait.rs`
- `loom/src/commands/stage/verdict_wait/disputes.rs` (new; the orchestrator created it holding one `//!` line and declared `mod disputes;`)
- `loom/src/commands/stage/verdict_wait/tests.rs`
- `loom/src/commands/stage/mod.rs` (one re-export line only)

Read-only for you: `verdict_wait/round.rs`, `filings.rs`, `refusals.rs` and `filings_tests.rs` (w1), `verdict_wait/held.rs` and `report.rs` (w7), `refused_filing.rs`, `loom/src/commands/stage/verdict_wait_contract_tests.rs` (must keep passing) and the stage's frozen contract file `loom/src/commands/stage/verdict_filing_contract_tests.rs`. Its `mod verdict_filing_contract_tests;` line in `commands/stage/mod.rs` is derived scaffold: keep it exactly.

## Read-only context

- `verdict_wait.rs` (373 lines at eb75f61ec): `WaitRequest`, `WaitOutcome`, `run_wait`, `run_wait_within`, `session_refusal`, `open_dispute_ids`, `crashed_filings`, `dispute_lock`, `observe`, `settled`, `at_deadline`. Read it whole.
- `verdict_wait/report.rs`: `resumed`, `pending`, `busy`, `no_open_dispute`, `worker_refusal`, `worker_out`, `retired`.
- `verdict_wait/round.rs` and the interface w1 writes, pinned: `check_filings(request: &WaitRequest<'_>, round: &mut Round, stage: &Stage) -> Result<FilingCheck>` with `FilingCheck { in_flight: Vec<String>, refused: Vec<RecordedRefusal> }` in `filings.rs`; `refusals::refused_filings(stage_id: &str, refused: &[RecordedRefusal]) -> String` and `refusals::refusal_section(refused: &[RecordedRefusal]) -> String`; `record_filing` and `has_filing_in_flight` (signatures in the stage description). `Round` gains `filings()`, `add_filing` and `settle_filing` (w1).
- `verdict_wait/refused_filing.rs::latest_refused` (commit 13fb62bf6) reads the session's inbox ledger for the latest refused `file-dispute`. `report::no_open_dispute(stage_id, crashed, refused: Option<&RefusedFiling>)` names it, and `verdict_wait.rs` calls both where it refuses for no open dispute. That path serves a filing nothing recorded; keep it.
- `fs/inbox/status.rs::request_status`, `fs/inbox/write.rs::write_entry` and `fs/inbox/ledger.rs::{append_ledger, LedgerRecord, LedgerOutcome}`: the test fixtures use these. `commands/stage/verdict_wait_contract_tests.rs` and `tests.rs::Fixture` show the stage, session and scratch fixture.

## What to build

Do the steps in this order.

1. Extraction, before any new logic, to keep `verdict_wait.rs` under 400 lines: move `open_dispute_ids`, `crashed_filings` and `dispute_lock` from `verdict_wait.rs` into `verdict_wait/disputes.rs`, `pub(super)`, bodies unchanged.
2. Re-exports. In `verdict_wait.rs`: `pub(super) use filings::record_filing;` (so `commands/stage/dispute_transport.rs` reaches it as `super::verdict_wait::record_filing`) and `pub(crate) use filings::has_filing_in_flight;`. In `commands/stage/mod.rs`, `pub(crate) use verdict_wait::has_filing_in_flight;` beside the `MAX_VERDICT_WAIT_SECS` re-export, so w2 calls `crate::commands::stage::has_filing_in_flight`. Add these as soon as w1's `filings.rs` holds the two functions (w1 writes them within about ten minutes; check by reading the file); until then continue with step 3 and compile later.
3. `run_wait_within`, `settled` and `observe`:
   - After `round.add(open_dispute_ids(...))`, load the stage once and run `check_filings`.
   - The early refusal becomes: when `round.is_empty()`, no filing is in flight and the stage is `Executing`: save the round (the refused filings have left it), then return `WaitOutcome::Refused(refusals::refused_filings(stage_id, &check.refused))` when any filing was refused, else the call `report::no_open_dispute(stage_id, crashed, refused.as_ref())` with `latest_refused`, unchanged.
   - Otherwise go on as at the stage base (worker refusal, lease, `round.save()`, loop). Each poll in `settled` runs `check_filings` again, saves the round when it changed, and passes `in_flight: bool` to `observe`.
   - `observe`: the `Executing` arm that yields `Observation::Resumed` also requires no filing in flight; with one in flight it is `Observation::Waiting`. The other arms do not change.
   - The refused filings seen during a call are appended, through `refusals::refusal_section`, to the text of whichever outcome the call returns (`resumed`, `pending`, `retired`, `busy`), so a refusal is reported once and then leaves the round.
4. The held completion (A3). In `observe`, after the session check:
   - `NeedsAdjudication` with `unapplied == 0` and the stage naming this session is `Observation::Waiting`, never `Retired`. Remove the arm that printed "every dispute has a verdict and the daemon completes the stage without this session".
   - `Completed` is `Observation::Retired` with the reason `the daemon's completion run passed and completed the stage; end your turn, and the daemon ends this session`.
   - `Executing` naming this session with no open dispute and no filing in flight stays `Resumed`: a failed held completion resumes this session, and `report::resumed` prints the stage feedback, where the hand-back appended the completion's failures (`orchestrator/adjudication/feedback/completion.rs::append_completion_failures`). w7 checks that `resumed` prints them for this case and changes `report.rs` when it does not; you change no arm here.
   - At the deadline, `at_deadline` reports `held::completion_pending(work_dir, stage_id, secs)` instead of `report::pending` when the stage is `NeedsAdjudication`, names this session and has `unapplied == 0`. w7 writes `held::completion_pending` and its text in `verdict_wait/held.rs` (pinned: `pub(super) fn completion_pending(work_dir: &Path, stage_id: &str, secs: u64) -> String`; it is the `pending:` paragraph that says the daemon runs the stage's completion and that this session is kept while it runs). Add the call once `held.rs` holds the function (w7 writes it first, within about ten minutes); until then compile with the rest.
5. Keep `verdict_wait.rs` under 400 lines and every function under 50 lines. The `resumed` clause and the `pending` texts live in `report.rs` and `held.rs` (w7); you change neither.

## Tests to write

The plan's integration-verify stage requires `a_failed_held_completion_resumes_the_session` by name (its acceptance checks `a_failed_held_completion_resumes_the_session ... ok`): the name is pinned there and must not change.

In `verdict_wait/tests.rs`, beside the existing fixtures:

- `a_recorded_filing_in_flight_is_waited_for`: stage `Executing` naming the session, no dispute, a recorded filing whose inbox entry exists (`write_entry`): with a clock that passes the deadline the outcome is `Pending`, never `Refused` or `Resumed`.
- `an_executing_stage_with_a_filing_in_flight_is_not_resumed`: the same, with an applied earlier dispute in the round: the outcome is not `Resumed`.
- `a_refused_recording_ends_with_its_command`: ledger `Refused` with reason "frozen file changed": `Refused`, the text holds the reason, its last line equals the recorded command, and a second call no longer reports it.
- w1 raises the round file's version to 2, and a version-1 file then loads as an empty round. In `a_rerun_reports_the_verdict_from_the_earlier_call` (verdict_wait/tests.rs, yours) the literal that writes the round file before the call carries `"v": 1`: change it to `"v": 2` (`ROUND_VERSION` is private to round.rs) and change no assertion.
- Replace `held_completion_reports_retired` with `a_held_completion_keeps_the_session_waiting`: stage `NeedsAdjudication` naming the session, dispute 1 applied during the wait (the same `apply` call with the same accept verdict, escape-sequence reasoning included); with a clock past the deadline the outcome is `Pending`, its text holds `the daemon runs the stage's completion` and no escape character, and the lease is free afterwards. This replaces an assertion in a test file at the stage base; the stage's INTEGRITY line expects it.
- `a_completed_held_stage_ends_the_session`: the stage moves to `Completed` during the wait: `Retired` whose text holds `completed the stage`.
- `a_failed_held_completion_resumes_the_session`: during the wait the stage moves from `NeedsAdjudication` to `Executing` naming the session and the feedback gains the completion failure `acceptance-0: exit 1` through `append_completion_failures`: `Resumed`, and its text holds `acceptance-0: exit 1` (this needs w7's `report::resumed` change; if it prints the failures already, say so).

## Check before reporting

```bash
CARGO_TARGET_DIR="$TMPDIR/w3-target" cargo test --manifest-path loom/Cargo.toml --lib commands::stage::verdict
CARGO_TARGET_DIR="$TMPDIR/w3-target" cargo test --manifest-path loom/Cargo.toml --test maintainability
rustfmt --edition 2021 <each file you own>
```

The first command also runs `verdict_wait_contract_tests`, w1's `filings_tests` and the frozen `verdict_filing_contract_tests`; all must pass. The test profile does not compile until the workers whose items the stage's frozen contract files call have written them: w1 `expand_contract_ids` and `record_filing`, w3 its re-export of `record_filing` in verdict_wait.rs (the frozen `verdict_filing_contract_tests.rs` reaches it as `super::verdict_wait::record_filing`), w2 a `pub(crate)` `block_line` and w4 `slot_for`. Each writes that item first (within about ten minutes). Until the profile compiles, check your files with `cargo check --manifest-path loom/Cargo.toml --lib` and `rustfmt`, then run the tests. If the test profile still fails only in a file you do not own when your work is done, name the file and the first error in your report.

## Traps

- "Keeping a Waiting Session Opened Three Wrong Retire and Resume Paths" (`mistakes/adjudication-autonomy-deadlock.md`): a reader that acts on "nothing is open" must also count work not yet published. A filing in flight is such work: `resumed` while one is in flight sends the session on with a verdict still to come.
- A lease held during a long in-flight window is correct: the daemon probes the lease only when it applies a verdict.
- Never wait past `MAX_VERDICT_WAIT_SECS`; the deadline handshake (`at_deadline`) does not change.
- "No Watchdog Covered 'Executing With Nobody Working'" (`mistakes/adjudication-autonomy-deadlock.md`): the daemon resumes this session on a failed held completion while the session still waits, so a wait that reported `Retired` for a held stage would leave a stage `Executing` with nobody working. A held stage naming this session is `Waiting`, whatever its job state.
- `Round` writes go through `save` (temp file then rename) only.
- Do not touch `dispute_transport.rs` or `dispute_next_step.rs` (w2), `report.rs` or `held.rs` (w7), `orchestrator/**` (w5, w6, w7) or `commands/hook/**` (w2).

## Report

Files changed; the exact text of the `pending` paragraph you call from `held.rs` if you changed its call site; whether `report::resumed` printed the completion failures without w7's change (file:line); test results quoted; anything left open.
