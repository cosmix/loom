# Brief: user-git-callers

Stage `host-git-routing` of `doc/plans/PLAN-loom-priority-fixes.md`. Read `doc/plans/briefs/loom-priority-fixes/host-git-routing/stage.md` (Design, `user_git` bullet) first. `user_git` is the operator's own git (their hooks, signing and identity apply). Where the root is the operator checkout it must read the repository from the captured identity, not from the checkout's `.git`.

## Rules (quoted; you open no skill and no CLAUDE.md)

- Write complete code: no stubs, no TODO markers, no unused items. Functions under 50 lines, files under 400 (`user_git.rs` is 325 lines).
- Comment only non-obvious constraints. No attribution, no personal data.
- No git commands, nothing under `.loom/`, no dependency changes. Finish inside 1500 seconds.
- Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`. Run no tests that build git fixtures. Rows 1-6 compile only together; an error naming only a symbol a sibling row writes is expected, list it in your report.

## Files you own (write)

- `loom/src/git/user_git.rs`
- `loom/src/git/merge/fast_forward.rs` (comment only)
- `loom/src/commands/stage/commit.rs` (only the three `user_git(cwd)` calls in `run_hooks`: `pre_commit`, `commit_msg`, `stripspace`, lines 136, 148, 154 at HEAD; the file is shared with the earlier stage `commit-path-and-target-guard`, whose edits are already merged: change nothing else)
- `loom/src/plan_server/run/commit.rs` (calls at lines 103, 138, 180)
- `loom/src/plan_server/trace/settle_commit.rs` (call at line 234)

## Read-only

`loom/src/git/user_git_tests.rs` (a later Claude row updates it), `loom/src/git/worktree/main_identity.rs` (`identity_for`), `loom/src/git/runner.rs` (`REPO_REDIRECT_ENV`).

## Interfaces pinned

- `pub(crate) fn user_git(root: &Path) -> Result<std::process::Command>`.
- From `pin-routing` (written in parallel): `crate::git::worktree::{host_route, HostRoute}` where `host_route(dir: &Path) -> Result<HostRoute>` and `HostRoute::{Worktree { repo_root, top }, Main { repo_root }, Unmanaged}`.

## Steps

1. `user_git`: keep removing `REPO_REDIRECT_ENV` and `PATHSPEC_ENV` and the `current_dir(root)` and null stdin. Then call `host_route(root)?`: for `Main { repo_root }` set `GIT_DIR`, `GIT_COMMON_DIR`, `GIT_WORK_TREE` from `main_identity::identity_for(&repo_root)` (git directory, common directory, and the repository root as work tree) and refuse with an error naming `commondir` when the git directory equals the common directory and `<git_dir>/commondir` exists (a planted link; the in-place pin of `WorktreeGit` refuses the same way). For `Worktree` and `Unmanaged` change nothing: the only `Worktree` caller is `run_hooks`, the session's own CLI inside its sandbox. Hooks stay on: add no hook-disabling argument. Update the module doc to say the operator checkout is pinned in place.
2. Callers: add `?` to each `user_git(...)` call named above (the enclosing functions already return `Result`; if one does not, report it instead of changing its signature). In `user_git.rs` the inline test at line 308 (`user_git(Path::new("/"))`) gets `.unwrap()`.
3. `fast_forward.rs`: rewrite the comment above `try_fast_forward`. The old text explains why it avoids `pinned_main` (a private git directory hides the operator's `index.lock` and an `includeIf "gitdir:"`). The new text says the runner now pins the main checkout in place, which holds the real index lock and keeps `includeIf` settings, and that a link planted in the git directory between the runner's look and git's open is still written through. No code change.

## Traps

- The identity helper returns paths captured at init; do not canonicalize them again or call git to find them (recursion through the routed runner).
- `head_commit(&WorktreeGit::discovered(root))` at `user_git.rs:122` is routed already; leave it.
- Signing is conditional: `git/signing.rs` signs only when `commit.gpgsign` is true. Do not write a comment treating a commit as authentic because it is signed.

## Report

Files changed; compile result (sibling-only errors named); any caller whose enclosing function does not return `Result`; anything unresolved.
