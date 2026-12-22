# Web Dashboard

> UI

## Codex lanes clustered as one group instead of per forwarder/job pair

**What happened:** The stage token panel put every codex job and every loom-codex-forwarder lane in a single cluster, and the cluster's border and padding narrowed its heat strips so their cells no longer lined up with the plain lanes.
**Why:** AgentFlow had no link from a codex job to its forwarder, and the cluster frame's inset was never measured against the outer lane grid.
**Prevention:** Group codex lanes by AgentFlow.forwarder, which is set from the forward receipt's identity.agent_id. Any frame nested in the lane list must cancel its own border and padding with a negative margin, and the strip x ranges must be checked in a real browser.
**Fix:** d327afcf (codexPairs in web/src/lib/tokens.ts, -mx-[11px] on CodexCluster).

## Folded tokens section showed one unlabeled sparkline

**What happened:** the stage modal's tokens section was asked to show only the sparklines when folded. The folded view showed one stretched fresh-rate sparkline with no label, which the operator rejected. The folded view must keep every sparkline the expanded view shows, with its labels.
**Why:** the brief said "only the sparkline(s) show". The subagent read that as license to pick one, and the main agent passed its choice on as an open question instead of checking it against the request.
**Prevention:** when a fold keeps a subset of a section, the brief names exactly which elements stay and states that they keep their expanded look. Check a subagent's report against the literal request before relaying it.
**Fix:** the folded view renders the same chips' sparklines with their labels.

## Quota layout compacted too early

**What happened**: The footer quota layout switched to stacked provider rows at 1100px of available width, before the inline meters needed to wrap.

**Why**: The responsive threshold was selected without checking the operator preferred keeping the compact inline meter pairs longer.

**Prevention**: Base quota wrapping on the measured width of the compact provider groups and preserve the inline layout while it fits.

**Fix**: Keep compact provider groups inline until the available width requires shared rows.

## Verify help illustrations alongside typography changes

**What happened**: A token-flow font adjustment did not explicitly verify the corresponding help illustration before reporting completion.

**Why**: The source component was checked without tracing its help consumer.

**Prevention**: Trace help illustrations for dashboard visual changes and verify the example uses the updated production component.

**Fix**: Check the token-flow help example alongside the responsive quota layout.

## Model history chart metric

**What happened**: The operator selected fresh tokens per minute for the By model history chart.

**Why**: The chart should compare model throughput over the same recent window as the token-flow sidebar.

**Prevention**: Keep the metric explicit on the chart and combine efforts into one series per model.

**Fix**: Plot a separate color-matched model series over the last 30 minutes.

## Reuse model totals for sidebar history

**What happened**: I proposed extending the token tracker before using the per-model cumulative totals already supplied for the pie chart; the operator directed me to reuse those totals.

**Why**: I focused on reconstructing history from agent data instead of sampling the existing model totals.

**Prevention**: For this chart, sample flow.models totals and derive fresh tokens per minute from their deltas, combining efforts per model.

**Fix**: Keep the change in the web UI, retain a bounded recent history, and explain that history starts when the dashboard observes samples.

## Model history uses stacked time bars

**What happened**: The operator rejected the model history line chart and requested a stacked time-series bar graph.

**Why**: The separate lines did not give the desired visual comparison of total throughput and each model contribution.

**Prevention**: Render model throughput as stacked bars with the existing per-model pie colors.

**Fix**: Keep cumulative-total sampling and fresh tokens per minute; group samples into time buckets and stack model contributions in each bar, including the production help illustration.

## Model history bars disappear during live updates

**What happened**: The operator reported that the new stacked model histogram populated inconsistently, with bars appearing and disappearing.

**Why**: The initial validation covered sample totals and static rendering but did not establish stable behavior across successive live updates.

**Prevention**: Verify time-bucket identity and retention across incremental snapshots, including idle periods and gaps.

**Fix**: Diagnose and correct live histogram bucketing with a regression covering consecutive updates.

## Separate model segments in both charts

**What happened**: The operator requested visible separation between model segments, including the pie chart, because neighboring hues were difficult to distinguish.

**Why**: Adjacent colored fills lacked a neutral boundary.

**Prevention**: Keep shared model colors and add visible separators in both stacked bars and pie slices.

