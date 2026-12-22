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
pub(crate) fn run_with(work_dir: &Path, stage: &Stage, worktree: &Path, tree: Arc<dyn TreeView + Send + Sync>,
    check: CheckFns, timeout: Duration);
/// What ownership and waive are read from: every stage record of the plan, and the regenerated globs of the init snapshot.
#[derive(Debug, Clone, Default)]
pub(crate) struct PlanContext { pub stages: Vec<Stage>, pub regenerated: Vec<String> }
pub(crate) fn read_plan_context(work_dir: &Path) -> Result<PlanContext>;
pub(crate) fn read_claim_texts(work_dir: &Path, worktree: &Path, units: &[UnitSpec]) -> Result<Vec<ClaimText>>;
pub(crate) fn check_units(tree: &dyn TreeView, plan: &PlanContext, stage: &Stage, units: &[UnitSpec],
    texts: &[ClaimText], check: CheckFns) -> UnitClaims;
#[derive(Clone, Copy)]
pub(crate) struct CheckFns {
    pub resolve: fn(&dyn TreeView, &[StageUnits<'_>], Option<&str>, &[ClaimText]) -> Result<Vec<ClaimFailure>>,
    pub consumers: fn(&dyn TreeView, &[StageUnits<'_>], Option<&str>, &[String]) -> Result<ConsumerReport>,
}
```

`run_with` is the testable body of `run_once`; the contract file calls it. Add `impl CheckFns { pub(crate) const REAL: CheckFns = ... }` holding `crate::plan::claims::resolve_claims` and `crate::plan::claims::unowned_consumers`. w3 calls `read_plan_context`, `read_claim_texts` and `check_units` too.

## Steps

1. In `unit_claims_check.rs` keep a `//!` doc (the claim check at stage start; decision C1) and end the file with `#[cfg(test)] #[path = "unit_claims_check_tests.rs"] mod tests;`.
2. Constants: `const CHECK_TIMEOUT: Duration = Duration::from_secs(60);` with a comment: the check reads the tree once per stage attempt and the gate holds the stage's admission lock; revisit when stage start moves off the scheduler thread. `const MAX_CLAIM_TEXT_BYTES: u64 = 1024 * 1024;` (a plan file passes 256 KiB; the same bound as `loom plan verify`) `const MAX_TEXT_BYTES: usize = 512;` `const MAX_FAILURES: usize = 20;` `const MAX_NOTES: usize = 20;`.
3. The two readers, the only functions here that read the disk:
   - `read_plan_context(work_dir)`: `stages` is `crate::fs::stage_store::list_all_stages(work_dir)?`, and in each of these copies `unit_record.units` is replaced by `crate::unit_claims::effective_units(work_dir, &stage)?` (w1-store: the plan's units with the claims amended in that stage's record applied), so an owner amended in an earlier stage counts here; `regenerated` is every glob of every entry of `crate::plan::regenerated::read_snapshot(work_dir)?`.
   - `read_claim_texts(work_dir, worktree, units)`: the plan path is `source_path()` of the work directory's config (`loom/src/fs/work_dir/config.rs`; relative to the repository, and `loom run` commits the `IN_PROGRESS-` name, so it exists in the worktree); strip the repository root when it is absolute. `crate::plan::inputs::collect_inputs(worktree, &plan)?` gives the plan file and every input; each key becomes a `ClaimText` whose `source` is the key with `/` separators. A key ending in `.md` carries its content; any other input (a JSON fixture or a script of the brief bundle) carries an empty text and is never read, because only its source matters: a symbol it names is no hit and no consumer. With no plan recorded in the config (a test fixture) the briefs of `units` alone are the inputs. Per path: skip an absolute path or one holding `..`, and skip when `std::fs::symlink_metadata` of `worktree.join(path)` is not a regular file (a symlink, a directory or an error); a file over `MAX_CLAIM_TEXT_BYTES` or one that is not UTF-8 gives a `ClaimText` with an empty text. Each source once. A skipped brief is not an error: `resolve_claims` reports a missing brief itself (decision D2). The texts cover the whole plan on purpose: their sources are what the symbol checks leave out of the hits, and the plan file and the briefs of every stage name this stage's symbols.
4. `check_units(tree, plan, stage, units, texts, check)`:
   - Build one entry per stage of the plan: `stage` itself with `units` (the caller's list, which an amend has changed), and every other record of `plan.stages` (`id != stage.id`) with its `unit_record.units`. For each: a clone of the units whose every `owns` entry is mapped with `crate::plan::regenerated::from_root(working_dir, entry)` (`Stage.working_dir` is an `Option<String>`: `None` is `"."`), its `unit_record.waive`, and `exempt_paths`: its contract files (`contracts[..].file`) and harness globs, mapped the same way, followed by `plan.regenerated`. Keep the vectors alive and build `let stages: Vec<StageUnits>` over them. Ownership and `waive` are rules over the whole plan (common.md P4): with this stage alone, a caller another stage owns or waives would hold the unit.
   - `let excluded: Vec<String> = texts.iter().map(|text| text.source.clone()).collect();`
   - `let failures = match (check.resolve)(tree, &stages, Some(&stage.id), texts) { Ok(failures) => failures, Err(error) => return all_unchecked(stage, units, &error) };`
   - `let report = match (check.consumers)(tree, &stages, Some(&stage.id), &excluded) { Ok(report) => report, Err(error) => return all_unchecked(stage, units, &error) };`
   - Start every unit as `UnitClaim { state: Resolved, failures: vec![], amended: None, brief: unit.brief.clone() }` (the brief as the plan gives it, stored unchanged and not passed through `clean`). For each `ClaimFailure`: when `unit_id` names a unit of `units`, push `clean(&failure.reason)` onto that unit's failures (at most `MAX_FAILURES`) and set its state `Held`. Otherwise (empty `unit_id`, e.g. a plan file path, or an id that is no unit) hold nothing and push `clean(&format!("{}: {}", failure.claim, failure.reason))` onto `notes`. For each `ClaimWarning` of the report: same rule, using `warning.reason`. Append `report.notes` to `notes` through `clean`. Cap `notes` at `MAX_NOTES` (decision D3).
   - `fn clean(text: &str) -> String`: `single_line(text)` cut to `MAX_TEXT_BYTES` on a char boundary (`String::truncate` after `floor_char_boundary`). Every text that reaches the record goes through it (common.md rule 12).
   - `fn all_unchecked(stage, units, error: &anyhow::Error) -> UnitClaims`: every unit `Unchecked` with `failures = vec![clean(&format!("{error:#}"))]` and `brief: unit.brief.clone()`, `notes` empty.
   - Return `UnitClaims { stage_id: stage.id.clone(), units, notes }`. `check_units` neither reads nor writes the disk and never panics on an empty `units`.
5. `run_with(work_dir, stage, worktree, tree, check, timeout)`:
   - return at once when `stage.unit_record.units.is_empty()`.
   - `match unit_claims::load(work_dir, &stage.id)`: `Ok(Some(_))` returns (an existing record is not recomputed: once per stage attempt, `forget` clears it at reset, retry and a new worktree); `Err(error)` logs `eprintln!("Warning: cannot read the unit claims of stage '{}': {error:#}", stage.id)` and returns without writing; `Ok(None)` continues.
   - Run the check on a thread: clone `stage`, `units = stage.unit_record.units.clone()`, `worktree.to_path_buf()`, `work_dir.to_path_buf()`, move the `Arc` tree and `check` in; `std::thread::spawn` computes `read_plan_context`, `read_claim_texts`, then `check_units(&*tree, ..)`, an `Err` of either reader becoming `all_unchecked` with its text; send the `UnitClaims` on an `std::sync::mpsc::channel`; the caller does `rx.recv_timeout(timeout)`. On `Err` (timeout, or the thread died by panic) record `all_unchecked` with the text `unit claim check timed out after {secs} s` or `unit claim check stopped without an answer`. The thread is not joined or killed; it ends when the scan ends.
   - `unit_claims::save(work_dir, &claims)`: on `Err` log `eprintln!("Warning: cannot record the unit claims of stage '{}': {error:#}", stage.id)` and return. The stage starts either way.
   - Print one line on success: `  Unit claims of '{id}': {n} resolved, {m} held, {k} unchecked` (`println!`, as the provisioning line does).
6. `run_once(work_dir, stage, worktree)`: return when `stage.unit_record.units.is_empty()`; `busy::while_busy(work_dir, Phase::Spawning, BusyOp::UnitClaims, &stage.id, || { match GitTree::at_head(worktree) { Ok(tree) => run_with(work_dir, stage, worktree, Arc::new(tree), CheckFns::REAL, CHECK_TIMEOUT), Err(error) => record unchecked as step 5 does (through a small `record_unchecked(work_dir, stage, &error)` shared with run_with's failure path) } })`. It returns `()`.
7. `provision_gate.rs`, in `pre_spawn_gates_passed`: the `entries.is_empty()` early return and the `Ok(()) => Ok(true)` arm both return before any common tail, so restructure with the smallest edit: replace `if entries.is_empty() { return Ok(true); }` and the final `match provision_worktree(...)` so that, when `entries` is not empty, the println and a `provision_worktree` call run and an `Err(reason)` returns `self.block_for_provision(&stage.id, reason)`; then, on both paths, `super::unit_claims_check::run_once(&self.config.work_dir, stage, worktree_path);` and `Ok(true)`. Keep every comment and the order: before-stage gate, snapshot read, provisioning, then the claim check. The function returns what it returned before.

## Tests

`unit_claims_check_tests.rs`. A `FakeTree` struct (a `Vec<String>` of files, implementing `TreeView` for real, `Send + Sync`). Injected `CheckFns` are plain `fn` items returning canned values. The work directory is a `tempfile::TempDir`; the worktree directory holds the brief files. Build a stage with `Stage::new("alpha".to_string(), None)` and set `units`. Two fixtures, both in every test that reads a project: a Rust stage (units `u-rust` owning `src/store/load.rs`, changing `load_store`, brief `doc/briefs/u-rust.md`) and a Python one (`u-py` owning `src/store/load.py`, changing `parse_args`, brief `doc/briefs/u-py.md`). `check_units` is called with a `PlanContext` holding both stages' records. Real `load` and `save` are used: they work once w1 returns; if the store is still a stub when you test, report it and stop.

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
| `brief_texts_skip_unsafe_and_oversized_files` | no plan in the config; texts for: a present brief (included), a missing one, a brief over 1 MiB (included with an empty text), a symlinked brief and `../outside.md` (both left out) | reading outside the worktree; reading a huge file; dropping the source of a huge one |
| `the_texts_cover_the_plan_and_every_brief` | a work directory whose config names `doc/plans/IN_PROGRESS-PLAN-x.md`, a worktree holding it, the brief of `u-py` and the brief of a unit of another stage: `read_claim_texts` with this stage's units gives all three sources; a `fixtures/orders.json` in the brief bundle is a fourth source with an empty text | reading this stage's briefs only, which makes the plan file an unowned consumer of every changed symbol |
| `a_consumer_another_stage_owns_holds_nothing` | two stage records on disk, `alpha` (changes `parse_args`) and `beta` whose unit owns `src/app/main.py`; the injected `consumers` is a fake that returns one warning per tracked file no `owns` entry of the slice it is given names: with both records the unit is `Resolved`; with `beta`'s record removed it is `Held` | a check that hands the claim functions the starting stage alone |
| `an_amended_owner_of_another_stage_is_read` | the records of the row above, with `src/app/main.py` in no plan `owns` and `beta`'s claims record on disk holding an amended `owns` that names it: `read_plan_context` gives `beta`'s unit with the amended `owns`, and the unit of `alpha` is `Resolved`; without the amended entry it is `Held` | ownership read from the plan's units alone |
| `owns_are_mapped_to_the_repository_root` | a TypeScript stage with `working_dir` `web` and a unit owning `src/lib/store.ts`: the injected `resolve` records the `owns` it is given: `web/src/lib/store.ts` | `owns` compared as if it started at the repository root |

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
