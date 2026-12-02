# hook-engine / C3a: poll-guard with the read-discipline and progress rules

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

The shell guard `poll-guard.sh` runs inside the binary as `loom hook run poll-guard`, with the warnings, denials, ledger files and block-ledger rows it has today. The shell libraries other scripts still source (`_progress-classification.sh`, `_read_discipline.sh`, `_read_ledger.sh`) stay in the tree; the Rust code is a port of the parts poll-guard uses, not a replacement. Read the shell as the specification. Do not run the shell corpus; port its cases as unit tests.

## Files owned

All under `loom/src/hooks/guard/discipline/`. A module with children is a directory with `mod.rs`.

- `mod.rs` (the registry file the foundation worker left): add only your `pub(crate) mod` lines and your `Guard` row.
- Create `poll_guard/**` (the guard), `progress/**` (port of `_progress-classification.sh`) and `read_discipline/**` (port of the read rules of `_read_discipline.sh` and `_read_ledger.sh`).
- Never edit a file directly under `loom/src/hooks/guard/` or another group. The session ledger (`session_ledger.rs`) is finished by the foundation worker; do not copy it.

## Read only

Finished by the foundation worker (S1), pinned. Ignore compile errors in files you do not own: other units write them at the same time.

```text
crate::hooks::guard::registry::{Guard, OnBadPayload}   Guard { name, check, on_bad_payload, requires_env }
crate::hooks::guard::verdict::{Block, Verdict, Unparsed, GuardFn}
  Block::new(rule, msg), Block::under(guard, rule, msg), .with_subject(s), .with_tool(t)
  Verdict::{Allow, Warn(String), Block(Block)}
crate::hooks::guard::context::{Context, Ancestry}
  var(name) -> Option<String>, tool_name(), command() -> Option<&str>, cwd() -> Option<&str>, session_id() -> Option<&str>,
  process_dir() -> Option<&Path>, payload() -> &Value, run_in_background() -> bool, parse() -> Result<&Parsed, Unparsed>,
  is_subagent(), in_live_session(), main_agent_ancestry() -> Ancestry { Yes, No, Unknown },
  hook_path() -> String (LOOM_HOOK_PATH, else PATH), find_program(name) -> Option<PathBuf>,
  command_for(name) -> Option<std::process::Command>   both resolve on hook_path() and set it as the child's PATH
  tests: Context::for_test(env: &[(&str, &str)], payload: Value), with_subagent(bool), with_live_session(bool),
         with_ancestry(Ancestry), with_process_dir(path)
crate::hooks::guard::session_ledger
  MAX_ROWS = 300; sanitize_id(raw: &str) -> String
  ledger_file(ctx: &Context, kind: &str) -> PathBuf; ledger_file_for(ctx: &Context, kind: &str, agent: &str) -> PathBuf
  count(file: &Path, key: &str) -> usize; append(file: &Path, fields: &[&str])
crate::parser::shell_lex::{Parsed, Command, Redirect, Terminator, Word}
  Command { words, redirects, terminator, depth, heredocs, groups }, Command::{effective, program, invokes, has_arg, args},
  Redirect { op, fd: Option<u32>, target: Option<Word>, glued },
  Word::is_plain, Parsed::pipeline(index) -> Vec<usize>   member indices at the command's depth, in order
```

The entry prints `[<name>/<rule>]` then `message` verbatim (a message that continues line 1 starts with a space), writes the block-ledger row for every `Block` and prints a `Warn` as one `LOOM_HOOK_WARN` JSON on stdout with exit 0. Your registry row uses `OnBadPayload::Allow`: this guard fails open on a bad payload.

## Start from

- `loom-hooks/poll-guard.sh` (340), `loom-hooks/_progress-classification.sh` (269), `loom-hooks/_read_discipline.sh` (355; the part from `_loom_file_line_count` on, `loom_read_discipline_check`, `loom_hook_note_warn`, `loom_hook_emit_warns`, `loom_hook_deny_or_warn`), `loom-hooks/_read_ledger.sh` (319; `loom_read_deny_once` at line 296 and the sibling-read helpers), `loom-hooks/_containment.sh:24-42` (`loom_deny_enabled`, `loom_read_gate_enabled`), `loom-hooks/_common.sh:150-175` (`_loom_hooks_setting_is`).
- Cases to port: `loom-hooks/tests/{poll-guard-subagents-list,poll-guard-subagent-waits,poll-guard-git-pathless}.sh`, `loom/tests/integration/hooks_poll_guard*.rs`, `loom/tests/integration/hooks_read_guard*.rs`, `loom/tests/read_gate_contracts/` (the ledger side shared with `read-guard.sh`). These test files are read only.

