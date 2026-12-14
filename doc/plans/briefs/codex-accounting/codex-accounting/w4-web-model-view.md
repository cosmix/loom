# W4 — Web "By model" view: cost-weighted share, token columns, and the unmatched-job label

Tier: sonnet (`loom-software-engineer`). You are a leaf worker: spawn no subagents, run no git,
touch only the files you own. Load `loom-frontend-design` (through `/loom-skills`), `loom-react`
and `loom-typescript` before starting. The frozen contract files are read-only. Use `bun`, never
`npm`.

## Files you own

- `web/src/lib/tokens.ts`
- `web/src/lib/tokens.test.ts`
- `web/src/components/token-models.tsx`
- `web/src/components/token-models.test.tsx`
- `web/src/components/stage-token-lanes.tsx`
- `web/src/components/stage-token-jobs.test.tsx`

Read-only (frozen contracts): `web/src/lib/model-share.contract.test.ts`,
`web/src/components/unmatched-codex-job.contract.test.tsx`.

## Design brief (shared verbatim with W3)

The live "By model" view ranks and sizes models by cost-weighted tokens: input 1, cache write
1.25, output 5, cache read 0.1 per token, the weights the web Mix bar already uses
(`web/src/lib/tokens.ts:56-64`). Raw token counts stay visible beside the share. Keep the existing
design language: the web block keeps its `eyebrow`, hairline borders, `font-mono` and
`tabular-nums` classes and its colours; the TUI block keeps `Theme::dimmed()` for secondary text
and the same bar glyphs. No new colour, component or dependency. The caption names the metric:
web `weighted share`, TUI ` BY MODEL · weighted share · fresh so far`.

## 1. Weighted shares (`web/src/lib/tokens.ts`)

- Add `export function weighted(u: TokenUsage): number`: the sum of each field times its
  `COST_WEIGHT` (`:59-64`). `costShares` (`:69`) may use it; do not change
  `web/src/lib/statistics/tokens.ts`.
- `EffortTotals` (`:155-159`) gains `output: number` and `cacheWrite: number`.
- `ModelGroup` (`:162-167`) gains `weighted: number`, `output: number` and `cacheWrite: number`,
  summed over the model's efforts.
- `modelGroups` (`:171-184`) orders by `weighted` descending, then model ascending.
- `ModelShare` (`:148-152`) becomes `{ model, fresh, weighted, share }` with
  `share = weighted / sum of weighted`. `modelShares` (`:188-194`) returns `[]` when that sum is 0.
- Update the doc comments of the changed functions and types.

Trace every consumer of `modelShares`, `modelGroups`, `ModelShare`, `ModelGroup` and
`EffortTotals` across `web/src` before editing and keep each one compiling; a consumer outside
your files that needs an edit is reported, not edited.

## 2. The block (`web/src/components/token-models.tsx`)

- Caption (`:32`) reads `weighted share` in place of `fresh so far`. Give the span a `title`:
  `input ×1, cache write ×1.25, output ×5, cache read ×0.1`.
- Pie `aria-label` (`:80`) becomes `weighted token share by model`.
- `HEADERS` (`:12-17`) becomes Model, Effort, Fresh, Output, Cache write, Cache read; the table
  body renders the two new numeric cells per effort row in that order, with the classes the
  existing numeric cells use.
- The legend's percent comes from the weighted share; the rate column is unchanged.
- `ModelHistoryChart` is unchanged.
- The table has two more columns: check the block at 360, 768 and 1280 px wide and keep it from
  overflowing its container (raise the table's `min-w-[16rem]` only as far as the columns need;
  the wrapping flex row already lets the table drop below the pie).

## 3. Unmatched Codex job label (`web/src/components/stage-token-lanes.tsx`)

`UnthreadedJob` (`:174-199`) prints `· no thread` for every Codex job without a token lane,
including one whose thread started and whose rollout is not found yet. `CodexJob.thread_id` is
`string | null` (`web/src/api/token-schema.ts:95-106`).

- When `job.thread_id` is null: `· no thread`, as today.
- Otherwise: `· awaiting rollout`.
- Rewrite the component's doc comment to cover both cases. Rename nothing.
- `stage-token-jobs.test.tsx:56` pins `· no thread` for a job whose `thread_id` is null; it stays.
  Add a case with a thread id that no agent matches, expecting `· awaiting rollout`.

## Tests

`web/src/lib/tokens.test.ts:254-284` and `:357` pin the fresh-based order and shares; re-derive
each expectation under the weights. `web/src/components/token-models.test.tsx` pins headers,
legend percents and slice order; update them and add assertions for the two new columns.

## Checks

```bash
cd web && bun run format
cd web && bun run typecheck
cd web && bun run lint
cd web && bun run test src/lib/tokens.test.ts src/components/token-models.test.tsx src/components/stage-token-jobs.test.tsx
```

Never run the whole web suite. Record mistakes and surprises with `loom memory note` at once.
Report: files changed, each check with its result, what you saw at the three widths, anything
unresolved.
