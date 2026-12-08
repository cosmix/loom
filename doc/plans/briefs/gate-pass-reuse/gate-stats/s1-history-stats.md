# S1: gate run history, plan statistics and the TUI total

Tier: `loom-software-engineer` (sonnet). Runs beside S2. Read `common.md` in this directory first.

Line numbers are as of authoring; locate code by the symbol named beside them.

## Files you own

- `loom/src/host_verify/history.rs` (new), `loom/src/host_verify/tests_history.rs` (new), their `mod` lines in `loom/src/host_verify/mod.rs`
- `loom/src/orchestrator/core/host_jobs.rs`, `loom/src/orchestrator/core/host_jobs_tests.rs` (the existing `#[path]` test module of `host_jobs.rs`)
- `loom/src/plan_stats/gates.rs` (new), `loom/src/plan_stats/tests_gates.rs` (new), their `mod` lines in `loom/src/plan_stats/mod.rs`
- `loom/src/plan_stats/record.rs`, `loom/src/plan_stats/build.rs`, `loom/src/plan_stats/sanitize.rs`
- every `StageStats { ... }` literal: `loom/src/commands/status/ui/tui/plan_overview_tests.rs:39`, `loom/src/daemon/wire_plan_stats_tests.rs:30`, `loom/src/commands/status/web/model_tests_plan_stats.rs:53,101` (and `build.rs:138`)
- `web/src/api/fixtures/plan-stats-snapshot.json`
- `loom/src/commands/status/ui/tui/plan_overview.rs`, `loom/src/commands/status/ui/tui/plan_overview_tests.rs`
- `loom/src/commands/status/ui/tui/plan_overview_format.rs` (`pack_segments`, needed if the totals line exceeds 70 columns)

Read-only: `web/src/**` apart from the fixture, `loom/src/host_verify/store*.rs`, `loom/src/global_stats/**`
(its `stage_digest` reads `StageStats` by field and needs no change).
Frozen contract files, never edited: `loom/src/host_verify/history_contract_tests.rs`,
`loom/src/plan_stats/gates_contract_tests.rs`.

## Public surface (frozen contracts call exactly this)

`loom/src/host_verify/history.rs`, declared `pub mod history;`:

```rust
/// One ended verification host job, as kept for the plan's statistics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateRun {
    pub job_id: String,
    pub kind: JobKind,
    pub state: JobState,
    pub started_at: Option<DateTime<Utc>>,
    pub finished_at: Option<DateTime<Utc>>,
    pub criteria: Vec<GateCriterionRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateCriterionRun {
    pub label: String,
    pub passed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<RunOrigin>,
}

/// File name under `verification/<stage>/`.
pub const HISTORY_FILE: &str = "history.jsonl";
/// Acceptance outcomes kept per run; a run with more keeps its slowest ones (by `duration_ms`,
/// ties by index) and logs how many it dropped with `tracing::warn!`.
pub const MAX_RUN_CRITERIA: usize = 256;

/// Append the ended job to its stage's history. Only terminal Check, Complete and VerdictComplete
/// jobs that are neither contracts-only nor base runs are written. Errors are returned, never
/// panicked; the caller logs them.
pub fn record_ended(work_dir: &Path, record: &JobRecord) -> Result<()>;

/// Every stored run of a stage, oldest first; empty when there is no history.
pub fn read(work_dir: &Path, stage_id: &str) -> Result<Vec<GateRun>>;
```

`loom/src/plan_stats/gates.rs`:

```rust
/// A stage's gate statistics from its run history; `None` when it holds no counted run.
pub(crate) fn gate_stats(runs: &[GateRun]) -> Option<GateStats>;
```

`JobKind`, `JobState` and `JobRecord` are in `loom/src/host_verify/mod.rs`; use their existing serde names.

## Steps

