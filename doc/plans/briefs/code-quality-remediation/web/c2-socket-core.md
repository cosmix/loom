# web / C2: socket-core, the three clients, the reconnect defects, connectionPhaseAtom

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git, no `.loom/`, no `bun run build`, no network. Do not run `oxfmt`; keep lines under 100 characters. The tsconfig sets `erasableSyntaxOnly`: no constructor parameter properties, no enums.

## Goal

The dashboard socket (`web/src/api/ws.ts`), the terminal socket (`web/src/api/terminal.ts`) and the planning socket (`web/src/plan/api/socket.ts`) each re-implement timer binding, URL building, the backoff index and guarded JSON parsing. One module holds them. Two reconnect defects in `ws.ts` are fixed. The planning socket stops waking every phase reader on each frame, by adding a derived `connectionPhaseAtom`.

## Files owned

Create `web/src/api/socket-core.ts` and `web/src/api/socket-core.test.ts`. Edit `web/src/api/ws.ts`, `web/src/api/terminal.ts`, `web/src/plan/api/socket.ts`, `web/src/plan/state/atoms.ts`, `web/src/plan/connection-dialog.tsx`. Existing tests under `web/src/api/`, `web/src/plan/api/`, `web/src/plan/state/` are yours to fix only for set-up. Never create or edit the three frozen contract files `web/src/api/ws-reconnect.contract.test.ts`, `web/src/api/ws-backoff.contract.test.ts` and `web/src/plan/api/connection-phase.contract.test.ts`: the contract session wrote them before you started, and they stay red until your code satisfies them.

## Read only

- `web/src/plan/chat/composer.tsx` (lines 74 and 283), `web/src/plan/chat/resend-control.tsx` (line 140), `web/src/plan/chat/connection-banner.tsx`: another unit changes them to import `connectionPhaseAtom` from `@/plan/state/atoms`. Do not edit anything under `web/src/plan/chat/`.
- `web/src/plan/unauthorized.tsx` reads `everOpen`, not the phase: leave it unchanged. Its socket is stopped when it renders, so no frames reach it.

## Steps

1. Create `socket-core.ts` with exactly these exports:
   - `interface TransportDeps { WebSocket?; location?: { protocol: string; host: string }; setTimeout?; clearTimeout?; setInterval?; clearInterval?; now?: () => number }` with the field types `ws.ts` declares today.
   - `interface Transport { Socket: typeof WebSocket; schedule: typeof setTimeout; cancel: typeof clearTimeout; every: typeof setInterval; stopEvery: typeof clearInterval; now: () => number; url(path: string): string }`.
   - `resolveTransport(deps: TransportDeps): Transport`. Defaults: `globalThis.WebSocket`, `globalThis.setTimeout.bind(globalThis)` and the other three timers bound the same way, `Date.now`, `globalThis.location`. Keep one copy of the "Illegal invocation" comment (native timers called as methods run with the wrong `this`). `url(path)` is `wss` when the protocol is `https:`, else `ws`, then `://` + host + path.
   - `backoffDelay(table: readonly number[], attempts: number): number`, which is `table[Math.min(attempts, table.length - 1)]`.
   - `parseJson(data: unknown): { ok: true; value: unknown } | { ok: false; error: unknown }`, a `JSON.parse(String(data))` that never throws.
