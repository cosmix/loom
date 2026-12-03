# live-documents W1: transport

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md` (sections
"Binary frames on the tab's WebSocket" and "Transport limits") and the knowledge section
`architecture/plan-server.md#websocket` first. You own only the files listed for W1. W2 writes
the registry in parallel against the frame codec signatures below.

## Grounding (read these ranges before editing)

- `loom/src/plan_server/ws/conn.rs`: `run_connection` sends queued frames only between reads,
  and `read_one` blocks for the socket read timeout (250 ms, set in `web_server/ws.rs` `accept`
  through `SOCKET_TIMEOUT`). `Inbound::Binary` today goes to `on_bad_frame`.
- `loom/src/plan_server/ws/hub.rs`: `QUEUE_DEPTH = 64`, queue element `Arc<String>`,
  `deliver` serializes a `PlanMessage` once and `try_send`s it; a full queue unregisters the
  connection.
- `loom/src/web_server/limits.rs`: `MAX_CONNECTIONS = 64`, `MAX_WEBSOCKETS = 48`, `MAX_HELD`,
  `MAX_TERMINALS` as constants read by `Lane::capacity`; `Limits::new(max_inbound_bytes)`.
  Callers: `loom/src/plan_server/launch.rs:111` and `loom/src/commands/status/web/mod.rs:246`;
  tests in `loom/src/commands/status/web/tests/errors.rs` use the constants.

## Changes

1. `web_server/ws.rs`: `accept(stream, max_inbound, read_timeout: Duration)`; the dashboard's
   call passes the existing 250 ms; add `pub(crate) const PLAN_POLL: Duration =
   Duration::from_millis(20)` used by the planning server.
2. `web_server/limits.rs`: `pub struct Capacities { connections, websockets, held, terminals }`
   with `Capacities::DASHBOARD` (64, 48, 48, 8) and `Capacities::HOSTED_PLANNER` (256, 200, 200,
   8); `Limits::new(max_inbound_bytes, caps: Capacities)`; `Lane::capacity(self, &Limits)`. Keep
   the constants as the dashboard values for the existing tests, or update those tests to read
   `Capacities::DASHBOARD` (additions only, no lost assertion). Solo planner uses `DASHBOARD`.
3. `plan_server/launch.rs`: plan 1's `start_hosted` builds `Limits` the way solo does; pass
   `Capacities::HOSTED_PLANNER` there and `Capacities::DASHBOARD` on the solo path. Plan 1 does
   not edit `limits.rs`.
4. `ws/hub.rs`: `pub enum Frame { Text(Arc<String>), Binary(Arc<[u8]>) }`, `QUEUE_DEPTH = 256`,
   `send_binary_to_conn(id, Arc<[u8]>)` and `send_binary_to_conns(&[ConnId], Arc<[u8]>)`; the
   existing JSON methods wrap their frame in `Frame::Text`. `open_frames` stays text.
5. `ws/conn.rs`: `run_connection` gains `on_binary: &dyn Fn(&ConnCtx, &[u8])`; binary frames go
   there instead of `on_bad_frame`; send `Frame::Binary` as `Message::Binary`. Use
   `PLAN_POLL` for the planning connection. `send_pending` in `web_server/ws.rs` is the
   dashboard's; give the planning loop its own sender over `Frame`.
6. `live/frame.rs`: the codec of common.md. `pub enum Kind { Sync = 0, DocAwareness = 1,
   Pointer = 2, View = 3 }`, `pub fn encode(kind: Kind, channel: u16, payload: &[u8]) ->
   Vec<u8>`, `pub fn decode(bytes: &[u8]) -> Option<(Kind, u16, &[u8])>` returning `None` for
   fewer than 3 bytes or an unknown kind. Never index without a length check. Tests go in
   `live/frame_tests.rs`; `live/mod.rs` belongs to W2, so report the two lines
   (`pub mod frame;` and `#[cfg(test)] mod frame_tests;`) for the main agent to add.

## Tests

`ws/tests.rs` additions: binary round trip through `run_connection`; a full 256-frame queue
drops the connection; text frames keep working. Contract tests in `ws/contract_tests.rs` are
written before you start; never edit them; declare `#[cfg(test)] mod contract_tests;` in
`ws/mod.rs` only if the contract session did not.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::ws:: web_server::
commands::status::web::` passes. Report signatures changed and every caller you updated.

## Router

`loom/src/plan_server/router.rs` (`serve_websocket`, where `ws::run_connection` is called) passes the new
`on_binary` closure: `|conn: &ConnCtx, bytes: &[u8]| crate::plan_server::live::on_binary(ctx,
conn, bytes)`. W2 defines `live::on_binary(ctx: &Arc<PlanContext>, conn: &ConnCtx, bytes:
&[u8])` in `live/mod.rs`; it returns at once in solo mode. Plan 1 also edits this file for
the hosted admission through `IdentityGate::admit` and a `ConnCtx` that carries the person in
`serve_websocket`, and `/healthz`/`/readyz` in `handle`; it does not touch the `on_message` or
`on_bad_frame` closures or the other `run_connection` arguments. Read `serve_websocket` as
merged (its `conn_ctx` argument differs from today's), then add only the `on_binary` closure and
argument.
