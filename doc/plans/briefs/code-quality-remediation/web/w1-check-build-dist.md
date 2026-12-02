# web / W1: format, baseconflict removal, build, rebuilt dist

Tier: sonnet. Read `doc/plans/briefs/code-quality-remediation/common.md` first. All commands run from `web/`. No git (the main agent stages `web/dist`), no `.loom/`, no `bun add`, no `bun install`. This unit runs alone after the three code waves.

## Goal

The code waves leave `web/` unformatted by hand-edits, still naming a session type the daemon no longer has, and with a committed `web/dist` built before the module manifest existed. This unit formats the tree, drops the `baseconflict` session type from the client, builds, repairs any bundle rule the build reports as stale, and leaves `web/dist` rebuilt with `web/dist/.vite/modules.json`.

## Files owned

`web/dist/**`, `web/scripts/bundle-rules.json`, `web/src/api/schema.ts`, `web/src/lib/format-activity.test.ts`, `web/src/components/stage-sections.tsx`, and any file whose fallout the commands below name (formatter output touches many files; a type or lint error in a file another unit wrote is fixed minimally, in place, and listed in your report).

## Steps

1. Remove the `baseconflict` session type (the daemon deleted it; the parity test only requires that the client lists every variant the daemon has):
   - `web/src/api/schema.ts`: delete the `"baseconflict",` entry of `sessionTypeSchema`.
   - `web/src/lib/format-activity.test.ts`: delete the row `["baseconflict", "baseconflict"],` of the `it.each` table that is typed `StageSummary["session_type"]`; the type no longer admits it, so `tsc` fails while it stays. Leave every other row and the `expect`.
   - `web/src/components/stage-sections.tsx`: in the tooltip sentence beginning `What the session was spawned to do:` delete the words `a base-conflict fix, `, so it reads `stage work, a merge, knowledge, adjudication, or writing contract tests.`
   - `rg -n -i 'base.?conflict' src` must find nothing afterwards.
2. Run `node_modules/.bin/oxfmt` (it rewrites files in place), then `node_modules/.bin/oxfmt --check`.
3. Run `bun run build` (it is `tsc -b && vite build && node scripts/bundle-check.mjs`, so the build writes `dist/.vite/modules.json` before the bundle check reads it). Redirect its output to a log in the scratch directory and read the failures. If the bundle check reports `glob <glob> matches no module`, the id the glob guarded lives elsewhere: find the real id in `dist/.vite/modules.json`, correct the glob in `scripts/bundle-rules.json` (never delete a rule to make the check pass, never loosen `src/plan/**` or the `node_modules/**` globs), and rerun `node scripts/bundle-check.mjs`. If it reports a forbidden module in an entry, report it with the entry, chunk and id; do not edit the rule.
4. `tsc` and the lint: run `node_modules/.bin/tsc -b --noEmit` and `node_modules/.bin/oxlint --deny-warnings`; fix the errors they name in files the earlier waves left wrong, minimally and in place.
5. Run `node_modules/.bin/vitest run scripts src/lib src/api src/components` (the files this unit touches and their neighbours). Do not run the unfiltered suite: the stage's check runs it.
6. Prove the build is deterministic. Copy `dist` to the scratch directory (`cp -r dist "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/dist-first"`), run `bun run build` a second time, then `diff -r dist "${LOOM_SCRATCH_DIR:-${TMPDIR:-/tmp}}/dist-first"`. A difference is a finding: report each differing path.
7. Report: the files changed, the stale globs corrected (old and new), the build and bundle-check result and whether the two builds matched. Stage nothing: the main agent stages `web/dist` with `web/dist/.vite/modules.json` included.

## Traps

- `bun run build` empties `dist` and rewrites it. The build you leave on disk must run after your last edit to a file under `src`, `scripts/bundle-check.mjs` or `vite.config.ts`; an edit to `scripts/bundle-rules.json` needs only `node scripts/bundle-check.mjs` again.
- `web/dist/.vite/modules.json` is written only by the build plugin. Never write it by hand.
- Do not touch the Rust side: `loom/src/commands/status/web/schema_parity.rs` already passes with the client list shortened.
- Leave `web/package.json` and `web/bun.lock` as they are.

## Done when

- `rg -n -i 'base.?conflict' src` and `rg -qi baseconflict dist` both find nothing.
- `node_modules/.bin/tsc -b --noEmit`, `node_modules/.bin/oxlint --deny-warnings`, `node_modules/.bin/oxfmt --check` and `node scripts/bundle-check.mjs` exit 0.
- `dist/.vite/modules.json` exists and lists `src/api/socket-core.ts`.

## Proof

```bash
rg -n -i 'base.?conflict' src
node_modules/.bin/oxfmt --check
node_modules/.bin/tsc -b --noEmit
node_modules/.bin/oxlint --deny-warnings
node scripts/bundle-check.mjs
rg -c 'src/api/socket-core.ts' dist/.vite/modules.json
```
