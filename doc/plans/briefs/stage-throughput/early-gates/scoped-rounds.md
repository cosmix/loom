# Brief: scoped-rounds (D5)

Read `doc/plans/briefs/stage-throughput/common.md` first. Working directory of the stage is `loom`; every path
below is relative to it. Agent type: `loom-software-engineer`.

DEVIATION: `has_unscoped_round` counts a round only when it is well-formed and unscoped (the D9 wording). The old
`verify_timing::round_recorded` counted any recorded round, a malformed one included. After this change a
stage holding only a malformed round no longer refuses a second full `loom check`. A malformed round needs a new
review anyway, so the refusal has nothing to protect.

Pinned cross-worker signature (worker `static-gates` calls it from `src/commands/verify_timing.rs` and compiles
against it; you add it and keep this exact signature and path):

```rust
/// True when a recorded round of `stage_id` is well-formed and has no `scope`.
pub fn has_unscoped_round(work_dir: &Path, stage_id: &str) -> Result<bool>
```

Path: `crate::verify::review::store::has_unscoped_round`. It returns the `Err` of `load_rounds` unchanged. Add it
first, before anything else, so worker `static-gates` can build.

## Goal

A `loom-review` block may carry `"scope": ["<worktree-relative file>", ...]`. The harvest records such a round as a
scoped round when every scope file and the base are unchanged between the reviewer's start and its stop,
whatever else changed. A scoped round's findings are open like any other. A scoped round never satisfies the review
gate, never counts as a recorded round for `verify_timing`, and `loom stage review status` labels it.

## Files owned (only these)

| File | Change |
| --- | --- |
| `src/verify/review/store.rs` | `scope` field, `mod scope`, re-export |
| `src/verify/review/store_scope.rs` | new: `ReviewRound::is_scoped`, `counts_for_gate`, `has_unscoped_round` |
| `src/verify/review/store_tests.rs` | literal + tests |
| `src/verify/review/report.rs` | `ParsedReview.scope`, `parse_scope`, tests |
| `src/verify/review/gate.rs` | latest gate round, message, `test_support::round` literal |
| `src/verify/review/gate_base_move_tests.rs` | literal only |
| `src/commands/hook/review_harvest.rs` | scoped harvest |
| `src/commands/hook/review_harvest_scope.rs` | new: scope helpers |
| `src/commands/hook/review_harvest_journal.rs` | new, only if `review_harvest.rs` would pass 400 lines: move `journal_suggestions` and `suggestion_entry` there |
| `src/commands/hook/review_harvest_tests.rs` | declare `review_harvest_scope_tests.rs` with `#[path = "review_harvest_scope_tests.rs"] mod scope_tests;` (as `dedupe` is) |
| `src/commands/hook/review_harvest_scope_tests.rs` | new: the non-contract harvest tests below, written with `use super::*;` |
| `src/commands/stage/review_status.rs` | label scoped rounds, baseline is the latest gate round |
| `src/commands/stage/review_status_tests.rs` | literal + tests |
| `src/commands/verify_timing_tests.rs` | literal + one test (worker `static-gates` owns `verify_timing.rs`) |
| `src/commands/hook/reviewer_model.rs` | literal in its inline test only |
| Literal-only files (add `scope: None,` to each `ReviewRound { .. }`): `src/host_verify/tests_complete_support.rs`, `src/daemon/server/observer_tests.rs`, `src/daemon/server/dispute_kinds_tests.rs`, `src/commands/usage/run_evidence_tests.rs`, `src/orchestrator/adjudication/apply_kinds_tests.rs`, `tests/check_timing_contracts.rs`, `tests/usage_evidence_contracts/support.rs`, `tests/adjudication_e2e/kinds.rs` | one line each |
| `maintainability-baseline.txt` | lower a row only for a function of yours that shrank; never raise a row |

