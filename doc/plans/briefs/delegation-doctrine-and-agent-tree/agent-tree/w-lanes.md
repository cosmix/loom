# W: web schema, fixtures and token lanes

Stage `agent-tree`, worker W (`loom-software-engineer`). First read
`doc/plans/briefs/delegation-doctrine-and-agent-tree/agent-tree/common.md` in full, then this brief.

Goal: the dashboard knows which agent spawned which. `agentFlowSchema` accepts `parent`, the fixtures
carry it, and the stage token lanes draw a lead's members as lanes indented under the lead, with a
`team of N` note on the lead. The Rust side (R1) publishes `flow.agents` already in tree pre-order, so
the web side never reorders. Make every case of `web/src/components/stage-token-tree.contracts.test.tsx`
pass; never edit that file (it is written before you start). Before any UI edit load the
`loom-frontend-design` skill: `Skill(skill="loom-skills", args="loom-frontend-design")`.

## Files you own

- `web/src/api/token-schema.ts`
- `web/src/api/fixtures/snapshot.json` and `web/src/api/fixtures/plan-stats-snapshot.json` (the only
  fixtures holding agent rows; `statistics.json`, `statuses.json` and `config.json` hold none)
- `web/src/components/stage-token-lanes.tsx`, `web/src/components/stage-tokens.tsx`,
  `web/src/lib/tokens.ts`
- their tests: `web/src/components/stage-tokens.test.tsx`, `web/src/lib/tokens.test.ts`, and the new
  `web/src/components/stage-token-lanes.test.tsx` and `web/src/lib/agent-teams.test.ts`
- the other test files that build `AgentFlow` literals: `web/src/lib/codex-jobs.test.ts` (one literal,
  line 17). Every other test reads the JSON fixture (`stage-token-jobs.test.tsx`, `node-tokens.test.tsx`,
  `model-history.test.ts`, ...) and needs no edit once the fixtures carry `parent`.

## Steps

1. **Schema** (`web/src/api/token-schema.ts:11-26`, `agentFlowSchema`, `.strict()`). Add
   `parent: z.string().nullable(),` after `agent_type` with a comment: the id of the agent that spawned
   this one, `null` for a main session, a codex job or a subagent the main session spawned. The row
   without the key must fail to parse, as with every other key. `AgentFlow` is inferred (line 112).
2. **Fixtures.** In both JSON files each of the three agent rows (`snapshot.json:559, 591, 624`, the
   `"agent_type"` lines; the plan-stats file has the same line numbers) gains `"parent": null,` right
   after its `"agent_type"` line, same indentation. Both files are compared with Rust serde output
   (`commands::status::web::model::tests::fixture_matches_serde_output` and
   `plan_stats_fixture_matches_serde_output`), and R1 adds `parent: None` to the Rust builder, so the
   three rows stay `null`; do not invent a parent in a fixture. Tests that need a parent set it in
   their own mutation.
3. **Literals.** `web/src/lib/tokens.test.ts` (`main`, `subagent`, `codex`, lines 29-63) and
   `web/src/lib/codex-jobs.test.ts` (`agent`, line 17) gain `parent: null`.
4. **Team helper** in `web/src/lib/tokens.ts` (237 lines; exports `fresh`, `agentLabel`, `stageFlow`).
   Add `export interface Team { members: number; fresh: number }` and
   `export function agentTeams(agents: readonly AgentFlow[]): Map<string, Team>`: for each agent whose
   `parent` is the id of another agent in the same list, count one member under that id and add
   `fresh(agent.total)`. Direct members only: a parent is at most one level above a member in
   practice (depth-2 parents are depth 1), so the web counts direct members while `loom usage`
   counts indirect ones too. A `parent` naming an id not in the list counts for nobody.
   Do not change `agentLabel`.
5. **Rows** (`web/src/components/stage-tokens.tsx:151-158`, in `StageTokens`: `rows = flow.agents.map(
   (agent, index) => ({ agent, series: lanes[index], job: matched.get(agent.id) }))`). Keep the map over
   `flow.agents` in its given order: `lanes[index]` and `matchCodexJobs` are index-aligned with it.
   Move the row building out of `StageTokens` into a helper in the same file (for example
   `laneRows(flow, lanes, matched)`), so the component stays within 50 lines. The helper calls
   `const teams = agentTeams(flow.agents)` and sets per row `team: teams.get(agent.id)` and
   `parent`: the agent's `parent` when it is the id of an agent of this stage, else `null`. A
   dangling `parent` renders as an ordinary top-level lane.
6. **Lane model** (`web/src/components/stage-token-lanes.tsx:13-18`, `interface LaneRow`). Add
   `parent: string | null` and `team?: Team`. Import `Team` from `@/lib/tokens`.
