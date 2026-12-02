# web / C5: shared planning-socket fake in the chat tests, kits and harnesses

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git, no `.loom/`, no `bun run build`, no network. Do not run `oxfmt`; keep lines under 100 characters. The tsconfig sets `erasableSyntaxOnly`: no constructor parameter properties, no enums.

## Goal

Nine chat test files build a planning-socket handle (`send`, `subscribe`, `onResync`, `dispose`) by hand and cast it to `ReturnType<typeof connectPlanSocket>`. Each takes its handle from the shared `fakePlanSocket` instead, so the cast goes and a frame the real socket would refuse fails the test. Assertions stay.

## Files owned

Edit only these files, all under `web/src/plan/chat/` (the plan's row also lists the chat WebSocket classes; unit C8 owns those, so do not touch a `class FakeSocket` here):

- `composer-harness.tsx` (fake at line 53)
- `start-chat-test-kit.tsx` (inline `socket` at line 73)
- `permission-card-test-kit.tsx` (inline `socket` at line 43)
- `suggestion-cards-test-kit.tsx` (`socketFor` at line 37, `socket` at line 59) and its reader `suggestion-cards.test.tsx` (lines 237 to 251 only)
- `model.test.ts` (`socketHarness` at line 48)
- `commands.test.ts` (`harness` at line 53)
- `commands-set-aside.test.ts` (`harness` at line 9)
- `transcript-delivery.test.tsx` (inline `socket` at line 57)
- `pressure/pressure-test-harness.ts` (`socketHarness` at line 6)

Wave 1 (unit C4) edited production files in this directory (`composer.tsx`, `resend-control.tsx`, `model.ts`, `commands.ts`, `offer-flow.ts` now read the phase from `connectionPhaseAtom`; five merges and one deletion changed `panel.tsx`, `items.tsx`, `tool-row.tsx`, `turn-footer.tsx`, `transcript.tsx`, `permission-card.tsx`) and the import lines of seven tests. None of the files above is among them; `store.set(connectionAtom, ...)` in these tests still drives the phase because the phase atom derives from it.

## Read only

Both helpers wave 1 wrote; read `web/src/test/fake-plan-socket.ts` before the first edit.

`fakePlanSocket(options?: { sendResult?: boolean | (() => boolean) })` returns `{ socket, send, sent, receive, resync, count, resyncCount }`. `socket` is `ReturnType<typeof connectPlanSocket>`: pass it to `store.set(planSocketAtom, fake.socket)` with no cast. `send` is a `vi.fn` and is `socket.send`: it parses with `socketCommandSchema`, throws on a frame the real socket refuses, else appends to `sent: ClientMessage[]` and returns the `sendResult` (default `true`; a function is called on each send). `receive(frame: PlanMessage | { type: string })` delivers to subscribers of `frame.type` inside `act`. `resync()` calls the `onResync` handlers inside `act`. `count(type)` and `resyncCount()` count subscribers and resync handlers. `socket.dispose` is a `vi.fn`.

## Steps

1. `composer-harness.tsx`: `fakeSocket()` becomes `fakePlanSocket()`. Its local `receive(type, frame)` stays as a one-line wrapper over `fake.receive({ type, ...frame })` (the harness's callers use that signature; its `act` now lives in the helper). `sent` keeps the type its consumers expect: declare `const sent: Record<string, unknown>[] = fake.sent` (a `ClientMessage[]` assigns to it without a cast); if `tsc` still rejects a consumer, widen the harness's declared type, never cast in a test.
2. `start-chat-test-kit.tsx`, `permission-card-test-kit.tsx`: replace the `listeners` map and `socket` literal by `fakePlanSocket()`; `send` becomes `fake.send`; the `result`/`reply` helpers deliver `{ type: "chat", frame: "result", client_id, ok, error }` through `fake.receive`, taking `client_id` from `send.mock.calls[index][0]` as today.
3. `suggestion-cards-test-kit.tsx`: `socketFor(store)` creates `fakePlanSocket()` and sets `{ ...fake.socket, send }` on `planSocketAtom`, where `send` is a `vi.fn` that calls `fake.socket.send(message)`, then (for `type: "review"`, `kind: "suggestion_answer"`) schedules the `suggestion_status` reply with `queueMicrotask` exactly as today, and returns the first call's result. `receive(message)` calls `fake.receive({ type: "review", ...message })`. It returns `{ send, receive, count: fake.count }` in place of `{ send, receive, listeners }`. In `suggestion-cards.test.tsx` lines 247 and 251, `listeners.get("review")?.size` becomes `count("review")` and `replacement.listeners.get("review")?.size` becomes `replacement.count("review")`; the asserted value stays 0.
4. `model.test.ts`, `commands.test.ts`, `commands-set-aside.test.ts`: `socketHarness`/`harness` use `fakePlanSocket`. In the two `commands*` files `send` answered `store.get(connectionAtom).phase === "open"`: use `fakePlanSocket({ sendResult: () => store.get(connectionAtom).phase === "open" })` and keep `send` as `fake.send`, so `send.mock.calls[index][0]` in `result()` still works. Their local `receive(type, frame)` and `listeners` exports: `receive` stays a wrapper over `fake.receive({ type, ...frame })`; if a consumer reads `listeners`, return `count` as in step 3. `model.test.ts` returns `receive(message)` (the message carries `type: "chat"`) and `resync()`: map them to `fake.receive` and `fake.resync`.
5. `transcript-delivery.test.tsx` (line 57): `sent` is filled by `send`; use `fake.sent` and `fake.socket`.
6. `pressure/pressure-test-harness.ts`: `receive(view)` becomes `fake.receive({ type: "pressure_run", ...view })`, `optionsChanged` becomes `fake.receive({ type: "pressure_options_changed" })`, `resync` becomes `fake.resync`. Keep the three returned members and their signatures. `pressure/use-pressure.test.ts` only calls those three members and holds no fake of its own: do not edit it.
7. A schema refusal from `send` means a test sends a frame the real socket refuses. Leave that site on its old fake with its assertion unchanged and report the site and the frame.
8. A fake that must record something the shared helper cannot, or fail in a special way, stays hand-rolled. Report it with the reason.

## Traps

- These files are imported by about twenty test files; keep every exported name and return shape of a kit or harness. Only the inside changes (the two `listeners` to `count` edits in step 3 are the exception, named above).
- `act` now wraps delivery in the helper. Where a test already wrapped a delivery in `act`, nesting is allowed; leave it.
- Several old fakes ignored the frame type (`start-chat-test-kit`, `transcript-delivery`). After conversion a handler only runs for its subscribed type; a failure from that is a finding to report, not a reason to edit an assertion.
- `commands.test.ts` "send while closed rejects and keeps the draft" depends on `send` returning false while the phase is not `open`: keep the function form of `sendResult`.
- Renaming a fake accessor inside an `expect` (`listeners.get("review")?.size` to `count("review")`) is the only assertion edit this unit makes; the main agent accepts that test-integrity event because the assertion text names a replaced fake. Any other changed assertion is a defect: never edit an assertion to make a converted test pass.
- Files named `*.contracts.test.tsx` from earlier plans are ordinary tests; none is in this list, but the kits are imported by some: their assertions must not change.

## Done when

- `rg -n "as unknown as ReturnType<typeof connectPlanSocket>|onResync: \(\) =>" src/plan/chat` finds no hand-rolled handle in the files above (sites left on their old fake are named in the report).
- `rg -n "fakePlanSocket" src/plan/chat` finds all nine files.

## Proof

```bash
node_modules/.bin/vitest run src/plan/chat/composer src/plan/chat/start-chat src/plan/chat/permission src/plan/chat/suggestion-cards src/plan/chat/model src/plan/chat/commands src/plan/chat/transcript-delivery src/plan/chat/pressure src/plan/chat/context-prompts src/plan/chat/panel-offers src/plan/chat/resend src/plan/chat/polish src/plan/chat/fetch-grant-line
node_modules/.bin/oxlint --deny-warnings src/plan/chat
node_modules/.bin/tsc -b --noEmit
```

The first command covers every test file that imports one of the kits (`rg -l "composer-harness|start-chat-test-kit|permission-card-test-kit|suggestion-cards-test-kit" src/plan/chat` lists them; run any the filter missed). `tsc -b` also reports errors in files other units are editing; read only the lines that name your files.
