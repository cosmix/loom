Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-liveness`, worker `l2-routing`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: event routing across the monitor and the handlers; an exit, a crash or a hang of the writer must reach the writer's path and never the stage session's recovery). Builds K3 for exit, crash and hung-session handling, and K8's routing half. Depends on stage `contract-beside` (merged before this stage runs).

## Files you own

- `loom/src/orchestrator/monitor/detection.rs`
- `loom/src/orchestrator/monitor/session_events.rs`
- `loom/src/orchestrator/monitor/hung_latch.rs` (only if step 3 needs it; hung and budget latches are keyed by stage id)
- `loom/src/orchestrator/core/event_handler/recover_hung.rs`
- `loom/src/orchestrator/core/crash_handler.rs` (the design file names `event_handler/crash_handler.rs`: the file lives in `core/`)
- `loom/src/orchestrator/core/crash_redelivery_tests.rs`
- `loom/src/orchestrator/core/crash_writer_tests.rs` (new; declare with `#[cfg(test)] mod crash_writer_tests;` in `crash_handler.rs`)
- `loom/src/orchestrator/core/event_handler/recover_hung_writer.rs` (new: the writer's path, since `recover_hung.rs` is at 396 lines)
- `loom/src/orchestrator/core/event_handler/recover_hung_writer_tests.rs` (new; declare in `recover_hung.rs` beside its other test modules)
- `loom/src/orchestrator/core/event_handler/stage_takedown.rs` (361 lines at 62beb743c) and the test file beside it that holds its tests (find it with `rg -l 'stage_agents|stage_takedown' loom/src/orchestrator/core --glob '*tests*'`)
- `loom/src/orchestrator/monitor/session_events/tests.rs`
- `loom/src/orchestrator/monitor/tests/detection.rs`

## Files you read only

- `loom/src/orchestrator/core/companion.rs` (stage `contract-beside`), `loom/src/orchestrator/core/event_handler/contract_phase.rs` (the handler of `ContractSessionEnded` and `ContractPhaseFinished`: it replaces the writer under the budget), `loom/src/orchestrator/core/event_handler/session_dispatch.rs`, `loom/src/orchestrator/monitor/heartbeat_store.rs` and `loom/src/orchestrator/monitor/heartbeat.rs` (worker `l3-heartbeat` adds `contract_heartbeat_path` and `CONTRACT_STEM_SUFFIX` in parallel; do not call them: build hung reports directly in tests), `loom/src/stage_service/ownership.rs` (`matches_attempt`), `doc/plans/briefs/compiled-plans/contract-beside/b1-dual-spawn.md` and `b2-handover.md`.

## Code map (read at 62beb743c)

- `monitor/detection.rs` `contract_phase_event(session, stages, work_dir)`: for a `Contract` session whose stage is Executing and whose `stage.session` equals the session id, returns `ContractPhaseFinished` when `load_freeze` finds a record, `ContractSessionEnded` when it finds none and the session is terminal. `detect_heartbeat_events` polls heartbeat files and calls `session_silence_event` per running session.
- `monitor/session_events.rs`: `is_stage_active_session(session, stages)` is true when `stage.session` equals the session id; `replays_stale_session` uses it. `detect_vanished_process` chains `finished_merge_session`, `finished_adjudication_session`, `ended_contract_session`, `exited_after_stage_finished`, `record_crash`. `ended_contract_session` for a `Contract` session: freeze present gives `mark_finished` and no events; otherwise `ContractSessionEnded` when `is_stage_active_session`, then `mark_terminal` as `Crashed` with no `SessionCrashed`. `transition_events` raises `SessionCrashed` for any session whose recorded status becomes `Crashed`.
- `monitor/hung_latch.rs` `session_silence_event`: skips non-Running sessions; an `Adjudication` session goes to `adjudicator_stall_event`; every other session goes to `stage_silence_event`, which judges the stage heartbeat.
- `core/event_handler/recover_hung.rs` `on_session_hung_with(report, probes)`: reads `heartbeat_path(work_dir, stage_id)`, prints the warning, then escalates through `recover_stalled_stage`, which acts only when `stage.session == report.session_id` and the stage is Executing and then parks or requeues the stage (`requeue_stalled_stage`, `park_never_worked`, `park_exhausted`, `charge_stall_recovery`).
- `core/crash_handler.rs` `handle_session_crashed(session_id, stage_id, crash_report_path)`: `stage_answerable_for_crash` returns `None` unless `crash_applicable` (`matches_attempt(stage, session_id)`, that is `stage.session`, and Executing or WaitingForInput); an ignored crash drops a matching `active_sessions` entry and records `reported_crashes`.

Read this map again at the stage base before the first edit, anchor by symbol, and report any name that moved.

## Pinned signatures you call

```rust
pub(crate) fn live_contract_session<'a>(orch: &'a Orchestrator, stage_id: &str) -> Option<&'a Session>;
// Stage field declared by stage compiled-skeleton
pub contract_session: Option<String>,
```

## Invariants this worker keeps

No event about the writer kills, replaces or recovers the stage session. No event about the stage session kills the writer. A hung writer never latches the stage (the hung latch and the budget latch are keyed by stage id).

## Steps

1. `monitor/session_events.rs`: `is_stage_active_session` is true when the session id equals `stage.session` or `stage.unit_record.contract_session`. `ended_contract_session` raises `ContractSessionEnded` only when the session id equals `stage.unit_record.contract_session` of the stage (a stale writer record of an earlier attempt raises nothing, as today for the stage slot); both `mark_finished` and `mark_terminal` stay.
2. `monitor/detection.rs` `contract_phase_event`: key on `stage.unit_record.contract_session == Some(session.id)` instead of `stage.session`. The rest of the function is unchanged.
3. `monitor/hung_latch.rs`: `session_silence_event` for a `Contract` session reads the writer's silence from the writer's own heartbeat, which worker `l3-heartbeat` publishes as `contract_heartbeat_path`; the watcher caches it the way it caches the judge's (read `heartbeat.rs`). Until the base shows that accessor, judge the writer's silence with the same budget as `stage_silence_event` but latch it under the writer's session id, so a writer's silence never sets the stage's latch. If the base already gives the watcher a writer accessor, call it. Report which of the two you did.
4. `core/event_handler/recover_hung.rs` `on_session_hung_with`: after the warning and before `escalation_held`, when `report.session_id` equals the stage's `contract_session`, take the writer path: for an escalation (`is_escalation` true) kill the writer through the backend (the same call `retire_contract_writer` in `contract_phase.rs` uses to take the writer down: read it and reuse it, extracting nothing into your own copy) and return; its record turns terminal, and `contract_phase_event` raises `ContractSessionEnded`, which the contract handler turns into a replacement charged to the contract budget. A report below the escalation line only warns, as today. Never call `recover_stalled_stage`, `charge_stall_recovery` or touch `stall_recoveries` for a writer. Put the helper in a new private method `recover_hung_writer` in the same file (stay under 400 lines; `recover_hung.rs` was 396 lines at 62beb743c: put the method in a new file `event_handler/recover_hung_writer.rs` and declare it from `recover_hung.rs`; add that file to your report).
5. `core/crash_handler.rs` `handle_session_crashed`: before `stage_answerable_for_crash`, when the session id equals the stage's `contract_session`, record it in `reported_crashes`, drop it from `contract_sessions` only when it is that entry, print one line, and return. The stage session, the stage status and the retry count are untouched; the replacement comes from `ContractSessionEnded`. A crash of the stage session leaves `contract_sessions` alone: `take_matching_active_session` already touches `active_sessions` only.
6. Existing test `crash_redelivery_tests.rs` `a_contract_writers_exit_is_never_redelivered_as_a_crash` (Executing stage with `stage.session` naming a live `Contract` session; the process vanishes; two polls count no `SessionCrashed`): rewrite so the stage names its writer in `contract_session` and a live stage session in `session`; assertion unchanged (zero crashes on both polls).
7. `core/event_handler/stage_takedown.rs`: `stage_agents(stage_id, expected_session_id)` gathers every in-progress session record of the stage (`in_progress_sessions_for_stage`, read at 62beb743c), so a takedown of the stage session for a handoff or a context ceiling would take the contract writer down with it. Leave out the session the stage names in `unit_record.contract_session` whenever the takedown is for another session; a takedown whose expected session is the writer takes the writer alone. The second use of `in_progress_sessions_for_stage` in the file gets the same rule. The writer ends only at the freeze, when its budget is spent, on retry and on reset.

## Tests

- `recover_hung_writer_tests.rs` `hung_writer_is_replaced_not_stage`: Executing v2 stage, `session` a live stage session, `contract_session` a live writer, a `HungReport` for the writer past the escalation line. Assert the writer's agent was killed, the stage is still Executing with the same `session`, `stall_recoveries` is 0, no handoff file written. Rejects routing the writer through `recover_stalled_stage`.
- same file `a_hung_stage_session_leaves_the_writer_alone`: the report names the stage session; the stage recovers as today and the writer is not killed.
- same file `a_writer_report_below_the_escalation_line_only_warns`: nothing killed, nothing charged.
- `crash_writer_tests.rs` `crashed_writer_never_blocks_the_stage`: `handle_session_crashed` for the writer id; stage stays Executing, `retry_count` unchanged, `stage.session` unchanged, `contract_sessions` no longer holds the writer. Rejects the crash path applying a stage transition for a writer.
- same file `crashed_stage_session_keeps_writer`: the stage session crashes; `contract_sessions` still holds the writer and `stage.unit_record.contract_session` is unchanged by the crash handler.
- `monitor/tests/detection.rs` `a_terminal_writer_named_by_contract_session_raises_session_ended`: unfrozen stage, terminal writer named by `contract_session`: one `ContractSessionEnded`; the same writer id not named by the stage: none. A frozen stage: `ContractPhaseFinished`. Rejects keying on `stage.session`.
- `monitor/session_events/tests.rs` `a_vanished_writer_raises_session_ended_and_no_crash`: the vanished writer produces `ContractSessionEnded` and no `SessionCrashed`, while the stage session stays Running.
Tests build stages in code. No fixture reads a project.
- in the test file of `stage_takedown.rs`, `a_stage_session_takedown_leaves_the_writer`: an Executing stage with a live stage session and a live writer named in `contract_session`; a takedown for the stage session (a handoff) returns the stage session's record only, and the writer's record stays in progress; a takedown for the writer returns the writer alone. Rejects a takedown that gathers every in-progress session of the stage.

## Checks to run

```bash
cd loom && cargo check --lib --tests
cd loom && cargo test --lib orchestrator::core::event_handler::recover_hung
cd loom && cargo test --lib orchestrator::core::crash
cd loom && cargo test --lib orchestrator::monitor
cd loom && rustfmt --edition 2021 --check src/orchestrator/monitor/detection.rs src/orchestrator/monitor/session_events.rs src/orchestrator/monitor/hung_latch.rs src/orchestrator/core/event_handler/recover_hung.rs src/orchestrator/core/crash_handler.rs src/orchestrator/core/crash_redelivery_tests.rs src/orchestrator/core/crash_writer_tests.rs src/orchestrator/core/event_handler/recover_hung_writer.rs src/orchestrator/core/event_handler/recover_hung_writer_tests.rs src/orchestrator/core/event_handler/stage_takedown.rs src/orchestrator/monitor/session_events/tests.rs src/orchestrator/monitor/tests/detection.rs
# add the stage_takedown test file you edited to the rustfmt line
```

## Traps

- `transition_events` raises `SessionCrashed` for a writer whose record becomes `Crashed` by another path: the crash handler's writer branch must absorb it without a stage transition. Source: `monitor/session_events.rs` at 62beb743c.
- `reported_crashes` is in memory; a daemon restart re-observes old writer crashes. The writer branch must be idempotent.
- The admission lock: a replacement deferred by a held lock is not charged (`a_held_admission_lock_defers_a_replacement_without_charging_it` in `contract_phase_tests.rs`). You do not touch that path; keep your kill from charging anything.
- Do not edit `contract_phase.rs`, `contract_budget.rs` or `companion.rs`; they belong to stage `contract-beside`.
- Worker `l3-heartbeat` edits `heartbeat_store.rs` and `heartbeat.rs` concurrently; do not call its accessors from tests.

## Report back

Files changed (including `recover_hung_writer.rs` if you created it); names that moved; which branch of step 3 you took; anything unresolved.
