Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `contract-freeze`, worker `w5-request`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you. Builds the request half of F2: what a freeze request is bound to, how the writer's command follows it, and what the daemon checks when it admits and applies it. Wave 2: you start with w2-base, w3-binding and w4-rule, after w1-extract has returned. You need none of their bodies: your tests run no freeze job.

Why above the floor: a request with the wrong digest makes every freeze fail while each unit test passes, and the tests to rewrite span three layers.

## Files you own

- `loom/src/host_verify/digest.rs` (`freeze_digest`, a stub the main agent pinned)
- `loom/src/host_verify/wait.rs` (379 lines) and `loom/src/host_verify/tests_wait_freeze.rs`
- `loom/src/verify/contracts/freeze_site.rs` (two stubs the main agent pinned)
- `loom/src/verify/contracts/changes.rs` (`harness_files`, one argument) and `loom/src/verify/contracts/changes_tests.rs`
- `loom/src/stage_service/contracts.rs` (358 lines after w1) and `loom/src/daemon/server/contracts_tests.rs`
- `loom/src/commands/stage/contracts/freeze.rs`, `loom/src/commands/stage/contracts/freeze_tests.rs`, `loom/src/commands/stage/contracts/freeze_choices_tests.rs`, `loom/src/commands/stage/contracts/freeze_follow_tests.rs`
- `loom/tests/host_verification_e2e.rs` (one line of `a_contract_that_never_ends_is_stopped_by_the_job_deadline`)

## Files you read only

`loom/src/commands/stage/contracts.rs` (`relay_freeze`, `freeze_payload`, `send_freeze`), `loom/src/host_verify/wait_state.rs` (`state_matches`), `loom/src/host_verify/submit.rs` and `submit_coverage.rs` (`covers`), `loom/src/stage_service/contracts_choices.rs` (`pending_freeze`), `loom/src/stage_service/ownership.rs` (`matches_any_attempt`, built by stage compiled-skeleton), `loom/src/verify/contracts/freeze.rs` (`FreezeBinding`), `loom/src/verify/contracts/collection/mod.rs` (`stage_scaffold`), `loom/src/verify/contracts/site.rs`.

## Code map (read at d1f0d20c6)

Read it again at the stage base before the first edit, anchor by symbol, never by line number, and report a name that moved.

- Two routes carry a freeze request. The socket and spool route sends `FreezeCall.tree_digest`, which `request_run` (`commands/stage/contracts/freeze.rs`) computes. The relay route, the one every session uses, ignores that value: `relay_freeze` calls `wait::wait_or_request`, whose `drive` computes `tree_digest(site.checkout)` itself and hands it to the relay closure, and `freeze_payload` sends that.
- `wait.rs`: `drive` and `pending_request_id` each compute `head` and the digest (`knowledge_tree_digest` or `tree_digest`) and compare them with the saved request state through `state_matches`. A call whose digest differs relays a new request, and `submit` then supersedes the running freeze job. With implementers writing in the worktree, the whole-tree digest differs on nearly every call.
- `digest.rs`: `tree_digest`, `head` and their `*_in` forms. The session reads git as the checkout discovers it; the daemon reads it pinned.
- `freeze.rs` (`verify/contracts`): `check_site_changes`, which `request_run` calls with the writer's git. It refuses every changed path outside the contract, harness and scaffold set, and diffs the scaffold strictly.
- `contracts.rs`: `handle_freeze_contracts` refuses a request inside `update_stage` unless `matches_attempt`. `prepare` calls `check_reports`, `locate`, `stage_base`, `check_changes(&site, &stage, &base)`, `read_files`, `check_verified`. `check_changes` repeats the whole-tree filter, the strict scaffold diff, and refuses any FIFO, socket or device node of the worktree. `end_input_wait` ends a stage's `WaitingForInput` when `stage.session` is the freezing writer.
- `changes.rs` `harness_files`: `git ls-files --cached --others --exclude-standard` through `read_only`. The operator's own excludes file applies, and a session and the daemon see different `HOME`s (`digest.rs`, the doc of `DIGEST_ENV`).

