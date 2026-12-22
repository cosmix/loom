Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w3-symbols: symbol claims (P3) and consumers (P5), and the two entry points

Stage `plan-claims`, worker `w3-symbols`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: it fills the two pinned entry points that stage `stage-start-claims` calls, and its tests iterate over three fixture languages; about 30 minutes). Builds decisions P3 and P5 (design G4, G5, G8). Runs beside w1-git-tree, w2-paths and w4-verify-wiring.

## Files you own

- `loom/src/plan/claims/symbols.rs` (new; the main agent created it holding the `//!` line and the pinned signatures with stub bodies)
- `loom/src/plan/claims/consumers.rs` (new; same state)
- `loom/src/plan/claims/mod.rs` (bodies of `resolve_claims` and `unowned_consumers`; deletion of `STUB` and `stub`; nothing else, the foundation lines stay)
- `loom/src/plan/claims/tests.rs` (new tests; deletion of two tests)
- `loom/tests/compiled_skeleton_contracts.rs` (deletion of the contract `claim_stubs_fail_loudly` only)

## Files you read only

- `loom/src/plan/claims/paths.rs` (w2): you call `owned_by` and `resolve_paths` by the pinned signatures.
- `loom/src/plan/claims/git_tree.rs` (w1): the real `GitTree`; your tests use a fake.
- `loom/src/models/stage/units.rs`: `UnitSpec { id, owns, creates, changes, brief, after, lane, facts, check, why }`; `WaivedPath` (field `path`) is re-exported by `crate::plan::schema`. Read the exact field names there before the first edit.

## Code map (read at 62beb743c; the claims module does not exist at that commit, it comes from stage compiled-skeleton plus this stage's foundation step)

| File | Symbol | Today |
| --- | --- | --- |
| loom/src/plan/claims/mod.rs | `TreeView`, `StageUnits { stage_id, units, waive, exempt_paths }`, `ClaimText`, `ClaimKind`, `ClaimFailure`, `ClaimWarning`, `ConsumerReport`, `resolve_claims`, `unowned_consumers` | pinned by stage compiled-skeleton (its brief w3-claims.md); the two entry points return `Err(stub(..))` |
| loom/src/plan/claims/mod.rs | private `STUB`, `stub` | the loud stub text `replaced by stage plan-claims` |
| loom/src/plan/claims/tests.rs | `FakeTree`, `both_entry_points_fail_loudly_until_plan_claims_fills_them`, `the_git_tree_view_fails_loudly_too`, `findings_carry_the_unit_the_stage_the_claim_and_the_reason`, `the_trait_is_object_safe_and_takes_a_fake` | `FakeTree` holds a file list only |
| loom/tests/compiled_skeleton_contracts.rs | `claim_stubs_fail_loudly` | pins the stubs this stage replaces |
| loom/src/plan/claims/paths.rs | `owned_by(path, owns) -> bool`, `resolve_paths` | w2 |

Read this map again at the stage base before the first edit, anchor by symbol and never by line number, and report a name that moved.

## Pinned signatures

```rust
// loom/src/plan/claims/symbols.rs
pub(super) fn segments(sym: &str) -> Vec<&str>;
pub(super) fn too_common(sym: &str) -> bool;
pub(super) fn holders(tree: &dyn TreeView, sym: &str) -> Result<Vec<String>>;
pub(super) fn resolve_symbols(
    tree: &dyn TreeView,
    plan: &[StageUnits<'_>],
    only_stage: Option<&str>,
    excluded: &[String],
) -> Result<Vec<ClaimFailure>>;
// loom/src/plan/claims/mod.rs (compiled-skeleton, unchanged)
pub fn resolve_claims(tree: &dyn TreeView, plan: &[StageUnits<'_>], only_stage: Option<&str>, texts: &[ClaimText]) -> Result<Vec<ClaimFailure>>;
pub fn unowned_consumers(tree: &dyn TreeView, plan: &[StageUnits<'_>], only_stage: Option<&str>, excluded: &[String]) -> Result<ConsumerReport>;
// loom/src/plan/claims/paths.rs (w2, called)
pub(super) fn owned_by(path: &str, owns: &[String]) -> bool;
pub(super) fn resolve_paths(tree: &dyn TreeView, plan: &[StageUnits<'_>], only_stage: Option<&str>, texts: &[ClaimText]) -> Result<Vec<ClaimFailure>>;
```

