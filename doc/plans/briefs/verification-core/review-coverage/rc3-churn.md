# review-coverage / rc3-churn

Plan `verification-core` (`doc/plans/execution-rebuild/PLAN-verification-core.md`), stage `review-coverage`, decision D2.1.

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.1 and the rules), then this brief. Statements about the tree were read at 3d7d3271f. Plan 1 (`tail-and-shape`) runs before this stage: read every file again at the stage base (`loom map --outline <file>`, then the range) and anchor each edit by symbol or sentinel text, never by line number. Where the tree at the stage base contradicts this brief, stop and report the symbol you found; change nothing on your own.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

The frozen contract file `loom/src/verify/review/coverage_contract_tests.rs` is read-only for you. Its tests call the API below; make them pass. Workers rc1 to rc4 run side by side on disjoint files; never edit a file outside your list.

## Files owned

- `loom/src/verify/review/churn.rs`
- `loom/src/verify/review/churn_tests.rs`
- `loom/src/orchestrator/monitor/review_churn_watch.rs`
- `loom/src/orchestrator/monitor/events.rs` (the doc comment of `CompletionEscalation::ReviewNoProgress` only)
- `loom/src/orchestrator/monitor/no_progress_scan_tests.rs`
- `loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs`
- `loom/tests/retry_bounds_contracts.rs` (a frozen contract file of an earlier plan; the one edit below, nothing else)

## Pinned interface

```rust
// loom/src/verify/review/coverage.rs (rc1), module declared `pub mod coverage;` in verify/review/mod.rs
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Exempt {
    /// Freeze-record digests keyed by worktree-relative path (frozen_cover::frozen_digests); empty without a record.
    pub frozen: BTreeMap<String, String>,
    /// For each merge base a usable round recorded that differs from current.base: the evidence, or the error text.
    pub moves: BTreeMap<String, Result<MovedBase, String>>,
}
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MovedBase {
    /// Paths the target branch changed between that base and current.base.
    pub between: BTreeSet<String>,
    /// For each path that is no longer a stage change, whose deciding round has this base and is in `between`:
    /// the digest current.base holds (None: symlink, submodule, directory or oversized blob).
    pub held: BTreeMap<String, Option<String>>,
}
impl Exempt {
    pub fn for_stage(stage: &Stage, work_dir: &Path, rounds: &[ReviewRound], current: &ChangeFingerprint) -> Exempt;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DueReason { Unreviewed, TargetChanged, NoLongerChanged }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage { Covered { round: u32 }, Prose, Frozen, Due(DueReason) }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileCoverage { pub path: String, pub coverage: Coverage }
/// Every path of current.files plus every NoLongerChanged path, sorted by path.
pub fn file_coverage(rounds: &[ReviewRound], current: &ChangeFingerprint, exempt: &Exempt) -> Vec<FileCoverage>;
/// The paths whose coverage is Due, sorted.
pub fn due_files(rounds: &[ReviewRound], current: &ChangeFingerprint, exempt: &Exempt) -> Vec<String>;
/// base non-empty and fingerprint::fingerprint_value(&round.base, &round.files) == round.fingerprint.
pub fn consistent(round: &ReviewRound) -> bool;
/// The last round in the slice that is_full() and consistent().
pub fn latest_full(rounds: &[ReviewRound]) -> Option<&ReviewRound>;

// loom/src/verify/review/store_scope.rs (rc1): replaces counts_for_gate, which is deleted with no alias
impl ReviewRound { pub fn is_full(&self) -> bool; } // is_well_formed() && !is_scoped()

// loom/src/verify/review/churn.rs (rc3)
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewChurn { pub counted: u32, pub open: usize, pub rounds: Vec<u32>, pub file: Option<String> }
// review_churn, load_review_churn, MAX_COUNTED_REVIEW_ROUNDS (4), exhausted(), budget_line(), park_reason(&str): signatures unchanged
```

