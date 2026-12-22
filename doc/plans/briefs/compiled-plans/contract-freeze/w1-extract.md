Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-freeze`, worker `w1-extract`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you. Wave 1: you run alone, before any other worker of the stage starts. You make three moves without a behaviour change and one behaviour change, in the format gate.

## Files you own

- `loom/src/host_verify/freeze_format.rs` (visibility, and `gate_outcome` split out of `format_outcome`)
- `loom/src/verify/contracts/format_gate.rs` and `loom/src/verify/contracts/format_gate_tests.rs`
- `loom/tests/completion_gates_contracts.rs` (the arguments of its one `format_problems` call)
- `loom/src/host_verify/mod.rs` and `loom/src/stage_service/mod.rs` (only if `mod freeze_run;` or `mod contracts_check;` is not declared yet)

## Files you move code between, then hand over

Each of these belongs to the worker named once you return. Edit them for the moves below and for nothing else.

- `loom/src/host_verify/freeze.rs` (remove the moved functions, fix imports): then w3-binding's
- `loom/src/host_verify/freeze_run.rs` (the one-line file the stage's main agent declared; fill it): then w3-binding's
- `loom/src/host_verify/tests_freeze_static.rs` (one import line): then w3-binding's
- `loom/src/stage_service/contracts.rs` (remove `check_reports`, fix imports): then w5-request's
- `loom/src/stage_service/contracts_check.rs` (the one-line file declared; fill it): then w4-rule's
- `loom/src/commands/stage/contracts/freeze_tests.rs` (step 7, one test): then w5-request's

Read only: `loom/src/host_verify/freeze_memo.rs`, `freeze_prepare.rs`, `freeze_artefacts.rs`, `freeze_format_tests.rs`, `child_contracts.rs` (calls `format_outcome`; stage contract-guard owns it), `loom/src/verify/contracts/freeze.rs` (`check_formatting`; the main agent already passes `written` to `format_problems` there).

## Code map (read at d1f0d20c6)

`loom/src/host_verify/freeze.rs` (398 lines):

- `contract_site_of(work_dir, stage, site) -> ContractSite`: private, four lines. Called only from `run`.
- `run_contracts(work_dir, record, site, stage, planned, confinement, outcomes) -> Result<Vec<ContractRunReport>>`: private, about 50 lines. Builds the stage cache and network, calls `run_memoized` with `prepare_planned`, `PreparedContract::build_key` and `run_prepared`, and in the verdict closure uses `verdict_line`, `outcome`, `store::append_progress`. Called only from `run`. The main agent's foundation already passes a `RunRules` value to `run_prepared` here; move the function as you find it.
- `use format::{outcome, verdict_line};` and `pub(super) use format::format_outcome;` re-export from the private module `format` (`#[path = "freeze_format.rs"] mod format;`).
- The test module `static_tests` (file `tests_freeze_static.rs`, declared at the end of `freeze.rs`) does `use super::{apply_freeze_result, PreparedContract, REPORTS_FILE};`.

`loom/src/host_verify/freeze_format.rs` (135 lines): `verdict_line` and `outcome` are `pub(super)`, visible inside `freeze.rs` only. `format_outcome(site, git, confinement, written, contracts_compile)` lists the untracked files, runs `check_formatting`, removes the files the gate's own checks wrote (`remove_gate_writes`) and builds the outcome `format`. Two callers: `freeze.rs` `static_outcome` and `child_contracts.rs` `trial`.

`loom/src/stage_service/contracts.rs` (398 lines): `check_reports(work_dir, stage, reports) -> Result<()>`: private; one run report per contract, each in `RED_OUTCOMES`, adapter known to `registry::by_name`, no stray report. Called from `prepare`. `check_changes` stays where it is: w5-request rewrites it.

`loom/src/verify/contracts/format_gate.rs` (352 lines): `format_problems(acceptance, setup, worktree_root, working_dir, confinement, cache, written)` runs the stage's formatter checks and reports every one that fails; the main agent added the last parameter, which the body ignores. `attribute_failure(output, written)` names the written files an output holds as whole paths; `blame` uses it for lint and search checks.

Read this map again at the stage base before the first edit. Anchor by symbol, never by line number, and report any name that moved or is already gone.

## Pinned signatures

```rust
// loom/src/host_verify/freeze_run.rs: the two functions with the parameters they have in freeze.rs, now pub(super)
// loom/src/stage_service/contracts_check.rs
pub(super) fn check_reports(work_dir: &Path, stage: &Stage, reports: &[ContractRunReport]) -> Result<()>;
// loom/src/host_verify/freeze_format.rs
pub(in crate::host_verify) fn gate_outcome(site: &ContractSite, confinement: CommandConfinement,
    written: &[String], contracts_compile: bool) -> Result<CriterionOutcome>;
pub(in crate::host_verify) fn format_outcome(/* unchanged */) -> Result<CriterionOutcome>;
```

## Steps

