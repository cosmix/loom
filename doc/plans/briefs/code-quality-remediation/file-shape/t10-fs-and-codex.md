# file-shape / T10: fs outside memory and knowledge, codex, skills

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md`, then `doc/plans/briefs/code-quality-remediation/file-shape/shape.md` (the rules for the three jobs). Both come before this file.

## Goal

The `fs` ledger rows outside `src/fs/memory/` and `src/fs/knowledge/` (one file row, six function rows) are retired by splitting at the seams named below. The unit holds no fragment to merge and no `too_many_arguments` allow. `src/fs/stage_store/**`, `src/codex.rs`, `src/codex_backend.rs` and `src/skills/**` hold no row, allow or listed fragment today: re-derive, and leave them alone unless a command below shows a row there.

## Files owned

`src/fs/work_dir.rs`, `src/fs/work_dir/**`, `src/fs/permissions/**`, `src/fs/stage_store/**`, `src/fs/session_files.rs`, `src/fs/session_files/**`, `src/fs/work_integrity.rs`, `src/fs/work_integrity/**`, `src/codex.rs`, `src/codex_backend.rs`, `src/skills/**`. Create `src/fs/permissions/settings/identity.rs`; create `src/fs/work_dir/config.rs` only under step 1. You edit no file outside these globs. `src/fs/memory/**` belongs to T11 and `src/fs/knowledge/**` to T12.

## Read only

`tests/file_shape_contracts.rs` (frozen). `src/fs/work_dir/tests.rs`, `src/fs/permissions/settings/tests.rs` and `src/fs/permissions/sync/tests.rs` are test files and stay as they are.

## Re-derive before starting

Earlier stages moved stage persistence to `src/fs/stage_store/`, deleted the `.work` layout code in `work_dir.rs` and `work_integrity.rs`, moved the skill index command to `src/skills/keyword_index.rs` (and brought its `parse_skill_triggers` under the limit), and edited `src/fs/permissions/{write_rules,trust,hooks/ownership}.rs` and `session_files/**`. From `loom/`:

```bash
rg -n '^(file|function) src/(fs|skills|codex)' maintainability-baseline.txt
rg -n 'too_many_arguments' src/fs src/skills src/codex.rs src/codex_backend.rs
wc -l src/fs/work_dir.rs src/fs/permissions/settings.rs src/fs/permissions/sync.rs src/fs/session_files.rs src/fs/work_integrity.rs
cargo test --test maintainability 2>&1 | rg 'src/(fs|skills|codex)'
```

Skip test-path rows and every row under `src/fs/memory/` and `src/fs/knowledge/`. "no longer violates its limit" is done; "shrank from X to N" with N above 400 (file) or 50 (function) is not done. Any item a row no longer lists needs no work.

## Steps

1. `src/fs/work_dir.rs` (429 lines before the removals stage): if it is 400 lines or fewer now, do nothing. Otherwise move `Config`, its `impl`, `load_config` and `load_config_required` to `src/fs/work_dir/config.rs` and add `pub use config::{load_config, load_config_required, Config};`, the same facade the file already uses for `config_sections`; the public path `crate::fs::work_dir::Config` stays. `WorkDir::load_config` and `load_config_required` call the free functions and keep working through the re-export.
2. `src/fs/permissions/settings.rs` (exactly 400): move `SESSION_IDENTITY_ENV_KEYS`, `scrub_session_identity_env`, `WORK_DIR_ENV_KEY`, `scrub_stale_work_dir_env` and `scrub_main_repo_settings_identity` with their docs to `settings/identity.rs`, and add `pub use identity::{scrub_main_repo_settings_identity, scrub_session_identity_env, scrub_stale_work_dir_env, SESSION_IDENTITY_ENV_KEYS};` beside the existing `pub use hook_detection::settings_json_has_hooks;`, so `fs/permissions/mod.rs` and `drift.rs` need no change. `ensure_loom_hooks_local_inner` and `migrate_hooks_to_local` use the moved names through the `pub use`. Then `ensure_loom_permissions_inner` (63): extract `write_settings_json(settings: &Value, path: &Path) -> Result<()>` and `report_permission_changes(added: usize, removed: usize, migrated: bool)` (the verbose prints). `ensure_loom_hooks_local_inner` (65): extract `configure_agent_teams_env(settings_obj) -> Result<bool>` and `disable_subagent_worktree_isolation(settings_obj) -> Result<bool>`; the long `bgIsolation` comment moves with the second.
3. `src/fs/permissions/sync.rs` `transform_worktree_path` (65): extract `portable_from_worktrees_dir(path_str: &str) -> Option<String>` (the `.worktrees/` branch, including the position-0 and empty-remainder refusals) and `portable_from_parent_escape(path_str: &str) -> Option<String>` (the `../` stripping and the bare `**` refusal). The function keeps the guard, the paren split and the final `format!`.
4. `src/fs/session_files.rs` `find_session_file` (55): extract `prefix_matches(sessions_dir: &Path, id: &str) -> Result<Vec<PathBuf>>` and `ambiguous_prefix_error(id: &str, matches: &[PathBuf]) -> anyhow::Error` with the unchanged message.
5. `src/fs/work_integrity.rs` `validate_work_dir_state` (60): extract `symlink_in_main_repo_error(target: &str) -> anyhow::Error` holding the `CRITICAL` banner text byte for byte (after the removals stage it uses the single `.loom/work` spelling). Skip it if the function is 50 lines or fewer now.
6. `src/skills/**`, `src/codex.rs`, `src/codex_backend.rs`: run the two `rg` commands above for these paths. If a production row or an allow shows there, apply the rules of `shape.md` to it and list it in the report; otherwise no change.

## Traps

- Split `<name>.rs` plus `<name>/`, never `<name>/mod.rs`. `src/fs/permissions/settings/` already holds `hook_detection.rs`, `merge.rs`, `report.rs`.
- `settings.rs` should land near 320 lines after step 2 (about 100 lines move out, about 25 come back as helpers). If it ends above 360, report the size and the extraction that caused it.
- Test bodies do not change. `settings/tests.rs`, `sync/tests.rs` and `work_dir/tests.rs` import through `super::*`: after step 2 and step 1, check that every name they use still resolves, and fix a failure with a `use` line in the production file, never by editing the test.
- `validate_work_dir_state` messages are asserted byte for byte by tests in `src/fs/work_integrity/`; copy the banner text, never retype it.
- Knowledge mistake "Moving helpers changed module visibility": check each re-export chain and run `cargo build --all-targets`.
- Ledger: no row of `maintainability-baseline.txt` names a function that moves in this unit besides the rows this brief retires (checked for `settings.rs`, `work_dir.rs` and the functions that move to `identity.rs` or `config.rs`). Re-run `rg -n '<path>' maintainability-baseline.txt` for each file you move or rename; a function with a row keeps under 50 lines at its new path.

## Done when

No production ledger row names a file under your globs; `rg too_many_arguments src/fs/work_dir.rs src/fs/work_dir src/fs/permissions src/fs/session_files.rs src/fs/work_integrity.rs src/skills src/codex.rs src/codex_backend.rs` is empty; the build has no unused import. Contract `production-ledger-rows-are-retired` can pass for these paths.

## Proof

```bash
cd loom
cargo build --all-targets
cargo test --lib -- fs::permissions:: fs::session_files fs::work_dir:: fs::work_integrity skills::
cargo test --test maintainability 2>&1 | rg 'src/(fs|skills|codex)'
```

Tests that need a git repository or a home directory are compiled, not run; say so in the report.