You use only `ReviewRound::is_well_formed` and `is_scoped`, which exist today; you need nothing from rc1 and can compile alone once every `counts_for_gate` call in your files is gone.

## The park rule (common.md D2.1 c)

`MAX_COUNTED_REVIEW_ROUNDS` stays 4. `review_churn(rounds, rulings, carried, released_at)`:

1. `since`: rounds that are `is_well_formed()` and harvested strictly after `released_at` (when set), as today.
2. `full`: the numbers of the rounds of `since` with no scope. An unscoped round reviews the whole change, so it counts for every file, whatever its `files` map holds.
3. For each path in the `scope` of a scoped round of `since`, the numbers of the scoped rounds listing it (`BTreeMap<&str, Vec<u32>>`). `file`: the path with the most; on a tie the first in path order (keep the first maximum while iterating). No scoped round: `file = None`.
4. `rounds`: `full` plus the scoped rounds of `file`, sorted. `counted = rounds.len()` (saturating into u32). `open = store::open_among(rounds, rulings, carried).len()`, as today.

`exhausted()` is unchanged: `counted >= 4 && open > 0`. Four unscoped rounds with a finding open park exactly as today, whatever files they recorded; a stream of scoped rounds over one file reaches the cap as unscoped rounds do; one scoped round per unit raises no file above one.

Why an unscoped round counts for every file and not only for the paths in its `files`: common.md D2.1 c says "every file in its files"; that reading would let four unscoped rounds whose `files` maps differ, or are empty as in the frozen contract `retry_bounds_contracts.rs::the_fourth_counted_round_with_a_finding_open_reaches_the_cap`, stay under the cap. The stage report lists the difference.

The walk: rounds 1 to 6 each scoped to a different unit file, round 7 unscoped, rounds 8 and 9 scoped to unit file 3: `counted` is 4 with `file` unit 3 and `rounds [3, 7, 8, 9]`; every other file is at 2.

## Texts, exact

`{who}` is the path (through `crate::utils::text::single_line`) when `file` is `Some`, else `the whole change`.

- `budget_line`: `Review budget: {counted} of 4 review rounds since the last release reviewed {who} ({open} findings open).`; when `counted == 3` it appends ` The next round that brings a file to 4 and leaves a finding open parks the stage for an operator.`
- `park_reason(stage_id)`: `review round cap: {counted} review rounds since the last release (rounds {list}) reviewed {who} and still leave {open} findings open. Read loom stage review status {stage_id}, then approve (fresh session; failed-run, review and dispute budgets released), force-complete or reject the review`

"full-change" and "scoped rounds do not count" leave both texts. Rewrite the module doc ("Review rounds since the last operator release, counted per file") and the doc of `ReviewChurn`.

## The monitor

`ReviewChurn` gains `file: Option<String>` and derives `Debug, Clone, PartialEq, Eq`. In `review_churn_watch.rs` the copy `Some(ReviewChurn { rounds: churn.rounds.clone(), ..*churn })` no longer compiles; return `Some(churn.clone())`. The cache key `(next_round, review_release_at)` stays: the per-file count reads only the rounds, which are numbered and never replaced, and the release time; rulings and carried findings change `open` only, and an exhausted result is recomputed every time as today. `completion_blockers.rs` reads `counted` and `rounds.last()` and needs no edit (it is not your file). In `events.rs` the doc of `ReviewNoProgress` becomes "Four counted review rounds over one file still leave a finding open."

## Tests

Each test function under 50 lines.

`churn_tests.rs`:

