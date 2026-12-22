Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# l5-takedown: who is taken down with whom, and the writer's context ceiling

Stage `contract-liveness`, worker `l5-takedown`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: a takedown decides which live agent is killed; the stage session's path and the writer's must never cross), about 25 minutes. Builds K3 for the takedown of a handoff, a stall and a park, and for the writer's context ceiling. Depends on stage `contract-beside` (merged before this stage runs). Read at d1f0d20c6.

## Files you own

- `loom/src/orchestrator/core/event_handler/stage_takedown.rs` (379 lines)
- `loom/src/orchestrator/core/event_handler/writer_takedown.rs` (new) and `loom/src/orchestrator/core/event_handler/writer_takedown_tests.rs` (new)
- `loom/src/orchestrator/core/event_handler.rs` (249 lines: two module lines, one branch each in `on_needs_handoff` and `handle_budget_exceeded`; it also holds the `mod` lines of two frozen contract files, which you leave alone)
- `loom/src/orchestrator/core/loop_recovery/mod.rs` (196 lines: `finish_handoff_and_park`)
- `loom/src/orchestrator/monitor/ceiling.rs` (`session_has_current_assignment`) and `loom/src/orchestrator/monitor/handoff_watch.rs` (`stage_is_executing_for` and its caller)

## Files you read only

`loom/src/orchestrator/core/companion.rs` (`retire_contract_session`, `respawn_missing_writers`), `loom/src/orchestrator/core/event_handler/contract_phase.rs`, `loom/src/orchestrator/core/event_handler/takedown_jobs.rs`, `loom/src/orchestrator/monitor/detection.rs` (l2-routing makes `detect_backstop_crossing` report the writer), `loom/src/stage_service/ownership.rs` (`matches_owner`).

## Code map

| File | Symbol | Today |
| --- | --- | --- |
| `event_handler/stage_takedown.rs` | `stage_agents(stage_id, expected_session_id)` | the tracked session, every in-progress record of the stage on disk and the assigned session; requires `stage.session == expected` and the status NeedsHandoff. A handoff of the stage session therefore takes the contract writer too |
| same | `take_down_stage_agents`, `take_down_agents`, `kill_agents` | the second cancels the stage's host jobs, then kills; `kill_agents` (`pub(super)`) only kills and closes records |
| same | `retirable_agents` | every agent of the stage except a judge and a resolver, used by a verdict, a block and a spent refusal budget |
| `loop_recovery/mod.rs` | `finish_handoff_and_requeue` | takedown of the stage's agents, then `Queued`; `stage.session` keeps the old id for the continuation's handoff |
| same | `finish_handoff_and_park` | takedown, then NeedsHumanReview and `release_session`, which clears `contract_session` too |
| `event_handler.rs` | `on_needs_handoff`, `handle_budget_exceeded` | `begin_handoff` ignores a session that is not `stage.session` |
| `monitor/ceiling.rs` | `session_has_current_assignment` | `stage.session` names the session and the stage is Executing or NeedsHandoff; gates every context judgement |
| `monitor/handoff_watch.rs` | `needs_handoff_from_document`, `stage_is_executing_for` | a handoff document of origin `AgentCeiling` asks for the takedown of its session, only while `stage.session` names it |

Read the map again at the stage base before the first edit, anchor by symbol, and report a name that moved.

## Pinned signatures

```rust
// loom/src/stage_service/ownership.rs, stage contract-beside
pub(crate) fn matches_owner(stage: &Stage, session: &Session) -> bool; // a Contract record through either pointer, any other kind through stage.session
// loom/src/orchestrator/core/companion.rs, stage contract-beside
pub(crate) fn retire_contract_session(orch: &mut Orchestrator, stage_id: &str) -> anyhow::Result<()>;
// loom/src/orchestrator/core/event_handler/writer_takedown.rs: yours, methods of Orchestrator
pub(super) fn take_down_writer(&mut self, stage_id: &str, reason: SessionExitReason) -> Result<Vec<String>>; // the survivors' ids; empty when the stage names no writer
pub(super) fn hand_off_writer(&mut self, stage_id: &str, session_id: &str) -> Result<bool>;                  // false: session_id is not the stage's writer, nothing was done
```

## Steps

