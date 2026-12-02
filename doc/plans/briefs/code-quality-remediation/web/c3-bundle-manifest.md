# web / C3: module manifest plugin and the bundle check

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git, no `.loom/`, no `bun run build`, no `vite build` (a later worker builds and rebuilds `web/dist`). Do not run `oxfmt`; keep lines under 100 characters.

## Goal

`web/scripts/bundle-check.mjs` guards the entry bundles by searching minified chunk text for 19 strings (UI copy, font names, attribute names). Each string is a stand-in for "this module must not be in this entry". A build-time manifest of which source modules went into which chunk lets the check name the modules instead, so a copy edit no longer fails the build and a reworded string no longer unguards a module.

## Files owned

`web/vite.config.ts`, `web/scripts/bundle-check.mjs`, `web/scripts/bundle-check.test.mjs`, `web/scripts/bundle-rules.json`. Do not edit `web/dist/**`, `web/package.json` or `web/bun.lock`.

## Read only

The orchestrator already ran `bun add` for `@lezer/common`; run no bun command. `web/dist/.vite/manifest.json` (Vite's manifest: keys are chunk or source keys, `file` is `assets/<name>.js`, entries are `index.html` and `plan.html`, `imports` holds manifest keys). `web/src/plan/editor/load.test.ts` (lazy-chunk boundary test). `loom/build/assets.rs` `is_skipped`: the Rust build embeds `web/dist` but skips every dot-directory, so `web/dist/.vite/` (where `manifest.json` already sits) is never embedded; the new file may live beside it.

## Steps

1. In `web/vite.config.ts` add an inline plugin `moduleManifest()` to `plugins` (the file is the only one `tsconfig.node.json` type-checks): `name: "loom-module-manifest"`, `apply: "build"`, a `configResolved(config)` hook that keeps `config.root`, and a `generateBundle(_options, bundle)` hook that, for every output of `type === "chunk"`, collects the ids of `chunk.modules` whose `renderedLength > 0`. Normalize each id: drop everything from the first `?`, skip ids starting with `\0`, make it relative to the root with `/` separators (so `src/plan/shell.tsx`, `node_modules/@xterm/xterm/lib/xterm.mjs`), drop duplicates, sort. Emit `this.emitFile({ type: "asset", fileName: ".vite/modules.json", source })`, where the source is `JSON.stringify(object, null, 1) + "\n"` and `object` maps each chunk's `fileName` (the same string as `file` in Vite's manifest) to its sorted id array, keys sorted. Sorting keeps a rebuild from churning the committed dist. Rewrite the comment above `codeSplitting` to say the entry rules are checked against `modules.json`.
2. Rewrite `web/scripts/bundle-rules.json`. Keep every `forbidChunks` array exactly as it is. Delete every `forbidText` array. Add `forbidModules` per entry (globs over the ids from step 1, same glob syntax the script already supports). Each deleted string guarded the module that owns it, so:
   - `index.html`: `src/plan/**`, `node_modules/@codemirror/**`, `node_modules/@lezer/**` (the three font names, `data-loom-plan`, `loom-plan-name`, `/api/share`, `plan socket: invalid frame` all sit in `src/plan/`; `cm-editor` is CodeMirror).
   - `plan.html`: `node_modules/@xterm/**` (`xterm-helper-textarea`), `node_modules/@codemirror/**` and `node_modules/@lezer/**` (`cm-editor`), `src/components/terminal/terminal-view.tsx` (`terminal-takeover-cue`), `src/components/terminal/history-labels.ts` (`Saved terminal history`), `src/plan/editor/codemirror.ts`, `src/plan/editor/edit-mode.tsx`, `src/plan/editor/edit-panels.tsx` (`Your kept text`), `src/plan/editor/edit-body.tsx` (`took authoring...`), `src/plan/run/handoff-dialogs.tsx`, `src/plan/run/run-dialog.tsx` (`Commit or stash...`, `Commit the changes under doc/ first`), `src/plan/run/abandon-dialog.tsx` (`Delete branches...`), `src/plan/chat/pressure/pressure-dialog.tsx` (`Could not load pressure options`), `src/plan/trace/coverage-page.tsx` (`No heading matches this filter.`), `src/plan/trace/findings-page.tsx`.
   Re-confirm each owner with `rg -lF "<string>" src --glob '!*.test.*'`; when a string now lives in another non-test module, use that module.
3. Rewrite `web/scripts/bundle-check.mjs`. Keep `initialClosure` and the glob matcher unchanged. `checkRules(entry, chunks, rules, modules)`: keep the `forbidChunks` pass; for each JavaScript chunk of the closure read `modules[chunk.file]` (a closure chunk missing from `modules` is a violation: `<entry>: modules.json has no entry for <file>`), and for each `forbidModules` glob and each id that matches, add the violation `<entry>: <file> contains <id> (matches <glob>)`. Throw when an entry has no `forbidModules` (a rule with no module globs guards nothing) and keep the throw for a closure with no JavaScript chunk. Replace `staleSentinels` with `staleGlobs(modules, rules)`: a `forbidModules` glob that matches no id in any chunk is reported as `<entry>: glob <glob> matches no module`. `runBundleCheck(manifest, modules, rules)` returns `{ violations, entries, chunks }`; there is no `readChunk` any more. `main` reads `.vite/modules.json` from the same dist directory as the manifest (`LOOM_BUNDLE_CHECK_DIST` still overrides) and, when the file is missing, fails with `bundle-check: <path> is missing; run bun run build`.
4. Rewrite `web/scripts/bundle-check.test.mjs` on the same layout (synthetic manifest plus a synthetic `modules` map in place of chunk text): initial closure; a clean bundle passes and counts chunks; a module that matches in a shared chunk is flagged with entry, chunk, id and glob; a `forbidChunks` glob on a statically imported dynamic entry still flags; a closure chunk missing from `modules` flags; no entries, an entry without `forbidModules`, a closure without a JavaScript chunk and a stale glob each fail; the CLI cases write `.vite/manifest.json` and `.vite/modules.json` into a temp dist (runs the same from `web/` and from the repository root, exits 1 naming the chunk on a leak, exits 1 on a missing entry and on a missing `modules.json`). The "passes against the committed dist" case skips unless `dist/.vite/modules.json` exists.

## Traps

- Keys of `modules.json` are chunk file names, not manifest keys; the check joins them through `manifest[key].file`.
- A bare array of ids cannot work: `plan.html` may hold `src/plan/**` while `index.html` may not, so ids must stay grouped by chunk.
- `renderedLength > 0` is required; modules that were tree-shaken away keep an entry in `chunk.modules`.
- `scripts/bundle-check.test.mjs` is the one test file this stage rewrites (its integrity event is disputed by the main agent); keep the test names descriptive and add no assertion about wording.
- `node scripts/bundle-check.mjs` fails on the committed dist until it is rebuilt with the plugin, because that dist has no `modules.json`. Do not hand-write one.

## Done when

- `modules.json` is produced by the build plugin and read by the check; no `forbidText` or text search remains in `scripts/`.
- The script and the vitest file under `scripts/` agree on the violation format above.

## Proof

```bash
node_modules/.bin/vitest run scripts/bundle-check.test.mjs
node_modules/.bin/oxlint --deny-warnings scripts vite.config.ts
node_modules/.bin/tsc -b --noEmit
```

The real-bundle run (`bun run build`, then `node scripts/bundle-check.mjs`) belongs to the worker that rebuilds `web/dist`; say in your report that you did not run it.
