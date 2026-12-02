# test-suite / C1: crate::test_support and the exact-copy test helpers under src/

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. No git, no `.loom/`. Compile with `cargo check --lib` (see Proof); do not run tests that need a git repository fixture (most of the adjudication, plan_server and context tests do).

## Goal

Test code under `src/` stops writing the same setup by hand. One `#[cfg(test)]` module, `crate::test_support`, owns writing an executable file; one `seed_invocation` for native-worker invocation records, one `frozen_contract_fixture` and one usage `request` replace byte-equal copies. Repository setup is already owned by `crate::test_git` (`TestRepo`, `RepoBuilder`, declared in `src/lib.rs` from `tests/test_support/git_repo.rs`) and stays there: `test_support` gets no `init_repo` and no `stage_fixture`.

## Files owned

- Edit the module root the contract session created for `crate::test_support` (`src/test_support/mod.rs` or `src/test_support.rs`) and the `test_support` declaration it added to `src/lib.rs`. Create `src/native_worker/testkit/seed.rs`; add one `#[path]` declaration for it to `src/lib.rs`.
- Edit `src/status/data/execution_models_native_tests.rs`.
- Adopt in: `src/tokens/**`, `src/commands/usage/**`, `src/commands/status/**`, `src/orchestrator/adjudication/**`, `src/context/**`, `src/plan_server/**`, `src/commands/hook/**`.
- Create `src/commands/usage/sections/test_request.rs`.

## Read only

- `src/test_support/contract_tests.rs` (frozen, already in the tree; contract `write-executable-sets-the-mode`). Never edit it. The contract session also wrote the module root that declares it and the `mod test_support;` line in `src/lib.rs`; those are yours to extend, never to replace.
- `src/lib.rs` lines declaring `test_git`, `test_cache_env`, `test_private_dirs`, `test_stand_in`: the pattern for a `#[cfg(test)] pub(crate) mod`, and for `test_git`, a `#[path]` declaration.
- `src/native_worker/testkit/mod.rs`: its `use` lines show where `NativeManifest` and `NATIVE_DEADLINE_SECS` come from (`crate::native_worker::model`). Do not edit it: five test files each load it with their own `#[path = ".../testkit/mod.rs"] mod testkit;`, and nothing declares `crate::native_worker::testkit`, so a function added there is unused in every copy and fails `cargo clippy -D warnings` in the copies that carry no `dead_code` allowance.
- `tests/test_support/git_repo.rs`: what `TestRepo` already does.

## Start from

`write_executable` replaces the hand-rolled "write then chmod 0o755" sequence. Locate every site with `rg -n 'from_mode\(0o755\)|set_mode\(0o755\)' src/<owned dir>`. Earlier stages of this plan moved files (stage persistence is `src/fs/stage_store/`, signal sections are under `src/orchestrator/signals/format/sections/`); anchor by symbol, not by line.

## Steps

1. The contract session already created the module root of `crate::test_support` (`src/test_support/mod.rs`, or `src/test_support.rs`; find it with `fd -g 'test_support*' src -d 1`), holding only `#[cfg(test)] mod contract_tests;`. Edit that file: add a `//!` doc and `pub(crate) fn write_executable(path: &Path, body: &str)`: write `body` with `std::fs::write`, then set mode `0o755` with `std::fs::set_permissions` and `std::os::unix::fs::PermissionsExt`; both calls panic on failure with a message naming the path. Keep the `contract_tests` declaration; never create a second root file, move the root, or delete that line. `fs::write` closes its descriptor before the chmod; keep that order, because a descriptor held open across a `fork` in another test thread makes a later `exec` fail with ETXTBSY. Do this step first: the frozen contract file calls `write_executable`, and until it exists the library's test build fails for every worker.
2. In `src/lib.rs` the contract session already added a `mod test_support;` line. Make that single line read `#[cfg(test)] pub(crate) mod test_support;`, placed after the `test_stand_in` declaration; add it only if it is absent, and never declare the module twice.
3. Replace these hand-rolled sites with `crate::test_support::write_executable` (a site that also creates the parent directory keeps its `create_dir_all` call):
   - `src/commands/status/web/terminal/tests_upgrade/spawn_failure.rs` (the tmux stand-in)
   - `src/plan_server/pressure/tests.rs` (`fn script`)
   - `src/plan_server/run/abandon/tests.rs` (the `FAKE_LOOM` file)
   - `src/plan_server/run/commit/index_contract_tests.rs` (the `pre-commit` hook)
   - `src/plan_server/run/commit/tests.rs` (`fn hook`)
   - `src/plan_server/run/dashboard/tests.rs` (the fake script written with `format!`)
   Leave every other `0o755` in these directories alone: they unlock directories (`launch_tests.rs`, `context/**`, `adjudication/verdict_hold_tests.rs`), assert a mode, or chmod a file another helper wrote (`plan_server/trace/settle_commit_tests.rs`).
