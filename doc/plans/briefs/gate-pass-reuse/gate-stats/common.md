# Gate statistics: shared decisions and the pinned wire shape

Both workers of the `gate-stats` stage read this first. Line numbers are as of authoring; locate code by the symbol named beside them.

## What is being added

A finished plan's statistics record says, per stage, how much time went to verification host jobs
(`loom check`, `loom stage complete` and the daemon's verdict completion), how many of those runs
failed, and which criteria cost the most. The operator reads it in the plan overview (web dialog,
statistics plan detail, TUI) to decide which criteria to narrow.

## Decisions

1. Host job directories are pruned to three per stage (`loom/src/host_verify/store/retention.rs:15`),
   so the daemon appends one line per ended job to `verification/<stage>/history.jsonl` when it
   observes the job's end. The statistics are built from that file.
2. Jobs counted: `record_ended` writes a line only when
   `matches!(record.kind, JobKind::Check | JobKind::Complete | JobKind::VerdictComplete)`, the state
   is terminal (`record.state.is_terminal()`) and the job is not a contracts-only or base run
   (`!record.contracts && !record.at_base`, fields of `JobRecord`). Every other case returns
   `Ok(())` without a line: `Freeze`, any kind a later plan adds (`Live`, `Land`), a
   `loom check --contracts`, a base run, a queued or running record. `read` keeps the first line
   per `job_id`, so a job recorded twice counts once.
3. A run's wall time is `finished_at - started_at`; a job that never started counts zero.
4. A run failed when its state is not `Passed`. Cancelled and interrupted runs count as runs and as failed.
5. Criteria are identified by label only (`acceptance-3`). Command text never enters the record:
   it can hold paths, and the record is copied to the user-level statistics directory.
6. `schema_version` stays `1`. The new field is optional on both sides, and a record without it
   (every record already on disk) parses unchanged. No migration.
7. Only acceptance outcomes (label `acceptance-<n>`) feed the criterion counts and the slowest list.
8. Not recorded, by design: jobs interrupted at a daemon restart (`report_host_job_recovery`),
   jobs cancelled while queued, `retry_runner`/`fail_queued` failures, shutdown cancels, the
   operator's local completion, and jobs that ended while no daemon ran. The statistics understate
   gate time for those; no extra write path is added.

## Pinned wire shape

`StageStats` gains one optional key, absent when the stage had no counted run:

```json
"gates": {
  "runs": 3,
  "failed": 1,
  "wall_secs": 600,
  "criteria_run": 14,
  "criteria_cached": 5,
  "criteria_kept": 4,
  "slowest": [
    { "label": "acceptance-3", "secs": 410, "runs": 2 }
  ]
}
```

| Key | Meaning |
| --- | --- |
| `runs` | counted host jobs of the stage |
| `failed` | those whose state is not `passed` |
| `wall_secs` | sum of each run's wall time, whole seconds |
| `criteria_run` | acceptance outcomes with origin `ran` (an outcome without an origin counts here) |
| `criteria_cached` | acceptance outcomes with origin `cached` |
| `criteria_kept` | acceptance outcomes with origin `kept` |
| `slowest` | at most 3 labels by total time over all runs, descending, ties by label; `secs` sums `duration_ms` over outcomes with origin `ran` or no origin, in milliseconds, then floors to whole seconds (cached and kept outcomes add nothing to `secs` or to `runs` of that entry); `runs` is the number of those outcomes that carried a duration; a label with zero total is left out |

All numbers are non-negative integers. `slowest` is always present inside `gates` (possibly empty).

Rust (`loom/src/plan_stats/record.rs`):

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateStats {
    pub runs: u32,
    pub failed: u32,
    pub wall_secs: i64,
    pub criteria_run: u32,
    pub criteria_cached: u32,
    pub criteria_kept: u32,
    pub slowest: Vec<GateCriterion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateCriterion {
    pub label: String,
    pub secs: i64,
    pub runs: u32,
}
```

and on `StageStats`: `#[serde(default, skip_serializing_if = "Option::is_none")] pub gates: Option<GateStats>,` as the last field.

TypeScript: `gateCriterionSchema` and `gateStatsSchema` live in the new `web/src/api/schema-gates.ts`
(both `.strict()`, numbers `z.number().int().nonnegative()`); `web/src/api/schema.ts` imports them and
keeps `gates: gateStatsSchema.optional()` on `planStageStatsSchema`.

## Fixtures

The Rust fixture stage `server` (`fixture_stages` in
`loom/src/commands/status/web/model_tests_plan_stats.rs`) and the web sample stage `server`
(`web/src/components/plan-overview/sample-record.ts`) both carry exactly the `gates` object above.
The other fixture stages carry none. `web/src/api/fixtures/plan-stats-snapshot.json` is the serde
output of the Rust fixture and is owned by S1; S2 never edits it.

## Display text (both surfaces use these words)

- Label: `Gate time` (web tile), `gate` (TUI totals).
- Plan total: sum of `wall_secs` over stages; sub text `<runs> runs, <failed> failed` (`1 run`, singular).
- No stage has `gates`: the web tile shows the existing empty mark (`EMPTY` in `plan-totals.tsx`) with sub text `no gate runs recorded`; the TUI omits the `gate` entry.
- Per stage (web timeline tooltip and screen-reader text): `Gate 10m in 3 runs, 1 failed; slowest acceptance-3 6m`. With no failures the `, 1 failed` part is left out; with an empty `slowest` the part after the semicolon is left out.
