# gate-boundary / protected-dirs: a stage worktree's `.claude`, `.loom` and `.loom-test` are read-only for every host job

Read `doc/plans/briefs/verification-core/common.md` in full first (D2.2 is yours). Every statement here about the tree was read at commit 3d7d3271f; read each named range again at the stage base (`loom map --outline <file>`, then the range) before editing, and anchor by symbol. This stage depends on no other stage of the plan and runs beside the skeleton, the adapter stages and `review-coverage`; none shares a file with you. A name you do not find: stop and report the name you found.

Tier: opus (why: it changes the confinement every gate job, contract run and test job runs under, on Linux and macOS, and closes a path from agent-written test code to the next session's settings)

## Files you own

- `loom/src/verify/criteria/confine_protected.rs`
- `loom/src/verify/criteria/confine_protected_tests.rs`
- `loom/src/verify/criteria/confine_seatbelt.rs`
- `loom/src/verify/criteria/confine_seatbelt_tests.rs`
- `loom/src/verify/criteria/confine_host.rs` (the one call in `platform_command`)

No other file. Never edit a frozen contract file of this stage (the stage signal lists them).

## Decision (operator, 2026-12-20, option A)

Under the gate's confinement a stage worktree's `.claude/`, `.loom/` and the `loom test` request directory `.loom-test/` are read-only, on Linux and macOS, for every host job: gate checks and completions, contract runs and freezes, `after_stage` and `before_stage` checks, and test jobs. In terms any project has: a project's own gate commands and tests can no longer write under `.claude/`, `.loom/` (except `.loom/cache/`) or `.loom-test/` of the stage checkout. Everything else in the worktree stays writable.

Why, read at 3d7d3271f: `confine_protected::protected` returns nothing for a tree that does not hold the state root (`confine_protected.rs` `protected`), and the whole tree is bound writable (`confine_host.rs`, writable roots). So a criterion or a test command, which runs agent-written code, could write `<worktree>/.claude/settings.json` (loaded as project settings by the next session in that worktree, whose hooks run outside the sandbox), append a forged block or dispute to `<worktree>/.loom/stage-request-spool.jsonl` (applied as the session, `fs/stage_request/apply.rs`), or plant a `loom test` request that runs itself again (request chaining). The session sandbox (`sandbox/control_surfaces/session_denies.rs`) and the native boundary (`native_worker/boundary/mounts.rs`) already deny those paths; the gate's confinement now matches them for these three. The worktree's `.git` file, which both also protect, stays writable under the gate as at the stage base (loom pins its own git calls to the registered git directory); the design below therefore never lets that file decide whether the protection applies.

## What a host job legitimately writes there, and its grant

| Path | Writer at 3d7d3271f | Grant |
| --- | --- | --- |
| `.loom/cache/` (`.loom/cache/context-v1`, `context/store.rs` `CACHE_RELATIVE_DIR`) | `loom map` and `loom knowledge context` run by a criterion refresh the map cache in the checkout | re-bound writable under the read-only `.loom` (Linux: `--bind <cache> <cache>` after `--ro-bind <wt>/.loom`; Seatbelt: an `allow file-write* (subpath <cache>)` after the deny) |
| the stage build cache | under `$XDG_CACHE_HOME/loom/stage-cache/`, outside the tree | none needed |
| the job's `groups`, `child.log`, logs | under the state root, outside the tree | none needed |
| `.loom/work` | a symlink to the state root outside the tree, never reachable | none |
| `.loom/*-spool.jsonl` | sessions and hooks; a criterion running `loom memory note` falls back to it | none: the write fails, as it does in a session |
| `.claude/` | written once at scaffold by loom (`git/worktree/settings.rs`) and by the Claude client in a session | none |
| `.loom-test/` | `loom test` in a session or unit, the daemon's publication | none |

This repository's hook tests that lay out a `.claude` directory do it in temporary directories (the confined `TMPDIR` is the working directory, `verify/criteria/confine.rs`, and `tempfile` names a fresh `.tmp*` child), never at the worktree's top. A project whose tests write a top-level `.claude/` or `.loom/` of its checkout fails under the gate after this change; that is the intended effect. So does a project that tracks `.claude` or `.loom` as a symlink: every confined command of its stages is refused with the message of step 3 until the link is a real directory (the plan says so to the operator, and the doctrine stage to plan writers).

## Design

In `confine_protected.rs`:

0. The three names are one constant of yours, `const STAGE_CONTROL_DIRS: [&str; 3] = [".claude", ".loom", ".loom-test"];`, with a comment that `.loom-test` is the request directory of `loom test`. Stage `worker-tests` runs after this one and defines the same name for its own use (`git::worktree::TEST_REQUEST_DIR`); one of its frozen contracts asks the generated policy for a read-only bind of that directory, so the two cannot drift.
1. `protected(tree)` keeps its rule for a tree holding the state root (the repository root of a knowledge stage). A **stage worktree** is any canonical tree whose parent is named `.worktrees`, tested on its own and never skipped because the first rule matched: a real directory at the tree's `.loom/work`, or a link there that resolves inside the tree, makes the tree look like one that holds a state root, and that rule alone leaves `.loom-test` and the rest of `.loom` writable. A tree that matches both (such a worktree, or a checkout someone keeps under a directory of that name) gets the union: everything `protected(tree)` returns and the paths below. In the union `<tree>/.loom` is read-only, so it leaves `pinned`. A stage worktree is told by its path: loom chose that path, and a command cannot change it. `tree/.git` does not decide it, because the tree is writable: a job could replace the file by a directory (`mv .git .g && mkdir .git` succeeds under the planned binds) and, were the file part of the test, the next command of the same gate would run without the protection. So the protection applies to every tree under `.worktrees/`, whatever its `.git` is. The scratch checkouts of the base comparison and the dry run have another parent directory and stay as they are. For a stage worktree the function returns `read_only = [<tree>/.claude, <tree>/.loom, <tree>/.loom-test]` and a new field `writable_inside: Vec<PathBuf> = [<tree>/.loom/cache]`.
2. Before it returns, it creates each of the four directories that is absent, as a real directory (mode 0700), through a no-follow create on a handle of the tree (`fs::safe_fs::safe_create_dir_all_in_workdir`). Bubblewrap cannot create a mount point inside a read-only bind, and an absent path cannot be bound, so a confined command could otherwise create the directory itself. It runs in the host process (the daemon's child), before the confined command exists.
3. A control entry that is a symlink or not a directory makes preparation fail with "the stage worktree's <name> is not a directory; loom runs no command in it" (today `protected` silently drops a symlinked entry; for a stage worktree that would leave a link into a writable part of the tree). Leave `protected(tree) -> Protected` infallible and as it is for a tree that holds the state root: `state_root_parent_contract_tests.rs`, a frozen contract you do not own, calls it. Add `pub(in crate::verify::criteria) fn checked(tree: &Path) -> Result<Protected>`: the stage-worktree rules above, joined to `protected(tree)`; for any other tree `Ok(protected(tree))`. Both callers already return `Result`: `platform_command` in `confine_host.rs` (`protected::bind(&mut command, &protected::protected(tree))` becomes `protected::bind(&mut command, &protected::checked(tree)?)`, your one edit in that file) and `protected_rules` in `confine_seatbelt.rs`.
4. `bind` (Linux): after the read-only binds, `--bind <p> <p>` for each `writable_inside`. `seatbelt_rules` (macOS): after the denies, `(allow file-write* (subpath <p>))` for each `writable_inside` (the last matching rule wins, the comment at the top of the profile). In `confine_seatbelt.rs` read how `protected(tree) == Protected::default()` is used (line 112 at 3d7d3271f) and keep that path correct now that a stage worktree is no longer default.

What a stage session sees when a command writes there: on Linux the write fails `EROFS`, for example `sh: 1: cannot create .claude/settings.json: Read-only file system`; on macOS the Seatbelt denial is `Operation not permitted`. The gate report prints the criterion as `✗ FAILED [criterion <n>]`, `exit code: <n>` and that line in its stderr tail.

Request chaining: with `.loom-test/` read-only to every confined command, a command started by `loom test` (or by a gate job) cannot write a request; the drain's caps bound only the writers outside the confinement (workers of the stage).

## Tests

`confine_protected_tests.rs` (`a_tree_without_its_own_state_root_protects_nothing` at 3d7d3271f becomes two tests; its expectation changes for a stage worktree: an expected test-integrity event, named in the stage's INTEGRITY line):
- `a_stage_worktree_protects_its_control_directories_and_grants_the_cache`.
- `a_worktree_whose_git_file_was_replaced_keeps_its_protection` (the layout under `.worktrees` with `.git` a regular file, absent, and a directory: `checked` returns the same three read-only paths each time).
- `a_stage_worktree_with_a_state_root_of_its_own_keeps_both_rules` (`.loom/work` a real directory, then a link to a directory inside the tree: the three control directories are read-only, the state root is, its secrets are hidden, the cache is writable last).
- `a_checkout_that_is_not_a_stage_worktree_protects_nothing` (the old case, a plain temporary directory).
- `missing_control_directories_are_created_before_the_command`.
- `a_symlinked_control_directory_refuses_the_run`.
- `bubblewrap_binds_the_cache_writable_after_the_read_only_loom` (argument order).
- `a_confined_criterion_cannot_write_worktree_control_files` (behind `skip_unless(confined_commands_runnable(), ...)`, `process/sandbox_probe`, as `a_knowledge_criterion_cannot_change_the_state_root_or_read_its_secrets` does). See "The one real launch" below.
The stage's two frozen contracts on this change (`a-stage-worktree-is-confined-with-read-only-control-directories` and `a-confined-command-keeps-the-worktree-and-the-map-cache-writable`, in `loom/src/fs/permissions/codex_hooks/gate_boundary_contract_tests.rs`, declared from the other worker's file because `verify/criteria` declares its confine modules by path and its `mod.rs` belongs to another stage at this level) read the generated policy through `crate::verify::criteria::confined_policy` and start no sandbox: a contract runs inside the gate's confinement, where a nested sandbox cannot start, and a test that skips cannot be frozen red. Your test behind the probe above is the one that runs a real command, wherever a nested sandbox can start (a developer's shell, a CI host).

Also in `confine_protected_tests.rs`: `seatbelt_denies_the_control_directories_and_allows_the_cache_last`. It calls `seatbelt_rules` directly, so compile that function under `#[cfg(any(test, target_os = "macos"))]` (today macOS only): the rule order of the macOS profile is then checked by the gates of this plan, which run on Linux; `confine_seatbelt_tests.rs` itself is compiled on macOS only. In `confine_seatbelt.rs`, `protected_rules` also passes the `writable_inside` paths through `quote_checked`.

## The one real launch

The contracts prove the policy loom generates. Whether the launcher applies it is proved only by a command that really runs confined, and `a_confined_criterion_cannot_write_worktree_control_files` is that command. Write it so its result can be read from a log:

- It builds a stage-worktree layout in a temporary directory (`<tmp>/.worktrees/s/` with a regular file `.git`, as the contracts do) and runs, through the same entry a criterion uses (the launch path the existing test `a_knowledge_criterion_cannot_change_the_state_root_or_read_its_secrets` uses), one shell command per case: a write under `.claude`, under `.loom`, under `.loom-test` (each must fail, and the file must not exist afterwards on the host), a write at the top of the tree (must succeed), a write under `.loom/cache` (must succeed). A sixth case replaces `.claude` by a symlink and expects the preparation error, with no command started.
- It asserts the failure text of the platform it runs on: `Read-only file system` under bubblewrap, `Operation not permitted` under Seatbelt. One test function serves both; the backend is the host's (`cfg!(target_os)`), so each platform's run proves its own branch and no run proves the other's.
- When it runs it prints, with `eprintln!`, `RAN a_confined_criterion_cannot_write_worktree_control_files: <bubblewrap|seatbelt>` as its last line. When the probe fails, `skip_unless` prints `SKIP a_confined_criterion_cannot_write_worktree_control_files: <why>` and the test returns. libtest hides both lines of a passing test unless the run has `--nocapture`.

Where it really runs, read at 62beb743c: a developer's shell outside any loom session, and the full-suite steps of `.github/workflows/ci.yml` on Linux, which set `LOOM_TEST_REQUIRE_SANDBOX_FREE=1` so that a skip is a failure there. On macOS the suite runs in the workflows' macOS jobs (`nightly.yml`, job `test-macos`); read which of its steps sets the variable and say in your report whether this test is in a strict step. Where it skips: inside a stage session and inside a host job (a gate check, a completion, a contract run), because neither can start a nested sandbox. So this stage's own gate cannot prove the launch, and the plan says so.


```bash
cargo check --manifest-path loom/Cargo.toml --lib
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::confine::host::protected
cargo test --manifest-path loom/Cargo.toml --lib verify::criteria::confine::host::seatbelt
cargo test --manifest-path loom/Cargo.toml --lib fs::permissions::codex_hooks::gate_boundary_contract_tests
rustfmt --edition 2021 <each .rs file you edited>
```

Run your tests once you are confident; never the whole suite.

## Report

Files changed, lines added and deleted (production and test apart), every assumption, every name you found different from this brief, any sentence of doctrine your change makes false (file and an `rg -F` sentinel), and anything unresolved.
