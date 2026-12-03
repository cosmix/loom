# hosted-core / gate — a person on every request and WebSocket

Read `../common.md` first, then `doc/loom/knowledge/architecture/plan-server.md` "Gate order",
"Shared web_server layer" and "WebSocket". You connect the identity worker's `IdentityGate` (pinned
in `common.md`; it is written in parallel with you) to the server. Solo's path through
`gate::admit` and the token bootstrap must not change: every hosted change sits behind the
launch's `Mode`.

## You own

- `loom/src/web_server/serve.rs` (`ConnInfo` gains `pub peer: SocketAddr`, from the accepted
  stream's `peer_addr()`; a connection whose peer address cannot be read is closed;
  `ServeConfig` and `Shared` gain `max_head_bytes: usize`), `loom/src/web_server/http.rs`
  (`RequestHead` gains `pub headers: Vec<(String, String)>`: every header not already a named
  field, names lowercased, values that are not UTF-8 dropped, plus
  `pub fn header(&self, name: &str) -> Option<&str>` that returns `None` when the name appears
  twice; `read_head` takes the head limit; the hosted CSP), `loom/src/web_server/head.rs`,
  `loom/src/web_server/access.rs` (below)
- `loom/src/plan_server/launch.rs` (`Mode`, `start_hosted`), `loom/src/plan_server/context.rs`,
  `loom/src/plan_server/context_hosted.rs` (new), `loom/src/plan_server/hosted/admit.rs` (new),
  `loom/src/plan_server/gate.rs`, `loom/src/plan_server/router.rs`,
  `loom/src/plan_server/request.rs`, `loom/src/plan_server/ids.rs`,
  `loom/src/plan_server/ws/conn.rs`, `loom/src/plan_server/ws/hub.rs`,
  `loom/src/plan_server/ws/dispatch.rs` (`SetName` only), `loom/src/plan_server/watch.rs` (the
  1 s tick call only), `loom/src/plan_server/hosted/push.rs`
- the holder and Claude sites in "Holder sites" below: `loom/src/plan_server/chat/dispatch.rs`,
  `loom/src/plan_server/chat/mod.rs`, `loom/src/plan_server/chat/publish.rs`,
  `loom/src/plan_server/review/commands.rs`, `loom/src/plan_server/review/setup.rs`
- tests: `loom/src/plan_server/tests/hosted_gate.rs` (new) and its `mod` line in
  `loom/src/plan_server/tests/mod.rs`, the two share tests in that file (below),
  `loom/src/plan_server/tests/support.rs` (the test support pinned in `common.md`, and the
  `access` field of its `RouteSpec` literal)
- the struct literals and calls your new fields break, and nothing else in those files:
  - `ConnInfo` (`peer`): `loom/src/commands/status/web/terminal/tests_upgrade/shutdown.rs`
  - `ServeConfig` / `Shared` (`max_head_bytes`): `loom/src/commands/status/web/mod.rs`,
    `loom/src/commands/status/web/config_api/request_lifecycle_tests.rs`,
    `loom/tests/web_server_contracts.rs`, `loom/src/web_server/serve_tests.rs`
  - `RequestHead` (`headers: Vec::new()`): `loom/src/web_server/access_tests.rs`,
    `loom/src/web_server/access_contract_tests.rs`, `loom/src/plan_server/run/start/tests_refusal.rs`,
    `loom/src/plan_server/run/commit/tests_route.rs`, `loom/src/plan_server/run/dashboard/tests.rs`,
    `loom/src/plan_server/run/state/tests.rs`
  - `ApiRequest` (`person: None`, `sign_out_url: None`): `loom/src/plan_server/commands/tests.rs`,
    `loom/src/plan_server/guidance/tests.rs`, the four `run/*` test files above,
    `loom/src/plan_server/run/abandon/tests/route.rs`, `loom/src/plan_server/pressure/tests.rs`
  - `ConnCtx` (`person: None`, `sign_out_url: None`): `loom/src/plan_server/presence_tests.rs`,
    `loom/src/plan_server/ws/tests.rs`, `loom/src/plan_server/files/tests/startup.rs`
  - `Launch` (`mode`, `runtime`) and `PlanContext::unloaded`: `loom/src/plan_server/tests/loading.rs`,
    `loom/src/plan_server/tests/baseline.rs`
  - `http::read_head` (the head limit argument): `loom/src/commands/status/web/tests/socket.rs`
  - `ServerInfo` (`hosted: None`) and `You` (`person: None`): the solo literals in
    `loom/src/plan_server/context.rs` (the web worker adds the fields in `wire/server.rs`)
  The access worker adds `headers: Vec::new()` in `plan_server/gate_tests.rs` and `person: None`,
  `sign_out_url: None` in `plan_server/commands/contract_tests.rs`. The config worker adds
  `mode: Mode::Solo` and `runtime` to the two `Launch` literals in `plan_server/mod.rs`. The web
  worker updates the `server_info` call in `plan_server/server_info/mod.rs`.

