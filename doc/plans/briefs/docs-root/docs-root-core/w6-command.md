# w6-command — `loom docs show` and `loom docs move`, init and run notices

Stage `docs-root-core` of `doc/plans/PLAN-docs-root.md`. Read the plan's **Decisions**
(especially the `loom docs move` and "Where a mismatch shows" bullets) and the stage YAML's
**PUBLIC SURFACE** first, by line range. w1 has landed `crate::fs::docs_root`; w1b has made
`crate::commands::repair::fix_sandbox_settings(repo_root: &Path) -> anyhow::Result<()>`
`pub(crate)`.

The frozen contracts in `loom/tests/docs_root_cli_contracts.rs` drive the built binary
(`env!("CARGO_BIN_EXE_loom")`) in `TestRepo` git repos with `LOOM_HOME` pointed at a temp dir.
They check exit codes, stdout and stderr substrings, files on disk, `.gitignore` content,
`git diff --cached` and `git rev-list --count HEAD`. Never edit them; make them pass with
`cargo test --manifest-path loom/Cargo.toml --test docs_root_cli_contracts`.

## Files you own (write nothing else)

`loom/src/commands/docs.rs`, `loom/src/commands/docs/**`, `loom/src/commands/mod.rs`,
`loom/src/cli/mod.rs`, `loom/src/cli/types.rs`, `loom/src/cli/types_docs.rs`,
`loom/src/cli/dispatch.rs`, `loom/src/commands/init/execute.rs`,
`loom/src/commands/run/mod.rs`.

## Steps

1. **CLI.** Mirror `loom target`:
   - `cli/types.rs`: add `Docs { #[command(subcommand)] command: DocsCommands }` to
     `Commands`, with `DocsCommands::{Show, Move { root: String }}` in a new
     `cli/types_docs.rs`, declared in `cli/mod.rs` beside the other `types_*` modules and
     re-exported the way they are.
   - `commands/mod.rs`: add `pub mod docs;` (a flat `commands/docs.rs` with submodules under
     `commands/docs/`).
   - `cli/dispatch.rs`: import `crate::commands::docs` and add
     `fn dispatch_docs(command: DocsCommands) -> Result<()>` calling `docs::show()` and
     `docs::move_to(&root)`, single-level calls like `dispatch_knowledge`'s
     `knowledge::update(...)`. `dispatch` is 42 of 50 lines: its new arm is one line.
     `move_to` calls `move_docs_root` by that name. The stage checks reachability from
     `dispatch` to `move_docs_root` in the source graph, which covers tracked files only, so
     you cannot check it before the commit: keep every link of the chain a plain
     single-level call as stated (no trait objects, closures or two-level paths such as
     `docs::move_cmd::run`).
   - Check `loom/src/cli/contract_tests.rs` and any command-list test or completion table
     (`rg -n '"target"' loom/src/cli loom/src/completions`) that must learn the new command.
2. **`show()`.** Find the repo root with `crate::git::revision::toplevel(&current_dir)` (as
   `commands/config/mod.rs` does). Print `root: <r>`, `source: <tree|preference|
   adopted|default>`, `preference: <p|unset>`, and on `mismatch` one yellow `!` line
   `run loom docs move <preference> to move it`. When `<repo_root>/.loom/work` does not exist,
   add `project tier: no workspace`. A conflict exits non-zero with the conflict message.
