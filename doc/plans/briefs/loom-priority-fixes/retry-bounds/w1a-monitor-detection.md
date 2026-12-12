# Brief: w1a-monitor-detection

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 7. Wave B, codex astra, algorithmically hard (effort xhigh, hard deadline 1500 seconds). Starts after m0-mechanical-foundation (`CompletionEscalation::{NoProgress, ReviewNoProgress}`), f1b-review-churn (`verify::review::churn`) and f2s-retry-state (`stage.retry`) have reported. Runs in parallel with `w1b-park` (park side).

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test (the scan tests belong to a later row).
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines, functions under 50 lines. No stubs, no TODO. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## INVARIANTS (quoted from the stage; hold them in every line you write)

Counted review rounds are the `counts_for_gate()` rounds harvested after `review_release_at`, never compared by round number, and `ReviewChurn.open` is the length of `store::open_among` over the same rounds, rulings and carried findings `verify/review/gate.rs` `check` reads, with no severity filter and no suggestion counted, so the cap's open finding is exactly the gate's open finding and a stage parks only when the fourth counted round leaves one open; a park re-checks its cause on the freshly loaded stage (that is `w1b-park`'s half; your half must emit an event only, never park).

## Files you own

- loom/src/orchestrator/monitor/completion_blockers.rs
- loom/src/orchestrator/monitor/review_churn_watch.rs (new)
- loom/src/orchestrator/monitor/mod.rs (declare `mod review_churn_watch;`)
- loom/src/orchestrator/monitor/no_progress_scan_tests.rs (new; declare it in `completion_blockers.rs` as `#[cfg(test)] #[path = "no_progress_scan_tests.rs"] mod no_progress_scan_tests;` and give it one pure test: a small pure helper builds the failed-run `Observation` from an in-memory `Stage`, and the test asserts that `failed_runs` 8 with no `failed_runs_fingerprint` yields fingerprint `failed-runs` and repeat 8. The later row `c2` extends this file with the fixture-backed scan cases; it must exist and compile before you report)

## Read-only

- loom/src/orchestrator/monitor/events.rs (the two variants exist), loom/src/orchestrator/monitor/core.rs (owns `CompletionBlockerWatch::default()`; do not edit: your new field must be `Default`), loom/src/orchestrator/monitor/completion_blockers_tests.rs (the `m0` row sweeps its `held: false` literals; the new scan tests go to `no_progress_scan_tests.rs`, which you create).
- loom/src/verify/review/churn.rs (`load_review_churn`, `ReviewChurn::exhausted`), loom/src/verify/review/store.rs (`next_round(work_dir, stage_id) -> Result<u32>`), loom/src/models/stage/retry_bounds.rs (`stage.retry.failed_runs_exhausted()`, `failed_runs`, `failed_runs_fingerprint`, `review_release_at`).
- Frozen contract file loom/tests/retry_bounds_contracts.rs; never edit it.

## Interfaces pinned

```rust
// review_churn_watch.rs
#[derive(Default)]
pub(super) struct ReviewChurnWatch { /* per stage id: the cache key and the last ReviewChurn */ }
impl ReviewChurnWatch {
    /// Cached churn: recomputed only when (next_round, review_release_at) changes.
    pub(super) fn churn(&mut self, stage: &Stage, work_dir: &Path) -> Option<ReviewChurn>;
}
// completion_blockers.rs: CompletionBlockerWatch gains a private field `review: ReviewChurnWatch`
```

## Steps

1. `ReviewChurnWatch::churn`: key = `(store::next_round(work_dir, &stage.id)?, stage.retry.review_release_at)`. When the key equals the cached one return the cached `ReviewChurn`; otherwise call `load_review_churn(work_dir, &stage.id, stage.retry.review_release_at)`, store key and result, return it. On any error (from `next_round` or the load) log once per stage and key with `tracing::warn!` and return `None` (treated as not exhausted for that tick; do not cache the failure so the next tick retries). A scoped round advances `next_round` too, so a scoped round that closes the last finding changes the key and clears the cap on the next tick. Drop a stage's cache entry when the stage is no longer scanned (take the `retained` set the scan already builds).
2. `scan_stage` in completion_blockers.rs: after the `Executing`-with-session check and BEFORE the checkpoint read (so an unreadable checkpoint cannot hide the cap):
   - `stage.retry.failed_runs_exhausted()` gives `Observation { session_id, fingerprint: stage.retry.failed_runs_fingerprint or "failed-runs", repeat_count: stage.retry.failed_runs, escalation: Some(CompletionEscalation::NoProgress) }`;
   - else, only when `stage.plan_version == 2`, `self.review.churn(stage, work_dir)` and `churn.exhausted()` give `Observation { session_id, fingerprint: format!("review-round-{}", last counted round number), repeat_count: churn.counted, escalation: Some(CompletionEscalation::ReviewNoProgress) }`.
   - For either observation do exactly what the checkpoint path does after `classify`: `retained.insert`, `scan.owned_stage_ids.insert`, and push `observation.event(..)` only when the latch changed (the latch holds the last emitted observation). Return without reading the checkpoint.
   - When neither fires, the existing checkpoint path runs unchanged. A stage whose cap was released (retry fields zeroed, `review_release_at` moved) falls back to the existing path on the next tick.
   - Factor the shared tail of `scan_stage` into a helper so `scan_stage` stays under 50 lines.

## Traps

- The scan runs every tick: never read review rounds from disk without the key check.
- The observation can be stale by the time its event is handled (an operator approved in between). The park row re-checks on a fresh load; do not try to guard that here.
- Do not touch `park.rs`, `events.rs` or `core.rs`.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo clippy --manifest-path loom/Cargo.toml --lib -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts; signatures as written; where the cache lives; anything unresolved.
