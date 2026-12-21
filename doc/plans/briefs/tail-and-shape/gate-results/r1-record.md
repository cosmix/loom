Read doc/plans/briefs/tail-and-shape/common.md first (section "Stage `gate-results`" and the rules of the plan). This brief is self-contained: you open no skill.

# gate-results / r1-record

Lane: codex terra (gpt-6.1-terra), effort high. All six workers of this stage start together; r3 and r5 compile against your public API, which is pinned below. You write no git and nothing under `.loom/`. Codex writes first implementations only: a failing test or review finding in code you wrote goes to a Claude worker.

Statements about the repository in this brief were read at eb75f61ec. Where your tree differs, the symbol names win over any description here; report the difference and do not work around it.

## Problem

A gate job of one stage must remember, for the life of the stage attempt, each check's latest result with the tree it ran on, so that a later job executes only what failed or has no result (decision G-R1 to G-R3). You build the record, the rule that classifies a job and picks what it executes, the run facts file the statistics read, and the three calls that forget the record when an attempt ends. Nobody outside the tests calls the record yet: r3 wires it into the host child and r5 reads the run facts.

## Files you own

- loom/src/host_verify/results.rs (new)
- loom/src/host_verify/results_tests.rs (new)
- loom/src/host_verify/results_facts.rs (new, only if results.rs would pass 360 lines; it is in your row and in the stage's `files:`)
- loom/src/commands/stage/state.rs (one call)
- loom/src/commands/stage/skip_retry.rs (one call)
- loom/src/orchestrator/core/spawn_setup.rs (one call)

Read-only: loom/src/host_verify/results_contract_tests.rs (frozen by the contract session; its `#[cfg(test)] mod results_contract_tests;` line in host_verify/mod.rs is derived scaffold, never yours). The main agent declares `pub(crate) mod results;` in loom/src/host_verify/mod.rs and creates results.rs holding one doc comment line before you start; you never edit mod.rs. If results.rs would pass 360 lines, move the run facts (`RunFacts`, `CriterionFact`, `RUN_FACTS_FILE`, `save_run_facts`, `load_run_facts`) to loom/src/host_verify/results_facts.rs declared in results.rs as `#[path = "results_facts.rs"] mod facts;` with `pub(crate) use facts::{...};`, so every path below stays valid, and name the new file in your report.

## Rules you must keep (quoted from the plan)

- Production files stay at or under 400 lines and functions at or under 50. A test file has no cap.
- No compatibility code: no version field, no reader for an older shape, no default for a missing field, no alias for a removed name.
- Wording in comments and test names holds for any language and test runner. A toolchain name appears only where a test needs one.
- No names of people, no home or scratch paths. Doc comments say why, in plain words.
- Errors are `anyhow::Result` with `.context(...)`; a log line uses `tracing::warn!` or `tracing::debug!`, never `println!`.

## Read-only context (all paths under loom/src)

- host_verify/store.rs: `VERIFICATION_DIR`, `lock_stage(work_dir, stage_id) -> Result<StageLock>` (flock; one lock of a stage per process at a time), `save_job_file(work_dir, stage_id, job_id, name, bytes)` and `load_job_file(work_dir, stage_id, job_id, name) -> Result<Option<Vec<u8>>>` (a job file name is `[a-z0-9._-]+`). The file `store/kept.rs` (41 lines, deleted by r3) shows the pattern for a stage-level JSON file: lock, build the relative path `verification/<stage>/<file>`, `open_root`, size check, `replace_file`; its `remove_kept` is the pattern for removal (`safe_fs::safe_remove_in_workdir(open_root(work_dir)?.as_raw_fd(), &rel)`). Its constant `RECORD_MAX_BYTES` is private to store.rs; define your own `RESULTS_MAX_BYTES: usize = 1024 * 1024` with a comment that it equals store's record cap.
- host_verify/store_fs.rs (`pub(super)`, so visible from a module of host_verify as `super::store_fs::...`): `open_root(work_dir) -> Result<OwnedFd>`, `create_dirs(&OwnedFd, &Path)`, `replace_file(&OwnedFd, &Path, &[u8])`, `read_in(work_dir, &Path, max) -> Result<Option<Vec<u8>>>` (absent file is `None`).
- host_verify/history.rs `location`: validates the stage id with `crate::validation::validate_id` before it builds a path. Do the same.
- host_verify/mod.rs: `JobKind` (`Check`, `Complete`, `Freeze`, `VerdictComplete`), `JobRecord`. `crate::models::stage::StageType` (`Standard`, `IntegrationVerify`, and others).
- verify/criteria: the digests are strings; you treat them as opaque.

## The pinned API

Everything is `pub(crate)` in module `crate::host_verify::results`. Derives on every struct and enum: `Debug, Clone, PartialEq, Eq, Serialize, Deserialize` (`Copy` on `RunClass`); `#[serde(deny_unknown_fields)]` on every struct.

```rust
pub(crate) const RESULTS_FILE: &str = "results.json";
pub(crate) const RUN_FACTS_FILE: &str = "run-facts.json";
pub(crate) const FAILED_TEST_CAP: usize = 50;

pub(crate) struct StageResults {
    pub(crate) base: String,                       // merge base commit the record was made against
    pub(crate) checks: BTreeMap<String, CheckResult>, // key: outcome label, "acceptance-<i>"
    pub(crate) full: Option<FullRun>,              // the last job that executed every criterion of a full selection
}
pub(crate) struct TreeRef { pub(crate) head: String, pub(crate) tree_digest: String }
pub(crate) struct CheckResult {
    pub(crate) passed: bool,
    pub(crate) tree: TreeRef,                      // the tree the check last executed on
    pub(crate) contract: String,                   // CriterionContract::digest
    pub(crate) execution: Option<String>,          // ExecutionIdentity::digest; None for inherited confinement
    pub(crate) rerun: Rerun,                       // meaningful when passed is false
    pub(crate) job_id: String,
}
pub(crate) enum Rerun { Whole, Tests(Vec<String>) } // Tests holds 1..=FAILED_TEST_CAP names
pub(crate) struct FullRun { pub(crate) tree: TreeRef, pub(crate) passed: bool }

#[serde(rename_all = "lowercase")]
pub(crate) enum RunClass { First, Continued, Confirming, Forced, Answered }
pub(crate) enum CheckPlan { Hold(CheckResult), Run, RunFailed(Vec<String>) }
pub(crate) struct CheckKey { pub(crate) label: String, pub(crate) contract: String, pub(crate) execution: Option<String>, pub(crate) holdable: bool }
pub(crate) struct ExecutedCheck { pub(crate) key: CheckKey, pub(crate) passed: bool, pub(crate) rerun: Rerun, pub(crate) job_id: String }

pub(crate) struct RunFacts { pub(crate) class: RunClass, pub(crate) criteria: Vec<CriterionFact> }
pub(crate) struct CriterionFact { pub(crate) label: String, pub(crate) held_pass: bool, pub(crate) by_name: Option<u32> }

pub(crate) fn load(work_dir: &Path, stage_id: &str, base: &str) -> Result<Option<StageResults>>;
pub(crate) fn classify(results: Option<&StageResults>, stage_type: StageType, kind: JobKind, tree: &TreeRef, forced: bool) -> RunClass;
pub(crate) fn plan_checks(results: Option<&StageResults>, class: RunClass, keys: &[CheckKey]) -> Vec<CheckPlan>;
pub(crate) fn record(work_dir: &Path, stage_id: &str, base: &str, tree: &TreeRef, executed: &[ExecutedCheck], every_criterion: bool) -> Result<()>;
pub(crate) fn forget(work_dir: &Path, stage_id: &str) -> Result<()>;
pub(crate) fn rerun_for(names: Vec<String>) -> Rerun;
pub(crate) fn save_run_facts(work_dir: &Path, stage_id: &str, job_id: &str, facts: &RunFacts) -> Result<()>;
pub(crate) fn load_run_facts(work_dir: &Path, stage_id: &str, job_id: &str) -> Result<Option<RunFacts>>;
```

Meaning of each rule (all of it is settled; do not add options):

1. File: `<work_dir>/verification/<stage>/results.json`. Every read and write of it holds `store::lock_stage` and goes through `store_fs` (no path is followed through a symlink). The written bytes are pretty JSON; a record whose bytes pass `RESULTS_MAX_BYTES` is not written, the stored file is removed, and `record` returns an error saying so.
2. `load`: `None` when the file is absent, when its bytes do not parse (log with `tracing::warn!`; the next `record` replaces it), or when its `base` differs from the argument. A read error other than absence is an error.
3. `classify`, in this order: `forced` gives `Forced`; `results == None` gives `First`; for `StageType::IntegrationVerify` with `kind` `Complete` or `VerdictComplete`: `Continued` when `results.full` is `Some` with `passed` true and a `tree` equal to the argument (head and tree digest), else `Confirming`; everything else `Continued`. `Answered` is never returned: statistics code sets it.
4. `plan_checks` returns one plan per key, in order. `First`, `Forced` and `Confirming` give `Run` for every key. `Continued`: a key with `holdable` true whose recorded check (looked up by label) has the same `contract` and the same `execution` (`Option` equality) and `passed` gives `Hold(recorded.clone())`; the same digests with `passed` false and `rerun` `Tests(names)` give `RunFailed(names.clone())`; anything else (no result, a digest moved, `Rerun::Whole`, `holdable` false) gives `Run`. `Answered` behaves as `Continued`.
5. `record`: under the stage lock, load the stored record; one whose `base` differs from the argument is replaced by an empty one with the new base. For each executed check: a key with `holdable` false removes its entry; any other key inserts `CheckResult` built from the executed check, with `tree` cloned from the argument and `contract` and `execution` from the key. When `every_criterion` is true set `full = Some(FullRun { tree, passed: every executed check passed })`. Write nothing when `executed` is empty and `every_criterion` is false.
6. `rerun_for`: `Rerun::Tests(names)` when `names` holds between 1 and `FAILED_TEST_CAP` names, else `Rerun::Whole` (an empty list and a list past the cap). r3 calls it with the names an adapter read from a failed run.
7. `forget`: remove `results.json` under the stage lock; an absent file is fine.
8. `save_run_facts` and `load_run_facts`: the job file `RUN_FACTS_FILE` of the job (`store::save_job_file` and `load_job_file`), JSON. `load_run_facts` returns `None` for an absent file and an error for a file that does not parse.

## Steps, in order

1. Write results.rs: the types, the constants and the functions above. Keep functions under 50 lines (split `record` into a private helper for the merge).
2. Write results_tests.rs, declared at the end of results.rs as `#[cfg(test)] #[path = "results_tests.rs"] mod tests;`. Use a `tempfile::TempDir` as the state root; build keys and results by hand. Tests (names are pinned: the stage's acceptance names them):
   - `a_continued_run_holds_a_pass_and_runs_a_failure`: record two checks (one passed, one failed with `Rerun::Whole`) on tree T1; `plan_checks` for class `Continued` gives `Hold` for the first and `Run` for the second; the failed one with `Rerun::Tests(["a","b"])` gives `RunFailed(["a","b"])`.
   - `a_moved_digest_runs_the_check`: the same recorded pass with a different `contract`, then with a different `execution`, then `holdable` false: each gives `Run`.
   - `an_integration_verify_completion_confirms_unless_the_tree_passed_whole`: `classify` for `IntegrationVerify` and `Complete`: no record gives `First`; a record whose `full` names another tree, or a failed `full`, or no `full`, gives `Confirming`; a `full` that passed on the same head and digest gives `Continued`; `Check` kind gives `Continued`; a standard stage gives `Continued`; `forced` gives `Forced` in every case.
   - `more_failed_tests_than_the_cap_run_whole`: `rerun_for` of 50 names is `Tests` with the same 50 names; of 51 names and of none is `Whole`; a `Tests` of 50 names round-trips through `record` and `load` unchanged.
   - `forget_removes_the_record`: `record`, then `forget`, then `load` is `None`; `forget` on a stage with no record is `Ok`.
   - `a_symlinked_results_file_is_refused`: a symlink named `results.json` in the stage directory, pointing at a file outside the state root, makes `record` and `load` return errors and writes nothing through it.
   - Also: `a_record_of_another_base_is_ignored_and_replaced` (`load` with another base is `None`; `record` with the new base keeps only the new checks), `run_facts_round_trip_and_absent_is_none`, `a_unsafe_stage_id_is_refused` (`".."` as stage id returns an error from `load`, `record` and `forget`).
3. The three calls to `forget(work_dir, stage_id)`. Write each as `results::forget(...)` after `use crate::host_verify::results;` (the stage's wiring check matches that text). Anchor each by symbol and read the range again before editing:
   - loom/src/commands/stage/state.rs, function `reset`: after `reset_and_cancel(&work_dir, &stage_id, hard, kill_session, &runtime)?` returns, call `forget` and propagate its error with context "cannot drop the recorded gate results of the stage".
   - loom/src/commands/stage/skip_retry.rs, function `retry_in`: after `ensure_retry_allowed(&stage, &stage_id, force)?` and before the requeue is written (before `plan_requeue`), call `forget` with the same context. A requeue that then fails has lost a record, which only costs a rerun.
   - loom/src/orchestrator/core/spawn_setup.rs, function `resolve_worktree`: compute `let existed = self.config.repo_root.join(".worktrees").join(stage_id).exists();` before the call to `git::get_or_create_worktree` (the same path that function checks first). In the `Ok(wt)` arm, when `!existed`, call `forget(&self.config.work_dir, stage_id)`; on an error treat it as the worktree failure of the `Err(e)` arm does (the same `block_stage` with `FailureType::InfrastructureError` and the message). A reused worktree forgets nothing.

## Check before reporting

```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo check --manifest-path loom/Cargo.toml --lib --profile test
rustfmt --edition 2021 --check loom/src/host_verify/results.rs loom/src/host_verify/results_tests.rs loom/src/commands/stage/state.rs loom/src/commands/stage/skip_retry.rs loom/src/orchestrator/core/spawn_setup.rs
wc -l loom/src/host_verify/results.rs
```

The crate compiles only when r2, r3, r4 and r6 have returned; until then a compile error outside your files is theirs. A compile error in the frozen contract file names a signature above that you changed: match the signature, never edit that file. You cannot run the tests; the main agent runs `cargo test --manifest-path loom/Cargo.toml --lib host_verify::results`.

## Traps

- `lock_stage` takes an flock; a second `lock_stage` of the same stage in one process blocks. Never call a function that locks while you hold it.
- The tree digest is relative to HEAD: compare head and digest together, as `TreeRef` equality does.
- `BTreeMap` keeps the file stable between writes; do not use `HashMap`.
- A format string brace is doubled in Rust: `{{`.

## Report

Files written with line counts; each command above and its result; any signature you could not match and why; anything left undone.
