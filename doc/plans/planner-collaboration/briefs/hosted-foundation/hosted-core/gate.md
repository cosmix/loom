# hosted-core / gate — a person on every request and WebSocket

Read `../common.md` first, then `doc/loom/knowledge/architecture/plan-server.md` "Gate order",
"Shared web_server layer" and "WebSocket". You connect the identity worker's `IdentityGate` (pinned
in `common.md`; it is written in parallel with you) to the server. Solo's path through
`gate::admit` and the token bootstrap must not change: every hosted change sits behind the
launch's `Mode`.

## You own

- `loom/src/web_server/serve.rs` (`ConnInfo` gains `pub peer: SocketAddr`, from the accepted
  stream's `peer_addr()`; a connection whose peer address cannot be read is closed),
  `loom/src/web_server/http.rs` (`RequestHead` gains `pub headers: Vec<(String, String)>`: every
  header not already a named field, names lowercased, values that are not UTF-8 dropped, plus
  `pub fn header(&self, name: &str) -> Option<&str>` that returns `None` when the name appears
  twice), `loom/src/web_server/head.rs` and `loom/src/web_server/access.rs` (below),
  `loom/src/web_server/unserved.rs` only where the new `ConnInfo` field must be filled
- `loom/src/plan_server/launch.rs` (`Mode`, `start_hosted`), `loom/src/plan_server/context.rs`,
  `loom/src/plan_server/gate.rs`, `loom/src/plan_server/router.rs`,
  `loom/src/plan_server/request.rs`, `loom/src/plan_server/ids.rs`,
  `loom/src/plan_server/ws/conn.rs`, `loom/src/plan_server/ws/hub.rs`,
  `loom/src/plan_server/watch.rs` (the 1 s tick call only), `loom/src/plan_server/hosted/push.rs`
- tests: `loom/src/plan_server/tests/hosted_gate.rs` (new) and its `mod` line in
  `loom/src/plan_server/tests/mod.rs`, `loom/src/plan_server/tests/support.rs` (`serve_hosted`,
  `get_as`, `post_as` as pinned in `common.md`, and the `access` field of its `RouteSpec` literal)
- the struct-literal sites your new fields break (add `peer`, `max_head_bytes`, `person: None`
  and nothing else): `loom/src/commands/status/web/mod.rs`,
  `loom/src/commands/status/web/config_api/request_lifecycle_tests.rs`,
  `loom/tests/web_server_contracts.rs`, `loom/src/plan_server/presence_tests.rs`,
  `loom/src/plan_server/ws/tests.rs`, `loom/src/plan_server/files/tests/startup.rs`,
  `loom/src/plan_server/commands/tests.rs`, `loom/src/plan_server/guidance/tests.rs`,
  `loom/src/plan_server/run/start/tests_refusal.rs`, `loom/src/plan_server/run/commit/tests_route.rs`,
  `loom/src/plan_server/run/dashboard/tests.rs`, `loom/src/plan_server/run/state/tests.rs`,
  `loom/src/plan_server/run/abandon/tests/route.rs`, `loom/src/plan_server/pressure/tests.rs`.
  `loom/src/plan_server/commands/contract_tests.rs` belongs to the access worker, who adds your
  `person: None` there too.
- `HostedConfig::for_tests(repository: PathBuf) -> HostedConfig` (`#[cfg(test)]`, in
  `hosted/config.rs` — ask the orchestrator to relay it to the config worker if it is missing when
  you need it): headers mode, oauth2-proxy field names, trusted proxy `127.0.0.1/32`, every other
  setting at its default, listen `127.0.0.1:0`.

## Launch

`pub enum Mode { Solo, Hosted(Arc<HostedConfig>) }`. `pub fn start_hosted(config: Arc<HostedConfig>,
runtime: RuntimePaths) -> Result<RunningServer>`: bind `config.listen` (walking forward from 7272
when `!config.port_fixed`, as solo does), no token, `AccessPolicy::hosted()`, open
`Records::open(runtime_dir, &records::schema::all_parts())`, build `IdentityGate` and
`IdentityLeases`, set `PlanContext.hosted`. `PlanContext::is_hosted` / `hosted()` as pinned.
`ServeConfig` gains `max_head_bytes: usize`: solo and the dashboard pass
`http::MAX_HEAD_BYTES` (16 KiB, unchanged); hosted passes 64 KiB (proxies
forward their own session cookies). `head.rs` peeks into a `Vec` of that size instead of the
16 KiB stack array.

`AccessPolicy::hosted()` hands `Host` and `Origin` decisions to the planning router: the shared
`serve` loop's Host gate must pass every request in hosted mode (the identity gate checks Host
against the pinned public URL), and `serve` must not fail closed for want of an `Auth` in hosted
mode. The dashboard never builds this policy.

