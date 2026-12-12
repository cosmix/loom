# Brief: c3-dispute-release-tests

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`. Wave C, `loom-software-engineer`. This row exists because codex runs no fixture-backed test: the code of `w6a-dispute-cap` and `w6b-releases-and-lines` is written; you write the daemon dispute and the approve, reset and retry tests that need stage files, run them, and converge. Start after those two rows have reported. You also fix the production defects your tests expose in those rows' files (report each).

## INVARIANTS (the stage's; each test below aims at one clause)

The stage-wide dispute cap sums `spent` of the agent-filed kinds only and never the daemon's freeze refusals; approve, reset and retry release every new counter; filed counters are never changed by approve or reset.

## Files you own

- loom/src/daemon/server/dispute_kinds_tests.rs
- loom/src/commands/stage/human_review_tests.rs, loom/src/commands/stage/state_tests.rs, loom/src/commands/stage/review_status_tests.rs, loom/src/commands/stage/dispute_next_step_tests.rs
- You may fix production code of `models/stage/dispute_budgets.rs`, `stage_service/dispute_kinds.rs`, `stage_service/dispute.rs`, `commands/stage/human_review_budgets.rs`, `state.rs`, `skip_retry.rs`, `dispute_transport.rs`, `dispute_next_step.rs`, `review_status.rs` when a test shows a defect; report each fix.

## Read-only

- Frozen contract file loom/tests/retry_bounds_contracts.rs (`stage-wide-dispute-cap`, `approve-releases-retry-bounds`); never edit it.
- Pinned existing tests that stay green: `loom/src/daemon/server/dispute_tests.rs` (`Dispute budget exhausted`), `dispute_impact_tests.rs` (`3 impact-tests disputes filed`), `findings disputes filed` in dispute_kinds_tests.rs. Kind texts are unchanged.

## Tests to write

1. dispute_kinds_tests.rs: a stage-wide case: six mixed agent-filed filings (for example 2 findings, 2 contract, 2 criterion), then the seventh of an unused kind (integrity) is refused with `Dispute budget exhausted (6 agent-filed disputes across all kinds; max is 6 per stage).` and the stage is `NeedsHumanReview` with the review reason `Dispute budget exhausted (6 of 6 agent-filed disputes across all kinds); decide with loom stage human-review <id> (approve releases every dispute budget)`; the criterion path (`dispute-criteria`) refuses the seventh too; a case that `file_freeze_refusal` still files after six agent-filed disputes (and refuses at its own third).
2. human_review_tests.rs: approve zeroes `retry.failed_runs` (and its fingerprint and job) and sets `retry.review_release_at`; approve after six mixed filings lets a seventh through (and filed counters are unchanged); item 4's existing release tests stay green.
3. state_tests.rs: `apply_reset` after two contract disputes reads 0 spent for the contract budget while `tally.contract_disputes` still reads 2, zeroes `failed_runs` and sets `review_release_at`; `apply_retry_delta` zeroes `failed_runs` and sets `review_release_at` but leaves the dispute budgets spent.
4. review_status_tests.rs: `review status` prints `Review budget:` with the counted rounds since the last release and `(<n> findings open)`; a scoped round is not counted; the `counted == 3` suffix appears at three counted rounds.
5. dispute_next_step_tests.rs: a unit test on `dispute_next_step::budget_note` for the line text with a stage on disk, and `None` for a missing stage; the existing `next_step` tests stay unchanged.

## Rules

- `tempfile` directories only; no network; each test under 50 lines (helpers). Include a stage fixture with a non-cargo acceptance command for one case so nothing assumes cargo.
- Run only the scoped commands below; never the whole suite.

## Check commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib -- stage_service:: daemon::server:: commands::stage:: models::stage::
cargo test --manifest-path loom/Cargo.toml --test retry_bounds_contracts
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed; tests added with results; production defects found and fixed (file and what); mistakes or surprises for the main agent to record with `loom memory`; anything unresolved.
