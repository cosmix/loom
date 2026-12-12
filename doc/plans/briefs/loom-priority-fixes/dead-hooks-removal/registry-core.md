# Brief: registry-core

Stage `dead-hooks-removal` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/stage.md` (Design items 1-4 and the INVARIANTS line) first. You edit the hook registration tables, the constants, the install prune and the session event enum, and delete two hook scripts. Codex terra: every decision is settled below.

## Rules you must follow (quoted; you open no other instruction file)

- Never run git (no add, commit, stash, checkout). Never touch `.loom/`. Edit only the files you own.
- No placeholders, stubs, TODO markers, `#[allow(...)]`, or commented-out code. No attribution to any tool or assistant in code or comments.
- Production files stay under 400 lines, functions under 50 lines. Comments explain non-obvious constraints only.
- Use `rg` for text search, never `grep`; never `sed`/`awk` to edit.
- Time limit 1500 s. Compile with `cargo check --manifest-path loom/Cargo.toml --lib` only. Do not run the test suite: other workers edit the tests; `--lib` test targets will not compile until they finish.

## Files you own (write)

`loom/src/fs/permissions/hooks/config.rs`, `loom/src/fs/permissions/hooks.rs`, `loom/src/fs/permissions/codex_hooks.rs`, `loom/src/fs/permissions/constants.rs`, `loom/src/fs/permissions/settings.rs` (module doc only), `loom/src/hooks/config.rs`, `loom/src/hooks/mod.rs` (doc only), and delete `loom-hooks/commit-guard.sh`, `loom-hooks/learning-validator.sh`.

Owner decision you must respect: the skills mechanism stays whole. `skill-trigger.sh`, `_skill_tokens.py`, `_bounded_input.py`, their constants, their `LOOM_HOOKS` rows and their Claude and Codex `UserPromptSubmit` registrations stay exactly as they are.

## Read-only

`loom/src/fs/permissions/hooks/ownership.rs` (ownership is by path prefix: `is_owned`, `remove_owned`; do NOT edit), `drift.rs`, every `*_tests.rs` and `tests/` file (other rows own them), `loom/src/orchestrator/terminal/launch/session_settings/contents.rs` (capsule table; not edited by this stage).

## Interfaces pinned

- `pub const RETIRED_HOOK_ASSETS: &[&str] = &["commit-guard.sh", "learning-validator.sh"];` in `constants.rs`, with a doc comment: names loom once installed in the hooks directory and no longer ships; add a name when a script or data file leaves `LOOM_HOOKS`; drop a name after one release in which no supported install can still hold it.
- `fn prune_retired_assets(hooks_dir: &Path) -> Result<()>` (private) in `hooks.rs`, called at the end of `install_loom_hooks_to`. For each name: `std::fs::symlink_metadata(dir.join(name))`; a regular file or a symlink is removed with `remove_file` (the link, never its target); a directory, a missing name (NotFound) and any other file kind are left; any other I/O error is returned with `.with_context` naming the path. `install_loom_hooks_to` still returns the count of shipped scripts written, unchanged.
- `HookEvent` loses the `Stop` variant everywhere in `loom/src/hooks/config.rs` (enum, `Display`, `script_name` mapping to `learning-validator.sh`, `all()`), leaving 7 events. `hooks/events.rs` and the other writers stay.
- `build_with` in `hooks/config.rs` (fs/permissions): `Stop` holds only `loom-relay-stop.sh`; `UserPromptSubmit` is unchanged (`skill-trigger.sh`, `user-prompt-context.sh`). `PRE_TOOL_HOOKS` is untouched (42 rows).
- `codex_hooks.rs`: `desired_hooks` keeps `BASH_HOOKS` (7) and both `apply_patch` PreToolUse handlers; the `UserPromptSubmit` rule keeps its two handlers (`skill-trigger.sh --codex`, `user-prompt-context.sh`); the `PostToolUse` entry is deleted. In `merge_hooks`, an event key whose array this merge emptied (an owned rule was removed, nothing was added, nothing the user wrote remains) is removed from `hooks`; a user-written empty array and any user rule are never touched, and an event with a user rule keeps its key.
- `constants.rs`: delete `HOOK_COMMIT_GUARD`, `HOOK_LEARNING_VALIDATOR` and their `LOOM_HOOKS` rows; rewrite the `HOOK_STAGE_TERMINAL_GUARD` doc comment that calls `commit-guard.sh` advisory so it names `loom-relay-stop.sh`. Keep every other constant (`HOOK_SKILL_TRIGGER`, `HOOK_SKILL_TOKENS`, `HOOK_BOUNDED_INPUT`, `HOOK_READ_*`, `HOOK_NO_PREEXISTING_FAILURES`, `HOOK_READ_GUARD`, `HOOK_LOOM_RELAY_STOP`, `HOOK_COMMON`, ...).
- `settings.rs` module doc: the example global hook `commit-guard.sh` becomes `loom-relay-stop.sh`.
- `hooks/mod.rs` line 16 doc mentioning `Stop`: reword to a remaining event (`SessionEnd`).

## Steps

1. Edit `constants.rs`, then `hooks/config.rs` and `codex_hooks.rs` for the tables, then `hooks.rs` for the prune, then `loom/src/hooks/config.rs`.
2. `rg -n 'HOOK_COMMIT_GUARD|HOOK_LEARNING_VALIDATOR|HookEvent::Stop' loom/src --glob '!*test*'` must return nothing from files you own; a hit in a file you do not own is reported, not edited.
3. Delete the two scripts with `rm`.
4. `cargo check --manifest-path loom/Cargo.toml --lib`. Hits in test files belong to the pin-convergence rows: report them, do not fix.

## Traps

- A name of `LOOM_HOOKS` must never reach `RETIRED_HOOK_ASSETS` (a unit test of the pin row asserts it).
- Ownership of retired registrations needs no new code: do not add a retired-name list to `ownership.rs`.
- Do not change the returned install count or the install ordering of shipped scripts.
- Keep `merge_hooks` idempotent: installing twice writes identical bytes.

## Report

Files changed, the check command's result (exit code plus any error that belongs to another row, with file:line), and anything in your files you could not settle.
