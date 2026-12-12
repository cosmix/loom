# Brief: w4-feedback

Stage `signal-defects` of PLAN-loom-priority-fixes. Worker: codex terra. One concern: the stage signal never shows the contract writer's notice. Siblings: w2-budget-copy, w3-merge-rules, w5-memory, w6-doctrine, w1-baseline.

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the files named under "Files you own". Run no git command, never touch `.loom/`.
- Plain declarative prose in comments and strings: no emoji, no "not X but Y" contrasts, no stock words.
- Production files stay under 400 lines; `loom/src/stage_service/contracts.rs` holds 389 lines, so the new call may add at most 11. Functions stay under 50 lines (test functions too).
- A doc comment contains no bare `<` or `>` outside backticks.
- No placeholder code. Finish inside 1500 seconds.

## Files you own (write)

Under `loom/src/orchestrator/signals/`: `generate.rs`, `generate_feedback_tests.rs`, `contract.rs`. Under `loom/src/stage_service/`: `contracts.rs`, `contracts_choices_tests.rs`.

## Read-only

Everything else. `crate::orchestrator::adjudication::feedback` (`clear_feedback`, `write_notice`, `read_feedback`, `append_questions`) is called, not edited. `generate.rs` also holds `render_review_dimensions` and a `code_review` call: leave both alone.

## The defect

Freeze-refusal feedback is written for the contract writer (`orchestrator/adjudication/apply_kinds.rs::notify_and_requeue` -> `feedback::write_notice`; the notices of `apply_freeze_refusal.rs` end with `loom stage contracts freeze`). `generate.rs::has_disputes` rightly leaves `freeze_refusal_disputes` out, since showing that notice to the implementer would hand it the writer's instructions. But nothing clears `disputes/<stage>/feedback.md` when the freeze later succeeds, so the notice outlives its reader. The clear belongs at the contract-to-stage handover.

## Steps

1. `generate.rs`: rename `has_disputes` to `stage_feedback_due` (one call site, in `append_stage_feedback`). Keep the five counters (`dispute_count`, `tally.finding_disputes`, `tally.contract_disputes`, `tally.integrity_disputes`, `tally.impact_disputes`) and the body unchanged. Replace its doc comment with one stating: it counts the dispute kinds whose notice is meant for the implementer; `freeze_refusal_disputes` is excluded on purpose, since that notice is for the contract writer and `freeze_with_reports` clears it at the handover to the stage.
2. `stage_service/contracts.rs`, in `freeze_with_reports`, directly after `store::write_freeze(&work_dir, &record, &files)?;` add, formatted by rustfmt:

```rust
if let Err(error) = crate::orchestrator::adjudication::feedback::clear_feedback(&work_dir, stage_id) {
    tracing::warn!(
        stage_id = %stage_id,
        error = %format!("{error:#}"),
        "Froze the contracts, but could not clear the refusal notice"
    );
}
```

   `clear_feedback` treats a missing file as success. If the formatted file passes 400 lines, stop and report instead of moving code to another file. Do not add a comment line inside the function if it would break the cap; the doc comment of `freeze_with_reports` may gain one sentence only if the file stays at 400 lines or fewer.
3. `signals/contract.rs` lines 101-103: the comment reads "No `has_disputes` gate (unlike the stage signal): the notice here comes from a refused freeze, which the old dispute tallies do not count, and only the adjudication apply clears it." Rewrite it as: no `stage_feedback_due` gate here (unlike the stage signal): the notice comes from a refused freeze, which that gate leaves out on purpose; a passing freeze (`freeze_with_reports`) and the adjudication apply both clear it. Change no code in that file.
4. `generate_feedback_tests.rs`: keep `feedback_renders_after_a_dispute_of_any_kind` at five counters. Add `feedback_is_not_shown_for_a_freeze_refusal_dispute`: a `Stage` with `id: "s1"` and `tally.freeze_refusal_disputes = 1` (nothing else set) passed to the file's existing `rendered(&stage)` helper (feedback is waiting on disk) yields output that does not contain `HEADING`.
5. `contracts_choices_tests.rs`: read `admitted_choices_are_saved_and_the_freeze_records_the_test` first and copy its fixture and freeze sequence. Add, each under 50 lines and each `#[test] #[serial]` like its neighbours:
   - `a_passing_freeze_clears_the_refusal_notice`: before the freeze, create the feedback file with `crate::orchestrator::adjudication::feedback::append_questions(&fx.work_dir, STAGE, &["q".to_string()], EVIDENCE_ACTION)` exactly as `generate_feedback_tests.rs::rendered` calls it with its temp dir (the function takes the work dir; read its signature at `adjudication/feedback.rs:95`), and check with `read_feedback(&fx.work_dir, STAGE)` that it exists; run the same sequence; assert `Response::ContractsFrozen { .. }` and that the file no longer exists.
   - `a_refused_freeze_keeps_the_refusal_notice`: same file written; call `freeze_with_reports` with an empty `verified` list (`Vec::new()`) so it refuses; assert the response is the refusal (read `refused(...)` in `contracts.rs` for the variant) and the file still exists.

## Patterns

`generate_feedback_tests.rs::rendered` for the feedback fixture. Do not call `dispute_budgets::filed_total` and do not add a sixth counter to the gate.

## Traps

- `contracts_choices_tests.rs` tests use `#[serial]` and a fixture: you may compile them (`cargo test --no-run`) but do not run them; the fixture-backed run is w1-baseline's pass 2.
- If the refused-freeze case does not refuse with an empty `verified` list, choose another input that makes `prepare` fail (a hash mismatch) and say which in the report.

## Check commands

```text
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib --no-run
cargo test --manifest-path loom/Cargo.toml --lib -- feedback_is_not_shown_for_a_freeze_refusal_dispute feedback_renders_after_a_dispute_of_any_kind
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

## Report

Files changed, the line count of `contracts.rs`, check results, anything unresolved.