**Fix**: Add thin background-colored boundaries while correcting the live histogram bucket stability.

## Histogram slots must use fixed clock boundaries

**What happened**: The operator confirmed that histogram slots must be fixed in time. The regression reproduced a completed bar disappearing when the latest timestamp advanced five seconds.

**Why**: All sixty bucket starts were calculated relative to the newest sample rather than aligned to clock boundaries.

**Prevention**: Anchor each 30-second slot to an epoch multiple of 30; advance the visible window only at bucket boundaries.

**Fix**: Align the chart window to fixed slots and preserve completed bars across subsequent snapshots.

## Use a more distinct shared model palette

**What happened**: After requesting segment separators, the operator also explicitly requested new model colors in both charts.

**Why**: The evenly spaced hue palette did not provide satisfactory visual distinction.

**Prevention**: Use a deliberately ordered palette starting with blue, amber, and magenta, shared by both charts and their legend.

**Fix**: Replace automatic equal hue spacing with distinct preset colors and retain separators.

## Histogram scale and rate comparison must stay consistent

**What happened**: The operator reported that chart rates disagreed with values by the pie and that the y-axis moved unpredictably.

**Why**: The chart recomputed its exact maximum at every update; its 30-second sampled rates also differ from the existing agent-derived five-minute legend rates.

**Prevention**: Use stable rounded axis limits and explicitly align the model chart and model rate legend to one calculation and averaging window.

**Fix**: Verify live samples, stabilize the y-axis, and share model rate values between the chart and legend.

## Convert fixed 30-second bar counts by multiplying by two

**What happened**: I proposed changing the model legend and averaging the histogram over five minutes. The operator rejected both: fix the bar chart alone, and convert each fixed 30-second token count to tokens per minute by multiplying by two.

**Why**: I confused rate normalization over partial observations with the units of a fixed-width histogram bin.

**Prevention**: Keep each bar tied to one fixed 30-second interval; multiply its accumulated count by 60/30, including a still-filling bar. Do not change the pie or its legend to match a chart bug.

**Fix**: Replace elapsed-time normalization with a fixed factor of two, retain fixed clock boundaries, and stabilize the axis independently.

## Verify the reported histogram rate discrepancy against raw counts

**What happened**: The operator still observed roughly 110k/min in a histogram bar while the existing fresh rate read 12.4k/min, and confirmed the pie was correct.

**Why**: A corrected bin conversion alone does not establish whether the displayed discrepancy is a data bug or different averaging periods.

**Prevention**: Capture the actual cumulative model deltas and existing rate over a full fixed interval; explain the arithmetic with evidence before claiming resolution.

**Fix**: Compare live 30-second token increases against the chart while leaving the pie and its legend unchanged.

## web/src fixes committed without rebuilding web/dist

**What happened**: two planner fixes (concluded-chat home, Rebuild busy state) were committed from web/src alone and reported done, with the dist rebuild left to the user.
**Why**: the commit step treated web/dist as a deploy artifact, though the binary embeds it at compile time and the knowledge says to rebuild it with every web/src change.
**Prevention**: a web/src commit is not complete until `cd web && bun run build` has run and web/dist is committed beside it.
**Fix**: rebuilt web/dist and committed it as its own build commit.

## Web checks run with guessed tools instead of the documented ones

**What happened:** a CSS and component change under `web/src` was verified with `bunx eslint` and `bunx prettier --write`, then committed without `bun run build`. Prettier reflowed imports to 80 columns, which `oxfmt --check` rejects, and the committed `web/dist` bundle was stale.

**Why:** the web package's tooling was assumed instead of read from `web/package.json` and the knowledge files. The project uses `oxlint` and `oxfmt`, and has no eslint or prettier config.

**Prevention:** run `cd web && bun run check` (typecheck, lint, format:check, test), then `bun run build` and `git status --short dist`; commit a changed bundle on its own as `chore(web): rebuild the dashboard bundle`. Format only with `web/node_modules/.bin/oxfmt <paths>` (`bunx oxfmt` re-fetches from the npm registry, which the sandbox denies). Read `package.json` scripts before running any lint or format tool.

**Fix:** formatting redone with oxfmt and the bundle rebuilt in the commits after 2eb4100c.

