Read doc/plans/briefs/tail-and-shape/common.md first.

# w2-filing-stop: a relayed filing is recorded and its next step is one command (A2, filing side); the Stop hook keeps a session that waits for a dispute (A2)

Lane: agy helium (gemini-helium), effort high. You write the first implementation; a Claude worker fixes any failing test or finding afterwards. Estimated about 30 minutes. Every decision below is settled; if the tree contradicts one, stop and report. Two parts that share no file and no decision: Part A (the dispute command records its filing and prints one next step, `commands/stage/dispute_*`) and Part B (the Stop hook, `commands/hook/idle_stop*`). Both consume functions that w1 writes in its first minutes (`record_filing`, `has_filing_in_flight`) and w3 re-exports; do Part B step 0 first, then Part A, then the rest of Part B.

## Problem

Part A. After a relayed dispute filing the session is told to confirm the filing with `loom request status <id> --wait 90` and only then run `loom stage verdict <stage> --wait 540`. w3 makes the wait cover a filing still on its way, provided the dispute command records the filing (w1 writes the record). You make the relay path record it and shorten the printed next step. `dispute_transport.rs` was 399 lines at e15c51f46, so an extraction comes first.

Part B. `loom hook idle-stop` (`loom/src/commands/hook/idle_stop.rs`) decides whether an unattended stage session may end its turn. It acts only on a stage that is `Executing` and names the session (`stop_role`); for any other status it lets the session stop. A session that filed a dispute sits on a `NeedsAdjudication` stage, so nothing stops it from ending its turn instead of running `loom stage verdict <stage> --wait 540`, and a session that ends its turn is retired when the verdict applies (no verdict-wait lease) and replaced by a fresh one. After A3 the same holds while the daemon runs a held stage's completion: the stage stays `NeedsAdjudication` and names the session. After this change the hook refuses that turn end and names the wait command, while the stage names the session and (a) is `NeedsAdjudication` or (b) is `Executing` with a dispute filing of this session still on its way to the daemon.

The block is bounded. "The Idle-Stop Background Notice Re-Armed on Every Heartbeat" (`doc/loom/knowledge/mistakes/stage-throughput.md`) records a block whose only limit was a heartbeat change. This block has three limits: it never fires while a `loom stage verdict --wait` of the session runs (the verdict-wait lease probes `Held`); it fires only when the session's heartbeat moved since the last dispute block (the session ran a command since); and it fires at most `MAX_DISPUTE_WAIT_BLOCKS = 20` times per session (20 waits of 540 s exceed any completion).

## Files you own

Part A:

- `loom/src/commands/stage/dispute_transport.rs`
- `loom/src/commands/stage/dispute_wording.rs` (new)
- `loom/src/commands/stage/dispute_next_step.rs`
- `loom/src/commands/stage/dispute_next_step_tests.rs`
- `loom/src/commands/stage/dispute_criteria_tests.rs` (one assertion, only if it fails: see Traps)

Part B:

- `loom/src/commands/hook/idle_stop.rs`
- `loom/src/commands/hook/idle_stop_dispute.rs` (new)
- `loom/src/commands/hook/idle_stop_dispute_tests.rs` (new)

Read-only for you: the stage's frozen contract file `loom/src/commands/hook/idle_stop_dispute_contract_tests.rs` (its `mod` line in `commands/hook/mod.rs` is loom's scaffold; keep it), `idle_stop_tests.rs`, `idle_stop_contract_tests.rs` and `idle_stop_writer.rs` (they must keep passing unchanged).

## Read-only context

Part A:

