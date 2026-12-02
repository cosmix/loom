# web / C1a: the two shared socket fakes, and the call sites in concept and trace

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git, no `.loom/`, no `bun run build`, no network. Do not run `oxfmt`; keep lines under 100 characters and match the surrounding style by hand. The tsconfig sets `erasableSyntaxOnly`: no constructor parameter properties, no enums.

## Goal

Test files hand-roll the same planning-socket handle (`subscribe`, `onResync`, `send`, `dispose`), several of them type-blind (every frame reaches every handler), and more than thirty classes stand in for the browser WebSocket. This unit writes the two shared helpers that replace them and converts the call sites in `plan/concept` and `plan/trace`. Four wave-2 units convert the other directories against the helpers you leave on disk, so the surfaces below are exact.

## Files owned

Create `web/src/test/fake-plan-socket.ts`, `web/src/test/fake-web-socket.ts`, `web/src/test/fake-web-socket.test.ts`, `web/src/test/fake-plan-socket.test.ts`. Edit only these call sites:

- `web/src/plan/trace/components-kit.tsx`, `web/src/plan/trace/settle-flow-kit.tsx`, `web/src/plan/trace/settle-commit.test.tsx`, `web/src/plan/trace/state.test.ts`
- `web/src/plan/concept/page-state.test.ts`

`web/src/plan/trace/components.test.tsx` imports `deliver` from the kit and needs no edit. Never create `web/src/test/fake-plan-socket.contract.test.ts`: a later session writes it.

## Read only

