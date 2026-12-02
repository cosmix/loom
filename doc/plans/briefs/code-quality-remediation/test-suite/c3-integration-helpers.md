# test-suite / C3: integration-test helpers and the guidance-gate ledger seed

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first. No git, no `.loom/`. Compile with `cargo check --lib` and run `cargo test --test guidance_gate_contracts` (the integration crate builds against the library without its test configuration). `cargo check --all-targets` fails until the C1 and C2 units have added the pieces their frozen contract files read (errors naming `write_executable` in `src/test_support/contract_tests.rs` or `limits` in `src/codex/limits_contract_tests.rs` are theirs); run it again before you report and name any other error. `guidance_gate_contracts` spawns only `bash`, `rg` and `jq` (no git, tmux, network or confined child), so you may run it.

## Goal

`tests/guidance_gate_contracts.rs` stops spawning `loom-hooks/post-tool-use.sh` 314 times: it seeds the advisory ledger the hook reads and spawns it a handful of times. The integration crates under `tests/` share one `write_executable` and one `minimal_valid_plan` instead of nine and two private copies.

## Files owned

`tests/**`. In practice: `tests/test_support/mod.rs`, `tests/guidance_gate_contracts.rs`, `tests/integration/helpers.rs`, `tests/integration/plan_verify.rs`, `tests/integration/update_notice.rs`, `tests/codex_evidence/assertions.rs`, and the adopters of step 4: the eight files it lists plus `tests/integration/hooks_poll_guard_read_forms.rs`.

## Read only

- `loom-hooks/post-tool-use.sh` (`_loom_main_edit_advisory`) and `loom-hooks/_read_ledger.sh` (`_loom_ledger_append`, `_loom_ledger_cap`, `_loom_polls_count`, `_LOOM_LEDGER_MAX_ROWS=300`), `loom-hooks/_read_discipline.sh` (`_loom_ledger_file`).
- `src/lib.rs`: the library's `#[cfg(test)]` modules (`test_git`, `test_support`) are not reachable from a crate under `tests/`. Each `tests/*.rs` file is its own crate and shares helpers with `#[path = "test_support/mod.rs"] mod test_support;`; the `integration` target (`tests/integration/mod.rs`) reaches it as `super::helpers::test_support`, other directories as `crate::test_support` or `crate::helpers::test_support`. That is the one shared location for integration helpers; do not add another.

## Steps

1. `tests/test_support/mod.rs`: add `pub fn write_executable(path: &Path, body: &str)`: `std::fs::write` then `set_permissions` with mode `0o755`, panicking with the path in the message on either failure. Its doc comment says it has the same behaviour as the library's `crate::test_support::write_executable`, which a crate under `tests/` cannot import. The file already has `#![allow(dead_code)]`.
2. `tests/guidance_gate_contracts.rs`: the hook writes the main session's edit rows to `<work>/hooks/mainedits/<session>/main.tsv` (here `root.join("work/hooks/mainedits/s-main/main.tsv")`) as tab-separated rows `edit<TAB><path><TAB><lines><TAB><timestamp>`, then a row `warned<TAB><timestamp>` once the limit is passed; after a `warned` row exists the hook returns before appending anything (so the ledger never grows past it and never rotates it away). Replace `EDITS_PAST_LEDGER_CAP` and the 305-iteration loop in `repeated_edits_stay_silent` with a seeded check:
   - keep the four real hook runs of `scenario_main` (a.rs, b.rs, c.rs warns, d.rs silent), which produce the ledger;
   - in `repeated_edits_stay_silent`, overwrite that ledger file with a `warned` row followed by 299 `edit` rows (`edit<TAB><src path><TAB>1<TAB>2026-01-01T00:00:00.000Z`): a ledger at the 300-row cap;
   - read its bytes, run the hook once with the one-line `e.rs` edit payload and call `assert_silent` on it; `assert_eq!` the file's bytes to those read before (an append would push the ledger over the cap and the cap would trim the `warned` row first); run the hook once more and `assert_silent` again.
   Keep the function name, every existing `assert!`/`assert_eq!` statement and `assert_silent`/`advisory` as written: the integrity gate tracks assertion statements and this edit must lose none. The new `assert_eq!` is an addition. No mention of `EDITS_PAST_LEDGER_CAP` remains in `tests/`, comments included. In `Fixture::new` replace the `fs::write` plus `set_permissions` of the `bin/loom` stub with `test_support::write_executable` (add the `#[path]` module) and remove the imports this orphans (`PermissionsExt`).