## Pinned signatures

```rust
// loom/src/host_verify/digest.rs
/// The digest a freeze request carries: that of the `FreezeBinding` of the stage's contract and harness files as `checkout` holds them.
pub fn freeze_digest(work_dir: &Path, stage_id: &str, checkout: &Path) -> Result<String>;

// loom/src/verify/contracts/freeze.rs, written whole by the main agent
pub(crate) struct FreezeBinding { pub base: String, pub files: BTreeMap<String, String> }   // path relative to the stage's working directory -> sha256
impl FreezeBinding { pub(crate) fn digest(&self) -> Result<String> }

// loom/src/verify/contracts/freeze_site.rs
/// The checks of the writer's files in the worktree; loom's own scaffold edits for them.
pub(crate) fn check_contract_files(site: &ContractSite, repo: &WorktreeGit, base: &str) -> Result<Vec<ScaffoldEdit>>;
/// Each of `files` as a tool may name it: relative to the working directory, relative to the worktree root, absolute.
pub(crate) fn bound_path_forms(site: &ContractSite, files: &[String]) -> Vec<String>;

// loom/src/stage_service/ownership.rs, stage compiled-skeleton
pub(crate) fn matches_any_attempt(stage: &Stage, session_id: &str) -> bool;
```

## Steps

1. `freeze_digest`: load the stage; resolve the checkout and its working directory; `Site { git: WorktreeGit::discovered(checkout), .. }`; `base` from `changes::stage_base`; the files from `stage_service::contracts::read_files`; hash each with `sha256_hex`; `FreezeBinding { base, files }.digest()`. The contracts are the stage record's: a writer's choice changes a test, a runner or a run directory and never a file.
2. `harness_files`: put `-c core.excludesFile=/dev/null` in front of `ls-files` (`changed_names` in `git/changes.rs` shows a `-c` through `read_only`). The session and the daemon then list the same harness files whatever the operator's own excludes file holds; the repository's ignore rules still apply.
3. `wait.rs`: one private helper `fn site_identity(site: &WaitSite<'_>) -> Result<(String, String)>`, the `head` and the digest of a request: for `JobKind::Freeze` the stage base (`changes::stage_base(&WorktreeGit::discovered(site.checkout), site.work_dir)`) and `freeze_digest(site.work_dir, site.stage_id, site.checkout)`; for a knowledge site `head(site.checkout)` and `knowledge_tree_digest`; otherwise `head` and `tree_digest`. `drive` and `pending_request_id` call it and compute neither value themselves. The base and not HEAD, because `state_matches`, `covers` (`submit_coverage.rs`) and `pending_freeze` (`contracts_choices.rs`) compare `head` too: with HEAD a commit of the stage session would make the writer's next call a new request and supersede its running job. The three stay unedited. The heading of a freeze then prints the base. Name the freeze case in the doc of `pending_request_id`. The file has 21 lines of room.
4. `request_run`: `check_contract_files(&site, &repo, &base)?` in place of `check_site_changes`, `digest::freeze_digest` in place of `digest::tree_digest`, and `base` in place of `digest::head` as the request's `head`. Rewrite its doc comment: the request names the stage base and the binding of the writer's files. `FreezeCall.head` says the same.
5. `check_contract_files`: the stage declares contracts; every contract file exists; `stage_scaffold` derives the edits, and a derivation error is a problem. Problems go through `refuse(..)` as `check_site_changes` words them, without the sentence on reverting other changes. Return the edits. It reads no other path of the worktree and never calls `freeze_scaffold`: scaffold targets are shared with the implementers, and the job judges them in its own checkout.
6. `bound_path_forms`: the three forms `written_paths` builds today, sorted and without duplicates, over the given files alone.
7. `contracts.rs`:
   - `handle_freeze_contracts`: `matches_any_attempt` in place of `matches_attempt`. The refusal text stays. The kind check in `admit` stays: only a Contract session may freeze. If `matches_any_attempt` is absent from `ownership.rs`, stop and report.
   - `check_changes` becomes the narrow check: a FIFO, socket or device node is refused when its path is a contract file or a harness match (`is_contract_or_harness`), and a `stage_scaffold` error is refused with today's words. It reads no other path. An implementer may keep a socket in the worktree.
   - Delete `end_input_wait` and its call. The writer's question never parks the stage (decision K5), so a stage in `WaitingForInput` waits for its stage session, and a freeze must leave that wait alone. A freeze is still admitted in that status.
   - Rewrite items 3 and 4 of the module doc and the paragraph on the waiting stage to what the code does.
