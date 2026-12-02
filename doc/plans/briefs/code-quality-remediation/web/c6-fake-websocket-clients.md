# web / C6: shared WebSocket fake in the api, plan/api, plan/state and terminal tests

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git, no `.loom/`, no `bun run build`, no network. Do not run `oxfmt`; keep lines under 100 characters. The tsconfig sets `erasableSyntaxOnly`: no constructor parameter properties, no enums.

## Goal

Thirteen test files declare their own class standing in for the browser WebSocket under the dashboard, terminal and planning socket clients. Each deletes its class and uses the shared `FakeWebSocket`. Assertions stay.

## Files owned

Edit only these files (class line in brackets):

- `web/src/api/ws.test.ts` [11], `ws.contract.test.ts` [11], `ws-watchdog.test.ts` [11], `ws-bootstrap.test.ts` [8, class `Socket`], `terminal.test.ts` [13], `terminal.contract.test.ts` [6]
- `web/src/plan/api/socket.test.ts` [27], `socket.contract.test.ts` [9], `socket-commands.test.ts` [17], `socket-recovery.test.ts` [10], `socket-background.test.ts` [10]
- `web/src/plan/state/commands-atom.test.ts` [20]
- `web/src/components/terminal/terminal-view-test-helpers.tsx` [17, exported class] and its users `web/src/components/terminal/terminal-view.test.tsx` and `web/src/components/terminal/terminal-back.test.tsx` (it imports the class, no declaration)

Wave 1 (unit C2) added `web/src/api/socket-core.ts` and `socket-core.test.ts`, and changed `ws.ts`, `terminal.ts`, `plan/api/socket.ts` and `plan/state/atoms.ts`. If `socket-core.test.ts` declares or copies a WebSocket class, convert it too (it is in your directory); otherwise leave it alone. Files named `*.contract.test.ts` that predate this plan (`ws.contract.test.ts`, `socket.contract.test.ts`, `terminal.contract.test.ts`) are ordinary tests now: their assertions must not change. `web/src/api/ws-reconnect.contract.test.ts`, `web/src/api/ws-backoff.contract.test.ts` and `web/src/plan/api/connection-phase.contract.test.ts` are frozen; never edit them, and leave any socket class declared inside them as it is.

## Read only

`web/src/test/fake-web-socket.ts`, written in wave 1; read it before the first edit. Class `FakeWebSocket(url)`: `static OPEN`, `static instances`, `static get last` (newest instance), `static reset()` (empties `instances`); fields `url`, `readyState`, `binaryType`, `closed`, `sent` (a plain mutable array of the raw data passed to `send`), `onopen`, `onmessage`, `onclose`, `onerror`; methods `open()` (readyState 1, fires `onopen`), `send(data)`, `sentJson<T = unknown>(): T[]`, `receive(string | ArrayBuffer)` (raw), `receiveJson(frame)` (`JSON.stringify` then `receive`), `close()` (sets `closed`, readyState 3, fires nothing), `closeFromServer(code = 1006, reason = "")` (readyState 3, calls `onclose({ code, reason })`), `fail()` (calls `onerror`). Code receives it as `FakeWebSocket as unknown as typeof WebSocket` (the `WebSocket` dep of `connectStatusSocket` and the terminal client, `WebSocketImpl` of `connectPlanSocket`).

## Steps

Per file: delete the class, import `FakeWebSocket` from `@/test/fake-web-socket`, pass it where the class was passed, and apply this table to every use.

| Old use | New use |
| --- | --- |
| `FakeSocket.instances = []` or `Socket.instances = []` | `FakeWebSocket.reset()` |
| `FakeSocket.instances[n]`, `FakeSocket.last` | the same members of `FakeWebSocket` |
| `socket.receive(object)` where the old class encoded JSON | `socket.receiveJson(object)` |
| `socket.receive(text)` with a string the test built | `socket.receive(text)` |
| `socket.onopen?.()` fired by hand | `socket.open()` |
| `socket.close()` in a test where the old class fired `onclose` | `socket.closeFromServer()` |
| `closeFromServer("reason")` (positional reason, `ws.test.ts`) | `closeFromServer(1006, "reason")` |
| `closeFromServer(code)` on the terminal fakes (default reason `"server reason"`) | `closeFromServer(code, "server reason")` |

Where each file differs:

