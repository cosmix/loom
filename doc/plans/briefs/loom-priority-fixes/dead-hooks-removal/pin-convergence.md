# Brief: pin-convergence

Stage `dead-hooks-removal` of `doc/plans/PLAN-loom-priority-fixes.md`. Phase 2: you start after the main agent compiled the library with the registry, idle-stop and context-removal rows done. Read `doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/stage.md` (the "Planned edits of pinned tests" table is your task list, with the final counts) first. You are a `loom-software-engineer`: counts and fixtures converge only by running them, and you also fix whatever the Codex rows left red in your files. The integration test files and `loom/tests/phantom_merge/support.rs` belong to the sibling row `pin-convergence-integration`, which runs in parallel with you; do not touch them.

## Files you own (write)

`loom/src/fs/permissions/hooks/registration_tests.rs`, `loom/src/fs/permissions/codex_hooks_tests.rs`, `loom/src/fs/permissions/tests/hooks_tests.rs`, `loom/src/fs/permissions/tests/settings_tests.rs`, `loom/src/fs/permissions/tests/install_tests.rs`, `loom/src/fs/permissions/drift/tests.rs`, `loom/src/hooks/tests.rs`, `loom/src/fs/append_contract_tests.rs`, `loom/src/orchestrator/signals/tests_commit_timing.rs`, `loom/src/orchestrator/terminal/launch/tests_capsule_contents.rs`, `loom/src/sandbox/config/preflight/tests_hook_registrations.rs`, `loom/src/sandbox/config/preflight/tests_hook_arguments.rs`, `loom/src/assets/tests.rs`.

Owner decision you must respect: the skills mechanism stays whole. Every test of `skill-trigger.sh`, the keyword index, `loom skill-index`, `loom hook project-types` and the Python interpreter wrapping stays as it is and must keep passing.

## Read-only

The frozen contracts `loom/tests/dead_hooks_install_contracts.rs`, `loom/tests/idle_stop_writer_contracts.rs`, `loom/tests/removed_commands_contracts.rs` (never edit; if one fails, the production code is wrong: fix it only in files you own, otherwise report), all production files, `loom/maintainability-baseline.txt` (never edit by hand; if `--test maintainability` names a stale row, report it).

## Edits (the table in stage.md gives each; summary)

- `hooks_tests.rs`: Stop 2 to 1 (`loom-relay-stop.sh`); the 8-events test becomes 7 (rename). UserPromptSubmit (2, `skill-trigger.sh` first), the polluted `UserPromptSubmit` fixture and `pre_tool.len() == 42` are unchanged.
- `codex_hooks_tests.rs`: `PostToolUse` key absent after install; `codex_prompt_registers_skill_detection_with_native_rendering` is unchanged; add two tests: a root holding the owned `^apply_patch$` `post` rule loses the key; a root also holding a user `PostToolUse` handler keeps the key with that rule only. `expected_bash_handlers` (7) and the PreToolUse counts do not change.
- `registration_tests.rs`: `a_hooks_dir_with_shell_metacharacters_registers_one_runnable_word_once` writes and expects `loom-relay-stop.sh`; add a test that `commit-guard.sh` and `learning-validator.sh` registered under `Stop` of a settings map are removed by `configure_loom_hooks_with_dir` while a foreign handler and the `skill-trigger.sh` registration under `UserPromptSubmit` stay.
- `settings_tests.rs` (~156-158): Stop `len` 1 and the comment. `install_tests.rs`: `HOOK_COMMIT_GUARD` becomes `HOOK_LOOM_RELAY_STOP` with strings that file holds (read it first).
- `drift/tests.rs`: remove the pushed `learning-validator.sh` Stop entry from the worktree-hooks test; add a test that a registration of `<dir>/commit-guard.sh` yields exactly one `obsolete` entry; `missing.len() == 11` stays.
- `hooks/tests.rs` and `append_contract_tests.rs`: `HookEvent::Stop` becomes `HookEvent::SessionEnd`; drop `learning-validator.sh` from the script list string.
- `tests_commit_timing.rs`: delete `COMMIT_GUARD_HOOK` and its `surfaces` row.
- `tests_capsule_contents.rs`: remove the `("Stop", "learning-validator.sh")` row (about line 239); the `python_hooks` fields stay.
- `tests_hook_registrations.rs` `a_loom_hook_registration_resolving_inside_the_repository_is_refused` and `tests_hook_arguments.rs` `a_quoted_literal_path_with_pattern_characters_is_a_path`: the sample script `commit-guard.sh` becomes `loom-relay-stop.sh` (still in `LOOM_HOOKS`); no other edit.
- `assets/tests.rs` `hooks_and_managed_documents_have_expected_form`: `assert!(codex_hooks["hooks"]["PostToolUse"].is_array())` becomes an assertion that the key is absent; the `skill-keywords.json` assertion stays.

## Check commands (scoped; never the whole suite; never `cargo build &&` prefixes)

```bash
cargo test --manifest-path loom/Cargo.toml --lib -- fs::permissions:: hooks::tests fs::append_contract_tests orchestrator::signals:: commands::hook:: sandbox::config::preflight:: orchestrator::terminal::launch:: skills:: assets:: cli::
cargo test --manifest-path loom/Cargo.toml --bin loom
cargo test --manifest-path loom/Cargo.toml --test dead_hooks_install_contracts --test idle_stop_writer_contracts --test removed_commands_contracts --test hook_payload_guard_contracts
cargo test --manifest-path loom/Cargo.toml --test maintainability
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

Redirect each long output to `${TMPDIR:-/tmp}/<step>.log`, then read the failures with `rg -n -m 20 'FAILED|panicked|error\[' <log>`.

## Rules you must follow

Never run git; never edit `.loom/`; no `#[allow]`; test functions under 50 lines; no attribution; tests independent of the host's layout (tempdirs, no real HOME); a failing test is fixed in the production file's owner row by reporting it, not by loosening the assertion.

## Report

Files changed, each command's result, failures that belong to production files (path:line and the owning row).
