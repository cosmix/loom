Read doc/plans/briefs/rebuild-cleanup/common.md first: its rules 5, 9, 13 and 15 and the section on stage `cleanup-code`.

# cleanup-code / web-queued-phase

Lane: agy helium; common.md rule 15 binds you. Every decision is settled below. Estimate: 10 minutes. Line numbers were read at a70818d95; find each place by its symbol.

## Task

The status snapshot carries a native job's phase as the Rust enum `Phase` writes it (`loom/src/native_worker/model.rs`): `admitted`, `starting`, `running`, `finalizing`, `terminal`. The web schema also accepts `queued`, which nothing writes. Delete that phase and its branch. No text, colour or layout changes for any job the daemon can report.

## Files you own

```text
web/src/api/token-schema.ts
web/src/lib/codex-jobs.ts
web/src/api/schema.test.ts
web/src/lib/codex-jobs.test.ts
web/src/components/agy-token-lane.contract.test.tsx
web/dist/**
```

Off limits: the contract file `loom/tests/unread_code_contracts.rs`. `web/dist` is written by the build only, never by hand.

## Edits

1. `token-schema.ts`: in `CODEX_PHASES` delete `"queued",`. The five others keep their order.
2. `codex-jobs.ts`, `jobStatus`: delete the line `if (job.phase === "queued") return ...;` (line 79).
3. `codex-jobs.test.ts`: delete the test "reads a queued job as queued in the dimmed tone".
4. `schema.test.ts`: rename the test "parses a queued job" to "accepts an admitted job and refuses the phase queued". Keep its set-up with `phase: "admitted"` and `expect(snapshotSchema.safeParse(raw).success).toBe(true);`, then `Object.assign(job, { phase: "queued" });` and `expect(snapshotSchema.safeParse(raw).success).toBe(false);`.
5. `agy-token-lane.contract.test.tsx`: the second job of `addAgyWorkers` (`docs-index`) gets `phase: "admitted"` and `started_at: new Date().toISOString()`. In the header comment "a queued agy job reads as queued" becomes "an admitted agy job without a session reads as running". The test's name becomes "an agy worker has its own lane and a job without a session its own row"; `expect(row.textContent).toContain("queued");` becomes `expect(row.textContent).toContain("running");`. The assertion on "no session" stays.

Every other `queued` under `web/src` is a stage status, a flag of a contract or verdict run, or the planner's own state: leave it.

6. After the edits above and the formatter, build the bundle: `cd web && bun run build`. It writes `web/dist` and its hash stamp and needs no network; its last script lists the source files through git, which is no git command of yours. Never run the stamp script by itself: a new stamp over an old bundle hides a stale one.

## Check

```bash
cd web && node_modules/.bin/oxfmt src/api/token-schema.ts src/lib/codex-jobs.ts src/api/schema.test.ts src/lib/codex-jobs.test.ts src/components/agy-token-lane.contract.test.tsx
loom test -- sh -c 'cd web && node_modules/.bin/vitest run src/api/schema.test.ts src/lib/codex-jobs.test.ts src/components/agy-token-lane.contract.test.tsx'
cd web && bun run build
cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/web-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir > /dev/null && diff -r -x .source-hash "$d" dist && rm -rf "$d"
```

The last command builds into a scratch directory and prints nothing when `web/dist` is what the source builds. A file the build no longer writes must be gone from `web/dist`.

## Report

Files changed, the files under `web/dist` that changed, the test deleted, the assertions changed.
