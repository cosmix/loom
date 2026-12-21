Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-freeze`, worker `w1-extract`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you. Builds decision label D16 (extractions) of the stage design: pure moves, no behaviour change. Wave 1, before any other worker edits `freeze.rs` or `contracts.rs`.

## Files you own

- `loom/src/host_verify/freeze_format.rs` (two visibility changes only)
- `loom/src/host_verify/mod.rs` and `loom/src/stage_service/mod.rs` (only if `mod freeze_run;` or `mod contracts_check;` is not declared yet)

## Files you move code between, then hand over

You run alone in the first wave. No other worker of the stage has started, and each of these files belongs to the worker named once you return. Edit them for the moves below and for nothing else.

- `loom/src/host_verify/freeze.rs` (remove the moved functions, fix imports): then w3-binding's
- `loom/src/host_verify/freeze_run.rs` (the empty file the stage's main agent declared; fill it): then w3-binding's
- `loom/src/host_verify/tests_freeze_static.rs` (one import line only): then w3-binding's
- `loom/src/stage_service/contracts.rs` (remove the moved functions, fix imports): then w3-binding's
- `loom/src/verify/contracts/freeze_site.rs` (the empty file the main agent declared; fill it): then w3-binding's
- `loom/src/commands/stage/contracts/freeze.rs` and `loom/src/commands/stage/contracts/freeze_tests.rs` (import lines only): then w3-binding's
- `loom/src/stage_service/contracts_check.rs` (the empty file declared; fill it): then w4-rule's
- `loom/src/verify/contracts/freeze.rs` (remove the moved items, fix imports): then w4-rule's

Read only: `loom/src/host_verify/freeze_memo.rs`, `freeze_prepare.rs`, `loom/src/verify/contracts/mod.rs` (the main agent declared `pub(crate) mod freeze_site;` there).

## Code map (read at 3d7d3271f)

`loom/src/host_verify/freeze.rs` (398 lines):

- `run` (private): calls `contract_site_of` and `run_contracts`.
- `contract_site_of(work_dir, stage, site) -> ContractSite`: private, four lines, builds `ContractSite::resolved`. Called only from `run`.
- `run_contracts(work_dir, record, site, stage, planned, confinement, outcomes) -> Result<Vec<ContractRunReport>>`: private, about 50 lines. Builds the stage cache and network, calls `run_memoized` with `prepare_planned`, `PreparedContract::build_key` and `run_prepared`, and in the verdict closure uses `verdict_line`, `outcome`, `store::append_progress`. Called only from `run`.
- `use format::{outcome, verdict_line};` and `pub(super) use format::format_outcome;` re-export from the private module `format` (`#[path = "freeze_format.rs"] mod format;`). `verdict_line` and `outcome` are `pub(super)` in `freeze_format.rs`, which means visible inside `freeze.rs` only.
- The test module `static_tests` (file `tests_freeze_static.rs`, declared at the end of `freeze.rs`) does `use super::{apply_freeze_result, PreparedContract, REPORTS_FILE};` (`tests_freeze_static.rs` line 15).

`loom/src/stage_service/contracts.rs` (398 lines):

- `check_reports(stage, reports) -> Result<()>`: private; one run report per contract, each in `RED_OUTCOMES`, adapter known to `registry::by_name`, no stray report. Called from `prepare`.
- `check_changes(site, stage, base) -> Result<()>`: private; special files, scaffold diff through `freeze_scaffold`, changed paths through `changes::changed_paths` and `is_contract_or_harness`. Called from `prepare`.
- `Site` is `pub(crate)` in this file; `prepare` stays here.

`loom/src/verify/contracts/freeze.rs` (371 lines, read at 62beb743c):

- `FreezeInputs` (`pub(crate)` struct) and `check_changes(inputs: &FreezeInputs) -> Result<(), Vec<String>>` (`pub(crate)`): the whole-tree path filter of a freeze. Used by `check_site_changes` and by `loom/src/commands/stage/contracts/freeze.rs` and its tests.
- `check_site_changes(site: &ContractSite, repo: &WorktreeGit)` (`pub(crate)`): called from `host_verify/freeze.rs` `run` and from `commands/stage/contracts/freeze.rs` `request_run`, and by tests in `commands/stage/contracts/freeze_tests.rs`.
- `written_paths(site, repo)` (`pub(crate)`), called from `host_verify/freeze.rs`, and its private helper `declared_paths`.
- `judge_run`, the refusal helpers, `check_formatting`, `Refusal`, `listed_problems`, `refused_problems`, `refuse` and the modules `prepared` and `environment_tests` stay in this file.

