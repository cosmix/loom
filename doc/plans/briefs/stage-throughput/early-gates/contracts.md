# Contract sheet: stage `early-gates`

Read by the contract session before it writes any test. Paths are relative to `loom/`. Test paths are full libtest paths.

- R1. A contract file `a/b/x_contract_tests.rs` is module `a::b::x_contract_tests`, declared by a plain `#[cfg(test)] mod x_contract_tests;` in the file that owns directory `a/b/`. The contract session adds that line. No `#[path]`, no module nested in a `#[path]` module.
- R2. A contract file imports only crate-visible items by their real path. A helper private to a `#[path]` test module is copied into the contract file, never imported. Where a contract needs a production item that is private today, this sheet names the visibility and path the implementer must give it.
- R3. An integration-test contract is its own file `tests/<name>.rs` (test path = bare function name).

Every contract must fail before the implementation exists; a compile failure counts. Captured runner output in a fixture is copied from the real tool or its source, never written from memory.

## 1. package-root-run-dir

- File `src/verify/contracts/run_dir_package_contract_tests.rs`; mod line in `src/verify/contracts/mod.rs`.
- Test `verify::contracts::run_dir_package_contract_tests::a_vitest_contract_runs_from_its_package_root`.
- Calls (unchanged signatures): `crate::verify::contracts::run_dir::resolve_run(contract, adapter, worktree_root, working_dir, recorded) -> Result<ContractRun>`, `crate::testrun::registry::by_name("vitest")`, `crate::plan::schema::ContractSpec`, `crate::verify::contracts::test_support::contract`.
- Fixture: copy `worktree`, `spec` and `resolve` from `run_dir_tests.rs` (private there): a `TempDir` holding `web/src/`, and `spec(file, cwd)` = `ContractSpec { file, test: Some("t"), cwd, ..contract() }`.
- Scenario: write `web/package.json` = `{"devDependencies":{"vitest":"^3"}}` and an empty `web/src/a.test.ts`; resolve `spec("web/src/a.test.ts", None)` with the vitest adapter, working dir the temp root, `recorded = None`.
- Asserts: `run.cwd == "web"` and `run.command` starts `npx vitest run src/a.test.ts`.
- Fails on: an implementation without the package-root step (cwd would be `.`).

## 2 and 3. freeze-refuses-unresolved-package, relative-import-stays-red

- File `src/verify/contracts/freeze_unresolved_contract_tests.rs`; mod line in `src/verify/contracts/mod.rs`.
- Calls: `crate::verify::contracts::freeze::judge_prepared_result_at(contract, adapter, &run, run_dir: Option<&str>, emit: fn(&str)) -> JudgedRun` (NEW; `run-root` adds `#[cfg(test)] pub(crate) use prepared::judge_prepared_result_at;` to `freeze.rs` beside the existing line). `JudgedRun { judged: Result<ContractRunReport, String>, compile_failed }` is `pub(crate)`.
- Fixture: copy `ignore` and `run(stdout, stderr, exit_code) -> CriterionResult` from `freeze_red_contract_tests.rs` (`CriterionResult::new(cmd, false, stdout, stderr, exit, Duration::ZERO, false)`); `contract()` from `test_support`; adapter `registry::by_name("vitest")`.
- `an_unresolved_bare_package_is_refused`: stderr is node's message for a bare import it cannot resolve (`Error: Cannot find package 'zod' imported from /w/src/a.test.ts`, the ERR_MODULE_NOT_FOUND text), exit 1, no `Tests` summary line. Call with `Some("web")`. Assert `judged` is `Err`, the text contains `zod` and `web`. Fails on: accepting the red, or naming no directory.
- `an_unresolved_relative_import_stays_an_accepted_red`: same shape with vite's text for a relative import that does not exist yet (`Error: Failed to resolve import "./impl" from "src/a.test.ts". Does the file exist?`). Assert `judged.is_ok()` (print the `Err` text on failure). Fails before the change only through the missing function. A wrong implementation that refuses every unresolved import fails it.
- Not contracts (worker-owned, `run-root`): a failing test that mentions a package, and the Rust adapter, both `is_ok()`. They live in `src/verify/contracts/freeze_unresolved_guard_tests.rs`, declared plainly in `contracts/mod.rs`.

