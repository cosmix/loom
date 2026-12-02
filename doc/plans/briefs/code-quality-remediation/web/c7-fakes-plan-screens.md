# web / C7: shared fakes in the summaries, review, files, home, header and plan-root tests

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git, no `.loom/`, no `bun run build`, no network. Do not run `oxfmt`; keep lines under 100 characters. The tsconfig sets `erasableSyntaxOnly`: no constructor parameter properties, no enums.

## Goal

Fifteen test files in the plan screens build a planning-socket handle by hand (casts to `never` or `unknown`, no frame validation), and three stand in for the browser WebSocket with their own class. Each takes its socket from the shared `fakePlanSocket` or `FakeWebSocket`. Assertions stay; where a test read the fake's internals (a handler set, a map), it reads the helper's accessor for the same property.

## Files owned

Edit only these files, all under `web/src/plan/` (fake line in brackets):

- summaries: `summaries/state.test.tsx` [40], `summaries/summary-status-kit.tsx` [36], `summaries/contracts.test.tsx` [65], and the two tests that read the kit's handler sets, `summaries/summary-status.test.tsx` and `summaries/summary-status-focus.test.tsx`
- review: `review/review.test.tsx` [123], `review/changed-since-test-kit.tsx` [103], `review/send-to-author.test.tsx` [42], `review/changes-page.contracts.test.tsx` [41], `review/live.test.ts` [WebSocket class at 11], and `review/changed-since.test.tsx` (reads the kit's `listeners`, lines 135 to 149)
- files: `files/api.test.ts` [fake at 139; the inline socket at 88 stays, see step 5]
- home: `home/home.test.tsx` [163], `home/drafts-shelf.test.tsx` [WebSocket class at 87]
- header: `header/name-prompt.test.tsx` [11]
- root: `connection-dialog.test.tsx` [WebSocket class at 10], `plan-shell.contracts.test.tsx` [WebSocket class at 32]

Wave 1 (unit C2) changed `connection-dialog.tsx` to read `connectionPhaseAtom`; the dialog test still drives the phase through `store.set(connectionAtom, ...)`, which the derived atom follows. `plan-shell.contracts.test.tsx`, `summaries/contracts.test.tsx` and `review/changes-page.contracts.test.tsx` come from earlier plans and are ordinary tests now; their assertions must not change.

## Read only

Both helpers wave 1 wrote; read `web/src/test/fake-plan-socket.ts` and `web/src/test/fake-web-socket.ts` before the first edit.

- `fakePlanSocket(options?: { sendResult?: boolean | (() => boolean) })` returns `{ socket, send, sent, receive, resync, count, resyncCount }`. `socket` is `ReturnType<typeof connectPlanSocket>` (`store.set(planSocketAtom, fake.socket)`, no cast). `send` is a `vi.fn` and is `socket.send`; it parses with `socketCommandSchema`, throws on a frame the real socket refuses, else appends to `sent` and returns `true`. `receive(frame: PlanMessage | { type: string })` reaches the subscribers of `frame.type` inside `act`. `resync()` calls the `onResync` handlers inside `act`. `count(type)` is the number of subscribers of a type, `resyncCount()` of resync handlers. `socket.subscribe` is an ordinary function: spy with `vi.spyOn(fake.socket, "subscribe")` where a test asserts on calls.
- `FakeWebSocket(url)`: `static instances`, `static get last`, `static reset()`; `open()`, `receive(string)`, `receiveJson(frame)`, `close()` (fires nothing), `closeFromServer(code = 1006, reason = "")`, `fail()`, `sent`, `sentJson<T>()`. Code receives it as `FakeWebSocket as unknown as typeof WebSocket`.

## Steps

1. Summaries. In `summary-status-kit.tsx` replace the exported `handlers` and `resyncs` and the local `fakeSocket()` by an exported `let fake: ReturnType<typeof fakePlanSocket>`, assigned in the `beforeEach` where `handlers = new Map()` and `resyncs = new Set()` are reset (lines 119 and 120); `seededStore` sets `fake.socket`; the kit's `deliver` (line 99) calls `fake.receive({ type, ...body })`. `summary-status.test.tsx`: `handlers.get("summary_question")?.size` (line 31) becomes `fake.count("summary_question")`, `resyncs.size` (line 32) becomes `fake.resyncCount()`, and `resyncs.forEach((handler) => handler())` (line 173) becomes `fake.resync()`. `summary-status-focus.test.tsx` line 103 asserts that the row variant subscribes to nothing: install `const subscribe = vi.spyOn(fake.socket, "subscribe")` before the test's first render and assert `expect(subscribe).not.toHaveBeenCalled()`. `state.test.tsx` and `contracts.test.tsx` keep a module-level `fake` created in their existing reset blocks (lines 124 and 165); `deliver(type, body)` calls `fake.receive({ type, ...body })`; `reconnect()` in `contracts.test.tsx` (line 83) calls `fake.resync()` in place of `resyncs.forEach(...)` inside its `act`.
2. Review. `review.test.tsx` and `changed-since-test-kit.tsx` return `listeners` (the resync handler set) from their mount helper; return `fake` instead and update the readers: `listeners.forEach((handler) => handler())` becomes `fake.resync()` and `listeners.size` becomes `fake.resyncCount()` (`review.test.tsx` lines 353 and 361, `changed-since.test.tsx` lines 144 and 149). In the kit, `emit(message)` becomes `fake.receive(message)` (callers in `changed-since-mark-all.test.tsx` and `changed-since-fixes.contracts.test.tsx` keep calling `emit`; do not edit them). `send-to-author.test.tsx`: `receive` delivers `{ type: "review", ...message }` through `fake.receive`; `send` is `fake.send`. `changes-page.contracts.test.tsx`: the inline handle becomes `fakePlanSocket().socket`.
3. `review/live.test.ts`: delete the class; `FakeSocket.last = undefined as unknown as FakeSocket` becomes `FakeWebSocket.reset()`; `FakeSocket.last.receive(object)` becomes `FakeWebSocket.last!.receiveJson(object)`; `open()` stays.
4. `home/home.test.tsx` (line 163): `fakePlanSocket().socket`. `home/drafts-shelf.test.tsx` (class inside the test at line 87): delete it; call `FakeWebSocket.reset()` first; its `receive` helper becomes `FakeWebSocket.last?.receiveJson(frame)`; it never opened the socket, so keep it that way.
5. `files/api.test.ts`: the `fakeSocket()` at line 139 (`emit(type, message)`, `resync()`) becomes `fakePlanSocket()`; `emit` calls `fake.receive({ type, ...message })`, `resync` calls `fake.resync()`. The first test (inline socket at line 88) ends with `expect(unsubscribe).toHaveBeenCalledTimes(4)`: the shared fake has no counter of unsubscribe calls, so that socket stays hand-rolled; report it.
6. `header/name-prompt.test.tsx`: `fakeSocket()` creates `fakePlanSocket()`, sets `fake.socket`, and returns `{ store, send: fake.send, subscribe, receive }` where `subscribe = vi.spyOn(fake.socket, "subscribe")` is made before the store is returned. `handlers.get("hello")?.()` becomes `fake.receive({ type: "hello" })`. If the code under test reads fields of the `hello` frame and throws on the bare frame, report it; do not edit assertions.
7. Root. `connection-dialog.test.tsx`: delete the class; `FakeSocket.instances = []` becomes `FakeWebSocket.reset()`; `instances[0]!.onopen?.()` (line 75) becomes `FakeWebSocket.instances[0]!.open()`; `instances[0]!.close()` (line 79) stood for a server close and becomes `closeFromServer()`. `plan-shell.contracts.test.tsx`: delete the class; `FakeSocket.instances = []` (line 130) becomes `FakeWebSocket.reset()`; `receive(frame)` with an object becomes `receiveJson(frame)`; `closeFromServer()` stays; `instances` and `open()` stay.
8. A schema refusal from `send` means the test sends a frame the real socket refuses. Leave that site on its old fake, keep its assertion, report the site and the frame. A fake that does something the shared helper cannot stays hand-rolled; report it with the reason.

## Traps

- `summary-status-kit.tsx` and the review kit are imported by many tests; keep every exported name except the ones step 1 and 2 replace, and change those readers in the same edit.
- Renaming a fake accessor inside an `expect` (`handlers.get("summary_question")?.size` to `fake.count("summary_question")`, `resyncs.size` and `listeners.size` to `fake.resyncCount()`) is the only assertion edit this unit makes; the main agent accepts that test-integrity event because the assertion text names a replaced fake. Any other changed assertion is a defect: never edit an assertion to make a converted test pass.
- Old fakes ignored types or kept only the last handler (`files/api.test.ts`). Shared delivery is by type and to every subscriber; a failure from that is a finding to report, not a reason to edit an assertion.
- Sites that did not open the socket (`drafts-shelf.test.tsx`) must stay unopened.
- `close()` on `FakeWebSocket` fires nothing. `review/live.test.ts` calls `socket.dispose()`, which closes the socket; if the old class's `onclose` mattered to a test, it fails: report it.
- `act` is inside `fake.receive`; leave any outer `act` a test already has.

## Done when

- `rg -n "as never|as unknown as ReturnType<typeof connectPlanSocket>|onResync: \(\) =>" src/plan/summaries src/plan/review src/plan/files src/plan/home src/plan/header` finds only the socket named in step 5.
- `rg -n "class FakeSocket" src/plan` finds nothing outside `src/plan/api`, `src/plan/state`, `src/plan/chat` and `src/plan/new`.

## Proof

```bash
node_modules/.bin/vitest run src/plan/summaries src/plan/review src/plan/files src/plan/home src/plan/header src/plan/connection-dialog.test.tsx src/plan/plan-shell.contracts.test.tsx
node_modules/.bin/oxlint --deny-warnings src/plan/summaries src/plan/review src/plan/files src/plan/home src/plan/header src/plan/connection-dialog.test.tsx src/plan/plan-shell.contracts.test.tsx
node_modules/.bin/tsc -b --noEmit
```

`tsc -b` also reports errors in files other units are editing; read only the lines that name your files.
