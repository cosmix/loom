# review-coverage / rc2-gate

Plan `verification-core` (`doc/plans/execution-rebuild/PLAN-verification-core.md`), stage `review-coverage`, decision D2.1.

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.1 and the rules), then this brief. Statements about the tree were read at 3d7d3271f. Plan 1 (`tail-and-shape`) runs before this stage: read every file again at the stage base (`loom map --outline <file>`, then the range) and anchor each edit by symbol or sentinel text, never by line number. Where the tree at the stage base contradicts this brief, stop and report the symbol you found; change nothing on your own.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

The frozen contract file `loom/src/verify/review/coverage_contract_tests.rs` is read-only for you. Its tests call the API below; make them pass. Workers rc1 to rc4 run side by side on disjoint files; never edit a file outside your list.

## Files owned

- `loom/src/verify/review/gate.rs`
- `loom/src/verify/review/gate_tests.rs`
- `loom/src/verify/review/gate_base_move_tests.rs`
- `loom/src/verify/review/gate_freshness_tests.rs`
- `loom/src/daemon/server/observer.rs` (the doc comment of `check_completion_gates` only)

## Pinned interface you call (written by rc1, beside you)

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

Write your code against these names from your first step; it compiles once rc1 returns.

## What changes in gate.rs

`check(stage, work_dir, current)` keeps its signature and callers (`check_at_completion`, `daemon/server/observer.rs::check_completion_gates`). Its body becomes:

```rust
let rounds = store::load_rounds(work_dir, &stage.id)?;
let rulings = store::load_rulings(work_dir, &stage.id)?;
let carried = store::load_carried(work_dir, &stage.id)?;
let exempt = Exempt::for_stage(stage, work_dir, &rounds, current);
let mut problems = coverage_problems(&rounds, current, &exempt);
let open = store::open_among(&rounds, &rulings, &carried);
// then as today: describe_open, failure_message, harvest_hint, bail
```

`coverage_problems` returns, in this order:

1. When no round `is_full()`: `no_unscoped_round(&rounds)`.
2. When at least one round `is_well_formed()` and `due_files` is not empty: the due problem, then one problem per `Err` entry of `exempt.moves`. Call `due_files` for this test and `file_coverage` for the reason groups: the stage's `reachable` check follows `due_files` from `check_completion_gates`, so a body that only filters `file_coverage` fails it.

Delete `stale_review`, `round_covers`, `same_base_changes`, `covers_review` and `no_gate_round`, and the `frozen_cover` and `base_move` imports they used. `covers`, `check_at_completion`, `harvest_hint`, `describe_open`, `failure_message` and the `test_support` module stay. Rewrite the module doc: completion needs every changed file covered by a review round at its current content (`coverage`), one well-formed unscoped round, and no open finding. Rewrite the doc of `check` the same way, and in `daemon/server/observer.rs` the sentence of `check_completion_gates` that says "the latest well-formed review round saw exactly its current changes" to "every changed file is covered by a review round at its current content".

## Refusal texts, exact

Doctrine quotes these; build them with `format!`, every path and base through `single_line`.

- No unscoped round: `no well-formed review round is recorded over the whole change`, followed, when `n` well-formed scoped rounds exist, by ` ({n} scoped round(s) recorded: a scoped round covers only the files it lists, and the gate needs one unscoped round)`. The prefix `no well-formed review round is recorded` must stay: the frozen contract `gate_scoped_contract_tests.rs::a_clean_scoped_round_does_not_satisfy_the_gate` asserts it and "scoped", and `daemon/server/observer_tests.rs`, `orchestrator/core/merge_handler/landing_verification_tests.rs` and `gate_tests.rs` assert "no well-formed review round".
- Due files: `{n} file(s) due for review{moved}: {parts}{forged}` where
  - `{moved}` is ` (the base commit moved from {old} to {new})` when `latest_full(&rounds)` has a base different from `current.base` (both non-empty), else empty;
  - `{parts}` joins with `; ` the non-empty groups, in this order: `changed since: a, b` (`DueReason::Unreviewed`), `also changed on the target branch: c` (`TargetChanged`), `no longer changed by the stage, which only an unscoped round covers: d` (`NoLongerChanged`); paths joined with `, `;
  - `{forged}` appends, for each round that `is_well_formed()`, has a non-empty base and is not `consistent()`: `; review round {n}'s recorded files do not hash to its fingerprint, so it covers no file`.
- Unreadable base: `the base commit moved from {base} to {current.base} and the bases could not be compared: {error}`.
- The last line of `failure_message`: `Run \`loom stage review status {stage_id}\` for the rounds, the open findings and the files due for review.` (replaces "the files changed since the latest review"). The open-finding, malformed-round and dispute lines keep their wording.

Text "scoped round(s) do not count" is deleted (common.md D2.1 b); after your change `rg -F 'do not count: a scoped round' loom/src` prints nothing.