- `web/src/plan/api/socket.ts`: `connectPlanSocket` returns `{ send(message: ClientMessage): boolean, subscribe<K extends PlanMessageType>(type, handler): () => void, onResync(handler): () => void, dispose() }`. No `PlanSocket` type is exported; the type everywhere is `ReturnType<typeof connectPlanSocket>`, held by `planSocketAtom` in `web/src/plan/state/atoms.ts`.
- `web/src/plan/api/schema.ts`: `socketCommandSchema` (the union that types `send`'s argument; `clientMessageSchema` alone covers only `set_name` and `reading`), `type PlanMessage`, `type ClientMessage`.
- Best existing model: `web/src/plan/run/handoff-mounts.test.tsx` `fakeSocket` (line 31). Another unit converts that file after you; do not edit it.
- Helpers import through the `@/` alias (`@/test/settings-kit` shows the style); `web/src/test/setup.ts` is the vitest setup file.

## Steps

1. Create `fake-plan-socket.ts` exporting `fakePlanSocket(options?: { sendResult?: boolean | (() => boolean) })` and returning `{ socket, send, sent, receive, resync, count, resyncCount }`:
   - `socket` is typed `ReturnType<typeof connectPlanSocket>` (import the function as a type), built without casts except one inside `subscribe`.
   - `send` is a `vi.fn` and is also `socket.send`. It parses its argument with `socketCommandSchema.parse` (throws on an unknown `type` or an extra field), pushes the parsed-OK frame onto `sent: ClientMessage[]`, and returns `sendResult` (a boolean, or the result of calling the function; default `true`). A rejected frame is not recorded.
   - `socket.subscribe(type, handler)` keeps one `Set` of handlers per type and returns an unsubscribe. `count(type)` is the number of handlers currently subscribed to `type`.
   - `receive(frame: PlanMessage | { type: string })` copies the handlers of `frame.type`, then calls each with the frame inside `act` from `@testing-library/react`.
   - `socket.onResync(handler)` keeps a set and returns an unsubscribe; `resync()` copies the set and calls each handler inside `act`; `resyncCount()` is the size of the set.
   - `socket.dispose` is a `vi.fn` that clears both sets.
   The function form of `sendResult` exists because two chat tests answer `send` from the live connection phase; `resyncCount` exists because tests assert that an unmounted hook left no resync handler behind.
2. Create `fake-web-socket.ts`: `export class FakeWebSocket` with `static readonly OPEN = 1`, `static instances: FakeWebSocket[] = []`, `static get last(): FakeWebSocket | undefined` (the newest instance), `static reset()` (assigns a fresh empty `instances`). The constructor takes `url: string`, stores it in `readonly url`, and pushes `this` onto `instances`. Fields: `readyState = 0`, `binaryType: BinaryType = "blob"`, `closed = false`, `sent: unknown[] = []`, and `onopen`, `onmessage`, `onclose`, `onerror` typed `((event: ...) => void) | null` (Event, MessageEvent, CloseEvent, Event). Methods:
   - `open()` sets `readyState` to 1 and calls `onopen(new Event("open"))`.
   - `send(data)` pushes `data` unchanged onto `sent`. `sentJson<T = unknown>(): T[]` returns `sent.map((entry) => JSON.parse(String(entry)) as T)`.
   - `receive(data: string | ArrayBuffer)` calls `onmessage({ data })`. `receiveJson(frame: unknown)` calls `receive(JSON.stringify(frame))`.
   - `close()` sets `closed = true` and `readyState = 3` and fires no event (the browser fires `close` later; tests choose when).
   - `closeFromServer(code = 1006, reason = "")` sets `readyState = 3` and calls `onclose({ code, reason })`.
   - `fail()` calls `onerror(new Event("error"))`.
   Code under test receives it as `FakeWebSocket as unknown as typeof WebSocket`.
3. Create `fake-web-socket.test.ts` with one test per behaviour above: `instances` and `last` track construction, `reset` empties both, `sentJson` decodes, `receiveJson` delivers encoded text, `close` fires nothing and sets `closed`, `closeFromServer` fires `onclose` with the code and reason and its defaults, `open` sets `readyState` and fires `onopen`, `fail` fires `onerror`. Add `fake-plan-socket.test.ts` beside it for `receive` reaching only the subscribers of its type, `resync`, `resyncCount`, the function form of `sendResult`, and `dispose` (create this file too; `fake-plan-socket.contract.test.ts` is written later and covers `send` refusal and `count`).
4. Convert the call sites, one at a time; run its test file before the next. Keep every `it` name, every `expect` and every fixture; only the socket set-up and the delivery calls change. An `expect` that names a replaced fake member (`resyncHandlers.size`, a handler map) changes only that accessor, as the list below says; the asserted value stays.
   - `trace/components-kit.tsx`: add `fake: fakePlanSocket({ sendResult: false })` to the `kit` object (today's `fakeSocket()` returns `send: () => false`), remove `kit.handlers` and the exported `fakeSocket()`, make `deliver(frame)` call `kit.fake.receive(frame)`, assign a fresh `kit.fake` in `resetKit()` where `kit.handlers = new Map()` stands, and make `mount()` set `kit.fake.socket` (no `as never`).
   - `trace/settle-flow-kit.tsx` (imports at line 18, reset at line 83, `store.set` at line 118): drop the `fakeSocket` import, set `kit.fake = fakePlanSocket({ sendResult: false })` where `kit.handlers = new Map()` stands, and `store.set(planSocketAtom, kit.fake.socket)`.
   - `trace/settle-commit.test.tsx` (import at line 15, use at line 221): `kit.fake.socket`.
   - `trace/state.test.ts` (`fakeSocket` at line 44, type-blind, delivers `{ type: "trace_changed", feature }`, asserts `resyncHandlers.size` at line 177): use one `fakePlanSocket()` created in `beforeEach` where `resyncHandlers.clear()` stands (line 83); `deliver` becomes `fake.receive({ type: "trace_changed", feature })`; the resync call at line 168 becomes `fake.resync()`; the line 177 assertion keeps its value 0 through `fake.resyncCount()`.
   - `concept/page-state.test.ts` (`fakeSocket` at line 72, two `as never` casts at lines 99 and 206, `resyncHandlers` at lines 43, 115, 210, 239): same conversion with `concept_changed`; `resyncHandlers.size` becomes `fake.resyncCount()`; line 239 becomes `fake.resync()`.
5. If a converted test throws from the schema check in `send`, it sent a frame the real socket refuses. Do not weaken the helper and do not change the assertion: leave that site on its old fake and name the site and the frame in the report.

## Traps

- Delivery runs inside `act` at every site, including hook tests that call `receive` outside React today. If a test passes only without `act`, stop at that site and report it.
- Type-blind fakes today let a component subscribe to the wrong frame type and still pass. After conversion a test fails when the component subscribes to a type the test never delivers: that is a finding; report it, do not patch the test around it.
- `send` returning `false` is real behaviour of `components-kit`; use `sendResult: false` there and the default elsewhere.
- Renaming an accessor inside an `expect` (`resyncHandlers.size` to `fake.resyncCount()`) is the only assertion edit this unit makes; the main agent accepts that test-integrity event because the assertion text names a replaced fake. Any other changed assertion is a defect: never edit an assertion to make a converted test pass.
- `fakePlanSocket` and `FakeWebSocket` are final surfaces: four other units import them in the next wave, so no extra export, no renamed member.

## Done when

- `fakePlanSocket` has the surface above, so a test can `send` a valid `set_name` frame (recorded, `sent` has one entry), `send` an object whose `type` no client frame has (throws, `sent` still one entry), and read `count("presence")` as 0, then 1 after `socket.subscribe("presence", handler)` (contract `fake-plan-socket-refuses-an-invalid-frame`).
- No converted site keeps a `subscribe`/`onResync` object literal or an `as never` socket cast.
- `rg -n "handlers|fakeSocket" src/plan/trace/components-kit.tsx` finds neither the old map nor the old function.

## Proof

```bash
node_modules/.bin/vitest run src/test src/plan/concept src/plan/trace
node_modules/.bin/oxlint --deny-warnings src/test src/plan/concept src/plan/trace
node_modules/.bin/tsc -b --noEmit
```

`tsc -b` also reports errors in files other units are editing; read only the lines that name your files.