- `dispute_transport.rs`: `Dispute` (private fields), `impl Dispute` with `wording` and `subject`, the free functions `contract_subject` and `criterion_subject`, the struct `Wording`, then `send`, `send_via_socket`, `send_via_relay`, `queue_dispute`, `handle_response`.
- `relay/emit.rs::RelayContext`: `pub session_id: String`, `pub scratch_dir: PathBuf`.
- The interface w1 writes in `verdict_wait/filings.rs` and w3 re-exports from `verdict_wait.rs` (pinned; do not write it): `super::verdict_wait::record_filing(scratch_dir: &Path, stage_id: &str, session_id: &str, request_id: &str, command_line: &str) -> anyhow::Result<()>`.
- `dispute_next_step.rs`: `next_step`, `relayed_next_step`, `relayed_report`, `queued_report`, `wait_steps`. `dispute_next_step_tests.rs` pins them; its test `an_unapplied_filing_is_confirmed_before_the_verdict_wait` asserts the confirmation step comes before the wait (`confirmed < wait`).
- `shell_words::join` quotes arguments for a POSIX shell.

Part B:

- `idle_stop.rs` (323 lines at e15c51f46): `StopFacts`, `decide`, `emit_idle_stop`, `idle_stop_line`, `block_line`, `StopRole`, `block_reason`, `stop_role`, `children_quiet`, `Marker`, `read_marker`, `marker_facts`, `write_marker`. Read it whole. `idle_stop_writer.rs` shows how a second decision lives in a child module declared with `#[path = "idle_stop_writer.rs"] mod writer;`.
- `crate::fs::verdict_wait_lease::{probe, LeaseProbe}`: `probe(scratch_dir, stage_id, session_id)`.
- `crate::orchestrator::adjudication::unapplied_dispute_count(work_dir, &stage)`.
- `crate::commands::stage::has_filing_in_flight(work_dir: &Path, scratch_dir: &Path, stage_id: &str, session_id: &str) -> bool`: w1 writes it in `verdict_wait/filings.rs` and w3 re-exports it from `commands/stage/mod.rs`; read-only, and false on any doubt.
- `crate::fs::session_files::load_session_exact`, `crate::fs::stage_store::load_stage`, `crate::orchestrator::monitor::{heartbeat_path, read_heartbeat}`.

## What to build

### Part A: the filing path

1. Extraction. Move `impl Dispute { fn wording, fn subject }`, `contract_subject`, `criterion_subject` and `struct Wording` (from `fn wording` through the end of `struct Wording`) into `dispute_wording.rs`, unchanged. Declare it from `dispute_transport.rs` with `#[path = "dispute_wording.rs"] mod wording;` and `use wording::Wording;`. A child module sees the parent's private fields, so the moved `impl Dispute` compiles as it is; give `wording` and `subject` `pub(super)` visibility and `Wording` and its fields `pub(super)`. Do not touch `commands/stage/mod.rs`. Compile.
2. Recording. Add to `dispute_wording.rs`, `pub(super)`:

   ```rust
   /// The command this process runs, as `loom <args>`, quoted for a POSIX shell.
   fn invoked_command(args: impl IntoIterator<Item = String>) -> String
   ```

   It drops the first argument (the binary path) and returns `"loom " + shell_words::join(rest)`. In `send_via_relay`, after `context.emit(...)` returns `line`, call `super::verdict_wait::record_filing(&context.scratch_dir, &dispute.stage_id, &context.session_id, &line.id, &wording::invoked_command(std::env::args()))`. A failure must not fail the command (the ticket is already written): write to `sink.stderr()` the line `loom could not record this filing for \`loom stage verdict\` (<error>): run \`loom request status <id> --wait 90\` before \`loom stage verdict <stage> --wait 540\`.` and go on.
   If `record_filing` does not exist yet when you compile, w1 has not reached its Part B step 1, or w3 has not added the re-export: finish steps 1, 3 and 4 first and compile again. If it is still missing when everything else is done, leave the call out, report it, and stop: the orchestrator adds it after w1 and w3 return.