`HostedConfig::for_tests(repository)` is the config worker's (`#[cfg(test)]`, pinned in
`common.md`); ask the orchestrator to relay it if it is missing when you need it.

## Launch

`pub enum Mode { Solo, Hosted(Arc<HostedConfig>) }`. `start_hosted(config, runtime, ownership,
read_only)` as pinned is built on `start_owned`: `Launch` gains `mode` and `runtime`, and
`PlanContext::unloaded` takes the runtime instead of computing it (solo callers pass
`server_runtime_paths(&root)?.0`; `PlanContext::new` computes it itself). In hosted mode
`start_owned` binds `config.listen` (walking forward from 7272 when `!config.port_fixed`, as solo
does), mints no token, uses `AccessPolicy::hosted()`, opens
`Records::open(&runtime.dir, &records::schema::all_parts())`, builds `IdentityGate` (with
`KeyCache::load` for an assertion provider) and `IdentityLeases::default()`, and stores the
`Hosted` value on `PlanContext` (a `OnceLock<Hosted>` field) before the accept loop starts.
`Hosted`, `is_hosted`, `hosted`, `acts_as_holder`, `refuse_if_stopping`, `refuse_claude` and the
hosted parts of `server_info` live in `context_hosted.rs`; `context.rs` keeps one-line calls.
`start_hosted` builds `Limits` as solo does. The lock, the stop handler and publishing the lock
record belong to the config worker's `hosted/run.rs`.

`ServeConfig.max_head_bytes`: solo and the dashboard pass `http::MAX_HEAD_BYTES` (16 KiB,
unchanged); hosted passes 64 KiB (proxies forward their own session cookies). `head::complete`
peeks into a `Vec` of that size instead of the 16 KiB stack array, and `http::read_head` takes
the same limit (`serve.rs` passes `shared.max_head_bytes`). Test in `hosted_gate.rs`: a request
with a 40 KiB `Cookie` header gets 200 from a hosted server and the existing 431 from solo.

`AccessPolicy::hosted()` hands `Host` and `Origin` decisions to the planning router: the shared
`serve` loop's Host gate passes every request in hosted mode (the identity gate checks Host
against the pinned public URL), and `serve` does not fail closed for want of an `Auth` in hosted
mode. The dashboard never builds this policy.