You may add private or `pub(super)` helpers beside these (listed in the steps). No other pinned item changes.

## The rules

**Segments.** `segments(sym)` splits on `::`, `.`, `#` and `/` and drops empty parts. `Store::load_all`, `store.load_all`, `Store#load_all` and `store/load_all` all give `["Store"|"store", "load_all"]`. `last` is the final segment; `qual` the one before it, when there is one. One segment means unqualified.

**Too common.** `too_common(seg)` is true when `seg.len() < 8` and `seg` holds no `_` and no ASCII uppercase at a byte index of 1 or more. It applies to an unqualified symbol only (the single segment). A too-common unqualified `changes` or `creates` symbol makes no claim and draws the note `<stage>/<unit>: '<sym>' is too common to check; qualify it with its type, module or package (Type::<sym>, module.<sym>, pkg/<sym>)`. `load`, `Store`, `id`, `run` are too common; `load_store`, `LoadStore`, `loadstore1` (8 characters) and `dispatch` (8) are not. A qualified symbol is always checked, whatever its segments' length.

**Holders.** `holders(tree, sym)` is `tree.files_holding_word(last)`, intersected with `tree.files_holding_word(qual)` when qualified (a file holds a qualified symbol when it holds the last segment and the segment before it, each as a whole word; the literal text between them is never scanned because separators differ by language). Both lists are sorted; the result is sorted and each path once. A symbol with no segment gives `Ok(vec![])`.