3. `tests/integration/helpers.rs`: add `pub fn minimal_valid_plan(name: &str) -> String` with the body that `tests/integration/plan_verify.rs` and `tests/integration/update_notice.rs` each define (equal, 22 lines). Delete both copies; import it with `use super::helpers::{loom_cmd, minimal_valid_plan};`.
4. Replace the private "write file, chmod 0o755" helpers with `test_support::write_executable`, deleting each local definition and updating its call sites (the names differ: locate with `rg -n 'fn (write_exec|write_executable|executable)\b' tests`):
   - `tests/integration/hooks_poll_guard.rs`, `hooks_subagent_verify_guard.rs`, `hooks_read_guard.rs` (`write_exec`; reach it as `super::helpers::test_support::write_executable`)
   - `tests/ledger_hook_contracts.rs` (`write_exec`; the file already declares `mod test_support`)
   - `tests/daemon_owned_commits_contracts.rs` (`write_executable`; already declares `mod test_support`)
   - `tests/hook_false_positive_contracts/support.rs` (`pub fn write_exec`; `crate::test_support` is imported there; update the sibling files that call it)
   - `tests/reviewer_brief_guard_contracts.rs` (`executable`; reach it as `helpers::test_support::write_executable`)
   - `tests/gate_dedup_contracts/support.rs` (`write_exec`; reach it as `crate::helpers::test_support::write_executable`)
   - `tests/integration/hooks_poll_guard_read_forms.rs` calls `write_exec` through `use super::*` from `hooks_poll_guard.rs`: when step 4 deletes the definition there, its calls (`write_exec(` twice) become `write_executable(`, resolved through the `use` line you add to `hooks_poll_guard.rs`; check the other `hooks_poll_guard_*.rs` files for the same use with `rg -n 'write_exec\b' tests/integration`.
   Earlier stages of this plan ported the Bash guards to Rust and rewrote several `hooks_*` tests; a file that no longer defines its helper is skipped, and the report says so.
5. `tests/codex_evidence/assertions.rs`, `assert_status_args`: the expected `--timeout-ms` value `"1500000"` becomes `loom::codex::limits::UNIT_DEADLINE_MS.to_string()` (a sibling unit creates `pub mod limits` with `pub const UNIT_DEADLINE_MS: u64` in `src/codex/limits.rs`; this name is pinned). Bind the string to a `let` and compare against `deadline.as_str()`. The `1500000` inside the JavaScript text of `tests/codex_evidence/fake_companion.rs` is the fake's reply data and stays.

## Traps

- Not adopted: `resolved` in `tests/retrieval_delivery_contracts.rs` and `tests/binding_resolver_contracts.rs` (equal, 19 lines, but two separate crates with no shared module; sharing needs a new module for a saving the size of the module), `write_executable` in `tests/codex_evidence/fixture_support.rs` (returns `Result`), `write_exec` in `tests/integration/hooks_skill_trigger_fixture.rs` (also creates the parent directory), `write_exec` in `tests/worker_evidence/setup.rs` (the crate has no `test_support` module), and the Python spawns (the hook they test is itself Python).
- `tests/test_git_guard_contracts.rs` scans every line under `tests/` for `user.email`, local git runner functions and `GIT_CONFIG_NOSYSTEM`. The new code has none.
- `post-tool-use.sh` is not among the guards moved to Rust, so the test still runs the shell hook; it needs `bash`, `rg` and `jq` on `PATH`.
- Do not seed through a code path other than writing the file: the point is to avoid the 300-row fill, not to bypass the hook's own check of the `warned` row.

## Done when

- `cargo test --test guidance_gate_contracts` passes and spawns the hook 11 times: four in `scenario_main`, two in `repeated_edits_stay_silent`, one for `s-lines`, three for `s-sub`, one for `s-out`.
- `rg -n 'EDITS_PAST_LEDGER_CAP' tests` finds nothing; `rg -n 'fn minimal_valid_plan' tests` finds one definition.
- `cargo check --lib` is clean, and `cargo check --all-targets` shows no error of yours.

## Proof

```bash
cargo check --lib
cargo test --test guidance_gate_contracts
```

Step 5 imports `loom::codex::limits`, which the C2 unit creates as its first step; if the import is still unresolved when you finish, report it and do not create the module.