1. `ws.test.ts`: `closeFromServer("lost connection")` at lines 289, 318, 339, 382, 399, 407, 420 take the table's code argument; `closeFromServer()` calls stay; `fail()` and `closed` stay.
2. `ws.contract.test.ts`, `ws-watchdog.test.ts`: `receive(string)` and `closed` map directly; no `closeFromServer` in these.
3. `ws-bootstrap.test.ts`: the old `close()` fires `onclose({ reason: "closed" })` as a server drop; `socket.close()` at lines 82 and 103 become `socket.closeFromServer(1006, "closed")`; `socket.onopen?.()` (lines 80, 100, 106) become `open()`; `receive(value)` becomes `receiveJson(value)`.
4. `terminal.test.ts`, `terminal.contract.test.ts`: `sent` entries are raw (strings and `Uint8Array`); keep reading `socket.sent`. `closeFromServer(1005, "")` and the other calls with an explicit reason stay; calls with only a code take the table's last row. `terminal.contract.test.ts` always passes both arguments.
5. `plan/api/socket.test.ts`: the old `close()` fires `onclose?.()`; every `close()` a test calls itself is a server close: `closeFromServer()`. `fail()`, `sent` (raw strings) and `latest()` (the newest instance: `FakeWebSocket.last`) stay. `ThrowingSocket` (line 60, a constructor that throws a `SecurityError`) stays hand-rolled: the shared class cannot throw from its constructor. Name it in the report.
6. `socket.contract.test.ts`, `socket-recovery.test.ts`, `socket-background.test.ts`: same `close()` rule. `socket-recovery.test.ts` `receive(data)` accepted a string as is: string call sites use `receive`, object call sites use `receiveJson`.
7. `socket-commands.test.ts`, `plan/state/commands-atom.test.ts`: their `close()` fires nothing; keep every `close()` call unchanged.
8. `terminal-view-test-helpers.tsx`: remove the exported `FakeSocket`; the helper that stubs `WebSocket` (line 72) passes `FakeWebSocket`. The class's `ready()` (line 39, delivers `{"ready":true}`) becomes an exported helper `ready(socket: FakeWebSocket)` in this file calling `socket.receive('{"ready":true}')`; the file's own use at lines 253 and 254 becomes `FakeWebSocket.instances[0].open()` and `ready(FakeWebSocket.instances[0])`. `terminal-back.test.tsx` imports `FakeSocket` (named import from `./terminal-view-test-helpers`) and resets `FakeSocket.instances = []` in its `afterEach`: drop that import name, import `FakeWebSocket` from `@/test/fake-web-socket`, and call `FakeWebSocket.reset()` there. In `terminal-view.test.tsx` `FakeSocket.instances = []` (line 26) becomes `FakeWebSocket.reset()`; the `.ready()` calls (lines 69, 80, 105) become `ready(FakeWebSocket.instances[n])`; the `closeFromServer(code)` calls at lines 141, 337, 375, 383 take `"server reason"` per the table; `socket.sent.length = 0` (line 36) works unchanged.
9. A fake that does something the shared class cannot stays hand-rolled; report it with the reason.

## Traps

- The planning socket's `dispose()` calls `close()` on its socket. The old plan/api classes fired `onclose` from `close()`; the shared class fires nothing. If a test relied on dispose firing `onclose`, it fails after conversion: do not give `close()` an event; report the test.
- `FakeWebSocket.open()` sets `readyState` to 1; the old `ws.test.ts`, `ws.contract.test.ts` and `ws-watchdog.test.ts` classes did not. The dashboard client does not read it, so nothing changes; if a test fails on it, report it.
- `closeFromServer` passes `{ code, reason }`; the old `plan/api` fakes passed nothing to `onclose`. `socket.ts` ignores the event; if it ever reads it, the default code is 1006.
- Keep fake-timer set-up, `fetchMock`, `deps` and every fixture untouched. `deps` objects keep their shape.
- Renaming a fake accessor inside an `expect` (`FakeSocket.instances[0].url` and `expect(FakeSocket.instances).toHaveLength(6)` in `ws.test.ts`, the four `FakeSocket` expectations of `terminal-view.test.tsx`, and the same shape in the other files of your list) is the only assertion edit this unit makes; the main agent accepts that test-integrity event because the assertion text names a replaced fake. Any other changed assertion is a defect: never edit an assertion to make a converted test pass.
- `vi.stubGlobal("WebSocket", vi.fn())` in other tests is a stub, not a fake; those files are not yours.

## Done when

- `rg -n "class (FakeSocket|Socket)\b" src/api src/plan/api src/plan/state src/components/terminal` finds only `ThrowingSocket` (and any site named in the report).
- `rg -n "FakeSocket" src/api src/plan/api src/plan/state src/components/terminal` finds nothing.

## Proof

```bash
node_modules/.bin/vitest run src/api src/plan/api src/plan/state src/components/terminal
node_modules/.bin/oxlint --deny-warnings src/api src/plan/api src/plan/state src/components/terminal
node_modules/.bin/tsc -b --noEmit
```

`tsc -b` also reports errors in files other units are editing; read only the lines that name your files.
