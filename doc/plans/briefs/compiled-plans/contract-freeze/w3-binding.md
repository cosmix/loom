Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-freeze`, worker `w3-binding`, lane opus. Builds the job half of F2 and the job flow of F1: one byte set is read, run and bound. Wave 2: you start with w2-base, w4-rule and w5-request, after w1-extract has returned. `freeze_base.rs` (w2), `has_base` (w4), `check_contract_files` and `bound_path_forms` (w5) hold bodies that panic until their owners return: write against the signatures below, compile with `cargo check --lib --tests`, and list in your report the job tests you could not run yet. The main agent runs them once the wave is back. Do not wait for another worker's file.

Why opus: three byte sets must stay one set (the bytes read, the bytes run, the bytes bound) while implementers write in the same worktree.

## Files you own

- `loom/src/host_verify/freeze.rs`
- `loom/src/host_verify/freeze_prepare.rs`
- `loom/src/host_verify/freeze_run.rs` (w1 filled it: `run_contracts` and `contract_site_of`)
- `loom/src/host_verify/tests_freeze.rs`, `loom/src/host_verify/tests_freeze_static.rs`

`loom/tests/contract_freeze_contracts.rs` is the stage's frozen contract file: never edit it.

## Files you read only

- `loom/src/host_verify/freeze_base.rs` (w2), `loom/src/host_verify/freeze_format.rs` (`gate_outcome`, w1), `loom/src/host_verify/freeze_memo.rs`, `loom/src/host_verify/freeze_refuse.rs` (w4)
- `loom/src/verify/contracts/freeze.rs` and `freeze/prepared.rs` (w4: `FreezeBinding`, the marks, `RunRules`, `run_prepared`), `loom/src/verify/contracts/freeze_site.rs` (w5)
- `loom/src/verify/contracts/collection/mod.rs` (`freeze_scaffold`, `ScaffoldEdit`), `loom/src/verify/contracts/store.rs` (`FreezeRecord`, `FrozenFile`)
- `loom/src/stage_service/contracts.rs` (`Site`, `locate`, `read_files`, `freeze_with_reports`; w5)

## Code map (read at d1f0d20c6)

Read it again at the stage base before the first edit, anchor by symbol, never by line number, and report a name that moved.

- `freeze.rs`: `struct VerifiedFile`; `struct ContractReports { head, tree_digest, contracts_digest, files, reports }`, the job file `contract-reports.json`, `deny_unknown_fields`; `ContractReports::capture(site, stage)` reads `read_files` and the tree digest; `changes(&self, &now)` names what moved.
  - `run`: `load_stage`, `ensure_bound_stage`, `effective_contracts`, `locate`, `contract_site_of`, `check_site_changes`, `ContractReports::capture`, `request_mismatch`, `revalidate_saved`, `resolve_confinement`, `run_contracts` (in the stage worktree), `static_outcome` (the format gate over `written_paths`), a second `capture`, `save_reports`.
  - `run_contracts` takes `confined_stage_cache(work_dir, &stage.id, confinement)`, the stage's own cache, and calls `run_prepared` for each contract.
  - `apply_passed` reads the job file back, captures again and calls `freeze_with_reports` with the `(path, sha256)` list.
- `child::finish` writes `Ok(Some(change))` as the result's `error`, `worktree changed during the run: <change>`.
- `freeze_prepare.rs`: `prepare_planned(worktree_root, working_dir, planned, contract)`.

## Pinned signatures (written or stubbed by the main agent)

```rust
// loom/src/verify/contracts/freeze.rs, written whole
pub(crate) struct FreezeBinding { pub base: String, pub files: BTreeMap<String, String> }   // Serialize, Deserialize, deny_unknown_fields
impl FreezeBinding { pub(crate) fn digest(&self) -> Result<String> }                        // sha256 of serde_json::to_vec(self)
pub(crate) const FILES_MOVED_MARK: &str = "the contract files changed during the freeze:";
pub(crate) const CHECKOUT_CHANGED_MARK: &str = "a contract run changed bound files in the base checkout:";
pub(crate) fn has_base(work_dir: &Path, stage: &Stage) -> Result<bool>;                      // stub until w4 fills it

