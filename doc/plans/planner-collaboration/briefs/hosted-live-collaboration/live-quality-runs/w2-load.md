# live-quality-runs W2: load runs, history run, restart run, nightly job

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md` (binary frames),
the plan's D8, any "interface-drift:" memory about plan 1's harness, `web/scripts/hosted/harness.mjs`
(`startHosted`, how `identity: "headers"` names a person, `kill(signal)`, `restart()`) and
`.github/workflows/nightly.yml` first. You own only the files listed for W2.

## What to build

- `web/scripts/live-load/stats.mjs`: `percentile(samples, p)` (nearest-rank) and
  `verdict({ samples, threshold_ms })` → `{ p95, pass }`. The contract test
  `stats.contracts.test.mjs` exists; never edit it. Add your own `stats.test.mjs` (vitest, as `web/scripts/bundle-check.test.mjs` is).
- `web/scripts/live-load/client.mjs`: a protocol-level participant speaking the planner's
  WebSocket as a named person, sending the identity headers `startHosted({ identity: "headers" })`
  trusts (read their names from `harness.mjs`), opening a document with `live` commands and y-sync over binary frames (`yjs`,
  `y-protocols`), sending pointer frames at 8 per second, and timestamping every edit and pointer
  move it sends and receives (each edit inserts a token carrying the sender id and a sequence
  number so receivers match it).
- `web/scripts/live-load/run.mjs`: `bun web/scripts/live-load/run.mjs <loom-binary> <out-dir>
  [--people 20] [--editors 10] [--seconds 120]`: starts the hosted planner with `startHosted`, runs the participants, writes `report.json` (samples per kind), prints the p95 per
  kind with `verdict` against 200 ms and exits non-zero on a miss. Afterwards it checks that all
  participants and the file hold identical text.
- `scripts/live-history-fixture.sh <repo> <versions>`: builds a synthetic history of N versions
  of one 1 MB document on a hidden ref with `git fast-import` in a scratch clone (and the matching
  version rows through a `loom` test hook or the planner's own startup scan, whichever plan 2's
  live-versions stage provides; read its store first). `web/scripts/live-load/history.mjs` opens
  the timeline and a comparison against it and checks 1 s for the first page and 2 s for the
  comparison.
- `web/scripts/live-restart.mjs`: two editors type continuously; the run calls
  `h.kill("SIGKILL")` mid-typing, then `h.restart()`, and checks that the file plus the merged-back text lose at most
  the last 2 seconds of each typist's tokens and that both can edit again within 60 s; then the
  same with SIGTERM, which must lose nothing.
- Other plans add their own runs to this lane: a new script under `web/scripts/live-load/` built
  on `client.mjs` and `stats.mjs` `verdict({ samples, threshold_ms })`, and one step in the
  `planner-live-load` job. Say so in a comment at the top of `run.mjs`.
- `.github/workflows/nightly.yml`: a `planner-live-load` job (Linux) that builds the binary and
  the web bundle, installs Chrome as the existing jobs do, and runs `run.mjs`, `history.mjs` and
  `live-restart.mjs` with their thresholds; follow the file's existing job layout and caching.

No process outlives a run: every child is killed in a `finally`, and the scratch directory is
under the run's out-dir.

## Done when

`cd web && node_modules/.bin/vitest run scripts/live-load` passes and each script parses. Report the commands.