8. The main agent deletes `check_site_changes`, `check_changes`, `FreezeInputs`, `written_paths` and `declared_paths` from `verify/contracts/freeze.rs` after the wave. Leave none of them called from your files.

## Tests

Every test fails against the wrong implementation named. A test that reads a project has a pytest-shaped and a cargo-shaped fixture (`contract_worktree` and `shell_contract_worktree` in `verify/contracts/test_support.rs`; add the Python files with `write_files`).

`tests_wait_freeze.rs`: a freeze site now needs a stage record, contract files and a base, which `tests_wait::fixture` has not: build the freeze site over `contract_worktree` with a saved stage, and keep `fixture` for the other kinds. Add:

- `a_second_freeze_call_follows_the_request_after_an_edit_elsewhere`: the first call relays; its request's `tree_digest` equals `freeze_digest`; an edit of `src/lib.rs` (and of `app/service.py`) follows; the second call relays nothing and names the same request. The edit is then committed on the stage branch: the third call relays nothing either, and `pending_request_id` still names the request. Rejects the whole-tree digest on the relay route, and HEAD as the request's `head`.
- `a_freeze_call_after_a_contract_edit_is_a_new_request`: an edit of the contract file, and one of a harness file, each make the next call relay again. Rejects a digest that ignores the files.
- `pending_request_id_names_the_state_a_call_would_follow` asserts the opposite of the first for a freeze site: rewrite its last step to an edit of the contract file.

`contracts_tests.rs`:

