# Brief: w1b-park

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 8. Wave B, codex astra, algorithmically hard (effort xhigh, hard deadline 1500 seconds). Starts after m0-mechanical-foundation (`CompletionEscalation::{NoProgress, ReviewNoProgress}`), f1b-review-churn (`verify::review::churn`) and f2s-retry-state (`stage.retry`) have reported. Runs in parallel with `w1a-monitor-detection` (detection side, emits the events).

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test (the park tests belong to a later row; your own `no_progress_tests.rs` holds only tests that need no running orchestrator).
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines (`park.rs` is 397: step 1 comes first), functions under 50 lines. No stubs, no TODO. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## INVARIANTS (quoted from the stage; hold them in every line you write)

A park re-checks its cause on the freshly loaded stage and goes through the writer-takedown path that waits while a child is active; counted review rounds are the `counts_for_gate()` rounds harvested after `review_release_at`, and `ReviewChurn.open` is the length of `store::open_among` over the same inputs `verify/review/gate.rs` `check` reads, so a stage parks only when the fourth counted round leaves a finding open; approve, reset and retry release every new counter (a stage parked for `NoProgress` keeps `failed_runs` at 8 until one of them releases it; do not zero it in the park).

## Files you own

- loom/src/orchestrator/core/loop_recovery/park.rs
- loom/src/orchestrator/core/loop_recovery/no_progress.rs (new), loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs (new, `#[cfg(test)] #[path = "no_progress_tests.rs"] mod tests;` in no_progress.rs)
- loom/src/orchestrator/core/loop_recovery/child_disposition.rs (new)
- loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs (new; declare it in `loop_recovery/mod.rs` as `#[cfg(test)] mod park_no_progress_tests;` beside `park_tests`, with one pure test: `failed_runs_reason` of a default in-memory `Stage` is `None`. The later row `c2` extends this file with the fixture-backed park cases; it must exist and compile before you report)
- loom/src/orchestrator/core/loop_recovery/mod.rs (declare `mod child_disposition;`, `mod no_progress;` and the test module above)

## Read-only

- loom/src/orchestrator/core/loop_recovery/park_tests.rs and park_disposition_tests.rs (`m0` sweeps the `held: false` literals of `park_tests.rs`; the new park cases go to `park_no_progress_tests.rs`, which you create; `park_tests.rs` pins `2 verified attempts`: that text stays for blocker escalations), loom/src/orchestrator/monitor/events.rs.
- loom/src/verify/review/churn.rs (`load_review_churn`, `ReviewChurn::{exhausted, park_reason}`), loom/src/models/stage/retry_bounds.rs, loom/src/host_verify/store.rs (`job_dir`, `load_result`).
- Frozen contract file loom/tests/retry_bounds_contracts.rs; never edit it.

## Interfaces pinned

```rust
// loop_recovery/no_progress.rs
pub(super) fn failed_runs_reason(stage: &Stage, work_dir: &Path) -> Option<String>;   // Some when stage.retry.failed_runs_exhausted()
pub(super) fn review_rounds_reason(stage: &Stage, work_dir: &Path) -> Result<Option<String>>; // Some(ReviewChurn::park_reason) when load_review_churn(..).exhausted()
// loop_recovery/child_disposition.rs: the free function session_child_disposition moved verbatim from park.rs (same signature, pub(super))
```

## Steps

1. Move the free function `session_child_disposition` (park.rs, near line 257, with the imports only it uses) into child_disposition.rs, declared in loop_recovery/mod.rs; the two methods `session_child_disposition` and `session_child_disposition_in` in `impl Orchestrator` keep calling it. No behaviour change. After the move park.rs is under 360 lines. Check: `cargo test --lib -- orchestrator::core::loop_recovery::park_disposition_tests` compiles and passes unchanged (pure tests only).
2. `no_progress.rs`: the two functions above. The failed-run reason text (exact):
   `run limit: <n> failed runs counted against this stage since its last release (every failed completion run counts; a check run counts when its failure repeats the previous failed run's); last failing criteria <labels>; last job <id>, logs in <job dir>. Fix the plan or the code, then approve (fresh session; failed-run, review and dispute budgets released), force-complete or reject the review`
   `<n>` is `stage.retry.failed_runs`; `<id>` is `stage.retry.failed_runs_job` (or `unknown`); `<labels>` are the failing labels of that job's result (`host_verify::store::load_result` on the stage's job id, joined by `, `; `unknown` when the result cannot be read or the job id is missing); `<job dir>` is `host_verify::store::job_dir(work_dir, stage_id, job_id)` shown relative to the work dir's parent when possible, else as is. The review reason is `ReviewChurn::park_reason(&stage.id)`; `review_rounds_reason` returns `Ok(None)` when not exhausted and for a stage that is not plan version 2.
3. `park.rs` `current_completion_failure`: for `NoProgress` and `ReviewNoProgress`, reload the stage (as it does today), require `Executing` and the same session (stale event: `Ok(None)`), then re-check the cause with `no_progress::failed_runs_reason` / `review_rounds_reason` on that FRESH stage and the disk; `None` means the cause was released (approve, reset, retry, or the review moved) and nothing parks. For these two causes return the reason text; the existing path for blocker escalations (checkpoint blocker, `CapacityExhausted`) is unchanged. Thread the cause to `park_completion` with one private enum in park.rs (`CompletionFailure { Blocker(String), Reason(String) }` or equivalent): `park_completion` uses a `Reason` unchanged as the stage's review reason and keeps `completion blocked <fingerprint> after <n> verified attempts: <code>; fix it, then approve, force-complete or reject the review` for a `Blocker`.
4. The park goes through the existing writer-takedown path in `on_completion_blocker` (`session_child_disposition`: Active child waits, Unknown escalates ownership, NoChildren retires the writer then parks). Do not add a second path and do not write the stage status anywhere but `set_completion_review`.
5. `no_progress_tests.rs` (no running orchestrator): both reason texts; `failed_runs_reason` is `None` at 7 and `Some` at 8; labels fall back to `unknown` when the result is unreadable; the job dir appears in the text; `review_rounds_reason` is `None` for a stage with fewer than four counted rounds (write ReviewRound JSON files with the store helpers the way `loom/src/verify/review/store_tests.rs` does, in a `tempfile` work dir) and `Some(park_reason)` with four counted rounds and a finding open; a plan version 1 stage returns `Ok(None)`.

## Traps

- Check-then-use: the event can be stale by the time it is handled. The fresh re-check in step 3 is the guard; keep it and do not read the stage once and reuse it across the takedown.
- `park.rs` must end at or under 400 lines: step 1 first.
- Do not edit `events.rs`, `completion_blockers.rs` or any `*_tests.rs` other than `no_progress_tests.rs`.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::core::loop_recovery::no_progress orchestrator::core::loop_recovery::park_disposition_tests
cargo clippy --manifest-path loom/Cargo.toml --lib -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts (park.rs before and after); the enum you used to thread the cause; the texts as written; any window between observation and park that the fresh re-check does not close; anything unresolved.