1. `stage_agents`: leave out the session the stage names in `unit_record.contract_session`. The stage session is handed off, stalls or reaches its ceiling alone; its writer goes on, and the next start finds it (`writer_to_launch`). `retirable_agents` keeps every agent, the writer included: its callers end the whole attempt and then release both ids, so a writer left out would run on unnamed. Say so in both doc comments.
2. `writer_takedown.rs`: `take_down_writer` loads the writer's record by the id in `contract_session` and calls `kill_agents(stage_id, vec![writer], reason)`, which leaves the stage's host jobs and `loom test` jobs alone; with no survivor it drops the entry in `contract_sessions`.
3. `finish_handoff_and_park`: take the stage's agents down as today, then the writer with `take_down_writer`; a survivor of either keeps the stage where it is, as today. A parked stage keeps no agent.
4. The writer's ceiling. At its ceiling the hook tells the writer to run `loom handoff --trigger ceiling` and stop. The document is written, and since the writer is not `stage.session` the stage stays Executing. Let the monitor see it: `session_has_current_assignment` and `stage_is_executing_for` test `matches_owner(stage, session)` instead of comparing `stage.session`. `hand_off_writer` answers for the session the stage names in `contract_session`: `take_down_writer` with `SessionExitReason::ContextCeiling`; a survivor is named in one line and the next poll asks again; with none left `retire_contract_session`. The next tick's `respawn_missing_writers` starts the continuation, uncharged, as at the stage base a writer that handed off was continued uncharged. `on_needs_handoff` calls it first and returns when it answers true; `handle_budget_exceeded` does the same after its warning line.
5. Nothing here writes to `stage.session`, changes the stage's status or charges a budget for a writer.

## Tests

In `writer_takedown_tests.rs` (declared in `event_handler.rs` like its neighbours; the helpers of `event_handler/tests.rs` and the stand-in processes of `takedown_identity_tests.rs`):

- `a_stage_session_takedown_leaves_the_writer`: a NeedsHandoff stage with a live stage session and a live writer named in `contract_session`: `on_needs_handoff` for the stage session kills it and requeues the stage; the writer's process lives, its record is Running, the stage and `contract_sessions` still name it. Rejects a takedown that gathers every in-progress session of the stage.
- `a_parked_stage_keeps_no_writer`: the same two sessions, `finish_handoff_and_park`: both processes are gone, both ids None, NeedsHumanReview. Rejects a park that leaves an unnamed writer in the worktree.
- `a_writer_at_its_ceiling_is_continued_uncharged`: a handoff document of origin `AgentCeiling` for the writer on disk, one monitor poll and its events handled: the writer's process is gone, `contract_session` is None, the stage is Executing with the same live stage session, `attempts_spent` is 0; after `respawn_missing_writers` (manual mode) a fresh writer is named and `attempts_spent` is still 0. Rejects a writer that idles after its handoff, one that is charged, and a handoff of the stage session in its place.
- `a_verdict_retires_both_sessions`: `retire_stage_agents` on a NeedsAdjudication stage with both sessions: both gone, both ids None. Rejects step 1 applied to `retirable_agents`.

## Checks to run

```bash
cd loom && cargo check --lib --tests
cd loom && cargo test --lib writer_takedown
cd loom && cargo test --lib orchestrator::core::event_handler
cd loom && cargo test --lib orchestrator::monitor
cd loom && rustfmt --edition 2021 --check src/orchestrator/core/event_handler/stage_takedown.rs src/orchestrator/core/event_handler/writer_takedown.rs src/orchestrator/core/event_handler/writer_takedown_tests.rs src/orchestrator/core/event_handler.rs src/orchestrator/core/loop_recovery/mod.rs src/orchestrator/monitor/ceiling.rs src/orchestrator/monitor/handoff_watch.rs
```

## Traps

- A takedown of the stage session cancels the stage's host jobs, a freeze the writer has running among them: the writer's `loom stage contracts freeze` says so and the writer runs it again. Leave it so.
- `stage_agents` refuses when `stage.session` is not the expected id: never route a writer through it.
- `on_session_hung_with` and the crash handler are l2-routing's; adoption after a requeue is l1-adoption's.

## Report back

Files changed; names that moved; anything unresolved.