7. **Pinned DOM** (`Lane`, lines 78-109). The `<li data-testid="token-lane">` gets
   `data-agent-id={agent.id}` on every lane, and `data-parent={parent}` only when `parent` is not
   `null`. Every `<li data-testid="earlier-agent">` in `EarlierAgents` gets `data-agent-id={agent.id}`
   too: the frozen contract reads it after clicking the fold toggle. A lead's lane holds one element `data-testid="lane-team"` whose text is exactly
   `team of N` (use a template string, `` `team of ${team.members}` ``), only when `team` exists
   (N at least 1; the web cannot know a lead with no members, so draws nothing for it). Put it in
   `LaneIdentity` (line 44) in the first flex row, after the label and the `codex` chip, as
   `<span data-testid="lane-team" title={...} className="shrink-0 whitespace-nowrap text-[11px] text-muted-foreground">`; the
   `title` states the team's fresh total, for example `` `${compactTokens(team.fresh)} fresh tokens in
   the team` ``. `LaneIdentity` takes an optional `team` prop; `EarlierAgents` does not pass it.
8. **Indent.** A member lane (`parent !== null`) adds `ml-2 border-l border-hairline pl-3` to the `li`
   class, the same border idiom as the fold's list (`stage-token-lanes.tsx:161`); the grid classes stay.
   Keep the dashboard's tokens: `border-hairline`, `text-muted-foreground`, `font-mono tabular-nums`
   for numbers. No new colours, no new component, no animation.
9. **Fold rule** (`TokenLanes`, lines 181-206: `earlier = rows.filter(isIdleRow)`, lanes
   `rows.filter((row) => !isIdleRow(row))`). New rule: a row is shown when it is not idle, or when it is
   some shown member's `parent`. Compute once the set of `parent` values over the rows that are not
   idle; `shown = (row) => !isIdleRow(row) || liveParents.has(row.agent.id)`; lanes are `rows.filter(shown)`
   and `earlier = rows.filter((row) => !shown(row))`. An idle member of a shown lead still goes to the
   fold (an idle row costs no lane); the fold's items stay flat and unchanged. The rule looks one level up only, on the assumption that
   a parent is at most one level above a member in practice; a dangling `parent` is no row's
   parent, so that member is an ordinary top-level lane. Update the doc comment
   of `isIdleRow`/`EarlierAgents` to say a lead with a visible member is not folded.
10. **Tests.** `web/src/components/stage-tokens.test.tsx` is at 282 lines and `web/src/lib/tokens.test.ts`
    at 365: put the lane tests in a new `web/src/components/stage-token-lanes.test.tsx` and the
    team-helper tests in a new `web/src/lib/agent-teams.test.ts`. Copy the mount helper of
    `stage-tokens.test.tsx`, `renderTokens(stageId, mutate?, open = true)` (line 13), where `mutate`
    edits a `structuredClone` of `snapshot.json` before `snapshotSchema.parse`. Add, each under 50 lines: a member lane carries
    `data-parent` and the indent classes, a top-level lane has neither; the lead shows `team of 2` with
    the total in `title` and a lead without members shows no `lane-team`; an idle lead stays among the
    lanes while a member is visible, and folds when no member is; an unknown `parent` draws as a
    plain lane. `agent-teams.test.ts`: `agentTeams` counts direct members, ignores an unknown parent, sums
    fresh tokens. Do not duplicate cases the frozen contract file already covers: read it first.

## Traps

- Tests mutate the cloned fixture typed `typeof fixtureJson`. The fixture rows gain `"parent": null`,
  which types the key as `null` in `typeof fixtureJson`, so `agent.parent = "a1"` fails `tsc`. The
  frozen contract builds its added agents through a cast, and your own tests must too: use
  `Object.assign(agent, { parent: "a1" })` or a cast; do not widen the JSON fixture.
- `flow.agents` order is the Rust pre-order; sorting or grouping it in the web breaks the index
  alignment of `lanes` and `job`. Do not reorder.
- `rows.filter(...)` for lanes and fold both keep the incoming order; a member must stay directly after
  its lead.
- `token-lane` counts in existing tests (3 for the fixture) rely on all-null parents: no lead, no
  indent, no `lane-team` appears for the fixture. Lane text assertions such as
  `not.toMatch(/\b(live|idle)\b/)` and `textContent.includes("codex")` must keep holding: `team of N`
  contains neither word.
- `web/dist` is committed and `loom/tests/web_bundle_fresh.rs` hashes `web/` inputs (fixture JSON
  counts, `*.test.*` does not). Your edits make that test fail until the bundle is rebuilt. Do not run
  `bun run build`: a concurrent stage also changes web sources, so nobody in this stage rebuilds
  `web/dist`. The integration-verify stage rebuilds it once on the merged tree.
- Use `bun`/`bunx` tooling only, never `npm`. Never edit `web/package.json` by hand.

## Checks you may run

Run from `web/`. Never the whole suite. The route tests and the two contract files read the same
fixture, so also run
`cd web && node_modules/.bin/vitest run src/routes src/token-flow.contracts.test.tsx src/token-insights.contracts.test.tsx`.

```bash
cd web && node_modules/.bin/vitest run src/components/stage-tokens.test.tsx src/components/stage-token-lanes.test.tsx src/lib/agent-teams.test.ts src/components/stage-token-jobs.test.tsx src/components/stage-token-tree.contracts.test.tsx src/lib/tokens.test.ts src/lib/codex-jobs.test.ts src/lib/model-history.test.ts src/components/graph/node-tokens.test.tsx src/components/token-flow-panel.test.tsx src/components/token-models.test.tsx src/token-flow.contracts.test.tsx src/token-insights.contracts.test.tsx src/api
cd web && node_modules/.bin/tsc -b --noEmit
cd web && node_modules/.bin/oxlint --deny-warnings
cd web && node_modules/.bin/oxfmt --check src/api/token-schema.ts src/components/stage-token-lanes.tsx src/components/stage-tokens.tsx src/lib/tokens.ts src/components/stage-tokens.test.tsx src/components/stage-token-lanes.test.tsx src/lib/tokens.test.ts src/lib/agent-teams.test.ts src/lib/codex-jobs.test.ts
```

Once R1 reports its Rust edits done, this confirms the two JSON fixtures against serde output (skip and
say so if R1 is not done):

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::model::tests::
```

## Report

List files changed, the checks run with results, the contract cases that pass, and anything unresolved.
State that `web_bundle_fresh` fails until integration-verify rebuilds `web/dist`.
