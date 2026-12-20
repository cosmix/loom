# Plan DAG analysis: stage edges and four schedule estimates for six plans

- Question: Why does each dependency edge between stages exist in six real plans, and how long would each plan take under four alternative schedules?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

I analysed the six plans read-only. The analysis code ran inline through `python3 -c` and was not kept.

**Classes.** R means a registry, ledger, generated or documentation path. S means a real symbol dependency. I means a real implementation file that both stages edit. Shared-test files appeared only alongside I files.

**Unit graph.** The unit graph (parsed from worker tables) has two variants. L has file-overlap edges only. U adds an edge from every unit of an upstream stage to a unit whose own brief names that stage. U is an upper bound.

## agy-support (28 units)

| Edge | Shared paths (stage-level; unit-level) | Verdict |
|---|---|---|
| boundary→worker-lane | boundary/**, teardown.rs, supervisor/mod.rs, proxy/mod.rs; unit-level only supervisor/mod.rs | S+mod.rs. `w2-supervisor.md:48`: "From stage agy-boundary (merged before this stage…)" |
| worker-lane→lane-guidance | none | S. `w1-signal-renderer.md:31` uses `Implementer::Agy`, `includes_agy()` |
| worker-lane→reviewer-backends | web/dist (generated) | R. Its briefs use `crate::agy::print` from boundary and have no hit for worker-lane symbols |
| lane-guidance→quota | README.md | R. Quota uses `crate::agy::agy_lane` from boundary; guidance contributes only wording that names a section |
| reviewer-backends→quota | web/dist, help `topics.ts` and its test | R |
| quota→accounting | tokens/model.rs, token-schema.ts, 2 fixtures, schema.ts, dist, README | S+I. `w3-usage-provider.md:165`: "(agy-quota gives the "agy" quota" |

- **Unit graph:** chain 3 units (L) or 4 (U), max width 20 (L) or 16 (U).
- **R-only file edges:** 4, all dist or README: worker-lane w5 → quota w3 and accounting w5, and lane-guidance w3 → quota w3 and accounting w3.
- **Estimates in minutes:** (i) 385. (ii) 183–352. (iii) 309–459. (iv) 181–361.

## code-quality-remediation (76 units)

| Edge | Shared paths | Verdict |
|---|---|---|
| removals→layering | src/**, tests/**; unit-level 16 impl, 5 tests, 5 registry | I (prose: "deletions touch files in every later stage's territory") |
| layering→plan-server | status/web/** impl, 6 test files | S (moved import paths) + I |
| plan-server→orchestrator-core | `pressure/driver/step.rs` | I (one file) |
| confinement→orchestrator-core | cache.rs, contents.rs, baseline; unit-level none | I, stage-level only |
| layering→confinement | os_confine/**, sandbox/**, lib.rs, baseline; unit-level: lib.rs, criteria/mod.rs, prerequisites.rs | S+I (the stage justifies it as moved confinement code) |
| orchestrator-core→hook-engine | stage-level 26 paths; unit-level only `cli/dispatch.rs` | R |
| hook-engine→shared-types | unit-level `loom-hooks/_stage_lookup.sh` | I (one shell file) |
| shared-types→registry-safe-io | stage_loading.rs, tokens/tail.rs | I |
| registry-safe-io→file-shape | 18 impl, baseline | I |
| file-shape→test-suite | 20 impl globs, baseline | I |
| removals→web | none | S (drops a deleted session type from the client schema) |

- **Unit graph:** chain 7 (L) or 7 (U), max width 36 or 34.
- **File edges:** 289 in total, of which 11 are R-only (`lib.rs`, `fs/mod.rs`, `dispatch.rs`, `worktree/mod.rs`, `types.rs`) and 27 more are R-or-test-only.
- **Estimates:** (i) 936 actual, 693 by the stage-count model. (ii) 408–741. (iii) 465–761. (iv) 317–534.

## hosted-live-collaboration (18 units)

| Edge | Shared paths | Verdict |
|---|---|---|
| spike→documents | live/**, package.json, bun.lock; unit-level `live/mod.rs` | S (merge core) |
| documents→writing | 24 paths; unit-level `edit-body.tsx`, `edit-panels.tsx` | S+I. `w1-writer.md:7`: "both use `LiveDocs` and `LiveEvents` from live-documents" |
| writing→presence | 12 registry, fixture and `schema.ts` paths; unit-level none | R. The plan's prose: "shares registration files with writing and versions" |
| presence→versions | `reading-column.tsx`, registries | S+I (`personColour`, palette) |
| versions→quality-runs | none | S (the journeys drive all merged features; `w2-load.md:26`) |

- **Unit graph:** chain 3 (L) or 4 (U), max width 15 or 11.
- **R-only file edges:** 1 (`live/mod.rs`).
- **Estimates:** (i) 893 actual, 462 by the model. (ii) 186–346. (iii) 263–423. (iv) 131–249.

## native-codex-workers (21 units)

| Edge | Shared paths | Verdict |
|---|---|---|
| core→runtime | `native_worker/**`, mod.rs | S (`r0-scaffold-control.md:103`, `read_cancel` signature) |
| runtime→ingress | mod.rs ×2 | S (needs `supervisor::run_from_dir`) |
| core→consumers | none | S |
| ingress→doctrine, consumers→doctrine | none | R. The plan says the text names commands that exist only after those stages |

- **Unit graph:** chain 3 (L) or 3 (U), max width 18 for both.
- **R-only file edges:** 3, all `mod.rs`.
- **Estimates:** (i) 308 by the model. (ii) 281–407. (iii) 214–340. (iv) 157–283.

## planner-follow-ups (23 units)

| Edge | Shared paths | Verdict |
|---|---|---|
| follow-ups-core→summary-fragments | `summary/store.rs`, 4 tests, 2 docs | S+I |
| planner-visual→summary-fragments | `fold-handle.tsx`, `concept-runs.css` | S+I (tokens) |
| summary-fragments→chat-hearth | `summary_codex.md` only | R |
| follow-ups-core→chat-hearth | `opening.rs`, `start.rs`, `turn-footer.tsx`, 12 tests | S+I |
| planner-visual→chat-hearth | DESIGN.md | S (tokens) |
| follow-ups-core→built-and-new | `checklist.rs`, `start.rs`, `run-page.tsx` | S+I. `s1-wire-and-start.md:16`: "The run review parser is follow-ups-core's" |
| chat-hearth→built-and-new | `start.rs`, `panel.tsx` | S+I |

- **Unit graph:** chain 4 for both, max width 13 or 11.
- **R-only file edges:** 3 (`summary_codex.md`, `section_08.md`, DESIGN.md).
- **Estimates:** (i) 308. (ii) 198–336. (iii) 330–468. (iv) 186–346.

## feat-planner-13 (15 units)

| Edge | Shared paths | Verdict |
|---|---|---|
| session-and-wire→shell-and-spine | `web/src/plan/**` (broad glob) | S+I (wire and `plan_rows`) |
| shell-and-spine→pages-and-reading | `run-page.tsx`, `router.tsx`, … | S+I. `pages-and-reading.md:3`: "DESIGN.md (from the merged `shell-and-spine` stage)" |
| pages-and-reading→chat-redesign | `files/doc-heading-view.tsx` | I (one file) |

- **Unit graph:** chain 4 for both, max width 10 for both.
- **R-only file edges:** none.
- **Estimates:** (i) 308. (ii) 146–251. (iii) 291–381. (iv) 156–246.

## Aggregate (37 standard-to-standard edges)

- **R only:** 8 (agy 3, cqr 1, hlc 1, ncw 2, pfu 1, fp13 0).
- **S only:** 9 (agy 2, cqr 1, hlc 2, ncw 3, pfu 1).
- **Real shared implementation file:** 20. Of these, 12 also carry a symbol dependency and 8 are I only (cqr 7, fp13 1).
- **Ratio of (i) to each schedule, summed over the six plans:** (i) totals 3138, using actual for cqr and hlc. The lo and hi columns give the ratio at the low and high review-overhead assumption.

| Schedule | Total minutes (low–high) | Ratio (i) to schedule (low–high) |
|---|---|---|
| (ii) | 1402–2433 | 2.2 to 1.3 |
| (iii) | 1872–2832 | 1.7 to 1.1 |
| (iv) | 1128–2019 | 2.8 to 1.6 |

By plan, (iv) gives roughly 2.1 to 1.1 for agy, 3.0 to 1.8 for cqr, 6.8 to 3.6 for hlc, 2.0 to 1.1 for ncw, 1.7 to 0.9 for pfu and 2.0 to 1.3 for fp13. Against the 693-minute and 462-minute model values instead of the actuals, cqr and hlc fall to 2.2–1.3 and 3.5–1.9.

## How the estimates were built

- **(i)** For cqr and hlc the figure is the measured wall clock from the first implementation stage start to the last implementation stage completion in `~/.loom/stats/plans`: 936 and 893 minutes. For the other four plans it is the declared stage depth times 77 minutes.
- **Contract and unit durations:** Contract is 10 minutes per stage in (ii) and (iii), and 20 minutes once in (iv). Unit durations are assumed by tier: codex 10, sonnet 12, haiku 6, opus 30, fable 25. Codex sessions in `~/.codex/sessions` for cqr and hlc showed medians of 4–16 minutes and a maximum of about 21.
- **Verification, review and completion (V):** The low value is 45+2n minutes, capped at 200, where n is the number of units. The high value is the larger of 45 minutes per merged stage and min(400, 45+8n).
- **(ii)** Stages are merged into components wherever any unit-level file overlap exists. A component costs contract plus the weighted unit-DAG path plus V. Symbol-only edges stay between components.
- **(iii)** Stages with an outgoing S or I edge merge into one foundation stage. The remaining stages run in parallel, followed by a 77-minute wiring stage (none for ncw).
- **(iv)** The estimate is the weighted unit-DAG path plus 20 contract minutes plus one end pass. The low value uses the L graph; the high value uses the U graph.

## Weak points

- **V is the weakest assumption.** hook-engine spent about 265 of its 337 minutes outside implementation: its 10 units took at most 49 minutes each (the longest was a Claude subagent). A flat formula cannot capture that, and every ratio depends on V.
- **No per-unit transcript durations were mapped to units.** No stats exist for agy-support (running), native-codex-workers, planner-follow-ups or feat-planner-13. Their (i) values use the 77-minute median. hlc stages averaged about 149 minutes, so that median probably understates (i) for those plans.
- **The U graph guesses at symbol edges.** It reads only each unit's own brief (not `common.md`) and links to all units of a named upstream stage.
- **The S and I verdicts are mine.** They rest on brief greps and prose. A `mod.rs` that holds real code is counted as R (agy `supervisor/mod.rs`).
- **cqr's I edges come partly from broad globs** such as `src/**`.
- **cqr's confinement→orchestrator-core overlap appears only in the stage `files:` list.** No unit owns those files.
- **(iii) is sensitive to my foundation rule.** It places nearly every stage in the foundation, so it falls below (ii) and gains little over (i). It could look better under a different split of shared files.
