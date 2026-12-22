Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# b2-handover: the freeze retires the writer alone

Stage `contract-beside`, worker `b2-handover`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: iteration over the serial-order tests). Builds K4, K5, D3, D8 of the design. Tree read at 3d7d3271f. Depends on b1's `companion.rs`: the main agent's foundation left its signatures with stub bodies; b1 replaces them in the same stage. Compile against the signatures. Run your tests if b1's bodies are in your worktree; otherwise finish your edits, then report the first error and the commands still to run; the orchestrator runs them.

## Files you own

- `loom/src/orchestrator/core/event_handler/contract_phase.rs`
- `loom/src/orchestrator/core/contract_budget.rs`
- `loom/src/orchestrator/core/event_handler/contract_phase_tests.rs`
- `loom/src/orchestrator/core/event_handler/contract_phase_wait_tests.rs`
- `loom/src/orchestrator/core/event_handler/stage_takedown.rs` (379 lines at d1f0d20c6: `kill_agents` becomes `pub(super)` and its doc names its second caller; nothing else; stage contract-liveness edits the file after this one)
- `loom/src/orchestrator/core/run.rs` (the one call `self.hand_off_frozen_contract_phases();` replaced by `self.retire_frozen_writers();` and, after it, b1's `self.respawn_missing_writers();`)
- `loom/src/commands/stage/state.rs` (390 lines at d1f0d20c6, so step 9 adds at most eight lines: `waiting`, `resume_from_waiting`, `mark_waiting`, and one line in `apply_reset`) and `loom/src/commands/stage/state_waiting_tests.rs`
- `loom/src/verify/contracts/refusal.rs` and `loom/src/verify/contracts/refusal_tests.rs` (step 9), with the new child `loom/src/verify/contracts/refusal/writer_wait.rs`; `refusal/static_return.rs` belongs to stage contract-freeze

## Files you read only

`loom/src/orchestrator/core/companion.rs` (b1), `loom/src/orchestrator/core/stage_spawn.rs`, `loom/src/orchestrator/core/session_lifecycle.rs`, `loom/src/orchestrator/core/event_handler/session_dispatch.rs`, `loom/src/orchestrator/monitor/{detection,session_events,events}.rs` (stage contract-liveness edits them), `loom/src/verify/contracts/completion.rs` (stage contract-guard edits it).

## Code map (read at 3d7d3271f)

| File | Symbol | Today |
| --- | --- | --- |
| `event_handler/contract_phase.rs` | `hand_off_frozen_contract_phases` (manual mode only), `frozen_contract_writer` | manual tick raises the handover for each Executing stage whose `stage.session` is a frozen Contract session; its only caller is `run.rs` |
| same | `on_contract_phase_finished(stage_id, session_id)` | `current_contract_session`, `retire_contract_writer`, then under the admission lock `spawn_on_stage_worktree(stage, AgentKind::Implementation)` |
| same | `retire_contract_writer`, `release_manual_contract_writer` | take the writer down through `take_down_agents(stage_id, contract_agents(..), SessionExitReason::Completed)`; manual mode releases a writer with no PID identity |
| same | `on_contract_session_ended(stage_id, session_id)` | admission lock, `current_contract_session`, freeze check, `forget_contract_session`, `charge_contract_respawn` (None: `escalate_contract_phase`), ends a WaitingForInput wait with `end_wait`, then `spawn_on_stage_worktree(stage, AgentKind::Contract)` |
| same | `current_contract_session` | requires Executing or WaitingForInput and `stage.session == session_id` and a Contract record of this stage |
| same | `contract_agents` | the contract session plus whatever `active_sessions` tracks for the stage |
| same | `forget_contract_session` | drops the `active_sessions` entry named by id and the signal |
| same | `escalate_contract_phase`, `spawn_on_stage_worktree` | budget spent: `request_contract_review`; `spawn_on_stage_worktree` requires `current.session == stage.session` |
| `contract_budget.rs` | `charge_contract_respawn`, `request_contract_review`, `charge_orphaned_contract_writer` | budget 3; `request_contract_review` calls `try_request_human_review` then `stage.release_session()` |
| `orchestrator/core/run.rs` | tick, call to `hand_off_frozen_contract_phases` after `dispute_refused_freezes` | manual handover entry; `run_until_stopped` polls no monitor in manual mode, so no event reaches a handler there |
| `commands/stage/state.rs` | `waiting`, `mark_waiting`, `resume_from_waiting` | `loom-hooks/ask-user-pre.sh` and `ask-user-post.sh` run `loom stage waiting <stage>` and `loom stage resume <stage>` with the asking session's environment (`LOOM_SESSION_ID`); both write the stage file directly and look at no session. No daemon request and no inbox carries a question: the person sees the hook's desktop notification and the session's own prompt |
| `verify/contracts/refusal.rs` | `Standing`, `standing`, `read_standing`, `end_wait` | `standing` is read only by `mark_waiting`: a frozen contract writer named by `stage.session` does not wait |

Read the map again at the stage base before the first edit, anchor every edit by symbol, never by line number, and report a name that moved.

## Pinned signatures you call

```rust
// loom/src/orchestrator/core/companion.rs (b1 writes the bodies)
pub(crate) fn track_contract_session(orch: &mut Orchestrator, stage_id: &str, session: Session);
pub(crate) fn retire_contract_session(orch: &mut Orchestrator, stage_id: &str) -> anyhow::Result<()>;
pub(crate) fn live_contract_session<'a>(orch: &'a Orchestrator, stage_id: &str) -> Option<&'a Session>;
```

## Steps

1. `current_contract_session`: match the report against `stage.unit_record.contract_session` instead of `stage.session`. The status test stays (Executing or WaitingForInput; a waiting stage session no longer changes it).
2. `on_contract_phase_finished`: after `current_contract_session` and `retire_contract_writer`, call `companion::retire_contract_session` and return. No admission lock, no `spawn_on_stage_worktree`. Keep the "Contracts frozen: {stage_id}" line. The stage session is never taken down: `contract_agents` returns only the writer (delete the `active_sessions` part and its comment). `retire_contract_writer` calls `kill_agents` instead of `take_down_agents`: `take_down_agents` first cancels the stage's host jobs (`cancel_host_job(stage_id, HostJobs::Cancel)`: the gate job in both slots and every `loom test` job, read at d1f0d20c6), and those now belong to the live stage session and its implementers. The freeze job has ended when the freeze record exists, so nothing of the writer's is left to cancel. The deferral text "the implementation session waits for the next poll" becomes "the writer is retired again at the next poll".
3. `forget_contract_session`: remove the entry from the map `contract_sessions` when it is that session, and its signal; never touch `active_sessions`. Leave `stage.unit_record.contract_session` as it is (do not call `companion::retire_contract_session` here): `escalate_contract_phase` and `spawn_on_stage_worktree` compare against it.
4. `on_contract_session_ended`: unchanged flow, with these differences: the WaitingForInput block is deleted (a writer's death does not park the stage session; a stage that is WaitingForInput stays so and the writer is replaced; K5); the replacement is spawned with `spawn_on_stage_worktree(stage, AgentKind::Contract)` whose precondition becomes "stage Executing or WaitingForInput and `current.contract_session == stage.unit_record.contract_session`" (the stage session may differ and stays untouched); a held admission lock still returns before the charge (test `a_held_admission_lock_defers_a_replacement_without_charging_it`).
5. `escalate_contract_phase`: go on when `stage.unit_record.contract_session` is `session_id` or None (a launch that failed before its id was recorded); `request_contract_review` (D3) then releases both sessions: it calls `stage.release_session()`, which b3 makes clear `contract_session` too. Add to `escalate_contract_phase` the takedown of the stage session (`take_down_agents` on the tracked `active_sessions` entry, `SessionExitReason::Completed`; here the stage's host jobs are cancelled, since the whole attempt ends) so a spent budget leaves no live agent, and remove its `active_sessions` entry. The takedown comes before the stage update; a session that survives it, or one manual mode holds no identity for, does not hold the escalation back: print its id. The foundation made this function and `spawn_on_stage_worktree` visible in `orchestrator::core` for b1; keep both signatures.
6. `contract_budget.rs`: only the doc comment of `request_contract_review` changes (it releases both sessions). `charge_orphaned_contract_writer` and `contract_budget_tests.rs` stay as they are: restart recovery judges `stage.session` alone until stage contract-liveness gives it the companion, and that stage rewrites the seven tests.
7. Manual mode. Rename `hand_off_frozen_contract_phases` to `retire_frozen_writers`: it keeps its guard (manual mode only) and its loop, and raises `on_contract_phase_finished` for each Executing or WaitingForInput stage whose freeze record exists and whose `unit_record.contract_session` is set; `frozen_contract_writer` reads that field. Without it a hand-started writer keeps its Running record after the freeze, and every later `loom check` of the stage would count it as still writing. Rewrite the module doc to the beside order. In `run.rs` replace the old call with `retire_frozen_writers` and b1's `respawn_missing_writers`, in that order, and correct the comment above `run_tick`. The old name leaves the tree, comments included.
8. `release_manual_contract_writer` stays (a hand-started writer is released, not killed); its printed text tells the operator to exit that session, and drop the clause "before starting the implementation session below".
9. K5, the writer's question. New `verify/contracts/refusal/writer_wait.rs`, declared in `refusal.rs` with `pub mod writer_wait;` beside `mod static_return;`:

   ```rust
   /// `contracts/<stage>/writer-waiting`: the id of the contract writer whose question to the operator is open.
   pub fn begin(work_dir: &Path, stage: &Stage, session_id: Option<&str>) -> Result<bool>; // true: session_id is stage.unit_record.contract_session; the marker names it
   pub fn end(work_dir: &Path, stage: &Stage, session_id: Option<&str>) -> Result<bool>;   // the same test; removes the marker
   pub fn waits(work_dir: &Path, stage_id: &str, session_id: &str) -> bool;                // the marker exists and names session_id
   ```

   Write the marker atomically as `refused.json` is written and read it bounded and without following a symlink (the helpers `refusal.rs` imports). `waiting` and `resume_from_waiting` read `LOOM_SESSION_ID`, load the stage and call `begin` or `end` first: on `true` they print one line and return, and the stage file is not touched; on `false` they go on as today, so an operator's shell and the stage session change nothing. Then delete `Standing`, `standing` and `read_standing` with their two tests (`only_a_frozen_contract_writer_stands_frozen`, `an_implementation_session_is_never_a_frozen_writer`) and the match in `mark_waiting`: a stage that waits for input now always waits for its stage session. `end_wait` keeps its name and signature. Correct the module docs of `refusal.rs` and `waiting`. In `apply_reset` add `stage.unit_record.contract_session = None;` below `stage.session = None;`. Stage contract-liveness reads `waits` before it kills a silent writer; a marker that names an earlier writer answers false, so nothing has to clean it up.
10. Completion refused before the freeze: the sentence "the contracts of stage '{}' were never frozen: the contract phase did not finish" lives in `verify/contracts/completion.rs`, which stage contract-guard owns. Do not edit it. Report it: the main agent routes the pinned text "contracts were never frozen: the contract writer is still working beside you" to the owner.

## Tests

The eight tests below keep their harness (`manual_orchestrator`, `v2_stage`, `contract_session`, `assigned_session`, `write_test_freeze`). Each is rewritten; the left column is what the test asserts today.

| Test (file) | Asserts today | Rewrite |
| --- | --- | --- |
| `contract_session_spawns_before_stage_session` (contract_phase_tests.rs) | after `start_stage` the assigned session is a Contract session with a signal file, and `active_sessions` holds it | rename `stage_session_starts_with_writer`: `stage.session` is the Stage-type session with a signal, `stage.unit_record.contract_session` the Contract one with a signal, `active_sessions` holds the first, `contract_sessions` the second. Rejects the serial order |
| `contract_phase_finished_spawns_stage_session` | with a writer that survives the kill the stage keeps the writer; once the kill works a successor Stage session is assigned | rename `contract_phase_finished_retires_writer_only`: stage session recorded beside the writer; a surviving writer keeps `contract_session`; once killable, the writer process is dead, `contract_session` None, `stage.session` and its `active_sessions` entry unchanged, no new session record; a queued check job and a running `loom test` job of the stage, saved before the retirement, keep their states. Rejects a handover that spawns, kills every tracked agent, or cancels the stage session's jobs |
| `manual_handover_without_writer_identity_starts_implementer` | an identity-less writer is released: the successor Stage session is assigned, the writer record is terminal, its signal removed | rename `manual_release_of_an_unlaunched_writer_keeps_the_stage_session`: same release and signal checks; `stage.session` unchanged, no new session |
| `manual_tick_hands_a_frozen_contract_phase_to_the_implementer` | the manual tick hands a frozen phase on once | rename `manual_tick_retires_a_frozen_writer`: `start_stage` in manual mode fills both slots; `retire_frozen_writers` changes nothing while nothing is frozen; after `write_test_freeze` one call leaves the writer's record terminal, `contract_session` None and `stage.session` unchanged; a second call changes nothing. Rejects a manual mode that never releases the writer |
| `auto_mode_tick_leaves_the_handover_to_the_monitor` | the auto tick leaves `stage.session` on the writer | rename `auto_mode_leaves_the_retirement_to_the_monitor`: the writer in `contract_session`, a freeze on disk: `retire_frozen_writers` in auto mode changes nothing |
| `contract_writer_ceiling_handoff_continues_as_contract_writer` | a NeedsHandoff writer requeues, and the next start spawns a Contract session with a "# Contract Signal:" signal | the continuation lands in `contract_session` (a Contract session with that signal) and `session` holds the Stage session |
| `contract_session_exit_without_freeze_respawns` | three replacements are Contract sessions charged 1, 2, 3; the fourth end gives NeedsHumanReview with the reason text and `session` None | each replacement lands in `contract_session`, `session` unchanged and never killed; the fourth end gives NeedsHumanReview, `session` None and `contract_session` None, no live agent tracked |
| `a_held_admission_lock_defers_a_replacement_without_charging_it` | a held lock gives an error "held the lock", budget 0, the stage still names the ended writer; after release budget 1 and a new session | the same over `contract_session`; `stage.session` unchanged throughout |
| `a_dead_contract_writer_of_a_waiting_stage_is_replaced` (wait tests) | a WaitingForInput stage with a dead writer becomes Executing with a Contract replacement | the stage stays WaitingForInput (its session is parked), the replacement lands in `contract_session`, `stage.session` untouched. Rejects ending the stage's wait for a writer's death |

New in `commands/stage/state_waiting_tests.rs` (its fixture builds a stage with `contract_stage`; give it a Stage session in `session` and the writer in `contract_session`; run `waiting` and `resume_from_waiting` through helpers that take the work directory and the session id, so no test sets the environment):

- `a_writers_question_leaves_the_stage_executing`: `begin` for the writer: the status stays Executing and `waits` names the writer; after `end` it does not. Rejects a stage-level WaitingForInput for the writer.
- `a_writers_answer_does_not_end_the_stage_sessions_wait`: the stage session's question parks the stage; the writer's `end` leaves it WaitingForInput; the stage session's resume makes it Executing. Rejects a resume that ignores who was answered.
- `a_reset_clears_the_contract_writer`: `apply_reset` on a stage with both ids leaves both None.
- `a_refused_writer_waits_with_the_plain_reason` and `a_frozen_writer_is_left_executing_for_its_handover` become one test, `a_refused_or_frozen_writer_leaves_the_stage_executing`: the writer's question, once with a refusal on record and once with a freeze, changes no stage field.

## Checks to run

```bash
cargo build -p loom
cargo test -p loom orchestrator::core::event_handler::contract_phase
cargo test -p loom orchestrator::core::contract_budget
cargo test -p loom orchestrator::core::run
cargo test -p loom commands::stage::state
cargo test -p loom verify::contracts::refusal
rustfmt --check --edition 2021 loom/src/orchestrator/core/event_handler/contract_phase.rs loom/src/orchestrator/core/contract_budget.rs loom/src/orchestrator/core/event_handler/contract_phase_tests.rs loom/src/orchestrator/core/event_handler/contract_phase_wait_tests.rs loom/src/orchestrator/core/run.rs loom/src/orchestrator/core/event_handler/stage_takedown.rs loom/src/commands/stage/state.rs loom/src/commands/stage/state_waiting_tests.rs loom/src/verify/contracts/refusal.rs loom/src/verify/contracts/refusal_tests.rs loom/src/verify/contracts/refusal/writer_wait.rs
```

## Traps

- Orphan recovery (`recover_current_sessions`, read by the budget tests) walks `stage.session`; it learns the companion in stage contract-liveness. The seven budget tests pass here unchanged; one that fails means a changed signature or a changed `request_contract_review`.
- `state.rs` is at 390 lines and `refusal.rs` at 366: the new code goes to `writer_wait.rs`.
- `a_held_admission_lock_defers_a_replacement_without_charging_it` pins that the lock comes before the charge; keep the order.
- `rg -n "hand_off_frozen_contract_phases" loom/src` must return nothing at the end, in comments too.
- Stage contract-liveness edits `detection.rs` and `session_events.rs`, which raise `ContractPhaseFinished` and `ContractSessionEnded`: keep both handlers' signatures.

## Report back

Files changed; the exact completion-refusal site you left to its owner; the lines `state.rs` ended with; any name that moved.
