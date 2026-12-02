# web / C8: shared WebSocket fake in the chat tests

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git, no `.loom/`, no `bun run build`, no network. Do not run `oxfmt`; keep lines under 100 characters. The tsconfig sets `erasableSyntaxOnly`: no constructor parameter properties, no enums.

## Goal

Twelve chat test files declare a `class FakeSocket` that stands in for the browser WebSocket under `connectPlanSocket(store, { WebSocketImpl })`. Each deletes its class and uses the shared `FakeWebSocket`. Assertions stay.

## Files owned

Edit only these files, all under `web/src/plan/chat/` (class line in brackets):

- `replay.test.tsx` [58], `commands.contracts.test.tsx` [26], `viewed-source.test.tsx` [28], `context.contracts.test.tsx` [30]
- `chat.contracts.test.tsx` [37], `new-chat.contracts.test.tsx` [33], `command-menu.test.tsx` [21]
- `background-list.test.tsx` [30], `background-line.test.tsx` [25], `background.contracts.test.tsx` [25]
- `background-feed-kit.ts` [18], `repair-contracts-kit.tsx` [30]

Files named `*.contracts.test.tsx` come from earlier plans and are ordinary tests now; their assertions must not change. Wave 1 (unit C4) changed one import line in `command-menu.test.tsx` (`CommandChip` now comes from `./items`); keep it. The chat production files C4 merged are not in this list.

## Read only

`web/src/test/fake-web-socket.ts`, written in wave 1; read it before the first edit. Class `FakeWebSocket(url)`: `static OPEN`, `static instances`, `static get last` (newest instance), `static reset()` (empties `instances`); fields `url`, `readyState`, `binaryType`, `closed`, `sent` (the raw data passed to `send`, unparsed), `onopen`, `onmessage`, `onclose`, `onerror`; methods `open()` (readyState 1, fires `onopen`), `send(data)`, `sentJson<T = unknown>(): T[]` (every `sent` entry parsed as JSON), `receive(string | ArrayBuffer)` (raw), `receiveJson(frame)` (`JSON.stringify` then `receive`), `close()` (sets `closed` and readyState 3, fires nothing), `closeFromServer(code = 1006, reason = "")`, `fail()`. Code receives it as `FakeWebSocket as unknown as typeof WebSocket`.

## Steps

All twelve classes have one shape: `static last`, an unnamed constructor, `send` (parsed JSON pushed onto `sent: Obj[]` in `viewed-source`, `chat.contracts`, `context.contracts`, `commands.contracts`, `new-chat.contracts`, `command-menu`, `replay`; a no-op in the rest), `close` (readyState 3, no event), `open`, `receive(frame)` encoding JSON. Per file:

1. Delete the class. Pass `WebSocketImpl: FakeWebSocket as unknown as typeof WebSocket` where `FakeSocket as unknown as typeof WebSocket` stood.
2. `FakeSocket.last = undefined` becomes `FakeWebSocket.reset()`; `FakeSocket.last` becomes `FakeWebSocket.last`; `.receive(frame)` with an object becomes `.receiveJson(frame)`.
3. A test that read `FakeSocket.last?.sent` as parsed objects reads `FakeWebSocket.last?.sentJson<Obj>()` instead, keeping its filter and its `Obj` alias (`type Obj = Record<string, unknown>`). The reads: `new-chat.contracts.test.tsx` line 183, `chat.contracts.test.tsx` line 151, `command-menu.test.tsx` line 70, `commands.contracts.test.tsx` line 84, `context.contracts.test.tsx` lines 166 and 273, `viewed-source.test.tsx` line 126, `replay.test.tsx` line 158.
4. `background-feed-kit.ts` sets `socket.readyState = 1` and calls `socket.onopen` by hand, then `socket.onmessage` with an encoded frame: replace with `socket.open()` inside `act` and `socket.receiveJson(frame)` inside `act`. `viewed-source.test.tsx` line 115 sets `FakeSocket.last!.readyState = 1` and calls `onopen` itself: use `FakeWebSocket.last!.open()` there.
5. Where the old `FakeSocket` had no `open()` and a test fired `onopen` by hand, call `open()` (it sets readyState 1 first, as the hand-written code did).
6. If a test needs a `close` that fires `onclose` (none of the twelve classes did), use `closeFromServer()`. Do not give `close()` an event.
7. A fake that does something the shared class cannot stays hand-rolled; report it with the reason. None is expected here.

## Traps

- The old constructors took no argument; `FakeWebSocket` takes `url`. `connectPlanSocket` passes it, so no call site changes.
- `receive` on the shared class takes a string. A call that passes an object must use `receiveJson`; `receive(object)` compiles to nothing useful and the test hangs on a missing frame.
- `FakeWebSocket.reset()` empties `instances` and `last`; call it where the file reset `FakeSocket.last` (the per-test mount helper), not at module scope.
- `act` wraps delivery in the tests as today; the shared class does not add `act`, so keep every existing `act(() => ...)`.
- Keep `disposers`, `hello()` and every fixture helper untouched.
- Renaming a fake accessor inside an `expect` (`FakeSocket.last` or `FakeSocket.instances` to the `FakeWebSocket` member, a `sent` read to `sentJson<Obj>()`) is the only assertion edit this unit makes; the main agent accepts that test-integrity event because the assertion text names a replaced fake. Any other changed assertion is a defect: never edit an assertion to make a converted test pass.

## Done when

- `rg -n "class FakeSocket" src/plan/chat` finds nothing, and `rg -n "FakeSocket" src/plan/chat` finds no reference.
- `rg -c "FakeWebSocket" src/plan/chat` lists all twelve files.

## Proof

```bash
node_modules/.bin/vitest run src/plan/chat/replay src/plan/chat/commands.contracts src/plan/chat/viewed-source src/plan/chat/context.contracts src/plan/chat/chat.contracts src/plan/chat/new-chat src/plan/chat/command-menu src/plan/chat/background src/plan/chat/repair
node_modules/.bin/oxlint --deny-warnings src/plan/chat
node_modules/.bin/tsc -b --noEmit
```

`rg -l "repair-contracts-kit|background-feed-kit" src/plan/chat` lists the files that import the two kits; run any the filter missed. `tsc -b` also reports errors in files other units are editing; read only the lines that name your files.
