Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-freeze`, worker `w3-binding`, lane opus. Builds F2 (D7), the run in the base checkout (D3), and the job flow of F1. Wave 2: you start with w4-rule, after w1-extract and w2-base returned. The stage's main agent pinned the signatures of "Pinned signatures" below in the foundation step; your tree has them.

Why opus: three byte sets must stay one set (the bytes read, the bytes run, the bytes bound) while implementers write in the same worktree.

## Files you own

- `loom/src/host_verify/freeze.rs`
- `loom/src/host_verify/freeze_prepare.rs`
- `loom/src/host_verify/freeze_run.rs` (w1 created it by moving `run_contracts` and `contract_site_of` out of `freeze.rs`)
- `loom/src/verify/contracts/freeze_site.rs` (`check_site_changes`, `check_changes`, `FreezeInputs`, `written_paths`: w1 moved them here out of `verify/contracts/freeze.rs`, which is w4's and which you never edit)
- `loom/src/stage_service/contracts.rs` (`prepare`, and the freeze submission check in `handle_freeze_contracts`; `check_changes` now lives in `stage_service/contracts_check.rs`, owned by w4: you call it or delete it, see step 6)
- `loom/src/commands/stage/contracts/freeze.rs` and `loom/src/commands/stage/contracts/freeze_tests.rs`
- `loom/src/daemon/server/contracts_tests.rs`
- `loom/src/host_verify/tests_freeze.rs`, `loom/src/host_verify/tests_freeze_static.rs` (rewrite only the tests that pin the old binding). `loom/src/host_verify/tests_freeze_refusal.rs` is w4's: a test there that pins the old binding is reported to the main agent with its name
- new: `loom/tests/contract_freeze_contracts.rs` is the stage's contract file, written by a contract writer: never edit it.

## Files you read only

- `loom/src/host_verify/freeze_base.rs` (w2: `FreezeCheckout`, `Overlay`, `read_overlays`; you call them, never edit)
- `loom/src/host_verify/freeze_memo.rs` (`run_memoized`), `loom/src/host_verify/freeze_refuse.rs`, `loom/src/host_verify/digest.rs`
- `loom/src/verify/contracts/store.rs` (`FreezeRecord`, `FrozenFile`), `loom/src/verify/contracts/frozen_set.rs` (`read_frozen_set`)
- `loom/src/verify/contracts/refusal/static_return.rs`
- `loom/src/stage_service/ownership.rs` (`matches_any_attempt`, built by stage compiled-skeleton; `session_owns_stage_as`, edited by stage contract-beside)

## Code map (read at 3d7d3271f)

Read it again at the stage base before the first edit, anchor by symbol and sentinel phrase, never by line number, and report a name that moved.

- `loom/src/host_verify/freeze.rs` (398 lines at 3d7d3271f; w1 shrank it):
  - `struct VerifiedFile { path, sha256 }`; `struct ContractReports { head, tree_digest, contracts_digest, files, reports }` is the job file `contract-reports.json`; `ContractReports::capture(site, stage)` reads `read_files` and the tree digest through the worktree's pinned git; `changes(&self, &now)` names what moved.
  - `run_freeze_job` calls private `run(work_dir, record, outcomes)`. `run`: `load_stage`, `ensure_bound_stage`, `effective_contracts`, `locate`, `contract_site_of`, then `check_site_changes(&contract_site, &site.git)?`, then `ContractReports::capture` and `request_mismatch(&before, record)` (compares `record.head` and `record.tree_digest`), `revalidate_saved`, `resolve_confinement`, `run_contracts(...)` (runs each contract in the stage worktree through `run_memoized` and `run_prepared`), `static_outcome(...)` (format gate over `written_paths`), a second `capture` after the run and `before.changes(..)`, then `save_reports`.
  - `apply_freeze_result` and `apply_passed` read `contract-reports.json` back (`load_reports`) and call `freeze_with_reports`.
- `loom/src/host_verify/freeze_prepare.rs`: `prepare_planned(worktree_root, working_dir, planned, contract)` builds the `PreparedContract` (command, cwd) against the worktree.
- `loom/src/verify/contracts/freeze_site.rs` (moved there by w1 from `verify/contracts/freeze.rs`): `check_changes(&FreezeInputs)` refuses every changed path outside contract, harness and scaffold paths; `check_site_changes(site, repo)` computes changed paths since the stage base and calls it through `refuse(...)`; `written_paths`; `check_formatting`.
- `loom/src/stage_service/contracts.rs`: `prepare(work_dir, stage_id, session_id, reports, verified)` calls `check_reports`, `locate`, `stage_base`, `check_changes(&site, &stage, &base)`, `read_files`, `check_verified(&files, verified)`, then builds `FreezeRecord { base, files: FrozenFile{path, sha256}, contracts }`. `check_changes` there repeats the whole-tree path filter plus `changes::special_files` (FIFO, socket, device refusal) and the scaffold-problem refusal.
- `loom/src/commands/stage/contracts/freeze.rs`: `request_run` calls `check_site_changes` with the writer's git, then `digest::head` and `digest::tree_digest`, and sends them in `FreezeCall` (`send_freeze`).
- `loom/src/daemon/server/contracts_tests.rs`: `freeze_handler_refuses_changes_outside_contracts_and_harness` pins the old whole-tree refusal (about line 169 at 3d7d3271f).
- `loom/src/host_verify/child_base.rs`: `provision_kept_checkout`, made `pub(super)` by w2; `freeze_base` calls it.

## Pinned signatures (pinned by the main agent, used here)

```rust
// loom/src/host_verify/freeze_base.rs (w2 implements; you call)
pub(super) struct Overlay { pub path: String, pub bytes: Vec<u8>, pub sha256: String }
pub(super) struct FreezeCheckout { /* private */ }
impl FreezeCheckout {
    pub(super) fn prepare(work_dir: &Path, stage: &Stage, base: &str) -> Result<FreezeCheckout>;
    pub(super) fn lay(&mut self, files: &[Overlay], scaffold: &[ScaffoldEdit]) -> Result<()>;
    pub(super) fn run_root(&self, working_dir: &str) -> PathBuf;
    pub(super) fn restore(self) -> Result<()>;
}
pub(super) fn read_overlays(worktree: &Path, paths: &[String]) -> Result<Vec<Overlay>>;

