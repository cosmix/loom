Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-liveness`, worker `l2-routing`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: event routing across the monitor and the handlers; an exit, a crash or a hang of the writer must reach the writer's path and never the stage session's recovery). Builds K3 for exit, crash and hung-session handling, and K8's routing half. Depends on stage `contract-beside` (merged before this stage runs).

## Files you own

- `loom/src/orchestrator/monitor/detection.rs`
- `loom/src/orchestrator/monitor/session_events.rs`
- `loom/src/orchestrator/monitor/hung_latch.rs` (364 lines at d1f0d20c6) and `loom/src/orchestrator/monitor/hung_latch/writer.rs` (new, declared with `mod writer;` in `hung_latch.rs`: the writer's silence)
- `loom/src/orchestrator/core/event_handler/recover_hung.rs` and `loom/src/orchestrator/core/event_handler/recover_hung_forward.rs` (57 lines: `subagent_running` becomes visible to `recover_hung_writer.rs`, nothing else)
- `loom/src/orchestrator/core/crash_handler.rs` (the design file names `event_handler/crash_handler.rs`: the file lives in `core/`)
- `loom/src/orchestrator/core/crash_redelivery_tests.rs`
- `loom/src/orchestrator/core/crash_writer_tests.rs` (new; declare in `crash_handler.rs` with `#[cfg(test)] #[path = "crash_writer_tests.rs"] mod crash_writer_tests;`, as the file declares `crash_redelivery_tests`)
- `loom/src/orchestrator/core/event_handler/recover_hung_writer.rs` (new: the writer's path; declare it in `recover_hung.rs` with a `#[path]`, as that file declares its other children)
- `loom/src/orchestrator/core/event_handler/recover_hung_writer_tests.rs` (new; declare it at the end of `recover_hung_writer.rs`)
- `loom/src/orchestrator/monitor/session_events/tests.rs`
- `loom/src/orchestrator/monitor/tests/detection.rs`

## Files you read only

- `loom/src/orchestrator/core/companion.rs` (stage `contract-beside`), `loom/src/orchestrator/core/event_handler/contract_phase.rs` (the handler of `ContractSessionEnded` and `ContractPhaseFinished`: it replaces the writer under the budget), `loom/src/orchestrator/core/event_handler/session_dispatch.rs`, `loom/src/orchestrator/monitor/heartbeat_store.rs` and `loom/src/orchestrator/monitor/heartbeat.rs` (worker `l3-heartbeat` adds `contract_heartbeat` and `contract_heartbeat_path` beside you: you call the first through its pinned signature), `loom/src/orchestrator/core/event_handler/stage_takedown.rs` (`kill_agents`; l5-takedown edits the file), `loom/src/verify/contracts/refusal/writer_wait.rs` (`waits`, stage `contract-beside`), `loom/src/stage_service/ownership.rs` (`matches_attempt`; `matches_owner`, stage `contract-beside`), `doc/plans/briefs/compiled-plans/contract-beside/b1-dual-spawn.md` and `b2-handover.md`.

## Code map (read at 62beb743c)

- `monitor/detection.rs` `contract_phase_event(session, stages, work_dir)`: for a `Contract` session whose stage is Executing and whose `stage.session` equals the session id, returns `ContractPhaseFinished` when `load_freeze` finds a record, `ContractSessionEnded` when it finds none and the session is terminal. `detect_heartbeat_events` polls heartbeat files and calls `session_silence_event` per running session.
- `monitor/session_events.rs`: `is_stage_active_session(session, stages)` is true when `stage.session` equals the session id; `replays_stale_session` uses it. `detect_vanished_process` chains `finished_merge_session`, `finished_adjudication_session`, `ended_contract_session`, `exited_after_stage_finished`, `record_crash`. `ended_contract_session` for a `Contract` session: freeze present gives `mark_finished` and no events; otherwise `ContractSessionEnded` when `is_stage_active_session`, then `mark_terminal` as `Crashed` with no `SessionCrashed`. `transition_events` raises `SessionCrashed` for any session whose recorded status becomes `Crashed`.
- `monitor/hung_latch.rs` `session_silence_event`: skips non-Running sessions; an `Adjudication` session goes to `adjudicator_stall_event`; every other session goes to `stage_silence_event`, which judges the stage heartbeat (`check_session_hung` answers `NoHeartbeat` for a file that names another session, and `silence_without_heartbeat` judges `Stage` sessions only, so a Contract session with a file of its own is never reported). Its latches hold session ids.
- `core/event_handler/recover_hung.rs` `on_session_hung_with(report, probes)`: reads `heartbeat_path(work_dir, stage_id)`, prints the warning, then escalates through `recover_stalled_stage`, which acts only when `stage.session == report.session_id` and the stage is Executing and then parks or requeues the stage (`requeue_stalled_stage`, `park_never_worked`, `park_exhausted`, `charge_stall_recovery`).
- `core/crash_handler.rs` `handle_session_crashed(session_id, stage_id, crash_report_path)`: `stage_answerable_for_crash` returns `None` unless `crash_applicable` (`matches_attempt(stage, session_id)`, that is `stage.session`, and Executing or WaitingForInput); an ignored crash drops a matching `active_sessions` entry and records `reported_crashes`.

Read this map again at the stage base before the first edit, anchor by symbol, and report any name that moved.

## Pinned signatures you call

```rust
pub(crate) fn live_contract_session<'a>(orch: &'a Orchestrator, stage_id: &str) -> Option<&'a Session>;
// Stage.unit_record, declared by stage compiled-skeleton
pub contract_session: Option<String>,
// loom/src/stage_service/ownership.rs, stage contract-beside
pub(crate) fn matches_owner(stage: &Stage, session: &Session) -> bool;
// loom/src/verify/contracts/refusal/writer_wait.rs, stage contract-beside
pub fn waits(work_dir: &Path, stage_id: &str, session_id: &str) -> bool;
// loom/src/orchestrator/monitor/heartbeat/side.rs: l3-heartbeat writes it in this worktree beside you
pub fn contract_heartbeat(&self, stage_id: &str) -> Option<&Heartbeat>; // impl HeartbeatWatcher
```

Code against `contract_heartbeat` as it stands here. While l3 has not written it, that one missing method is the only error your build may show; finish your edits and report it with the commands still to run.

## Invariants this worker keeps

No event about the writer kills, replaces or recovers the stage session. No event about the stage session kills the writer. A hung writer never latches the stage session: `reported_hung_sessions`, `escalated_hung_sessions` and `last_budget_exceeded` hold session ids, and the writer is latched under its own.

## Steps

1. `monitor/session_events.rs`: `is_stage_active_session` is true when the session id equals `stage.session` or `stage.unit_record.contract_session`. `ended_contract_session` raises `ContractSessionEnded` only when the session id equals `stage.unit_record.contract_session` of the stage (a stale writer record of an earlier attempt raises nothing, as today for the stage slot); both `mark_finished` and `mark_terminal` stay. `cleanup_heartbeat_for_session`, which `mark_terminal` calls, keeps comparing with `stage.session` alone: it removes `heartbeat/<stage>.json`, the stage session's file, and a writer's exit must not take that away. Give it a comparison of its own instead of the widened predicate.
2. `monitor/detection.rs` `contract_phase_event`: key on `stage.unit_record.contract_session == Some(session.id)` instead of `stage.session`, and accept the status WaitingForInput beside Executing: a stage session that waits for the operator must not keep a frozen writer or hold back the replacement of a dead one (both handlers accept that status). In `detect_backstop_crossing` (same file) replace the comparison with `stage.session` by `matches_owner(stage, session)`: l5-takedown handles the writer's `BudgetExceeded`.
3. `monitor/hung_latch.rs`: `session_silence_event` sends a `Contract` session to `writer_silence_event` in the new `hung_latch/writer.rs`. It judges only the writer its stage names in `contract_session`; any other Contract record gives nothing. The silence runs from `heartbeat_watcher.contract_heartbeat(stage_id)` when that heartbeat names this session (`effective_progress_at`), else from `session.created_at`. At or under the stage's budget it clears the session's reports and returns nothing. A writer whose question is open (`writer_wait::waits`) returns nothing either. Past the budget it goes through `hung_report_due`, `check_session_alive` and `record_hung_report` as `stage_silence_event` does, with the writer's session id, and with `HELD_LINE` as the completion line while a host job this session relayed runs (`host_job_holds_session`). The stage's native units and foreground commands are the stage session's and hold nothing here.
4. `core/event_handler/recover_hung.rs` `on_session_hung_with`: right after the warning is printed, when `report.session_id` is the stage's `contract_session`, return `self.recover_hung_writer(..)`, the new method in `recover_hung_writer.rs`. Below the escalation line (`is_escalation`) it does nothing more. Above it, it re-checks `escalation_held`, `subagent_running` for the writer's session and `writer_wait::waits` (any one: `self.monitor.defer_hung_escalation(session_id)` and return), then kills the writer with `kill_agents(stage_id, vec![writer], SessionExitReason::Stalled)`: that call leaves the stage's host jobs and `loom test` jobs, which are the stage session's; `take_down_agents` would cancel them. A survivor is named in one line and the escalation deferred, so the next poll tries again. The record turns terminal, `contract_phase_event` raises `ContractSessionEnded`, and the contract handler starts a replacement charged to the contract budget. Never call `recover_stalled_stage`, `charge_stall_recovery` or touch `stall_recoveries` for a writer, and write no handoff. `recover_hung.rs` is at 396 lines and `on_session_hung_with` at 45: move `print_hung_warning` into the new file to make room.
5. `core/crash_handler.rs` `handle_session_crashed`: before `stage_answerable_for_crash`, when the session id equals the stage's `contract_session`, record it in `reported_crashes`, print one line, and return. The stage session, the stage status, the retry count and the entry in `contract_sessions` are untouched: `ContractSessionEnded`, raised in the same poll, drops the entry and charges the replacement; an entry dropped here would let the tick start an uncharged one first. A crash of the stage session leaves `contract_sessions` alone: `take_matching_active_session` already touches `active_sessions` only.
6. Existing test `crash_redelivery_tests.rs` `a_contract_writers_exit_is_never_redelivered_as_a_crash` (Executing stage with `stage.session` naming a live `Contract` session; the process vanishes; two polls count no `SessionCrashed`): rewrite so the stage names its writer in `contract_session` and a live stage session in `session`; assertion unchanged (zero crashes on both polls).

## Tests

- `recover_hung_writer_tests.rs` `hung_writer_is_replaced_not_stage`: Executing v2 stage, `session` a live stage session, `contract_session` a live writer, a `HungReport` for the writer past the escalation line. Assert the writer's agent was killed, the stage is still Executing with the same `session`, `stall_recoveries` is 0, no handoff file written, and a queued check job and a running `loom test` job of the stage keep their states. Rejects routing the writer through `recover_stalled_stage`.
- same file `a_hung_stage_session_leaves_the_writer_alone`: the report names the stage session; the stage recovers as today and the writer is not killed.
- same file `a_writer_report_below_the_escalation_line_only_warns`: nothing killed, nothing charged.
- `crash_writer_tests.rs` `crashed_writer_never_blocks_the_stage`: `handle_session_crashed` for the writer id; stage stays Executing, `retry_count` unchanged, `stage.session` unchanged, `contract_sessions` still holds the writer for `ContractSessionEnded`, a second delivery changes nothing. Rejects the crash path applying a stage transition for a writer.
- same file `crashed_stage_session_keeps_writer`: the stage session crashes; `contract_sessions` still holds the writer and `stage.unit_record.contract_session` is unchanged by the crash handler.
- `monitor/tests/detection.rs` `a_terminal_writer_named_by_contract_session_raises_session_ended`: unfrozen stage, terminal writer named by `contract_session`: one `ContractSessionEnded`; the same writer id not named by the stage: none. A frozen stage: `ContractPhaseFinished`. Both again with the stage WaitingForInput. Rejects keying on `stage.session`.
- `monitor/session_events/tests.rs` `a_vanished_writer_raises_session_ended_and_no_crash`: the vanished writer produces `ContractSessionEnded` and no `SessionCrashed`, while the stage session stays Running and `heartbeat/<stage>.json` is still on disk. Rejects a cleanup that removes the stage session's heartbeat when the writer exits.
- `monitor/tests/detection.rs` `a_silent_writer_is_reported_from_its_own_heartbeat`: poll the monitor over a stage with both sessions alive (the identity helpers this file already uses), a stage heartbeat that is fresh and `heartbeat/<stage>.contract.json` older than three budgets: one `SessionHung` naming the writer. The same with a fresh writer file and a writer spawned long ago: none. The same with the old file and `contracts/<stage>/writer-waiting` naming the writer: none. Rejects a monitor that never looks at the writer's file, one that measures a working writer from its spawn, and one that reports a writer waiting for the operator.
Tests build stages in code. No fixture reads a project.

## Checks to run

```bash
cd loom && cargo check --lib --tests
cd loom && cargo test --lib orchestrator::core::event_handler::recover_hung
cd loom && cargo test --lib orchestrator::core::crash
cd loom && cargo test --lib orchestrator::monitor
cd loom && rustfmt --edition 2021 --check src/orchestrator/monitor/detection.rs src/orchestrator/monitor/session_events.rs src/orchestrator/monitor/hung_latch.rs src/orchestrator/core/event_handler/recover_hung.rs src/orchestrator/core/event_handler/recover_hung_forward.rs src/orchestrator/core/crash_handler.rs src/orchestrator/core/crash_redelivery_tests.rs src/orchestrator/core/crash_writer_tests.rs src/orchestrator/core/event_handler/recover_hung_writer.rs src/orchestrator/core/event_handler/recover_hung_writer_tests.rs src/orchestrator/monitor/hung_latch/writer.rs src/orchestrator/monitor/session_events/tests.rs src/orchestrator/monitor/tests/detection.rs
```

## Traps

- `transition_events` raises `SessionCrashed` for a writer whose record becomes `Crashed` by another path: the crash handler's writer branch must absorb it without a stage transition. Source: `monitor/session_events.rs` at 62beb743c.
- `reported_crashes` is in memory; a daemon restart re-observes old writer crashes. The writer branch must be idempotent.
- The admission lock: a replacement deferred by a held lock is not charged (`a_held_admission_lock_defers_a_replacement_without_charging_it` in `contract_phase_tests.rs`). You do not touch that path; keep your kill from charging anything.
- Do not edit `contract_phase.rs`, `contract_budget.rs` or `companion.rs`; they belong to stage `contract-beside`.
- Worker `l3-heartbeat` edits `heartbeat_store.rs` and `heartbeat.rs` beside you: in tests write the writer's file at the literal path `heartbeat/<stage>.contract.json`.
- `loom/src/orchestrator/core/event_handler/writer_liveness_contract_tests.rs` is frozen: never edit it.

## Report back

Files changed; names that moved; whether `contract_heartbeat` was in the tree when you finished; anything unresolved.