- `freeze_handler_refuses_changes_outside_contracts_and_harness` becomes `freeze_ignores_changes_outside_contracts_and_harness`: a changed `src/lib.rs` and a changed `app/service.py`; the freeze is taken and the record's paths equal the contract and harness set.
- `freeze_handler_refuses_a_scaffold_edit_beyond_the_declaration` becomes `a_scaffold_file_an_implementer_edited_does_not_refuse_the_freeze`: the same fixture is frozen.
- `freeze_handler_refuses_a_chain_the_diff_accepts_but_the_chain_check_refuses` is deleted: the job judges the chain in its checkout (w3-binding's `a_harness_file_that_breaks_the_module_chain_refuses_the_run`).
- `freeze_handler_refuses_a_planted_fifo` becomes `freeze_handler_refuses_a_fifo_at_a_harness_path`: a FIFO at a path a harness glob matches is refused; one at `src/deep/lib.rs` is not.
- `freeze_handler_ignores_a_repointed_git_file`: the freeze is taken, the record's base is the registered repository's, and the marker of the foreign filter does not exist.
- `freeze_handler_takes_a_waiting_stage_back_to_executing` becomes `a_freeze_leaves_a_waiting_stage_waiting`: the same fixture, `WaitingForInput` with a reason: the freeze is taken, and status and reason are unchanged. Rejects a freeze that ends the stage session's wait.
- `a_freeze_by_the_contract_session_the_stage_names_is_admitted_and_the_stage_session_is_refused`: `admit` calls `session_owns_stage_as`, which sibling stage contract-beside widens to `contract_session`; in your worktree it still accepts `stage.session` alone. So the test has two halves. Through `handle_freeze_contracts`: a stage whose `session` is a Stage session is refused by kind (the `admit` text), one whose `session` is the Contract writer is admitted. Through the small private function you give the closure's check: `stage.session` a Stage session and `unit_record.contract_session` the writer: the writer's id passes, an unrelated and an empty id do not. Rejects a submission check on `stage.session` alone and a dropped kind check. The whole path with a companion writer holds only once both stages have merged; say so in your report.

`changes_tests.rs`: `harness_files_ignore_the_operators_global_excludes`: a repository whose local config sets `core.excludesFile` to a file that names a harness match: the match is listed. A path the repository's `.gitignore` names is not. Rejects a list that depends on who asks.

`freeze_tests.rs`: `freeze_rejects_non_contract_changes` is deleted. `a_function_in_the_created_module_root_is_refused` and `an_edit_beyond_the_declaration_is_refused` become `an_edit_beyond_the_declaration_is_accepted` over both files. `a_chain_the_diff_accepts_but_the_chain_check_refuses_is_refused` is deleted. Add `a_missing_contract_file_is_refused` if no test pins it. `liquidmon_scaffold_passes_freeze_check` calls `check_contract_files`.

`freeze_choices_tests.rs`: its fixture saves the stage record the digest needs; no assertion changes.

`freeze_follow_tests.rs`: its fixture adopts the workspace (`WorkDir::new(&repo_root)`, `adopt_existing`) and saves `contract_stage("s1", "session-1")`, which the digest needs, before the first `wait_or_request`; no assertion changes.

`loom/tests/host_verification_e2e.rs`, `a_contract_that_never_ends_is_stopped_by_the_job_deadline`: the freeze request takes `digest::freeze_digest(&fx.work_dir, STAGE, &fx.worktree)`; with the whole-tree digest the job would end at the request check and never reach its deadline.

## Checks to run

```bash
cd loom
cargo check --lib --tests
cargo test --lib host_verify::wait
cargo test --lib stage_service::contracts::tests
cargo test --lib commands::stage::contracts
cargo test --lib verify::contracts::changes
rustfmt --check --edition 2021 src/host_verify/digest.rs src/host_verify/wait.rs src/host_verify/tests_wait_freeze.rs src/verify/contracts/freeze_site.rs src/verify/contracts/changes.rs src/verify/contracts/changes_tests.rs src/stage_service/contracts.rs src/daemon/server/contracts_tests.rs src/commands/stage/contracts/freeze.rs src/commands/stage/contracts/freeze_tests.rs src/commands/stage/contracts/freeze_choices_tests.rs src/commands/stage/contracts/freeze_follow_tests.rs
```

## Traps

- `JobRecord` and the relay payload get no new field: the binding travels as the digest in the existing `tree_digest` string, 64 lowercase hex characters, which `invalid_binding` in `submit.rs` requires. `pending_freeze` and `covers` keep comparing `head`, which holds the stage base for a freeze, and that string.
- `freeze_digest` in the session and the job's own binding must agree byte for byte: the same path frame, the same hash, the same serialisation. Never build the JSON by hand.
- A trial (`loom check --contracts --replacement`) and a completion keep the whole-tree digest.
- `refusal.rs` and `ownership.rs` belong to stage contract-beside: do not edit them.

## Report back

Files changed; every renamed or deleted test; every test fixture that needed a stage record; any other caller of a freeze's `tree_digest` you found; any name that moved; anything unresolved.

## Frozen files (read-only)

Never edit `loom/tests/contract_freeze_contracts.rs` or anything under `loom/tests/fixtures/contract_freeze/`. Stubs that panic with `replaced by stage contract-freeze` in files you do not own belong to other workers running beside you: a test that fails only on one is reported as not run. Run no git command that writes.
