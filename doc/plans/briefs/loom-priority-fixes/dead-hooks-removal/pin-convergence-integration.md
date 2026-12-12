# Brief: pin-convergence-integration

Stage `dead-hooks-removal` of `doc/plans/PLAN-loom-priority-fixes.md`. Phase 2: you start after the main agent compiled the library with the registry, idle-stop and context-removal rows done and after `shell-hooks` and the four `trigger-purge-N` units returned (you run the new `skill-trigger.sh` and read the purged skills), in parallel with the sibling row `pin-convergence`, which owns the unit-test files. Read `doc/plans/briefs/loom-priority-fixes/dead-hooks-removal/stage.md` (the "Planned edits of pinned tests" table, rows for the integration tests, the `hooks_skill_*` files and `phantom_merge/support.rs`) first. You are a `loom-software-engineer`: integration tests that install into isolated HOME directories converge only by running them, and you also fix whatever the Codex rows left red in your files.

## Files you own (write)

`loom/tests/integration/mod.rs`, `loom/tests/integration/home_isolation.rs`, `loom/tests/integration/hooks_skill_trigger.rs`, `loom/tests/integration/hooks_skill_trigger_codex.rs`, `loom/tests/integration/hooks_skill_trigger_evidence.rs`, `loom/tests/integration/hooks_skill_trigger_fixture.rs`, `loom/tests/integration/hooks_skill_project.rs`, `loom/tests/phantom_merge/support.rs`, and delete `loom/tests/integration/hooks_commit_guard.rs`.

Owner decision you must respect: the skills mechanism stays whole. `hooks_skill_trigger_reach.rs` and `binary_spawn_guard.rs` stay untouched and must keep passing; the other `hooks_skill_*` files change only as the table says, because `loom-hooks/skill-trigger.sh` no longer qualifies a skill on a single word and prints one line per skill with its path.

## Read-only

The frozen contracts `loom/tests/dead_hooks_install_contracts.rs`, `loom/tests/idle_stop_writer_contracts.rs`, `loom/tests/removed_commands_contracts.rs`, `loom/tests/skill_trigger_precision_contracts.rs` (never edit; if one fails, the production code is wrong: fix it only in files you own, otherwise report), all production files (`loom-hooks/skill-trigger.sh` and every `skills/` file included), `loom/tests/integration/*` files not listed above, `loom/maintainability-baseline.txt` (never edit by hand).

## Interfaces pinned

- The installed hook set is `LOOM_HOOKS`; `loom-relay-stop.sh` is the Stop script that replaces `commit-guard.sh` in both the Claude and the Codex hooks directories.
- `loom-relay-stop.sh` is asserted by its content: `/_relay_kinds.sh` and `hook idle-stop` appear in its text (verify against the file before asserting).
- `_common.sh`, `_containment.sh` and `_stage_lookup.sh` remain installed and keep their assertions.

## Edits (the table in stage.md gives each; summary)