## 4. vitest-title-either-join

- File `src/testrun/vitest_title_contract_tests.rs`; mod line in `src/testrun/mod.rs`.
- Test `testrun::vitest_title_contract_tests::a_test_written_with_spaces_selects_both_title_joins`.
- Calls: `crate::testrun::registry::by_name("vitest")`, then `single_test_command("src/a.test.ts", "math adds values", dir)` (trait method, unchanged; `adapters` is a private module, so no `ADAPTER` import) with `dir` a `TempDir`; the `regex` crate (a normal dependency).
- Scenario: take the text between ` -t '` and the closing quote, compile it with `regex::Regex`.
- Asserts: matches `math > adds > values` and `math adds values`; does not match `math > adds` or `xmath adds values`.
- Fails on: the single-separator pattern `^math adds values$`.

## 5. static-check-lists-wiring-gap

- File `src/commands/verify_static_contract_tests.rs`; mod line `#[cfg(test)] mod verify_static_contract_tests;` in `src/commands/mod.rs` (precedent: `mod verify_contract_tests;`).
- Test `commands::verify_static_contract_tests::the_static_check_reports_the_wiring_gap_and_runs_no_criterion`, `#[serial]`.
- Calls: `crate::commands::verify::static_report(stage: &Stage, paths: &StageExecutionPaths, work_dir: &Path) -> Result<StaticReport>` and `StaticReport { pub lines: Vec<String>, pub failed: usize }`. `verify_static.rs` is a private `#[path]` child of `src/commands/verify.rs`, so the implementer makes `report` and `StaticReport` (and its fields) `pub(crate)` in `src/commands/verify_static.rs` and adds to `src/commands/verify.rs`: `pub(crate) use static_check::{report as static_report, StaticReport};`.
- Fixture: `crate::host_verify::tests_complete_support::{Fixture, STAGE}` (`pub(crate)`): `Fixture::new(StageType::Standard, 1)`. Overwrite `fx.work_dir.join("PLAN-host.md")` with the metadata wrapper `Fixture::write_plan` uses (copy its 4 lines, `fs::write`), whose yaml stage has `acceptance: ["touch acceptance-ran"]` and `wiring:` entries `{source: .gitignore, pattern: never_present_zzz, description: gap}` (index 0, a file that exists) and `{source: src/not_yet.rs, pattern: x, description: later}` (index 1, deferred). Load the stage (`crate::fs::stage_store::load_stage`), set `acceptance = vec![AcceptanceCriterion::Simple("touch acceptance-ran".into())]` and the same two `WiringCheck`s, `save_stage`. Paths: `StageExecutionPaths { worktree_root: Some(fx.worktree.clone()), acceptance_dir: Some(fx.worktree.clone()) }` from `crate::commands::stage::acceptance_runner`.
- Asserts: `failed == 1`; one line contains `[wiring 0]`; one line contains `[wiring 1]` and `does not exist yet`; `!fx.worktree.join("acceptance-ran").exists()`.
- Fails on: a run that executes acceptance, or one that reports the missing source as a gap (`failed == 2`).

## 6. completion-stops-before-acceptance

- File `src/host_verify/tests_child_complete_static.rs`; mod line `#[cfg(test)] mod tests_child_complete_static;` in `src/host_verify/mod.rs` (plain, like its neighbours).
- Test `host_verify::tests_child_complete_static::static_gaps_stop_completion_before_acceptance`, `#[serial]`.
- Calls: `super::child::run_job(work_dir, stage_id, job_id) -> Result<JobResult>` (visible to a `host_verify` child), `Fixture::record(JobKind::Complete, JobState::Running)`. The test carries NO confinement guard: contracts run inside loom's confinement, where a nested one cannot start, so a guarded test would return early and pass before the implementation. None is needed, because only `run_acceptance` starts confined commands and the static phase stops the run before it.
- Fixture and plan: as contract 5 (same plan, same stage rewrite).
- Asserts: `!result.passed`; `result.error.as_deref() == Some("acceptance not run: fix the static gaps first")`; `result.criteria` holds a failed `goal-backward` and a failed `wiring-0` outcome; the sentinel `acceptance-ran` does not exist.
- Fails on: acceptance running first. Where confinement starts the sentinel is created; where it cannot, the run ends with a confinement error instead of the static line. Both fail the assertions, so the test is red before the change on every host and green after it on every host.