CSP: `http.rs` gains `HOSTED_CONTENT_SECURITY_POLICY`, solo's policy with
`img-src 'self' data: blob: https:` (provider avatars; the markdown renderer never emits an
image). `response_head` and `write_response_with_headers` take the policy text, every existing
caller passes `CONTENT_SECURITY_POLICY`, and the planning router's `serve_static` passes the
hosted one when `ctx.is_hosted()` (the page's policy governs its images). A Rust test checks both
headers.

## Gate

`router.rs` calls `admit_hosted(..)` (in `hosted/admit.rs`) in hosted mode where solo calls
`gate::admit`, for `serve_api`, `serve_websocket` and `serve_static`:

- Solo: unchanged.
- Assets (`/assets/*`, `/fonts/*`, the root files `serve_static` serves) need no identity: run
  `IdentityGate::admit(head, conn.peer, false)`, answer 403 on `ForbiddenHost`, and serve the
  file on any other outcome.
- `/` with `?token=` is not a bootstrap (serve the app as for `/`).
- Every other request: `IdentityGate::admit(head, conn.peer, websocket)`. On
  `Identified::OpenVisitor { cookie: None }` mint a cookie (`open::mint_cookie`) and continue as
  that visitor. Resolve the person: assertion and headers persons are upserted into `people`
  (`records::people::upsert_person`; keep an in-memory `last_upsert` map of person id to the
  instant and the profile last written: upsert when a minute has passed or when the request's
  display name, email, avatar or groups differ from that profile, so a change at the provider
  shows on the next request (section 01) while an unchanged profile writes at most once a minute;
  unit-test both cases; when it returns `true`, call `records::people::new_person_seen(ctx,
  &person)`); an open visitor's person is read with `records::people::get(nick:<id>)`, and when
  there is no row yet, `display_name` is empty and `HostedView.needs_nickname` is true. The
  browser cookie (`loom_plan_browser_<port>`) is minted and checked as in solo (a WebSocket
  without one is refused), so `BrowserId` and `PublicId` keep working for presence; the access
  cookie is not used.
- `Admitted` carries the person, `sign_out_url` (from `IdentityGate::sign_out_url(head, peer)`,
  computed here) and `set_cookies` (the browser cookie when minted, the person cookie when
  minted: an open visitor's first response sets both). `minted()` still means the browser id was
  minted. `router.rs` copies the person and `sign_out_url` into `ApiRequest`, and into the
  `ConnCtx` it builds with `conn_ctx(browser)` before `ws::run_connection`.
- Leases: when `config.provider` is `Some` and the browser id was not minted, touch
  `IdentityLeases::touch(&person.id, &browser, Instant::now())` on every admitted request and
  WebSocket upgrade. An open planner has no leases.
- Refusals: `NotSignedIn` on a page request (`GET` of a path that is not `/api/*`, not `/ws`, not
  an asset) answers 401 with a self-contained HTML page (no script, no app bundle): the heading
  "You are not signed in." and a link "Open <public origin> to sign in." whose `href` is the public
  origin. On `/api/*` and `/ws` it answers the JSON body pinned in `common.md`. `ForbiddenHost` and
  `ForbiddenOrigin` answer 403. Every refusal emits `oplog::emit(&OpEvent::Refused { status,
  reason, route: head.path, person })` with the reason word only.
- `check_route` in hosted mode: `RouteAccess::SoloOnly` answers 403 `{"error":"hosted",
  "message":"Not available on a hosted planner."}` and emits `Refused`, before `check_body`;
  `route.role` is ignored (no holder in hosted mode); every other `RouteAccess` passes here.
  Write the match on `RouteAccess` exhaustively, with a comment saying stage
  membership-and-roles adds the membership checks there (through `gate_require`, reading
  `admitted.person`), so that stage needs no `router.rs` change.

`PlanContext::require_authoring` in hosted mode returns `Err(Refusal::Stopping)` for
`Take::TakeIfFree` while the server is stopping, and `Ok(())` otherwise: there is no holder and
no read-only refusal (Decision 18: saves continue without Claude). In hosted mode
`refusal_message` reads "The planner is restarting" for `Refusal::Stopping` and the banner text
"Claude is not available on this planner. Contact your administrator." for
`Refusal::ReadOnlyMode`. Solo unchanged. `chat/dispatch.rs::refuse_new_work` (used by chat start
and `draft_cmd`) reads `refusal_message(&Refusal::Stopping)`, so in hosted mode it answers "The
planner is restarting" with no edit of its own; stage hosted-operation relies on this.

`server_info(browser, public_id, person, sign_out_url)` fills, in hosted mode, `ServerInfo.hosted`
(`open` when no provider, `sign_out_url`, `may_create: true`, `needs_nickname`), `You.person`
(the `PersonView` of the person), `remote: false`, and `read_only` as one
`MissingPrereq { what: PrereqKind::Claude, message: <banner text>, fix: "" }` when read-only,
else empty. `hello` passes `conn.person` and `conn.sign_out_url`.

Presence: when a hosted connection registers, set its presence name to the person's
`display_name` (`ctx.presence().set_name`); `ws/dispatch.rs` ignores `ClientMessage::SetName`
when `ctx.is_hosted()`.

## Holder sites

In hosted mode nobody holds authoring. Each direct use of the holder, by function:

- `chat/dispatch.rs::take_authoring` (start, send, `draft_continue::resume`): hosted calls
  `ctx.refuse_claude()` (mapped to `String`) and returns `Ok(false)`; it takes no authoring and
  calls no `remember_holder`, so `give_back` does nothing.
- `chat/dispatch.rs::on_chat` (withdraw, interrupt, end, permission, the fetch answers, set
  aside): unchanged. `require_authoring` with `Take::HolderOnly` is `Ok` in hosted mode, during a
  stop too, as solo lets the holder answer prompts during the final write. No chat runs without
  Claude, so no read-only check is added here.
- `chat/draft_cmd.rs::writable` (start, `kickoff_cmd::confirm`, resume, discard): unchanged; it
  refuses stopping and read-only, and its refusals read the hosted texts through
  `refusal_message` (read-only gives the banner text). `kickoff_cmd::confirm` goes through
  `writable` and its `require_authoring(Take::HolderOnly)` is `Ok` in hosted mode, so
  `kickoff_cmd.rs` needs no edit. Stage membership-and-roles' `check_command` also refuses a
  hosted `ConfirmKickoff` and `ContinueKickoff` through `refuse_claude`.
- `chat/mod.rs::open_snapshots`: `holder` is `ctx.acts_as_holder(&conn.browser)`;
  `remember_holder` runs in solo only. `ChatState::holder` keeps `is_holder` (it answers `None`
  in hosted mode).
- `chat/publish.rs::delta`, `ChatDelta::Queue` arm: hosted broadcasts the full queue delta (texts
  included), matching the snapshot every hosted tab receives; solo unchanged.
- `review/commands.rs::dispatch`: hosted answers `Suggest` and `SuggestionAnswer` with
  `ReviewMessage::Refused { reason: "Not available on a hosted planner." }` before `suggest`'s
  `is_holder` and `answer`'s `require_authoring` run.
- `review/setup.rs::replay_pending`: hosted returns no frames (no suggestion exists in hosted
  mode).
- `summaries/routes.rs::writable`: the access worker routes it through `acts_as_holder`.
- `run/dashboard.rs::dashboard_response`: no change; only `/api/run/dashboard` reaches it, which
  is `SoloOnly`, and `run::install` is skipped in hosted mode.
- `files/save.rs` and `pressure/driver.rs`: no change (`require_authoring` above; pressure is
  not installed in hosted mode).

## Leases and sign-out

The 1 s tick (`watch.rs::spawn_tick`) calls `hosted::push::close_stale(&ctx, Instant::now())` in
hosted mode. `close_stale` does nothing without a provider; otherwise, for each pair from
`IdentityLeases::expired(now)`, it calls `PlanHub::close_person_browser(id, browser)`. The hub's
`Entry` gains the connection's `PersonId` (from `ConnCtx.person` at `register`).
`close_person_browser` delivers `PlanMessage::SignedOut` to that person's connections from that
browser, then removes them, which ends each loop once its queued frames are written (the hub
already closes a connection by dropping its sender). `close_person` does the same for every
browser of the person. A browser that changes account keeps its earlier sockets bound to the
earlier person: requests as the new person renew only (new person, browser), so those sockets
close when the earlier pair expires, and the new person's sockets on that browser stay (contract
`stale-lease-closes-connections` drives two browsers of one person and one account change).
`hosted::push::to_person(ctx, id, msg)` sends to every connection whose
entry has that id. `GET /api/me` (the web worker adds it) is an ordinary request, so it renews the
lease; the web app calls it every 2 minutes.

## Share tests

`loom/src/plan_server/tests/mod.rs`: `share_on_loopback_gives_the_tokenized_url` and
`a_wildcard_bind_is_remote_and_offers_no_tunnel` request `GET /api/share`, which the web worker
removes. Retarget both onto `GET /api/server`: keep the `remote` and `port` assertions, drop the
share link's `url`, `bind` and `tunnel` assertions, and rename them (and their `skip` names)
`loopback_bind_is_not_remote` and `a_wildcard_bind_is_remote`.

## Contracts this worker's code must pass

`hosted-never-uses-token-gate`, `solo-gate-unchanged`, `solo-only-route-refused-when-hosted` (a
`POST /api/run/start` with `Content-Type: application/json` and body `{}`),
`stale-lease-closes-connections` (two browsers of ada, bo's browser changing account to cy, then
`close_stale` at t0 + 301 s and t0 + 501 s: only the expired (person, browser) pairs get
`signed_out` and close), `large-head-admitted-when-hosted`, `hosted-csp-allows-avatars`,
`hosted-installs-no-run-strip` and `hosted-summaries-auto-from-config` (the last two exercise the
access worker's install changes).
Test through `tests::support::serve_hosted(HostedConfig::for_tests(..))` over real loopback
sockets, as `plan_server/tests/` does. `hosted_gate.rs` also covers: the 40 KiB head, both CSP
headers, an asset served without identity, `SetName` ignored in hosted mode, and a hosted
`ServerInfo` with `remote: false`.

## Report

The final `Mode`, `start_hosted`, `Admitted` and `ConnInfo` shapes, and every solo test you had
to touch (there should be none beyond the struct fields and the two share tests).
