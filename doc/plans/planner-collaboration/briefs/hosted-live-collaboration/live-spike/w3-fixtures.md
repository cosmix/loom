# live-spike W3: yjs fixtures and the interop test

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md` first. You own
only `web/scripts/yjs-interop-fixtures.mjs`,
`loom/src/plan_server/live/merge/fixtures/README.md`, the `.bin` files the script writes, and
`loom/src/plan_server/live/merge/interop_tests.rs`. No git, no `.loom/` paths.

## Script

`web/scripts/yjs-interop-fixtures.mjs` (run with `bun web/scripts/yjs-interop-fixtures.mjs` from
the repository root; `yjs` is already in `web/package.json`). It writes, with
`Y.encodeStateAsUpdate` (v1 encoding):

- `emoji_insert.bin`: a `Y.Doc` whose `getText("text")` gets `insert(0, "a😀b")` then
  `insert(3, "X")`; the full state as one update.
- `two_clients.bin`: two docs (client ids 1 and 2) editing "hello world" concurrently (one
  inserts "big " before "world", the other deletes "hello "), merged; the state of the merged
  doc as one update.

Each file's expected text goes in `fixtures/README.md` with the command that produced it. The
script exits non-zero if a write fails and prints the paths it wrote.

## Test

`interop_tests.rs` (declared by W2 as `#[cfg(test)] mod interop_tests;` in `merge/mod.rs`):
`test_apply_yjs_update_emoji_insert` and `test_apply_yjs_update_two_clients` decode each fixture
with `yrs::Update::decode_v1(include_bytes!("fixtures/<name>.bin"))`, apply it to
`super::new_doc("")`, and assert the text equals the README's expected text. Read the yrs
version in `loom/Cargo.lock` and its docs under `~/.cargo/registry` for the exact names.

## Done when

The script ran once and both `.bin` files exist; the test compiles. Report the script output.
