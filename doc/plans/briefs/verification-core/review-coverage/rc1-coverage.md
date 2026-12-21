# review-coverage / rc1-coverage

Plan `verification-core` (`doc/plans/execution-rebuild/PLAN-verification-core.md`), stage `review-coverage`, decision D2.1.

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.1 and the rules), then this brief. Statements about the tree were read at 3d7d3271f. Plan 1 (`tail-and-shape`) runs before this stage: read every file again at the stage base (`loom map --outline <file>`, then the range) and anchor each edit by symbol or sentinel text, never by line number. Where the tree at the stage base contradicts this brief, stop and report the symbol you found; change nothing on your own.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

The frozen contract file `loom/src/verify/review/coverage_contract_tests.rs` is read-only for you. Its tests call the API below; make them pass. Workers rc1 to rc4 run side by side on disjoint files; never edit a file outside your list.

## Files owned

- `loom/src/verify/review/coverage.rs` (new)
- `loom/src/verify/review/coverage_tests.rs` (new)
- `loom/src/verify/review/base_move.rs`
- `loom/src/verify/review/mod.rs`
- `loom/src/verify/review/store_scope.rs`
- `loom/src/verify/review/store.rs` (the doc comment of `ReviewRound::scope` only)
- `loom/src/verify/review/store_tests.rs`

## The rule you implement

A changed file is covered at its current content when a usable round recorded that digest for it and reviewed it: the round is unscoped, or lists the file in `scope`. A file is due when it is changed and not covered. The gate (rc2) passes when nothing is due, one well-formed unscoped round exists, and no finding is open. You write the rule; rc2 writes the gate's texts, rc3 the park count, rc4 the status output. Nothing in the rule reads a file type beyond `prose::is_prose`, so it holds for a project in any language.

## Pinned interface

Other workers compile against exactly this. Do not change a name, field or signature.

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
    /// For each path the latest full round recorded that is no longer a stage change and is in `between`:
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

## Design

`file_coverage(rounds, current, exempt)`:

1. `usable`: the rounds that are `is_well_formed()` and `consistent()`, in slice order (`store::load_rounds` returns them by number). `full = latest_full(rounds)`.
2. For each `(path, digest)` of `current.files`, in this order:
   - `prose::is_prose(path)`: `Coverage::Prose`.
   - `full` exists, `full.base == current.base`, and `frozen_cover::only_intact_frozen(std::slice::from_ref(path), &current.files, &exempt.frozen)`: `Coverage::Frozen`.
   - A round of `usable` *reviewed* the path at this digest (`round.files.get(path) == Some(digest)` and `round.scope` is `None` or contains `path`) on a *proven base* (`round.base == current.base`, or `exempt.moves.get(&round.base)` is `Some(Ok(m))` with `!m.between.contains(path)`): `Covered { round }`, naming the latest such round.
   - Else, when some usable round reviewed the path at this digest on a base whose `MovedBase.between` contains the path: `Due(TargetChanged)` (reviewed bytes kept over a target-branch change, which would revert it).
   - Else `Due(Unreviewed)`.
3. When `full` exists and `full.base != current.base`: for each `(path, seen)` of `full.files` that is not prose and not a key of `current.files`, the path is `Due(NoLongerChanged)` unless `exempt.moves.get(&full.base)` is `Some(Ok(m))` with `m.between.contains(path)` and `m.held.get(path) == Some(&Some(seen.clone()))` (the target branch carries the reviewed change).
4. Sort by path. `due_files` filters `Due(_)` and returns the paths.

`Exempt::for_stage(stage, work_dir, rounds, current)`:

- `frozen = frozen_cover::frozen_digests(stage, work_dir).unwrap_or_default()`.
- The bases to judge: `round.base` of every usable round for which `base_move::moved(round, current)` holds (both bases non-empty and different), deduplicated. None: return with `moves` empty and no git call.
- Otherwise resolve git once: `crate::stage_service::observer::stage_worktree_and_target(work_dir, stage)`. For each base, `base_move::moved_base(&repo, base, &current.base, &held_paths)`, where `held_paths` are the non-prose paths of `latest_full(rounds)` that are not keys of `current.files`, when that round's base is this base, and empty otherwise. Store `Ok(MovedBase)` or `Err(format!("{error:#}"))`; a failure to resolve the worktree is stored as the error of every base. `for_stage` never fails: an unreadable base only leaves files due.

`base_move.rs`:

- Keep `moved`, `object_id`, `committed_digest`, and the module's rules text, rewritten to say the rules are applied per path and per round by `coverage`.
- Add `pub(super) fn moved_base(repo: &WorktreeGit, old: &str, new: &str, held_paths: &[String]) -> Result<MovedBase>`: both bases through `object_id`, `between` from one `changed_names` call (the same `DiffNames` the current `unproven` builds), `held` = `committed_digest(repo, new, path)` for each held path in `between`.
- Delete `Unproven`, `unproven`, `unproven_for_stage` and `carried_by_base`: coverage replaces them. Their only caller is `gate::stale_review`, which rc2 deletes.

