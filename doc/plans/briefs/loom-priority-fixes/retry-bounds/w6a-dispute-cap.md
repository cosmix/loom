# Brief: w6a-dispute-cap

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 10 first half. Wave A, codex astra, algorithmically hard (effort xhigh, hard deadline 1500 seconds). The stage depends on `approve-and-reachable-dispute`, which has merged: `models/stage/dispute_budgets.rs` already holds `ApprovalBaseline`, `spent(stage: &Stage, kind: &DisputeKind) -> u32` (filed minus baseline, saturating) and `record_approval(stage: &mut Stage, amendments_charged: u32)`, and `exhausted` and `Stage::dispute_budget_exhausted` read `spent`. Read that file first and confirm each name with `loom map --find-all`.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test (daemon dispute tests belong to a later row).
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines (`dispute.rs` is 384 and `dispute_kinds.rs` 322: move a helper only within files you own and report it), functions under 50 lines. No stubs, no TODO. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## INVARIANTS (quoted from the stage; hold them in every line you write)

The stage-wide dispute cap sums `spent` of the agent-filed kinds only and never the daemon's freeze refusals; approve, reset and retry release every new counter. (Other clauses of the stage INVARIANTS belong to other rows.)

## Files you own

- loom/src/models/stage/dispute_budgets.rs (inline unit tests in its existing `#[cfg(test)] mod tests`)
- loom/src/stage_service/dispute_kinds.rs, loom/src/stage_service/dispute.rs

## Read-only

- loom/src/orchestrator/core/event_handler/freeze_refusal.rs and `escalate_freeze_refusal` (re-exported from stage_service/mod.rs, called from freeze_refusal.rs and dispute_freeze_refusal_tests.rs): do not change them. A freeze refusal keeps its per-kind budget of 3 and its own escalation text.
- Frozen contract file loom/tests/retry_bounds_contracts.rs (scenario `stage-wide-dispute-cap`); never edit it.
- The daemon dispute tests loom/src/daemon/server/dispute_kinds_tests.rs, dispute_impact_tests.rs, dispute_tests.rs pin kind texts (`Dispute budget exhausted`, `3 impact-tests disputes filed`, `findings disputes filed`): keep every kind text byte for byte whatever `exhausted_response`/`escalate_exhausted`/`exhausted_refusal` say at HEAD.

## Interfaces pinned

```rust
// models/stage/dispute_budgets.rs
pub const MAX_DISPUTES_PER_STAGE: u32 = 6;
pub fn spent_total(stage: &Stage) -> u32;   // sum of spent(stage, kind) over criterion, findings, contract, integrity, impact-tests; FreezeRefusal (daemon-filed) is NOT summed
pub enum Exhaustion { Kind { spent: u32 }, Stage { spent: u32 } }
pub fn exhaustion(stage: &Stage, kind: &DisputeKind) -> Option<Exhaustion>;  // kind first (spent >= MAX_DISPUTES_PER_KIND), then, for every kind except FreezeRefusal, spent_total >= MAX_DISPUTES_PER_STAGE
pub fn criterion_exhaustion(stage: &Stage) -> Option<Exhaustion>;            // the criterion path's counter (dispute_count spent), then the stage total
pub fn exhausted(stage: &Stage, kind: &DisputeKind) -> bool;                 // exhaustion(..).is_some()
pub fn dispute_budget_line(stage: &Stage, kind: &DisputeKind) -> String;
// Stage::dispute_budget_exhausted() -> criterion_exhaustion(self).is_some(); Stage::max_disputes_per_stage is deleted
```

## Texts (exact)

- `dispute_budget_line`: `Dispute budget: <total> of 6 agent-filed disputes used for this stage, <k> of 3 <kind name> disputes; a filing past either limit parks the stage for an operator.` (`<total>` = `spent_total`, `<k>` = `spent(stage, kind)`, `<kind name>` = `kind.name()`).
- Stage review reason (the `try_request_human_review` text): `Dispute budget exhausted (<n> of 6 agent-filed disputes across all kinds); decide with loom stage human-review <id> (approve releases every dispute budget)`.
- Stage refusal: `Dispute budget exhausted (<n> agent-filed disputes across all kinds; max is 6 per stage).`
- `<n>` is `spent_total` for the `Stage` variant.

## Steps

1. In dispute_budgets.rs add the items on top of `spent`. The criterion path's counter is whatever `spent` uses for `Criterion` (`dispute_count`). Delete `Stage::max_disputes_per_stage` (`loom map --impact max_disputes_per_stage`: its one caller is `dispute.rs` `exhausted_refusal`). `exhausted` delegates to `exhaustion`.
2. `dispute_kinds.rs`: `exhausted_response` and `escalate_exhausted` take their decision and text from `Exhaustion` (`Kind` keeps today's text, `Stage` uses the new texts). A freeze refusal still only refuses (`exhaustion` returns `None` or `Kind` for it, never `Stage`). `dispute.rs`: `exhausted_refusal` takes the `Exhaustion` from `criterion_exhaustion` (the call at line 212 changes from `stage.dispute_budget_exhausted()` to the `Option<Exhaustion>`), `Kind` keeps today's text.
3. Unit tests in dispute_budgets.rs: spent 2+2+1 is not exhausted for an unused kind; 2+2+2 is, for every agent-filed kind and for `dispute_budget_exhausted()`; 3 of one kind is a `Kind` exhaustion; three freeze refusals alongside 2+2+1 leave `spent_total` at 5 and an unused agent kind not exhausted; `FreezeRefusal` with 1 filed is not exhausted while six agent-filed disputes stand and with 3 filed it is; after `record_approval(&mut stage, 0)` none of these holds while the filed counters are unchanged; the three texts including `<n>`.

## Traps

- Never sum `filed` for the stage cap; `spent` is the value approve rebases. Zeroing a filed counter reopens the stale-verdict guard in `adjudication/apply_persist.rs` `persist_verdict_result`.
- Refusals stay `Response::Error`, never `Err`.
- The daemon's freeze refusals do not count toward the stage cap.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib -- models::stage::dispute_budgets
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts; texts as written; callers of the deleted `max_disputes_per_stage` and what replaced each; tests added and result; anything unresolved.