Read this map again at the stage base before the first edit. Anchor by symbol, never by line number, and report any name that moved or is already gone.

## Pinned signatures

```rust
// loom/src/host_verify/freeze_run.rs
pub(super) fn contract_site_of(work_dir: &Path, stage: &Stage, site: &Site) -> ContractSite;
pub(super) fn run_contracts(
    work_dir: &Path,
    record: &JobRecord,
    site: &Site,
    stage: &Stage,
    planned: &[ContractSpec],
    confinement: CommandConfinement,
    outcomes: &mut Vec<CriterionOutcome>,
) -> Result<Vec<ContractRunReport>>;

// loom/src/stage_service/contracts_check.rs
pub(super) fn check_reports(stage: &Stage, reports: &[ContractRunReport]) -> Result<()>;
pub(super) fn check_changes(site: &Site, stage: &Stage, base: &str) -> Result<()>;

// loom/src/verify/contracts/freeze_site.rs: the five items keep their signatures and their pub(crate) or private visibility
pub(crate) struct FreezeInputs<'a> { /* fields as they stand */ }
pub(crate) fn check_changes(inputs: &FreezeInputs<'_>) -> Result<(), Vec<String>>;
pub(crate) fn check_site_changes(site: &ContractSite, repo: &WorktreeGit) -> Result<()>;   // the return type as it stands
pub(crate) fn written_paths(site: &ContractSite, repo: &WorktreeGit) -> Result<Vec<String>>; // the return type as it stands
fn declared_paths(/* as it stands */);
```

Bodies are copied byte for byte. Doc comments move with the functions.

## Steps

1. `freeze_format.rs`: change `verdict_line` and `outcome` from `pub(super)` to `pub(in crate::host_verify)`, the visibility `format_outcome` already has.
2. `freeze.rs`: change `use format::{outcome, verdict_line};` to `pub(super) use format::{outcome, verdict_line};` (`freeze_run.rs` imports them through `super::freeze`).
3. `freeze_run.rs`: start with a `//!` comment (the contract-run loop of the freeze job, moved out of `freeze.rs`). Move `contract_site_of` and `run_contracts` here. Imports, taken from the lines they used in `freeze.rs`: `std::path::Path`; `anyhow::Result`; `super::freeze::{outcome, verdict_line}`; `super::freeze_memo::run_memoized`; `super::freeze_prepare::prepare_planned`; `super::{store, CriterionOutcome, JobRecord}`; `crate::daemon::ContractRunReport`; `crate::models::stage::{CommandConfinement, Stage}`; `crate::plan::schema::ContractSpec`; `crate::stage_service::contracts::Site`; `crate::verify::contracts::freeze::{run_prepared, PreparedContract}`; `crate::verify::contracts::site::ContractSite`; `crate::verify::criteria::{confined_stage_cache, plan_local_binding, stage_network}`. Add `tracing` only through its full path, as the moved code already does.
4. `freeze.rs`: delete both functions and add `use super::freeze_run::{contract_site_of, run_contracts};`. Remove every import the compiler now reports unused (expected: `run_memoized`, `prepare_planned`, `ContractSpec`, `run_prepared`, `PreparedContract`, `confined_stage_cache`, `plan_local_binding`, `stage_network`, `ContractSite` only if `run` and `static_outcome` no longer name it; `static_outcome` still does, so keep it). `ContractSpec` stays if `run` still names it.
5. `tests_freeze_static.rs` line 15: `PreparedContract` is no longer reachable through `super`. Replace that name in the `use super::{...}` line by a separate `use crate::verify::contracts::freeze::PreparedContract;` line beside the other `crate::` imports. No other change to the file.
6. `contracts_check.rs`: `//!` comment (the daemon's checks of a freeze's reports and changes, moved out of `contracts.rs`). Move `check_reports` and `check_changes`. Imports: `anyhow::{bail, Result}`; `super::contracts::Site`; `super::ContractRunReport`; `crate::models::stage::Stage`; `crate::testrun::registry`; `crate::verify::contracts::{changes, collection::freeze_scaffold, is_contract_or_harness, RED_OUTCOMES}`.
7. `contracts.rs`: delete both functions, add `use super::contracts_check::{check_changes, check_reports};`. Remove the imports the compiler reports unused (expected: `registry`, `freeze_scaffold`, `is_contract_or_harness`, `RED_OUTCOMES`). Keep `changes`: `prepare`, `locate` and `read_files` still use it.
8. If `mod freeze_run;` or `mod contracts_check;` is missing from the two `mod.rs` files, declare it: `mod freeze_run;` between `mod freeze_refuse;` and `pub(crate) mod gates;` in `host_verify/mod.rs`; `mod contracts_check;` after `pub(crate) mod contracts;` in `stage_service/mod.rs`.

