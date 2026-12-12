# Brief: f1b-review-churn

Stage `retry-bounds` of plan `PLAN-loom-priority-fixes`, Design item 2. Wave A, codex astra, algorithmically hard (effort xhigh, hard deadline 1500 seconds). No dependency inside the stage.

## Worker rules (codex)

- Edit only the files under "Files you own". No git command, nothing under `.loom/`.
- Run only the commands under "Check commands". Never the whole test suite, never a fixture-backed test.
- Finish inside 1500 seconds. If a piece does not fit, stop and report what remains.
- Production files stay under 400 lines, functions under 50 lines. No stubs, no TODO. Reuse what exists. A `///` line you add must be valid rustdoc.
- You open no skill and no CLAUDE.md; every rule you need is in this brief.

## INVARIANTS (quoted from the stage; hold them in every line you write)

Counted review rounds are the `counts_for_gate()` rounds harvested after `review_release_at`, never compared by round number, and `ReviewChurn.open` is the length of `store::open_among` over the same rounds, rulings and carried findings `verify/review/gate.rs` `check` reads, with no severity filter and no suggestion counted, so the cap's open finding is exactly the gate's open finding and a stage parks only when the fourth counted round leaves one open. (Other clauses of the stage INVARIANTS belong to other rows.)

## Files you own

- loom/src/verify/review/churn.rs (new), loom/src/verify/review/churn_tests.rs (new, declared from churn.rs with `#[cfg(test)] #[path = "churn_tests.rs"] mod tests;`), loom/src/verify/review/mod.rs (add `pub mod churn;`)

## Read-only

- loom/src/verify/review/store.rs (`ReviewRound`, `RecordedFinding`, `Rulings`, `Carried`, `open_among` at line 238, `load_rounds`, `load_rulings`, `load_carried`, `next_round`) and store_scope.rs (`counts_for_gate`, `resolves`). Never edit them; store.rs is at 380 lines.
- loom/src/verify/review/gate.rs `check` (line 55 to 80): it calls `store::load_rounds`, `load_rulings`, `load_carried`, then `store::open_among(&rounds, &rulings, &carried)`.
- Frozen contract file loom/tests/retry_bounds_contracts.rs (scenarios `review-rounds-reach-cap`, `scoped-rounds-do-not-count`); never edit it.

## Interfaces pinned

```rust
// verify/review/churn.rs
pub const MAX_COUNTED_REVIEW_ROUNDS: u32 = 4;
pub struct ReviewChurn { pub counted: u32, pub open: usize, pub rounds: Vec<u32> }
impl ReviewChurn {
    pub fn exhausted(&self) -> bool;          // counted >= MAX_COUNTED_REVIEW_ROUNDS && open > 0
    pub fn budget_line(&self) -> String;
    pub fn park_reason(&self, stage_id: &str) -> String;
}
pub fn review_churn(rounds: &[ReviewRound], rulings: &Rulings, carried: &Carried,
    released_at: Option<DateTime<Utc>>) -> ReviewChurn;
pub fn load_review_churn(work_dir: &Path, stage_id: &str,
    released_at: Option<DateTime<Utc>>) -> Result<ReviewChurn>;
```

The signature of `load_review_churn` is exact: item 14 of the plan (`minor-findings-and-check-timing`) calls it and `ReviewChurn::exhausted()` unchanged and edits neither `churn.rs` nor `churn_tests.rs` (its test lives in `verify/review/gate_tests.rs`).

## Steps

1. `review_churn`. A round counts when `round.counts_for_gate()` (well-formed and unscoped) and (`released_at` is `None` or `round.harvested_at > released_at`). `rounds` lists the counted round numbers in ascending round order; `counted` is their number. Never compare or subtract round numbers: scoped and unscoped rounds share one sequence (`store::next_round`). `open = store::open_among(rounds, rulings, carried).len()` over EVERY recorded round passed in (scoped ones and rounds before a release included), with no severity filter and nothing else counted: the same call over the same inputs the review gate makes. Never build a second count of findings.
2. Texts (exact):
   - `budget_line`: `Review budget: <counted> of 4 full-change review rounds used since the last release (<open> findings open); scoped rounds do not count.` and, when `counted == 3`, append ` The next full-change round that leaves a finding open parks the stage for an operator.`
   - `park_reason`: `review round cap: <counted> full-change review rounds since the last release (rounds <list>) still leave <open> findings open; scoped rounds do not count. Read loom stage review status <stage_id>, then approve (fresh session; failed-run, review and dispute budgets released), force-complete or reject the review` where `<list>` is the counted round numbers joined by `, `.
3. `load_review_churn`: `store::load_rounds`, `load_rulings`, `load_carried` for the stage, then `review_churn`; errors carry `anyhow::Context` naming the stage.
4. Unit tests in churn_tests.rs (build `ReviewRound` values the way `loom/src/verify/review/store_tests.rs` does; `rg -n "ReviewRound \{" loom/src/verify/review`): no rounds (counted 0, not exhausted); three counted rounds with findings open (not exhausted); four counted rounds each adding two findings (counted 4, open 8, exhausted); four counted rounds where the fourth resolves every earlier finding and raises none (open 0, not exhausted); rounds 1 to 6 with 2, 4 and 5 scoped (counted 3, rounds [1, 3, 6], not exhausted) and an unscoped seventh (counted 4, exhausted); `released_at` between rounds 3 and 6 of that sequence (counted 2, rounds [6, 7]); a malformed unscoped round never counts; a scoped round that resolves the last open finding clears `exhausted()`; a ruled-closed finding (use `Rulings` as store_tests does) is not open; `open` equals `store::open_among(..).len()` in every case; both texts including the `counted == 3` suffix.

## Traps

- `open_among` takes the slice it is given: pass every recorded round, never the counted subset, or resolutions by scoped rounds and findings raised before a release vanish from the open count.
- Do not touch `store.rs`, `gate.rs` or `report.rs`.

## Check commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib -- verify::review::churn
cargo fmt --manifest-path loom/Cargo.toml --all
```

## Report

Files changed with line counts; signatures as written; tests added and result; anything unresolved.