**Recurrence:** the slip ran again on planner files, with `bunx prettier --write` reflowing whole files to 80 columns against `.oxfmtrc.json` because no format script was read first. Fix: `git checkout` the file, reapply the edit, run `web/node_modules/.bin/oxfmt <touched files>`; never prettier.

## Markdown lint must use the repository configuration

**What happened:** A targeted markdownlint-cli2 check from `web/` used default rules and rejected intentional hostile HTML in a renderer fixture.

**Why:** The repository configuration is at the root and was not discovered from the nested working directory.

**Prevention:** Run targeted markdown lint from the repository root so `.markdownlint.json` applies.

**Fix:** Verify the fixture from the root with the locally installed CLI.

## Production smoke must use the app router root

**What happened:** A production smoke loaded `/index.html` and waited for graph nodes, while the dashboard router expects `/`.

**Why:** The HTML entry filename was treated as a supported client route.

**Prevention:** Load each built HTML entry with the browser location set to its supported router path before the module initializes.

**Fix:** Set the initial browser path to `/` for both built app entry smoke checks.

## Browser checks activate the visible radio label

**What happened:** The production settings smoke tried to click the hidden Literata radio input and timed out because the visible specimen intercepted the pointer.

**Why:** A screen-reader-only input was treated as the pointer target instead of its enclosing label.

**Prevention:** Click the visible label containing the named radio, or activate the input with the keyboard.

**Fix:** Use the radio locator to identify and click its enclosing label.

## A Stale Local node_modules Produced a Committed Bundle CI Could Not Reproduce

**What happened:** the CI step "Verify the committed bundle is current" failed: a fresh `bun install --frozen-lockfile` built `web/dist/assets/markdown.js` 160 bytes smaller than the committed copy. A local rebuild showed no drift, because the developer `web/node_modules` held micromark/mdast packages that no longer matched `bun.lock`, and `bun install --frozen-lockfile` did not replace them.

**Why:** the bundle is built from whatever sits in `node_modules`; a frozen install passes on a tree it does not rewrite.

**Prevention:** when CI reports bundle drift that a local build does not reproduce, build from a clean copy (`git archive HEAD web` into a scratch directory, fresh install, build) and compare file sizes against the CI build log. Before committing a rebuilt bundle after dependency changes, reinstall from scratch (`rm -rf web/node_modules && bun install --frozen-lockfile`).

**Fix:** reinstalled `web/node_modules` from scratch and rebuilt; the result matched the clean copy byte for byte.

## A Mock Pane App Misjudged Terminal Paging

**What happened:** to test trackpad scrolling in the dashboard terminal, a hand-written alternate-screen mock that paged a full screen per PageUp was run in a fake stage's tmux pane. Its flicks overshot, so tuned code in `web/src/components/terminal/viewer-wheel.ts` was inverted and re-tuned against the mock, undoing a fix verified the day before on real Claude Code. The fake session record also named kind `stage` for a knowledge stage, so the dashboard showed the stage as incoherent (`orchestrator/coherence.rs::executing_stage_incoherence`), which was correct for that record.

**Why:** view-mode paging only sends PageUp/PageDown (`protocol.rs::scroll_input`); how far a page moves is whatever the program in the pane does. A mock's page size says nothing about Claude Code's.

**Prevention:** judge view-mode scroll direction or distance only against a real Claude Code session in the pane, and check `git log` on the pager before changing it. A fake stage works with: a standard stage's record set to status `executing` and `session: <session_id>`; a session `.md` with `stage_id`, backend `tmux`, status `running`, and the session kind the stage's type needs (`worker_session_type`: `knowledge` for a knowledge stage, else `stage`); tracking key `loom-v2-<kind>-<stage_id>`; a PID file `pids/<tracking_key>-<session_id>.pid` holding the pane PID; and `tmux -L loom-<session_id> new-session -s <tracking_key>` running `claude`, served by `loom status --web --terminals`.

**Fix:** reverted the edits; tested with a real Claude Code session in the pane.

## Mock dashboard showed a finished plan

