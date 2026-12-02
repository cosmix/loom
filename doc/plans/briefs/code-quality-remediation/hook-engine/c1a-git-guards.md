# hook-engine / C1a: commit-filter

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

The shell guard `commit-filter.sh` runs inside the binary as `loom hook run commit-filter`, with the rules, messages, exit codes and block-ledger rows it has today. The shell script stays until a later worker deletes it; read it as the specification. Do not run the shell corpus under `loom-hooks/tests`; port its cases as Rust unit tests. The git-target rules (`git commit` recognition and the scratch-repository exemption) were written by unit C0 and are already on disk; you call them.

## Files owned

All under `loom/src/hooks/guard/git/`. A module with children is a directory with `mod.rs`.

- `mod.rs` (the registry file the foundation worker left): add `pub(crate) mod commit_filter;` and one `Guard` row. Keep `git_add` and its row as they are.
- Create `commit_filter/**`.
- Never edit `git/git_add.rs`, any file directly under `loom/src/hooks/guard/`, `loom/src/hooks/guard/paths/`, or another group.

## Read only

Finished by the foundation worker (S1) and by unit C0, pinned. Ignore compile errors in files you do not own: other units write them at the same time.

```text
crate::hooks::guard::registry::{Guard, OnBadPayload}   Guard { name, check, on_bad_payload, requires_env }
crate::hooks::guard::verdict::{Block, Pinned, Verdict, Unparsed, GuardFn}
  Block::new(rule, msg), Block::under(guard, rule, msg), .with_subject(s), .with_tool(t)
  Verdict::{Allow, Warn(String), Block(Block), Pinned(Pinned)}
crate::hooks::guard::context::Context
  var(name) -> Option<String>, tool_name(), command() -> Option<&str>, cwd() -> Option<&str>,
  payload() -> &Value, parse() -> Result<&Parsed, Unparsed>, is_subagent(), in_live_session()
  tests: Context::for_test(env: &[(&str, &str)], payload: Value), with_subagent(bool), with_live_session(bool)
crate::parser::shell_lex::{Parsed, Command, Redirect, Terminator, Word, ParseError}
  Parsed { commands, literal_dollar }; Command { words, redirects, terminator, depth, heredocs, groups }
  Redirect { op, fd: Option<u32>, target: Option<Word>, glued }; Word { raw, value, quoted, expands, substitutions }
  Command::{effective, program, invokes, has_arg, has_arg_pair, args}, Word::is_plain,
  Parsed::{has_plain_word(pred), pipeline(index) -> Vec<usize>}
crate::hooks::guard::paths::git_target                          (unit C0)
  fn runs_commit(parsed: &Parsed) -> bool
  fn targets_scratch_only(ctx: &Context, parsed: &Parsed) -> bool
```

The entry prints `[<name>/<rule>]` then `message` verbatim: a message that continues line 1 starts with a space, one that starts a second line starts with `\n`. It writes the block-ledger row for every `Block`, so a guard never calls the ledger. `OnBadPayload::Block` is the value for your row. `loom/src/hooks/guard/git/git_add.rs` shows the shape of a guard and its tests.

## Start from

- `loom-hooks/commit-filter.sh` (463 lines): the rule order, `is_git_commit_command` (line 236), `scratch_git_only` (line 245), the attribution checks.
- Cases to port: `loom-hooks/tests/commit-filter-quoted-payload.sh`, `commit-filter-session-git-commit.sh`, and lines 149-178 of `commit-filter-scratch-repo.sh` (the rule-name rows and the subagent rows; the scratch-targeting rows belong to C0), `loom/tests/integration/hooks_commit_filter*.rs`, `loom/tests/hook_false_positive_contracts.rs` (the commit-filter cases). These files are read only; another worker retargets them.

## Steps