3. Next step after a relayed filing. Replace the body of `relayed_next_step` with:

   ```text
   Do not end your turn. File every other dispute you have, each kind with its own command, then run `loom stage verdict {stage_id} --wait 540` in the foreground, with a shell-call timeout longer than 540 s (again while it prints `pending`). It waits until the daemon has filed this request ({request_id}) and applied every verdict, then prints what changed; continue with what it prints. A session that ends its turn instead is retired when the verdict is applied, and a fresh session starts {successor}. Do not run `loom stage complete` while a dispute is open.
   ```

   `next_step` (socket filing) and `queued_report` keep their text. `wait_steps` stays for those two.
4. Keep `dispute_transport.rs` under 400 lines and every function under 50 lines.

### Part B: the Stop hook

0. First, before anything else, make `block_line` `pub(crate)` with its current signature and compile (`cargo check --manifest-path loom/Cargo.toml --lib`): the stage's frozen contract calls it, and no worker of this stage can build the test profile until it is reachable.
1. In `idle_stop_dispute.rs`, declared from `idle_stop.rs` as `#[path = "idle_stop_dispute.rs"] mod dispute;`:

   ```rust
   /// How many times one session is told to wait for its dispute instead of stopping.
   pub(crate) const MAX_DISPUTE_WAIT_BLOCKS: u32 = 20;
   const DISPUTE_MARKER_NAME: &str = ".dispute-stop";

   /// What the session waits for.
   #[derive(Debug, Clone, Copy, PartialEq, Eq)]
   pub(crate) enum Awaiting { Filing, Verdict, Completion }

   #[derive(Debug, Clone, Copy, PartialEq, Eq)]
   pub(crate) struct DisputeStopFacts {
       pub awaiting: Awaiting,
       /// A verdict wait of this session holds the lease.
       pub wait_running: bool,
       pub children_quiet: Option<bool>,
       pub worked_since_last_block: bool,
       pub blocks_so_far: u32,
   }

   /// The reason to block with, or None to let the session stop.
   pub(crate) fn decide_dispute(stage_id: &str, facts: &DisputeStopFacts) -> Option<String>

   /// What the stage asks of this session: None when it waits for no
   /// dispute outcome, so the idle decision applies.
   pub(super) fn awaiting(work_dir: &Path, scratch: &Path, stage: &Stage, session_id: &str) -> Option<Awaiting>
   ```

   - `awaiting`: `None` unless `stage.session` names `session_id`. `NeedsAdjudication` with `unapplied_dispute_count > 0` is `Verdict`; `NeedsAdjudication` otherwise is `Completion`; `Executing` with `has_filing_in_flight(work_dir, scratch, &stage.id, session_id)` is `Filing`; anything else is `None`.
   - `decide_dispute` returns `None` when `wait_running`, when `children_quiet != Some(true)`, when `!worked_since_last_block`, or when `blocks_so_far >= MAX_DISPUTE_WAIT_BLOCKS`. Otherwise the reason, one paragraph:

     ```text
     Stage <stage_id> <what>, and this session waits for it. Do not end your turn: run `loom stage verdict <stage_id> --wait 540` in the foreground, with a shell-call timeout longer than 540 s, again while it prints `pending`, and continue with what it prints. A session that ends its turn here is retired, and the stage goes to a fresh session.
     ```

     `<what>`: `Filing` gives `has a dispute filing on its way to the daemon`; `Verdict` gives `has a dispute the adjudicator has not ruled on`; `Completion` gives `is held while the daemon runs its completion`.
   - The dispute marker `<scratch>/.dispute-stop` holds two lines, the block count and the heartbeat timestamp (RFC 3339), written with `publish_in_dir` at mode 0600 and read with `read_bounded_at` (256 bytes), as `read_marker` and `write_marker` do for `.idle-stop`. A missing marker is `(0, true)`; an unreadable or malformed one counts as spent: `(MAX_DISPUTE_WAIT_BLOCKS, false)`. Do not change the `.idle-stop` marker or its format.