**What happened:** a mock status backend for manual testing served web/src/api/fixtures/plan-stats-snapshot.json, and the dashboard opened on the Plan complete overlay.
**Why:** status.plan_stats is the finished-plan record; its presence alone makes routes/shell.tsx render PlanOverviewDialog, whatever the stage states say.
**Prevention:** for an in-progress plan, serve snapshot.json or strip status.plan_stats.
**Fix:** delete status.plan_stats before sending the full frame.

## The Statistics Page Scrolled the Whole Shell Because an sr-only Table Escaped Main

**What happened:** on the dashboard statistics page the whole document scrolled. The footer with the quota meters rode up into the middle of the viewport, and the 'Busiest hours in the selection' caption showed near the bottom.

**Why:** `ActivityHeat` put Tailwind's `sr-only` (`position: absolute`, 1px, `overflow: hidden`) on a `<table>`. A table box ignores `overflow: hidden`, so the caption escaped the clip. The shell's scrolling `<main>` (`web/src/routes/shell.tsx`) was not positioned either, so the absolute box took the page as its containing block. Its static position sat about 4000px down inside main's scrolled content, which stretched the document past the `h-dvh` shell.

**Prevention:** a scroll container whose descendants may be absolutely positioned gets `position: relative`. Put `sr-only` on a block wrapper, never on a table. Check layout bugs in a real browser: jsdom computes no layout.

**Fix:** `<main>` in `web/src/routes/shell.tsx` is `relative`, and `BusiestTable` (`web/src/components/statistics/activity-heat.tsx`) wraps its table in an `sr-only` div. Verified in Chromium: document scrollHeight equals the viewport, and the footer stays at the bottom.

## Disk Values the Browser Cannot Hold Blanked the Statistics Page

**What happened:** the statistics reader forwarded on-disk times with no range check. One corrupt quota row, or an archive record dated in year 10000, produced a value the strict zod schema or `Date` rejects, and the whole page failed. Years 0 to 99 passed the first bound and were then drawn on 1900s days.

**Why:** the wire types were checked for shape and never for the range JavaScript can represent: `z.number().int()` refuses integers above 2^53 - 1, and `Date.UTC` and `new Date(y, m, d)` map years 0 to 99 to 1900 to 1999.

**Prevention:** bound every number and date a server forwards from disk to what the client parser accepts, and apply the bound to every sibling source (archive, quota history, cost ledger).

**Fix:** `plan_stats/sanitize.rs` `DISPLAYABLE_SECS` (years 1000 to 9999) and `MAX_SAFE_INTEGER`, applied by all three readers.

## Unpriced Usage Read as Zero in Three Review Rounds

**What happened:** a model with no rate showed as `$0.00` on the statistics page. Fixing the totals and the rate card left per-day, per-bucket and per-profile figures; the next fix scoped the missing-rate list to the selection, while the calendar, weekday and hour bars and metric rows draw on slices outside it.

**Why:** each fix brief covered only the figures the review finding named, and the list of what is missing followed the selection instead of the data each figure reads.

**Prevention:** apply a display rule at the one shared formatter and give the fix worker the full list of renderers of the value. Derive a "what is missing" list from the same slice set as the widest figure that uses it, and keep the rule for selection totals separate.

**Fix:** `lib/statistics/breakdown.ts::unpricedModels` over every eligible slice; `components/statistics/format.ts` `selectionText` and `measureText`.

## A Worker Brief Without the Formatter Name Got Prettier Again