3. **`move_docs_root(repo_root, target) -> Result<MoveReport>`.** Follow the plan's Decisions
   exactly. Order:
   1. Parse the target. Resolve the current root (`docs_root_for`). `target == current` is an
      error containing `already`; a target differing only by ASCII case is an error too.
   2. Refusals, all before any filesystem change, each naming its cause:
      - `<repo_root>/.git` is a file (a linked worktree): run it in the main checkout;
      - `.worktrees/` holds any entry, a directory or a regular file:
        `std::fs::read_dir(repo_root.join(".worktrees"))`, with `NotFound` meaning none and any
        other read error a refusal (text contains `worktree`). Do not use
        `commands::clean::detached::worktree_stage_ids`: it is `pub(super)` in a private
        module and lists only directories;
      - the daemon runs: `crate::daemon::DaemonServer::is_running(&repo_root.join(".loom/work"))`
        (text contains `daemon`);
      - a planner server runs: take `crate::planning::runtime::server_runtime_paths(repo_root)?.0.lock`;
        if that file exists, `crate::plan_server::lock::acquire(&path)?` returning
        `Acquired::Running(_)` refuses (text contains `loom plan`); a `Held` guard is dropped
        at once. Never create the lock file when it is missing;
      - a plan is in progress: `[plan] source_path` is set in
        `crate::fs::work_dir::config_sections::read_config(&repo_root.join(".loom/work"))`
        (text contains `plan in progress`; run `loom clean` first);
      - `git status --porcelain -- <old> <target> .gitignore` is non-empty: list each path
        and say to commit, stash or remove them (text contains `uncommitted`);
      - the target is a symlink or a non-directory (`symlink_metadata`);
      - any top-level entry of the old root already exists in the target: one error
        containing `already exists in` and every colliding name.
   3. Read and parse every input the move rewrites, and compute the new content, before the
      first rename: root `.gitignore`, `.loom/config.toml` (`toml_edit`), the summary files
      under `<old>/loom/summaries/**/*.md`, and `.loom/work/target-guard.refs`. A parse
      failure refuses.
   4. Rename: an absent target with one `std::fs::rename`; otherwise entry by entry. On an
      error part-way, rename the completed entries back in reverse order and return the
      error.
   5. Write the rewrites:
      - `.gitignore`: lines whose pattern, after an optional `!`, is `<old>` or `/<old>` or
        starts with `<old>/` or `/<old>/`. Keep other lines, comments and line endings;
      - `.loom/config.toml` `[retrieval] prose_roots` entries equal to or under the old root,
        when that file sets them;
      - summary front matter under `<target>/loom/summaries/**/*.md`, line by line: `of:`
        values and `cites:` keys starting with `<old>/`;
      - `.loom/work/target-guard.refs`: the line `allow <old>/loom/knowledge/` becomes
        `allow <target>/loom/knowledge/`.
   6. `crate::commands::repair::fix_sandbox_settings(repo_root)`.
   7. Stage with `git add -A -- <list>`: `<old>` only when `git ls-files -- <old>` is
      non-empty, `<target>`, and `.gitignore` only when it exists. A non-zero exit (128 for a
      pathspec matching nothing, 1 when the target is ignored) becomes
      `MoveReport::staging_warning` holding git's stderr and the exact `git add` command to
      run; the move itself still succeeds.
   8. Stale mentions: `git grep -lE '(^|[^[:alnum:]_.-])<old>/' -- <target> CLAUDE.md
      AGENTS.md README.md`, with `<old>` regex-escaped. Exit 1 means none; keep at most 20
      names plus the full count.

   If any write in steps 2-6 fails, restore every file already rewritten from the content
   read before the rename, rename the tree back (the single rename, or the entry list in
   reverse), and return the error naming the failed step. A step-7 staging failure is a
   warning, never a rollback.

   Never commit. Every git command uses `std::process::Command` with `current_dir(repo_root)`
   and explicit args, never a shell string. Use `symlink_metadata` for every existence check.
4. **`move_to` output.** Print `Moved <old>/ to <target>/ (staged, not committed)`, the
   staging warning if any, the stale mention list, then the next steps: commit the move before
   `loom run` (stage worktrees are cut from HEAD), then run `loom knowledge sync`. When a
   `docs.root` preference names another root, print `loom config docs.root <target>`, with
   `--project` when the project tier set it. Note that planning sessions holding a team scope
   recorded under the old root cannot resume.
5. **Notices.** One function, `pub fn docs_root_notice(repo_root: &Path, at_init: bool) ->
   anyhow::Result<()>` in `commands/docs.rs`:
   - `commands/init/execute.rs` calls it BEFORE `create_or_adopt_work_dir` (that call
     creates `<root>/loom/knowledge` through `KnowledgeDir::new`, after which the source is
     always `Tree`). With `at_init`, source `Adopted` prints a one-line note naming the
     adopted directory. On `mismatch` it prints the yellow `!` line; a conflict fails init with
     the conflict message.
   - `commands/run/mod.rs` calls it once at start (without `at_init`): the mismatch line, and
     failure on a conflict.
6. **Tests.** Unit tests in `commands/docs/tests.rs` beyond the contracts:
   - the `prose_roots` rewrite;
   - `!/doc/...` negated `.gitignore` lines and CRLF line endings;
   - a move into an existing target without collisions keeping the target's own files;
   - the summary front matter and `target-guard.refs` rewrites;
   - the plan-in-progress and planner-server refusals;
   - rollback of a partial entry-by-entry rename (inject the failure through a seam in your
     own module);
   - rollback after a metadata write fails past the rename (inject it at the summary rewrite):
     the old root, `.gitignore` and `.loom/config.toml` are byte-identical to before;
   - a `.worktrees/` holding only a regular file refuses.

   Unit tests that need git use `crate::test_git` helpers, never a local `fn git(` runner or a
   git identity (`loom/tests/test_git_guard_contracts.rs` fails on both).

## Rules

- Destructive code: the security self-review is yours. No path may escape the repo root, and
  no rename may happen after a refusal condition.
- Run `cargo test --manifest-path loom/Cargo.toml --lib commands::docs`, `--lib cli::`,
  `--lib commands::init`, `--lib commands::run`, `--test docs_root_cli_contracts` and
  `--test test_git_guard_contracts`. Never the full suite.
- Files stay under 400 lines and functions under 50.
- Report:
  - files changed;
  - the CLI help text;
  - every refusal message verbatim.

  Record surprises with `loom memory note`.
