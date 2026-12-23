---
sources:
- loom/src/commands/subagents/wait/mod.rs
- loom/src/commands/subagents/wait/lease.rs
- loom/src/commands/subagents/wait/stall.rs
- loom/src/commands/subagents/wait/model.rs
- loom-hooks/subagent-start.sh
- loom-hooks/subagent-stop.sh
- loom/src/commands/subagents/wait/native.rs
- loom/src/native_worker/index.rs
verified: ace1efbd8fd861fc0efcb26e8d49c2ef29876c67
---

# Orchestrator Loop

> Ticks

## Orchestrator Main-Loop Tick Sequence (Exact Call Order)

The runtime loop lives in `loom/src/orchestrator/core/run.rs`. `run_tick` executes the following sequence; `poll_run_events` then handles monitor events in automatic mode.

```text
1. check_target_guard()
2. reconcile_and_update_graph()
3. synced = sync_graph_with_stage_files(); begin_tick_target()
4. sync_queued_status_to_files()
5. check_pending_disputes()
6. apply_pending_verdicts()
7. spawn_merge_resolution_sessions()
8. drain_stage_spools(&synced)
9. drain_session_inboxes()
10. drain_test_requests()
11. tick_host_jobs()
12. publish_test_results()
13. tick_native_workers()
14. tick_units()
15. sweep_merged_leftovers()
16. dispute_refused_freezes()
17. retire_frozen_writers()
18. respawn_missing_writers()
19. start_ready_stages()
20. monitor.poll() → handle_events() [automatic mode]
```

The sync returns the stage ids it loaded, and the spool drain visits those instead of scanning the stage directory again; the target branch is resolved once per tick (`target_hold.rs::begin_tick_target`). Per-tick memory (merge retries, one skip log per `SkipReason`) lives in `TickStates` (`core/tick_state.rs`), and `forget_stage` clears it when a stage starts or leaves Completed, Queued or WaitingForDeps. The tick marks only graph nodes not already completed. `tick_units` is the [unit scheduler](unit-scheduler.md); it reads the ceiling keys, `ceilings.max_parallel` included, on every tick.

The constructor and configuration live in `core/orchestrator.rs`; that file does not own the loop. Verdicts are applied before scheduling, so a stage re-queued by a verdict can start in the same tick. Spools, inboxes, and frozen-contract handoff also run in manual mode.

`initialize_run` validates state, starts the target guard, reconciles and synchronizes stages, recovers current sessions (`recover_current_sessions`), refreshes readiness, synchronizes queued stages, checks disputes, applies verdicts, spawns merge resolvers, and sweeps leftovers. `wait_for_next_tick` uses the configured poll interval with 100 ms shutdown checks.

## Monitor Subsystem (orchestrator/monitor/)

Main files:

