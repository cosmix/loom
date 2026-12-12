# Brief: w6b-releases-and-lines

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 10 second half. Wave B, codex terra (call sites and prints; every text is pinned). Starts after f1b-review-churn (`load_review_churn`), f2s-retry-state (`Stage::release_retry_bounds`) and w6a-dispute-cap (`dispute_budget_line`) have reported. The stage depends on `approve-and-reachable-dispute`, which has merged: `commands/stage/human_review_budgets.rs` holds `release_budgets(stage: &mut Stage, work_dir: &Path, counts: &ApprovalCounts) -> Result<()>`, called inside approve's `update_stage` closure after `try_approve_review`, and `dispute_budgets::record_approval(stage, amendments_charged)` exists. Read that file and its doc comment's counter table first.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test (approve, reset and retry tests belong to a later row).
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines (`dispute_transport.rs` is 388, `state.rs` 384, `skip_retry.rs` 368: if an edit would pass 400, move an existing free helper of that file into a file you own and report it), functions under 50 lines. No stubs, no TODO. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## Files you own

- loom/src/commands/stage/human_review_budgets.rs
- loom/src/commands/stage/state.rs, loom/src/commands/stage/skip_retry.rs
- loom/src/commands/stage/dispute_transport.rs, loom/src/commands/stage/dispute_next_step.rs
- loom/src/commands/stage/review_status.rs

## Read-only

- `ApprovalCounts` (gains no field), `loom/src/commands/stage/human_review.rs` (calls `release_budgets`; do not edit), `models::stage::dispute_budgets::{dispute_budget_line, record_approval}`, `verify::review::churn::load_review_churn`, `Stage::release_retry_bounds`.
- Frozen contract file loom/tests/retry_bounds_contracts.rs (`approve-releases-retry-bounds`); never edit it.

## Steps

1. `human_review_budgets.rs` `release_budgets`: after `record_approval`, call `stage.release_retry_bounds(chrono::Utc::now())`. Add three rows to the counter table in the doc comment: failed-run counter (zeroed with its fingerprint and job id; no staleness token compares it), review rounds (rebased through `review_release_at`: rounds harvested earlier stop counting), stage-wide disputes (rebased by `record_approval`; no code here). `ApprovalCounts` gains no field.
2. `state.rs` `apply_reset(stage)`: before `stage.updated_at = ..`, call `crate::models::stage::dispute_budgets::record_approval(stage, 0)` then `stage.release_retry_bounds(chrono::Utc::now())`, so `loom stage reset` rebases every dispute budget the way approve does and changes no filed counter.
3. `skip_retry.rs` `apply_retry_delta`: call `current.release_retry_bounds(chrono::Utc::now())` next to the stall-recovery reset. `loom stage retry` releases the run and review limits only (not the dispute budgets).
4. `dispute_next_step.rs`: add `pub(super) fn budget_note(stage_id: &str, kind: &DisputeKind) -> Option<String>`: best effort, `crate::commands::common::work_dir_path()`, `crate::fs::stage_store::load_stage(stage_id, &work_dir)`, then `Some(dispute_budget_line(&stage, kind))`; `None` on any error (print nothing, log at debug). `dispute_transport.rs`: after a filed dispute print that line on its own line, on all three paths: `handle_response` after the `Filed dispute` block (before the blank line and next step), `send_via_relay` after the replacement note and before the next step is written, and `queue_dispute` after the queued report. A private `Dispute` method `print_budget(&self)` that the three call keeps the file short.
5. `review_status.rs`: after `print_open_findings(&open)` and the blank line, print `crate::verify::review::churn::load_review_churn(&work_dir, &stage_id, stage.retry.review_release_at)?.budget_line()`.

## Traps

- Stage writes always go through `update_stage` closures that already exist at these sites; do not load, edit and save by hand.
- Do not edit `escalate_freeze_refusal`, `human_review.rs` or `dispute_budgets.rs`.
- `dispute_next_step.rs` has a test module `dispute_next_step_tests.rs`: keep `next_step`, `relayed_next_step`, `queued_report` unchanged.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo clippy --manifest-path loom/Cargo.toml --lib -- -D warnings
cargo test --manifest-path loom/Cargo.toml --lib -- commands::stage::dispute_next_step
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts; the three print sites; anything moved to keep a file under 400 lines; anything unresolved.
