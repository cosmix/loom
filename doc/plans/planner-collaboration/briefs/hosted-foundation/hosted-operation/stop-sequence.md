# hosted-operation / stop-sequence — SIGTERM, health checks and the operator log

Read `../common.md` first (hosted-core is merged; check pinned names and record drift in loom
memory), then `doc/loom/knowledge/architecture/plan-server.md` "Shutdown". Section 09 "Operating
the process" and "Stopping" are your contract. Read `loom/src/plan_server/shutdown.rs`,
`plan_server/mod.rs` (`run`, `begin_shutdown`, `install_stop_handler`, `serve_until_stopped`) and
`plan_server/loading.rs` (`load_and_install`) before you write.

## You own

- `loom/src/plan_server/shutdown.rs`, `loom/src/plan_server/shutdown/steps.rs` (new: the step
  sequencer, so `shutdown.rs` stays under 400 lines; it is a child module and reaches
  `Shutdown`'s private state), `loom/src/plan_server/shutdown_tests.rs`
- `loom/src/plan_server/mod.rs` (loses the three stop functions below; keeps `pub mod operation;`
  and `pub use operation::stop::begin_shutdown;` so `plan_server::begin_shutdown` keeps its callers)
- `loom/src/plan_server/operation/` (new): `mod.rs`, `health.rs`, `deadline.rs`, `stop.rs`,
  `tests.rs`. The contract files `operation/contract_tests.rs` and
  `operation/server_contract_tests.rs` are the contract freeze's; do not edit them.
- `loom/src/plan_server/router.rs` (health answers before any gate; the hosted stopping text),
  `loom/src/plan_server/loading.rs` (`OpEvent::Ready`),
  `loom/src/plan_server/lifecycle.rs` (only if hosted-core left a gap in routing lines to the
  operator log). `plan_server/mod.rs` and `router.rs` are yours in this stage; stage
  membership-and-roles, running in parallel, edits neither.
- one line in `plan_server/mod.rs::run`, solo path, before `launch_command`:
  `web_fetch::read_configured(&root)?;` (the surfaces worker writes
  `pub fn read_configured(root: &Path) -> anyhow::Result<FetchPolicy>` in the same wave; add the
  call last, once the function exists, and keep the error text as the start failure)
- `loom/src/plan_session/bridge/**` (read it; edit only when a trace shows a gap, and record the
  path in loom memory)

## First move: the stop functions

`plan_server/mod.rs` and `router.rs` are near the 400-line cap and stage hosted-core added to both.
Before anything else move `begin_shutdown`, `install_stop_handler` and `serve_until_stopped` into
`operation/stop.rs`, make the last two `pub(crate)` (`hosted/run.rs::run_hosted` calls them), and
re-export `begin_shutdown` from `mod.rs`. `operation/stop.rs` contains `deadline::arm(` and
`HOSTED_DEADLINE`; that file, not `mod.rs`, is where the wiring check looks.

## Ordered steps

```rust
pub enum ShutdownStep { Announce, RefuseNew, WritePendingText, FinishTurns }
impl ShutdownStep { pub fn budget(self) -> Option<Duration> }   // 2 s, 2 s, 8 s, None
impl Shutdown {
    pub fn register_step(&self, step: ShutdownStep, hook: ShutdownHook);
    pub fn register(&self, hook: ShutdownHook);   // = register_step(FinishTurns, hook), unchanged callers
}
```

`begin` sets the stopping flag, then a sequencer thread runs the steps in order. Within a step the
hooks drain concurrently as today; a step starts when every hook of the previous step returned or
its budget passed.

- **What each step is.** The stopping flag, set before the first step starts, is what refuses new
  work. `begin_shutdown` broadcasts `ServerStopping` right after `begin`, as solo does. No hook is
  registered in `Announce` or `RefuseNew` by this plan; plan 3 registers its room notices there.
  `WritePendingText` is where plan 2 registers the write of typing already made. `FinishTurns`
  holds every existing hook (the chat bridge's `chat sessions` hook asks running turns to finish,
  as solo's first Ctrl-C does). Every existing caller of `register` keeps its meaning, so solo
  drains as before: the first three steps are empty and take no time.
- **Budgets.** `Announce` 2 s, `RefuseNew` 2 s, `WritePendingText` 8 s, counted from the step's
  start. A hook still running at its step's budget is abandoned: the sequencer reports it, the next
  step starts, and the hook stops counting as draining (its thread runs on; its `abort` still runs
  on `abort_all`). In hosted mode the report is one `OpEvent::Warning` naming the hook and the step.
  `FinishTurns` has no budget of its own: it runs until the deadline below. Budgets are tuned for
  the 25 s total; a `pub(super)` constructor takes them so tests use milliseconds. Keep `begin`'s
  signature, since many callers pass one closure; the abandoned notice reaches the closure as a
  line starting `abandoned: `, and `operation/stop.rs` turns that line into the warning.
- **What counts as draining.** Every registered hook of every step counts as draining from the
  moment `begin` runs, so the handle `begin` returns joins only after `FinishTurns` finished (a
  sequencer that counted only the running step would let the join return between steps and the
  server would stop before `FinishTurns` ran). `abort_all` takes un-started hooks out of the count
  and prevents later steps from starting.
- **Hooks registered during a stop.** A hook registered while a stop runs belongs to the step it
  names: it joins that step when the step has not started or is running, and runs at once when the
  step is over (counted as draining, with no budget). A hook registered after `abort_all` runs its
  `abort` at once, as today.
- **Document updates.** The stopping flag refuses new chats, turns and `POST` writes as today, and
  does not refuse WebSocket document updates; a component with its own worker thread (plan 2's
  writer) keeps running until the process exits. Leave a comment at `begin_shutdown` saying so.

## The deadline (hosted only)

`pub const HOSTED_DEADLINE: Duration = Duration::from_secs(25);` in `operation/deadline.rs`, and
`operation/stop.rs::arm_hosted_deadline(ctx: &PlanContext, finished: Arc<AtomicBool>) ->
Option<JoinHandle<()>>`, which returns `None` in solo and otherwise calls
`deadline::arm(HOSTED_DEADLINE, finished, exit)` (the pinned `arm` signature stays). The first
signal in hosted mode arms it in the signal path, at the first statement of `begin_shutdown` and
before any step's drain starts, so the 25 s count starts at signal receipt; `finished` is set
only after the drains joined, `server.stop()` returned and the last cleanup (worker disposal,
the lock release) ran, immediately before the normal exit. A worker disposal that hangs after
the drains therefore still ends at the deadline. A unit test drives `serve_until_stopped` with a
cleanup step that never returns and an injected short deadline (`arm` takes its duration), and
asserts the exit closure runs.

At the deadline the `exit` closure runs `abort_all` on a helper thread, waits at most 3 s for it,
emits one `OpEvent::Warning` when it had not returned, emits `OpEvent::Stopped`, and calls
`std::process::exit(0)`. Total: at most 28 s after the first signal, inside the 30 s Kubernetes
allows. A second signal still runs `abort_all` and exits with 130 at once
(`install_signal_handler` does this; keep it). The normal path emits `OpEvent::Stopped` after
`stop_when_drained` returns, in hosted mode only; the forced path emits it once itself. Emit
`OpEvent::Stopping` in `begin_shutdown` instead of solo's "stopping; press Ctrl-C again" line.
In hosted mode the report closure passed to `begin` writes each drain line as `OpEvent::Note`
with the colon removed (`waiting on chat sessions`): hook names are static strings, so the log
carries no variable text.

## Refusals while stopping

- `PlanContext::refuse_if_stopping` (hosted-core's `context_hosted.rs`) is the one hosted refusal
  while stopping: exactly `"The planner is restarting"`. The chat paths reach that text two ways,
  both written in stage hosted-core by the gate worker: `chat/dispatch.rs::take_authoring` (start,
  send, resume) calls `refuse_claude`, which checks `refuse_if_stopping` first, and
  `chat/dispatch.rs::refuse_new_work` (chat start, and `draft_cmd::writable`, which
  `kickoff_cmd::confirm` calls) reads `refusal_message(&Refusal::Stopping)`, which the gate
  worker made say "The planner is restarting" in hosted mode. Stage membership-and-roles'
  `check_command` calls `refuse_claude` too. Plan 3's room server calls `refuse_if_stopping`
  directly. You edit none of these chat files: trace a chat start and a chat message in hosted
  mode while stopping and confirm both answer that text; a gap goes in loom memory and your
  report. The bridge's
  `Busy("the server is stopping")` stays as the backstop for a race; if a hosted path other than a
  race shows it to a person, record the path in loom memory and report it.
- `router.rs` has two stopping answers (`hold_until_loaded`, `read_request_body`): both go through
  one `stopping_response(ctx)` that says "The planner is restarting" in hosted mode and
  "the server is stopping" in solo, status 503, code `stopping`.
- Ends caused by the drain already carry `EndCause::Draining` (`plan_session/bridge/stopping.rs`).
  Later plans treat them as interrupted by a restart, never as a person's Stop or End; state that
  in the doc comment of `begin_shutdown`.

## Health checks

- `GET /healthz` answers 200 `ok` (text/plain) as soon as the listener accepts, in both phases of
  loading, without identity, Host or Origin checks and without touching the project.
- `GET /readyz` answers 200 `ready` once the project has loaded and the hosted context installed
  (`LoadState::Ready`), 503 `not ready` while loading or after a failed load, and 503 `stopping`
  from the first SIGTERM.
- Both only in hosted mode (solo answers them as it answers any unknown path), both carry no
  project data, and neither emits an operator log line (platforms probe every few seconds).
  `router.rs::handle` calls `operation::health::answer` first, before `serve_api` and
  `serve_static`.
- `OpEvent::Ready` is emitted once, in hosted mode, in `loading.rs::load_and_install` right after
  `ctx.loading().finish(LoadState::Ready)`; a stop during the load returns earlier and never emits
  it.

## Tests

- `shutdown_tests.rs`: steps run in order, with the first step's hook the slowest and start and end
  instants recorded; the join returns only after `FinishTurns`; a hook registered after `Announce`
  finished runs at once and the join waits for it; a hook registered during `Announce` for
  `WritePendingText` runs after `Announce`; an `Announce` hook that never returns is abandoned at its
  budget, reported once, the next step starts and the join still returns; `abort_all` with hooks in
  steps not yet started leaves the count at zero; every existing test passes unchanged.
- `operation/tests.rs`: `HOSTED_DEADLINE` is 25 s; `arm` exits with 0 after its duration and not
  when `finished` is set; `arm_hosted_deadline` returns `None` for a solo context and `Some` for a
  hosted one; `refuse_if_stopping` answers `Ok` before `begin_shutdown` and the exact text after, for
  a hosted context; `/healthz` and `/readyz` answer as above with no identity headers.
- The `Ready`, `Stopping`, `Stopped` and `Warning` events: assert them through the capture
  `hosted/oplog.rs` offers tests; when it offers none, the stop journey (surfaces worker) reads the
  log and a unit test checks the event values with `serde_json::to_value`.

## Contracts this worker's code must pass

`stop-steps-run-in-order`, `hosted-stop-exits-by-deadline`, `readyz-follows-load-and-stop` (it
starts through `crate::plan_server::launch::start_hosted` with a read-only check that blocks until
the test releases it, so it sees 503 during the load, then holds a `WritePendingText` hook during
the stop and expects a chat Start answered "The planner is restarting"; write it in
`operation/server_contract_tests.rs`, never in `tests/support.rs`, which stage membership-and-roles
owns) (see
the plan). Run `cargo test --lib plan_server::operation::`, `cargo test --lib
plan_server::shutdown` and `cargo test --test maintainability`.

## Report

Where the chat start and message refusals while stopping were checked or added, the order the
existing hooks drain in, which events the tests could assert, and any drift from the pinned names.
