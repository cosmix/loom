# Brief: f2c-charge-sites

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 6. Wave B, codex astra, algorithmically hard (effort xhigh, hard deadline 1500 seconds). Starts after m0-mechanical-foundation (`held`), f2s-retry-state (`RetryBounds`), f3-excerpt-fingerprint (`failing_fingerprint`, `excerpt::REJECTION_FILE`) and w5-freeze-give-up (`freeze::refused_note`, `freeze::WRITER_GONE`) have reported.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test (the apply-path tests belong to a later row).
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines (`apply.rs` is 339), functions under 50 lines. No stubs, no TODO. Reuse what exists. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## INVARIANTS (quoted from the stage; hold them in every line you write)

Every failed completion run is charged once to the stage-wide failed-run counter whatever its fingerprint, and a failed check run is charged only when its failing fingerprint (after duration normalization) equals the previous failed run's, so a check fix loop whose failures change is never capped; the stored fingerprint and job id follow every failed run, charged or not, so each job id is charged at most once across apply retries and daemon restarts; approve, reset and retry release every new counter.

## Files you own

- loom/src/host_verify/churn.rs (new; declared from apply.rs as `#[path = "churn.rs"] mod churn;`, the way apply.rs declares `apply_waiting_tests.rs`). It has no test file of its own: a later row tests it through `apply_finished`.
- loom/src/host_verify/apply.rs

## Read-only

- loom/src/models/stage/retry_bounds.rs (`RetryBounds`, `RunKind`, `MAX_FAILED_RUNS`), loom/src/host_verify/run_fingerprint.rs, loom/src/host_verify/excerpt.rs, loom/src/host_verify/freeze.rs, loom/src/host_verify/apply_rejection.rs (`record_failure`, `record_rejection`, both `pub(super)`; do not edit), loom/src/host_verify/store.rs (`job_dir`, `save_job_file`, `load_job_file`, `load_result`, `read_progress`), loom/src/fs/stage_store.rs (`update_stage`), loom/src/models/dispute.rs (`strip_control`: read its signature with `loom map --find-all strip_control` before use).
- Frozen contract file loom/tests/retry_bounds_contracts.rs; never edit it.

## Interfaces pinned

```rust
// host_verify/churn.rs
pub(crate) fn charge_failed_run(work_dir: &Path, record: &JobRecord, outcomes: &[CriterionOutcome], error: Option<&str>) -> Result<u32>;
pub(crate) fn charge_check(work_dir: &Path, record: &JobRecord) -> Result<Applied>;
pub(crate) fn clear_failed_runs(work_dir: &Path, record: &JobRecord) -> Result<()>;
pub(super) fn failed(work_dir: &Path, stage: &Stage, session: &Session, record: &JobRecord) -> Result<Applied>;
pub(super) fn reject(work_dir: &Path, stage: &Stage, record: &JobRecord, result: &JobResult, reason: &str) -> Result<Applied>;
// host_verify/apply.rs: COMPLETING_SESSION_TYPES becomes pub(super)
```

## Rules (exact)

- `charge_failed_run`: `update_stage(&record.stage_id, work_dir, ..)`; fingerprint = `failing_fingerprint(outcomes, error)` or the fixed text `no-failing-criterion` when it is `None`; call `stage.retry.record_failed_run(&record.id, RunKind::Completion, &fp)`; return `stage.retry.failed_runs` afterwards.
- `charge_check`: return an `Applied::Ignored(reason)` naming why when any of these fails: the job is `Failed`; it is not a contracts run and not an `at_base` run (read the `JobRecord` fields); the session owns the stage as one of `COMPLETING_SESSION_TYPES` (Stage or Knowledge; use `owns_stage_as` as `apply_failed` does); the stage is `Executing`. Load the job result (fall back to `read_progress` like `record_failure`), compute `failing_fingerprint`; `None` charges nothing. Otherwise `record_failed_run(&record.id, RunKind::Check, &fp)` under `update_stage` and return `Applied::Ignored("failed check counted: <n> of 8")` when it returned `Some(n)` or `Applied::Ignored("failed check not counted: its failure differs from the previous failed run's")` when `None`. `describe` prints an `Ignored` reason as the marker text.
- `clear_failed_runs`: `update_stage`, `stage.retry.clear_failed_runs(&record.id)`.
- `failed`: call `apply_rejection::record_failure(work_dir, stage, session, record)?` FIRST (it writes the checkpoint), THEN `charge_failed_run` with the same result's outcomes and error (load them as `record_failure` does), then return the `Applied` it returned. A charge failure returns the `Err`, so `apply_finished` is retried; the retry rewrites the same attempt (same evidence nonce) and the charge is idempotent by job id.
- `reject`: build the text of `reason` with control characters stripped except `\n` and `\t` (`crate::models::dispute::strip_control(s, &['\n', '\t'])`), write it with `store::save_job_file(work_dir, &record.stage_id, &record.id, excerpt::REJECTION_FILE, ..)` BEFORE the checkpoint, then call `apply_rejection::record_rejection(..)?`, then `clear_failed_runs(work_dir, record)?`, return the `Applied`.
- `apply.rs`: `apply_failed` ends in `churn::failed(work_dir, &stage, &session, record)`; both `record_rejection(work_dir, &stage, record, &result, &reason)` calls in `apply_passed` become `churn::reject(..)` with the same arguments; the `JobKind::Check` arm of `apply_finished` becomes `churn::charge_check(work_dir, record)?` instead of `Applied::Ignored("a check changes no stage state".to_string())`; `describe` uses `freeze::refused_note(message)` for `Applied::FreezeRefused`; `apply_freeze` uses `freeze::WRITER_GONE`; `COMPLETING_SESSION_TYPES` is `pub(super)`.
- A cancelled or interrupted run (`apply_complete`'s `_ =>` arm) and a `VerdictComplete` run charge nothing. A passing run that completes the stage clears nothing (the counter is irrelevant once completed).

## Traps

- The charge must be idempotent by job id: `apply_finished` is retried when the daemon dies before the marker. `record_failed_run` already guards; do not add a second guard and do not charge outside `update_stage`.
- Never charge a passing check; only `reject` (a passing Complete the daemon refused) clears.
- Do not edit `apply_rejection.rs`: another row owns it and only adds the `held` origin.
- `apply.rs` has an existing test hook `super::apply_binding::hooks::run_before_completion_lock()` at the passing path: leave it.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo clippy --manifest-path loom/Cargo.toml --lib -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts; signatures as written; the marker texts; any window between the checkpoint write and the charge you found; anything unresolved.