// loom/src/verify/contracts/freeze/prepared.rs
pub(crate) struct RunRules<'a> { pub confinement: CommandConfinement, pub network: NetworkAccess,
    pub cache: Option<&'a StageCache>, pub build_failed_is_red: bool }
pub(crate) fn run_prepared(worktree_root: &Path, contract: &ContractSpec, prepared: &PreparedContract,
    rules: &RunRules<'_>, emit: fn(&str)) -> Result<JudgedRun>;

// loom/src/verify/contracts/freeze_site.rs, stubs until w5 fills them
pub(crate) fn check_contract_files(site: &ContractSite, repo: &WorktreeGit, base: &str) -> Result<Vec<ScaffoldEdit>>;
pub(crate) fn bound_path_forms(site: &ContractSite, files: &[String]) -> Vec<String>;

// loom/src/host_verify/freeze_base.rs, stubs until w2 fills them
pub(super) struct Overlay { pub path: String, pub bytes: Vec<u8>, pub sha256: String }      // path from the repository root
impl FreezeCheckout {
    pub(super) fn prepare(work_dir: &Path, stage: &Stage, base: &str) -> Result<FreezeCheckout>;
    pub(super) fn lay(&mut self, files: &[Overlay], scaffold: &[ScaffoldEdit]) -> Result<()>;
    pub(super) fn run_root(&self, working_dir: &str) -> PathBuf;                             // the checkout root for ""
    pub(super) fn cache(&self) -> &StageCache;
    pub(super) fn moved(&self, files: &[Overlay]) -> Result<Vec<String>>;
    pub(super) fn restore_base(self) -> Result<()>;
}
pub(super) fn read_overlays(worktree: &Path, paths: &[String]) -> Result<Vec<Overlay>>;

// loom/src/host_verify/digest.rs, stub until w5 fills it (your tests build requests with it)
pub fn freeze_digest(work_dir: &Path, stage_id: &str, checkout: &Path) -> Result<String>;
```

The keys of `FreezeBinding.files` are the paths `read_files` returns, relative to the stage's working directory: the frame `FrozenFile.path` and `check_verified` use. `Overlay.path` is that key joined to the working directory.

The job file is, after your change, `{"binding": {"base": "<commit>", "files": {"<path>": "<sha256>"}}, "contracts_digest": "<sha256>", "reports": [..]}`. w4-rule writes this shape in `tests_freeze_refusal.rs`: do not vary it.

## Steps

1. `ContractReports` becomes `{ binding, contracts_digest, reports }`; `VerifiedFile`, `head` and `tree_digest` go. The list `apply_passed` hands to `freeze_with_reports` comes from `binding.files`. `changes()` compares `base`, the files (`<FILES_MOVED_MARK> <paths>`, sorted, comma separated) and `contracts_digest`.
2. Which paths: the names `read_files(&site, &stage)` lists, relative to the working directory. Join the working directory (`site`'s, relative to the worktree root) to each of them once, in one private helper, before `read_overlays`, whose paths and results are relative to the repository root; `lay` and `moved` take those overlays as they are. The keys of the binding, the freeze record and `bound_path_forms` keep the names of `read_files`, and a path `moved` returns is printed with the prefix cut. With `working_dir: crates/service` an unjoined `tests/new.rs` would read another package's file. Their bytes come from one `read_overlays` call over the joined paths; the binding is built from the overlays' hashes, and the overlays are what `lay` writes. `read_files` returns bytes too: drop them, never hash or run them.
3. `request_mismatch`: `binding.digest()? != record.tree_digest`. The message keeps the words `the tree does not match the request` and says that the contract or harness files, or the base, differ from the ones the request was made for, with the job's base and the number of its files. `record.head` is not compared: a commit of the stage session voids nothing.
4. The order of `run`: load stage and policy as today; `base` from `changes::stage_base`; `check_contract_files(&contract_site, &site.git, &base)`, which returns loom's own scaffold edits; the overlays and the binding; the request mismatch; `revalidate_saved`; `FreezeCheckout::prepare(work_dir, &stage, &base)`; `lay(&overlays, &edits)`; the scaffold check of step 5; the contracts (step 6); the format gate (step 7); `moved(&overlays)`, whose non-empty answer is the error `<CHECKOUT_CHANGED_MARK> <paths>`; `restore_base()`; the second `read_overlays` over the same paths in the worktree with the reloaded effective stage's `contracts_digest`, whose difference returns `Ok(Some(change))`; `save_reports`. `restore_base` runs on every path that follows `prepare`, before a run's error is propagated: split the part between `lay` and `moved` into its own function and call `restore_base` on its result. A restore failure is logged with `tracing::warn!` when the run failed and returned when it succeeded. Add no context to an error of `prepare`: `freeze_refuse.rs` recognises it by how it starts.
5. The scaffold is judged in the checkout, never in the worktree: after `lay`, call `freeze_scaffold(&site.git, &checkout.run_root(""), &checkout.run_root(working_dir), &base, &stage.contracts)`. Its base side reads git, its current side the checkout, so the strict diff and the module-chain check see the base copy, loom's edits and the bound files. A problem is an error of the run that keeps today's words (`the contract session's scaffold is not accepted: ..`). The worktree's copy of a scaffold target is shared with the implementers and is never read: a missing `mod` line there is reported by the collection check at completion, and the stage session adds it.
6. `run_contracts` runs in the checkout: `run_root("")` as the root it hands to `prepare_planned` and `run_prepared`, `run_root(working_dir)` as the working directory. `run` in `freeze.rs` builds the `RunRules`; they hold `checkout.cache()` when the run is confined and `None` otherwise, and `build_failed_is_red: !has_base(work_dir, &stage)?`, computed once beside `load_stage`. The function no longer calls `confined_stage_cache`. Keep it at seven parameters or fewer: pass the two directories and the rules as one value each.
7. `static_outcome` calls `gate_outcome` with `bound_path_forms(&contract_site, <the binding's paths>)`. The checks run in the stage worktree, where the bound files hold the bound bytes, and a failure counts only when it names one of them. No file is removed afterwards.
8. `apply_passed` keeps its flow over the new binding.
9. `rg -F 'tree_digest_in' loom/src/host_verify` : name in your report the callers left.

## Tests

Every test fails against the wrong implementation named. Each test of the job flow has a pytest fixture beside a cargo one, as `tests_freeze.rs` runs both a shell fixture and a cargo fixture today; use `confinement_unavailable` where a test runs a real command. A test whose runner is not installed skips as the existing ones do.

`Fixture::job` in `tests_freeze.rs` and the request built in `tests_freeze_static.rs` take the digest from `digest::freeze_digest`; `passed_job` in `tests_freeze_static.rs` writes the job file shape above.

In `tests_freeze.rs`:

- `a_bound_file_edited_during_the_run_voids_the_freeze`: an edit of a bound contract file between the overlay read and the second read: the result's error holds `the contract files changed during the freeze:` and the path, and no reports are saved. Rejects trusting the first read only.
- `a_contract_passing_on_the_worktree_but_failing_at_base_is_red`: the worktree holds the implementation, the base commit does not; the report is `failed`. Rejects running in the worktree.
- `the_bytes_run_are_the_bytes_bound`: the worktree contract file changes after the read and before the run: the checkout, read before `restore_base` runs, holds the read bytes and the report belongs to them. Rejects a second read for the run.
- `a_request_binding_that_differs_from_the_job_binding_is_refused`: a request made before a contract file changed, and one made at another base: each is refused with `does not match the request` and no contract runs. It replaces `a_tree_changed_before_the_run_is_an_error`.
- `an_implementer_edit_of_a_scaffold_target_does_not_refuse_the_freeze`: a cargo stage whose contract needs `mod contract_tests;` in a module file; the worktree's copy of that file also holds a new function and a second `mod` line: the run is red and is frozen. Rejects a strict diff of the worktree.
- `a_harness_file_that_breaks_the_module_chain_refuses_the_run`: the harness covers `src/lib.rs`, whose bound bytes start with `#![cfg(not(test))]`: the error holds `scaffold is not accepted`. Rejects dropping the chain check.
- `an_unformatted_implementer_file_does_not_refuse_the_freeze`: the stage's acceptance holds the project's formatter check, the contract file is formatted, another worktree file is not: the outcome `format` passes. The same with the contract file unformatted fails. Rejects a whole-project format gate.
- `a_contract_run_that_changes_a_bound_file_is_refused`: the contract's command appends to a harness file: the error holds `a contract run changed bound files in the base checkout:` and the path, and the worktree file is untouched. It replaces `a_contract_that_edits_a_harness_file_while_it_runs_is_an_error`. Rejects checking the worktree copy only.
- `a_working_dir_selects_its_own_contract_file`: a stage with `working_dir` `services/api` and the contract `tests/test_new.py` in a repository that holds another `tests/test_new.py` at its root (and a cargo twin, `crates/service` with `tests/new.rs` at both places): the root file would pass, the stage's file fails; the report is `failed`, the frozen record's path is `tests/test_new.py`, its hash is that of the file under the working directory, and after the job the root file of the checkout equals the base blob and the contract file is gone. Rejects a read, an overlay or a restore that drops the prefix or joins it twice.
- `the_contracts_run_with_the_freeze_cache`: the contract is the shell command `case "$GOCACHE" in */stage-freeze/*) exit 1;; *) exit 0;; esac`: the run is red. Rejects the stage's own cache.

## Checks to run

```bash
cd loom
cargo check --lib --tests
cargo test --lib host_verify::tests_freeze
cargo test --lib host_verify::freeze
rustfmt --check --edition 2021 src/host_verify/freeze.rs src/host_verify/freeze_prepare.rs src/host_verify/freeze_run.rs src/host_verify/tests_freeze.rs src/host_verify/tests_freeze_static.rs
```

Do not run the whole suite.

## Traps

- The freeze checkout is never the one `loom check --at-base` keeps and never sits under `stage-base`: you only call `FreezeCheckout`, never build a path yourself.
- The job runs outside the stage's sandbox and reads the writer's files: `read_overlays` only, never `std::fs::read` of a worktree path.
- A missed `restore_base` leaves a dirty checkout, which the next freeze deletes and rebuilds cold.
- A daemon restart during a run is recovered by the existing host-job recovery; add no recovery code.
- `ContractReports` is a serde file with `deny_unknown_fields` and there is no migration: change the struct, keep no old field.
- `freeze.rs` stays under 400 lines and every function under 50. The calls `FreezeCheckout::prepare(`, `read_overlays(`, `freeze_scaffold(`, `.moved(`, `gate_outcome(`, `checkout.cache()` and the field `build_failed_is_red` stand in `freeze.rs`, where the stage's wiring looks for them. When room is short, move `ContractReports` with its `impl` to `freeze_run.rs`.

## Report back

Files changed; every deleted or renamed test; the tests you could not run and why; whether `digest::tree_digest*` has callers left on a freeze path; every pinned name that differed; anything unresolved.

## Frozen files (read-only)

Never edit `loom/tests/contract_freeze_contracts.rs` or anything under `loom/tests/fixtures/contract_freeze/`. Stubs that panic with `replaced by stage contract-freeze` in files you do not own belong to other workers running beside you: a test that fails only on one is reported as not run. Run no git command that writes.