1. `freeze_format.rs`: change `verdict_line` and `outcome` to `pub(in crate::host_verify)`, the visibility `format_outcome` has.
2. `freeze_format.rs`: write `gate_outcome`: `check_formatting(site, confinement, written, contracts_compile)`, its three endings mapped as `format_outcome` maps them today (passed text, the problems joined, an error of the run). It removes no file. `format_outcome` becomes: list the untracked files, `let gate = gate_outcome(..)` without `?`, `remove_gate_writes(..)?`, then `gate?` with the note on removed files appended through `outcome(..)` as today. Its tests in `freeze_format_tests.rs` pass unchanged. Doc of `gate_outcome`: the freeze binds only the writer's files, so a file a check leaves in the worktree voids nothing, and removing one could delete a file an implementer has just made.
3. `freeze.rs`: change `use format::{outcome, verdict_line};` to `pub(super) use format::{gate_outcome, outcome, verdict_line};` (`freeze_run.rs` imports the last two through `super::freeze`; w3-binding uses the first).
4. `freeze_run.rs`: start with a `//!` comment (the contract-run loop of the freeze job). Move `contract_site_of` and `run_contracts` here with their doc comments, bodies copied byte for byte. Take the imports from the lines they used in `freeze.rs`. In `freeze.rs` add `use super::freeze_run::{contract_site_of, run_contracts};` and remove every import the compiler reports unused.
5. `tests_freeze_static.rs`: `PreparedContract` is no longer reachable through `super`. Take it from `crate::verify::contracts::freeze::PreparedContract` in a line beside the other `crate::` imports. No other change to the file.
6. `contracts_check.rs`: `//!` comment (the daemon's check of a freeze's run reports). Move `check_reports`. In `contracts.rs` add `use super::contracts_check::check_reports;` and remove the imports the compiler reports unused (expected: `registry`, `RED_OUTCOMES`).
7. `format_gate.rs`, the behaviour change: `format_problems` reports a failed check only when `attribute_failure` over its stdout and stderr names an entry of `written`; the problem line names those files, as `blame` does. A failure that names no written file is left to the stage's completion. Say in the doc comment why: implementers write in the same worktree, and a whole-project formatter check also fails for their files. State the limit: a formatter that prints no path of a file it rejects blames nobody here, and the gate at completion reports it. Update the callers in tests: `problems_for` in `format_gate_tests.rs` and the call in `completion_gates_contracts.rs` pass the absolute path of the unformatted `src/lib.rs` (cargo fmt prints absolute paths); `freeze_refuses_a_contract_file_that_fails_the_formatter_check` in `freeze_tests.rs` passes the relative and the absolute form of `tests/no_follow.rs`.
8. If `mod freeze_run;` or `mod contracts_check;` is missing from the two `mod.rs` files, declare it beside its neighbours.

## Tests

In `format_gate_tests.rs`: `an_unformatted_file_outside_the_written_set_gives_no_problem`: a crate whose `src/lib.rs` is unformatted and whose `tests/new.rs` is formatted, `written` naming only `tests/new.rs` in its three forms: no problem. The same crate with `tests/new.rs` unformatted gives one problem that names it. A second case with a command that is not Rust: a stand-in script named `ruff` on the test's PATH that prints `Would reformat: app/service.py` and exits 1, for the criterion `ruff format --check .`: no problem while `written` holds `tests/test_new.py`, one problem when the script names `tests/test_new.py`. Read how the existing tests of the file provide a tool; if a stand-in cannot be put on the runner's PATH, test the decision through `attribute_failure` with that text and say so. Rejects reporting every failed formatter check.

Every other existing test passes unchanged.

## Checks to run

```bash
cd loom && rustfmt --check --edition 2021 src/host_verify/freeze_format.rs src/host_verify/freeze.rs src/host_verify/freeze_run.rs src/host_verify/tests_freeze_static.rs src/stage_service/contracts.rs src/stage_service/contracts_check.rs src/verify/contracts/format_gate.rs src/verify/contracts/format_gate_tests.rs src/commands/stage/contracts/freeze_tests.rs tests/completion_gates_contracts.rs 2>&1 | head -5
cd loom && cargo check --lib --tests 2>&1 | tail -30
cd loom && cargo test --lib host_verify::tests_freeze 2>&1 | tail -15
cd loom && cargo test --lib host_verify::freeze 2>&1 | tail -15
cd loom && cargo test --lib stage_service::contracts 2>&1 | tail -15
cd loom && cargo test --lib commands::stage::contracts 2>&1 | tail -15
cd loom && cargo test --lib verify::contracts::format_gate 2>&1 | tail -15
cd loom && cargo test --test completion_gates_contracts 2>&1 | tail -15
```

No warning from the build may name your files, except an unused item the foundation pinned for a later worker.

## Traps

- Do not rename, reorder or reword a moved body: the other workers edit these functions afterwards.
- `check_site_changes`, `check_changes`, `FreezeInputs`, `written_paths` and `declared_paths` in `verify/contracts/freeze.rs` stay where they are. The main agent deletes them after the second wave.
- `format_outcome` keeps its signature: `child_contracts.rs` of a sibling stage calls it.
- A `pub(super)` re-export of a name `freeze.rs` no longer uses raises no unused warning; an ordinary `use` does.

## Frozen files (read-only)

Never edit `loom/tests/contract_freeze_contracts.rs` or anything under `loom/tests/fixtures/contract_freeze/`. They do not pass yet and are no part of your work. The calls to `format_problems` in tests already pass `&[]` as the new last argument: replace it as step 7 says. Stubs that panic with `replaced by stage contract-freeze` belong to other workers.

## Report back

Files changed with line counts before and after for `freeze.rs` and `contracts.rs`; any name that was not where the map says; the test lines you ran with their pass counts; how the second case of the new test was built; anything unresolved.
