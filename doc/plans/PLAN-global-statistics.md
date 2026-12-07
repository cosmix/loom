# Plan: Global statistics page in the dashboard

Implements: none

## Overview

The run dashboard (`loom status --web`) gains a third view, **Statistics**, beside graph and ledger. It reads what loom already keeps under the loom user directory for every project on the machine: the archive of finished plans, the quota history and the planner's summary cost ledger. One request returns that dataset, and the browser computes every figure from it, so every control updates the whole page at once without a round trip.

The page is organised around a time selection. The operator picks a span of days (a preset, the handles of a range slider under any per-day metric chart, or a click on a bar or a day row), a set of weekdays and a set of hours (sliders under their own charts, or a click on a bar), plus projects, lane and measure. Every figure, chart and table then counts only the activity inside that selection, and a day-by-day table lists it. The dashboard's header does not change, apart from the third entry in its view switch.

The design is published as a canvas, <https://claude.ai/artifact/K1prW1MmsatGS2xXDDQ4LL>, and its two boards are kept beside the plan in `doc/plans/mockups/global-statistics/` (`Main.dc.html`, the interactive page, and `States.dc.html`, the first-run, failure and unpriced states). The shared contract every worker codes against is `doc/plans/briefs/global-statistics/common.md`.

## Goals

- An operator sees, for any days, weekdays, hours and projects: activity day by day, plans active, agent time and how parallel it ran, token use by model and by kind, cache hit, where stage time goes by phase, when the machine is busy, subscription headroom, planner upkeep, and every plan with its breakdown one click away.
- The dates can be narrowed from any per-day metric (the measure, agent time, plans active, friction, cache hit) by dragging the slider under its chart; the weekday and hour charts carry sliders of their own, and a calendar and a weekday-against-hour heat map show the same selection without being controls.
- Every figure follows the controls, and the controls live in the URL, so a view can be bookmarked and Back works.
- Cost is the operator's own: a rate card kept in the browser prices the figures. Loom ships no price table, as `loom usage` already decides.
- Finished plans record their project from now on, so the project filter has something to join on. Records archived before that appear as "Unlabelled".
- Non-goals: live figures for a running plan (the graph and ledger views have them), a server-side store or cache, a chart library, a statistics tab in the planner, a pricing table, backfilling the project of old records.

## What exists today (read before the stage)

| Fact | Where |
| --- | --- |
| The archive is `<loom user dir>/stats/plans/<plan_id>.json`, one `PlanStatsRecord` per finished plan, written once, mode 0600 | `loom/src/plan_stats/publish.rs`, `record.rs:22-69` |
| Nothing lists the archive: `archived()` reads one id and is private to `plan_stats` | `loom/src/plan_stats/publish.rs:101` |
| The record carries no project, cost, retry count or dispute count; retries and disputes exist only as `retry` and `adjudication` phase spans | `loom/src/plan_stats/record.rs`, `loom/src/models/stage/phases.rs:16-37` |
| A stage's extent must come from its phase spans, never `completed_at - started_at` | `doc/loom/knowledge/mistakes/plan-stats-phase-timing.md` |
| Quota history is per planning directory, `plan/<key>/quota/history/<provider>.jsonl`, but the readings are account-wide, so the same reading appears in several directories | `loom/src/quota/history.rs:77`, `loom/src/quota/history_store.rs:23` |
| The summary cost ledger is `plan/<key>/summary-cost.jsonl`; `read_log` takes `RuntimePaths`, not a path | `loom/src/planning/summary/cost.rs:130` |
| A planning directory's `lock` file holds a live server token | `loom/src/planning/runtime.rs:34-61` |
| The dashboard's routes are a hard-coded enum; any unlisted `/api/*` path is a 404; every non-API path serves the app shell | `loom/src/commands/status/web/connection.rs:21-33,147-164` |
| Viewing routes need no cookie even on a remote bind; `AccessPolicy::authenticated` is the ready check | `loom/src/web_server/access.rs:89`, `loom/src/commands/status/web/config_api/request.rs:123-134` |
| The user-config test redirect is per thread | `loom/src/user_config/redirect.rs:31` |
| Dashboard views are one `routes` child plus one `VIEWS` entry | `web/src/router.tsx`, `web/src/components/view-switch.tsx` |
| The plan-overview sections take a record as a plain prop | `web/src/components/plan-overview/plan-totals.tsx`, `plan-timeline.tsx`, `models-table.tsx` |
| `planStatsSchema` is strict, so a new record field needs the schema in the same change | `web/src/api/schema.ts:241-275` |
| There is no chart library; every chart is hand-written SVG or CSS | `web/package.json` |
| `web/dist` is committed and embedded; a `web/src` change needs a rebuild | `doc/loom/knowledge/architecture/web-dashboard.md`, section "Committed dist + build.rs embedding" |