2. `ws.ts`: `export type SocketDeps = TransportDeps`; build the constructor fields from `resolveTransport(deps)` and `transport.url("/ws")`; use `backoffDelay(BACKOFF_MS, this.attempts)` in `reconnect`; use `parseJson` in `receiveMessage` (the error branch keeps its message `invalid JSON frame` and its `console.error("dashboard: bad frame", error)`). The import path is `@/api/socket-core`; the stage's wiring check searches `ws.ts` for the literal `socket-core`.
3. `ws.ts` defect 1: in `openSocket`, `new this.Socket(this.url)` is outside any `try`. When it throws inside the reconnect timer (the callback `reconnect` schedules, which calls `openSocket`) the timer is already cleared and nothing reschedules, so the loop ends; when it throws inside `start()` it escapes `connectStatusSocket`. Wrap the construction in `openSocket` in `try`/`catch` and call `this.reconnect("socket unavailable")` from the `catch`, then return. `reconnect` already clears `this.socket`, picks the backoff delay and schedules `openSocket` again.
4. `ws.ts` defect 2: `this.attempts = 0` runs in the `onopen` handler of `openSocket`, so a server that accepts and then closes retries at one second forever and never reaches the `offline` phase. Delete it from `onopen` and set `this.attempts = 0` in `receiveMessage` right after `applyFrame(this.store, frame)`: a frame that parsed and was applied is the first proof of a working connection. A bad frame, a dropped pre-`full` delta and a bare open do not reset it.
5. `terminal.ts`: build from `resolveTransport` (`export type TerminalDeps = Pick<TransportDeps, "WebSocket" | "location" | "setTimeout" | "clearTimeout" | "now">`; url `transport.url(`/ws/terminal/${encodeURIComponent(stageId)}/${mode}`)`); `isReadyFrame` uses `parseJson`. Delete the `socket.onerror = ...` assignment at lines 126-128: its body only returns, and every error is followed by a close that `handleClose` handles. `terminal.ts` has no backoff table; leave its retry constants alone. Do not wrap its constructor call: that change is not in scope.
6. `plan/api/socket.ts`: keep `SocketDeps` and its `WebSocketImpl` name (about 27 tests and kits pass it; renaming is out of scope). Build from `resolveTransport({ WebSocket: deps.WebSocketImpl, setTimeout: deps.setTimeout, clearTimeout: deps.clearTimeout })`, `transport.url("/ws")`, `backoffDelay(DELAYS, this.attempts)` in `retry`, `parseJson` in `receive` (both failure branches keep `console.warn("plan socket: invalid frame", ...)` and `this.resync()`). Keep the existing `try`/`catch` around `new this.Socket`. Keep line 241 (`lastMessageAt` written on each valid frame) exactly as it is: the banner reads it. The planning server sends a protocol ping after 10 seconds of outbound silence and no application frame, and a browser cannot observe a protocol ping, so add no staleness watchdog.
7. `plan/state/atoms.ts`: directly after the whole `connectionAtom` declaration (a multi-line `atom<ConnectionState>({ ... })`) add `export const connectionPhaseAtom = atom((get) => get(connectionAtom).phase);`. Jotai notifies a subscriber of a derived atom only when its value changes, so frames that change only `lastMessageAt` no longer wake phase readers.
8. `connection-dialog.tsx` line 9 reads only `connection.phase`: replace `connectionAtom` with `connectionPhaseAtom` and compare the phase directly.
9. Tests you add: `socket-core.test.ts` (https gives `wss`, http gives `ws`; defaults bind timers; injected deps win; `backoffDelay` clamps at the last entry; `parseJson` on valid and invalid text). `atoms.test.ts` in `web/src/plan/state/`: add one test that `connectionPhaseAtom` follows `connectionAtom.phase`. The reset-on-first-frame behaviour is covered by the frozen contract `ws-backoff.contract.test.ts`; write no test file for it.

## Traps

- `web/src/state/atoms.ts` has a second `connectionAtom` (dashboard, phases `live`/`offline`/...). `ws.ts` uses that one; do not touch it. Only `web/src/plan/state/atoms.ts` gets the phase atom.
- `ws.ts` reads `deps.setInterval`/`clearInterval`; the watchdog tests inject them. `resolveTransport` must honour all four timers.
- Existing assertions stay as they are. If `ws.test.ts`, `ws-watchdog.test.ts` or `ws-bootstrap.test.ts` now fails because of the moved reset, report the test and the line; do not edit the assertion. Any changed assertion is a test-integrity defect: this unit changes none.
- Frames the dashboard drops before its first `full` do not reset `attempts` (the reset is after `applyFrame`, which they never reach).

## Done when

- `ws.ts` reschedules after a throwing constructor with the 1000 ms first delay (contract `throwing-socket-constructor-is-retried`, red today because the throw escapes `connectStatusSocket`).
- The retry delay is 1000 ms again after one applied frame and doubles across connections that open and close with no frame (contract `retry-delay-resets-on-first-applied-frame`, red today because `onopen` resets the counter).
- A subscriber on `connectionPhaseAtom` is not notified by valid frames while `connectionAtom` subscribers are (contract `frames-do-not-notify-phase-subscribers`, red today because the atom does not exist).
- `rg -n "socket-core" src/api/ws.ts` finds the import; no file under `src/api` or `src/plan/api` repeats `.bind(globalThis)`.

## Proof

```bash
node_modules/.bin/vitest run src/api src/plan/api src/plan/state src/plan/connection-dialog.test.tsx
node_modules/.bin/oxlint --deny-warnings src/api src/plan/api src/plan/state src/plan/connection-dialog.tsx
node_modules/.bin/tsc -b --noEmit
```

`tsc -b` also reports errors in files other units are editing; read only the lines that name your files.