## 7 to 10. Review-round contracts (the contract ids are in each bullet)

- `scoped-round-survives-other-edits`, `scoped-round-refused-on-scope-edit`, `scope-path-outside-worktree-is-malformed`: file `src/commands/hook/review_harvest_scoped_contract_tests.rs`; mod line in `src/commands/hook/mod.rs` (precedent: `idle_stop_contract_tests`). Tests under `commands::hook::review_harvest_scoped_contract_tests`.
- Calls: `crate::commands::hook::review_harvest::{harvest, Harvest, HarvestInput}` (all `pub(crate)`), `crate::commands::hook::review_start::capture` (`pub(super)`, visible from a child of `commands::hook`), `crate::verify::review::store::load_rounds`, `crate::verify::contracts::test_support::{contract_worktree, CONTRACT_FILE}`, `crate::fs::stage_store::create_stage`.
- Fixture: copy `fixture`/`fixture_with`, `Fixture`, `write_transcript`, the consts `STAGE`, `PARENT`, `AGENT` and the `REVIEW` shape from `review_harvest_tests.rs` (private, `#[path]`-declared). `SCOPED_REVIEW` is `REVIEW` with a block key `"scope":["<CONTRACT_FILE>"]`; the scope-escape case uses `"scope":["../outside.rs"]`. `harvest`'s refusal is read from `format!("{error:#}")` (the failure enum is private): it contains `the worktree changed since this reviewer started`.
- `a_scoped_round_is_recorded_when_another_file_changed`: `fixture(2, SCOPED_REVIEW)`, write `changed.txt` in the worktree, `harvest` is `Recorded { round: 1, malformed: None, .. }`; the loaded round has `scope == Some(vec![CONTRACT_FILE])` and its `files` lack `changed.txt`. Fails on ignoring `scope` (refused) and on recording the current files.
- `a_scoped_round_is_refused_when_a_scope_file_changed`: `fixture(2, SCOPED_REVIEW)`, write `changed.txt` and rewrite `worktree.join(CONTRACT_FILE)`; `harvest` is `Err` with the text above and `load_rounds` is empty. Then restore `CONTRACT_FILE` to `CONTRACT_CONTENT` (`test_support`), leaving `changed.txt`; `harvest` is now `Recorded { round: 1, .. }`. The second leg keeps the test red before the change (today every edit refuses); it fails on accepting an edit to a scope file, and on refusing for an edit outside it.
- `a_scope_path_leaving_the_worktree_makes_the_round_malformed`: `fixture(2, ...)` with scope `["../outside.rs"]`, no edit; `Recorded { malformed: Some(text), .. }` with `text` containing `../outside.rs`, and the loaded round has `scope == None`. Pins D5 (no globs, no `..`, each a changed file). Fails on a scope without validation.
- `scoped-round-never-satisfies-gate`: file `src/verify/review/gate_scoped_contract_tests.rs`; mod line in `src/verify/review/mod.rs` (precedent: `frozen_cover_contract_tests`). Test `verify::review::gate_scoped_contract_tests::a_clean_scoped_round_does_not_satisfy_the_gate`.
- Calls: `crate::verify::review::gate::check(stage, work_dir, current) -> Result<()>` (`pub`), `fingerprint::compute(&worktree, "main")`, `store::{write_round, next_round, finding_id, ReviewRound, RECORD_VERSION}` (all `pub`), `contract_worktree`.
- Fixture: copy `fixture()` from `gate_tests.rs` (private to that `#[path]` module; `TempDir`; `work_dir = tmp/work` created; `worktree = contract_worktree(&tmp.path().join("repo"), "s1")`; `Stage { id: "s1", plan_version: 2, stage_type: Standard, ..Stage::default() }`) and copy `test_support::round` (a `ReviewRound` literal with `scope`, no findings).
- Scenario: round 1 at the current fingerprint with `scope = Some(vec![CONTRACT_FILE.into()])`; `check` is `Err` containing `no well-formed review round is recorded` and `scoped`. Round 2 unscoped at the same fingerprint; `check` is `Ok`.
- Fails on: treating the scoped round as the latest well-formed one, and on an implementation that always refuses.
