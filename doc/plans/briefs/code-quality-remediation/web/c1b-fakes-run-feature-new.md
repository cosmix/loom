# web / C1b: shared fakes in the run, feature and new tests

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git, no `.loom/`, no `bun run build`, no network. Do not run `oxfmt`; keep lines under 100 characters. The tsconfig sets `erasableSyntaxOnly`: no constructor parameter properties, no enums.

## Goal

The run, feature and new tests stop hand-rolling a planning-socket handle or a WebSocket class and take both from the shared helpers. A test keeps its assertions; only where its socket comes from changes.

## Files owned

Edit only these files (every one is under `web/src/plan/`):

- `run/use-run.test.ts`, `run/use-run-subscription.test.ts`, `run/run-dialog.test.tsx`, `run/handoff-mounts.test.tsx`
- `feature/pages-kit.tsx`, `feature/draft-team-panel-stop.test.tsx`
- `new/kickoff-route-kit.tsx`, `new/kickoff-route.test.tsx`, `new/taking-shape.test.tsx`, `new/draft-view.test.tsx`, `new/kickoff-route-leave.test.tsx`, `new/review-fixes.contracts.test.tsx`, `new/proposal.test.tsx`, `new/kickoff-head-background.test.tsx`

`review-fixes.contracts.test.tsx` is an earlier plan's contract file and an ordinary test now; its assertions must not change.

## Read only

The helpers wave 1 left on disk; read both files before the first edit.

- `web/src/test/fake-plan-socket.ts`: `fakePlanSocket(options?: { sendResult?: boolean | (() => boolean) })` returns `{ socket, send, sent, receive, resync, count, resyncCount }`. `socket` is `ReturnType<typeof connectPlanSocket>` (set it with `store.set(planSocketAtom, fake.socket)`, no cast). `send` is a `vi.fn` and is `socket.send`; it parses its argument with `socketCommandSchema`, throws on a frame the real socket would refuse, otherwise records it in `sent` and returns the `sendResult` (default `true`). `receive(frame: PlanMessage | { type: string })` delivers to the subscribers of `frame.type` inside `act`. `resync()` calls the `onResync` handlers inside `act`. `count(type)` and `resyncCount()` are the numbers of subscribers and resync handlers. `socket.dispose` is a `vi.fn` that clears both.
- `web/src/test/fake-web-socket.ts`: class `FakeWebSocket(url)` with `static OPEN`, `static instances`, `static get last`, `static reset()`; fields `url`, `readyState`, `binaryType`, `closed`, `sent` (raw data), `onopen`, `onmessage`, `onclose`, `onerror`; methods `open()` (readyState 1, fires `onopen`), `send(data)`, `sentJson()`, `receive(string | ArrayBuffer)`, `receiveJson(frame)`, `close()` (sets `closed`, fires nothing), `closeFromServer(code = 1006, reason = "")`, `fail()`. Pass it as `FakeWebSocket as unknown as typeof WebSocket`.

## Steps