9. `verify/contracts/freeze_site.rs`: start with a `//!` comment (what a freeze may have changed in the worktree and which paths it wrote, moved out of `freeze.rs`). Move `FreezeInputs`, `check_changes`, `check_site_changes`, `written_paths` and `declared_paths` here with their doc comments. Import what they use; items that stay in `freeze.rs` (`refuse` and whatever else the compiler names) come through `super::freeze`.
10. `verify/contracts/freeze.rs`: delete the five items and the imports the compiler reports unused. Add no re-export of them: every caller names the new module.
11. Callers, import lines only: `host_verify/freeze.rs` takes `check_site_changes` and `written_paths` from `crate::verify::contracts::freeze_site`; `commands/stage/contracts/freeze.rs` and `freeze_tests.rs` take `check_site_changes`, `check_changes` and `FreezeInputs` from there. Find any other with `rg -n 'check_site_changes|FreezeInputs|written_paths' loom/src` and fix its import the same way; report each.

## Tests

No new test and no test change beyond step 5. The behaviour is pinned by the existing tests; they must still pass unchanged.

## Checks to run

```bash
cd loom && rustfmt --check --edition 2021 src/host_verify/freeze_format.rs src/host_verify/freeze.rs src/host_verify/freeze_run.rs src/host_verify/tests_freeze_static.rs src/stage_service/contracts.rs src/stage_service/contracts_check.rs src/verify/contracts/freeze_site.rs src/verify/contracts/freeze.rs src/commands/stage/contracts/freeze.rs src/commands/stage/contracts/freeze_tests.rs 2>&1 | head -5
cd loom && cargo build 2>&1 | tail -30
cd loom && cargo test --lib host_verify::tests_freeze 2>&1 | tail -15
cd loom && cargo test --lib host_verify::freeze 2>&1 | tail -15
cd loom && cargo test --lib stage_service::contracts 2>&1 | tail -15
cd loom && cargo test --lib daemon::server::contracts_tests 2>&1 | tail -15
cd loom && cargo test --lib commands::stage::contracts 2>&1 | tail -15
cd loom && cargo test --lib verify::contracts::freeze 2>&1 | tail -15
```

Format the files you touched with `rustfmt --edition 2021 <file>` for each. No warning from the build may name your files.

## Traps

- `freeze.rs` and `contracts.rs` are each 398 lines at 3d7d3271f, under the 400 limit; after the move they must be shorter. A line count above 400 in a moved-to file is a failure.
- Do not rename, reorder or reword any moved body; the other workers of this stage edit these functions afterwards and diff against your move.
- `outcome` and `verdict_line` are used by no other file than `freeze.rs` today; the visibility change in step 1 must not widen them past `crate::host_verify`.
- A `pub(super)` re-export in `freeze.rs` of a name `freeze.rs` no longer uses raises no unused warning; an ordinary `use` does. Use the re-export form of step 2.

## Report back

Files changed with line counts before and after for `freeze.rs` and `contracts.rs`; any name that was not where the map says; the test lines you ran with their pass counts; anything unresolved. Nothing for plan 5.