1. **History writer.** `record_ended` writes a line only when
   `matches!(record.kind, JobKind::Check | JobKind::Complete | JobKind::VerdictComplete)`, the state
   is terminal (`record.state.is_terminal()`), and the job is not a contracts-only or base run
   (`!record.contracts && !record.at_base`, fields of `JobRecord` in `loom/src/host_verify/mod.rs`).
   Every other case returns `Ok(())` without a line: `Freeze`, any kind a later plan adds (`Live`,
   `Land`), a `loom check --contracts`, a base run, a queued or running record. Also check how
   `loom check --static` is represented on `JobRecord` and treat a static-only job as not written;
   name the field in your report. Load the job's outcomes
   with `store::load_result(work_dir, &record.stage_id, &record.id)` (`loom/src/host_verify/store.rs:164`),
   falling back to `store::read_progress` (`:139`) when there is no result (a cancelled job). A job
   whose `result.json` cannot be loaded is written with empty criteria (the run and its wall time
   still count) and the load error is logged. Keep only
   outcomes whose label parses as `acceptance-<n>` with `n` a canonical decimal `usize` (the inverse
   of `acceptance_label`, `loom/src/host_verify/child_progress.rs:15`: no sign, no leading zero, no
   suffix; any other label is dropped), at most `MAX_RUN_CRITERIA` (the slowest, see the constant),
   writing the label rebuilt with `acceptance_label(n)` and mapping
   `passed`, `duration_ms`, `origin`. Append with
   `crate::fs::jsonl_spool::append(&root, &relative, &run, RECORD_LIMIT)` (`loom/src/fs/jsonl_spool.rs:17`;
   it refuses symlinks and hard links, locks, and caps the file at 1 MiB):
   `RECORD_LIMIT` is 64 KiB (256 criteria at about 110 bytes each fit). At the spool's 1 MiB cap
   the append fails and the caller logs it with `tracing::warn!` naming the stage: a stage needs
   hundreds of gate runs to reach it, and the loss is in the daemon log, never silent.
   - Validate the stage id with `crate::validation::validate_id(stage_id)?` (`loom/src/validation.rs:58`;
     `store::stage_rel` is private and `validate_job_id` is for job ids), so an id with `..` or `/`
     cannot leave the directory.
   - `relative` is `format!("{}/{stage_id}/{HISTORY_FILE}", store::VERIFICATION_DIR)`.
   - `root` is `std::fs::canonicalize(work_dir)`, as `loom/src/fs/stage_events.rs:69` does; `read`
     uses the same root.
   - The spool creates the parent directory and returns an error at its 1 MiB cap: at the cap the
     run is dropped and the error returned.
   - `read` calls `jsonl_spool::read` (`:101`) and keeps the first line per `job_id`, so a job
     recorded twice counts once.

   Confirm `history.jsonl` is not treated as a job directory by `store::job_ids` (`store.rs:277`) or
   removed by `prune_jobs` (`store/retention.rs:23`); report what you found.

2. **Daemon call site.** `loom/src/orchestrator/core/host_jobs.rs`: add a private free function
   `fn record_gate_run(work_dir: &Path, record: &JobRecord)` next to `log_records`. It calls
   `record_ended`, logs a failure with `tracing::warn!` (stage, job, error) and returns. Call it
   from `tick_host_jobs` (lines 40-60; locate by symbol) where it handles an ended job, before the
   apply (`apply_record`, `loom/src/orchestrator/core/apply_retry.rs:86`). It is a free function,
   not a method: the source graph binds a free call in the same file, and a `self.` call may stay
   unbound. Import with `use crate::host_verify::history::record_ended;` (the source graph binds
   only `crate::` imports and fully qualified calls; the stage has a reachability check from
   `tick_host_jobs`). `tick_host_jobs` is the only place a job's end is observed once; the
   retried-apply path (`settle_host_jobs`, lines 91-100) never calls `record_gate_run`, and neither
   does `apply_record`, which is retried.

3. **Statistics types.** `loom/src/plan_stats/record.rs`: add `GateStats`, `GateCriterion` and the
   `gates` field exactly as `common.md` pins them. Do not change `SCHEMA_VERSION`. The re-exports
   in `loom/src/plan_stats/mod.rs` gain `GateStats` and `GateCriterion` beside the other record types.

4. **`gate_stats`.** Pure function over `&[GateRun]` following decisions 2-4 and 7 and the key table
   in `common.md`. Wall seconds: `(finished_at - started_at).num_seconds().max(0)`, zero when either
   is missing. `slowest[].secs` sums `duration_ms` over outcomes with origin `ran` or no origin, in
   milliseconds, then floors to whole seconds once per label (integer division) so several short
   runs are not each rounded to zero; cached and kept outcomes add nothing to `secs` or to `runs`
   of that entry. Use saturating arithmetic.

5. **Build.** `loom/src/plan_stats/build.rs`: `stage_stats` (lines 137-151) sets
   `gates: gate_stats(&runs)` where `runs` is `crate::host_verify::history::read(work_dir, &stage.id)`
   with an error logged and read as empty. `stage_stats` has no `work_dir` today: read `build`
   (lines 29-47) and `assemble` (62-93) and thread the per-stage histories in as a
   `&BTreeMap<String, Vec<GateRun>>` gathered in `build`, so `assemble` stays pure and its existing
   callers in tests pass an empty map. Call `gate_stats` through a
   `use crate::plan_stats::gates::gate_stats;` import (reachability check from `finish_plan`).
   `assemble` is 31 lines; keep every function at or under 50.

6. **Sanitize.** `loom/src/plan_stats/sanitize.rs`, `sanitize_stage` (lines 113-122) names every
   field: flatten each `slowest[].label` with the helper used for other strings, clamp `wall_secs`
   and each `slowest[].secs` with `clamp_secs` (it takes `i64`; the `u32` counts need none), and
   truncate `slowest` to 3, in the same style.

