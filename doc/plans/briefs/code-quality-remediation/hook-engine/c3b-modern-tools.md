# hook-engine / C3b: prefer-modern-tools

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

The advisory shell guard `prefer-modern-tools.sh` runs inside the binary as `loom hook run prefer-modern-tools`, with the warning texts, the once-per-session rule, the ledger file and the exit codes it has today. It never blocks a command. The shell script stays until a later worker deletes it; read it as the specification. Do not run the shell corpus; port its cases as unit tests.

## Files owned

All under `loom/src/hooks/guard/tools/`. A module with children is a directory with `mod.rs`.

- `mod.rs` (the registry file the foundation worker left): add only your `pub(crate) mod` line and your `Guard` row.
- Create `modern_tools/**` (`mod.rs` for `check`, `families.rs` for the family matchers, `warnings.rs` for the texts; split by responsibility, each file at most 360 lines).
- Never edit a file directly under `loom/src/hooks/guard/` or another group. The session ledger (`session_ledger.rs`) is finished by the foundation worker; do not copy it.

## Read only

Finished by the foundation worker (S1), pinned. Ignore compile errors in files you do not own: other units write them at the same time.

```text
crate::hooks::guard::registry::{Guard, OnBadPayload}   Guard { name, check, on_bad_payload, requires_env }
crate::hooks::guard::verdict::{Verdict, Unparsed, GuardFn}      Verdict::{Allow, Warn(String)}
crate::hooks::guard::context::Context
  var(name) -> Option<String>, tool_name(), command() -> Option<&str>, payload() -> &Value,
  parse() -> Result<&Parsed, Unparsed>, find_program(name) -> Option<PathBuf>   resolved on LOOM_HOOK_PATH, else PATH
  tests: Context::for_test(env: &[(&str, &str)], payload: Value)
crate::hooks::guard::session_ledger
  ledger_file(ctx: &Context, kind: &str) -> PathBuf; count(file: &Path, key: &str) -> usize; append(file: &Path, fields: &[&str])
crate::parser::shell_lex::{Parsed, Command, Redirect, Terminator, Word}
  Parsed { commands, .. }, Command { words, redirects, terminator, depth, heredocs, groups },
  Redirect { op, fd: Option<u32>, target: Option<Word>, glued }, Command::{effective, program, invokes, has_arg, args}
```

The entry prints a `Warn(text)` as `{"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":"LOOM_HOOK_WARN: <text>"}}` on stdout with exit 0, applies the advisory bad-payload rule itself (exit 0, no output) and treats an `Err(Unparsed)` as the plan's `[prefer-modern-tools/unparsed]` block. Your registry row uses `OnBadPayload::Allow`.

## Start from

- `loom-hooks/prefer-modern-tools.sh` (402 lines).
- Cases to port: `loom-hooks/tests/prefer-modern-tools-{cat,find,grep,grep-pipeline-filter,head-tail,ls,missing-rg-fd,quoted,quoted-payload,rg,sed,warn-once}.sh`. These test files are read only.

## Steps

1. **`modern_tools/`** (`pub(crate) fn check`). Advisory: it returns `Allow` or `Warn`, never `Block`. A non-Bash tool or an empty command allows. A command whose raw text matches `(^|[;&|[:space:]])loom[[:space:]]+(knowledge|memory)[[:space:]]` is skipped (match the raw text from `ctx.command()`, as the shell does; a text payload of those commands must never warn). Call `ctx.parse()?` after that skip; an unterminated quote is `Unparsed`, and the shell's regex fallback for it is not ported.
2. **Families** (`families.rs`). Check them in this order and stop at the first family whose rule matches: `grep`, `find`, `cat`, `sed`, `ls`, `head`, `tail`. For the matching family: when `session_ledger::count(file, family) > 0` (file from `session_ledger::ledger_file(ctx, "tools")`) return `Allow` without looking at later families; otherwise `session_ledger::append(file, &[family])` and return one `Warn`. A command is found by `Command::invokes(name)` (effective command word by basename, so `/usr/bin/grep` matches and `rg` never does); for `grep`, `cat`, `ls`, `head` and `tail` the first command that invokes the name is the one judged (the shell's `_pmt_find_segment`). Rules:
   - `grep`: any grep invocation, unless it is a pipeline filter (`_pmt_grep_is_pipeline_filter`): some command whose first word is `grep`, `/usr/bin/grep` or `/bin/grep` directly follows a command whose terminator is `Terminator::Pipe` (not `Or`, not `PipeAmp`), and the first grep command has at most one non-flag argument (`Command::args` words not starting with `-`). So `grep x; a | grep y` is judged on `grep x`'s operands.
   - `find`: any find invocation.
   - `cat`: exactly one non-flag argument and `redirects` empty (any `<` or `>` form belongs to the segment and disables the rule; a redirect on a later command does not).
   - `sed`: any command of the line that invokes sed with an argument that is `-i` followed by anything, or `--in-place` followed by anything (every sed command is checked, as `loom_tokens_cmd_has_arg` does).
   - `ls`: at least one non-flag argument.
   - `head` and `tail`, each on its own: a file operand, found by walking the arguments: `-n`, `-c`, `--lines`, `--bytes` skip themselves and the next word, any other `-x` word is skipped, the first bare word is a file; none means reading a pipe.
   Warning texts are the shell's, byte for byte (`prefer-modern-tools.sh` lines 300-385). `grep` with no `rg` on `PATH` and `find` with no `fd` on `PATH` (`ctx.find_program("rg")` and `ctx.find_program("fd")`, which search `LOOM_HOOK_PATH`, else `PATH`, as the shell's `command -v` under `PATH="${LOOM_HOOK_PATH:-$PATH}"`; never `std::env::var("PATH")`) get the "is not installed" text instead of the STOP text; the family is still marked warned.
3. **Register** in `tools/mod.rs`: `pub(crate) mod modern_tools;` and `Guard { name: "prefer-modern-tools", check: modern_tools::check, on_bad_payload: OnBadPayload::Allow, requires_env: &[] }`, importing `OnBadPayload` next to `Guard`.
4. **Tests** in `tests.rs` beside the code: every warn and allow case of the shell tests above, including the warn-once behaviour (two `cat file.txt` calls in one session give one warning), the missing `rg` and `fd` texts (a `LOOM_HOOK_PATH` temp directory without `rg` gives the "is not installed" text even when `PATH` holds one), `sed -n p f; sed -i s/a/b/ f` advising, and the quoted-payload cases (`echo "grep foo"` allows). Use `Context::for_test` and a `tempfile` directory passed through `TMPDIR`, with `LOOM_WORK_DIR` unset, so no test touches the host's temp ledger. Each file at most 360 lines, each function at most 45.

## Traps

- The ledger file is shared with shell code that stays: use `session_ledger::ledger_file(ctx, "tools")`; never build the path yourself.
- The shell's raw-text scans for pipeline and redirect detection go away; use `Command::terminator` and `Redirect`.
- A pure pipeline filter (`ps aux | grep foo`) must not warn; `grep foo file.txt` must. One call produces at most one warning: the first matching family decides, even when it is already warned.
- Quoted words never match: `echo "grep foo"` and a JavaScript `ARR.find(..)` inside a quoted argument allow.
- The entry, not the guard, handles a bad payload.
- Dropped on purpose: `PREFER_MODERN_TOOLS_DEBUG` (no debug output in the hook path) and the jq-missing path.

## Done when

The guard is reachable through `loom hook run prefer-modern-tools`; every family has a warn test and an allow test, and the second `cat file.txt` in one session returns no warning.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::tools
```
