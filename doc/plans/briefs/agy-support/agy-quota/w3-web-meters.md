# w3-web-meters: agy in the web quota meters, the web fixtures, the bundle and the README

Tier: sonnet (`loom-software-engineer`). Read doc/plans/briefs/agy-support/common.md first; this
brief repeats nothing it says. You are a leaf worker: spawn no subagents, run no git, edit only the
files you own. Load `loom-typescript`, `loom-react` and `loom-frontend-design` (through
`/loom-skills`) before starting. Record mistakes, decisions and surprises with `loom memory note` /
`loom memory decision` at once; never edit doc/loom/knowledge and never use Claude Code
auto-memory.

## Goal

The dashboard and planner footers show an agy meter group when the status wire carries a
`quota.agy` reading, and nothing for agy when it does not. The token wire accepts a `quota_left`
entry for agy. The web fixtures carry an agy reading, the Rust fixture test agrees with them, the
committed bundle is rebuilt, and the README names agy where quota is documented.

## Files you own

- `web/src/api/schema.ts`, `web/src/api/token-schema.ts`, `web/src/api/schema.test.ts`
- `web/src/lib/quota.ts`, `web/src/lib/quota.test.ts`
- `web/src/components/quota-meters.tsx`, `web/src/components/quota-meters.test.tsx`
- `web/src/api/fixtures/snapshot.json`, `web/src/api/fixtures/plan-stats-snapshot.json` (the
  `status.quota` block only)
- `loom/src/commands/status/web/model_tests.rs` (`fixture_status`, the `quota` literal at `:75` only)
- `web/src/plan/help/topics.ts`, `web/src/plan/help/topics.test.tsx` (one tip and its assertion, step 3b)
- `web/dist/**` (rebuilt, never edited by hand)
- `README.md` (the four quota sentences named below only)

Read-only (frozen contract, written before you start):
`web/src/components/quota-meters-agy.contract.test.tsx`.

From w1-quota-core: `QuotaSnapshot` gains `#[serde(default, skip_serializing_if =
"Option::is_none")] pub agy: Option<ProviderQuota>` and `QuotaProvider` gains `Agy` (wire "agy").
`fixture_matches_serde_output` (`model_tests.rs:151`) compiles only after w1's field exists; it
passes once your fixture and your literal agree.

## Design brief (shared verbatim with w2-budget-and-tui)

agy is a third quota provider. It is drawn with the same marks as Claude and Codex, after them,
and only when a reading exists: a machine without agy sees exactly the quota line and meters it
sees today, and agy never gets a "no reading" placeholder. Keep the existing design language. In
the TUI (`loom/src/commands/status/ui/tui/ledger/quota.rs`): the provider name in
`Theme::header()`, `Theme::dimmed()` for separators, labels and countdowns, the `━` and `╌` bar
glyphs, the " │ " group separator, the layout tiers (`QUOTA_FULL_WIDTH` 120, `MEDIUM_WIDTH` 90)
and the fallback order of `fitting_meters`, all unchanged. In the web
(`web/src/components/quota-meters.tsx`, `web/src/components/quota-meters.css`): the
`ProviderGroup` markup, the `eyebrow` provider label, the tone from `quotaHealth`, and the
container breakpoints at 1100, 680 and 400 px, all unchanged. The provider reads "agy" where the
others read "claude" and "codex", and "Agy" where they read "Claude" and "Codex". No new colour,
glyph, component, breakpoint or dependency. With three readings the TUI line at 120 columns falls
back to the layout without bars (countdowns kept), and at 90 columns to percentages only; that is
accepted and pinned. Reference screens: the TUI quota line of `loom status --live` at 120, 90 and
64 columns, and the web dashboard footer at 1280, 768 and 360 px.

## 1. Schemas

- `web/src/api/schema.ts:235-238`: `quotaSnapshotSchema` gains
  `agy: providerQuotaSchema.nullable().optional()`. The object is not strict, so today an `agy` key
  is silently stripped: that is the failure the contract catches.
- `web/src/api/token-schema.ts:74`: `provider: z.enum(["claude", "codex", "agy"])`. The token block
  is strict, and a frame whose only defect sits under `tokens` drops the whole token block, so a
  missing enum value would hide every token figure once agy reports a five-hour window.

## 2. Meters

- `web/src/lib/quota.ts`: `ProviderName = "claude" | "codex" | "agy"`; `PROVIDERS` (`:66-69`) entries
  gain `ghost: boolean` (claude and codex `true`, then `{ name: "agy", label: "Agy", ghost: false }`);
  fix the doc comment ("Both providers").
- `web/src/components/quota-meters.tsx:56-69`: read `snapshot[name] ?? null` (the key is optional);
  a null reading draws `GhostProviderGroup` when `ghost` is true and nothing otherwise. Nothing else
  in the component changes; the label, tone, gauge and aria text already derive from the provider.
- `help-session-demo.tsx:62` keeps its clock from claude and codex: the fixture's agy reading is
  older than claude's, so leave the file alone.

## 3. Fixtures and the Rust fixture test

Add the same reading to `status.quota` of `snapshot.json` (`:448-478`) and
`plan-stats-snapshot.json` (`:448`), after `codex`:

```json
"agy": {
  "observed_at": 1788523140,
  "windows": [
    { "kind": "five-hour", "used_percent": 22.0, "resets_at": 1788535800 },
    { "kind": "seven-day", "used_percent": 54.0, "resets_at": 1788998400 }
  ],
  "plan": null,
  "error": null
}
```