1. Run: `use-run.test.ts` (`socketHarness` at line 35) and `use-run-subscription.test.ts` (same shape, its `socketHarness` function) return `{ receive, resync }`; build them on one `fakePlanSocket()` and return `fake.receive` and `fake.resync`. `run-dialog.test.tsx` (inline `socket` at line 337, captures one resync handler): use `fakePlanSocket()` and call `fake.resync()` where the captured `resync()` stood. `handoff-mounts.test.tsx` (`fakeSocket` at line 31, the model for the helper): delete it, use the shared helper, and `count` replaces its own `count`.
2. Feature: `pages-kit.tsx` `stripSocket` (line 115) pushes `{ type: "run_strip", ...strip }`: use `fake.receive` for `push`; `dispose` stays what it is (`installRunSubscription`'s teardown). `draft-team-panel-stop.test.tsx` `installSocket` (line 12): the `send` mock and `reply` read `fake.send.mock.calls` or `fake.sent`; `reply` delivers `{ type: "chat", frame: "result", client_id, ok, error }` through `fake.receive`. It is already type-aware.
3. New, the shared chat socket. In `kickoff-route-kit.tsx` replace the exported class `FakeSocket` (line 77, with `listeners`, `send`, `receive`, `result`) by one exported function `chatSocket()`. It creates `fakePlanSocket()` and returns `{ socket: fake.socket, send: fake.send, receive(frame: object), result(error: string | null = null) }`: `receive` calls `fake.receive({ type: "chat", ...frame })`; `result` reads `fake.sent.at(-1)` for its `client_id` and delivers `{ frame: "result", client_id, ok: error === null, error }`. In the kit's `mount()` (line 117) call `chatSocket()` and `store.set(planSocketAtom, socket.socket)`; the object `mount` returns keeps its `socket` field, so `kickoff-route.test.tsx` call sites (`socket.send`, `socket.receive`, `socket.result`) stay. `taking-shape.test.tsx` (import line 9, use line 210) imports `chatSocket` in place of `FakeSocket`.
4. New, the three local copies: `draft-view.test.tsx` (class at line 42), `kickoff-route-leave.test.tsx` (line 23), `review-fixes.contracts.test.tsx` (line 48) delete their class and import `chatSocket` from `./kickoff-route-kit`. Their `new FakeSocket()` lines (72, 63, 84) become `chatSocket()` and the `store.set(planSocketAtom, ...)` line next to each takes `socket.socket` with the cast removed. If importing the kit changes what a test mounts (a `vi.mock` of `@/plan/chat/panel` still applies, since mocks are per test file), leave that file on its copy and say so in the report.
5. `proposal.test.tsx` (inline `socket` at line 40, `send` mock, `result` helper below it): `fakePlanSocket()`, `result` built on `fake.sent.at(-1)` and `fake.receive({ type: "chat", ... })`.
6. `kickoff-head-background.test.tsx` (`FakeSocket` at line 17, uses `last`, `receive`, `open`): delete the class; pass `WebSocketImpl: FakeWebSocket as unknown as typeof WebSocket`; `FakeSocket.last = undefined` becomes `FakeWebSocket.reset()`; `FakeSocket.last?.receive(frame)` becomes `FakeWebSocket.last?.receiveJson(frame)`; `open()` stays.
7. A schema refusal in `send` means the test sent a frame the real socket refuses: leave that site on its old fake, keep its assertion, and report the site and frame.

## Traps

- Delivery now runs inside `act`, including the hook tests (`use-run*.test.ts`) that delivered outside it. If a test passes only without `act`, stop at that site and report it.
- Several old fakes were type-blind; after conversion a test fails when the code subscribes to a type the test never delivers. Report that as a finding; do not alter the assertion.
- `kickoff-route.test.tsx` reads `socket.send` as a `vi.fn` (`toHaveBeenCalledExactlyOnceWith`); `fake.send` is one, and it also validates the frame, so a sent command that does not match `socketCommandSchema` fails loudly.
- No alias for the old `FakeSocket` export and no `fakeSocket` wrapper may remain in `kickoff-route-kit.tsx`, `pages-kit.tsx` or `handoff-mounts.test.tsx`.
- Renaming a fake accessor inside an `expect` (a handler map or set size to `fake.count(type)` or `fake.resyncCount()`, `FakeSocket.last` to `FakeWebSocket.last`) is the only assertion edit this unit makes; the main agent accepts that test-integrity event because the assertion text names a replaced fake. Any other changed assertion is a defect: never edit an assertion to make a converted test pass.
- Edit no file outside the list above; an edit needed elsewhere goes in the report.

## Done when

- `rg -n "onResync: \(\) =>|onResync = |as unknown as ReturnType<typeof connectPlanSocket>" src/plan/run src/plan/feature src/plan/new` finds no hand-rolled handle (a site left on its old fake for the reason in step 7 or 4 is listed in the report).
- `rg -n "class FakeSocket" src/plan/new src/plan/run src/plan/feature` finds nothing except a site named in the report.

## Proof

```bash
node_modules/.bin/vitest run src/plan/run src/plan/feature src/plan/new
node_modules/.bin/oxlint --deny-warnings src/plan/run src/plan/feature src/plan/new
node_modules/.bin/tsc -b --noEmit
```

`tsc -b` also reports errors in files other units are editing; read only the lines that name your files.
