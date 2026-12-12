# Brief: preflight-core

Stage `tmux-and-hook-preflight` of `doc/plans/PLAN-loom-priority-fixes.md`; design in `stage.md` beside this file ("Design", "Differs from the proposal", INVARIANTS). You are a Codex worker. Run as two sequential jobs on one tree: job A (trust split), then job B (working-directory rule). Each job is one concern and must finish inside 1500 s. Siblings `tmux-spawn`, `dry-run-bind` and the Claude worker `preflight-tests` own other files: do not touch them.

## Rules you must follow (Codex opens no CLAUDE.md)

- No `git`, no `.loom/` path, no `loom memory` or `loom knowledge` writes.
- Production files stay under 400 lines, functions under 50 lines, impl blocks under 300.
- No placeholders, no `todo!`, no stub bodies. No backwards-compatibility shims.
- No new dependency. No personal data or machine paths in code or comments.
- Doc comments (`///`, `//!`) are checked with `RUSTDOCFLAGS="-D warnings"`: intra-doc links must resolve.
- Comment non-obvious constraints; give a deliberate limit a revisit condition.
- Run no test that needs a fixture or the whole suite; compile and format only (commands below).

## Files you own (write)

- `loom/src/sandbox/config/preflight/hook_commands.rs`
- `loom/src/sandbox/config/preflight/hook_commands/paths.rs`
- `loom/src/sandbox/config/preflight/hook_commands/trust.rs` (new)
- `loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs` (new)
- `loom/src/sandbox/config/preflight/hook_commands/walk.rs` (new)
- `loom/src/sandbox/config/preflight/exec_wrappers.rs`
- `loom/src/commands/run/confinement.rs`

## Read-only

- Frozen contracts, never edit: `loom/src/sandbox/config/preflight/hook_trust_contract_tests.rs`, `loom/src/commands/run/tests/hook_cwd_contracts.rs`. `preflight.rs` and `commands/run/tests/mod.rs` already carry their `mod` lines.
- Test files owned by `preflight-tests`: `tests_hook_commands.rs`, `tests_hook_arguments.rs`, `tests_hook_registrations.rs`, `tests_hook_cwd.rs` (they will not compile against your change until that worker updates them; use `cargo check --lib` only).
- `loom/src/parser/shell_lex.rs` (`lex`, `Token`, `simple_commands`, `Word`): do not edit.
- `loom/src/sandbox/control_surfaces.rs` (`session_writable_roots` lists the repository root first).
- `doc/loom/knowledge/mistakes/sandbox-protected-hooks-dir.md` section "Extending the Check 5 Program Denylist Was Proposed as a Fix": do not extend the program tables, build no trust-once flow.

## Step 0 (before any code, no network needed)

Read `claude --help` for `--setting-sources` and `--settings`, and the Claude Code hooks and settings documentation if reachable. If it shows a key or flag that drops the user and project hooks while keeping `--settings` hooks AND user agents and skills, stop and report without writing code. Otherwise continue; record the result in your report.

## Interfaces pinned

```rust
// hook_commands/trust.rs, re-exported from hook_commands.rs as `pub(crate) use trust::HookTrust;`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HookTrust { Operator, Repository }

// hook_commands.rs
pub(crate) struct HookDocument { pub label: String, pub settings: Value, pub trust: HookTrust }
pub(crate) struct HookScan<'a> { /* existing fields */ pub session_cwd_root: Option<&'a Path> }
pub(crate) fn hook_documents(repo_root: &Path, home: Option<&Path>) -> Vec<HookDocument>; // unchanged signature
pub(crate) fn scan_hook_registrations(scan: &HookScan<'_>) -> HookFindings;               // unchanged signature

// exec_wrappers.rs
pub(super) struct Reason { /* text: Cow<'static, str>, proven: bool */ }
// From<&'static str>, From<String> (unverifiable); Reason::writable(String) (proven); is_proven(&self); Display

// hook_commands/walk.rs
pub(super) struct Walk { pub targets: Vec<PathBuf>, pub proven: Vec<Reason>, pub unverified: Vec<Reason> }

// hook_commands/session_cwd.rs
pub(super) const CWD_DIRECTED: [(&str, &str); N];
pub(super) enum HookCwd { Session, Fixed(PathBuf), Unknown }
pub(super) fn next_cwd(cwd: HookCwd, words: &[&Word], scan: &HookScan<'_>) -> HookCwd;
pub(super) fn cwd_directed(name: &str, cwd: &HookCwd, session_cwd_root: Option<&Path>, roots: &WritableRoots) -> Option<Reason>;
```

