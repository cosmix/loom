# Brief: f2s-retry-state

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 3. Wave A, codex astra, algorithmically hard (effort xhigh, hard deadline 1500 seconds). No dependency inside the stage.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test.
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines, functions under 50 lines. No stubs, no TODO. Reuse what exists. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## INVARIANTS (quoted from the stage; hold them in every line you write)

Every failed completion run is charged once to the stage-wide failed-run counter whatever its fingerprint, and a failed check run is charged only when its failing fingerprint (after duration normalization) equals the previous failed run's, so a check fix loop whose failures change is never capped; the stored fingerprint and job id follow every failed run, charged or not, so each job id is charged at most once across apply retries and daemon restarts; approve, reset and retry release every new counter.

## Files you own

- loom/src/models/stage/retry_bounds.rs (new), loom/src/models/stage/retry_bounds_tests.rs (new, declared from retry_bounds.rs with `#[cfg(test)] #[path = "retry_bounds_tests.rs"] mod tests;`)
- loom/src/models/stage/types.rs, loom/src/models/stage/defaults.rs, loom/src/models/stage/mod.rs

## Read-only

- loom/src/models/stage/dispute_budgets.rs (item 4's `DisputeTally` flatten at types.rs line 171 is the pattern to copy: `#[serde(flatten)]`, a struct whose fields are `#[serde(default)]`, defaults.rs builds it with `::default()`).
- Frozen contract file loom/tests/retry_bounds_contracts.rs; never edit it.

## Interfaces pinned

```rust
// models/stage/retry_bounds.rs  (models/stage/mod.rs: pub mod retry_bounds; pub use retry_bounds::{RetryBounds, RunKind, MAX_FAILED_RUNS};)
pub const MAX_FAILED_RUNS: u32 = 8;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind { Completion, Check }
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetryBounds {
    #[serde(default)] pub failed_runs: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub failed_runs_fingerprint: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub failed_runs_job: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub review_release_at: Option<DateTime<Utc>>,
}
impl RetryBounds {
    pub fn failed_runs_after(&self, job_id: &str, kind: RunKind, fingerprint: &str) -> Option<u32>;
    pub fn record_failed_run(&mut self, job_id: &str, kind: RunKind, fingerprint: &str) -> Option<u32>;
    pub fn clear_failed_runs(&mut self, job_id: &str);
    pub fn failed_runs_exhausted(&self) -> bool;        // failed_runs >= MAX_FAILED_RUNS
}
impl Stage { pub fn release_retry_bounds(&mut self, now: DateTime<Utc>); }
// Stage (types.rs, after tally): #[serde(flatten)] pub retry: RetryBounds;  defaults.rs: retry: RetryBounds::default()
```

## Rules (exact)

- `failed_runs_after(job, kind, fp)`: the count `failed_runs` holds once the job is applied. Same job id as `failed_runs_job`: `Some(failed_runs)` when `failed_runs > 0`, else `None`. Otherwise `Completion`: `Some(failed_runs.saturating_add(1))` whatever `fp`; `Check`: `Some(failed_runs.saturating_add(1))` when `Some(fp) == failed_runs_fingerprint.as_deref()`, else `None`. It never mutates.
- `record_failed_run`: a repeated job id changes nothing and returns `failed_runs_after`'s answer. Otherwise compute `failed_runs_after`; when `Some(n)` set `failed_runs = n`; then, for EVERY run, counted or not, set `failed_runs_fingerprint = Some(fp)` and `failed_runs_job = Some(job_id)`; return the computed answer.
- `clear_failed_runs(job_id)`: `failed_runs = 0`, `failed_runs_fingerprint = None`, `failed_runs_job = Some(job_id)` (a retried application of a passing run clears once).
- `release_retry_bounds(now)`: `failed_runs = 0`, fingerprint `None`, job `None`, `review_release_at = Some(now)`.

## Steps

1. Write `retry_bounds.rs` per the pinned interface and rules; add the field to `Stage` (types.rs, after `tally`, with a `///` doc) and `defaults.rs`; export from `mod.rs`.
2. Unit tests (pure, in retry_bounds_tests.rs): a Completion run counts whatever its fingerprint; a Check run with the stored fingerprint counts and one with another fingerprint does not; the first Check run (nothing stored) does not count but stores its fingerprint, so an identical second one counts; a Check loop after a different Completion failure is bounded from its second identical run (the Completion run stored its fingerprint); a repeated job id counts once for a counted run and for an uncounted run (retried uncounted check run must not count on its second application); saturation at `u32::MAX`; `failed_runs_exhausted` flips at 8; a stage file without the keys (YAML/markdown round trip through the existing stage serializer, as `dispute_budgets.rs` tests do for `tally_keys_stay_top_level_in_the_stage_file`) loads with all defaults and a default stage serializes none of the four keys; keys stay top-level; `release_retry_bounds` zeroes the run fields and sets `review_release_at`.

## Traps

- Do not store the fingerprint only when a run charges: a check loop that follows a different completion failure would never be bounded.
- Do not clear `review_release_at` anywhere except by setting it in `release_retry_bounds`.
- Other rows edit other files at the same time; a compile error elsewhere is their in-flight edit. Rerun once, then report.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib -- models::stage::retry_bounds
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts; signatures as written; tests added and result; anything unresolved.