4. Create `src/native_worker/testkit/seed.rs` holding only `pub(crate) fn seed_invocation(work: &Path, stage: &str, started: bool) -> PathBuf`: the body of `fn seed` in `src/tokens/discover_native_tests.rs`, returning the invocation directory that `create_invocation` returns, with `deadline_secs: NATIVE_DEADLINE_SECS` (the three local copies write the literal `1500`; import the constant from `crate::native_worker::model`, as `testkit/mod.rs` does). In `src/lib.rs`, after the `test_support` declaration, add:
   ```rust
   #[cfg(test)]
   #[path = "native_worker/testkit/seed.rs"]
   pub(crate) mod test_native_seed;
   ```
   (a `#[path]` on a module declared in the crate root resolves from `src/`, the way the `test_git` declaration does). `testkit/mod.rs` does not declare `seed`, so the file belongs to this one module only. Delete the local `fn seed(work: &Path, stage: &str, started: bool)` in `src/tokens/discover_native_tests.rs`, `src/status/data/execution_models_native_tests.rs` and `src/commands/usage/forward_join_native_tests.rs`; each file adds `use crate::test_native_seed::seed_invocation;` and its calls become `seed_invocation(..)` (the two callers that ignore the result keep ignoring it). Drop imports the deletions orphan (`NativeManifest`, `create_invocation`, `EventLog`, `Sha256`/`Digest` where nothing else in the file uses them). The other functions named `seed` in `src/host_verify/submit_native_hold_tests.rs`, `src/commands/stage/native_gate_contract_tests.rs` and `src/commands/subagents/render_native_tests.rs` have other signatures and stay.
5. In `src/orchestrator/adjudication/contract_verdict_fixtures.rs` add `pub(super) fn frozen_contract_fixture() -> (TempDir, PathBuf, PathBuf)` holding the body now duplicated in `verdict_hold_contract_tests.rs` and `apply_kinds_tests.rs` (they are byte-equal, 32 lines with their doc comment; it builds the repository, the stage with its frozen contract, and the freeze record). Delete both local copies and import the shared one (`use super::contract_verdict_fixtures::frozen_contract_fixture;`), adding to `contract_verdict_fixtures.rs` the imports the body needs: `make_stage` and `write_stage` from `super::tests`, `WorkDir`, `Stage`, `FreezeRecord`, `FrozenFile`, `FrozenContract`, `contract_store` (take each path from the `use` lines of `verdict_hold_contract_tests.rs`), `sha256_hex`, `Utc` and `TempDir`. Its other dependencies (`contract_worktree`, `contract`, `red_reports`, `CONTRACT_FILE`, `CONTRACT_CONTENT`) come from `crate::verify::contracts::test_support`. Drop imports the two deleted copies orphan.
6. Create `src/commands/usage/sections/test_request.rs` with `pub(crate) fn request(model: &str, resident_input: u64) -> Request`, the body now in `rewrites_tests.rs`, `totals_tests.rs` and `windows_tests.rs` of the same directory (equal). Declare it `#[cfg(test)] mod test_request;` in `src/commands/usage/sections/mod.rs` (this file is not a contract file, so the line is yours). Delete the three copies, import the shared one. The one-argument `fn request(model: &str)` in `agents_tests.rs` and `by_model_tests.rs` is a different body and stays.

## Traps

- Not adopted, on purpose: the other roughly twenty hand-rolled write-then-chmod sites outside the six listed in step 3 (`orchestrator/terminal/tmux/tests_history.rs`, `process/sandbox_probe_contract_tests.rs`, `sandbox/config/preflight/tests*.rs`, `commands/self_update/tests.rs`, `commands/stage/commit/tests.rs`, `host_verify/tests_*`, `orchestrator/core/*_tests.rs`, `orchestrator/terminal/launch/tests_*` and others); `init_repo` (about 24 local copies already wrap `TestRepo::builder()` with different seeds and identities, so none is a copy), local `fn stage` and `fn make_stage` (their `Stage` literals differ field by field), the `seed(lock_path, ..)` pair in `src/commands/hook/reconcile_graph/` (no shared test module there), and every `0o755` site outside the six files of step 3. Do not widen the module to chase them.
- `tests/test_git_guard_contracts.rs` scans test code under `src/` for `user.email`, local git runner functions and `GIT_CONFIG_NOSYSTEM`. The new module contains none.
- A helper nothing calls fails `cargo clippy -D warnings` (dead code in a library crate). `write_executable` is called by the contract and by the six sites; check each helper you add has callers.
- `execution_models_native_tests.rs` is under `src/status/data/`, not `src/commands/status/`.

## Done when

- Contract `write-executable-sets-the-mode` (`test_support::contract_tests::write_executable_sets_the_mode`) compiles and passes.
- `rg -n -F 'fn seed(work: &Path, stage: &str, started: bool)' src` finds nothing; `rg -n -F 'fn frozen_contract_fixture' src` and `rg -n -F 'fn request(model: &str, resident_input' src` each find one definition.
- `cargo check --lib` is clean and `cargo fmt --check` passes on your files.

## Proof

```bash
cargo check --lib
```

`cargo check --all-targets` and the test filters fail to build until the C2 unit has created `crate::codex::limits` (errors naming `limits` in `src/codex/limits_contract_tests.rs` are that unit's and are not yours). Run `cargo check --all-targets` again before you report and name any error that is not about `limits`. The main agent runs `cargo test --lib test_support::` and the adopting modules after the wave.