2. In `idle_stop_dispute.rs` add the dispute branch as one helper:

   ```rust
   /// The dispute decision for this stop: None when the stage asks this
   /// session for no dispute outcome (the idle decision then runs), Some(None)
   /// to let the session stop, Some(Some(json)) to block. The caller holds the
   /// scratch-directory lock and has checked that the heartbeat names this
   /// session and stage.
   pub(super) fn dispute_block(work_dir: &Path, scratch: &Path, scratch_fd: &OwnedFd, stage: &Stage, session_id: &str, heartbeat_at: DateTime<Utc>, children_quiet: Option<bool>) -> Option<Option<String>>
   ```

   It returns `None` unless `awaiting(...)` is `Some` and the session record (`load_session_exact`) is `SessionType::Stage` or `SessionType::Knowledge`. Otherwise it builds `DisputeStopFacts` (`wait_running` is `probe(scratch, &stage.id, session_id) == LeaseProbe::Held`; the marker facts from `.dispute-stop` read through `scratch_fd`), calls `decide_dispute`, writes the incremented marker only when it blocks, and returns the block JSON (`{"decision":"block","reason":...}`, built as `block_line` builds it) or `Some(None)`.
3. In `idle_stop.rs::block_line`, the order becomes:
   - Load the stage once (`crate::fs::stage_store::load_stage`; an error or a stage whose id differs is `None`, as `stop_role` treats it at the stage base) and compute `children_quiet` with the existing helper.
   - Lock the scratch directory, read the heartbeat and check it names this session and stage (the existing code, unchanged).
   - `if let Some(answer) = dispute::dispute_block(work_dir, scratch, &scratch_fd, &stage, session_id, heartbeat.timestamp, children_quiet) { return answer; }`
   - Only then the idle path: `let role = stop_role(&stage, work_dir, session_id)?;`, `host_job_live`, the `.idle-stop` marker facts, `StopFacts`, `block_reason` and the marker write, unchanged.

   `stop_role` must not return early before the dispute branch: at the stage base `block_line` opens with `let role = stop_role(...)?;`, and `stop_role` returns `None` for any status but `Executing`, so a `NeedsAdjudication` stage would never reach the dispute branch. Change `stop_role` to take the loaded `&Stage` instead of loading it again, with its checks otherwise unchanged. The idle decision then never runs for a stop the dispute branch answered, so a session waiting for a dispute is never told to "finish, dispute or block". When `dispute_block` returns `None`, the existing path runs unchanged. The frozen contract calls `crate::commands::hook::idle_stop::block_line(work_dir, stage_id, session_id, scratch, 0)`.
4. `dispute_block` is required, not optional: `block_line` is 47 lines at the stage base, so the branch cannot sit inline. The stage's wiring checks look for `dispute::dispute_block(` in `idle_stop.rs` and `decide_dispute(` in `idle_stop_dispute.rs`. Keep `idle_stop.rs` under 400 lines and every function under 50 lines; if `block_line` still passes 50, move the idle tail (from `stop_role` to the marker write) into a private `idle_block` helper in `idle_stop.rs`.

## Tests to write

Part A, in `dispute_next_step_tests.rs`:

- Replace `an_unapplied_filing_is_confirmed_before_the_verdict_wait` with `a_relayed_filing_goes_straight_to_the_verdict_wait`: the relayed text names `loom stage verdict <stage> --wait 540`, names the request id, and does not contain `loom request status`. Keep the assertions on "Do not end your turn" and the absence of "is now in NeedsAdjudication". This changes an assertion in a test file at the stage base; the stage's INTEGRITY line expects it.
- `invoked_command_drops_the_binary_and_quotes_each_argument`, in an inline `#[cfg(test)] mod tests` at the bottom of `dispute_wording.rs` (module path `commands::stage::dispute_transport::wording::tests`). It asserts that `shell_words::split` of the result, after the leading `loom`, gives back the arguments, for an argument with a space and a single quote.

