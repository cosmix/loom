# Yjs interop fixtures

Regenerate both binary fixtures from the repository root.

```sh
bun web/scripts/yjs-interop-fixtures.mjs --out loom/src/plan_server/live/merge/fixtures
```

The script also runs under Node; `--out <dir>` is required. Each file contains a full Yjs v1 update for the shared text named
`text`. Fixed client IDs make regeneration byte-identical.

| Fixture | Yjs edits | Expected text in yrs |
| --- | --- | --- |
| `emoji_insert.bin` | Insert `a😀b`, then insert `X` at UTF-16 index 3. | `a😀Xb` |
| `two_clients.bin` | Start both clients at `hello world`. Client 1 inserts the word `big` and a space before `world` while client 2 deletes the word `hello` and the space after it. Then merge the edits. | `big world` |
