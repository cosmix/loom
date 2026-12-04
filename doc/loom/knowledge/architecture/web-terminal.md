# Web Terminal

>

## Enablement and the port-scoped cookie token

`loom status --web --terminals` turns on a write lane; bare `--web` never mints a
`TerminalLane` and every `/ws/terminal/*` request 404s before any other check runs
(`terminal/upgrade.rs::admit`, `lane` argument `None`). The token itself comes from
`web_server::token::mint()`, called from `mod.rs::auth_token`
whenever the bind is remote or `--terminals` is set; `TerminalLane::from_token`
(`terminal/upgrade.rs::from_token`) wraps it with a cookie name from
`TerminalLane::cookie_name(port)` — named `loom_dashboard_<bound port>` because cookies
carry no port scope and loom deliberately runs several dashboards at once
(`web_server::listener::bind_first_available_port(host, start)`); one fixed name would let opening a
second instance's tokenized URL silently steal the first instance's cookie. In remote mode
this same token also backs the cookie that gates `POST /api/config` (`web_server::auth::Auth`,
`ServeOptions` requires `dashboard_token`/`terminal_token` to agree when both are set);
viewing routes never ask for it. A remote bind mints and prints the token even without
`--terminals`, since remote settings writes need it.

Bootstrap: `GET`/`HEAD /?token=<presented>` (`web_server::bootstrap::bootstrap_cookie`, called from `DashboardRouter::upgrade`) — right token sets the cookie via a 302 redirect to `/` with `Set-Cookie:
loom_dashboard_<port>=<token>; Path=/; HttpOnly; SameSite=Strict`
(`TerminalLane::bootstrap_cookie`, `terminal/upgrade.rs::bootstrap_cookie`); wrong token is a 403; no
`token` query param falls through to the ordinary page. In remote mode this route also
checks `Origin` (optional but, if present, must match the connection's own address) ahead of
the token exchange. The printed startup line (loopback, terminals enabled) is
`http://127.0.0.1:<port>/?token=<token>  (terminals enabled; Ctrl-C to stop)` (`commands/status/web/startup.rs::print_startup`).

## Admission order (`terminal/upgrade.rs::admit`, :85-134)

Checked in this order, each a hard refusal before the next runs — re-asserted at the lane
rather than trusted to the HTTP router above it, because this is a keystroke-injection
surface:

1. `policy.host_allowed(local, head)` — DNS-rebinding gate in loopback posture, exact
   socket-identity gate in remote posture; shared with the rest of the dashboard.
2. Lane present (`--terminals` was passed) — else 404, indistinguishable from an unknown
   route.
3. `origin_matches_host` (`terminal/upgrade.rs::origin_matches_host`, which calls the shared `web_server/access.rs::same_origin`) — `Origin` must be `http`/`https`
   with an authority equal to `Host` (ASCII case-insensitive, no path or userinfo); WebSockets ignore same-origin policy so this is
   the browser-side half of the gate. On a loopback bind `Host` may carry any port, so a forwarded tunnel port passes; the lane does not call `AccessPolicy::origin_allowed` itself ([open point](../concerns/review-remediation-followups.md#dashboard-and-runtime)).
4. `lane.cookie_matches(head.cookie)` — the cookie half; constant-time token compare
   (`token::matches`).
5. `terminal_path` (`terminal/upgrade.rs::terminal_path`) parses `/ws/terminal/<stage-id>/<view|control>`
   and rejects a `stage_id` that is not `is_plain_identifier`.
6. `acquire_terminal_slot` against `MAX_TERMINALS = 8` (`web_server/limits.rs::MAX_TERMINALS`); when every slot is taken the handshake still completes and the socket closes with `CLOSE_BUSY` (4011), so the browser can tell it from a bad cookie.
7. `running` (server not mid-shutdown): the handshake completes and the socket closes with 1001, before a slot is taken.

Only after all seven does `handle_upgrade` (`terminal/upgrade.rs::handle_upgrade`) call
`tungstenite::accept_with_config` (capped at `MAX_INBOUND_BYTES = 64 KiB`, `status/web/mod.rs::MAX_INBOUND_BYTES`,
the one value also given to `Limits::new` for `web_server/ws.rs` and read by `bridge::configure`) and `start_bridge`
(`terminal/upgrade.rs::start_bridge`) resolves the target and spawns the PTY.

## Close-code contract (`commands/status/web/terminal/protocol.rs` `CLOSE_*`, pinned byte-for-byte against

`web/src/api/terminal.ts::handleKnownClose`, via
`tests_route.rs::close_codes_match_the_literal_wire_values_the_browser_depends_on`. Three
classes of refusal close code, `4004/4008/4009`, the attach and capacity codes `4010/4011`, plus the ordinary WebSocket codes:

| Code | Name                    | Meaning                                                                   | Page reaction                                                                                 |
| ---- | ----------------------- | ------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| 1000 | `CLOSE_ENDED`           | tmux attach client exited normally                                        | `ended`                                                                                       |
| 1001 | `CLOSE_SERVER_STOPPING` | dashboard shutting down                                                   | `dropped` ("server stopping")                                                                 |
| 1009 | `CLOSE_TOO_LARGE`       | frame past `MAX_INBOUND_BYTES`, input stream desynced                     | `refused` ("input too large") — never retried, since a retry resends the same oversized frame |
| 4004 | `CLOSE_UNKNOWN_STAGE`   | no stage with that id                                                     | `refused`, permanent, page never retries                                                      |
| 4008 | `CLOSE_REFUSED`         | `Unrenderable`, or `Stop::Stalled` (gate never reopened)       | `refused`, permanent                                                                          |
| 4009 | `CLOSE_NOT_YET`         | `NoSession`/`NotReady` — stage exists, may become attachable              | `waiting`, page retries after `RETRY_WAITING_MS = 2000`                                       |
| 4010 | `CLOSE_ATTACH_FAILED`   | the stage session could not be resolved, or its tmux attach client could not start | matched literally by `terminal.ts`                                                  |
| 4011 | `CLOSE_BUSY`            | every terminal slot is taken (sent after the handshake completes)         | matched literally by `terminal.ts`, told apart from a bad cookie                              |

**Ready frame.** Once the tmux client is attached, the bridge sends one text frame, `READY_FRAME` = `{"ready":true}` (`upgrade.rs::run_attached`), before it reads the PTY, so no binary terminal output can precede it; if that send fails the child is shut down. `terminal.ts` matches it literally.

## Resolver: from stage id to a tmux target (`resolve.rs`)

`resolve_target` composes two independent lookups, never trusting a status
field: `known_stage` from `fs::stage_store::load_stage` (does the stage exist at all),
and `live` from `live_tmux_sessions(work_dir.root())` — the PID-verified liveness list
(`orchestrator/terminal/tmux/viewer.rs::live_tmux_sessions`; a recorded session is live only if its PID
still resolves to the right process identity, so a `Paused` session — no live PID — is never
in `live`). `resolve` filters `live` to the stage via `matches_for_stage`, then
`pick_newest` (`attach/mod.rs::pick_newest`, max by `created_at`) picks the same session `loom
attach` would. `target_for` then requires `tmux_session_name`/`socket_name` to
both be `is_plain_identifier` (`Refusal::Unrenderable` otherwise) and the tmux endpoint
`ready` (`endpoint_ready`, else `Refusal::NotReady`). No live match is `Refusal::NoSession`; the
stage must exist (`Refusal::UnknownStage` otherwise). No refusal depends on how the session was
started: every session is a tmux session.

## The poll-based bridge loop (`bridge.rs::run_with`, :75-123)

One thread per terminal, `nix::poll` over the PTY master fd and the TCP fd, no async
runtime. Per iteration: check `running`, check `gate_stalled`, `poll_ready`, drain PTY→socket
(`pump_pty`), drain socket→PTY (`pump_socket`, gated), drain the pending-input queue into the
PTY (`drain_pending`), check `socket_gone`.

- **Non-blocking, close-on-exec master.** `PtyChild::spawn` (`pty.rs::spawn`) sets
  `O_NONBLOCK` on the master fd via `fcntl` — `read`/`write_some` translate `EAGAIN` to
  `Ok(None)`/`Ok(0)` rather than blocking the bridge thread. `pty.rs::open_pty` opens both
  ends close-on-exec in the opening call on Linux: `posix_openpt(O_CLOEXEC)` for the master,
  and `open_slave` takes the slave of that master from the kernel with `TIOCGPTPEER`, falling
  back to the `ptsname_r` path when the ioctl is refused. A master any child keeps across its
  exec stops `shutdown`'s `drop(master)` from hanging up the slave — see
  mistakes/web-terminal.md. The non-Linux variant uses `openpty` and sets `FD_CLOEXEC`
  afterwards.
- **Bounded pending-input queue.** `MAX_PENDING_INPUT = 64 KiB` staged in a
  `VecDeque<u8>` between the socket and the PTY. `poll_ready` narrows the TCP
  event mask to `POLLIN` only while `pending < MAX_PENDING_INPUT`; at the cap it asks for
  nothing, so the kernel's own TCP receive window pushes back on the browser instead of the
  queue growing without bound. `MAX_INBOUND_MESSAGES = 64` additionally bounds how
  many messages one `pump_socket` pass parses, since view-mode input and resize frames are
  parsed and discarded without ever reaching `pending` and could otherwise starve PTY output
  reads in the same iteration.
- **Timeouts.** `READ_TIMEOUT = 5ms` / `WRITE_TIMEOUT = 250ms` on the TCP stream
  (`configure`); `POLL_TIMEOUT_MS = 50` per `poll` call; `MAX_WRITE_BUFFER = 2
MiB` on the WebSocket's own outbound buffer.
- **Gate-stall deadline.** Masking `POLLIN` off the gated socket means a half-closed peer
  (FIN → `POLLIN`/`POLLRDHUP` on Linux, never `POLLHUP` — see mistakes file) is invisible for
  the whole gated window, and no read-based EOF probe works either, since the gate exists
  precisely because the receive queue is left unread. `gate_stalled` instead
  times the queue sitting at its cap; past `GATE_STALL_TIMEOUT = 30s` the loop gives up
  (`Stop::Stalled` → close code 4008). This is the only mechanism that also covers a peer
  that is alive but has wedged the PTY, where no readiness flag or FIN is ever sent.
- **Keepalive and silence** (`bridge/liveness.rs`, `bridge.rs::keepalive`). The loop pings the peer every 15 s (`Timing::DEFAULT.keepalive`), never queued behind a stalled frame, and drops a peer that has sent nothing, a pong included, for 60 s (`silence`, `Stop::Peer`). The silence deadline is paused while the input gate is shut: the socket is not read then, so a live peer's pongs sit unread. A client that stopped reading is not a dead one: a `WRITE_TIMEOUT` expiry leaves the frame in tungstenite's out-buffer for the next flush, and `MAX_WRITE_BUFFER` terminates a stall that never clears.
- **Shutdown drain.** `finish` closes the WebSocket (4008 with reason for
  `Stop::Stalled`, matching what `terminal.ts` already labels "refused") then calls
  `PtyChild::shutdown` (`pty.rs::shutdown`): drop the master (which hangs up the slave), poll
  `try_wait` up to 2s, then `kill`+`wait`; it returns the child's exit status. A terminal slot, its
  PTY, and its tmux child stay held for up to that 2s even on a clean close — see
  concerns/web-dashboard-latent-issues.md.

## View mode: one tmux attach for both modes, input gated by the bridge (`resolve.rs::attach_args`, :121-133)

Both modes run the same `tmux -L <socket> -T 256,RGB attach-session -t <session>` on a PTY
sized to the browser window (`WindowSize { cols: 120, rows: 36 }` at spawn, `upgrade.rs::start_bridge`,
then `TIOCSWINSZ` via `PtyChild::resize` on each resize frame). Neither tmux flag is passed:
`ignore-size` would force the agent's real terminal size (commonly ~220 columns) into the
dashboard's well, and `-f read-only` also drops PageUp/PageDown, which view-mode paging needs.
Under tmux's `window-size latest` the dashboard client resizes the agent's window, as `loom
attach` does.

View mode is enforced by the bridge alone (`bridge.rs::apply_client_frame`): a `ClientFrame::Input` reaches
the pending queue only in `Mode::Control` and is parsed and discarded in `Mode::View`, so a
compromised or buggy client cannot reach the PTY write path. A `ClientFrame::Scroll` is admitted
in both modes and becomes only PageUp/PageDown keys (`protocol.rs::scroll_input`, :72-75).

A `ClientFrame::Resize` is applied in both modes. The page fits xterm to its host and reports that
size (`use-terminal.ts::fitAndResize`); a view-mode PTY left at the spawn size makes tmux draw for
a screen xterm does not have, and the view corrupts within seconds
(mistakes/web-dashboard-server.md, "Gating View-Mode Resize Corrupted the Viewer"). Gating resize
in view mode requires the page to render at the server's size first.

## Frontend: the `Emulator` interface and the lazy xterm chunk

`web/src/components/terminal/emulator.ts` defines `Emulator` — `open(host)`,
`write(data: Uint8Array)`, `onData(handler): () => void`, `onScroll(handler): () => void`, `fit(): EmulatorSize | null`,
`focus()`, `setReadOnly(readOnly)` ("view = stdin disabled, hollow bar cursor, no blink;
control = block cursor, blink"), `dispose()` — and `EmulatorFactory = () =>
Promise<Emulator>`, so `TerminalView`/`useTerminal` can be tested against a fake factory
without ever importing xterm. `createXtermEmulator` is the real factory, delegating to
`createEmulator`, which
dynamically `import()`s `@xterm/xterm`, `@xterm/addon-fit`, `@xterm/addon-webgl`, and
`@xterm/addon-unicode11` precisely so the main dashboard bundle does not carry
them — they land in their own chunk (`dist/assets/xterm.js`), paid only by a page that
actually opens a terminal. WebGL renders when available; xterm falls back to its DOM renderer
otherwise (`installWebgl`).

## Keystroke wire contract and the Esc rule

`protocol.rs::parse_client_frame`: a **binary** WebSocket frame is raw keystroke
bytes, already xterm-encoded — sent as-is to the PTY in control mode. A **text** frame is JSON,
either `{"scroll":{"pages":N}}` with N non-zero in -5..=5 (`ClientFrame::Scroll`), or
`{"resize":{"cols":N,"rows":N}}` within 1..=500 columns / 1..=200 rows (`protocol.rs::clamp`,
:77-83; a size that clamping would change is dropped, never clamped). Anything else is silently
dropped, not an error.

`TerminalView`'s `onKeyDown` (`web/src/components/terminal/terminal-view.tsx::onKeyDown`) is bound in the **bubble** phase, so
xterm's own listener on its hidden helper textarea has already run and turned the keystroke
into a binary frame before this handler sees it. In `control` mode, if the event originated
inside the terminal host, it calls `stopPropagation()` unconditionally: Escape goes to the live
agent instead of reaching the dialog's `onEscapeKeyDown`, and Tab / Shift+Tab stay out of the
dialog's focus trap. In `view` mode nothing is stopped: Escape reaches `StageModal`'s
`onEscapeKeyDown` (`stage-modal.tsx::guard`), which prevents the dialog from closing and calls
`toDetails`, deleting the `view` search parameter so the dialog shows the stage details again.
`HistoryView` never reports a frame, so `StageModal` keeps `IDLE_FRAME` (mode `view`) and Esc
leaves the history view the same way. Both footers carry the hint `Esc back to details` in the
dialog frame (`Hint` in `terminal-view.tsx`, the footer of `history-view.tsx`).
Both views also put a `BackButton` in the dialog header (`terminal-view.tsx::BackButton`, `aria-label`
"Back to details", its `onBack` is `toDetails`): the way back in control mode, where Esc goes to
the agent, and there the control hint reads "leave with ← Back to details or ✕".

## Viewer wheel sensitivity

View-mode scrolling of the alternate screen goes through one pager (`createViewerPager` in `web/src/components/terminal/viewer-wheel.ts`) and sends `{scroll:{pages}}` requests in pages. Two input classes feed it, told apart by `isSmoothWheel`: a trackpad reports pixel deltas (`DOM_DELTA_PIXEL`) with `wheelDeltaY` within 1 of -3 x `deltaY` and not a multiple of 120. Everything else is a classic wheel, including high-resolution and accelerated mice whose fractional ticks are not multiples of 120 (see mistakes/web-terminal.md, "High-Resolution Mouse Wheels Classified as Trackpads"). Mice that report the -3x ratio exactly cannot be told apart and take the trackpad path.

**Classic wheel (gesture mode).** Movement accumulates in lines and resets on reversal. The first page of a gesture needs a lead of `max(3, ceil(rows / 4))` lines, later pages a full terminal height (`rows`), at most `MAX_PAGES_PER_GESTURE` (3) pages per gesture, and a gap over `GESTURE_GAP_MS` (250 ms, by event `timeStamp`) between events starts a new gesture. Tests pin this path so trackpad changes cannot alter it.

**Trackpad (smooth).** Movement nets across sign flips (momentum tails jitter in sign) and scrolls in proportion: one page per lead distance, up to `MAX_PAGES_PER_FRAME` (5, the bridge limit) pages in one frame, with per-event acceleration (`accelerate`: an event moving n lines counts as n x min(`MAX_ACCEL` 4, 1 + n/`ACCEL_LINES` 4) lines, so a hard flick travels further while slow swipes stay near 1:1), no time budget and no queued remainder beyond one frame. A gesture-gap pause still resets. Momentum events never pause, so any per-gesture page budget would stay spent and later flicks would do nothing.

Touch stays on the non-gesture rule: one page per terminal height, one per event. The wheel feeds the pager (`installViewerWheel`); a one-finger vertical swipe feeds it too (`installViewerTouch` in `viewer-touch.ts`, finger up = newer output, short swipes in one direction accumulate), because xterm's own touch scrolling moves only its scrollback viewport, which is empty while tmux holds the alternate screen. Both prevent default and stop propagation so xterm never synthesizes Up/Down (raw arrows recall prompts). The View-mode host sets `touch-action: pinch-zoom` so the page does not pan under a swipe. Normal-buffer wheel scrolling stays local and line-based; normal-buffer touch and all Control-mode wheel and touch input stay with xterm. A page is whatever the program in tmux does on PageUp; tmux copy-mode cannot scroll an alternate-screen program (its history is empty), so finer steps than one page have no primitive.