// loom/src/verify/contracts/freeze.rs (you use; w4 owns judge_run and has_base)
pub(crate) struct FreezeBinding { pub base: String, pub files: BTreeMap<String, String> }

// loom/src/verify/contracts/refusal/static_return.rs
//   StaticRefusal::FilesMoved, StaticRefusal::BaseUnavailable (pinned variants)
```

`files` maps the repository-relative path of each contract file and each harness file to its sha256 as read once in D3. `base` is the stage's merge base commit (`changes::stage_base`).

Texts tests assert (substrings):

```text
the contract files changed during the freeze:
```

## Steps

1. Read `freeze_base.rs` as w2 left it, `FrozenFile`, and `read_frozen_set`. If a pinned signature differs from the text above, use what the file has and report the difference.
2. `verify/contracts/freeze_site.rs`: add nothing for `FreezeBinding` (pinned by the main agent in `verify/contracts/freeze.rs`, which you read only). Replace `check_site_changes` with `check_contract_files(site, repo)`: it keeps the first lines of today's function (stage declares contracts) and the contract-file-exists check and the scaffold-problem refusal, and drops the whole-tree changed-path filter. Delete `check_changes` and `FreezeInputs` if nothing else calls them (`rg -F check_changes loom/src/verify loom/src/stage_service`); keep `ScaffoldCheck` use. An edit to any other path is never read.
3. `commands/stage/contracts/freeze.rs` `request_run`: call `check_contract_files` instead of `check_site_changes`; compute the binding the daemon will compare: `FreezeBinding { base, files }` from `read_frozen_set`-style reads of the contract and harness files the CLI sees (reuse `stage_service::contracts::read_files` through the `Site`, hash with `sha256_hex`). Send it in the request: add a `binding` field to `FreezeCall` and to the relay payload and `JobRecord` beside `head` and `tree_digest`, as an optional field that only a freeze job fills. The payload struct is shared with the check request (`loom/src/relay/payload.rs`): leave `head` and `tree_digest` in it unchanged, because `stage_service/contracts_choices.rs` `pending_freeze` joins a request by them.
4. `host_verify/freeze.rs`: replace `ContractReports` fields `head`, `tree_digest` with `binding: FreezeBinding`. `capture` reads the contract and harness files once (`read_overlays` over the paths of `read_files`) and hashes them; it does not call `digest::tree_digest_in`. `request_mismatch` compares `record.binding` with the captured binding and names each differing part (`base`, each path). The `contracts_digest` stays. `changes()` after the run compares the files only, with the sentence `the contract files changed during the freeze: <paths>`.
5. `run` flow, in this order: load stage and policy as today; `check_contract_files`; read overlays once (`read_overlays`); build the binding from those bytes; refuse a request mismatch; `revalidate_saved`; `FreezeCheckout::prepare(work_dir, &stage, &binding.base)`; `lay(&overlays, &scaffold_edits)` with the scaffold edits loom derived (`freeze_scaffold`, today called inside `check_site_changes`; return them from `check_contract_files`'s helper so you call it once); run the contracts with `run_root = checkout.run_root(working_dir)` as the cwd base and the checkout root as `worktree_root` (the `run_contracts` parameter in `freeze_run.rs` takes the root: pass the checkout's); `restore()` runs after the contracts whether they succeeded or failed (call it before propagating the run's error; a restore failure is logged with `tracing::warn!` when the run already failed, and returned when the run succeeded); then re-hash the same paths in the worktree through `read_overlays` and compare with the binding; a difference returns `Ok(Some(change))`, which `apply` already routes as a voided freeze. A provision failure from `prepare` returns an error whose text starts with `the stage's base` (as `provision_kept_checkout` words it); `freeze_refuse.rs` routes failures (w4's file: report what you need there, do not edit).
6. `static_outcome` and `written_paths` read files from the worktree for the format gate. Keep them reading the worktree's contract and harness files, which equal the bound bytes while the binding holds. Pass `prepare_planned` the checkout root and working dir so each contract's command and cwd point into the checkout.
7. `stage_service/contracts.rs` `prepare`: replace the `check_changes` call with the same `check_contract_files`-style narrow check (special files and scaffold problems under the contract and harness set only). If `check_changes` lives in `contracts_check.rs`, edit the call only; the function body there is w4's to leave unchanged except its `check_reports`. Report which of you edited `contracts_check.rs`.
8. `FreezeRecord.base` stays `changes::stage_base`; `FrozenFile` hashes stay those of `read_files`. `check_verified` compares the daemon's read with the job's `verified` list: unchanged.
9. `stage_service/contracts.rs` `handle_freeze_contracts`: the closure given to `update_stage` checks `super::ownership::matches_attempt(stage, session_id)` and refuses with "request belongs to a stale stage session". Change that call to `super::ownership::matches_any_attempt`, which stage compiled-skeleton builds in `ownership.rs` (true when the id equals the stage's `session` or its `contract_session`). Read `ownership.rs` at the stage base: if `matches_any_attempt` is absent, stop and report. The kind check that only a Contract session may freeze (`admit`, through `session_owns_stage_as(.., &[SessionType::Contract])`) stays as it is. The message stays.
10. The rule's flag. The stage's main agent added the parameter `build_failed_is_red: bool` to `judge_run`, `judge_prepared_result` and `judge_prepared_result_at`, and every caller passes `true`. At the freeze job's call (in `freeze_run.rs` or `freeze.rs`, wherever `judge_prepared_result*` is called for the freeze), pass `!has_base(work_dir, &stage)?`, computed once beside `load_stage`; `has_base` is `crate::verify::contracts::freeze::has_base`, a stub until w4 fills it beside you. `check_reports` already takes `work_dir` (the main agent added it with its caller in `prepare`).
11. `host_verify/digest.rs`: after your edits run `rg -F 'tree_digest' loom/src/host_verify loom/src/commands/stage/contracts`. If no freeze path calls `digest::tree_digest` or `tree_digest_in`, report whether other callers remain (plan 5 decides on removal); do not delete the file.

## Tests

Rewrite or add; every test fails against the wrong implementation named.

- `loom/src/daemon/server/contracts_tests.rs`: rewrite `freeze_handler_refuses_changes_outside_contracts_and_harness` as `freeze_ignores_changes_outside_contracts_and_harness`: a modified `src/lib.rs` (Rust fixture) and a modified `app/service.py` (Python fixture) beside the contract files; the freeze succeeds and the record's file paths equal the contract and harness set. Rejects a whole-tree path filter or digest.
- `loom/src/host_verify/tests_freeze.rs`: `a_bound_file_edited_during_the_run_voids_the_freeze`: hook an edit of a bound contract file between the overlay read and the post-run re-hash; the job returns the `the contract files changed during the freeze:` change naming the path and saves no reports. Rejects a freeze that trusts the first read only.
- same file: `a_contract_passing_on_the_worktree_but_failing_at_base_is_red`: the worktree holds the implementation, the base commit does not; the contract's report is `failed`. Python (pytest) fixture and Rust (cargo) fixture. Rejects running in the worktree.
- same file: `the_bytes_run_are_the_bytes_bound`: the worktree contract file changes after the read and before the run: the checkout holds the read bytes and the run's report belongs to them. Rejects reading the file a second time for the run.
- `request_mismatch` unit test: a binding with another `base` and another file hash each produce a message naming that part.
- `loom/src/daemon/server/contracts_tests.rs`: `a_freeze_by_the_contract_session_the_stage_names_is_admitted_and_the_stage_session_is_refused`: stage `session` is a Stage session, `contract_session` is the writer's Contract session (both saved as running); the writer's `FreezeContracts` request is admitted; the stage session's request is refused by kind (the `admit` refusal, not the stale-session text). Rejects a submission check on `stage.session` alone and a kind check dropped.
- Rewrite the tests of `tests_freeze*.rs` that build a `ContractReports` with `head` and `tree_digest` to the `binding` field.
- Delete tests that only pin the whole-tree path filter of `check_site_changes`; record each deleted name in your report.

Fixture rule: a test that reads a project carries a Python project (pytest) and a Rust crate (cargo). Use the confinement guard of `tests_child_contracts.rs` (`confinement_unavailable`) where a test runs a real command.

## Checks to run

```bash
cd loom
cargo check --lib --tests
cargo test --lib host_verify::tests_freeze
cargo test --lib host_verify::freeze
cargo test --lib daemon::server::contracts_tests
cargo test --lib stage_service::contracts
cargo test --lib verify::contracts::freeze
cargo fmt -- --check
```

Do not run the whole suite.

## Traps

- The freeze checkout is never the `--at-base` one and never under `stage-base` (`stage_cache/base_checkout.rs` `ensure_base_dirs` deletes siblings there). You only call `FreezeCheckout`; never build a path yourself.
- Scaffold targets (`mod.rs`, `lib.rs`, `__init__.py`, `index.ts`) are shared with implementers: the checkout gets loom's derived edit on the base copy; the worktree copy of a scaffold target is never read.
- A harness path not named in the request is never read: `read_overlays` takes the paths the request's files list holds.
- The job runs outside the stage's sandbox and reads the writer's files: read with no-follow reads only (`read_overlays` does); never `std::fs::read` a worktree path in the freeze job.
- `restore` must run on every exit of the run, error or not; a missed restore leaves a dirty checkout, which the next freeze deletes and rebuilds cold.
- A daemon restart mid-run is recovered by existing host-job recovery; add no recovery code.
- The freeze keeps the stage's single host-job slot: a check requested during it gets the existing busy text. Add nothing.
- `ContractReports` is a serde file with `deny_unknown_fields`; there is no migration (CLAUDE.md): change the struct, do not keep the old fields.

## Report back

Files changed; deleted test names; whether `digest::tree_digest*` has callers left outside the freeze path (for plan 5); every pinned name that differed or moved; which file you edited in `contracts_check.rs`; the edits `freeze_refuse.rs` needs from w4 (provision failure routing, `FilesMoved`); anything unresolved.

## Decision after this brief was written (the plan author's, overrides step 3 and the request_mismatch test)

Add no field to `JobRecord` or to the relay payload: `JobRecord` has about fifty literal construction sites in tests across the tree, and none is in your file list. The request carries the binding as the sha256 of its canonical JSON (base, then each path and hash in sorted order) in the existing `tree_digest` string, so `pending_freeze` keeps joining by `head` and `tree_digest`. `commands/stage/contracts/freeze.rs` computes that digest from the files it reads; the job computes the digest of its own binding and refuses a difference with a message that names the base and the count of paths in each. The test is named `a_request_binding_that_differs_from_the_job_binding_is_refused`; it checks a changed base and a changed file hash separately. `tests_freeze.rs`, `tests_freeze_static.rs` and `tests_freeze_refusal.rs` change only where they pass a tree digest of the old kind. The freeze must also run on a stage whose contracts and harness are Python and Go files: every test of the job flow runs a pytest fixture beside a cargo one.