`HookFindings { refusals, warnings }` and `preflight.rs`'s `pub(crate) use hook_commands::{hook_documents, scan_hook_registrations, HookFindings, HookScan};` stay.

## Job A: trust split

1. `exec_wrappers.rs`: turn `pub(super) type Reason = Cow<'static, str>` into the struct above. Every existing `.into()` and `?` site must compile unchanged. `cargo check` clean before touching the walk.
2. `paths.rs`: `under_root` returns `Reason::writable(..)`. Errors of `check_argument_paths` and `check_assignment_path` are proven. `locate_word` and the other `Err("...".into())` sites stay unverifiable.
3. Move `command_targets`, `simple_targets`, `program_targets`, `interpreter_targets`, `env_command`, `program_index` and `check_assignment` into `walk.rs`, returning a `Walk` instead of `Result<Vec<PathBuf>, Reason>`. Rules: a simple command that cannot be followed records its reason and the loop moves to the next one (so `cd /x && <writable>/hook.sh` keeps the writable hit); for a `SELF_DIRECTED` or unsupported program (`check_followable` fails) still locate the program word on PATH and still run `check_argument_paths` over its arguments; stop only the branch whose inner command is unknown (wrapper without a command, interpreter reading stdin). Keep the nesting limit; hitting it is unverifiable. Do not copy the current `continue` on an `Err` in `scan_hook_registrations`: it discards every target found before the failure.
4. `trust.rs`: `HookTrust`, and the function turning one hook's `Walk` into findings. Proven reasons and targets under a writable root refuse for any trust, with today's wording. Unverified reasons: `Repository` refuses with today's text (`hook `E` in L cannot be verified: R. Use a literal executable and script path or move the logic into a protected script.`); `Operator` gets ONE warning per hook: ``hook `<event>` in <label> runs a command loom cannot verify (<reason>); loom runs it as written. It runs unsandboxed in every session, so anything it executes from the checkout is code a session could have written. Remove it or keep it knowingly.`` Keep the hard-link warning.
5. `hook_documents`: `R/.claude/settings.json` is `Repository`, `~/.claude/settings.json` is `Operator`; delete the `settings.local.json` entry and fix the doc comment (the two documents every loom session runs). Trust never comes from the command text.
6. Module doc of `hook_commands.rs`: the scan is incomplete (plugin hooks, MCP launchers, `statusLine`, `apiKeyHelper`, managed settings are unread).
Acceptance: `cargo check --manifest-path loom/Cargo.toml --lib` clean.

## Job B: working-directory rule (starts on job A's tree)

