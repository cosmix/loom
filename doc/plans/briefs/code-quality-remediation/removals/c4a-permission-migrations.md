# removals / C4a: permission, trust and hook-ownership migrations (codex unit)

Tier: codex gpt-6.2-sol, effort high. Wave 2. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

Run no git, never touch `.loom/`, run no test that needs a git fixture, tmux, network or a confined child. Leave 10% under the size limits. Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`; errors in files you do not own come from a wave-mate. The `.work` unit deletes the one call and import of `migrate_legacy_trust` in `commands/init/execute.rs` (step 3 makes them dangling) and edits `fs/permissions/{state_root,constants,approved}.rs`; you do not touch those.

## Goal

Code that only repairs or tolerates settings an older loom wrote is deleted: inert `Write(.work/**)` and handoff `Edit` grants in `.claude/settings.json`, the top-level `~/.claude/hooks/` ownership fallback, and the `trustedDirectories` cleanup.

## Files owned

- `loom/src/fs/permissions/write_rules.rs`, `loom/src/fs/permissions/tests/write_rules_tests.rs`
- `loom/src/fs/permissions/settings/merge.rs`, `loom/src/fs/permissions/settings/tests.rs`, `loom/src/fs/permissions/settings/tests/hook_detection.rs`
- `loom/src/fs/permissions/trust.rs`, `loom/src/fs/permissions/trust_tests.rs`, `loom/src/fs/permissions/mod.rs`
- `loom/src/fs/permissions/hooks/ownership.rs`, `loom/src/fs/permissions/hooks/registration_tests.rs`

## Read only

`write_rules.rs` keeps `strip_write_rule`, `is_inert_write_permission`, `migrate_inert_write_denies` and the function after it (they rewrite carried-forward denies of current settings files and stay; rename nothing). `loom/src/fs/permissions/state_root.rs` keeps `is_loom_written_read_deny` and `prune_loom_read_denies`. `loom/src/verify/transitions/persistence.rs` `save_stage` alias: leave it and its callers alone.

## Steps

1. Inert write grants. In `write_rules.rs` delete `is_legacy_loom_work_write_allow`, `is_removed_handoff_edit_grant` and `prune_legacy_permission_grants` with their docs. `strip_write_rule` stays (`migrate_inert_write_denies` uses it). Rewrite the module doc (lines 1-8) so it describes only the enforceable `Edit(path)` spelling and the migration of inherited denies; drop "pruning the inert grants loom used to emit". In `settings/merge.rs` drop the import (line 8) and start `removed_permissions` at `0` (line 34); the removal of the home-expanded forwarding-wrapper entry below it (`removed_permissions += before - allow_arr.len()`) stays, and so does the `(added, removed)` return shape that `settings.rs:236-266` reads. In `tests/write_rules_tests.rs` delete `test_ensure_loom_permissions_prunes_legacy_work_write_grants` and `test_ensure_loom_permissions_removes_a_handoff_edit_grant`, with any helper or import only they used.
2. Top-level hook ownership. In `hooks/ownership.rs` delete `LEGACY_TOP_LEVEL_HOOKS` (line 11), `home_old` and the `legacy` block of `is_owned` (lines 59-69); `is_owned` returns the result of the first `.any(...)` directly. Fix the module and function docs so they say only `~/.claude/hooks/loom/` (all spellings: `~`, `$HOME`, expanded home) and the installed directory are loom's. In `hooks/registration_tests.rs` rewrite `only_the_scripts_loom_once_installed_at_top_level_are_legacy_owned` (line 178) as `a_script_directly_under_claude_hooks_is_the_users`: drop its first loop and add `commit-guard.sh`, `ask-user-pre.sh` and `ask-user-post.sh` to the list of names in the second loop, which asserts `!is_loom_hook_in(..)` for each; fix its doc comment. In `reconciliation_keeps_a_users_script_named_like_a_shipped_hook` and `reconciliation_preserves_user_handlers_and_distinct_registrations` (lines 205-295) the handler `~/.claude/hooks/commit-guard.sh` is now a user's own script: assert that it survives instead of asserting it is removed.
3. `fs/permissions/settings/tests.rs`, test `project_user_hooks_survive_initialization` (line 256): the project settings hold `/custom/check.sh` and `~/.claude/hooks/commit-guard.sh`; after step 2 both survive, so the final assertion expects `json!([{"command":"/custom/check.sh"}, {"command":"~/.claude/hooks/commit-guard.sh"}])`. Rename the test to `project_user_hooks_are_not_touched_by_initialization`. In `test_ensure_loom_permissions_drops_prompting_read_denies` (line 120) delete the two input entries that spell `.work` (`Read(//home/you/src/app/.work/admin.token)` and `Read(//home/you/src/*/.work/user.token)`): the `.work` unit stops recognising `.work` as a loom-written state-root spelling, and the expected result `vec!["Read(secrets/**)"]` is unchanged. In `fs/permissions/settings/tests/hook_detection.rs`, test `test_settings_json_has_hooks`: its last case writes the handler `~/.claude/hooks/commit-guard.sh` and asserts `settings_json_has_hooks(repo_root)` is true; that path is a user's own script after step 2, so change the handler to `~/.claude/hooks/loom/commit-guard.sh` (still owned, so the assertion stays true) and add one more case with the top-level `~/.claude/hooks/commit-guard.sh` that asserts `!settings_json_has_hooks(repo_root)`.
4. Trust cleanup. Delete `migrate_legacy_trust` (`trust.rs:168-202`), its re-export (`mod.rs:47`: leave `trust_project, trust_worktree, untrust_worktree`) and the test `test_migrate_legacy_trust` in `trust_tests.rs` (line 227), with any helper only it used.

## Traps

- `rg -n 'is_legacy_loom_work|is_removed_handoff_edit_grant|prune_legacy_permission_grants|LEGACY_TOP_LEVEL_HOOKS|migrate_legacy_trust|home_old' loom` must print only `commands/init/execute.rs` (the `.work` unit removes that import and call); everything else prints nothing.
- `ownership.rs` is also used by `hooks.rs:100-124`, `settings.rs:366`, `settings/hook_detection.rs:29` and `codex_hooks.rs:90` through `remove_owned`; their behaviour for `hooks/loom/` paths does not change.
- Deleting a function can leave a private helper or import unused; clippy runs with `-D warnings`.
- `write_rules_tests.rs` and `settings/tests.rs` are test files: no file-length cap, but keep each test function at or under 50 lines.

## Done when

The grep in Traps is clean apart from the one wave-mate file, and the tests below pass.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib fs::permissions::
```