**Hits that never count.** For `changes`, `creates` and consumers alike, a private `fn counted(files, excluded, plan) -> Vec<String>` drops from the holders every path in `excluded` (exact match: the plan file and the plan's inputs, which name every symbol the plan is about) and every file `owned_by(file, exempt)` accepts for the `exempt_paths` of any stage of `plan` (contract files, harness globs, regenerated globs). Without it a committed plan fails every `creates` it states and passes every misspelled `changes`. "Holders" below means the counted ones.

**Changes.** A `changes` symbol with no holder fails: kind `ClaimKind::ChangesSymbol`, `claim` the symbol, `reason` `no tracked file holds <sym> as a whole word`. It does not fail when another unit of a checked stage (every stage when `only_stage` is `None`, else that stage) lists the same symbol in `creates`: same last segment and, when both are qualified, the same segment before it. A skeleton stage creates a stub a later stage changes, and at `loom plan verify` neither exists yet.

**Creates.** A `creates` symbol fails when `holders` minus the files `owned_by(file, &unit.owns)` accepts and minus the files a `waive` of any stage of `plan` lists is non-empty: kind `ClaimKind::CreatesSymbol`, `reason` `<sym> already exists in <first path> (+<N> more) outside the unit's owns`, where `(+<N> more) ` is left out when N is 0 and N is the count after the first. A creates symbol with no holder passes.

**Unsearchable.** A segment holding whitespace or a control character is not sent to the tree (`files_holding_word` refuses it). `resolve_symbols` records a failure for it with reason `symbol holds whitespace or a control character` and moves on.

**Consumers (P5, design G5).** For each unit of each checked stage and each `changes` symbol that is not a too-common unqualified one: consumers are the counted holders of the symbol minus every file for which `owned_by(file, &all_owns)` holds, where `all_owns` is every `owns` entry of every unit of `plan` (all stages, not only the checked ones) minus every file for which `owned_by(file, &[waive.path.clone()])` holds for some `waive` of any stage of `plan`. Up to 50 consumers: one `ClaimWarning` per file, kind `ClaimKind::Consumer`, `claim` the symbol, `reason` `<path> holds <sym>; no unit owns it and no waive lists it`. Over 50: one `ClaimWarning` with the reason `<count> files hold <sym> and no unit owns them, e.g. <first five paths, comma and space separated>`. A changes symbol with no holder is not a consumer matter (the failure comes from `resolve_claims`). `notes` of the report holds the too-common line of each skipped symbol of the checked stages, from `creates` and from `changes`, each (stage, unit, symbol) once: it is the one place such a note reaches the caller, because `resolve_claims` returns failures alone.

`resolve_claims` = `resolve_paths(..)?` followed by `resolve_symbols(..)?`, called with `excluded` the `source` of every text. `resolve_symbols` skips a too-common name without a word; the consumer report carries the note.

## Steps

1. `symbols.rs`: write `segments`, `too_common`, `holders`, a private `searchable(seg) -> bool`, a `pub(super) fn checked<'a>(plan: &'a [StageUnits<'a>], only_stage: Option<&str>) -> impl Iterator<Item = &'a StageUnits<'a>>` (every stage, or the one whose `stage_id` equals `only_stage`), a `pub(super) struct HolderCache<'t>` holding `&'t dyn TreeView` and a `RefCell<HashMap<String, Vec<String>>>` keyed by the symbol, with `pub(super) fn get(&self, sym: &str) -> Result<Vec<String>>` that calls `holders` once per symbol (design G7: at most one process pair per symbol), and `resolve_symbols`. Replace every stub body; the text `replaced by stage plan-claims` must not remain in your files.
2. `consumers.rs`: write `pub(super) fn consumers(tree: &dyn TreeView, plan: &[StageUnits<'_>], only_stage: Option<&str>, excluded: &[String]) -> Result<ConsumerReport>` implementing the Consumers rule with one `HolderCache`.
3. `mod.rs`: `resolve_claims` and `unowned_consumers` call `paths::resolve_paths`, `symbols::resolve_symbols` and `consumers::consumers` as described. Delete the private `STUB` and `stub` and any helper only they used. If the compile then names another file still using them (a stub of w1's `git_tree.rs`), report it and keep the helpers until w1 has returned.
4. `tests.rs`: delete `both_entry_points_fail_loudly_until_plan_claims_fills_them` and `the_git_tree_view_fails_loudly_too`, and the comment above them. Extend `FakeTree` to hold `Vec<(String, String)>` (path, content): `tracked_files` the sorted paths; `exists` as the skeleton tests expect (update the two surviving tests to build it from the new shape); `files_holding_word` returns, sorted, the paths whose content holds the word with ASCII word boundaries (a word character is an ASCII letter, digit or `_`; case sensitive). Keep it a small private helper in the test file; do not reuse production matching.
5. `loom/tests/compiled_skeleton_contracts.rs`: delete `claim_stubs_fail_loudly` and any import, helper or fixture only it used.

## Tests (`claims/tests.rs`, FakeTree over three fixture repositories)

Fixtures: Python `src/store/load.py` (`def load_store(path):`), `src/app/main.py` (`from store.load import load_store`), `tests/test_load.py` (`load_store`); Go `internal/store/load.go` (`func LoadStoreV8() {}`), `cmd/app/main.go` (`LoadStoreV8()`); Rust `loom/src/store.rs` (`impl Store { pub fn load_all(&self) {} }`), `loom/src/report.rs` (`fn load_all() {}`, no `Store`), `loom/src/app.rs` (`Store::load_all`). Build units with `facts: UnitFacts::default()`, `lane: Lane::Haiku`, empty unused vectors.

- `segments_split_on_every_separator`: `Store::load_all`, `store.load_all`, `Store#load_all`, `store/load_all` each give two segments; `a::` gives one; an empty string gives none.
- `the_too_common_rule_is_length_underscore_and_inner_capital`: `load`, `Store`, `id` true; `load_x` (underscore), `LoadX` (inner capital), `dispatch` (8 characters) false. Rejects a rule of length alone and one that counts a leading capital.
- `a_changes_symbol_without_a_hit_fails`: Go `LoadStoreV9` (the tree holds `LoadStoreV8`, so a substring or prefix match would pass it): one `ChangesSymbol` failure with the reason `no tracked file holds LoadStoreV9 as a whole word`. Python `load_stor` and Rust `Store::load_none` fail the same way. Rejects a scan that skips changes and a substring match.
- `a_creates_symbol_outside_owns_fails`: Python unit creates `load_store` and owns only `src/app/main.py`: `CreatesSymbol` failure naming `src/store/load.py` with `(+1 more)` (the tests file also holds it) and `outside the unit's owns`; the same unit owning `src/**/*.py` and `tests/*.py` passes; a creates symbol no file holds passes. Rejects owns ignored.
- `a_qualified_symbol_needs_both_segments`: Rust `Store::load_all` is held by `loom/src/store.rs` and `loom/src/app.rs` and not by `loom/src/report.rs`; `holders` returns the first two; a changes claim `Store::load_all` passes; `Report::load_all` fails although `load_all` is held. Rejects a last-segment-only match. The Python form `store.load_store` and the Go form `store.LoadStoreV8` resolve through the same rule (a file holding both words).
- `a_too_common_name_draws_a_note_only`: changes `load` and `Store` (unqualified): `resolve_claims` returns no failure for them even though `load` is held nowhere as a word in the Go tree; `unowned_consumers` returns no warning and the note `s1/u1: 'load' is too common to check; qualify it with its type, module or package (Type::load, module.load, pkg/load)` (stage `s1`, unit `u1`); a unit with `creates: [run]` and no `changes` draws the same note for `run` from `unowned_consumers`, once, and one that lists `run` in both lists draws it once. Rejects a scan of short names, and a `creates` note nobody prints.
- `an_unowned_consumer_warns_and_owning_or_waiving_clears_it`: Python unit changes `load_store` and owns `src/store/load.py`: warnings for `src/app/main.py` and `tests/test_load.py`, kind `Consumer`, reason `src/app/main.py holds load_store; no unit owns it and no waive lists it`. A second unit of another stage owning `src/app/*.py` clears the first (all-plan ownership); a `waive` path `tests/test_load.py` clears the second; both applied: no warning. `only_stage` limits the checked stages but not the owners. Rejects ownership read from the checked stage only.
- `over_fifty_consumers_make_one_line`: 51 unowned Go files hold `LoadStoreV8`: one warning with `51 files hold LoadStoreV8 and no unit owns them, e.g ` and five paths; 50 files give 50 warnings. Rejects a missing bound and an off-by-one.
- `the_plan_and_its_briefs_are_no_hits`: the plan file and a brief hold `load_stor` (a misspelling) and `migrate_store` (new), both are texts of `resolve_claims`: the `changes` claim `load_stor` still fails and the `creates` claim `migrate_store` passes; with the brief left out of the texts the `creates` claim fails naming it. Rejects a hit in the plan's own text.
- `a_symbol_another_unit_creates_may_be_changed`: a skeleton stage's Go unit creates `LoadStoreV9`, a later stage's unit changes it, the tree holds it nowhere: no failure with `only_stage` `None`; one failure with `only_stage` the later stage; two units of one stage, one creating and one changing it: no failure with `only_stage` that stage. Rejects a rule that refuses every plan with a skeleton stage.
- `generated_and_contract_files_are_no_hits`: `web/dist/app.js` and `tests/test_contract.py` hold `load_store` and are under `exempt_paths`: no consumer warning for them and no `creates` failure from them; a `waive` on `docs/design.md` clears a `creates` hit there. Rejects a warning no unit may own away.
- `the_plan_and_its_briefs_are_never_consumers`: the plan file and a brief hold the symbol and are in `excluded`: no warning for them; the same files not excluded warn.

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/plan/claims/symbols.rs loom/src/plan/claims/consumers.rs loom/src/plan/claims/mod.rs loom/src/plan/claims/tests.rs loom/tests/compiled_skeleton_contracts.rs
cargo test --manifest-path loom/Cargo.toml --lib plan::claims
cargo test --manifest-path loom/Cargo.toml --test compiled_skeleton_contracts
```

Your code calls w2's `owned_by` and `resolve_paths`. Finish your edits and use `cargo check`; if the test commands fail only because w2's code is missing, report the first error and the commands still to run; the orchestrator runs them.

## Traps

- `files_holding_word` returns `Err` for a word with whitespace or a control character (design G1): the Unsearchable rule keeps one bad symbol from aborting the check.
- `holders` is two tree calls for a qualified symbol and one otherwise; the cache keeps a plan that repeats a symbol at one pair per symbol.
- `only_stage` selects the stages whose claims are checked; ownership and waive always read the whole `plan` (design G5).
- No pattern is built from plan text; the glob parse lives in w2's `owned_by`.
- No toolchain assumption in any name or comment: the fixtures are Python, Go and Rust on equal footing.
- `tests.rs` has no length cap; each test function stays under 50 lines, so share fixture builders.

## Report back

Files changed, compile and test tails, names that moved, anything unresolved (including a stub helper kept for w1). Nothing for plan 5.