7. **Literals and fixtures.** Add `gates: None` to the `StageStats` literals listed above, except
   `fixture_stages(server)` in `model_tests_plan_stats.rs:101`, which carries the pinned object.
   The literals also include `loom/src/commands/status/ui/tui/plan_overview_tests.rs` (two
   literals, one near line 39 and the `skipped` one near line 55) and `loom/src/plan_stats/build.rs`
   (near line 138); `rg -n 'StageStats \{' loom/src` is the authority.
   Then run `cargo test --manifest-path loom/Cargo.toml --lib model_tests_plan_stats`: the failing
   test `plan_stats_fixture_matches_serde_output` prints the expected JSON; write it to
   `web/src/api/fixtures/plan-stats-snapshot.json` so the file is byte-for-byte what the existing
   file's formatting convention gives (two-space indent, trailing newline, as now), and confirm
   both fixture tests pass. Only the `server` stage gains a key.

8. **TUI.** `loom/src/commands/status/ui/tui/plan_overview.rs`, `totals()` (about lines 177-188):
   after `exec`, when any stage has `gates`, push
   `labelled("gate", format_elapsed(total_wall), Some(format!("({runs} runs, {failed} failed)")))`
   (`1 run` singular). No stage with gates: no entry. The totals are laid out by `pack_segments`
   (`plan_overview_format.rs`); check the 70-column case in `assert_full_report`
   (`plan_overview_tests.rs:195-201`) still fits. No per-stage gate text in the TUI timeline: its
   duration column is 6 cells. Tests in `plan_overview_tests.rs`: one with gates asserting
   `gate 10m0s` (or what `format_elapsed(600)` prints; read `loom/src/utils.rs:61-69`) and
   `(3 runs, 1 failed)`, one without asserting no `gate` label, and one that renders the totals
   with gate figures at 70 columns (the existing fit test covers only a record without gates). If
   the totals line exceeds 70 columns, adjust `pack_segments` in `plan_overview_format.rs`.

9. **Tests.** `tests_history.rs`: a Check, a Complete and a Freeze job on a temporary work dir give
   two lines; a job with only `progress.jsonl` is recorded; a run of 257 acceptance outcomes whose last is the slowest keeps 256 and that last one among them;
   a run of 65 outcomes keeps all 65; a label `acceptance-3x`, `acceptance-03` or `acceptance-+3`
   is dropped and `acceptance-3` is written as built;
   a stage id with `..` is refused; a contracts-only check and a queued record write nothing; a job
   recorded twice reads as one run; an unloadable result writes a run with empty criteria.
   `tests_gates.rs`: the pinned example's numbers from a hand-built history; empty history gives
   `None`; only Freeze-free input; ties in `slowest` ordered by label; four labels give three
   `slowest` entries; a label whose total is under 1000 ms is left out.
   One test in the existing plan-stats tests proving `build` reads a history file into `gates`
   (see `loom/src/plan_stats/tests_files.rs` for the temporary-work-dir setup).
   `host_jobs_tests.rs`, on the harness of the existing tests
   (`the_tick_runs_a_queued_job_to_its_result`, `an_application_that_fails_twice_is_applied_on_the_third_tick`):
   (a) after the tick ends a job, `history::read` returns exactly one run with that job id;
   (b) in the failing-apply scenario the run count stays 1 across the retried ticks;
   (c) with `verification/<stage>/history.jsonl` made a symlink, the job is still applied.

## Acceptance for this unit

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets --message-format short
cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_history
cargo test --manifest-path loom/Cargo.toml --lib host_verify::history_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::
cargo test --manifest-path loom/Cargo.toml --lib model_tests_plan_stats
cargo test --manifest-path loom/Cargo.toml --lib plan_overview
cargo test --manifest-path loom/Cargo.toml --lib wire_plan_stats
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::host_jobs
```

## Invariants

- One ended job gives at most one history line; a retried apply adds none.
- A history write failure never changes whether or how the job is applied.
- No command text, path or output reaches the history file or the statistics record.
- A statistics record without `gates` parses, and a stage without runs serializes without the key.

## Traps

- `record_ended` runs on the orchestrator's tick thread: one bounded read and one append, nothing else.
- Not recorded, by design: jobs interrupted at a daemon restart (`report_host_job_recovery`), jobs
  cancelled while queued, `retry_runner`/`fail_queued` failures, shutdown cancels, the operator's
  local completion, and jobs that ended while no daemon ran (applied through `apply_pending`, not in
  `ended`). The statistics understate gate time for those. Do not add write paths for them.
- No migration and no compatibility reader for older history shapes.
- File limit 400 lines, function limit 50; `cargo fmt --manifest-path loom/Cargo.toml --all`.
- Never run the whole suite.

## Report

Files changed, each command and result, how `history.jsonl` interacts with `job_ids` and
`prune_jobs`, how `loom check --static` is represented on `JobRecord` (the field name), the exact TUI
text for the pinned example, anything in a frozen contract you believe is wrong.
