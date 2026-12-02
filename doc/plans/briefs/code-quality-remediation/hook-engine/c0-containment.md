# hook-engine / C0: containment and git-target rules shared by commit-filter and worktree-isolation

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

The path rules that two guards need exist once, in Rust, under `crate::hooks::guard::paths`: where each command of a parsed line runs, how a path word resolves to a physical path, which class (state, sibling, worktree, scratch, outside) a path has, whether a git command works only on a repository under the scratch directory, and whether a line runs `git commit`. Unit C1a (commit-filter) and unit C1c (worktree-isolation) start after you finish and call only the items pinned below. The shell versions (`loom-hooks/_containment.sh`, `loom-hooks/_git-command.sh`) stay until a later worker deletes the guards that source them; read them as the specification. Do not run the shell corpus; port its cases as Rust unit tests.

## Files owned

All under `loom/src/hooks/guard/paths/`.

- `mod.rs` (one doc line left by the foundation worker): add `pub(crate) mod containment;` and `pub(crate) mod git_target;`.
- Create `containment/**` and `git_target/**`. A module with children is a directory with `mod.rs`; `mod.rs` holds only `mod` lines and the `pub(crate) use` lines that make the pinned paths resolve.
- Never edit a file directly under `loom/src/hooks/guard/`, another group directory, or the lexer.

## Read only

Finished by the foundation worker (S1), pinned. Ignore compile errors in files you do not own.

```text
crate::hooks::guard::context::Context
  var(name) -> Option<String>      unset or empty is None; read HOME, LOOM_SCRATCH_DIR, LOOM_WORKTREE_PATH only through it
  cwd() -> Option<&str>            the payload's cwd text, unnormalised
  process_dir() -> Option<&Path>   the hook process's working directory, physical (the shell's $PWD)
  in_live_session() -> bool
  command_for(name) -> Option<std::process::Command>   program resolved on the hook PATH, PATH set to it, stdin null
  tests: Context::for_test(env: &[(&str, &str)], payload: Value), with_live_session(bool), with_process_dir(path)
crate::parser::shell_lex::{Parsed, Command, Redirect, Terminator, Word}
  Parsed { commands, literal_dollar }; Command { words, redirects, terminator, depth, heredocs, groups }
  Redirect { op, fd: Option<u32>, target: Option<Word>, glued }; Terminator { End, Semi, Newline, And, Or, Pipe, PipeAmp, Background }
  Command::{effective, program, invokes, has_arg, args}; Word { raw, value, quoted, expands, substitutions }
```