1. `session_cwd.rs`: `CWD_DIRECTED` with exactly these entries unless a tool's own documentation shows it reads nothing from its working directory (then drop it and report): `npx`, `bunx` (`node_modules/.bin`, `.npmrc`); `bun` (`package.json`, `bunfig.toml`); `npm`, `pnpm`, `yarn` (`package.json`, `.npmrc`); `uv`, `uvx` (`uv.toml`, `pyproject.toml`, `.python-version`); `poetry` (`pyproject.toml`); `tox` (`tox.ini`); `nox` (`noxfile.py`); `make` (`Makefile`); `just` (`justfile`); `cargo` (`rust-toolchain.toml`, `.cargo/config.toml`); `go` (`go.mod`, `go.work`); `gradle` (`settings.gradle`); `mvn` (`.mvn/`); `rake` (`Rakefile`); `dotnet` (`global.json`, `*.csproj`). Entries stay in `SELF_DIRECTED`: the cwd check runs first, so the proven reason is recorded before the unverifiable one. The table spans every ecosystem; do not narrow it to one.
2. `next_cwd`: `cd` with one operand absolute after the expansions `paths::expand` already knows (`~`, `$HOME`, `${HOME}`, `$CLAUDE_PROJECT_DIR`, bare or as a prefix) gives `Fixed(resolved(path))` (the repository's `resolved()` follows symlinks, so a link into a writable root is judged by its target); one relative literal operand keeps the current value; any other `cd` (no operand, `-`, `$VAR`, a substitution, several operands, a flag) gives `Unknown`; a non-`cd` command keeps the value.
3. Separators: `simple_commands` drops them, so split the lexed tokens yourself in `session_cwd.rs`. A `Fixed` or `Unknown` value carries across `;` (a newline lexes as `;`) and `&&` only. After `||`, `|`, `|&` or `&` the next command starts from `Session` (`cd /d || npx x` and `cd /d | npx x` run `npx` in the original directory). Inline shell code (`sh -c`) starts from the enclosing `HookCwd`.
4. `cwd_directed`: `Reason::writable(..)` when `name` (the program's basename, whatever path started it; `/usr/bin/npx` still reads `./node_modules/.bin`) is listed and the cwd is `Session` with `session_cwd_root` under a writable root, or `Unknown`, or `Fixed(p)` with `p` under a writable root. Text: `` `<name>` reads what it runs from <files> in the hook's working directory, which in a stage session is the stage worktree under the session-writable root <root>; start the hook with `cd <a fixed directory outside every writable root> &&` ``. Never suggest running it by absolute path.
5. `walk.rs`: `program_targets` calls `cwd_directed` before `check_followable` for every program it reaches, including through `env`, wrappers and inline shell. A wrapper that changes directory itself (`env -C`, `make -C`) is not followed: the enclosing value stays and the rule refuses it.
6. `HookScan` gains `session_cwd_root: Option<&'a Path>`. `commands/run/confinement.rs` passes `Some(host.repo_root)`. `None` means the session directory is not known to be writable.
Acceptance: `cargo check --manifest-path loom/Cargo.toml --lib` clean; `hook_commands.rs` under 400 lines.

## Patterns

- `hook_commands/paths.rs::check_assignment_path`: how a path proven under a writable root is worded. `sandbox/config/preflight/unix_sockets.rs` for how refusals name their origin; do not copy its flag.
- Do not copy `check_followable`'s whole-command bail: the new checks record a reason and let the walk continue.

## Traps

- Pinned wording read by tests: `cannot be verified`, `session-writable root`, `names no command`, `shell builtin \`cd\``, `not found on PATH`.
- A proven reason never downgrades because another word of the command is unverifiable.
- `HookFindings::default()` equality is asserted: an inert builtin such as `echo done` yields neither refusal nor warning.
- `mistakes/plan-authoring.md` "Treating this repository's conventions as loom's product behaviour": the table covers every ecosystem's resolver; do not hard-code this repository's tools.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
rustfmt --edition 2021 --check loom/src/sandbox/config/preflight/hook_commands.rs loom/src/sandbox/config/preflight/hook_commands/paths.rs loom/src/sandbox/config/preflight/hook_commands/trust.rs loom/src/sandbox/config/preflight/hook_commands/session_cwd.rs loom/src/sandbox/config/preflight/hook_commands/walk.rs loom/src/sandbox/config/preflight/exec_wrappers.rs loom/src/commands/run/confinement.rs
```

## Report

Files changed; step 0 result; the final `CWD_DIRECTED` table with the documentation checked for each entry and any dropped; the final `Reason` and `Walk` shape in one paragraph; line counts of `hook_commands.rs` and `walk.rs`; anything unresolved.
