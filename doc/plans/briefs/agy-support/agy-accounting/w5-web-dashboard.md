# agy-accounting w5: web dashboard and statistics

Read doc/plans/briefs/agy-support/common.md first. This brief repeats nothing from it.
Load the loom-frontend-design skill before starting (this is UI work).

## Goal

The web dashboard parses the agy wire values and shows agy under its own provider: the
agent kind, the lane "agy", the agy working column, the job provider, a queued job
phase, an agy mark, and agy in every lane filter, label and series of the token views and
the statistics page. Rebuild web/dist at the end.

## Files you own

web/src/api/token-schema.ts, schema.ts, statistics.ts, schema.test.ts,
plan-stats-fixture.test.ts, statistics.test.ts, working-schema.test.ts (under web/src/api/);
web/src/lib/tokens.ts, tokens.test.ts, codex-jobs.ts, codex-jobs.test.ts,
agents-working.ts, agents-working.test.ts; web/src/components/agents-panel.test.tsx; web/src/lib/statistics/params.ts,
params.test.ts, view.ts, tokens.ts, effort.ts, concurrency.ts, concurrency.test.ts,
test-data.ts; web/src/components/provider-mark.tsx, stage-token-lanes.tsx,
stage-token-lanes.css, stage-token-lanes.test.tsx, stage-tokens.tsx, stage-tokens.test.tsx,
stage-token-jobs.test.tsx; web/src/components/statistics/selection-line.tsx,
selection-line.test.tsx, controls.tsx, controls.test.tsx, model-effort.tsx,
model-effort.test.tsx, agents-math.ts, agents-math.test.ts, agents-working.tsx,
agents-working.test.tsx, statistics-insights.css; web/src/components/plan-overview/
models-table.tsx, sample-record.ts, plan-stats-schema.test.ts,
plan-overview.contract.test.tsx; web/src/index.css; web/dist/**.

Read-only: everything else. The JSON fixtures under web/src/api/fixtures/ belong to w2.
Frozen contracts (never edit): web/src/components/agy-token-lane.contract.test.tsx,
web/src/lib/statistics/agy-lane.contract.test.ts,
web/src/components/unmatched-codex-job.contract.test.tsx,
web/src/lib/statistics/statistics.contract.test.ts,
web/src/components/stage-token-tree.contracts.test.tsx. The one older contract you edit is
web/src/components/plan-overview/plan-overview.contract.test.tsx: its record's
schema_version 1 becomes 2 (:28), nothing else.

## Pinned interfaces (wire, from the Rust side)

- AgentFlow.kind: "main" | "subagent" | "codex" | "agy". Agent id of an agy lane:
  "agy-<first characters of the session id>".
- Lane strings: "claude" | "codex" | "agy" (plan model rows, statistics models).
- Working columns: main, subagent, codex, agy (equal lengths) in status.tokens.plan.working,
  the plan-stats record's working and the statistics WorkingCells.
- codex_jobs entries gain provider "codex" | "agy" (first key); phase includes "queued"
  (Rust Phase::Queued serializes it; the web enum lacks it today, a parse failure that
  hides the whole token block for a stage with a queued job).
- The plan-stats record schema_version is 2; the global statistics wire stays 1.
- Fixtures (w2): snapshot.json and plan-stats-snapshot.json gain provider "codex" on both
  jobs of stage server and an all-zero agy working column; plan-stats-snapshot.json's
  plan_stats moves to schema_version 2 with an all-zero agy column; statistics.json's
  working cells gain all-zero agy arrays. No fixture gains an agy agent, job or model:
  tests that need one clone the fixture and add it, as
  web/src/components/unmatched-codex-job.contract.test.tsx:13-24 does.

## Design brief

This text is identical in the w4 and w5 briefs. Keep the existing design language; add no
component, no dependency and no new colour token.

- agy is a third vendor beside Claude and OpenAI. Web: its mark is a capital letter A drawn
  as one path on the 24-unit grid in the current text colour, at the size and with the
  title pattern of the two marks in web/src/components/provider-mark.tsx, named "Agy" for
  screen readers and on hover. Path data:
  M10.2 2h3.6l7.4 20h-3.9l-1.7-4.9H8.4L6.7 22H2.8L10.2 2Zm-.7 11.9h5l-2.5-7.3-2.5 7.3Z
- Web lanes: an agy lane and an agy job row sit in the same well as Codex rows
  (web/src/components/stage-token-lanes.css:15-44); a run of adjacent rows joins into one
  well only within one provider, so an agy row next to a Codex row starts its own well.
- Wording: lowercase "agy" where Codex reads "codex" (the chip after a web lane or job
  label, the web fallback label "agy job", the TUI labels "agy docs-pass"); capitalised
  "Agy" where Codex reads "Codex" (lane names, filters, legends: "Agy", "Agy only", "Agy
  workers"). An agy job without a session reads "no session"; one
  whose session has no lane yet reads "awaiting usage". Codex wording stays as it is.
- Colour: in the agents-working series agy takes slot 2 (--series-2, the free slot in
  web/src/index.css:80-85 and :162-167); the statistics kind chip .st-kind-agy uses
  var(--series-2) the way .st-kind-codex uses its slot colour
  (web/src/components/statistics/statistics-insights.css:8-22). TUI: agy model text is
  Theme::dimmed().fg(Color::Cyan) where Codex uses Theme::dimmed().fg(Color::Magenta).
- A queued job reads "queued" in the dimmed tone in both views.
- The check of the stage dialog's Tokens section and the statistics page at 360, 768 and 1280 px,
  light and dark, with an agy lane next to a Codex lane, is the operator's step 25 of the plan;
  no worker or reviewer runs it.

## Tasks

1. token-schema.ts: export laneSchema = z.enum(["claude", "codex", "agy"]) and type Lane;
   the agentFlow kind enum (:14) gains "agy"; workingSchema (:50-52) and
   workingArchiveSchema (:55-63) gain agy (keep their equal-length rules covering it);
   CODEX_PHASES (:91) gains "queued" first; codexJobSchema (:97-111) gains provider:
   z.enum(["codex", "agy"]). schema.ts: the plan model lane (:270) uses laneSchema and the
   plan-stats schema_version literal (:277) is 2; schema.ts is at 396 lines and must not
   pass 400. statistics.ts: workingCellsSchema (:45-57) gains agy in the object and the
   refine; its schema_version literal (:96) stays 1.
2. One lane type: replace the repeated "claude" | "codex" unions with Lane from
   token-schema.ts in lib/statistics/params.ts (:6 becomes "all" | Lane, LANES at :60
   gains "agy"), view.ts (:135), tokens.ts (:69), effort.ts (:14), test-data.ts (:57).
3. Exhaustive maps where a ternary or a two-entry table would mislabel a third lane (a
   Record<Lane, ...> so the type checker refuses a missing entry):
   components/statistics/selection-line.tsx:166 (today any lane but claude reads "Codex
   only"), controls.tsx LANES (:36-40), model-effort.tsx LANE_NAMES and LANE_KINDS
   (:11-13; the agy kind is "agy"), plan-overview/models-table.tsx LANE_LABEL (:9),
   components/statistics/agents-math.ts AGENT_KINDS (:14-19, "Agy workers", one "agy",
   many "agy"), lib/agents-working.ts AGENT_KINDS (:10-14, slot 2) and its column
   destructuring (:38-65).
4. lib/statistics/concurrency.ts: AgentSplit (:13-20) gains agy; the lane multipliers at
   :188-189 become one per kind from the lane (claude lane: main and subagent; codex lane:
   codex; agy lane: agy; all: every kind) — today a lane other than codex counts the
   Claude agents, so lane agy would count them; Slots (:133-166) gains the agy column;
   IDLE and the per-slot sums (:265-286, sums of 3 become 4). test-data.ts digest (:85-101)
   gains an agy column argument defaulting to zeros.
5. lib/tokens.ts: Provider = "claude" | "openai" | "agy" (:16); laneProvider (:18-20) maps
   codex to openai, agy to agy, the rest to claude; agentLabel (:119-123) gives an agy
   agent its unit_id or "agy job". provider-mark.tsx: the agy mark per the design brief
   (adjust the header comment: the agy mark is drawn here, not from simple-icons).
6. lib/codex-jobs.ts: threadPrefix (:8-12) returns the prefix for codex ("codex-") and agy
   ("agy-") agents; matchCodexJobs (:18-36) only joins an agent to a job whose provider
   is the agent's (codex agent with provider codex, agy agent with provider agy); jobStatus
   (:58-79) returns { text: "queued", tone: "dimmed" } for phase queued with no outcome.
7. stage-token-lanes.tsx: the lane chip (:130-135, :155) names the provider ("codex" or
   "agy") for native lanes; UnmatchedJob (:236-250) takes its provider from the job
   (data-provider and Identity: openai for codex, agy for agy), its chip from the job's
   provider, and its detail text "no session" / "awaiting usage" for agy, keeping "no
   thread" / "awaiting rollout" for Codex. stage-token-lanes.css: the well rules
   (:15-44) cover data-provider "agy" too, and the joining rules join only rows of the
   same provider. statistics-insights.css: .st-kind-agy as the design brief says.
7b. agents-panel.test.tsx: every working literal passed to renderWorking gains an agy column
   (`agy: series({})`; the working schema is strict, so a literal without it fails to parse).
   The agents-working.ts AGENT_KINDS entry is { key: "agy", label: "Agy", singular: "Agy
   worker", slot: 2 }, mirroring Codex ("Codex", "Codex worker"); countText adds the s, so the
   summary reads "0 Agy workers", "1 Agy worker", "2 Agy workers". The test file replaces the
   fixture's whole working object before parsing (renderWorking, :18), so regenerating the
   JSON fixture cannot fix it. Re-derive the assertions for four kinds:
   - the `working` constant (:34-38) gains `agy: series({})`; "shows the agents working now
     with the split by kind" keeps 5 and gains the fourth split item
     `split.getByText("Agy").parentElement?.textContent` equal to "Agy0";
   - "mutes a kind at zero" also checks items[3] carries text-muted-foreground, and the
     "Agy" item of a nonzero run does not;
   - "exposes the counts, the peak and when it was" reads "5 agents working now: 1 stage
     session, 3 subagents, 1 Codex worker, 0 Agy workers. Peak in the last 30 minutes: 5, now."
     with the rect count unchanged (2 + 1 + 3);
   - every other inline renderWorking literal (:53, :75, :81, :91) gains `agy: series({})`;
     the two calls that pass `working` (:41, :63, :103) need nothing more.
   New test `counts agy workers beside the other kinds`: working = { main: series({ 20: 1, 58:
   1, 59: 1 }), subagent: series({ 20: 3, 59: 3 }), codex: series({ 59: 1 }), agy: series({ 40:
   4, 59: 2 }) }. Asserts: the big count is 7; the "Agy" split item reads "Agy2" and is not
   muted; the chart's aria-label is "7 agents working now: 1 stage session, 3 subagents, 1 Codex
   worker, 2 Agy workers. Peak in the last 30 minutes: 7, now."; the peak line is "Peak 7 ·
   now" (the agy-only bucket at index 40 holds 4 and stays below it); the svg holds 8 rects, two
   of them `rect[data-kind="agy"]` with data-count "4" and "2" and fill "var(--series-2)", and
   the title of the last bar contains "2 Agy workers". Wrong behaviour rejected: a panel whose
   total, summary or bars ignore the agy column, or whose agy segment takes another kind's slot.
   Also `a lone agy worker stays visible beside many subagents`: subagent series({ 59: 40 }),
   agy series({ 59: 1 }); the agy rect's height is at least 2, as the Codex test "keeps a lone worker beside many subagents visible" (:89) asserts.
   agents-panel.tsx iterates AGENT_KINDS and holds no closed kind list, so it needs no edit
   unless reading it shows one; lib/agents-working.ts workingBars, workingNow's fallback and
   stackSegments are the closed lists that change.
8. Tests: token-schema and schema tests accept "agy" in kind, lane, provider and the
   working columns and reject "gemini"; a queued job parses; plan-stats-schema.test.ts
   (:38-48) pins version 2 and rejects 1; codex-jobs.test.ts covers the provider join both
   ways and the queued chip; stage-token-lanes and stage-tokens tests render a cloned
   fixture with an agy agent and jobs; concurrency.test.ts covers lane agy and lane
   claude excluding agy; test-data.ts withWorking gains agy as its last optional parameter
   (`agy: number[] = main.map(() => 0)`, after codex), and the new tests pass it; selection-line, controls, model-effort, agents-math and
   agents-working tests show "Agy". Existing Codex text stays as it is.
9. sample-record.ts (:13) schema_version 2.
10. Format only with web/node_modules/.bin/oxfmt <paths>, never prettier or eslint. Then
    cd web && bun run build and confirm git status --short web/dist shows the rebuilt
    bundle. Leave it in the tree for the main agent to commit; the stage gate builds into a
    temporary directory and diffs it against web/dist, and never writes the bundle.

## Traps

- doc/loom/knowledge/mistakes/web-dashboard.md: "web/src fixes committed without
  rebuilding web/dist"; "Web checks run with guessed tools instead of the documented
  ones" and "A Worker Brief Without the Formatter Name Got Prettier Again" (oxfmt only);
  "Tokens panel absent with no error when a fixture's token block is invalid" (a strict
  schema that refuses one value hides the whole block: validate a cloned fixture against
  token-schema.ts when a panel goes missing); "Probing for a dashboard by running the
  server command"; "Visual work delegated without the design skill or a design brief".
- doc/loom/knowledge/architecture/global-statistics.md, "Agents Working Series": the
  schema gives working and skipped.working defaults because the frozen
  statistics.contract.test.ts builds plans without them; keep that.
- doc/loom/knowledge/concerns/codex-accounting-followups.md, "Proposed Checks From the
  Codex Accounting Plan": the bundle rebuild rewrites tracked web/dist; do it once, last.

## Commands

```bash
cd web && bun run typecheck
cd web && bun run lint
cd web && bun run format:check
cd web && bun run test <touched test files, the two agy contract files, the acceptance list>
cd web && bun run build
```

Never the whole web suite. Record mistakes and decisions with loom memory note / loom
memory decision; never edit doc/loom/knowledge.

## Report

Files changed; tests added, each with the wrong behaviour it rejects; each command's
result; whether web/dist changed; any web test
outside your files that the fixture or schema change broke.
