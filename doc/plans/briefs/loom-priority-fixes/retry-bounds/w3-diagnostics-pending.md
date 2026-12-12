# Brief: w3-diagnostics-pending

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 11. Wave B, codex sol. Starts after f2s-retry-state (`stage.retry.failed_runs_after`, `RunKind`, `MAX_FAILED_RUNS`) and f3-excerpt-fingerprint (`host_verify::excerpt`, `host_verify::run_fingerprint`) have reported.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test (report tests belong to a later row).
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines (`wait.rs` and `child.rs` are 377: move a helper into `wait_report.rs` or `child_complete.rs`, which you own, rather than pass 400), functions under 50 lines. No stubs, no TODO. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## Files you own

- loom/src/host_verify/wait.rs, loom/src/host_verify/wait_report.rs
- loom/src/host_verify/tests_wait_live_log.rs, loom/src/host_verify/tests_wait_criteria.rs (helper edits only, below)
- loom/src/host_verify/child_complete.rs, loom/src/host_verify/child.rs
- loom/src/verify/criteria/output.rs
- loom/src/commands/stage/complete_relay.rs

## Read-only

- `host_verify::excerpt::{head_and_tail, read_head_and_tail, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES, REPORT_EXCERPT_BUDGET_BYTES, REJECTION_FILE}`, `host_verify::run_fingerprint::failing_fingerprint`, `models::stage::{MAX_FAILED_RUNS, RunKind}`, `stage.retry.failed_runs_after`.
- loom/src/host_verify/store.rs, loom/src/host_verify/mod.rs (`JobRecord` timestamps `queued_at`, `started_at`, `finished_at`, `CriterionOutcome`), `crate::utils::format_elapsed`.
- loom/src/host_verify/tests_wait.rs pins `1 criteria done` (line 287): keep the words `<done> criteria done` in the pending line. A later row edits tests_wait.rs.
- Frozen contract file loom/tests/retry_bounds_contracts.rs; never edit it.

## Interfaces pinned

```rust
// host_verify/wait.rs
pub struct PendingSince { pub queued_at: DateTime<Utc>, pub started_at: Option<DateTime<Utc>> }
// WaitOutcome::Pending { done, logs, since: Option<PendingSince> }; Poll::Waiting gains the same field
// verify/criteria/output.rs
pub fn summary_head(summary: &str) -> &str; // up to the first line that starts "    stderr" or "    stdout"
// host_verify/child_complete.rs
pub(super) fn check_outcome(label: &str, checked: &Result<()>) -> (CriterionOutcome, Option<Vec<u8>>); // the full text as the log when the summary was cut
```

## Steps

1. Failed acceptance outcome with a log (`wait_report.rs` `write_failure`): print `summary_head(summary)`, then `    output (first 1024 and last 7168 of <n> bytes; full log: <abs path>):` and the excerpt from `read_head_and_tail(log, EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES)` indented four spaces; when the log fits, print it whole under `    output (full log: <abs path>):`. Track the excerpt bytes printed across the report; once `REPORT_EXCERPT_BUDGET_BYTES` is spent, a further failure prints its summary's first line and `    full log: <abs path>`. An outcome without a log keeps today's summary print. A `(kept)` outcome keeps its marker. The budget counts excerpt bytes only, not headings.
2. Warning before the cap, in `finished_text` for a failed Complete or Check run (not `contracts`, not `at_base`): load the stage (best effort; nothing on error), compute `failing_fingerprint(outcomes, error)`; a Complete run with none uses the fixed text `no-failing-criterion`, a Check run with none prints nothing. Then `stage.retry.failed_runs_after(job_id, kind, &fp)`; when it is `Some(n)`: at `n == MAX_FAILED_RUNS - 1` print `Run limit: this failed <completion|check> run is counted <n> of <MAX> against this stage (every failed completion counts, and a check counts when its failure repeats the previous failed run's). One more counted run parks the stage for an operator. Read the output above, change approach, or dispute a criterion that cannot pass where completion runs.`; at `n >= MAX_FAILED_RUNS` print `Run limit: <n> of <MAX> failed runs counted; loom parks the stage for an operator. End the session.`; otherwise nothing. `None` (an uncounted check run) prints neither. `failed_runs_after` gives the right count whether or not the daemon has applied the job yet; for a check run already applied it reports the stage's current count, an approximation that holds until a check-only loop shows the text misleading (say so in a comment).
3. `child_complete.rs` `check_outcome` (call sites in `child_complete.rs` at the two `progress.record(check_outcome(label, &checked), None)` lines and in `child.rs` line 151) and the goal-backward summary in `child.rs`: the summary becomes `head_and_tail(text, 2048, 6016)`; when cut, the full text is returned as `Some(bytes)` and passed to `progress.record(.., Some(bytes))` so `<label>.log` holds it. Destructure at every call site.
4. Pending view: `wait.rs` fills `since` from the job record's `queued_at` and `started_at` when the record is found (`None` before). `wait_report.rs` prints, for `WaitOutcome::Pending`:
   - running: `<heading>: running <elapsed> (queued <wait>), <done> criteria done. The gate is still working; run the same command again to keep waiting.`
   - queued: `<heading>: queued <elapsed>, not started yet. Run the same command again to keep waiting.`
   - `since == None`: today's line `<heading>: <done> criteria done. Run the same command again to keep waiting.`
   Then the running criteria's log lines as today, then `The last finished <kind> run of this stage took <d>.` from the newest terminal job record of the same stage and kind with both `started_at` and `finished_at` (skip when none). Durations through `utils::format_elapsed`. Update the `pending()` helpers in tests_wait_live_log.rs and tests_wait_criteria.rs to carry `since: None` (keep every assertion; `WaitOutcome::Pending` is compared by equality in those two files).
5. `complete_relay.rs`: the rejected arm reads `REJECTION_FILE` from the job directory; when present, print it through `head_and_tail(.., EXCERPT_HEAD_BYTES, EXCERPT_TAIL_BYTES)`, followed by `full text: <abs path>` when cut; when absent keep today's `diagnostic_first_line`. The pending-after-pass line becomes `...: the run passed <elapsed> ago and the daemon has not applied it yet. Run the same command again to keep waiting.` using the job's `finished_at`. Keep the existing first words of that line.

## Traps

- Paths printed to the session are absolute (built from `store::job_dir`, as `absolute()` does).
- `output.rs` is 284 lines: `summary_head` is a small pure function.
- Elapsed-session time is not yours: the pending line uses job timestamps only.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib -- verify::criteria::output
cargo clippy --manifest-path loom/Cargo.toml --lib -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts; the printed texts as written; anything you moved to keep a file under 400 lines; anything unresolved.