## Tests

Tests stay under 50 lines each; `gate_tests.rs` is a test file without a length cap.

Keep unchanged (they pass under the new rule): `gate_allows_only_prose_changes` (per-file prose exemption; a source edit is due), `gate_fails_with_open_finding`, `gate_flattens_reviewer_text_in_its_message`, `gate_passes_when_later_round_resolves_finding` (round 1's fingerprint does not hash, round 2 covers), `a_malformed_latest_round_is_quoted_and_is_not_a_review`, `only_v2_standard_and_integration_verify_stages_are_gated`, `rulings_and_carried_findings_decide_what_stays_open`, `rounds_are_numbered_in_order_and_never_replaced`, `four_minor_only_rounds_never_exhaust_the_review_cap_and_the_gate_passes`, `one_open_major_exhausts_the_cap_after_four_rounds`, and in `gate_base_move_tests.rs`: `a_base_move_with_identical_stage_files_stays_covered`, `a_stage_file_changed_after_a_base_move_stays_stale`, `a_generated_file_differing_after_a_base_move_stays_stale`, `a_reviewed_change_the_target_adopted_stays_covered`, `reviewed_bytes_kept_over_a_target_change_are_stale`, `a_prose_only_target_change_stays_covered`, `a_prose_path_both_sides_changed_stays_covered`, `a_prose_edit_beside_a_base_move_stays_covered`, `a_code_change_on_the_target_beside_prose_stays_stale`, `a_protected_markdown_change_on_the_target_stays_stale`, `a_base_that_is_no_object_id_is_stale`.

Rewrite:

- `gate_tests.rs::new_deleted_files_base_changes_and_legacy_rounds_need_review` -> `new_deleted_files_moved_bases_and_baseless_rounds_are_due`: through `coverage::due_files` with `Exempt::default()`: a round of an empty change leaves `a.rs` due; a deletion after the round is due; a round on base `"base"` against a current base `"other"` with no `moves` entry covers nothing; a round with its base cleared covers nothing.
- `legacy_rounds_deserialize_without_exemption_fields` -> `baseless_records_deserialize_and_cover_nothing`: keep the deserialisation asserts; replace the `covers_review` asserts with `due_files == ["a.rs"]`.
- `missing_behaviour_needs_an_exact_fingerprint_match`: delete (the behaviour map is no longer read).
- `gate_fails_without_review_at_current_fingerprint` -> `gate_fails_while_an_edited_file_is_due`: assert `1 file(s) due for review`, `changed since: tests/x_contract.rs` and `loom stage review status s1`.
- `the_gate_covers_only_the_current_frozen_replacement_on_the_same_base`: keep the name; replace `round_covers`, `covers_review` and `stale_review` with `due_files` over the written round: the accepted replacement leaves nothing due; the `moved` snapshot (base `"other"`, `Exempt` with `frozen` from `frozen_cover::frozen_digests` and no `moves`) makes `tests/x_contract.rs` due; an arbitrary edit is due; an added `src/lib.rs` edit is due.
- `gate_freshness_tests.rs::multiline_string_edits_and_legacy_normalized_evidence_are_stale` -> `multiline_string_edits_are_due`: each edit inside a multi-line string is due; the reviewed snapshot leaves nothing due; drop the legacy behaviour half.
- `gate_base_move_tests.rs::a_reviewed_change_dropped_for_the_targets_version_is_stale`: assert `no longer changed by the stage, which only an unscoped round covers: src/shared.rs`.
- `gate_base_move_tests.rs::a_round_whose_files_do_not_hash_to_its_fingerprint_is_stale`: drop the "could not be compared" assert; keep "do not hash to its fingerprint"; add `changed since: src/stage.rs`.

Add to `gate_tests.rs`:

- `a_scoped_round_after_an_unscoped_one_passes_the_gate`: the walk of common.md D2.1 in the fixture's terms: unscoped round, edit, round scoped to the edited file, `check` passes.
- `the_due_problem_lists_each_reason_group`: a hand-built `Exempt` gives one path of each reason; the message holds the three groups in order and `the base commit moved from`.

## Commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib verify::review::gate
cargo test --manifest-path loom/Cargo.toml --lib daemon::server::observer
rustfmt --edition 2021 loom/src/verify/review/gate.rs loom/src/verify/review/gate_tests.rs loom/src/verify/review/gate_base_move_tests.rs loom/src/verify/review/gate_freshness_tests.rs loom/src/daemon/server/observer.rs
wc -l loom/src/verify/review/gate.rs
```

The crate does not compile without rc1's work. Do not wait: finish your edits, then report the first error and the commands still to run; the orchestrator runs them. gate.rs stays at or under 400 lines.

## Report

Files changed with production and test lines added and deleted; the refusal texts as they are in the code; test names kept, rewritten, deleted and added with results; anything the tree at the stage base contradicts.
