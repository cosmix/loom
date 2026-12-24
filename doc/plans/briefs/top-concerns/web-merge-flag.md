# web-merge-flag: accept the new field and rebuild the bundle

Read `common.md` beside this file first.

**Owns:** `web/src/api/schema.ts`, `web/src/api/schema.test.ts`, `web/dist/**`.

1. In `web/src/api/schema.ts`, beside `merge_block: z.string().nullable().optional()` in the stage schema, add `merge_block_needs_operator: z.boolean().optional()`. The schema is strict, so without it the dashboard rejects a snapshot that carries the field.
2. In `web/src/api/schema.test.ts`, following the file's own pattern: a fixture stage with `merge_block_needs_operator: true` parses, and one with the value `"yes"` is rejected.
3. Change no component: the attention panel and browser notifications already act on the entry's `automatic` flag, which the server sets.
4. Last step: `cd web && node_modules/.bin/oxfmt src/api/schema.ts src/api/schema.test.ts && bun run build`. The committed bundle must match the source (`loom/tests/web_bundle_fresh.rs`). Do not edit `web/dist` by hand.

**Done:** `cd web && node_modules/.bin/vitest run src/api/schema.test.ts` passes and the build exits 0.
