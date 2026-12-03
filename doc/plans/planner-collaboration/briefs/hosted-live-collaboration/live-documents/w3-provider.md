# live-documents W3: the web provider

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md` ("Binary
frames", "Web interfaces") first. You own only the files listed for W3. W4 builds the editor
binding against `LiveDocHandle` as common.md pins it, in parallel.

## Grounding

- `web/src/plan/api/socket.ts`: `PlanSocketConnection` parses every frame as JSON
  (`receive`), `openSocket` sets `onmessage`; `connectPlanSocket` returns `send`, `subscribe`,
  `onResync`, `dispose`. Binary frames arrive as `Blob` unless `binaryType` is set.
- `web/src/plan/api/schema.ts` mirrors `plan_server/wire/*` with zod; fixtures in
  `web/src/plan/api/fixtures/` are parsed by the web tests and round-tripped by Rust
  (`assert_fixture`). W2 writes the Rust side and `loom/src/plan_server/wire/fixtures/live_opened.json`;
  copy that JSON to `web/src/plan/api/fixtures/live_opened.json` once W2's shape is in common.md
  terms (`live_opened { path, channel, incarnation, editable }`).

## What to build

- `socket.ts`: `binaryType = "arraybuffer"`; an `ArrayBuffer` frame goes to a binary handler
  list (`onBinary(handler)` on the returned handle, `sendBinary(bytes: Uint8Array): boolean`);
  text frames unchanged. Solo mode never receives binary frames.
- `schema.ts`: the `live` message and command variants and their arrays, matching W2's Rust.
- `live/frames.ts`: `encodeFrame(kind, channel, payload)` and `decodeFrame(buf)` per common.md
  (little-endian u16 channel), returning `null` for short or unknown frames.
- `live/provider.ts`: `openLiveDoc(store, path)` ref-counted per path: sends
  `{ type: "live", command: "open", path }`, waits for `live_opened`, binds the channel, runs
  y-sync (`y-protocols/sync`) over kind 0 frames and a per-document `Awareness`
  (`y-protocols/awareness`) over kind 1 frames; local transactions use origin `ORIGIN_LOCAL`;
  remote updates are applied with origin `"remote"`. `synced` resolves after step 2. On the
  socket's resync or reconnect it re-opens; when the incarnation differs from the one it had, it
  hands the tab's last synced text and current text to the offline-return hook (a no-op
  registration point `setIncarnationChangeHandler(fn)` that live-writing fills) and rebuilds
  the `Y.Doc` from the server. `status` atom: `"saved"` until live-writing drives it.
  `close()` decrements and sends `close` at zero.
- `live/provider.test.ts`: a fake socket pair relaying frames through a server-side `Y.Doc`
  (export the kit as `live/provider-kit.ts` only if W4's tests need it; otherwise keep it in the
  test file).

## Done when

`cd web && node_modules/.bin/vitest run src/plan/live src/plan/api` passes and
`node_modules/.bin/tsc -b --noEmit` is clean for your files. Report the exported API.