1. **`commit_filter/mod.rs`**: `pub(crate) fn check(ctx: &Context) -> Result<Verdict, Unparsed>`. Only a Bash call with a non-empty command is judged. Rules, in the order the shell checks them, each in its own child file when the module would pass 360 lines (`isolation.rs`, `roles.rs`, `attribution.rs`):
   - `isolation-bypass` (applies to every caller), reason `unsetting LOOM_MAIN_AGENT_PID (the subagent-detection gate)` when a command that `invokes("unset")` has the argument `LOOM_MAIN_AGENT_PID` (`gate_var_unset_intent`), or when any command's words hold a `-u` word directly followed by a `LOOM_MAIN_AGENT_PID` word (the `env -u NAME` form; scan `Command::words`, since `effective` unwraps `env`); otherwise reason `wrapping git/loom in eval (hides the command from isolation checks)` when a command `invokes("eval")` and the stripped text matches `(?i)(^|[\s;&|("'])git(\s|$)` or `(?i)loom\s+stage\s+complete` (`mentions_git_or_loom_raw`). The stripped text is the `raw` of every word of every command joined by single spaces, skipping the word after a `-m` or `--message` word and every `--message=` word (heredoc bodies are already absent from words): the shell's `strip_embedded_content`. A plain `eval "loom status"` allows.
   - `subagent-git`: `ctx.is_subagent()` and any of: `git commit` (`git_target::runs_commit`) or a command that invokes `git` with `has_arg_pair("add", x)` for `x` one of `-A`, `--all`, `.` (adjacent effective arguments, as `loom_tokens_cmd_has_arg_pair 'git' 'add' '-A|--all|\.'`), both lifted when `git_target::targets_scratch_only` holds (the shell's `scratch_git_only`, computed once per call); `loom stage commit` (`has_arg_pair("stage", "commit")` on a command that invokes `loom`); or variable indirection (`indirection_intent`): some plain word matches `^[A-Za-z_][A-Za-z0-9_]*=["']?(git|commit)["']?$` and some plain word holds a `$` (`c=commit; git $c`).
   - `subagent-complete`: a subagent running `loom stage complete` (`has_arg_pair("stage", "complete")` on a command that invokes `loom`).
   - `no-git-commit`: with `LOOM_STAGE_ID` and `LOOM_SESSION_ID` set and `LOOM_HOOK_CONTEXT` not `1`, any caller running `git commit`, unless `git_target::targets_scratch_only` holds (a subagent's `git commit` already stopped at `subagent-git`).
   - `ai-attribution`: runs only when the line runs `git commit` (`git_target::runs_commit`) or `loom stage commit`, so the messages of both are scanned. Checks 1 to 9 of the shell, in order, first match names the `Reason:` line, each a case-insensitive regex with `\b` word boundaries exactly as the shell's `grep -qiE` patterns (`(?i)` in the `regex` crate), on the raw command text from `ctx.command()` (trailers, `--trailer`, `Signed-off-by`, `--author`, `GIT_AUTHOR_EMAIL`, `GIT_COMMITTER_EMAIL`, `git -c trailer.*`, "Generated with" text). Quotes must not hide a trailer, so this check never reads `Word` values.
   Dropped on purpose, with no replacement: `LOOM_HOOK_DEBUG` and `COMMIT_FILTER_DEBUG` (no debug output in the hook path) and the jq-missing fail-closed path (the binary needs no `jq`).
   Call `ctx.parse()?` after the gates that need no parse; the shell's regex fallback for an unterminated quote is not ported: an unterminated quote is `Unparsed`. Messages byte for byte from the shell, including the leading space or `\n` the entry's framing needs.
2. **Register** in `git/mod.rs`: the line `pub(crate) mod commit_filter;`, `OnBadPayload` imported next to `Guard`, and the row `Guard { name: "commit-filter", check: commit_filter::check, on_bad_payload: OnBadPayload::Block, requires_env: &[] }` after the git-add-guard row.
3. **Tests** beside the code in `tests.rs`: one per blocking rule and per case the shell tests allow, built on `Context::for_test`. A test that needs a git repository fixture is compiled, not run. The `git_target` result is a pure call, so tests that do not touch scratch need no fixture. Each file at most 360 lines, each function at most 45.

## Traps

- `ctx.is_subagent()` already falls back to the process tree for an unknown caller; do not reimplement it.
- A missing `tool_name` is `bad-payload` in the entry, not in the guard.
- The scratch exemption lifts only the `git commit` and `git add` parts of `subagent-git` and `no-git-commit`; `loom stage commit`, a subagent's `loom stage complete`, `isolation-bypass` and `ai-attribution` still block in a scratch repository.
- `.work` is gone from the shell after the removals stage; use `.loom/work` only.
- Every `LOOM_*` read goes through `ctx.var`, never `std::env`, so `Context::for_test` controls it.

## Done when

The guard is reachable through `loom hook run commit-filter`, and every rule above has a unit test that fails when the rule is removed.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::git
```