Part B, in `idle_stop_dispute_tests.rs` (declared from `idle_stop_dispute.rs` with `#[cfg(test)] #[path = "idle_stop_dispute_tests.rs"] mod tests;`), using the `StopFixture` pattern of `idle_stop_tests.rs` where you need files:

- `each_limit_lets_the_session_stop`: `decide_dispute` with `wait_running`, with children `Some(false)` and `None`, with `!worked_since_last_block`, and at the cap: `None` each.
- `the_reason_names_the_stage_the_wait_and_what_is_awaited`: one per `Awaiting` value.
- `a_needs_adjudication_stage_blocks_once_per_heartbeat_up_to_the_cap`: across three heartbeat changes it blocks three times; with the same heartbeat it does not; with the marker at the cap it does not.
- `a_running_wait_is_never_blocked`: the lease held through `VerdictWaitLease::acquire` gives no block.
- `a_stage_naming_another_session_uses_neither_decision`.
- `an_executing_stage_without_a_filing_in_flight_keeps_the_idle_decision`: the existing idle reason comes back.

## Check before reporting

```bash
CARGO_TARGET_DIR="$TMPDIR/w2-target" cargo test --manifest-path loom/Cargo.toml --lib commands::stage::dispute
CARGO_TARGET_DIR="$TMPDIR/w2-target" cargo test --manifest-path loom/Cargo.toml --lib commands::hook::idle_stop
CARGO_TARGET_DIR="$TMPDIR/w2-target" cargo test --manifest-path loom/Cargo.toml --test maintainability
rustfmt --edition 2021 <each file you own>
```

The second command runs `idle_stop_tests`, `idle_stop_contract_tests` and the frozen `idle_stop_dispute_contract_tests`; all must pass. Quote the result lines. The test profile does not compile until the workers whose items the stage's frozen contract files call have written them: w1 `expand_contract_ids` and `record_filing`, w3 its re-export of `record_filing` in verdict_wait.rs (the frozen `verdict_filing_contract_tests.rs` reaches it as `super::verdict_wait::record_filing`), w2 a `pub(crate)` `block_line` and w4 `slot_for`. Each writes that item first (within about ten minutes). If `record_filing` or `has_filing_in_flight` does not exist yet when you compile, w1 or w3 has not reached it: build and test everything else, compile again, and if it is still missing when you are done, leave that call out, report it and stop. Until the profile compiles, check your files with `cargo check --manifest-path loom/Cargo.toml --lib` and `rustfmt`, then run the tests. If the test profile still fails only in a file you do not own when your work is done, name the file and the first error in your report.

## Traps

Part A:

- The relay line must stay the last line of stdout: write every new text to `sink.stderr()`, never `println!` in the relay path (`relay/emit.rs::emit_ticket`).
- `dispute_criteria_tests.rs` drives `send` in relay mode with a temporary scratch directory; recording writes the round file there, which is expected. Its test of the relayed filing asserts that stderr contains `loom request status` (about line 260 at 3d7d3271f). The relay notice printed before your next step names that command in its recovery advice, so the assertion should still hold; run the file's tests after step 3. If that one assertion fails, replace it by an assertion that stderr does not order `loom request status` before `loom stage verdict stage-a --wait 540`, change nothing else in the file, and name the edit in your report.
- `format!` needs literal braces doubled.
- Do not touch `dispute_kinds.rs` (w1) or anything under `verdict_wait/` (w1, w3, w7).

Part B:

- The hook never fails a turn end through an error: every read failure means "do not block", except the marker, which counts as spent.
- Take the scratch-directory `flock` before reading either marker, as `block_line` does, so two stops cannot count one heartbeat twice.
- A wait run in the background holds the lease too; that is why `wait_running` suppresses the block.
- Do not touch `commands/stage/**` outside Part A's files, or `orchestrator/**` (w4, w5, w6, w7).

## Report

Files changed; whether the `record_filing` call is in; the new next-step text as printed; the reason text as printed for each `Awaiting` value; test results quoted; anything left open.