`crate::process::run_bounded(&mut std::process::Command, Duration) -> anyhow::Result<BoundedOutput>` (variants `Completed(Output)` and `TimedOut`) is the bounded child runner; use it for git. Hooks run outside the sandbox, so git is always started from `ctx.command_for("git")` (resolved on `LOOM_HOOK_PATH`, else `PATH`, as the shell's `PATH="${LOOM_HOOK_PATH:-$PATH}"`); `None` means no git, which proves nothing. Never read `std::env::var("PATH")`.

## Pinned public items

C1a and C1c compile against exactly these, so names, signatures and paths do not change. Each is `pub(crate)`.

```text
crate::hooks::guard::paths::containment
  enum PathClass { State, Sibling, Worktree, Scratch, Outside }        derives Debug, Clone, Copy, PartialEq, Eq
  fn current_worktree(ctx: &Context) -> Option<PathBuf>                 the loom worktree root, trailing slashes removed
  fn track(ctx: &Context, parsed: &Parsed) -> Tracked
  struct Tracked { pub dirs: Vec<Option<PathBuf>>, pub scratch_expand: bool }
  Tracked::dir(&self, command: usize) -> Option<&Path>                  dirs[command]; None when unknown or out of range
  struct Resolver<'a>
  Resolver::new(ctx: &'a Context, scratch_expand: bool) -> Resolver<'a>
  Resolver::normalize_path(&self, base: &Path, path: &str) -> Option<PathBuf>
  Resolver::normalize_word(&self, base: &Path, word: &str) -> Option<PathBuf>
  Resolver::path_class(&self, abs: &Path) -> PathClass
  Resolver::path_in_main_checkout(&self, abs: &Path) -> bool
crate::hooks::guard::paths::git_target
  fn runs_commit(parsed: &Parsed) -> bool
  fn targets_scratch_only(ctx: &Context, parsed: &Parsed) -> bool
```

`dirs[i]` is the directory `parsed.commands[i]` runs in (the shell's `LOOM_TOKEN_CWD`); a redirect target of that command resolves against the same directory. `scratch_expand` is the shell's `LOOM_SCRATCH_EXPAND`; callers pass `tracked.scratch_expand` to `Resolver::new`.

## Start from

`loom-hooks/_containment.sh` (399 lines): port every function except `loom_deny_enabled` and `loom_read_gate_enabled` (lines 5-42; poll-guard's unit ports them). `loom-hooks/_git-command.sh` (234): `loom_git_runs_commit`, `loom_git_targets_scratch_only` and the five `_loom_git_*` helpers. `loom-hooks/_bounded.sh` (`loom_run_bounded`). Cases: `loom-hooks/tests/containment-cwd-resolve.sh` (every `cwd_of` and `expect_eq` row), `loom-hooks/tests/commit-filter-scratch-repo.sh` lines 76-148 (allowed rows and the scratch-targeting blocks), `loom-hooks/tests/worktree-guards-inherited-env.sh` (the `current_worktree` rows).

## Steps

1. **`containment/worktree.rs`**: `current_worktree` is `loom_current_worktree` with `loom_cwd_worktree`. The directory is `ctx.process_dir()`, the hook process's own directory, as the shell's `pwd` was; the payload cwd never decides it (an agent that `cd`s out of its worktree must not switch isolation off, and `worktree-file-guard.sh`, which stays shell, decides on the process directory too). The payload cwd feeds only `track`'s start directory (step 5). It matches the greedy pattern `^(.*/\.worktrees/[^/]+)`, so the last `.worktrees/<id>` component pair wins. Otherwise `LOOM_WORKTREE_PATH` counts only when it ends in `/.worktrees/<id>` with an optional trailing `/`, is an existing directory and `ctx.in_live_session()` holds. `LOOM_STAGE_ID` never decides.
2. **`containment/scratch.rs`**: the scratch root (`_loom_scratch_root`: `LOOM_SCRATCH_DIR` absolute, trailing slashes trimmed, not `/`, an existing directory, not a symlink, owned by the effective uid, resolved physically and not `/`; `TMPDIR` is never a scratch root) and the scratch-expand decision (`_loom_scratch_expand_allowed` with `_loom_scratch_mention_unsafe`) over `Parsed`: false when `parsed.literal_dollar`, when any word or redirect target equals one of `env declare typeset export local readonly read unset set printf mapfile readarray`, when `eval`, `source` or `.` is a command word or sits in a command that has redirects, or when a word mentions `LOOM_SCRATCH_DIR` other than as a plain `$LOOM_SCRATCH_DIR` or `${LOOM_SCRATCH_DIR}` read. Read the word's `value`. Effective uid: `unsafe { libc::geteuid() }` with a `SAFETY:` comment, as `loom/src/stage_cache/mod.rs` does.
3. **`containment/normalize.rs`**: `Resolver::normalize_path` and `normalize_word` as `loom_normalize_path` and `loom_normalize_word`, including the physical-prefix rules (`std::fs::canonicalize` for an existing directory, a missing tail stays lexical), `..` popping after making the built prefix physical, `~` and `~/x` from `ctx.var("HOME")`, a leading `$LOOM_SCRATCH_DIR` or `${LOOM_SCRATCH_DIR}` only while `scratch_expand` is true and the scratch root is valid, and `None` for `~user`, any other `$`, a backtick, a relative path with a relative or empty base, and (in `normalize_word`) `\ * ? [ {` past a leading `${LOOM_SCRATCH_DIR}`.
4. **`containment/class.rs`**: `Resolver::path_class` and `path_in_main_checkout` as `loom_path_class` and `loom_path_in_main_checkout` (first match wins: state, sibling, worktree, scratch, outside; with no current worktree only scratch and outside). The state roots are the main checkout's `.loom/work` and `.git`; if `_containment.sh` still names `.work` when you read it, do not port that root. `Resolver::new` computes the current worktree once.
5. **`containment/cwd.rs`**: `track` is `loom_track_cwd` with `_loom_cwd_segment`, over `parsed.commands`. Start directory: the payload cwd when it is an absolute existing directory, made physical, else `ctx.process_dir()`. Mapping from the shell: a separator sentinel is the command's `Terminator`; the shell's `&&` is `And`, `||` is `Or`, `|` is `Pipe`, `|&` is `PipeAmp`, `&` is `Background`, `;` and newline are `Semi` and `Newline`, end of input is `End`, and a command with a non-empty `redirects` ends at a redirection separator (the shell's `next` holds `<` or `>`). The shell's taint (a sentinel holding `(`, `)` or a backtick, or an empty one from an `sh -c` splice or a bare `$(`) is any command with `depth > 0`. `dirs[i]` is the directory held before command `i` is applied, `None` while the state is dead. A command changes directory when any of its words is `cd`, `pushd` or `popd`, or its first word is `eval`, `source` or `.`; that sets the state dead, and only a command whose words are exactly `cd <word>` (a plain word, not starting with `-`, resolved by `normalize_word` against the current directory), with no CDPATH mention in an earlier word, no taint, a previous terminator of `Semi`, `Newline`, `And` or none, and a following terminator that the shell's `next` rules accept, makes the state live again at the new directory. Port `_loom_cwd_segment` and the loop of `loom_track_cwd` branch by branch, including `_tc_unverified` (a `cd` behind `&&`, or before `&&` into a missing directory, may not have run, so the state dies at the first following terminator other than `And`); the rows of `containment-cwd-resolve.sh` decide any doubt.
6. **`git_target/mod.rs`** `runs_commit`: for each command with `program() == Some("git")`, skip leading `-` arguments; the eight value-taking global options `-C -c --git-dir --work-tree --namespace --attr-source --config-env --super-prefix` also skip their value (with no value word the scan stops); `commit` as the next argument is true.
7. **`git_target/scratch.rs`** `targets_scratch_only` as `loom_git_targets_scratch_only` with `_loom_git_scratch_tokens_safe` and `_loom_git_scratch_segment`: the token-level refusals, the allowed non-git command words (`cd mkdir true : echo printf touch ls pwd cat`), the `chain` counter (it grows after each command whose terminator is not `And`), `git init` handling with `_loom_git_init_target`, and at least one git command. A git command with redirects returns false.
8. **`git_target/repo.rs`**: `_loom_git_repo_in_scratch` and `_loom_git_no_repo` with `ctx.command_for("git")` (never a shell; `None` returns false), `GIT_DIR`, `GIT_WORK_TREE` and `GIT_COMMON_DIR` removed from the child's environment, `git -C <dir> rev-parse ...` as the shell runs it, stdin null, and `crate::process::run_bounded` with a 2 second deadline. A timeout is no proof: it returns false.
9. **Tests** beside the code in `tests.rs` per directory. Port every row named under Start from, one Rust test per behaviour; `Context::for_test` supplies `LOOM_SCRATCH_DIR`, `HOME`, `LOOM_WORKTREE_PATH`, `LOOM_HOOK_PATH` and the payload cwd, and `with_process_dir` the process directory. Add: payload cwd `/tmp` with a process directory inside a `.worktrees/<id>` tree gives `current_worktree` `Some`; a `LOOM_HOOK_PATH` directory holding a fake `git` script is the git that `git_target` runs. A test that needs a git repository builds it with the shared builder `crate::test_git` (`tests/test_support/git_repo.rs`: `TestRepo`, `git`, `git_command`), never with a local `fn git`/`run_git` helper, a `user.email` setting or `GIT_CONFIG_NOSYSTEM`: `cargo test --test test_git_guard_contracts` sweeps every test-code line of `src/` and fails on those three, and the only other way out is a `// bespoke-git-fixture: <reason>` line in the file. Tests that need a git repository are compiled, not run. Each file at most 360 lines, each function at most 45.

## Traps

- The two scratch rules are both fail-closed: when anything cannot be proved, the answer is `None` or false, never a guess.
- `$'\x67x'`, `'$LOOM_SCRATCH_DIR/x'` and `\$LOOM_SCRATCH_DIR/x` must not resolve into the scratch root: the first leaves a backslash in `value`, the other two set `literal_dollar` or leave `$` after the prefix is stripped.
- Mistake on file: a guard that judged relative paths against the hook's own directory blocked `cd web/src && sed ../../doc/x.md`; keep the directory per command.
- A scratch directory inside another repository: the chain's own `git init` still counts, a commit with no init in that directory does not (rows at lines 88-100 of the scratch test).
- `hooks::guard` must not import `crate::commands` or `crate::cli`.
- Everything pinned above is called only by C1a and C1c, which run after you: the build reports dead-code warnings for it until they finish. Add no `#[allow]`; report the warnings in your report.

## Done when

Every pinned item exists with its signature, every row named under Start from has a Rust test that fails when the rule is removed, and `cargo check --manifest-path loom/Cargo.toml --all-targets` is clean apart from dead-code warnings for items C1a and C1c have not used yet.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::paths
```