Measured on one operator's machine while planning (shapes only, used to size the design): 10 archived plans holding 59 stages, 135 planning directories of which 5 hold real history, about 1,100 summary cost lines.

## Decisions

1. **The dashboard hosts the page.** It already owns the token and quota views, and a new view there is one route child and one switch entry. The planner would add a cookie gate and a hosted-mode access declaration for no gain.
2. **One payload, computed in the browser.** `GET /api/statistics` returns a compact digest of every archived plan (each stage's phase spans reduced to seconds per phase per hour), the merged quota series and the upkeep rows. At the cap of 1000 plans that is a few megabytes at most, and it makes every control instant. The server keeps no cache: the archive is small and read rarely. Revisit when an archive passes the cap in practice; the payload already says `truncated`.
3. **The full record is fetched on demand.** `GET /api/statistics/plans/<plan_id>` returns one `PlanStatsRecord`, and the plan breakdown renders the existing overview sections from it, timeline included.
4. **Statistics are not served to an unauthenticated remote reader.** They name every project and plan on the machine. On a loopback bind nothing changes; on a `--host` bind both routes need the dashboard cookie, unlike `/api/status`.
5. **Quota readings are merged before they are drawn.** Readings sharing a timestamp and window are one reading, then one point per hour is kept. Summing or concatenating the per-directory copies would overstate use.
6. **`PlanStatsRecord` gains an optional `project`.** It is the sanitised directory name the planning directories already use, so plans and upkeep rows join on one name. It is skipped when absent, so old records parse and existing fixtures do not change.
7. **Cost is opt-in and local.** Three measures: fresh tokens, weighted units (the existing `COST_WEIGHT`), and cost at the operator's rates. A model without a rate is left out of the total and named, never priced at zero.
8. **Time is local, the wire is UTC.** The server sends seconds per stage per UTC hour; the browser places each hour on the local day, weekday and hour. In a zone with a half-hour offset an hour is off by up to thirty minutes, which these views do not need to resolve.
9. **One implementation stage.** The Rust and web halves share no file, and the wire fixture is written and frozen by the contract session, so both halves build against the same bytes from the start. Neither half needs the other merged first.
10. **Tokens follow the hours.** The archive records tokens per stage, never per hour. A stage's tokens are spread over its hours in proportion to executing seconds, so a figure for a day or an hour range is an estimate and the page says so; a selection covering whole plans gives exact totals. Per-hour token records would need a change to what a run archives, which is outside this plan.
11. **The header is left alone.** The page's heading is an `<h2>` under the existing header, whose `<h1>` stays the plan name.

## Execution Diagram

```mermaid
graph LR
    global-statistics --> integration-verify
    integration-verify --> knowledge-distill
```

There is no knowledge-bootstrap stage: the tier-1 knowledge files already describe this codebase.

## Stages

### 1. Global statistics (`global-statistics`)

One stage, five parallel workers with disjoint files, briefs under `doc/plans/briefs/global-statistics/global-statistics/`:

| Worker | Builds |
| --- | --- |
| R1 | The archive scan, the record's `project`, the `global_stats` reader, the two dashboard routes and their tests |
| W1 | The strict wire schema, the client, URL parameters, the rate card store and the pure view model with its tests |
| W2 | The route, the view switch entry, the page shell, controls, KPI band, findings, usage chart, phase breakdown, model mix |
| W4 | The time selection card (calendar display, weekday and hour charts with sliders), the per-day metric rows with their range sliders, the day table |
| W3 | Weekday-against-hour heat map, quota headroom, plans table and plan breakdown, upkeep, coverage notes, rate card panel, page states |

All five start together: every interface they share is pinned in `common.md`. W1, W2 and W3 are the long workers, each expected near thirty minutes; none waits on another. The orchestrator rebuilds `web/dist` once after all five return.

Risk-checklist walk, and the contract covering each area that applies:

| Area | Applies because | Contract |
| --- | --- | --- |
| Untrusted input | Archive files and a plan id from the URL path; URL parameters in the browser | `corrupt-record-is-counted-not-fatal`, `plan-id-that-only-sanitises-is-refused`, `malformed-url-parameters-fall-back` |
| Filesystem paths and symlinks | The reader lists and opens files under the user directory | `symlinked-record-is-not-followed` |
| Process I/O volume and scale | Not a process or pipe; the plan cap is unit-tested by R1 | none |
| Configuration propagation | The rate card is a stored setting that must change figures | `unpriced-model-is-reported` |
| Lifecycle and concurrency | Read-only, no shared state | none |
| Reachability from the entry point | A new route and a new page | `get-api-statistics-serves-the-archive`, `statistics-route-renders-the-archive`, plus `reachable` and `wiring` |
| External data correctness | The page consumes the Rust payload | `wire-fixture-round-trips`, `wire-fixture-parses-strictly` |
| Check-then-use and rule scope | One account's readings stored per project; an open phase span; a window and its predecessor | `quota-readings-shared-by-two-projects-count-once`, `open-phase-span-ends-at-the-plan-end`, `span-is-split-at-the-hour-boundary`, `previous-window-is-the-one-before`, `weekday-and-hour-selection-counts-matching-hours`, `plan-active-on-two-days-is-in-both`, `model-keeps-its-colour-under-a-filter` |

### 2. Integration verification (`integration-verify`)

Full Rust and web suites with zero tolerance, the bundle rebuilt and compared, a logic probe over the view model and the reader, code review of security (the cookie rule, the no-follow reads, nothing from a `lock` file in any response), architecture and tests, and a functional pass: the built dashboard serves the page and both routes against a scratch user directory.

### 3. Knowledge distillation (`knowledge-distill`)

Records the statistics reader, the wire contract, the access rule and the page's view model in the knowledge base, corrects the quota history section that names only the per-repository path, and adds the view to the README's dashboard description.

## Environment inventory

| Need | State |
| --- | --- |
| `web/node_modules` for tsc, oxlint, oxfmt, vitest, vite | Provisioned by the `provision` entry |
| Cargo registry for a cold build in the session | `crates.io`, `index.crates.io`, `static.crates.io` allowed |
| npm registry in the session | `registry.npmjs.org` allowed; no new dependency is added |
| Loopback TCP for the dashboard socket tests | `allow_local_binding: true` for the session; the tests skip themselves where loopback is unavailable, and integration-verify runs them once in its session with skipping turned off |
| Pre-commit hook: `cargo fmt`, the maintainability test, rustdoc on changed doc comments | Each is an acceptance criterion of the stage |
| New dependencies, credentials, Unix sockets, host tools | None |

## Observed baseline

`loom plan verify --strict --dry-run` at the planning commit, under the stage confinement:

| Criterion | At base |
| --- | --- |
| Rust build, the module-filtered tests that exist today, the maintainability test, clippy, fmt, rustdoc | pass |
| Web typecheck, oxlint, oxfmt, the filtered vitest run | pass |
| Bundle comparison (`vite build` into a scratch directory, then `diff -r` against `web/dist`) | **fails**: the committed `web/dist` is behind `web/src` (31 differing entries, measured by hand as well). Two fresh builds are byte-identical, so the comparison is sound. The stage's own rebuild brings `web/dist` level, and that rebuild commit will carry chunks this plan did not change. |
| Full Rust suite with `LOOM_TEST_REQUIRE_SANDBOX_FREE=1` | fails under confinement in tests this plan does not touch (confinement end-to-end, toolchain cache, sandbox probes), so integration-verify runs the suite without that variable and proves the socket routes separately in its session |

## Lanes

Both subscriptions sat near the same seven-day use when this was written (Claude 73%, Codex 71%). The stage is licensed for Claude only: the Rust half touches access control and no-follow file reads and converges on socket and fixture tests, and the web half is design work. Add `codex` to `implementers` before `loom init` to move R1 to it.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  sandbox:
    enabled: true
    auto_allow: true
    allow_unsandboxed_escape: false
    excluded_commands: []
    filesystem:
      deny_read:
        - ~/.ssh/**
        - ~/.aws/**
        - ~/.config/gcloud/**
        - ~/.gnupg/**
      deny_write:
        - ../../**
      allow_write: []
    network:
      allowed_domains:
        - crates.io
        - index.crates.io
        - static.crates.io
        - registry.npmjs.org
      additional_domains: []
      allow_local_binding: true
      allow_unix_sockets: []
      allow_all_unix_sockets: false
    linux:
      enable_weaker_nested: false
    command_confinement: confined
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: web
      command: >-
        test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile
        --ignore-scripts --backend=copyfile --config=/dev/null
  stages:
    - id: global-statistics
      name: "Global statistics reader, routes and page"
      summary: >-
        Adds the Statistics view to the dashboard: a reader over the plan archive, quota
        history and planner cost ledger, two routes that serve it, and a page whose every
        figure follows its controls.
      stage_type: standard
      skills: ["loom-rust", "loom-react", "loom-typescript", "loom-data-visualization", "loom-accessibility"]
      implementers: ["claude"]
      subagent_timeout_secs: 1500
      dependencies: []
      working_dir: "."
      description: |
        Build the dashboard's Statistics view. The shared contract is
        doc/plans/briefs/global-statistics/common.md: read it in full first. It pins
        the Rust surface, the wire types, the fixture, the web surface, the
        semantics of every figure and the design rules. The design is
        doc/plans/mockups/global-statistics/Main.dc.html and States.dc.html.

        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE THE CONTRACTS CALL (full text in common.md):
          Rust, crate loom, module global_stats (declared in loom/src/lib.rs):
            pub fn collect_global_stats(home: &Path) -> GlobalStats
            pub fn plan_record(home: &Path, plan_id: &str) -> Option<PlanStatsRecord>
            GlobalStats { schema_version, generated_at, plans: Vec<PlanDigest>,
              truncated, skipped: Skipped { unreadable, oversize, unsupported },
              quota: Vec<QuotaSeries>, upkeep: Vec<UpkeepRow> }
            PlanDigest { plan_id, plan_name, project, started_at, ended_at,
              wall_secs, execution_secs, stages: Vec<StageDigest>, models }
            StageDigest { stage_type, status, execution_secs, tokens,
              phase_secs: PhaseSecs { contract, executing, adjudication, retry,
              waiting }, hours: Vec<(i64, [i64; 5])> }
              (hours: start of a UTC hour in epoch seconds, then seconds per phase
              in the order contract, executing, adjudication, retry, waiting)
            QuotaSeries { provider, plan, points: Vec<QuotaPoint { at, window,
              used_percent, reset }> }
          An archive record is a PlanStatsRecord JSON file at
          <home>/stats/plans/<plan_id>.json (loom/src/plan_stats/record.rs:22-69).
          A quota history row is one JSON line at
          <home>/plan/<dir>/quota/history/claude.jsonl:
            {"schema_version":1,"observed_at":<epoch secs>,"windows":[{"kind":
            "seven-day","used_percent":29.0,"resets_at":<epoch secs>}],"plan":"max"}
          Dashboard: GET /api/statistics answers 200 with the GlobalStats JSON.
          ServeOptions gains pub stats_home: Option<PathBuf>; socket tests start the
          server with the helpers of loom/src/commands/status/web/tests.rs
          (workspace, start_with, stop, request, body, skip_without_loopback).
          Web, reached through namespace imports:
            @/api/statistics: globalStatsSchema, createStatisticsClient
            @/lib/statistics/params: parseParams, DEFAULT_PARAMS
            @/lib/statistics/rates: usageCost
            @/lib/statistics/view: buildView(data, params, rates, now)
            @/router: routes, with a child at path "statistics" whose page shows an
            h2 "Statistics" and a coverage line starting
            "<plans> plans active across <hours> hours".
            StatsParams carries range, from, to (local days YYYY-MM-DD),
            weekdays (0 is Monday, empty means all), hours (0 to 23, empty means
            all); the view carries kpis.plans, kpis.agentSecs, kpis.value (each a
            Delta { current, previous }) and days (one row per selected day).

        CONTRACT SESSION: besides the contract tests, write the harness file
        web/src/api/fixtures/statistics.json exactly as common.md's Fixture section
        describes, and format it with web/node_modules/.bin/oxfmt. The route
        contract stubs globalThis.fetch (vi.stubGlobal) to answer /api/statistics
        with that fixture and opens /statistics?range=all, so the count does not
        depend on the day the test runs. Web contracts build every hour value from
        a local-time Date constructor (new Date(2026, 10, 3, 10).getTime() / 1000)
        and pass now explicitly, so they hold in any time zone. Rust contracts build their own home in a
        TempDir and never read the real user directory.

        WORKERS. Territories are DISJOINT. Workers NEVER spawn subagents. Spawn
        every worker BY AGENT TYPE, ALL in ONE message, each with the fixed prompt
        plus "Your brief: <path>. Read it in full before anything else." Every
        brief names the frozen contract files and the fixture as read-only.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | R1 | reader, record field, routes | sonnet | loom/src/global_stats/**; loom/src/lib.rs; loom/src/plan_stats/**; loom/src/planning/runtime.rs; loom/src/planning/summary/cost.rs; loom/src/commands/status/web/connection.rs; loom/src/commands/status/web/router.rs; loom/src/commands/status/web/mod.rs; loom/src/commands/status/web/statistics_api.rs; loom/src/commands/status/web/tests.rs; loom/src/commands/status/web/tests/pure.rs; loom/src/commands/status/web/tests/statistics.rs | common.md | doc/plans/briefs/global-statistics/global-statistics/r1-rust-backend.md |
        | W1 | wire schema, client, view model | sonnet | web/src/api/statistics.ts; web/src/api/statistics.test.ts; web/src/api/schema.ts; web/src/lib/statistics/** | common.md | doc/plans/briefs/global-statistics/global-statistics/w1-web-model.md |
        | W2 | route, shell, upper sections | sonnet | web/src/routes/statistics.tsx; web/src/routes/statistics.test.tsx; web/src/router.tsx; web/src/components/view-switch.tsx; web/src/components/statistics/use-statistics.ts; web/src/components/statistics/format.ts; web/src/components/statistics/controls.tsx; web/src/components/statistics/kpi-band.tsx; web/src/components/statistics/findings.tsx; web/src/components/statistics/usage-chart.tsx; web/src/components/statistics/phase-breakdown.tsx; web/src/components/statistics/model-mix.tsx; web/src/components/statistics/statistics.css | common.md | doc/plans/briefs/global-statistics/global-statistics/w2-page-upper.md |
        | W4 | time selection, metric sliders, day table | sonnet | web/src/components/statistics/time-selection.tsx; web/src/components/statistics/calendar-days.tsx; web/src/components/statistics/profile-bars.tsx; web/src/components/statistics/metric-strip.tsx; web/src/components/statistics/range-slider.tsx; web/src/components/statistics/day-table.tsx; web/src/components/statistics/statistics-selection.css | common.md | doc/plans/briefs/global-statistics/global-statistics/w4-time-selection.md |
        | W3 | lower sections, rate card, states | sonnet | web/src/components/statistics/activity-heat.tsx; web/src/components/statistics/quota-headroom.tsx; web/src/components/statistics/plans-table.tsx; web/src/components/statistics/plan-detail.tsx; web/src/components/statistics/upkeep.tsx; web/src/components/statistics/coverage-notes.tsx; web/src/components/statistics/rate-card.tsx; web/src/components/statistics/states.tsx; web/src/components/statistics/statistics-lower.css | common.md | doc/plans/briefs/global-statistics/global-statistics/w3-page-lower.md |

        Each web worker also owns the test file beside each component it owns
        (same name with .test.ts or .test.tsx).

        AFTER THE WORKERS RETURN, in this order:
          1. Compile once: cargo build --manifest-path loom/Cargo.toml --all-targets,
             and in web/ node_modules/.bin/tsc -b --noEmit.
          2. Rebuild the bundle: in web/ run bun run build. Nothing else writes
             web/dist.
          3. Logic probe, then the review loop, then one loom check, as the signal
             describes. Send findings to the tier that wrote the piece.
          4. Commit at the end in two commits: the source as
             feat(dashboard): add the statistics view, then web/dist alone as
             chore(web): rebuild the dashboard bundle.

        INVARIANTS: no read follows a symlink or leaves the loom user directory;
        one unreadable input never fails the response; no response or warn-level
        log carries a home path, a token or a lock file's content; on a
        non-loopback bind neither statistics route answers without the dashboard
        cookie while /api/status stays open; project_key output and read_log
        behaviour are unchanged; buildView is pure and never yields NaN or
        Infinity; a figure counts a slice only when its local day, weekday and
        hour are all selected; a selection covering a whole plan returns its
        exact token totals; the previous period is the equal-length span
        immediately before the current one with the same weekdays and hours;
        the header component is not edited; a quota reading stored in several project
        directories counts once; a model's colour never depends on its rank; a
        model without a rate is left out of cost totals and named, never priced
        at zero; no price constant exists in code.

        MEMORY: record mistakes, decisions and surprises with loom memory note or
        loom memory decision the moment they happen, subagents too. NEVER loom
        knowledge (implementation stage). NEVER Claude Code auto-memory. A
        knowledge section the tree contradicts becomes
        loom memory note "stale-knowledge: ...".
      files:
        - "loom/src/global_stats/**"
        - "loom/src/lib.rs"
        - "loom/src/plan_stats/**"
        - "loom/src/planning/runtime.rs"
        - "loom/src/planning/summary/cost.rs"
        - "loom/src/commands/status/web/connection.rs"
        - "loom/src/commands/status/web/router.rs"
        - "loom/src/commands/status/web/mod.rs"
        - "loom/src/commands/status/web/statistics_api.rs"
        - "loom/src/commands/status/web/statistics_contract_tests.rs"
        - "loom/src/commands/status/web/tests.rs"
        - "loom/src/commands/status/web/tests/pure.rs"
        - "loom/src/commands/status/web/tests/statistics.rs"
        - "loom/maintainability-baseline.txt"
        - "web/src/api/statistics.ts"
        - "web/src/api/statistics.test.ts"
        - "web/src/api/schema.ts"
        - "web/src/api/fixtures/statistics.json"
        - "web/src/lib/statistics/**"
        - "web/src/routes/statistics.tsx"
        - "web/src/routes/statistics.test.tsx"
        - "web/src/routes/statistics.contract.test.tsx"
        - "web/src/router.tsx"
        - "web/src/components/view-switch.tsx"
        - "web/src/components/statistics/**"
        - "web/dist/**"
      harness:
        - "web/src/api/fixtures/statistics.json"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml --all-targets"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib global_stats::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::summary::cost::"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::"
          timeout_secs: 900
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 900
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/api src/lib/statistics src/components/statistics src/routes src/components/plan-overview"
          timeout_secs: 1200
        - command: >-
            cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/stats-dist.XXXXXX") && [ -n "$d" ] &&
            node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error &&
            LOOM_BUNDLE_CHECK_DIST="$d" node scripts/bundle-check.mjs && diff -r "$d" dist
          timeout_secs: 900
      before_stage:
        - command: "test -f loom/src/plan_stats/publish.rs && test -f loom/src/commands/status/web/connection.rs && test -f web/src/router.tsx"
          exit_code: 0
          description: "the seams the stage extends exist where the briefs name them"
      after_stage:
        - command: 'rg -qF "src/routes/statistics.tsx" web/dist/.vite/manifest.json'
          exit_code: 0
          description: "the committed bundle was rebuilt with the statistics page in it"
      artifacts:
        - "loom/src/global_stats/mod.rs"
        - "loom/src/commands/status/web/statistics_api.rs"
        - "web/src/api/statistics.ts"
        - "web/src/lib/statistics/view.ts"
        - "web/src/routes/statistics.tsx"
        - "web/src/components/statistics/plans-table.tsx"
        - "web/src/components/statistics/rate-card.tsx"
      reachable:
        - symbol: collect_global_stats
          from: handle_route
          description: "the dashboard's request dispatch reaches the statistics reader"
      wiring:
        - source: "web/src/router.tsx"
          pattern: 'path: "statistics"'
          literal: true
          description: "the statistics page is a child route of the dashboard shell"
        - source: "web/src/components/view-switch.tsx"
          pattern: 'to: "/statistics"'
          literal: true
          description: "the view switch links to the statistics page"
      contracts:
        - id: corrupt-record-is-counted-not-fatal
          file: loom/src/global_stats/contract_tests.rs
          test: "global_stats::contract_tests::corrupt_record_is_counted_not_fatal"
          scenario: >-
            A TempDir home whose stats/plans holds two valid PlanStatsRecord files and a
            third file containing the text "{not json"; calls collect_global_stats.
          rejects: >-
            A reader that returns no plans or panics when any archive file fails to parse,
            instead of returning the two plans with skipped.unreadable equal to 1.
        - id: symlinked-record-is-not-followed
          file: loom/src/global_stats/contract_tests.rs
          test: "global_stats::contract_tests::symlinked_record_is_not_followed"
          scenario: >-
            A valid record file outside the home, and inside stats/plans a symlink to it
            named like a record; calls collect_global_stats.
          rejects: >-
            A reader built on std::fs::read_to_string that follows the link and lists the
            outside record as a plan.
        - id: quota-readings-shared-by-two-projects-count-once
          file: loom/src/global_stats/contract_tests.rs
          test: "global_stats::contract_tests::quota_readings_shared_by_two_projects_count_once"
          scenario: >-
            Two directories under plan/, each with quota/history/claude.jsonl holding the
            same two seven-day readings (hours apart) plus one reading of its own in a
            third and fourth hour; calls collect_global_stats.
          rejects: >-
            A merge that concatenates the per-directory histories and returns six claude
            points instead of four.
        - id: open-phase-span-ends-at-the-plan-end
          file: loom/src/global_stats/contract_tests.rs
          test: "global_stats::contract_tests::open_phase_span_ends_at_the_plan_end"
          scenario: >-
            One record whose only stage has an executing span starting 600 seconds before
            the record's ended_at with ended_at null, and completed_at null; calls
            collect_global_stats.
          rejects: >-
            A digest that drops a span without an end, or measures it to the current time,
            instead of reporting phase_secs.executing equal to 600.
        - id: span-is-split-at-the-hour-boundary
          file: loom/src/global_stats/contract_tests.rs
          test: "global_stats::contract_tests::span_is_split_at_the_hour_boundary"
          scenario: >-
            One record whose only stage has an executing span from 10:50 to 11:20 UTC and
            an adjudication span from 11:20 to 11:30; calls collect_global_stats.
          rejects: >-
            A digest that books a whole span to the hour it started in, instead of hours
            holding 600 executing seconds at 10:00 and 1200 executing plus 600
            adjudication seconds at 11:00.
        - id: plan-id-that-only-sanitises-is-refused
          file: loom/src/global_stats/contract_tests.rs
          test: "global_stats::contract_tests::plan_id_that_only_sanitises_to_a_match_is_refused"
          scenario: >-
            An archive holding the record a-b; calls plan_record with "a-b", then with
            "a.b", "a/b", "../a-b" and the empty string.
          rejects: >-
            A lookup that passes the id through archive_path, which maps "." and "/" to
            "-", and so returns the record a-b for the request "a.b".
        - id: wire-fixture-round-trips
          file: loom/src/global_stats/contract_tests.rs
          test: "global_stats::contract_tests::wire_fixture_round_trips"
          scenario: >-
            Reads web/src/api/fixtures/statistics.json with include_str, deserializes it
            into GlobalStats and serializes it back to a serde_json::Value.
          rejects: >-
            Wire types whose field names, optional fields or tuple shapes differ from the
            fixture the web schema is pinned to, so the two sides drift apart.
        - id: get-api-statistics-serves-the-archive
          file: loom/src/commands/status/web/statistics_contract_tests.rs
          test: "commands::status::web::statistics_contract_tests::get_api_statistics_serves_the_archive"
          scenario: >-
            A scratch home with one archived record; the dashboard started through
            start_with and ServeOptions.stats_home on loopback; a raw GET /api/statistics.
          rejects: >-
            A statistics handler that exists and is unit-tested but is never dispatched
            from route and handle_route, so the request answers 404, or one that reads the
            real user directory instead of the injected home.
        - id: previous-window-is-the-one-before
          file: web/src/lib/statistics/statistics.contract.test.ts
          test: "statistics contract previous window is the one immediately before the range"
          scenario: >-
            Two plans active 5 days before now, one 40 days before and five 100 days
            before; buildView with range 30 and compare on; reads kpis.plans.
          rejects: >-
            A comparison that counts every earlier plan as the previous period and reports
            6 instead of 1.
        - id: unpriced-model-is-reported
          file: web/src/lib/statistics/statistics.contract.test.ts
          test: "statistics contract a model without a rate is reported as unpriced and left out of the cost"
          scenario: >-
            One plan with usage on two models and a rate card holding a rate for only one;
            buildView with the cost measure.
          rejects: >-
            A cost that prices the missing model at zero without naming it, or that falls
            back to weighted units and presents them as dollars.
        - id: malformed-url-parameters-fall-back
          file: web/src/lib/statistics/statistics.contract.test.ts
          test: "statistics contract malformed url parameters fall back to the defaults"
          scenario: >-
            parseParams on the query range=zzz, from=2026-02-30, to=2026-01-01, dow=9,
            hours=20-30, unit=dollars, bucket=, sort=drop, dir=up
            and a plan value containing a slash.
          rejects: >-
            A parser that turns range=zzz into NaN or keeps an impossible date or an hour
            of 30, so every slice falls outside the selection and the page shows nothing.
        - id: weekday-and-hour-selection-counts-matching-hours
          file: web/src/lib/statistics/statistics.contract.test.ts
          test: "statistics contract weekday and hour selection counts only the matching hours"
          scenario: >-
            One plan with one stage holding 300 fresh input tokens and two hours: 3600
            executing seconds on a Tuesday at 10:00 and 1800 on the following Saturday at
            22:00; buildView over both days with weekdays Monday to Friday, then with
            hours 20 to 23.
          rejects: >-
            A selection that filters plans by date alone and counts the whole plan, giving
            5400 agent seconds and 300 tokens instead of 3600 and 200, then 1800 and 100.
        - id: plan-active-on-two-days-is-in-both
          file: web/src/lib/statistics/statistics.contract.test.ts
          test: "statistics contract a plan active on two days is listed on both and counted once"
          scenario: >-
            One plan with hours on two consecutive local days; buildView over both days;
            reads view.days and kpis.plans.
          rejects: >-
            A view that assigns a plan to the day it finished, leaving the first day's row
            empty, or one that counts the plan twice in the total.
        - id: model-keeps-its-colour-under-a-filter
          file: web/src/lib/statistics/statistics.contract.test.ts
          test: "statistics contract a model keeps its colour when a lane filter removes other models"
          scenario: >-
            Plans using one codex model and two claude models; buildView with lane all,
            then with lane codex.
          rejects: >-
            A palette indexed by a model's rank in the filtered list, which repaints the
            surviving model when the others leave.
        - id: wire-fixture-parses-strictly
          file: web/src/lib/statistics/statistics.contract.test.ts
          test: "statistics contract the wire fixture parses under the strict schema"
          scenario: >-
            Parses web/src/api/fixtures/statistics.json with globalStatsSchema, then again
            with one unknown key added to a plan.
          rejects: >-
            A loose schema that accepts unknown keys, hiding a wire change the Rust side
            made without the web side.
        - id: statistics-route-renders-the-archive
          file: web/src/routes/statistics.contract.test.tsx
          test: "statistics route contract the statistics route renders the archive plan count from the dashboard router"
          scenario: >-
            Renders the real routes at /statistics?range=all with fetch stubbed to answer
            /api/statistics with the fixture.
          rejects: >-
            A page component that is built and tested alone but never added to the
            dashboard's route table, so the path renders the graph view or an error.

    - id: integration-verify
      name: "Integration Verification"
      summary: >-
        Runs the full Rust and web suites, rebuilds and compares the bundle, reviews the
        access rule and the file reads, and proves the built dashboard serves the page.
      stage_type: integration-verify
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-security-audit"]
      dependencies: ["global-statistics"]
      working_dir: "."
      description: |
        Final verification of the Statistics view. Verify FUNCTIONAL INTEGRATION,
        not only passing tests. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read this plan's Overview and Decisions sections by line range,
        doc/plans/briefs/global-statistics/common.md, loom memory show --all,
        doc/loom/knowledge/INDEX.md and only the sections it points to for the
        dashboard and plan stats.
        LOGIC PROBE: before loom check and the reviewers, one logic prober over
        web/src/lib/statistics/** and loom/src/global_stats/** with the
        global-statistics stage's INVARIANTS line; its Probe Report goes into the
        first-round brief of the reviewer covering those files.
        BUILD AND TEST (zero tolerance): run loom check integration-verify once.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents: (1) security:
        the cookie rule on both statistics routes for a non-loopback bind, the
        plan id path, no-follow reads, nothing from a planning directory's lock
        file or any home path in a response or log; (2) architecture and tests:
        the reader's reuse of plan_stats, quota and cost helpers, the purity of
        buildView, whether each test would fail on a plausible wrong
        implementation; (3) the page against
        doc/plans/mockups/global-statistics/ and common.md's design rules:
        accessible names, keyboard reach of every control and bar, tokens only,
        all seven themes, 320 px width. Fix ALL findings with an engineer agent at
        the tier that wrote the piece. Every finding is fixed or disputed, never
        deferred.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists;
        resolve each one implemented with loom memory resolve <id> --outcome
        implemented --reason <what changed>; leave the rest pending.
        FUNCTIONAL: the socket tests skip themselves where loopback is not
        available, and the full-suite criterion lets them, because requiring an
        unconfined environment fails tests this plan does not touch. So prove
        the routes once in the session, where local binding is allowed: from
        loom/ run LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test --lib
        commands::status::web::statistics and confirm that
        get_api_statistics_serves_the_archive and the remote-bind cookie test
        ran and passed. If the session cannot bind loopback either, record that
        with loom memory note and say so in the completion summary; do not
        claim the routes were exercised. Confirm web/dist contains the
        statistics chunk by searching web/dist/.vite/manifest.json for
        src/routes/statistics.tsx.
        Record discoveries with loom memory for knowledge-distill, including any
        knowledge file the tree contradicts: loom memory note "stale-knowledge: ...".
      files:
        - "loom/**"
        - "web/src/**"
        - "web/dist/**"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml && loom/target/debug/loom --version"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run"
          timeout_secs: 2400
        - command: >-
            cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/stats-dist.XXXXXX") && [ -n "$d" ] &&
            node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error &&
            LOOM_BUNDLE_CHECK_DIST="$d" node scripts/bundle-check.mjs && diff -r "$d" dist
          timeout_secs: 900
        - 'rg -qF "src/routes/statistics.tsx" web/dist/.vite/manifest.json'
      wiring_tests:
        - name: "the built binary still offers the web dashboard"
          command: "loom/target/debug/loom status --help"
          success_criteria:
            exit_code: 0
            stdout_contains:
              - "--web"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: >-
        Records the statistics reader, its wire contract, the access rule and the page's
        view model in the knowledge base, and adds the view to the README.
      stage_type: knowledge-distill
      dependencies: ["integration-verify"]
      working_dir: "."
      description: |
        Curate all stage memories into permanent knowledge; update user docs.
        NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents.
        START with loom memory pending --group; read this plan's Overview and
        Decisions sections by line range and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with
        loom knowledge replace-section <file> "<heading>" "<body>", never with
        loom knowledge update. Known at planning time:
        architecture/usage-evidence.md section "Quota History" names only the
        per-repository history path; the plan server writes the same structure
        under the loom user directory's plan/<project key>/quota/, and the
        statistics reader merges those copies.
        THEN curate: a tier-2 topic architecture/global-statistics (the reader,
        the wire contract and its frozen fixture, the two routes and why they
        need the cookie on a remote bind, the injected statistics home in tests,
        the view model's semantics, the rate card's storage key) with a blurb
        and a 2-4 line summary plus link in architecture.md; the dashboard
        section of architecture/web-dashboard.md gains the third view; mistakes
        and conventions from the stage memories go to their topics.
        Update README.md where it describes the dashboard's views.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns
        or the topic it belongs to, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id>
        --outcome promoted|merged|discarded|deferred right after the write that
        used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues:
        loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      files:
        - "doc/loom/knowledge/**"
        - "README.md"
        - "CONTRIBUTING.md"
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
```

<!-- END loom METADATA -->