- keep `no_rounds_use_no_budget`, `a_clean_fourth_round_with_only_a_suggestion_does_not_park`, `a_malformed_full_round_does_not_spend_budget`, `loading_churn_applies_rulings_and_carried_findings`;
- `four_full_rounds_with_open_findings_exhaust_the_budget`: same counts, the new `budget_line` texts (`the whole change`, the warning at 3);
- `scoped_rounds_contribute_findings_without_spending_budget` -> `scoped_rounds_count_for_the_files_they_review`: `mixed_rounds()` (1, 3, 6 unscoped; 2, 4, 5 scoped to `src/a.rs`) over six rounds gives `counted 6`, `rounds [1..=6]`, `file Some("src/a.rs")`, exhausted; assert the new `park_reason` text in full;
- `only_harvests_strictly_after_release_count_and_all_findings_survive`: after the release of round 3, `counted 4`, `rounds [4, 5, 6, 7]`, `open 7`, exhausted;
- `a_scoped_resolution_can_clear_exhaustion`: `(counted, open) == (5, 0)`, not exhausted;
- add `one_scoped_round_per_unit_raises_no_file_above_one` (six units, `counted 1`, `file` the first path), `the_walk_counts_four_only_for_the_fixed_unit` (the walk above), `a_tie_names_the_first_path`.

`orchestrator/monitor/no_progress_scan_tests.rs`: `scoped_rounds_are_not_counted` -> `scoped_rounds_count_for_the_file_they_review`: two scoped rounds on `src/a.rs` and two unscoped rounds, each with an open finding, emit the review cap on the scan (`review_cap_event(4, 4)`). Keep the other tests; run them all.

`orchestrator/core/loop_recovery/no_progress_tests.rs`: `only_four_counted_rounds_with_an_open_finding_park_a_v2_stage` -> `four_rounds_over_one_file_with_an_open_finding_park_a_v2_stage`: rounds 1 (unscoped, open finding on `src/a.rs`), 2 (scoped to `src/a.rs`), 3 and 4 (unscoped) park at round 4 with the reason `review round cap: 4 review rounds since the last release (rounds 1, 2, 3, 4) reviewed src/a.rs and still leave 1 findings open. Read loom stage review status s1, then approve (fresh session; failed-run, review and dispute budgets released), force-complete or reject the review`; keep the plan-version, release and resolution steps, starting the resolution at round 5.

## Planned edit of a frozen test

`loom/tests/retry_bounds_contracts.rs`, test `scoped_review_rounds_do_not_count`, renamed `scoped_review_rounds_count_for_their_files`. Its rounds 2, 4 and 5 are scoped to `src/scoped.rs`. New assertions, in order: over rounds 1 to 6, `(counted, rounds) == (6, [1, 2, 3, 4, 5, 6])` and exhausted; with round 7, `(7, [1, 2, 3, 4, 5, 6, 7])` and exhausted; after the release at round 3 plus 30 s, `(4, [4, 5, 6, 7])` and exhausted; the malformed round 8 leaves `(7, [1, 2, 3, 4, 5, 6, 7])`. In the module doc replace "a cap of four counted full-change review rounds that leave a finding open" with "a cap of four counted review rounds over one file that leave a finding open". Change nothing else in the file; `the_fourth_counted_round_with_a_finding_open_reaches_the_cap` passes unchanged. The stage's INTEGRITY line names this edit.

## Commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib verify::review::churn
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::monitor::completion_blockers
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::loop_recovery
cargo test --manifest-path loom/Cargo.toml --test retry_bounds_contracts
rustfmt --edition 2021 loom/src/verify/review/churn.rs loom/src/verify/review/churn_tests.rs loom/src/orchestrator/monitor/review_churn_watch.rs loom/src/orchestrator/monitor/events.rs loom/src/orchestrator/monitor/no_progress_scan_tests.rs loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs loom/tests/retry_bounds_contracts.rs
```

The lib does not compile until rc1, rc2 and rc4 have returned (the deleted `counts_for_gate` and `base_move` items); `cargo check` errors outside your files are expected until then. Do not wait: finish your edits, then report the first error and the commands still to run; the orchestrator runs them. `retry_bounds_contracts` and the monitor tests need the whole lib.

## Report

Files changed with production and test lines added and deleted; the two texts as written; test names kept, rewritten and added with results; the frozen edit as made.
