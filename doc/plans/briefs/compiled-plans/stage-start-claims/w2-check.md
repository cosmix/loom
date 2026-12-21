Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# w2-check: the unit claim check at stage start

Stage `stage-start-claims`, worker `w2-check`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: cross-module invariant: the check never changes the gate result and never blocks a stage), wave 1 beside w1, w4, w5 and w6. Builds decisions C1 (when) and the hold rules of C3. Estimated 30 minutes. Worker w3 (amend) starts after you return and calls your `check_units`.

## Files you own

- `loom/src/orchestrator/core/unit_claims_check.rs` (stage `compiled-skeleton` declared `mod unit_claims_check;` in `orchestrator/core/mod.rs` with a one-line file; this stage's main agent put the pinned `run_once`, `check_units`, `CheckFns` into it as loud stubs; you replace the stubs)
- `loom/src/orchestrator/core/unit_claims_check_tests.rs` (new; you declare it from `unit_claims_check.rs`, see step 1, so `core/mod.rs` stays untouched)
- `loom/src/orchestrator/core/provision_gate.rs` (one call in `pre_spawn_gates_passed`)

Read only: `loom/src/unit_claims/mod.rs` (types, `load`, `save`; w1 fills the store in parallel), `loom/src/plan/claims/mod.rs`, `loom/src/orchestrator/busy.rs`, `loom/src/utils/text.rs`, `loom/src/orchestrator/core/provision_gate_tests.rs`, `loom/src/models/stage/units.rs`.

## Code map (read at 62beb743c; names of stage `compiled-skeleton` are read from its briefs and must exist at your stage base)

| File | Symbols | Today |
| --- | --- | --- |
| `orchestrator/core/provision_gate.rs` | `Orchestrator::pre_spawn_gates_passed(&mut self, stage, worktree_path, base_branch) -> Result<bool>` | runs `before_stage_gate_passed`, reads the provision snapshot, returns `Ok(true)` early when `entries.is_empty()`, otherwise provisions through `provision_worktree` and returns `Ok(true)` or blocks. `start_stage` (stage_executor.rs) calls it while holding `fs::stage_admission::lock_for_daemon`. |
| `orchestrator/busy.rs` | `while_busy(work_dir, Phase, BusyOp, stage_id, f) -> T`, `BusyOp` | the tick wrapper; `Phase::Spawning` is what provisioning uses. `BusyOp::UnitClaims` is registered by stage `compiled-skeleton` (w4-registrations). Wraps must not nest. |
| `plan/claims/mod.rs` (compiled-skeleton, w3-claims) | `TreeView`, `GitTree::at_head(root) -> Result<GitTree>`, `StageUnits<'a> { stage_id, units, waive, exempt_paths }`, `ClaimText { source, text }`, `ClaimFailure { kind, stage_id, unit_id, claim, reason }`, `ClaimWarning { .. same .. }`, `ConsumerReport { warnings, notes }`, `resolve_claims`, `unowned_consumers` | real signatures; at your stage base the bodies may still be stubs that return `Err` holding `replaced by stage plan-claims` (stage `plan-claims` is a sibling at your level). |
| `unit_claims/mod.rs` | `UnitClaims`, `UnitClaim`, `ClaimState`, `load`, `save` | pinned types; `load` and `save` are stubs until w1 returns. |
| `models/stage/units.rs` | `UnitSpec`, `Lane`, `UnitFacts`, `WaivedPath` | the unit schema; `Stage.unit_record.units: Vec<UnitSpec>` and `Stage.unit_record.waive` are on the stage record (compiled-skeleton w1-types). |
| `utils/text.rs` | `single_line` | control characters and whitespace runs become one space. |

Read the map again at the stage base before the first edit, anchor by symbol and never by line number, and report any name that moved.

## Pinned signatures

```rust
// loom/src/orchestrator/core/unit_claims_check.rs
pub(crate) fn run_once(work_dir: &Path, stage: &Stage, worktree: &Path);
pub(crate) fn check_units(tree: &dyn TreeView, stage: &Stage, units: &[UnitSpec], texts: &[ClaimText],
    check: CheckFns) -> UnitClaims;
#[derive(Clone, Copy)]
pub(crate) struct CheckFns {
    pub resolve: fn(&dyn TreeView, &[StageUnits<'_>], Option<&str>, &[ClaimText]) -> Result<Vec<ClaimFailure>>,
    pub consumers: fn(&dyn TreeView, &[StageUnits<'_>], Option<&str>, &[String]) -> Result<ConsumerReport>,
}
```

You add one more function, not pinned for others: `pub(crate) fn run_with(work_dir: &Path, stage: &Stage, worktree: &Path, tree: Arc<dyn TreeView + Send + Sync>, check: CheckFns, timeout: Duration)`, the testable body of `run_once`. Add `impl CheckFns { pub(crate) const REAL: CheckFns = ... }` holding `crate::plan::claims::resolve_claims` and `crate::plan::claims::unowned_consumers`. Add `pub(crate) fn read_claim_texts(worktree: &Path, units: &[UnitSpec]) -> Vec<ClaimText>`, which w3 calls too.

## Steps

1. In `unit_claims_check.rs` keep a `//!` doc (the claim check at stage start; decision C1) and end the file with `#[cfg(test)] #[path = "unit_claims_check_tests.rs"] mod tests;`.
2. Constants: `const CHECK_TIMEOUT: Duration = Duration::from_secs(60);` with a comment: the check reads the tree once per stage attempt and the gate holds the stage's admission lock; revisit when stage start moves off the scheduler thread. `const MAX_BRIEF_BYTES: u64 = 256 * 1024;` `const MAX_TEXT_BYTES: usize = 512;` `const MAX_FAILURES: usize = 20;` `const MAX_NOTES: usize = 20;`.
3. `read_claim_texts(worktree, units)`: for each unit, skip a `brief` that is empty, absolute, or holds a `..` component. Let `path = worktree.join(&unit.brief)`. Skip when `std::fs::symlink_metadata(&path)` is not a regular file (a symlink, a directory or an error), when its length is over `MAX_BRIEF_BYTES`, or when `std::fs::read_to_string` fails (non UTF-8). Push `ClaimText { source: unit.brief.clone(), text }`. Two units naming one brief give one text (skip a source already pushed). A skipped brief is not an error: `resolve_claims` reports a missing brief itself (decision D2). The plan file is never read here.
4. `check_units(tree, stage, units, texts, check)`:
   - `let exempt_paths: Vec<String>` = the stage's contract files (`stage.contracts[..].file`) and harness globs (`stage.harness`), each joined with the stage's `working_dir` when that is not `.`, followed by every glob of the plan's regenerated entries, read with `crate::plan::regenerated::read_snapshot(work_dir)` (a read error leaves them out and is logged): no unit writes these paths, so a path claim under one resolves; then `let plan = [StageUnits { stage_id: &stage.id, units, waive: &stage.unit_record.waive, exempt_paths: &exempt_paths }];`
   - `let excluded: Vec<String> = texts.iter().map(|text| text.source.clone()).collect();`
   - `let failures = match (check.resolve)(tree, &plan, Some(&stage.id), texts) { Ok(failures) => failures, Err(error) => return all_unchecked(stage, units, &error) };`
   - `let report = match (check.consumers)(tree, &plan, Some(&stage.id), &excluded) { Ok(report) => report, Err(error) => return all_unchecked(stage, units, &error) };`
   - Start every unit as `UnitClaim { state: Resolved, failures: vec![], amended: None, brief: unit.brief.clone() }` (the brief as the plan gives it, stored unchanged and not passed through `clean`). For each `ClaimFailure`: when `unit_id` names a unit of `units`, push `clean(&failure.reason)` onto that unit's failures (at most `MAX_FAILURES`) and set its state `Held`. Otherwise (empty `unit_id`, e.g. a plan file path, or an id that is no unit) hold nothing and push `clean(&format!("{}: {}", failure.claim, failure.reason))` onto `notes`. For each `ClaimWarning` of the report: same rule, using `warning.reason`. Append `report.notes` to `notes` through `clean`. Cap `notes` at `MAX_NOTES` (decision D3).
   - `fn clean(text: &str) -> String`: `single_line(text)` cut to `MAX_TEXT_BYTES` on a char boundary (`String::truncate` after `floor_char_boundary`). Every text that reaches the record goes through it (common.md rule 12).
   - `fn all_unchecked(stage, units, error: &anyhow::Error) -> UnitClaims`: every unit `Unchecked` with `failures = vec![clean(&format!("{error:#}"))]` and `brief: unit.brief.clone()`, `notes` empty.
   - Return `UnitClaims { stage_id: stage.id.clone(), units, notes }`. `check_units` neither reads nor writes the disk and never panics on an empty `units`.
5. `run_with(work_dir, stage, worktree, tree, check, timeout)`:
   - return at once when `stage.unit_record.units.is_empty()`.
   - `match unit_claims::load(work_dir, &stage.id)`: `Ok(Some(_))` returns (an existing record is not recomputed: once per stage attempt, `forget` clears it at reset, retry and a new worktree); `Err(error)` logs `eprintln!("Warning: cannot read the unit claims of stage '{}': {error:#}", stage.id)` and returns without writing; `Ok(None)` continues.
   - Run the check on a thread: clone `stage`, `units = stage.unit_record.units.clone()`, `worktree.to_path_buf()`, move the `Arc` tree and `check` in; `std::thread::spawn` computes `read_claim_texts` then `check_units(&*tree, ..)`; send the `UnitClaims` on an `std::sync::mpsc::channel`; the caller does `rx.recv_timeout(timeout)`. On `Err` (timeout, or the thread died by panic) record `all_unchecked` with the text `unit claim check timed out after {secs} s` or `unit claim check stopped without an answer`. The thread is not joined or killed; it ends when the scan ends.
   - `unit_claims::save(work_dir, &claims)`: on `Err` log `eprintln!("Warning: cannot record the unit claims of stage '{}': {error:#}", stage.id)` and return. The stage starts either way.
   - Print one line on success: `  Unit claims of '{id}': {n} resolved, {m} held, {k} unchecked` (`println!`, as the provisioning line does).
6. `run_once(work_dir, stage, worktree)`: return when `stage.unit_record.units.is_empty()`; `busy::while_busy(work_dir, Phase::Spawning, BusyOp::UnitClaims, &stage.id, || { match GitTree::at_head(worktree) { Ok(tree) => run_with(work_dir, stage, worktree, Arc::new(tree), CheckFns::REAL, CHECK_TIMEOUT), Err(error) => record unchecked as step 5 does (through a small `record_unchecked(work_dir, stage, &error)` shared with run_with's failure path) } })`. It returns `()`.
7. `provision_gate.rs`, in `pre_spawn_gates_passed`: the `entries.is_empty()` early return and the `Ok(()) => Ok(true)` arm both return before any common tail, so restructure with the smallest edit: replace `if entries.is_empty() { return Ok(true); }` and the final `match provision_worktree(...)` so that, when `entries` is not empty, the println and a `provision_worktree` call run and an `Err(reason)` returns `self.block_for_provision(&stage.id, reason)`; then, on both paths, `super::unit_claims_check::run_once(&self.config.work_dir, stage, worktree_path);` and `Ok(true)`. Keep every comment and the order: before-stage gate, snapshot read, provisioning, then the claim check. The function returns what it returned before.

## Tests

`unit_claims_check_tests.rs`. A `FakeTree` struct (a `Vec<String>` of files, implementing `TreeView` for real, `Send + Sync`). Injected `CheckFns` are plain `fn` items returning canned values. The work directory is a `tempfile::TempDir`; the worktree directory holds the brief files. Build a stage with `Stage::new("alpha".to_string(), None)` and set `units`. Two fixtures, both in every test that reads a project: a Rust stage (units `u-rust` owning `src/store/load.rs`, changing `load_store`, brief `doc/briefs/u-rust.md`) and a Python one (`u-py` owning `src/store/load.py`, changing `parse_args`, brief `doc/briefs/u-py.md`). Real `load` and `save` are used: they work once w1 returns; if the store is still a stub when you test, report it and stop.

| Test | Asserts | Rejects |
| --- | --- | --- |
| `a_removed_symbol_holds_only_its_unit` | fake `resolve` returns one `ClaimFailure` with `unit_id` `u-py` and reason `symbol parse_args not found`; `consumers` returns an empty report. `u-py` is `Held` with that reason as its one failure; `u-rust` is `Resolved` with no failure. Repeat with the failure on `u-rust` and reason `symbol load_store not found` | holding every unit on any failure; dropping the reason |
| `a_consumer_warning_holds_the_unit_it_names` | `consumers` returns a `ClaimWarning` for `u-rust`; `u-rust` is `Held`, `u-py` `Resolved` | ignoring warnings |
| `an_error_records_every_unit_unchecked` | `resolve` returns `Err("index unavailable")`; then `consumers` returns `Err("index unavailable")` with `resolve` fine. Both ways every unit is `Unchecked` with one failure holding `index unavailable`; `run_with` returns normally and the record is on disk | propagating the error; leaving no record |
| `every_record_entry_carries_its_unit_brief` | with the fixture units (`doc/briefs/u-rust.md`, `doc/briefs/u-py.md`): `check_units` gives each entry `brief` equal to its unit's `UnitSpec.brief`, for a `Resolved`, a `Held` (failure on `u-py`) and an `Unchecked` (`all_unchecked`, `resolve` returns `Err`) entry; the record reloaded from disk after `run_with` holds the same briefs | leaving `brief` empty; a brief taken from the unit id |
| `a_plan_file_path_failure_holds_nothing` | a failure with an empty `unit_id` and claim `plan.yaml`: no unit is `Held`; `notes` holds one line naming `plan.yaml` | holding the first unit for a failure no unit owns |
| `an_existing_record_is_not_recomputed` | save a record with `u-py` `Held`, then `run_with` with a `resolve` that panics: the record on disk is unchanged | recomputing on every start; overwriting an amended unit |
| `a_stage_without_units_runs_no_check` | `resolve` and `consumers` panic; `run_with` on a stage with no units returns and `unit_claims::load` is `Ok(None)` | writing a record for a plan without units |
| `a_slow_check_records_unchecked` | `resolve` sleeps 2 s; `run_with` with a 50 ms timeout returns within 1 s and every unit is `Unchecked` with `timed out` in its failure | blocking the stage on a slow scan |
| `plan_text_is_cleaned_before_it_is_recorded` | a reason holding an ESC byte, a newline and 2000 characters: the recorded failure holds no control character and is at most 512 bytes | printing plan text raw |
| `brief_texts_skip_unsafe_and_oversized_files` | texts for: a present brief (included), a missing one, a brief of 300 KiB, a symlinked brief, and `../outside.md`: only the present brief is in the result | reading outside the worktree; reading a huge file |

## Checks to run

```bash
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --check --edition 2021 loom/src/orchestrator/core/unit_claims_check.rs loom/src/orchestrator/core/unit_claims_check_tests.rs loom/src/orchestrator/core/provision_gate.rs
cargo test --manifest-path loom/Cargo.toml --lib unit_claims_check
cargo test --manifest-path loom/Cargo.toml --lib provision_gate
```

## Traps

- At the stage base the real `resolve_claims`, `unowned_consumers` and `GitTree` methods can be stubs (stage `plan-claims` is a sibling). A test that calls them expects an `Err` and fails when they are real: every test injects `CheckFns` and a fake tree. Source: compiled-skeleton w3-claims.
- The gate holds the stage's admission lock: `run_once` never takes it again and `save` never locks. Source: `stage_executor.rs` (`start_stage`), decision D4.
- `busy::while_busy` wraps must not nest and the closure must not write the tick: do not call another `while_busy` or provisioning inside it. Source: `orchestrator/busy.rs` doc comment.
- The early `return Ok(true)` for empty provision entries skips any call placed after the `match`: the call sits on both paths. Source: `provision_gate.rs`.
- The gate's result never depends on the check: `run_once` returns `()`, and a panic on the check thread reaches the caller only as a closed channel. Source: decision C1.
- `provision_gate_tests.rs` and its siblings use stages without units: they must stay green untouched. Source: `Stage::units` empty by default.
- Files under 400 lines, functions under 50: split `read_claim_texts` and the hold rules into small functions.

## Report back

Files changed; any name that moved; whether the stub or the real `plan::claims` bodies were in the tree; the exact failure text format recorded (it is the reason, with no claim prefix); anything unresolved. Left for the doctrine stage: none from this worker. For plan 5: none.