Frozen, read-only (written by the contract session, see `contracts.md`): `src/verify/review/gate_scoped_contract_tests.rs` and
`src/commands/hook/review_harvest_scoped_contract_tests.rs`; their plain `mod` lines sit in `src/verify/review/mod.rs` and
`src/commands/hook/mod.rs`.

Read-only: `src/verify/review/{fingerprint,base_move,frozen_cover}.rs`, `src/commands/hook/{review_start,review_transcript,review_harvest_failure}.rs`,
`src/verify/review/gate_tests.rs` (its `fixture()` and `STAGE` are `pub(super)`), `src/commands/verify_timing.rs`.
`rg "ReviewRound \{" src tests` must show no literal without `scope` when you finish.

## Changes

### 1. Store (do first)

`src/verify/review/store.rs`, `ReviewRound` (L35-55, `deny_unknown_fields`): add after `files`

```rust
/// The worktree-relative files this round reviewed, sorted and unique; `None` when it reviewed the whole
/// change. A scoped round never satisfies the review gate.
#[serde(default, skip_serializing_if = "Option::is_none")]
pub scope: Option<Vec<String>>,
```

`RECORD_VERSION` stays 1; a record without the key loads as `None`. Declare the helper file the way `gate.rs`
declares its tests: `#[path = "store_scope.rs"] mod scope;` and `pub use scope::has_unscoped_round;`. In
`store_scope.rs`:

```rust
impl ReviewRound {
    pub fn is_scoped(&self) -> bool { self.scope.is_some() }
    /// Well-formed and covering the whole change: the only kind the review gate and `verify_timing` count.
    pub fn counts_for_gate(&self) -> bool { self.is_well_formed() && !self.is_scoped() }
}
pub fn has_unscoped_round(work_dir: &Path, stage_id: &str) -> Result<bool>   // load_rounds(...)?.iter().any(counts_for_gate)
```

`store.rs` is 372 lines and must stay at or under 400, which is why the helpers live in a child file. Leave
`open_among` unchanged: findings of a scoped well-formed round are open, and a later well-formed round (scoped or
not) that lists them as `resolved` closes them. Property NOT to copy from `next_round` (the old
`round_recorded` test): it counts every file, malformed and scoped included.

### 2. Gate

`src/verify/review/gate.rs` `check` (L57-77): replace `rounds.iter().rev().find(|round| round.is_well_formed())`
with `.find(|round| round.counts_for_gate())`. When no such round exists the problem text starts with the existing
`no well-formed review round is recorded` (five tests assert that substring; keep it first). When scoped well-formed
rounds exist, append ` (n scoped round(s) do not count: a scoped round covers part of the change)`. `stale_review`
and `round_covers` already take the round they are given, so they need no change. Update the `test_support::round`
literal with `scope: None`. The contract test module is not declared here: the contract file is a plain module of
`verify::review` (`contracts.md`).

### 3. Report parsing

`src/verify/review/report.rs`: add `pub scope: Option<Vec<String>>` to `ParsedReview` (it derives `Default`, and
`parse_review` builds it with `..ParsedReview::default()`, so no other literal changes). In `parse_review` set
`scope: parse_scope(object)?`. `parse_scope(object: &Map<String, Value>) -> Result<Option<Vec<String>>, String>`:

- key absent or `null`: `None`;
- not an array: `"scope must be an array of file paths"`;
- empty array: `"scope must name at least one file; leave it out to review the whole change"`;
- more than 100 entries: `"scope names more than 100 files"`;
- an entry that is not a string, is empty, starts with `/`, holds `\`, `*`, `?`, `[`, `{` or a NUL byte, or has a
  component equal to `..`, `.` or empty (`a//b`): `format!("scope entry {entry:?} is not a plain worktree-relative file path (no globs, no '..')")`;
- otherwise `Some(sorted, deduplicated list)` (collect through a `BTreeSet`).

Pattern to follow: `parse_ids` (same file). Property NOT to copy: `parse_ids` keeps order and duplicates.

### 4. Harvest

`src/commands/hook/review_harvest_scope.rs` (new, declared in `review_harvest.rs` as
`#[path = "review_harvest_scope.rs"] mod scope;` next to `mod failure;`):

```rust
/// `parsed` unchanged, or `Err(reason)` when its scope names a file that is not in `reviewed.files`
/// (the files the stage had changed when the reviewer started): the round is then malformed.
pub(super) fn validate(parsed: Result<ParsedReview, String>, reviewed: &ChangeFingerprint)
    -> Result<ParsedReview, String>

/// Whether `current` still has the base and every scope file of `reviewed`, with the same digest.
pub(super) fn scope_intact(scope: &[String], reviewed: &ChangeFingerprint, current: &ChangeFingerprint) -> bool
```

`reviewed.files` and `current.files` are `BTreeMap<path, sha256-or-"deleted">`. `scope_intact` is true when
`current.base == reviewed.base` and for each path `current.files.get(p) == reviewed.files.get(p)`. The reason text
of `validate`: `format!("scope names {path:?}, which the stage had not changed when the review started")`.

`harvest` in `review_harvest.rs` (L148-195): after `review_start::load`, `let parsed = scope::validate(parsed, &reviewed);`.
Inside the `record_round` closure replace

```rust
if current != reviewed { return Err(HarvestFailure::WorktreeChanged.into()); }
```

with

```rust
let scope = parsed.as_ref().ok().and_then(|review| review.scope.clone());
let intact = match &scope {
    Some(scope) => scope::scope_intact(scope, &reviewed, &current),
    None => current == reviewed,
};
if !intact { return Err(HarvestFailure::WorktreeChanged.into()); }
```

`build_round` (L275-320) copies the parsed scope into the round (`scope: review.scope`; `None` for a malformed
round, whose `Err` arm returns before the review is read) and still records `reviewed`'s fingerprint, base,
behaviour and files: the round says what the reviewer saw. Add the field to its literal. `records_same_review`
(L205-227) gains `&& round.scope == review.scope` in its `Ok(review)` arm so a repeat stop of a scoped report is
still a duplicate and a scoped and an unscoped report of one agent at one fingerprint are different rounds.
`review_harvest.rs` is 371 lines: if the result passes 400 after `cargo fmt`, move `journal_suggestions` and
`suggestion_entry` to `review_harvest_journal.rs` (declare it with `#[path]`, `pub(super)` items, update the two
call sites).

### 5. Review status

`src/commands/stage/review_status.rs`: in `print_rounds` append `  scoped to <n> file(s): <a>, <b>` (single-line each
path, at most 5 paths then `...`) for a scoped round. `print_base_move_cover` (L150) and `diff_baseline` (L239)
select `rounds.iter().rev().find(|round| round.counts_for_gate())` instead of the latest well-formed round; the
`(no well-formed round is recorded; ...)` note becomes `(no unscoped well-formed round is recorded; ...)`. Update
the doc comment of `freshness_report` that names the gate's selector. Check the strings in
`review_status_tests.rs` (`rg "well-formed" src/commands/stage/review_status_tests.rs`) and keep every
assertion that still holds.

## Tests

- `store_tests.rs`: `a_record_without_scope_loads_as_unscoped` (write a round JSON by hand without the key, load,
  `scope == None`); `a_scope_round_trips`; `has_unscoped_round_counts_only_well_formed_unscoped` (cases: none;
  one scoped; one malformed; one malformed plus one scoped; one well-formed unscoped) asserting false, false, false,
  false, true. Fails an implementation that tests only `scope.is_none()` or only `is_well_formed()`.
- `report.rs` inline: `scope_is_parsed_sorted_and_deduplicated`, `a_glob_scope_entry_is_malformed`,
  `a_dotdot_scope_entry_is_malformed`, `an_empty_scope_is_malformed`, `a_block_without_scope_has_none`.
- Contracts (frozen, `contracts.md` items 7 to 10): `a_clean_scoped_round_does_not_satisfy_the_gate`
  (`verify::review::gate_scoped_contract_tests`), `a_scoped_round_is_recorded_when_another_file_changed`,
  `a_scoped_round_is_refused_when_a_scope_file_changed` and `a_scope_path_leaving_the_worktree_makes_the_round_malformed`
  (`commands::hook::review_harvest_scoped_contract_tests`). The last one pins the `parse_scope` rule of step 3 (a `..` entry
  is malformed). They import only `pub`/`pub(crate)` items: `harvest`, `Harvest`, `HarvestInput`, `store::load_rounds`,
  `gate::check`. Step 4's `scope::validate` and `scope_intact` stay `pub(super)` inside `review_harvest.rs`.
- `store_tests.rs` also gets `a_scoped_round_finding_stays_open`: a scoped well-formed round with one finding and a later
  unscoped clean round that does not list it as `resolved`; `open_among` returns the finding id.
- `review_harvest_scope_tests.rs` (non-contract, `use super::*;` through `review_harvest_tests.rs`, so it may use that file's
  `fixture`, `REVIEW`, `CONTRACT_FILE`): a `SCOPED_REVIEW` const as in the contract sheet, then
  - `a_scope_naming_an_unchanged_file_makes_the_round_malformed`: scope `["README-not-changed.md"]`; `Recorded` with
    `malformed: Some(..)` containing `had not changed`, and the loaded round has `scope == None`;
  - `a_repeated_scoped_stop_is_a_duplicate`: harvest twice, the second is `Harvest::Duplicate { round: 1 }`;
  - `an_unscoped_report_is_still_refused_after_another_file_changed`: `fixture(2, REVIEW)`, write `changed.txt`,
    `failure_cause(&error) == Some("worktree_changed")` (the control of the contract above).
- `review_status_tests.rs`: `a_scoped_round_is_labelled_and_is_not_the_baseline` (rounds: one unscoped, one scoped
  later; the diff baseline is the unscoped round's files; `print_rounds` output is not captured, so assert on
  `freshness_report` lines and on a pure helper you extract for the label, e.g. `fn scope_label(&ReviewRound) ->
  Option<String>`).
- `verify_timing_tests.rs`: `a_scoped_round_does_not_refuse_a_full_check` (write a round with `scope: Some(..)`;
  `refused(work, &CheckSelection::All, false)` is `None`). It passes only once worker `static-gates` has switched
  `round_recorded`; if that edit is not in the tree when you test, report it.

## Traps

- `ReviewRound` derives `PartialEq`; test helpers that compare rounds still work.
- `deny_unknown_fields` is on `ReviewRound`: an old reader would reject `scope`, which is acceptable (no migration).
- A scoped round is recorded at the start snapshot's fingerprint and files, like an unscoped one. Do not record
  the current fingerprint: the reviewer did not see it.
- `scope_intact` compares the base too: a moved base changes every digest basis, so it counts as a change.
- `harvest` must keep the order "repeat check first, then the changed-tree refusal" (the comment at L160 explains it).
- Every function stays under 50 lines; `review_harvest.rs`, `store.rs`, `gate.rs` stay under 400.

## Verify (module filters only, never the full suite)

```text
cargo test --lib verify::review
cargo test --lib commands::hook::review_harvest
cargo test --lib commands::hook::reviewer_model
cargo test --lib commands::stage::review_status
cargo test --lib commands::verify::timing
cargo test --lib host_verify::tests_apply
cargo test --lib host_verify::tests_child_complete
cargo test --lib daemon::server
cargo test --lib commands::usage
cargo test --lib orchestrator::adjudication
cargo test --test check_timing_contracts
cargo test --test usage_evidence_contracts
cargo test --test adjudication_e2e
cargo clippy --lib --tests -- -D warnings
cargo fmt --check
```