## Gate

`router.rs` branches on the mode before `gate::admit`:

- Solo: unchanged.
- Hosted: `/` with `?token=` is not a bootstrap (serve the app as for `/`); `IdentityGate::admit`
  with `conn.peer`; on `Identified::OpenVisitor { cookie: None }` mint a cookie
  (`open::mint_cookie`) and continue as that visitor. Resolve the person: assertion and headers
  persons are upserted into `people` (`records::people::upsert_person`, at most once per minute
  per person: keep an in-memory `last_upsert` map; when it returns `true`, call
  `records::people::new_person_seen(ctx, &person)`); an open visitor's person is read from `people`
  (`nick:<id>`), and when there is no row yet, `display_name` is empty and
  `HostedView.needs_nickname` is true. Touch the lease. The browser cookie
  (`loom_plan_browser_<port>`) is still minted and checked as in solo, so `BrowserId` and
  `PublicId` keep working for presence; the access cookie is not used.
- Refusals: `NotSignedIn` on a page request (`GET` of a path that is not `/api/*`, not `/ws`, not
  an asset) answers 401 with a self-contained HTML page (no script, no app bundle): the heading
  "You are not signed in." and a link "Open <public origin> to sign in." whose `href` is the public
  origin. On `/api/*` and `/ws` it answers the JSON body pinned in `common.md`. `ForbiddenHost` and
  `ForbiddenOrigin` answer 403. Every refusal emits `oplog::emit(&OpEvent::Refused { status,
  reason, route: head.path, person })` with the reason word only.
- `check_route` in hosted mode: `route.role` is ignored (no holder in hosted mode);
  `RouteAccess::SoloOnly` answers 403 `{"error":"hosted","message":"Not available on a hosted
  planner."}` and emits `Refused`; every other `RouteAccess` passes here (enforcement against
  memberships arrives with stage membership-and-roles; write the match exhaustively so that stage
  adds arms, with a comment saying so).
- `PlanContext::require_authoring` in hosted mode returns `Ok(())` unless the server is stopping,
  when it returns `Refusal::Stopping`; `refusal_message(&Refusal::Stopping)` reads "The planner is
  restarting" in hosted mode. Solo unchanged.

`ApiRequest.person` and `ConnCtx.person` carry the `Arc<Person>`. `PlanContext::server_info`
fills the new `ServerInfo.hosted` and `You.person` fields the web worker defines (`may_create`
true for now, `sign_out_url` from `IdentityGate::sign_out_url`, `open` when no provider).

## Leases and sign-out

The 1 s tick (`watch.rs`) calls `IdentityLeases::expired(now)` and, for each id,
`PlanHub::close_person(id)`: send `PlanMessage::SignedOut`, then end those connections (add a
close flag the connection loop checks between reads). `hosted::push::to_person(ctx, id, msg)`
sends to every connection whose `ConnCtx.person` has that id; the hub keeps a
`person -> Vec<ConnId>` index updated on register and unregister. `GET /api/me` (the web worker
adds it) is an ordinary request, so it renews the lease; the web app calls it every 2 minutes.

## Contracts this worker's code must pass

`hosted-never-uses-token-gate`, `solo-gate-unchanged`, `solo-only-route-refused-when-hosted`,
`stale-lease-closes-connections` (see the plan). Test through `serve_hosted` over real loopback
sockets, as `plan_server/tests/` does; send identity headers from the test client.

## Report

The final `Mode`, `start_hosted` and `ConnInfo` shapes, and every solo test you had to touch (there
should be none beyond adding the new struct fields).