`store_scope.rs`: add `is_full`, delete `counts_for_gate`, make `has_unscoped_round` use `is_full` (its callers in `commands/verify_timing.rs` and `commands/subagents/fix_lane.rs` keep their meaning and are not edited; plan 1 may have deleted some of the verify_timing callers). Rewrite the module doc: a scoped round covers only the files it lists, and its `resolved` closes only findings on them. In `store.rs` rewrite the doc comment of `ReviewRound::scope` the same way ("A scoped round never satisfies the review gate" goes). `store.rs` is near the 400-line cap: the edit keeps its line count.

`mod.rs`: add `pub mod coverage;`, update the module doc's description of the gate, and keep the `#[cfg(test)] mod coverage_contract_tests;` line the contract freeze adds.

Reasons a reviewer will ask for:

- Only a scoped round's scope files count: the harvest proves only those unchanged between review start and harvest (`commands/hook/review_harvest_scope.rs`, `intact`); its other `files` digests may be stale.
- A round with an empty base or whose files do not hash to its fingerprint covers nothing: coverage trusts per-path digests, as `base_move` already did (the forged-round test in `gate_base_move_tests.rs`), and `host_verify/tests_complete_support.rs` builds its stale round exactly that way.
- The frozen exemption keeps today's condition, the base of the latest full round: after a base move an intact frozen file must be covered by a round on a proven base, so a frozen file kept over a target-branch change is never exempt.
- Paths no longer changed by the stage are judged only against the latest full round: any later unscoped round on the current base does not record them, so it clears them, and no scoped round can list them (the harvest refuses a scope path outside the change set).
- `ReviewRound.behaviour` and `ChangeFingerprint.behaviour` stay recorded and are no longer read: removing them edits struct literals in about 25 files across other territories and frozen contracts. Do not touch them; report them.

## Tests (`coverage_tests.rs`, declared `#[cfg(test)] #[path = "coverage_tests.rs"] mod tests;` in coverage.rs)

Build rounds from `fingerprint::fingerprint_from("base", ...)` snapshots so they are consistent; base `"base"` needs no git. Each test under 50 lines.

- `an_unscoped_round_covers_every_file_at_its_digest`: nothing due at the reviewed snapshot.
- `an_edited_file_is_due_until_a_round_records_its_new_digest`.
- `a_scoped_round_covers_only_its_scope_files`: the round's `files` holds the other file's new digest; that file stays due.
- `the_latest_covering_round_is_named`.
- `prose_is_never_due_and_protected_markdown_is`: `doc/x.md` Prose; `skills/a/SKILL.md` due.
- `a_deleted_file_is_covered_only_as_deleted`. The frozen contract `a-file-deleted-or-renamed-after-its-round-is-due-once-and-then-covered` asks the same of the whole path: a path deleted or renamed after its covering round is due once, a round scoped to it covers it as deleted, and a path that left the fingerprint (added in the stage, then deleted) is never due. No path may stay due because no later round can hash it.
- `a_round_without_a_base_or_with_a_forged_fingerprint_covers_nothing`.
- `a_malformed_round_covers_nothing`.
- `an_intact_frozen_file_is_exempt_only_on_the_latest_full_rounds_base`: `Exempt.frozen` set by hand.
- `a_moved_base_covers_only_files_the_target_left_alone`: `Exempt.moves` set by hand (`between` holds one path): that path is `Due(TargetChanged)`, the other is covered.
- `an_unreadable_moved_base_covers_nothing`: `moves` holds `Err`.
- `a_dropped_change_is_due_unless_the_new_base_holds_it`: `held` equal to the seen digest clears it; a different digest leaves `Due(NoLongerChanged)`.
- `exempt_for_stage_reads_no_git_without_a_moved_base`: a stage with no worktree and same-base rounds returns `moves` empty.

In `store_tests.rs` rewrite the `counts_for_gate` assertion of `a_record_without_scope_loads_as_unscoped` to `is_full`; keep `has_unscoped_round_counts_only_well_formed_unscoped` unchanged.

## Commands

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
cargo test --manifest-path loom/Cargo.toml --lib verify::review::coverage
cargo test --manifest-path loom/Cargo.toml --lib verify::review::store
rustfmt --edition 2021 loom/src/verify/review/coverage.rs loom/src/verify/review/coverage_tests.rs loom/src/verify/review/base_move.rs loom/src/verify/review/mod.rs loom/src/verify/review/store_scope.rs loom/src/verify/review/store.rs loom/src/verify/review/store_tests.rs
wc -l loom/src/verify/review/coverage.rs loom/src/verify/review/base_move.rs loom/src/verify/review/store.rs
```

The crate compiles once rc2, rc3 and rc4 have removed their `counts_for_gate` calls and rc2 its calls of the deleted `base_move` items; until then, `cargo check` errors that name only those calls in their files are expected. Do not wait: finish your edits, then report the first error and the commands still to run; the orchestrator runs them. Delete `counts_for_gate` and the `Unproven` items as your last step. Production files stay at or under 400 lines and functions at or under 50.

## Report

Files changed with production and test lines added and deleted; the final signatures (they must equal the pinned block); test names and results; any contradiction with common.md or this brief, with file and symbol.
