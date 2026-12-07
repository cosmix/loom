# Global Statistics Followups

> Open items of the statistics view and checks proposed for repeated mistakes

## Reader and Route Limits

- **Check-then-use on planning directories.** `global_stats/quota.rs::has_history_dir` checks `quota/` and `quota/history` with `symlink_metadata` and `read_history` then opens by path; `upkeep.rs` re-resolves `<home>/plan/<key>` the same way. Exploiting it needs a writer with the same uid. Mitigation: open from the key directory's descriptor, as `project_dirs` does for `plan/`.
- **Upkeep rows are uncapped** in count and model-name length, unlike plan hours; a ledger with many distinct models enlarges the response. A cap would be counted in `skipped`.
- **Every request rebuilds the dataset**, and peak memory grows with concurrent requests (up to 1000 parsed records of 1 MiB each). A short cache or one build in flight would bound it.
- **`MAX_PAYLOAD_HOURS` (500,000) is far above the sizing assumption** of tens of thousands; `buildView` makes about nine linear passes per control change. Measure at the cap or lower it.
- **One far-future quota row hides every later row** of that project's history file, because `quota::read_history` drops rows whose `observed_at` does not increase.
- **The remote-bind startup warning** (`commands/status/web/startup.rs`) says the token grants settings (and terminal) access and does not name statistics.

## Page Follow-Ups

- The model mix table has no agents column; `StatsView.models` needs the field first.
- An open plan breakdown adds a second group named "Totals" inside the "Plan breakdown" region; a label prop on `plan-totals.tsx` would separate them.
- Unlayered `.st-table td` padding and `.st-num` alignment in `statistics-charts.css` override the folded `.ledger` cards below 900px for the plans and model mix tables; `statistics-selection.css` already resets this for the day table.
- The metric-row bars carry figures only in hover titles; days outside the window have no text equivalent.
- A one-index weekday or hour selection whose last handle is dragged below the first becomes the full circle, which means "all", and the handles jump to the ends.

## Duplication

`global_stats/upkeep.rs::row` repeats `plan_stats/sanitize.rs::clamp_usage`; `plan_stats/publish.rs::read_archived` repeats the stem-character test of `file_name_for`; `lib/statistics/labels.ts` `plural` repeats `web/src/plan/ui/plural.ts` (a shared `@/lib` module would hold it without coupling the dashboard to `@/plan`).

## Proposed Checks for Repeated Mistakes

Each recurred although a prose rule exists:

- **A new struct field breaks literals outside every worker's files** ([refactor-stragglers](../mistakes/refactor-stragglers.md)). Proposal: `loom plan verify` warns when a stage names a new field on a type and its file table leaves out a file that builds that type, found through the source graph.
- **A `web/src` change reaches the target branch without a rebuilt `web/dist`** ([web dashboard](../mistakes/web-dashboard.md#web-src-fixes-committed-without-rebuilding-web-dist)); a later integration-verify fails on a sibling's stale bundle. Proposal: the commit hook refuses staged non-test `web/src` changes with no staged `web/dist` change.
- **A lazy route's first import runs inside the first test's `findBy` window** ([planner rooms](../mistakes/planner-rooms-and-reviews.md#a-lazy-boundary-outran-findby-under-load)). Proposal: the shared vitest setup preloads the lazy routes, which also covers the frozen `routes/statistics.contract.test.tsx`.
- **A plan names files that were never committed** (the statistics design boards under `doc/plans/mockups/`; [plan authoring](../mistakes/plan-authoring.md)). Proposal: `loom plan verify` fails on a repository path in a plan or brief that `HEAD` lacks and no stage declares as output.