- `home_isolation.rs`: the installed `commit-guard.sh` under both homes becomes `loom-relay-stop.sh`; the assertions on `LOOM WORKTREE COMPLETION CHECKLIST`, `loom_current_worktree`, `loom_find_stage_file`, `loom_stage_status` are replaced by assertions on `/_relay_kinds.sh` and `hook idle-stop`; the `_common.sh`, `_containment.sh`, `_stage_lookup.sh` assertions stay.
- `phantom_merge/support.rs`: `assert_hooks_installed_under` and its doc name `loom-relay-stop.sh` instead of `commit-guard.sh`.
- `mod.rs`: delete the `pub mod hooks_commit_guard;` line.
- Delete `hooks_commit_guard.rs`.
- Skill-trigger pins (the table in `stage.md` holds the exact rows; read the new hook `loom-hooks/skill-trigger.sh` and `loom/tests/skill_trigger_precision_contracts.rs` first). A single word scores 1 whatever it matches; a skill qualifies on a phrase, two independent single-word hits, or one name-matching hit beside its own repository marker; each qualifying skill is one line `  - <skill> (matched: ...) -- "<installed SKILL.md path>"` under the unchanged header, the same for Claude and `--codex`, with no `in full`, no `if the task touches`, no loader line and no `All catalogued matches` line.
  - `hooks_skill_trigger_fixture.rs`: the fake index gains the second keys `jsx` (loom-react), `dockerfile` (loom-docker) and `beta0`..`beta9` (loom-alpha0..9).
  - `hooks_skill_trigger.rs`: `every_qualifying_skill_is_listed` (prompt `build a react jsx form in typescript and ship it in docker dockerfile`, order docker, react, typescript, one path line each, no combined line; rename it), `ranking_is_deterministic_across_hash_seeds` (same prompt), `loader_line_dropped_when_domain_skills_qualify` (becomes `no_loader_line_in_any_output`), `single_catalogued_match_has_no_combined_line` (prompt `docker dockerfile`), `core_skill_is_never_in_combined_args` (prompt `plan a writer app for react jsx in typescript`; the core line names the `skills/` path, the others the catalog path), `cap_limits_flood` (prompt with `alpha{i} beta{i}` pairs, five lines, no combined line).
  - `hooks_skill_trigger_codex.rs`: `codex_keeps_prefix_only_refactor_match_conditional` becomes a silence test, `codex_exact_skill_name_reads_in_full` becomes the golang name hit plus its own marker naming the path, `codex_keeps_generic_keyword_collisions_conditional` asserts a plain path line; the other two are unchanged.
  - `hooks_skill_trigger_evidence.rs`: the prompt `docker` becomes `docker dockerfile` in `header_is_pinned_and_never_directive` and `repeated_prompt_in_same_session_is_silent_second_time`; the pinned header text and every other test stay. The two real-`loom-golang` tests run as regression: if the Go prompt that must qualify stops doing so, add one more real `loom-golang` keyword to that prompt (read the skill's triggers; never edit the skill).
  - `hooks_skill_project.rs`: `codex_rendering_says_read_in_full_only_for_keyword_matches` becomes `codex_rendering_names_the_path_for_every_match`; `at_most_five_suggestions_are_rendered` gains `beta{i}` keys and prompt words; the others are expected to pass unchanged (if `codex_uses_its_own_catalog_without_a_claude_installation` goes silent, add the key `cargo` for `loom-rust` and use the prompt `rust cargo`).

## Patterns

- HOME-isolated installs run in a tempdir; the test sets HOME to that directory. Never read or write the real HOME.
- The fake-index tests in `hooks_skill_trigger*.rs` use `FakeHome` and `run_hook`; extend the fixture, do not add a second one.
- The `hooks_` filter selects the remaining hook tests by name; if it matches zero tests, report it.

## Traps

- Do not loosen an assertion to make it pass; a failing assertion means the production code or the contract is wrong, so report it with path:line and the owning row. The pins listed above are the exception: they pinned the old output and are rewritten to the new one, with the same strictness (the new assertions name the path and forbid the old wording).
- Do not edit `loom/tests/dead_hooks_install_contracts.rs`, `loom/tests/idle_stop_writer_contracts.rs`, `loom/tests/removed_commands_contracts.rs` or `loom/tests/skill_trigger_precision_contracts.rs`.

## Check commands (scoped; never the whole suite; never `cargo build &&` prefixes)

```bash
cargo test --manifest-path loom/Cargo.toml --test integration -- home_isolation hooks_ binary_spawn_guard
cargo test --manifest-path loom/Cargo.toml --test phantom_merge
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

Redirect each long output to `${TMPDIR:-/tmp}/<step>.log`, then read the failures with `rg -n -m 20 'FAILED|panicked|error\[' <log>`.

## Rules you must follow

Never run git; never edit `.loom/`; no `#[allow]`; test functions under 50 lines; no attribution; tests independent of the host's layout (tempdirs, no real HOME).

## Report

Files changed, each command's result, failures that belong to production files (path:line and the owning row).
