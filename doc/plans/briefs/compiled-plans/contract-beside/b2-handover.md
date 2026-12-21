Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# b2-handover: the freeze retires the writer alone

Stage `contract-beside`, worker `b2-handover`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: iteration over the serial-order tests). Builds K4, K5, D3, D8 of the design. Tree read at 3d7d3271f. Depends on b1's `companion.rs`: the main agent's foundation left its signatures with stub bodies; b1 replaces them in the same stage. Compile against the signatures. Run your tests if b1's bodies are in your worktree; otherwise finish your edits, then report the first error and the commands still to run; the orchestrator runs them.

## Files you own

- `loom/src/orchestrator/core/event_handler/contract_phase.rs`
- `loom/src/orchestrator/core/contract_budget.rs`
- `loom/src/orchestrator/core/event_handler/contract_phase_tests.rs`
- `loom/src/orchestrator/core/event_handler/contract_phase_wait_tests.rs`
- `loom/src/orchestrator/core/contract_budget_tests.rs`
- `loom/src/orchestrator/core/run.rs` (the one call `self.hand_off_frozen_contract_phases();` removed, and b1's `respawn_missing_writers` call put in its place)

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
| `orchestrator/core/run.rs` | tick, call to `hand_off_frozen_contract_phases` after `dispute_refused_freezes` | manual handover entry |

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
2. `on_contract_phase_finished`: after `current_contract_session` and `retire_contract_writer`, call `companion::retire_contract_session` and return. No admission lock, no `spawn_on_stage_worktree`. Keep the "Contracts frozen: {stage_id}" line. The stage session is never taken down: `contract_agents` returns only the writer (delete the `active_sessions` part and its comment).
3. `forget_contract_session`: remove the entry from `contract_sessions` (through `retire_contract_session` or the field, the same module) and never touch `active_sessions`.
4. `on_contract_session_ended`: unchanged flow, with these differences: the WaitingForInput block is deleted (a writer's death does not park the stage session; a stage that is WaitingForInput stays so and the writer is replaced; K5); the replacement is spawned with `spawn_on_stage_worktree(stage, AgentKind::Contract)` whose precondition becomes "stage Executing or WaitingForInput and `current.contract_session == stage.unit_record.contract_session`" (the stage session may differ and stays untouched); a held admission lock still returns before the charge (test `a_held_admission_lock_defers_a_replacement_without_charging_it`).
5. `escalate_contract_phase`: match `stage.unit_record.contract_session`; `request_contract_review` (D3) then releases both sessions: it calls `stage.release_session()`, which b1 makes clear `contract_session` too. Add to `escalate_contract_phase` the takedown of the stage session (`take_down_agents` on the tracked `active_sessions` entry, `SessionExitReason::Completed`) so a spent budget leaves no live agent, and remove its `active_sessions` entry.
6. `charge_orphaned_contract_writer` in `contract_budget.rs` keeps its signature. Its `session.session_type == Contract` test stays; read the callers (`rg -n charge_orphaned_contract_writer loom/src`) and change only what the companion slot forces; report it.
7. Delete `hand_off_frozen_contract_phases` and `frozen_contract_writer` and the module doc paragraph about manual polling; rewrite the module doc to the beside order. In `run.rs` replace the call with b1's `respawn_missing_writers` (name from b1's report; if b1 has not reported, use that name, finish your edits, then report the first error and the commands still to run; the orchestrator runs them). Manual mode starts both sessions when the stage is started (D8), so it needs no handover.
8. `release_manual_contract_writer` stays (a hand-started writer is released, not killed); its printed text tells the operator to exit that session, and drop the clause "before starting the implementation session below".
9. K5, the writer's question: find where a session's question or wait request sets the stage `WaitingForInput` (`rg -n "WaitingForInput" loom/src/orchestrator loom/src/stage_service loom/src/commands/stage -g '!*tests*'`; `commands/stage/state.rs` calls `try_mark_waiting_for_input`). When the relaying session is the stage's `contract_session`, the stage status stays unchanged; the question reaches the human through the existing inbox path. If the wait path cannot tell the two sessions apart without a file you do not own, stop on that item and report the file and symbol.
10. Completion refused before the freeze: the sentence "the contracts of stage '{}' were never frozen: the contract phase did not finish" lives in `verify/contracts/completion.rs`, which stage contract-guard owns. Do not edit it. Report it: the main agent routes the pinned text "contracts were never frozen: the contract writer is still working beside you" to the owner.

## Tests

The eight tests below keep their harness (`manual_orchestrator`, `v2_stage`, `contract_session`, `assigned_session`, `write_test_freeze`). Each is rewritten; the left column is what the test asserts today.

| Test (file) | Asserts today | Rewrite |
| --- | --- | --- |
| `contract_session_spawns_before_stage_session` (contract_phase_tests.rs) | after `start_stage` the assigned session is a Contract session with a signal file, and `active_sessions` holds it | rename `stage_session_starts_with_writer`: `stage.session` is the Stage-type session with a signal, `stage.unit_record.contract_session` the Contract one with a signal, `active_sessions` holds the first, `contract_sessions` the second. Rejects the serial order |
| `contract_phase_finished_spawns_stage_session` | with a writer that survives the kill the stage keeps the writer; once the kill works a successor Stage session is assigned | rename `contract_phase_finished_retires_writer_only`: stage session recorded beside the writer; a surviving writer keeps `contract_session`; once killable, the writer process is dead, `contract_session` None, `stage.session` and its `active_sessions` entry unchanged, no new session record. Rejects a handover that spawns, or kills every tracked agent |
| `manual_handover_without_writer_identity_starts_implementer` | an identity-less writer is released: the successor Stage session is assigned, the writer record is terminal, its signal removed | rename `manual_release_of_an_unlaunched_writer_keeps_the_stage_session`: same release and signal checks; `stage.session` unchanged, no new session |
| `manual_tick_hands_a_frozen_contract_phase_to_the_implementer` | the manual tick hands a frozen phase on once | rename `manual_tick_starts_both_sessions` over `start_stage` in manual mode: both slots filled by one call; a second tick spawns nothing |
| `auto_mode_tick_leaves_the_handover_to_the_monitor` | the auto tick leaves `stage.session` on the writer | deleted (D8: no handover exists) |
| `contract_writer_ceiling_handoff_continues_as_contract_writer` | a NeedsHandoff writer requeues, and the next start spawns a Contract session with a "# Contract Signal:" signal | the continuation lands in `contract_session` (a Contract session with that signal) and `session` holds the Stage session |
| `contract_session_exit_without_freeze_respawns` | three replacements are Contract sessions charged 1, 2, 3; the fourth end gives NeedsHumanReview with the reason text and `session` None | each replacement lands in `contract_session`, `session` unchanged and never killed; the fourth end gives NeedsHumanReview, `session` None and `contract_session` None, no live agent tracked |
| `a_held_admission_lock_defers_a_replacement_without_charging_it` | a held lock gives an error "held the lock", budget 0, the stage still names the ended writer; after release budget 1 and a new session | the same over `contract_session`; `stage.session` unchanged throughout |
| `a_dead_contract_writer_of_a_waiting_stage_is_replaced` (wait tests) | a WaitingForInput stage with a dead writer becomes Executing with a Contract replacement | the stage stays WaitingForInput (its session is parked), the replacement lands in `contract_session`, `stage.session` untouched. Rejects ending the stage's wait for a writer's death |
| the seven tests of `contract_budget_tests.rs` (`a_dead_writer_below_budget_is_charged_and_requeued`, `a_dead_writer_at_budget_waits_for_a_human`, `a_dead_writer_that_froze_requeues_uncharged`, `a_writer_that_handed_off_is_continued_uncharged`, `a_manual_mode_dead_looking_writer_below_budget_is_requeued_uncharged`, `a_dead_writer_on_a_blocked_stage_remains_blocked_uncharged`, `a_dead_unfrozen_writer_routed_to_handoff_is_charged`) | each builds a stage whose `session` is a dead Contract writer and asserts the status after orphan recovery, `session` None and the budget spent | keep the names; build the stage with the writer in `contract_session` (and a dead Stage session in `session`), assert the same statuses and budgets, and in the at-budget case assert both `session` and `contract_session` None. Rejects leaving the stage session recorded after NeedsHumanReview |

New in `contract_phase_wait_tests.rs`: `writer_question_parks_writer_only` (K5): both sessions recorded, the writer raises its question through the path of step 9; the stage status is unchanged and the stage session is not parked. Rejects a stage-level WaitingForInput.

## Checks to run

```bash
cargo build -p loom
cargo test -p loom contract_phase
cargo test -p loom contract_budget
rustfmt --check --edition 2021 loom/src/orchestrator/core/event_handler/contract_phase.rs loom/src/orchestrator/core/contract_budget.rs loom/src/orchestrator/core/event_handler/contract_phase_tests.rs loom/src/orchestrator/core/event_handler/contract_phase_wait_tests.rs loom/src/orchestrator/core/contract_budget_tests.rs loom/src/orchestrator/core/run.rs
```

## Traps

- Orphan recovery (`recover_current_sessions`, read by the budget tests) walks `stage.session`: after a daemon restart with the writer dead it must not treat the writer's death as the stage session's; contract-liveness owns adoption, so only keep the seven budget tests green over the new shape and report what you had to assume.
- `a_held_admission_lock_defers_a_replacement_without_charging_it` pins that the lock comes before the charge; keep the order.
- `rg -n "hand_off_frozen_contract_phases" loom/src` must return nothing at the end, in comments too.
- Stage contract-liveness edits `detection.rs` and `session_events.rs`, which raise `ContractPhaseFinished` and `ContractSessionEnded`: keep both handlers' signatures.

## Report back

Files changed; the exact completion-refusal site you left to its owner; anything step 9 could not settle; assumptions in the budget tests; any name that moved.
