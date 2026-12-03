# hosted-operation / stop-sequence — SIGTERM, health checks and the operator log

Read `../common.md` first (hosted-core is merged; check pinned names and record drift in loom
memory), then `doc/loom/knowledge/architecture/plan-server.md` "Shutdown". Section 09 "Operating
the process" and "Stopping" are your contract.

## You own

- `loom/src/plan_server/shutdown.rs` (`ShutdownStep`, `register_step`, ordered drains),
  `loom/src/plan_server/shutdown_tests.rs`
- `loom/src/plan_server/mod.rs` (`begin_shutdown`, `serve_until_stopped`, `install_stop_handler`,
  the `pub mod operation;` line), `loom/src/plan_server/operation/` (new: `mod.rs`, `health.rs`,
  `deadline.rs`, tests)
- `loom/src/plan_server/router.rs` (answer `/healthz` and `/readyz` before any gate),
  `loom/src/plan_server/lifecycle.rs` (only if hosted-core left a gap in routing lines to the
  operator log)

## Ordered steps

```rust
pub enum ShutdownStep { Announce, RefuseNew, WritePendingText, FinishTurns }
impl Shutdown {
    pub fn register_step(&self, step: ShutdownStep, hook: ShutdownHook);
    pub fn register(&self, hook: ShutdownHook);   // = register_step(FinishTurns, hook), unchanged callers
}
```

`begin` runs the steps in order; within a step the hooks drain concurrently as today; a step starts
when every hook of the previous step returned. `Announce` sets the stopping flag and broadcasts
`ServerStopping` (the web shows "The planner is restarting" in hosted mode); `RefuseNew` is the
stopping flag itself, which `require_authoring` already turns into "The planner is restarting" in
hosted mode — confirm that a chat start and a message to Claude are both refused while stopping by
tracing `chat/dispatch.rs` and the bridge (`plan_session/bridge/`), and add the check in the bridge
entry the trace shows is missing (record the path in loom memory); `WritePendingText` has no hook
in plan 1 (plan 2 registers its write path there); `FinishTurns` holds today's hooks (the chat
bridge's hook asks running turns to finish as solo's first Ctrl-C does). Solo keeps today's
behaviour: every existing hook registers as `FinishTurns` and solo has nothing in the other steps,
so the drain is what it was.

## The 25-second cap (hosted only)

On the first SIGTERM in hosted mode, `operation::deadline` starts a thread that calls
`std::process::exit(0)` after 25 s unless the drains finished first (then the normal stop path
exits). A second signal still runs `abort_all` and exits at once (`install_signal_handler` already
does this; keep it). Emit `OpEvent::Stopping` on the first signal and `OpEvent::Stopped` just
before exit, including the forced exit. The deadline is a constant (section 09: the operator cannot
change it); the unit test injects a short duration through a `pub(crate)` constructor.

## Health checks

- `GET /healthz` answers 200 `ok` (text/plain) as soon as the listener accepts, in both phases of
  loading, without identity, Host or Origin checks and without touching the project.
- `GET /readyz` answers 200 `ready` once the project has loaded and the hosted context installed
  (`LoadState::Ready`), 503 `not ready` while loading, and 503 `stopping` from the first SIGTERM.
- Both only in hosted mode (solo answers them as it answers any unknown path today), both carry no
  project data, and neither emits an operator log line (platforms probe every few seconds).
- `OpEvent::Ready` is emitted once when `/readyz` first turns ready.

## Contracts this worker's code must pass

`stop-steps-run-in-order`, `hosted-stop-exits-by-deadline`, `readyz-follows-load-and-stop` (see
the plan).

## Report

Where the chat start and message refusals while stopping were checked or added, and the order the
existing hooks drain in now.
