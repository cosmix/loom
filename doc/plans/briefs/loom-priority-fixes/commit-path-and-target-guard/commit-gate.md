# Brief: commit-gate

Stage `commit-path-and-target-guard` of `doc/plans/PLAN-loom-priority-fixes.md` (in-process stage commit gated). Unit tier: codex astra, algorithmically hard (a security-sensitive trust check), effort xhigh.

## Rules you must follow (quoted; you have no CLAUDE.md and no skills)

- No git commands, no `.loom/` paths, no `loom memory`, no `loom stage ...`. The orchestrator commits.
- Compile with `cargo check --manifest-path loom/Cargo.toml --all-targets`. Run NO tests that build git fixtures. Format your files with `rustfmt --edition 2021 loom/src/commands/stage/commit.rs loom/src/commands/stage/commit/operator_proof.rs loom/src/relay/emit.rs`.
- Production files stay under 400 lines and functions under 50 lines; leave a 10 percent margin after formatting. No placeholders, stubs, TODO markers or commented-out code. No mention of any AI tool in code or comments. Comments state non-obvious constraints only.
- A CLI placeholder in a rustdoc comment goes in backticks. Literal braces inside `format!` are doubled. Edit no test file and no file outside "Files you own".

## Why

`loom stage commit` has three ways into `commit_in_process`: `RelayMode::NoScratch` (session id set, scratch directory unset), `RelayMode::Operator` reached by `env -u LOOM_SESSION_ID`, and `RelayMode::Operator` reached by a session that sets `LOOM_HOOK_CONTEXT=1` (`relay/emit.rs` `mode`). You close all three: `NoScratch` refuses; `Operator` needs proof it runs in the operator's shell, a readable non-empty `user.token`. Every session capsule denies reading that file; the operator shell reads it for every daemon request.

## Files you own (write)

- `loom/src/commands/stage/commit.rs`
- `loom/src/commands/stage/commit/operator_proof.rs` (new)
- `loom/src/relay/emit.rs` (doc comments only)

## Read-only

`loom/src/commands/stage/commit/tests.rs` (a Claude worker edits it later), the `native_gate_tests` module at the bottom of `commit.rs` (a Claude worker edits it after you return: do not edit it, and do not worry that it fails once your gate lands), the frozen contract `loom/tests/commit_gate_contracts.rs` (may not exist yet; never create or edit it), `loom/src/daemon/server/tokens.rs` (`read_user_token`, re-exported as `crate::daemon::read_user_token`), `loom/src/fs/work_dir.rs` (`WorkDir::new`, `root`, `main_project_root`), `loom/src/commands/stage/complete_relay.rs` (the `NoScratch` refusal wording and early placement to mirror), `loom/src/daemon/rpc.rs` `user_credential` (why a worktree agent cannot read the token).

## Interfaces pinned

- `pub(super) fn require_operator_token(cwd: &Path) -> anyhow::Result<()>` in `commands/stage/commit/operator_proof.rs`, declared `mod operator_proof;` in `commit.rs`. Do not edit `commands/stage/mod.rs`.
- Refusal texts (tests pin them, copy exactly; `{stage_id}` and `{state_root}` are format arguments, `{state_root}` printed with `.display()`):
  - `NoScratch`: `This session cannot relay a commit (no LOOM_SCRATCH_DIR), and a session never commits in-process. Run loom stage commit {stage_id} from a shell that keeps the session's environment, or from the operator shell; loom stage retry {stage_id} starts a session that can. Nothing was committed.`
  - token: `loom stage commit without a session needs the operator's credential: {state_root}/user.token is not readable from this shell, so the commit was not made. A session that unset LOOM_SESSION_ID cannot read it. Run the command in the operator shell. Nothing was committed.`

## Steps

1. `commit_with` in `commit.rs`. Order: `validate_message(message)?`, the existing session-stage mismatch check, then a new private `fn admit(stage_id: &str, relay_mode: RelayMode, cwd: &Path) -> Result<Option<RelayContext>>` BEFORE `ensure_no_native_workers`: `RelayMode::NoScratch` bails with the `NoScratch` text; `RelayMode::Operator` calls `operator_proof::require_operator_token(cwd)?` and returns `Ok(None)`; `RelayMode::Relay(context)` returns `Ok(Some(context))`. Then the native-worker gate as today, then dispatch on the `Option`: `Some(context)` -> `relay_commit(..)`, `None` -> `commit_in_process(..)`. No `unreachable!` and no dead match arm. Keep the message check first: tests call the Operator mode in a directory that is no repository and expect the message error text.
2. `operator_proof.rs`: module doc one line. `pub(super) fn require_operator_token(cwd: &Path) -> Result<()>`: `let main_root = WorkDir::new(cwd)?.main_project_root().with_context(|| format!("could not resolve the main project root from {}", cwd.display()))?;` then `let state_root = WorkDir::new(&main_root)?.root().to_path_buf();` then `match crate::daemon::read_user_token(&state_root) { Some(token) if !token.is_empty() => Ok(()), _ => bail!(<token text>) }`. Do NOT use `project_root()`: in a stage worktree `.loom/work` is a symlink, `project_root()` is the worktree itself, and `read_user_token` opens the state root with `O_NOFOLLOW`, so the operator would be refused. `main_project_root()` follows the link, canonicalizes and returns the main repository. Never compare the token, parse it, log it or contact the daemon: a readable non-empty file is the whole proof.
3. `relay/emit.rs` doc comments only: the `RelayMode::NoScratch` variant doc says host-run commands such as `loom check`, `loom stage complete` and `loom stage commit` refuse; the `RelayMode::Operator` variant doc adds that `loom stage commit` makes its in-process commit only when `user.token` is readable from the shell.

Done when `cargo check --manifest-path loom/Cargo.toml --all-targets` compiles `commit.rs`, `operator_proof.rs`, `emit.rs` (test-module failures that come from the gate itself are reported, not fixed), `rustfmt` leaves no diff, and `rg -n 'require_operator_token' loom/src` shows the definition and the call in `commit_with`.

## Traps

- Hooks that carry `hook_context` get `RelayMode::Operator`; no hook runs `loom stage commit`. Do not special-case hooks.
- A temporary directory that is no repository must still reach the message check first; the token check comes after it.
- `commit_in_process` itself stays unchanged.
- 400-line cap on `commit.rs` (261 lines now, tests included in that count). Function cap 50 lines.

## Report

Files changed; the compile result; the final structure of `commit_with`; anything unresolved. No git commands, no commit.
