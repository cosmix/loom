# plan-server / C3b: HTTP helpers, the accept loop and its wake (codex unit)

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. Paths are relative to the `loom/` crate directory. No git, no `.loom/`; run no test that needs tmux, a git repository fixture, the network or a confined child (compile it, say so in the report). Wave 2, beside C1a, C1b, C2 and C3a, whose files are disjoint from yours. Do parts A, B, C, D, E in that order.

## Goal

`web_server` owns the reason phrases, the WebSocket accept, the redirect cookies and the page response that the dashboard server and the planning server each wrote. The accept loop waits in `poll` instead of sleeping 50 ms between accepts, and a stop wakes it at once through `web_server::wake(local)`. Log lines and reply bodies that the planning server also emits no longer say "dashboard".

## Files owned

`src/web_server/**`, `src/commands/status/web/**`, `src/plan_server/ws/**`, `src/plan_server/router.rs`, `src/plan_server/worker_owner.rs`. You create `src/web_server/http_tests.rs`. You edit no file outside these.

## Read only

`src/plan_server/request.rs` (S1 repoints it in wave 3 onto your `http::reason_phrase`; its own `reason_phrase` and its call of `http::write_response_with_headers` stay compiling during wave 2, so keep `write_response_with_headers(stream, status, reason, content_type, body, send_body, extra_headers)` exactly as it is). `src/plan_server/mod.rs` (`RunningServer::stop` stores `running = false` at ~130 before it calls `workers.stop()`). `tests/web_server_contracts.rs` calls `http::write_response(stream, status, reason, content_type, body, send_body)`: keep that signature. `src/plan_session/commands/reader.rs` ~150 shows the `nix::poll` call shape (`PollFd::new(fd, PollFlags::POLLIN)`, `poll(&mut fds, timeout)`, `Errno::EINTR`).

## A. Reason phrases

1. Add `pub fn reason_phrase(status: u16) -> &'static str` to `web_server/http.rs`: the table of `plan_server/request.rs` (200, 201, 204, 302, 400, 401, 403, 404, 405, 409, 411, 413, 415, 422, 429, 503, 507) plus `408` "Request Timeout", `431` "Request Header Fields Too Large", `500` "Internal Server Error"; any other status `>= 500` "Internal Server Error", else "Unknown". Add `src/web_server/http_tests.rs`, declared `#[cfg(test)] mod http_tests;` in `web_server/mod.rs`, with one test per phrase group pinning every status above (507 included: S1 repoints the existing `insufficient_storage_has_its_own_reason_phrase` test to this function).
2. Delete `reason_for` in `status/web/config_api/request.rs`. `connection::fail` and `connection::respond` lose their `reason` parameter, and so do `head.rs::fail_head`, the `Reply` tuple and `refusal` in `status/web/terminal/history.rs`; every call site (`serve.rs`, `bootstrap.rs`, `head.rs`, `status/web/router.rs`, `status/web/connection.rs`, `terminal/upgrade.rs`, `config_api/request.rs`, `unserved.rs`) passes nothing, and the helpers call `http::reason_phrase`. Find every site with `rg -n 'fail\(|respond\(|fail_head|refusal\(|reason_for' src/web_server src/commands/status/web`.

## B. WebSocket accept

Move `accept(stream, max_inbound) -> io::Result<WebSocket<TcpStream>>` (config, `accept_with_config`, both timeouts; error text `WebSocket handshake failed: {error}`), `SOCKET_TIMEOUT`, and a `send_pending(socket, rx) -> Option<usize>` (frames written; `None` when the socket failed or the hub dropped it) into `web_server/ws.rs` as `pub(crate)`. `ws::handle` and `plan_server/ws/conn.rs` (`accept` at ~93, its write loop) call them; `conn.rs` sets `last_write = Instant::now()` when `send_pending` returns `Some(n)` with `n > 0`, and deletes its copies. `SOCKET_TIMEOUT` is 250 ms in both copies. `ws::handle` logs a failed `accept` with `tracing::warn!("{error}")` and returns; the planning server's error text changes from "planning WebSocket handshake failed: .." to "WebSocket handshake failed: .." (no test pins either text). `conn.rs` still ends with a final `send_pending` before `close`, ignoring its result; `keep_alive` and `write` keep their own `last_write` updates for the frames they send. The terminal lane's own `accept_with_config` in `status/web/terminal/upgrade.rs` stays: it sets no socket timeouts and logs its own text.

## C. Cookies and pages

1. `http::write_redirect(stream, location, set_cookies: &[&str], extra_headers)` and `response_head` take every cookie as a slice and write one `Set-Cookie:` line per entry, in order. `bootstrap.rs` passes `&[&cookie]`; `plan_server/router.rs` `bootstrap` (~132) passes `&[access, browser_cookie]` (the browser cookie only when minted) with `[REFERRER_POLICY]` as `extra_headers`, in place of pushing a second `Set-Cookie` header tuple. `response_bytes` (test-only) passes `&[]`. The origin policy and refusal text of the two bootstraps differ and tests pin them: do not merge the functions.
2. `assets::page_response(page: Option<&'static [u8]>, not_embedded: &'static str) -> (u16, &'static str, &'static [u8])`: `(200, "text/html; charset=utf-8", body)` or `(503, "text/plain; charset=utf-8", message bytes)`. `status/web/connection.rs` `index_response` and `plan_server/router.rs` `serve_static` (its `APP_PAGE` branch; the 404 branch for `/assets/` stays) call it with their own messages; `index_response` returns `(status, content_type, body)`, so the tuple patterns in `status/web/tests/pure.rs` (~107, ~111) and `status/web/tests/embedded.rs` (~17) lose their middle `_`.

