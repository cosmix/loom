# W3: the planner's pressure dialog and run view

Read `common.md` in this directory first, its Design brief included. Load `loom-frontend-design`, `loom-react` and
`loom-typescript` before starting.

## Problem

The server stops disabling the pressure-test offer when Codex is missing. `PressureOptions` now carries
`codex_missing: string | null`, and a run's step state can be `"skipped"` for an address step that did not run
(`common.md`, "Planner wire"). The web schema is strict, so without your change the browser drops the options and
the run view.

## Files you own

- `web/src/plan/**`, except the two fixtures below and the frozen
  `web/src/plan/chat/pressure/contracts/codex-missing.contract.test.tsx`. Your work is in
  `web/src/plan/chat/pressure/**`, `web/src/plan/api/schema-pressure.ts`, `web/src/plan/api/schema-pressure.test.ts`
  and `web/src/plan/help/**`; elsewhere under `web/src/plan` you edit only what reads the run view or builds one
  (listed in items 4 and 6).

W2 edits `web/src/plan/api/fixtures/pressure-options.json` (adds `"codex_missing": null`) and
`web/src/plan/api/fixtures/pressure-run.json` (adds `"codex": true`); do not edit fixtures.

Another plan's acceptance looks for the test title `the pressure dialog says it pauses the open chats`
(`web/src/plan/chat/pressure/solo-pressure-dialog.test.tsx`): keep that test, its title and the dialog's pause
sentence.

## What to build

1. Schema: `codex_missing: z.string().nullable()` on the options schema; `codex: z.boolean()` on the run view
   schema; `"skipped"` in the step state enum. Extend `schema-pressure.test.ts` for all three.
2. Dialog (`pressure-dialog.tsx`, `pressure-dialog-parts.tsx`): when `codex_missing` is set,
   - Start stays enabled (subject to the other disabled reasons, which are unchanged);
   - the round frame draws the Second review and Address nodes as steps that will not run (Design brief), with their
     model and effort pickers hidden or disabled;
   - a note shows the server's reason sentence followed by "This run is the Claude review only: no second review and
     no address step.";
   - the hero sentence no longer promises two reviewers for that run.
   The start request body is unchanged.
3. Run view, driven by the run's `codex` field (plan Decision D12), never by `codex_missing` of the options:
   - `web/src/plan/chat/pressure/steps.ts`: `STEPS_PER_ROUND` is 3 only when `run.codex`; a Claude-only run counts
     one step a round, so `pressureProgress` of a finished two-round Claude-only run is 2 of 2. A skipped step
     already counts as done there (`state !== "running"`).
   - `web/src/plan/chat/pressure/rail-model.ts`: with `run.codex` false, `stopOf` gives no queued stop for `codex`
     and `claude_address` (the round's `second` and `address` are null), and `roundTook` ends the round at its
     `claude_pressure` step; with `run.codex` true, `roundTook` also ends a round whose address step is `skipped`,
     so the round folds and the next one gets its estimate. `ROW_TEXT` and the other texts there gain the skipped
     row.
   - A `claude_address` step in state `skipped` renders as one quiet row reading "Skipped: Codex wrote no review",
     with no turns, tokens or session link. Find every `switch` or lookup over the step state
     (`rg -n '"stopped"' web/src/plan`) and give `skipped` an arm.
   - Texts that say every run has two reviews and say it about a run or unconditionally: the comment and constant
     of `steps.ts`, `pressure-dialog-parts.tsx` (the hero sentence and the frame's labels) and the tip of
     `web/src/plan/help/pressure-scene.tsx` ("two reviews in parallel"): word them so they hold for a Claude-only
     run too.
   - `RecordedSummary` (`web/src/plan/chat/pressure/pressure-done.tsx`) heads "Both rounds addressed" /
     "<n> rounds addressed" only when `run.codex` and every round's `claude_address` step is `done`; otherwise
     "Both rounds reviewed" / "<n> rounds reviewed". Add to `pressure-done.test.tsx` the test
     `the summary says reviewed when an address step did not run` (exact title: the acceptance looks for it) for a
     recorded two-round Claude-only run and a two-round Codex run with one skipped address step; keep the existing
     "Both rounds addressed" assertion for a run whose address steps are done. Update the example sentence in
     `web/src/plan/ui/DESIGN.md` only if it stops being true (it is not: it names the Codex case).
4. The header's activity row (`pressureActivities`, `web/src/plan/header/use-activities.ts`) shows
   `pressureProgress`; with item 3 its count is right for a Claude-only run. Check its `step.kind === "codex"` and
   `step.state === "running"` reads against a skipped step and add a Claude-only and a skipped case to
   `web/src/plan/header/use-activities-test-kit.ts` and the test that uses it.
5. Tests beside the components: the note and enabled Start with `codex_missing` set; no note when it is `null`; the
   skipped row; a Claude-only run view (rounds with only `claude_pressure` steps) renders its record line, a rail
   without Codex or address stops and a full progress count; a run with Codex whose address step was skipped folds
   its round.
6. `codex` is a required field of the run view, so every test and test kit under `web/src/plan` that builds one
   as an object literal stops type-checking. Give each `codex: true`. `rg -ln 'PressureRunView' web/src/plan` lists
   the candidates; outside `chat/pressure/` they are `chat/panel-header.test.tsx`, `chat/repair-contracts-kit.tsx`,
   `chat/transcript-pane-roundel.test.tsx`, `files/doc-heading-view.test.tsx`,
   `header/use-activities-test-kit.ts`, `run/handoff-mounts.test.tsx` and `api/schema.test.ts`. Those that parse
   the fixture need no edit.

## Check before reporting

```bash
cd web && node_modules/.bin/tsc -b --noEmit
cd web && node_modules/.bin/oxlint --deny-warnings
cd web && node_modules/.bin/oxfmt
cd web && node_modules/.bin/vitest run src/plan/chat src/plan/api src/plan/header src/plan/help src/plan/run src/plan/files
```

Tests that read `pressure-options.json` or `pressure-run.json` pass once W2's fixture edits are in the tree.

## Report

Files changed, tests added, each place outside your files that reads the step state or says Codex is required, and
what you could not verify in a browser.