- `core.rs` — `Monitor` struct, `poll()` API, stage/session loading
- `config.rs` — `MonitorConfig` (work_dir, hung_timeout, etc.)
- `detection.rs` — `Detection` struct: `detect_stage_changes()`, `detect_session_changes()`, `detect_heartbeat_events()`
- `events.rs` — `MonitorEvent` enum (stage/session/heartbeat event variants)
- `crash_redelivery.rs` — delivers a reported crash again until its stage has moved on; the handler's `reported_crashes` latch makes a repeat harmless, and the waits between failed deliveries double up to a limit
- `foreground.rs`, `foreground_progress.rs` — bounded foreground work evidence for stall decisions ([Heartbeat and Activity](status-data-model.md#heartbeat-and-activity))
- `handlers.rs` — `Handlers` struct: handoff/crash-report generation; holds optional `LivenessService`
- `heartbeat.rs` — `HeartbeatWatcher` with 300s hung timeout
- `hung_latch.rs` — when a silent session's report becomes escalation evidence rather than a warning (see [Signal Generation Pipeline](signal-generation.md) § Soft Signals for the detection pipeline this drives)
- `judge_watchdog.rs`, `running_command.rs` — when a silent judge is closed, and the process probe that holds a judge while it waits on a command of its own
- `context.rs` — `context_health(tokens, ceiling)` bands an absolute token count as a fraction of its resolved ceiling: Green `<60%`, Yellow `60-90%`, Red `>=90%` (see [Context Ceiling](context-ceiling.md))
- `tests.rs` — Unit tests

**`Monitor::poll()` flow:**

1. Load all stages from `.loom/work/stages/*.md`
2. Load all sessions from `.loom/work/sessions/*.md`
3. `detection.detect_stage_changes()` — file-level changes
4. `detection.detect_session_changes()` — PID liveness, status transitions
5. `detection.detect_heartbeat_events()` — hung detection via `HeartbeatWatcher`
6. Return `Vec<MonitorEvent>`

**LivenessService injection:** `Monitor::set_liveness(liveness: LivenessService)` is called by the
orchestrator after the shared `TmuxBackend` is constructed. Backend liveness uses the lane recorded
on `Session.backend` and verified process identity; missing identity is unverifiable, not permission to
fall back to a raw PID signal.

## Stall Escalation During a Running Completion

A hung report escalates to recovery (re-queue, or park after `MAX_STALL_RECOVERIES`) once a session's silence reaches three times its response budget (`orchestrator/monitor/stall_line.rs::is_stall_escalation`). A zero budget only ever warns.

The pinned `loom stage complete` is one foreground Bash call, so no heartbeat fires until its last check. While the session's latest heartbeat carries `COMPLETION_ACTIVITY` ("Stage completion running", written by the PreToolUse branch of `loom-control-complete`), the line becomes `completion_line_secs`:

- (acceptance + wiring_tests + dead-code check + regression test) × `DEFAULT_COMMAND_TIMEOUT` (300 s) + 1800 s, for goal-backward/contract checks, impact tests and the review gate;
- never below the normal line;
- finite, so a hung completion is still recovered.

The monitor's hung latch (`hung_latch.rs`) and the handler (`core/event_handler/recover_hung.rs`) use the same function, so the two cannot disagree. The warning says the session "is running its stage completion".

Residuals:

- A completion whose PostToolUse never fires keeps the mark until the next main-agent progress write, bounded by the line.
- `loom status` still badges such a session "Stale".

## Launching the Daemon: Re-Exec and Readiness Pipe

`loom run` never forks the daemon. `DaemonServer::start` calls `launch::spawn_daemon`
(`daemon/server/launch.rs`), which re-executes `current_exe()` as
`loom run --daemon-child <absolute work root>` plus the run's flags (`--manual`, `-p N`,
`--no-merge`) and waits for the child to report ready. The child process:

- starts from `env_clear` plus the daemon allowlist (`DaemonEnvironment`, see
  [The Host Environment Allowlist](execution-containment.md#the-host-environment-allowlist)),
  stdin on `/dev/null`, and stdout and
  stderr on one pipe; the working directory is inherited because `loom repair` matches daemons by cwd;
- is the hidden `--daemon-child` flag (refused with `--foreground`, absent from `--help`);
  `commands/run/daemon_child.rs::execute` requires an absolute root, calls
  `signing::take_from_process()`, then `DaemonServer::serve`; `main.rs` skips terminal recovery for it
  so no escape sequences reach the pipe;
- `serve` (`daemon/server/lifecycle.rs`) calls `setsid`, takes the singleton lock before any
  destructive step, removes the stale socket, publishes the pid file and tokens, keeps the pipe,
  redirects stdout and stderr to `orchestrator.log` (rotating the previous one), writes `0x02`, then
  `run_server` binds the socket and writes `0x01` only after a successful bind (restoring the umask
  first on a failed bind).

The argv `loom run --daemon-child <root>` keeps the `pgrep -af 'loom run'` singleton check valid.

## Readiness Handshake and Failure Reports

`await_ready` reads the pipe in 50 ms slices. `0x02` means output now goes to the log, `0x01` means
ready, and any other bytes are diagnostic text (a startup error before the log redirect), of which it
keeps the last 64 KiB. Success needs `0x01` and the child still alive after a 1 s grace, and not
dumping core: when the grace ends, `ready_unless_dumping` reads `CoreDumping:` from
`/proc/<pid>/status` (`launch/child.rs::core_dumping`, always false without `/proc`). A piped core
handler (apport, systemd-coredump) holds an aborted child unreapable for about a second, past the
grace, so a dumping child is waited for up to the 10 s deadline and reported as an exit. Failures
exit 1 and name what happened plus the captured text and, once `0x02` was seen, the last 20 lines of
`orchestrator.log` (passed through `terminal_safe`):

| Outcome                                       | Report                                                                                                                                            |
| --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| child exits before `0x01` or within the grace | its exit status or signal; the pipe is drained up to EOF or 1 s (`DRAIN_LIMIT`), because a process the child started could still hold a write end |
| child still dumping core when the grace ends  | its signal once the core handler releases it, or "still dumping core" after the deadline                                                          |
| pipe closes with the child alive              | the child is SIGTERMed (then SIGKILL after 2 s) and reaped                                                                                        |
| no `0x01` by the 10 s deadline                | SIGTERM, reap, then the text and log tail                                                                                                         |
| read or `try_wait` error                      | `await_ready` terminates a still-running child on every `Err`                                                                                     |

`terminate` signals only a child `try_wait` still reports running, so a reaped child's reusable pid
is never signalled. Unit tests never start a real daemon: `spawn_daemon` is disabled under
`cfg(test)`, and an integration target that reaches it calls `disable_spawn_for_tests` first. No
automated test runs the production re-exec; see
[No Automated Test For the Daemon Re-Exec](../concerns/platform-and-commit-gaps.md#the-production-daemon-re-exec-has-no-automated-test).

## The Socket Path Rule

`daemon/socket.rs` is the one place the socket is resolved. `socket_path(work_dir)` canonicalizes
the state root (a stage worktree's `.loom/work` is a symlink to it) and falls back to the given
spelling; the daemon's own bind keeps `work_dir.join(SOCKET_FILE)` because its root is already real.
`socket_path_fits` budgets `SUN_PATH_MAX = 104` bytes with a strict `<` (the NUL needs a byte; 104 is the
macOS/BSD bound, applied on Linux too) and `socket_path_problem` words the refusal with the longest
repository path that fits. `loom run` refuses a background run whose resolved path does not fit in
`prepare_background_run`, right after `work_dir.load()` and before the plan is marked in progress, so a
refusal never leaves the plan in progress; `--foreground` binds no socket and is not refused;
`loom init` warns from `create_or_adopt_work_dir`. Clients treat a path past the limit as
`DaemonReach::Unreachable`: see [Stage-to-Daemon Channels](../patterns/stage-daemon-channels.md).

## Daemon socket exchange and subscriber framing

One-shot RPC and stop requests use `daemon/deadline_transport.rs::DeadlineStream`. It starts one monotonic deadline before nonblocking Unix connect and carries it through poll-based writes and framed reads. A timeout after connection is an uncertain exchange and is never a reason to retry a mutating request or route around a live daemon.

Live status and web subscribers use `daemon/wire.rs::ResponseFrameReader`, which retains partial prefix and body bytes across idle socket timeouts and limits both frame size and incomplete-frame lifetime. The daemon keeps one shared writer lock per connection across request replies, status and log broadcasts. Subscription acknowledgement is written before adding the connection to that subscriber list; broadcasts encode once, snapshot subscribers, write outside the list lock, and evict only failed peers.

## Keep the Background `loom subagents watch` Output Intact

A background `loom subagents watch --worker ... | tail -20` "completes" immediately with exit 0 even while workers are still running, because the pipe's exit status is `tail`'s, not `watch`'s — a stale, unversioned PATH `loom` binary lacking a new flag (e.g. `--worker`) also fails with "unexpected argument" that a `tail`-piped background call then silently swallows. **Prevention:** never pipe a background wait through `tail` or any other command; run it bare through `run_in_background` so its own exit code reaches the harness, and check `loom subagents watch --help` against the actual PATH binary (not `loom/target/debug/loom`) before relying on a new flag — an installed binary can lag the worktree's own tree.

## Where the Boot ID Comes From

A wait lease persists its deadline under the boot it was written in (`Deadline.boot_id` in `commands/subagents/wait/model.rs`), and the engine ends a wait with "system boot changed while waiting" when the identity differs. `SystemBootClock::boot_id` calls `process::boot_id::current_boot_id`, which resolves in this order:

1. `LOOM_BOOT_ID` from the environment, when it is UUID-shaped (trimmed; anything else is ignored).
2. The OS source: `/proc/sys/kernel/random/boot_id` on Linux, `sysctl kern.bootsessionuuid` on macOS. Other platforms bail.

The daemon computes the OS value when it writes a session wrapper (`launch/host.rs` `wrapper_env`, `WrapperHostEnv.boot_id`) and the wrapper exports it as `LOOM_BOOT_ID`, because the daemon reads the source unsandboxed and a session's sandbox can deny it (the macOS sandbox's `sysctl-read` allowlist has no `kern.bootsessionuuid`). `kern.boottime` is not an acceptable identity: macOS recomputes it when the wall clock is stepped, and a value written under one source and read under the other looks like another boot. See [Hook Tests Passed Without Exercising the BSD Forms](../mistakes/hooks-shell-portability.md) for the platform-portability work that introduced this.

## Owned Subagent Waits (`loom subagents watch`)

A standard daemon-run stage with units waits on its queue: `loom subagents watch --queue [--timeout <secs>]` (`commands/subagents/wait/queue.rs`, answer in `units/watch.rs`). It returns when Claude units are admitted (exit 0, one spawn line each), the queue drained (7), or an entry needs a decision (8); 2 is the deadline, 4 another wait of the session, 5 no readable queue. It returns nothing while an entry still moves without the session.

Other waits (integration-verify, knowledge and no-unit stages) use one background `loom subagents watch --worker claude:<agent-id> --worker codex:<unit-id> --timeout 3600` with one selector per worker. The command binds the set once, holds one lease per parent session and requires the stage environment. An interactive session uses the Agent tool's completion notification. Claude workers bind to a parent transcript and use lifecycle evidence; a Codex or agy selector binds to a native invocation (`wait/native.rs`, `native_worker::index`). A quiet nonterminal worker can stall. Terminal success requires released ownership, and an unverified boundary yields an unknown outcome. Human output reports active native progress at most every 30 seconds; the JSON stream contains two records. Exit statuses are 0 success, 2 deadline, 3 failure or cancellation, 4 held lease, 5 unknown identity or evidence, 6 stall. On a native stall, cancel the invocation and settle its ownership before reassigning the remainder. See [Native Codex Workers](codex-concurrency.md#consumer-gates).

## Concurrent stage sessions

The stage session limit is `ceilings.max_parallel`: project file, then user file, then the built-in 6. The daemon reads it again on every tick (`unit_dispatch.rs::read_limits`), so a change applies to a running plan within one tick; an explicit `loom run -p N` overrides both files for that run. The CLI, TUI and dashboard share the numeric key registry. This limit is independent of [check slots](check-slots.md) and of the per-provider [worker ceilings](unit-admission.md).

## Two Sessions on One Stage

One session per stage has one exception: a standard stage with unfrozen contracts also has a contract
writer, tracked in `contract_sessions` beside `active_sessions` and named by
`stage.unit_record.contract_session` ([contract-phase](contract-phase.md#contract-writer-a-companion-session-beside-the-stage-session)).
`respawn_missing_writers` and `retire_frozen_writers` run before `start_ready_stages` in every tick, manual
mode included.
