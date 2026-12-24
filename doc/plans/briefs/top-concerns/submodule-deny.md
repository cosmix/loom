# submodule-deny: a stage cannot write the submodules' git configuration

Read `common.md` beside this file first.

**Defect.** `deny_git_controls` (`loom/src/sandbox/control_surfaces/session_denies.rs`) denies the shared git directory's `hooks`, `config` and `config.worktree`, and leaves `modules/` writable. A session can set `core.fsmonitor` in `modules/<name>/config`, and the operator's next `git status` runs it.

**Owns:** `loom/src/sandbox/control_surfaces/session_denies.rs`, `loom/src/sandbox/control_surfaces/tests_session_denies.rs`.

**Why this is above the floor.** It is a security boundary, and the obvious fix (deny it when it exists) leaves the hole open.

After the `config.worktree` deny, call a new private `deny_modules_dir(denies: &mut SessionDenies, common: &Path) -> Result<()>`:

1. Return when `common` is not a directory.
2. Create `common/modules` and accept that it exists already. An absent path must not be denied (the sandbox leaves a placeholder file where git needs a directory) and must not be skipped (the session could create `modules/<name>/config` itself, and a later submodule init would use it). `deny_reflogs_and_packed_refs` creates its paths first for the same reason.
3. Refuse when `modules` is a symlink. `require_not_a_link` in `session_denies_ref_store.rs` does this but is private to a file you do not own: write the same check inline with `symlink_metadata`.
4. `denies.absolute(&modules, true)`, which covers both layers.

A linked worktree's own submodules live under `worktrees/<name>/modules` and must stay writable; do not touch `deny_worktree_admin_dirs`.

**Tests**, with `repo_with_two_worktrees()`: both layers deny `modules` for a worktree session and for a checkout session; an absent directory is created, then denied; a symlinked one is refused; the session's own `worktrees/<name>/modules` is not denied. `every_kind_gets_exactly_the_section_10_write_denies_for_its_location` builds a checkout with no `.git` and must pass unchanged.

**Contract file (never write):** `loom/src/sandbox/control_surfaces/modules_contract_tests.rs`.

**Done:** `cargo test --manifest-path loom/Cargo.toml --lib sandbox::` passes.