**What happened:** a worker fixing the hosted See what changed control formatted its files with `bunx prettier`, which reflowed objects and calls to 80 columns across every touched file; it reverted the damage by hand and restored one helper from HEAD. This repeats [the earlier prettier run](#web-checks-run-with-guessed-tools-instead-of-the-documented-ones).

**Why:** the brief listed `bun run typecheck` and `bun run lint` and named no formatter, so the worker reached for the common one.

**Prevention:** every brief for work under `web/` names the formatter and its check in the verify list: `web/node_modules/.bin/oxfmt <paths>` and `bun run format:check`, with the words "never prettier or eslint".

**Fix:** the worker reformatted with oxfmt; `oxfmt --check` on the touched folders is clean.

## Visual work delegated without the design skill or a design brief

**What happened:** the statistics headroom card redesign went to a sonnet worker whose brief only told it to load `loom-frontend-design`. The main agent had not loaded the skill, wrote no design brief, ran no inventory of the page's existing language, and judged the returned screenshots without the skill's critique order. The operator had to ask for the skill to be used.

**Why:** the main agent treated the skill as the worker's concern. The skill's section 19 puts the design brief and the direction with the main agent, quoted verbatim into every worker brief, and `loom-orchestration` Rule 7 puts new visual design at fable tier.

**Prevention:** before delegating anything a person sees, the main agent loads `loom-frontend-design` itself, inventories the existing tokens, writes one design brief, quotes it into every worker and reviewer brief, routes new visual design to a fable worker, and audits the screenshots against the brief.

**Fix:** the remaining statistics sections were briefed from one design brief and the headroom card was put through the skill's refinement and verification passes.

## A worker formatted a web fixture with prettier

**What happened:** a subagent ran `bunx prettier` on `web/src/api/fixtures/statistics.json`. Prettier reflowed the whole fixture; the worker restored it from HEAD and reapplied its change.

**Why:** the brief said to keep formatting clean and did not name the formatter; prettier is the habitual one.

**Prevention:** briefs for `web/` work name the formatter: `bunx oxfmt` (`bunx oxfmt --check src` as the gate), never prettier.

**Fix:** the fixture was restored and the change reapplied by hand.

## A full test run overlapped a merge and a commit

**What happened:** a full `bunx vitest run` failed one test in a file the work never touched, and a full `cargo test` failed `version::derive::tests::the_embedded_commit_matches_the_built_tree`. Both passed when rerun.

**Why:** a merge into the checkout rewrote a test and its component while vitest was running, so the run paired the new test with the old component; and a commit made during the cargo run moved `HEAD` away from the commit built into the test binary.

**Prevention:** run the gate on a tree nobody is changing, and never commit or merge while a suite runs. A single failure that passes alone is checked against `git log` times before it is called a flake.

**Fix:** reran both on the settled tree.

## A worker pinned every core to reproduce a flake

**What happened:** a brief asked for runs "under CPU load" with no cap; the worker started one busy loop per core.

**Why:** the brief named the goal and no limit.

**Prevention:** a brief that asks for load names the cap: at most 4 burner processes, each under `timeout 60`, and a check that none is left.

**Fix:** the worker killed the loops and reran with the cap.

## Probing for a dashboard by running the server command

**What happened:** a worker ran `loom status --web` to find out whether a dashboard was serving. The command is the server and never returns, so the call hung for two minutes until the worker killed its own process.

**Why:** the command was read as a status query.

**Prevention:** probe the port (7373 by default) with an HTTP request; start `loom status --web` only as a background process you own.

**Fix:** the worker killed its own process and used the dashboard already serving.

## Tokens panel absent with no error when a fixture's token block is invalid

**What happened:** a screenshot fixture with a wrong field type in `status.tokens` (`observed_at` as a string) rendered the stage with no Tokens panel and nothing in the console.

**Why:** `parseSnapshot` drops an invalid `status.tokens` block without reporting it.

**Prevention:** when the Tokens panel is missing from a fixture render, validate the token block against `web/src/api/token-schema.ts` first.

**Fix:** the fixture field was corrected.

## A Test Harness Mounted Its Page Inside waitFor and Raced Its Own Effects

**What happened:** `follower()` in `web/src/plan/live/pointer-follow-harness.tsx` rendered the concept route with an empty store, so the column and pointer overlay mounted when a stubbed fetch resolved during Testing Library's `waitFor`. On a loaded CI runner `pointer-follow-open` and `pointer-selection-send` failed intermittently (an empty marker list; `No text node Detail opens.`) and passed when rerun.
**Why:** `waitFor` leaves React's act mode while it polls, so that commit's effects (the overlay's `useSyncExternalStore` subscription, the cited page's prefetch) were scheduled for later, and `waitFor` resolved on the first paragraph before they ran.
**Prevention:** a harness seeds the data a page loads before `render`, so the page mounts inside act, then waits for the page's background requests to land before handing control to the test. Treat "passes alone, fails under load" as this race before reaching for timeouts.
**Fix:** `mountOverview` seeds both pages with `loadPage` before `render` and waits for the summary-comments read; reproduction under 16 concurrent shuffled runs fell from 2/96 and 8/96 failing to 0/96.

## The Roles Journey Killed tmux's Lock File, So Its Chat Never Ended

**What happened:** the hosted `roles` journey sometimes failed waiting for the "Ended N" chat group. It had killed `loom-plan-<id>.lock`, which ends nothing, so the real fixture session kept running in "Starting"; setup moved on because "New chat" is visible while a chat is live.
**Why:** `planSockets()` matched any `loom-plan-` entry in the tmux directory, including the lock file tmux writes while its server starts, and `killSockets` swallowed the error. The wait meant to confirm the chat had ended checked a control shown in every chat state.
**Prevention:** count only socket entries, and wait until the tmux server answers before killing it. Confirm a kill by the state the user sees (the chat reads Ended), never by a control that shows in every state.
**Fix:** `planSockets` and `socketAnswers` in `web/scripts/plan-journeys-kit.mjs`; `concludeFixtureChat` in `web/scripts/hosted/journey-roles.mjs`.

## Repeating concurrency figures on Statistics

**What happened** I found the existing Peak and Usual while working figures through Loom knowledge and the Statistics source, then repeated them in a proposed totals row. The user caught the duplication during the commit.

**Why** I treated a request for concurrency statistics as a request for a second placement despite evidence that the existing chart met it.

**Prevention** Before adding functionality, query loom knowledge context and loom map, trace the data through the rendered screen and its tests, and compare existing behavior with the requested outcome. Explain what is already covered. Add only the missing behavior unless the user asks for another placement.

**Fix** The user confirmed that the figures belong on the completion sheet and the existing Statistics screen should stay unchanged.

## Live agent header visual hierarchy

**What happened** The user found the first live header functional but very bland and preferred the redesigned arc with a regular-weight live number.

**Why** Equal-sized numbers above a plain bar gave the current reading no visual priority.

**Prevention** Use scale and placement for hierarchy and inspect in the actual rail with sample data. Keep the primary count at regular weight.

**Fix** A segmented arc surrounds the regular-weight current count with the active mean marked on the arc and the run figures alongside.

## Shared status fixture changes

**What happened** Two plan statistics snapshot tests failed after adding run concurrency. The sample_flow fixture also exceeded the 50-line function limit.

**Why** Both JSON fixtures share the same Rust token builder. Adding one field to a 50-line test helper also triggered the maintainability gate.

**Prevention** Trace fixture_snapshot callers and check test helper lengths when extending shared models.

**Fix** Include matching concurrency in snapshot.json and plan-stats-snapshot.json and extract sample_plan from sample_flow.

## Token mix ring placement

**What happened** The browser preview showed cost rings below the rate at wider widths.

**Why** The responsive row-span-2 utility reset the grid row start. The browser auto-placed the ring after its label and rate.

**Prevention** Check grid placement on both sides of container breakpoints in a browser.

**Fix** Set the grid row start and end together with 1 / 3 on the wide layout.

## Rounding the four token shares

**What happened** The preview showed 2%, 34%, 20% and 45%, totaling 101%.

**Why** Each ring rounded its share independently.

**Prevention** Check the sum of rendered percentages and exercise tiny and idle shares.

**Fix** Use wholePercents for the group when there is spend, with explicit labels for tiny and dominant shares.

## Repeated stage colours in Token flow

**What happened** The user spotted server and docs in identical pink in the preview.

**Why** The chart cycled six colours across sorted plan IDs. The name hash and perceptual separation algorithm only ran for model colours.

**Prevention** Check the rendered palette for the actual series, including sparse subsets of plans longer than six stages. Trace the mapping that supplies both marks and labels.

**Fix** Use the shared name-based swatch allocator for stage IDs and test the collision in the preview fixture.

## Raw volume obscures token mix

**What happened** Sidebar mockups gave raw token volume equal prominence with weighted cost and treated cache-heavy usage as an optional scenario.

**Why** Cache reads routinely dominate volume, compressing the other types.

**Prevention** Evaluate designs on cache-heavy traffic. Size every share by weighted cost and reserve raw rates for numeric labels.

**Fix** The hundred-tile grid uses `costShares` for all four types, splitting tiles at fractional boundaries.