## Steps

1. **`read_discipline/`**: port `loom_read_discipline_check`, `loom_read_deny_once` with `_loom_read_denial_record`, the line-count and outline-coverage helpers, the skip-extension and exempt-path rules, `_loom_read_gate_live` and the settings reads. Each item below is a step; nothing in these shell functions is dropped unless named here.
   - Outline: `loom map --outline <path>` runs as `LOOM_BIN` when it is an absolute executable, else `ctx.command_for("loom")` (resolved on `LOOM_HOOK_PATH`, else `PATH`; `None` means no outline), with `LOOM_HOOK_CONTEXT=1` and `PATH` set to `ctx.hook_path()`, stderr null, through `crate::process::run_bounded` with a 2 second deadline; a timeout means no outline.
   - Settings: `deny_enabled` is true only when a `[hooks]` table in `$LOOM_WORK_DIR/config.toml` holds exactly `deny_enabled = true`; `read_gate` is on unless it holds exactly `read_gate = false`. Port the line-oriented rule of `_loom_hooks_setting_is`, not a TOML parse (any doubt means the answer the shell gives).
   - First-read deny: the first whole read of a large outlined file denies only when `_loom_read_gate_live` holds: `LOOM_STAGE_ID` and `LOOM_MAIN_AGENT_PID` set, `ctx.main_agent_ancestry() == Ancestry::Yes` (`Unknown` warns), and `read_gate` on. A repeat this agent was already denied (a row for the absolute path in the `read-denials` ledger, `session_ledger::ledger_file(ctx, "read-denials")`) passes silently before the outline runs. A first read with an outline is recorded in `read-denials` and denied only when the record is proved: the ledger holds fewer than `session_ledger::MAX_ROWS` lines before the append and `session_ledger::count` finds the row after it; otherwise it warns. The deny is `Block::under("read-discipline", "first-read", ..)` with `.with_tool("Bash")` and `.with_subject(<path>)`, message ` ⛔ BLOCKED: <rule 1 text>` plus `\nRepeating this read is allowed if you need the whole file.` (the shell's `printf` after the tag). Read ledger rows go through `session_ledger` with kind `reads`.
   - Exemptions as the shell: skill files (`_loom_is_skill_md_path`: the five `.claude`, `.codex` and `.agents` path patterns, plus `$CODEX_HOME/skills/*/SKILL.md` and `$CODEX_HOME/loom-skill-catalog/*/SKILL.md` through `ctx.var`), `doc/loom/knowledge/INDEX.md` (`_loom_is_knowledge_index_path`), control inputs (`_loom_path_is_control_input`), the read-gate exemptions (`_loom_is_read_gate_exempt`), and the tier-1 knowledge-path warning text. Decision: the shell's `BASH_SOURCE` install-root branch of `_loom_is_skill_md_path` has no binary counterpart and is not ported; a skill under a custom root outside those patterns warns like any large file.
   - Sibling advisory (`_loom_read_sibling_request`, `_loom_sibling_ledgers`, `_loom_sibling_full_read`): other agents' `reads` ledgers in the same directory, newest first, at most the shell's limit, skipping names that start with `_` and anything not a regular non-symlink file; `full` rows of the path stamped no earlier than the file's mtime. This reader lives in `read_discipline/**` and only reads TSV rows; writes still go through `session_ledger`.
   - Relative paths resolve against `ctx.process_dir()`, as the shell's `$PWD` and `[[ -f ]]` tests did; decision: the payload cwd is not used here, so the port keeps the shell's answers.
2. **`progress/`**: port `_loom_poll_command_indices`, `_loom_poll_is_countable`, `_loom_poll_git_is_countable`, `_loom_poll_cat_is_countable`, `_loom_poll_pipeline_only`, the `loom subagents` op and key helpers (`list`, `watch`, `wait`, owned-watch test) and `_loom_progress_shell_connectors_safe` over `Command` instead of the padded token array. Where the shell used raw-text scans because its tokenizer dropped separators, use `Command::terminator`, `Redirect` and `Parsed::pipeline`.
3. **`poll_guard/`** (`pub(crate) fn check`). Warnings collect and return as one `Verdict::Warn` joined with ` | ` (`loom_hook_emit_warns`); a deny wins over queued warnings. Rules: a sleep of 30 seconds or more (units `s m h d`; fractional allowed) warns, with the in-stage and out-of-stage texts; a repeated poll through the `polls` ledger: the third and fourth occurrence warn, the fifth and later deny-or-warn; a repeated owned `loom subagents watch` (second occurrence) deny-or-warns; repeated `loom subagents list` adds the receipt guidance read from `$LOOM_WORK_DIR/subagents/$LOOM_STAGE_ID/forward-receipts.jsonl` (last 262144 bytes, exactly one active 64-hex receipt, any malformed row means no guidance); Bash-side reads go through `read_discipline`; a pathless `git show` or `git diff` warns once (`_loom_git_segment_is_pathless_show_diff`, `_loom_git_arg_names_path`, `_loom_git_segment_text`). Deny-or-warn (`loom_hook_deny_or_warn`) denies only when `LOOM_MAIN_AGENT_PID` is set, `ctx.main_agent_ancestry() == Ancestry::Yes` and `deny_enabled` holds; `Unknown` ancestry, like `No`, queues the warning (a deny in a hook environment without process information would strand the agent). The denial prints no tag today: use `Block::new("repeat-poll", " ⛔ BLOCKED: <message>")` for the poll rule and `Block::new("repeat-watch", ..)` for the watch rule, message text unchanged. `loom_warn_no_jq` is not ported (no `jq`).
4. **Register** in `discipline/mod.rs`: `pub(crate) mod poll_guard; pub(crate) mod progress; pub(crate) mod read_discipline;` and `Guard { name: "poll-guard", check: poll_guard::check, on_bad_payload: OnBadPayload::Allow, requires_env: &[] }`, importing `OnBadPayload` next to `Guard`.
5. **Tests** in `tests.rs` per directory: every warn, deny and allow case of the shell tests above, using `Context::for_test` and `tempfile` directories passed through `LOOM_WORK_DIR`, `LOOM_SESSION_ID`, `LOOM_STAGE_ID` and `TMPDIR`. Include: a fifth poll with `Ancestry::Unknown` warns; a first read with `LOOM_STAGE_ID` unset warns; a full `read-denials` ledger warns; a `LOOM_HOOK_PATH` directory holding a fake `loom` is the one the outline runs. Each file at most 360 lines, each function at most 45.

## Traps

- Ledger files are shared with shell scripts that stay (`read-guard.sh`, `post-tool-use.sh`, `spawn-guard.sh`, `subagent-stop.sh`): the path, the sanitised agent id and the row format are `session_ledger`'s; never write a ledger file any other way.
- A `Warn` and a `Block` never both print: a deny returns `Block` and drops queued warnings, as the shell exits 2 at the deny.
- The repeat-poll and repeat-watch denies need both the `deny_enabled` opt-in and a proved live ancestor (`Ancestry::Yes`); a live ancestor alone, the opt-in alone, or an unknowable ancestry warns. The reason is in the comment above `loom_hook_deny_or_warn`. The first-read deny has its own gate (`LOOM_STAGE_ID`, `Ancestry::Yes`, `read_gate` on), as step 1 states.
- Hooks run outside the sandbox: every program runs through `ctx.command_for` or the absolute `LOOM_BIN`, never through the inherited `PATH`.
- `Block::under` is the only way to keep the `[read-discipline/first-read]` tag; the ledger row carries guard `read-discipline`, rule `first-read`.
- The entry applies the advisory bad-payload rule; the guard does not.
- A test must not read the host's configuration or the real temp directory: use `tempfile` directories and pass paths in.
- `prefer-modern-tools` (C3b) does not use anything of yours; it only shares `session_ledger`.

## Done when

The guard is reachable through `loom hook run poll-guard`. A third identical countable poll in one session returns a warning; a fifth returns a block only with the opt-in and `Ancestry::Yes`; a pathless `git diff` warns once.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::discipline
```