## D. The accept loop

`serve.rs` `serve` keeps the non-blocking listener. Replace the 50 ms sleep on `WouldBlock` with `nix::poll`: poll the listener's fd for `POLLIN` with `ACCEPT_BACKSTOP`, a `pub(super) const` of 1 s (`PollTimeout::try_from(Duration)`); `EINTR` counts as not ready. After readiness call `accept`; `WouldBlock` loops back to `poll` without sleeping; any other error warns and sleeps 50 ms as today (EMFILE would spin). Check `running` after every return from `poll` and after `accept`; a connection accepted while `running` is false is dropped unserved. Add `pub fn wake(local: SocketAddr)` to `serve.rs`, re-exported by `web_server/mod.rs` next to `serve`: connect to `local` (to loopback of the same family when `local` is unspecified) with a 1 s timeout and drop the stream. Callers that store `false` into `running` call `wake`: `worker_owner.rs` `Workers::stop` (first statement, with `self.local`; its callers store the flag first, `RunningServer::stop`), the failure branch of `Workers::launch` (after both stores, with the started `workers.local`), and the Ctrl-C closure in `status/web/mod.rs` `execute` (capture `local`, which `execute` already computes before the handler). About twenty tests store the flag directly; the backstop ends their loops within 1 s. `plan_server/loading.rs` stores `false` into `running` on a failed load and is left alone: the backstop ends that loop within 1 s.

A polling loop that sleeps 50 ms between accepts also finishes quickly after a stop, so a stop-latency test alone passes on the old loop. Count the idle returns instead: add a `#[cfg(test)] pub(super) idle_returns: AtomicUsize` field to `Shared`, initialised to zero in `serve` and in the literal `Shared { .. }` of `serve_tests.rs`, incremented each time `accept` returns `WouldBlock`. In `serve_tests.rs` (module `web_server::serve::tests`) add two tests, each skipped when `loopback_bindable()` is false as the existing test does, with the file's `EmptyRouter`, `AccessPolicy::new(local, None)`, `Limits::new(1024)`: (1) `accept_loop_parks_in_poll_and_wakes_on_connect`: serve a bound listener on a thread, sleep 600 ms with no connection, assert `idle_returns` is at most 1 (the 50 ms loop reaches about 12), store `false`, call `wake`, and require the thread to finish within `ACCEPT_BACKSTOP / 2`; (2) `accept_loop_stops_within_the_backstop_without_a_wake`: as (1) but store `false` without `wake`, and require the thread to finish within `ACCEPT_BACKSTOP * 3`.

## E. Strings the planning server shares

The shared server code answers planning-server clients too, so its text says "web server". Change these exact strings: `serve.rs` "dashboard accept failed" to "web server accept failed"; `ws.rs` "dashboard WebSocket handshake failed" (replaced by the logged error of part B, `WebSocket handshake failed: {error}`); `head.rs` "dashboard client closed before sending a request head", "dashboard request head was invalid" and "dashboard request peek failed" to "web server ..."; `unserved.rs` the two log lines "dashboard could not spawn a connection thread" and "dashboard could not configure a client socket", and the two reply bodies `b"dashboard connection limit reached"` and `b"dashboard could not serve this connection"` to `b"web server connection limit reached"` and `b"web server could not serve this connection"`. Tests that pin them (`status/web/tests/socket_edges.rs` ~53 matches only "connection limit reached") need no edit; update any that match the old prefix. The "dashboard ..." log lines in `status/web/**` stay: only the dashboard emits them. Fix the `worker_owner.rs` comment (~145) that says "Context extensions": the owner is the context's services.

## Traps

- Unchanged by design: the three `Host` checks (`serve.rs` ~183, `plan_server/gate.rs` `admit`, `status/web/terminal/upgrade.rs`; `gate_tests` pins `admit`'s 403 and the terminal lane states why it re-checks), `Hub` and `PlanHub` fan-out (they differ in targeting and keys; the shared part is one `try_send`), the 411-versus-0 body-length difference, both JSON content-type checks.
- The wake connection reaches `unserved::spawn_connection` only if `running` is still true; with the flag cleared it is dropped after `accept`.
- `wake` must never block a stop: bounded 1 s connect, errors ignored.
- Other units' test files may not compile until they finish; errors outside your territory are theirs.

## Done when

`rg -n 'fn reason_for|fn reason_phrase' src` shows only `src/web_server/http.rs` and S1's `src/plan_server/request.rs`; `rg -n 'dashboard (accept|WebSocket|client closed|request|could not (spawn|configure|serve))|dashboard connection limit' src/web_server` is empty; `cargo check --lib` passes; the two new accept tests and `http_tests` pass; the idle-return assertion of the first accept test fails when the 50 ms sleep is put back, and you confirm that once by temporarily restoring the sleep (revert it afterwards).

## Proof

```bash
cargo check --lib
cargo test --lib web_server::
cargo test --lib web_server::serve::tests::accept_loop
cargo test --lib commands::status::web::
cargo test --lib plan_server::ws::
cargo test --lib plan_server::worker_owner --no-run
```