Format it like the blocks around it (one key per line, as the file does). In `model_tests.rs`,
`fixture_status` gets `agy: Some(ProviderQuota { .. })` with the same values (pattern: the claude
reading at `:76-92`). `model_tests_plan_stats.rs` builds its snapshot from `fixture_status`
(`:149`), which is why `plan-stats-snapshot.json` changes too. Leave `summary-panel.json`,
`statuses.json` and `statistics.json` unchanged: their writers serialize no agy key.

## 4. Tests

- `quota-meters.test.tsx` "renders both providers" (`:70-85`) now sees three groups from the
  fixture: rename it, expect 6 images and still one "—", and assert the agy gauge
  `agy 5h window 22% used, resets in 3h30m`. The ghost tests (`:87-103`) pass literals without
  `agy`; keep them, they prove no agy ghost.
- Add: an agy reading with an error shows the error text; a stale agy reading shows its age.
- `schema.test.ts`: a status frame whose `quota` has no `agy` key parses with `agy` undefined; a
  `quota_left` entry with provider "agy" parses.
- Run every web test that reads the fixture's quota and fix what the third group changes there (no
  others are expected): `src/routes/shell.test.tsx`, `src/components/help-dialog.test.tsx`,
  `src/plan/shell-footer.contracts.test.tsx`, `src/plan/summaries/contracts.test.tsx`.

The three-width check of the footer (1280, 768 and 360 px) is the operator's step 25 of the plan;
no worker or reviewer runs it. The tests above and the unchanged breakpoints in the design brief
are your proof.

## 3b. Help tip

In `web/src/plan/help/topics.ts` (the "around" topic's tips) replace

```text
The footer shows the Claude and Codex limits side by side; Settings > Summaries shows the rebuild statistics.
```

with

```text
The footer shows the Claude and Codex limits side by side, with a third group for agy once it has a reading; Settings > Summaries shows the rebuild statistics.
```

In `web/src/plan/help/topics.test.tsx` (the test "states the current planner behavior in the
notes, tips and intros") keep `expect(aroundTips).toContain("Claude and Codex limits");` and add
`expect(aroundTips).toContain("third group for agy");` after it.

## 5. README

Anchor by text; an earlier stage of this plan edits README.md too.

- Feature tour bullet "See Claude and Codex quota bars with reset countdowns wherever the ledger
  renders." becomes "See Claude, Codex and Agy quota bars ...".
- `loom status --live` paragraph: "When Claude or Codex quota data is available, a footer line ..."
  names agy as well.
- Web Dashboard paragraph "A daemon poller checks Claude and Codex quota roughly every 180 seconds;
  ..." becomes "A daemon poller checks Claude, Codex and Agy quota roughly every 180 seconds
  (agy only once `loom agy login` has signed it in); ..." and says an agy meter appears only when agy
  has a reading.
- The sentence about the stage signal's `## Model Budget` section (in the delegation paragraph of
  "Cost control by construction") gains: when agy is under pressure, straightforward pieces go to
  codex where licensed, else to the matching Claude tier; when Claude or Codex is under pressure and
  agy has room, the routing line is one decision over the licensed lanes (codex or agy when Claude
  is pressed, agy or the Claude tier when Codex is pressed), never an instruction to codex plus a
  second one to agy. Say no lane comes first.

## 6. Bundle

After the last source edit under `web/src` (fixtures included) run `cd web && bun run build` and
leave the rebuilt web/dist in the tree for the main agent to commit, then
`cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh`. If anything under `web/src`
changes after that, build again. The stage gate itself builds into a temporary directory and
diffs it against web/dist; it never writes the bundle.

## Traps

- doc/loom/knowledge/mistakes/plan-authoring.md, "Web stages left the embedded bundle stale" and
  "A plan rebuilt its bundle after the final review round".
- doc/loom/knowledge/mistakes/verification-v2-delivery.md, "A Source Edit After the Dist Build
  Fails the Dist-Diff Criterion".
- doc/loom/knowledge/mistakes/plan-authoring.md, "A Wire-Type Change Breaks Parity Tests Across
  the Rust/Web Boundary": the fixture, `fixture_status` and the schema move together.
- doc/loom/knowledge/mistakes/web-dashboard-server.md, "`SessionType::Contract` Reached The Wire
  Before `schema.ts` Knew About It": the strict token schema needs the "agy" enum value.
- doc/loom/knowledge/mistakes/verification-v2-delivery.md, "A Required Field on a Shared
  TypeScript Type Needs Every Constructing Test Updated, and Vitest Does Not Check It": keep `agy`
  optional in the type, and run `bun run typecheck`, which vitest does not.
- doc/loom/knowledge/mistakes/web-dashboard-server.md, "Help illustrations must match production
  UI": the help scene renders the production meters from the same fixture, so it shows agy too.
- doc/loom/knowledge/mistakes/web-dashboard-server.md, "Testing Library role options differ from
  Playwright": query gauges by their full accessible name.

## Checks

```bash
cd web && bun run typecheck && bun run lint && bun run format:check
cd web && bun run test src/components/quota-meters.test.tsx src/components/quota-meters-agy.contract.test.tsx src/api/schema.test.ts src/lib/quota.test.ts src/routes/shell.test.tsx src/components/help-dialog.test.tsx src/plan/shell-footer.contracts.test.tsx src/plan/summaries/contracts.test.tsx src/plan/help/topics.test.tsx src/api/plan-stats-fixture.test.ts src/lib/tokens.test.ts src/token-flow.contracts.test.tsx
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::model
cd web && bun run build
cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh
```

Never run the full suite. Report: files changed, each check with its result, anything unresolved.
