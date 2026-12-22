# review-coverage / rc4-status

Plan `verification-core` (`doc/plans/execution-rebuild/PLAN-verification-core.md`), stage `review-coverage`, decision D2.1.

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.1 and the rules), then this brief. Statements about the tree were read at 3d7d3271f. Plan 1 (`tail-and-shape`) runs before this stage: read every file again at the stage base (`loom map --outline <file>`, then the range) and anchor each edit by symbol or sentinel text, never by line number. Where the tree at the stage base contradicts this brief, stop and report the symbol you found; change nothing on your own.

Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you.

The frozen contract file `loom/src/verify/review/coverage_contract_tests.rs` is read-only for you. Its tests call the API below; make them pass. Workers rc1 to rc4 run side by side on disjoint files; never edit a file outside your list.

## Files owned

- `loom/src/commands/stage/review_status.rs`
- `loom/src/commands/stage/review_status_tests.rs`
- `loom/src/commands/hook/reviewer_model.rs`

## Pinned interface you call (written by rc1 and rc3, beside you)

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

Write against these names from your first step; the crate compiles once rc1, rc2 and rc3 have returned.

## reviewer_model.rs

In `resolve_for`, `round.counts_for_gate()` becomes `round.is_full()`: the follow-up reviewer model applies once a well-formed unscoped round exists. The in-file test (a scoped round keeps the first-round model, an unscoped one switches to the follow-up) passes unchanged.

## review_status.rs: the freshness block becomes a coverage block

`review_status` keeps its order: rounds, harvest hint, open findings, budget line (`churn.budget_line()`, texts from rc3), next reviewer, then the block below when the fingerprint is available (the `Note:` line and the `unavailable` line stay).

Replace `print_freshness`, `print_base_move_cover`, `freshness_report`, `append_exempt_changes` and `diff_baseline` with `print_coverage` and `coverage_report(stage: &Stage, work_dir: &Path, rounds: &[ReviewRound], current: &ChangeFingerprint) -> Vec<String>`, which builds `Exempt::for_stage(stage, work_dir, rounds, current)` and `file_coverage(rounds, current, &exempt)` and returns, each path through `single_line`:

```text
Current fingerprint: <current.value>
Unscoped round: round <n>
Files due for review: <k>
  <path>  changed since the rounds that reviewed it
  <path>  also changed on the target branch
  <path>  no longer changed by the stage; only an unscoped round covers it
Files covered:
  <path>  round <n>
  <path>  prose
  <path>  frozen
```

- `Unscoped round:` names `latest_full(rounds)`'s number; with no round that `is_full()` it reads `Unscoped round: none (the gate needs one well-formed round without a scope)`. When a round is `is_full()` but none is `consistent()` it reads `Unscoped round: none whose files hash to its fingerprint`.
- `Files due for review: none` when nothing is due, and no indented lines follow it.
- `Files covered:` is omitted when no path is covered or exempt.
- For each `Err` entry of `exempt.moves`: `Note: the base commit moved from <base> to <current.base> and the bases could not be compared: <error>`, after the due lines.

Why: the gate judges each file, so the status names each due file and the round that covers each other file, and the next reviewer's brief (which carries this output) lists exactly what a scoped re-review must cover. The single "Latest round (N) matches the current fingerprint" line, the prose note and the "changed since last round" list go: none of them is what the gate reads any more. `print_rounds` and `scope_label` stay. Update the module doc and the doc comments that name `counts_for_gate`, `round_covers` or `covers_review`; after your change `rg 'counts_for_gate|round_covers|covers_review' loom/src/commands` prints nothing.

The in-module `tests` wrapper keeps its shape: it calls `coverage_report` with a `Stage { id: "s1", ..Stage::default() }` and a fresh `TempDir` work dir (no worktree, no freeze record: `Exempt::for_stage` reads no git while every round shares the current base).

## Tests (`review_status_tests.rs`)

Build fingerprints with `fingerprint::fingerprint_from("base", ...)` so the rounds are consistent (the current helper `fingerprint(value, files)` writes a value that does not hash; replace it). Each test under 50 lines.

- delete `freshness_reports_exempt_paths_using_the_gate_predicate`, `freshness_requires_review_after_source_comment_changes`, `delta_is_measured_from_the_last_well_formed_round_when_the_latest_round_is_malformed`, `delta_covers_every_file_when_no_well_formed_round_is_recorded`, `delta_uses_the_latest_round_directly_when_it_is_well_formed`;
- add `coverage_lists_each_due_file_with_its_reason`: a source edit after an unscoped round prints `Files due for review: 1` and `  a.rs  changed since the rounds that reviewed it`;
- add `coverage_names_the_round_that_covers_each_file`: unscoped round 1, an edit of `b.rs`, a round 2 scoped to `b.rs`: `  a.rs  round 1`, `  b.rs  round 2`, `Files due for review: none`;
- add `coverage_marks_prose_exempt`: `doc/x.md` edited after the round prints `  doc/x.md  prose` and is not due;
- add `coverage_needs_an_unscoped_round`: a malformed round and a scoped round alone print `Unscoped round: none (the gate needs one well-formed round without a scope)` and list the unscoped files as due;
- `a_scoped_round_is_labelled_and_is_not_the_baseline` -> `a_scoped_round_is_labelled`: keep the two `scope_label` assertions and the seven-file elision;
- `the_budget_line_counts_full_rounds_since_the_release` -> `the_budget_line_counts_rounds_per_file_since_the_release`: rounds 2 (unscoped) and 3 (scoped to `a.py`) after the release, round 1 before it: `Review budget: 2 of 4 review rounds since the last release reviewed a.py (3 findings open).`;
- `the_budget_line_warns_at_three_counted_rounds`: the suffix ` The next round that brings a file to 4 and leaves a finding open parks the stage for an operator.`

## Commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::stage::review_status
cargo test --manifest-path loom/Cargo.toml --lib commands::hook::reviewer_model
rustfmt --edition 2021 loom/src/commands/stage/review_status.rs loom/src/commands/stage/review_status_tests.rs loom/src/commands/hook/reviewer_model.rs
wc -l loom/src/commands/stage/review_status.rs
```

review_status.rs stays at or under 400 lines.

## Report

Files changed with production and test lines added and deleted; a sample of the new block from one test; test names deleted, kept and added with results.
