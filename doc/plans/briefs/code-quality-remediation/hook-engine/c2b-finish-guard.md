# hook-engine / C2b: loom-control-complete and the completion heartbeat writer

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

The guard that pins `loom stage complete <id>` to a trusted `loom` binary runs inside the binary as `loom hook run loom-control-complete`, with the rules, messages, exit codes, stdout JSON and block-ledger rows it has today. It writes the "Stage completion running" heartbeat itself, with the same mkdir-lock protocol the shell writers use, so the shell `post-tool-use.sh` and the daemon read the same file. The shell scripts stay until a later worker deletes them; read them as the specification. Do not run the shell corpus; port its cases as unit tests.

## Files owned

All under `loom/src/hooks/guard/finish/`. A module with children is a directory with `mod.rs`.

- `mod.rs` (the registry file the foundation worker left): add only your `pub(crate) mod` lines and your `Guard` row.
- Create `control_complete/**` (the guard; `heredoc.rs` for the heredoc rule) and `heartbeat/**` (the completion heartbeat writer: lock, owner check, atomic write).
- Never edit a file directly under `loom/src/hooks/guard/` or another group. The trusted-binary and identity helpers are in `loom/src/hooks/guard/control.rs` and the stage-file lookup in `stage_file.rs`, finished by the foundation worker; do not copy them.

## Read only

Finished by the foundation worker (S1), pinned. Ignore compile errors in files you do not own: other units write them at the same time.

```text
crate::hooks::guard::registry::{Guard, OnBadPayload}   Guard { name, check, on_bad_payload, requires_env }
crate::hooks::guard::verdict::{Block, Pinned, Verdict, Unparsed, GuardFn}
  Block::new(rule, msg), .with_subject(s); Pinned { command, reason, context }
  Verdict::{Allow, Block(Block), Pinned(Pinned)}
crate::hooks::guard::context::Context
  var(name) -> Option<String>, tool_name(), command() -> Option<&str>, session_id(), payload() -> &Value,
  parse() -> Result<&Parsed, Unparsed>, agent_verdict() -> AgentVerdict { Main, Subagent, Unknown },
  is_subagent(), in_live_session(), command_for(name) -> Option<std::process::Command>
  tests: Context::for_test(env: &[(&str, &str)], payload: Value), with_subagent(bool), with_live_session(bool)
crate::hooks::guard::control
  control_error(reason: &str) -> Block                      rule "control-error", message " LOOM_CONTROL_ERROR: <reason>"
  worktree_root(ctx: &Context) -> Option<PathBuf>           LOOM_WORKTREE_PATH ending in /.worktrees/<id>
  check_ids(stage_id: &str, session_id: &str) -> Result<(), Block>
  trusted_loom_candidate(candidate: &Path, checkout_root: Option<&Path>) -> Option<PathBuf>
  default_candidates(ctx: &Context) -> Vec<PathBuf>
  resolve_trusted_loom(candidates: &[PathBuf], checkout_root: Option<&Path>) -> Option<PathBuf>
  caller_is_main(ctx: &Context) -> bool
  carries_result(ctx: &Context) -> bool                     payload has tool_result or tool_response
crate::hooks::guard::stage_file
  enum StageFile { Found(PathBuf), Missing, Unsafe }; fn find(work_dir: &Path, stage_id: &str) -> StageFile
  fn frontmatter_field(file: &Path, field: &str) -> Option<String>
crate::parser::shell_lex::{parse, Parsed, Command, Redirect, Heredoc, Terminator, Word}
  Parsed { commands, .. }, Parsed::{has_plain_word(pred), pipeline(index) -> Vec<usize>}
  Command { words, redirects, terminator, depth, heredocs, groups }, Command::{effective, program, invokes, args}
  Heredoc { delimiter, quoted, strip_tabs, body }           the bodies of the command's own << redirects
  Redirect { op, fd: Option<u32>, target: Option<Word>, glued }
```

The entry prints `[<name>/<rule>]` then `message` verbatim (a message that continues line 1 starts with a space), writes the block-ledger row for every `Block` and prints a `Pinned` as the allow JSON (`updatedInput` is the pinned command plus the payload's `timeout` and `description`). Your registry row uses `OnBadPayload::Block`. The entry checks `requires_env` (`LOOM_STAGE_ID`, `LOOM_SESSION_ID`) before it reads the payload and exits 0 without them, as the script's first lines did.

## Start from

- `loom-hooks/loom-control-complete.sh` (`scan_completion_segment`, `detect_completion`, `is_completion_command` with its heredoc helpers, `completion_rejection_reason`, `completion_rewrite_matches`, `completion_caller_is_main`, `emit_pinned_allow`, the main flow at the bottom).
- `loom-hooks/_post-tool-heartbeat.sh` (`loom_write_completion_heartbeat`, `_loom_completion_write_locked`, `_loom_heartbeat_locate`, `_loom_heartbeat_writable`, `_loom_heartbeat_carry_context`, `_loom_post_tool_write_json`), `loom-hooks/_heartbeat.sh` (`loom_heartbeat_lock_acquire`, `_release`, `_recover_if_abandoned`, `_loom_heartbeat_owner_is_abandoned`, `_loom_heartbeat_pid_started_after`, `loom_heartbeat_owner_is_current`, `loom_heartbeat_atomic_write`), `loom-hooks/_stage_lookup.sh` (the specification of `stage_file`).
- Cases to port: `loom-hooks/tests/{loom-control-complete,loom-control-complete-rewrite,loom-control-complete-knowledge,loom-control-complete-heartbeat,loom-control-complete-heredoc,loom-control-tokenized-prefilter,heartbeat-protocol,heartbeat-aborted-creator,heartbeat-reclaimer-crash}.sh` and `loom/tests/hook_completion_heartbeat_contracts.rs`. These test files are read only.

## Steps

1. **`heartbeat/`**: `pub(crate) fn write_completion(ctx: &Context)`, best effort, never an error. With `LOOM_WORK_DIR` set: create `$LOOM_WORK_DIR/heartbeat` mode 0700; the file is `<stage>.json` (`<stage>.adjudication.json` when `LOOM_SESSION_TYPE=adjudication`); skip when it is a symlink; skip when the session no longer owns the stage (`loom_heartbeat_owner_is_current`, except for adjudication: `stage_file::find`; `Unsafe` refuses; a `Found` file whose `frontmatter_field(file, "session")` matches `^[A-Za-z0-9._-]+$` decides alone; otherwise a readable non-symlink heartbeat whose `session_id` differs refuses). Take the lock `<file>.lock` with the exact protocol of `_heartbeat.sh`: up to 200 attempts 10 ms apart, each `mkdir` of the lock directory with mode 0700 followed by publishing the owner directory `owner.<pid>.<epoch>.<random digits>` (mode 0700) and backing off (removing both) when another `owner.*` entry exists; a failed `mkdir` runs the abandoned-lock recovery: an owner entry is abandoned when its name parses, it is at least `LOOM_HEARTBEAT_LOCK_STALE_SECONDS` old (read through `ctx.var`; default 30, a non-numeric value means 30) and its pid is dead or started after `<epoch>` plus 5 seconds (`ps -o etime= -p <pid>` with `LC_ALL=C`, started from `ctx.command_for("ps")` under `crate::process::run_bounded` with a 1 second deadline; no answer means the pid wins); an unparseable entry is never removed; a lock directory with no owner is removed only when its mtime is that old. Release removes this process's owner directory, then the lock directory. A shell writer and this writer must exclude each other. Under the lock, write `{"stage_id","session_id","timestamp","progress_at","activity_kind":"progress","context_tokens","transcript_path","last_tool":"Bash","activity":"Stage completion running","subagent"}` with the previous heartbeat's `context_tokens` (a JSON number only when it matches `^[0-9]+$`, else `null`) and `transcript_path` carried over, `timestamp` and `progress_at` both `%Y-%m-%dT%H:%M:%S.000Z`, and `subagent` true when `ctx.is_subagent()`; replace the file atomically (`loom_heartbeat_atomic_write`: temp file in the same directory, rename, 0600, refused when the target became a symlink).
2. **`control_complete/`** (`pub(crate) fn check`, rule `not-pinned`). Flow as the bottom of the shell script:
   - Tool Bash only. Active for `control::worktree_root` (checkout root = that path) or a Knowledge session (`LOOM_SESSION_TYPE=knowledge`, `LOOM_SCRATCH_DIR` set, checkout root from a `LOOM_WORK_DIR` of the form `/*/.loom/work`, root = the text before `/.loom/work`; no other form); anything else allows. `control::check_ids` runs next.
   - Detect a completion command over `ctx.parse()?` (step 3); not a completion allows.
   - A knowledge session with no checkout root is `control_error("this knowledge session's LOOM_WORK_DIR names no loom state directory, so no loom binary can be trusted")`. Resolve the binary with `control::resolve_trusted_loom(&control::default_candidates(ctx), checkout_root)`; none is `control_error("no trusted loom binary was found (LOOM_BIN or a fixed install location)")`. Pinned command: `<trusted-loom> stage complete <STAGE_ID>`.
   - A payload that `control::carries_result` allows.
   - Command equal to the pinned one: a main caller (`control::caller_is_main`) gets `Verdict::Pinned` with reason `loom: pinned completion command` and the shell's context text, after `heartbeat::write_completion`; any other caller allows, writing the heartbeat only when `!ctx.is_subagent()`.
   - A main caller whose command is the plain `loom stage complete <id>` (or the trusted path in place of `loom`), optionally with `2>&1` and a trailing `| tail|head -N` or `-n N`, and whose raw text holds no backslash, quote, `$`, backtick or newline (`completion_rewrite_matches`), gets `Verdict::Pinned` with reason `loom: completion rewritten to the pinned command`.
   - Everything else that completes the stage is `Block` `not-pinned`: for exactly `loom stage complete <id>` the text ` retry with the pinned command: <pinned>`; otherwise ` completion must be one exact pinned command: <pinned> (<completion_rejection_reason>)`.
   - The `emit_pinned_allow` failure branch (jq failing) has no Rust counterpart: drop it.
3. **Detection** (`detect_completion` with `scan_completion_segment`): judge words, never `Command::effective` (the shell does not unwrap `sudo` or other wrappers, and the reason texts depend on what it saw). A command is a completion attempt when, after its leading `NAME=value` words (sets the assignment flag) and, for a first word with basename `env`, the `env` options `-u NAME`, `--unset NAME`, `--unset=*`, `-i`, `--ignore-environment`, `--` and further `NAME=value` words (sets the env flag), its words are `<bin> stage <w> ...` with `stage` compared lowercased and `<w>` containing `complete` lowercased. Every command of the line counts, at any depth. Flags for the reason: shell flag when a command whose first word (after `NAME=value` words) has basename `sh`, `bash` or `zsh` holds a `-c`, `-lc` or `-cl` word; separator flag when the line has more than one command, or any command has a redirect or a terminator other than `End`. `<bin>` (word `raw`), the id word and the word count from `<bin>` to the end of the command feed `completion_rejection_reason`, ported in its order with its exact texts; its first check (an unquoted heredoc delimiter, the regex `(^|[^<])<<-?[[:space:]]*[A-Za-z_]` on the raw command) gives `an unquoted heredoc delimiter expands $(...) in its body; quote the delimiter: <<'EOF'`. The `could not be tokenized safely` reason has no Rust path: an unterminated quote is `Unparsed`.
4. **Heredoc rule** (`heredoc.rs`), the port of `is_completion_command`: heredoc bodies never become commands, so a heredoc fed to an interpreter must be judged on its body. When step 3 finds no attempt and some command carries a `Heredoc`:
   - The heredocs are inert, and the line is not a completion, when every heredoc has `quoted == true`, no heredoc sits in a command at `depth > 0` whose body holds a line that is its delimiter followed by `)`, and every command of the line is an inert reader (`heredoc_readers_are_inert`): its first word after `NAME=value` words has basename `cat tee wc head tail cd mkdir touch echo printf true :`, or its first two words are `loom knowledge`, `loom memory` or `git commit`.
   - Otherwise the line is an attempt when some body, parsed with `parse` as a script, holds an attempt by step 3 (a body that does not parse is skipped here), or when the raw command lowercased contains `loom`, `stage` and `complete` and the line is fed to an interpreter: a command invokes `.`, or a plain word (`Parsed::has_plain_word`) matches `^(.*/)?(bash|sh|zsh|dash|ksh|mksh|fish|csh|tcsh|busybox|eval|source|xargs|python[0-9.]*|pypy[0-9.]*|perl[0-9.]*|ruby|node|nodejs|deno|bun|php[0-9.]*|lua[0-9.]*|tclsh|pwsh|osascript|Rscript)$`. An attempt found this second way sets the shell flag, so its reason is `a shell -c wrapper is not allowed` unless the unquoted-delimiter check fires first.
5. **Register** in `finish/mod.rs`: `pub(crate) mod control_complete; pub(crate) mod heartbeat;` and `Guard { name: "loom-control-complete", check: control_complete::check, on_bad_payload: OnBadPayload::Block, requires_env: &["LOOM_STAGE_ID", "LOOM_SESSION_ID"] }`, importing `OnBadPayload` next to `Guard`.
6. **Tests** in `tests.rs` per directory: every case of the shell tests above, each `expect_allowed` and `expect_refused` of `loom-control-complete-heredoc.sh` by name (`bash <<'EOF'` with the completion in the body, the same with `sh`, the variable-built verb with the shell-wrapper reason, `xargs loom stage <<'EOF'`, `cat <<'EOF' | bash`, `source /dev/stdin` and `.`, `eval "$(cat <<'EOF' ...)"`, the unquoted delimiter whose body runs `$(loom stage complete ...)` with the quote-the-delimiter reason, the read loop, the git alias, perl and python3 bodies refused; replace-section, memory note through `$(cat <<'EOF' ...)`, `git commit -F -`, two heredocs after a `cd` and python3 without completion words allowed); heartbeat tests use a `tempfile` directory as `LOOM_WORK_DIR` and include an abandoned lock owned by a dead pid, a held lock (the write is skipped after the attempts), a symlinked heartbeat, a stale session, and a fake `ps` on `LOOM_HOOK_PATH`. Pass explicit `candidates` to `resolve_trusted_loom`. Each file at most 360 lines, each function at most 45.

## Traps

- The lock protocol is shared with shell code that stays (`post-tool-use.sh`, `subagent-stop.sh`): directory names, modes, the stale-age variable and the owner-directory release must match byte for byte.
- A subagent never completes a stage: its pinned command gets no allow (commit-filter refuses it) and its plain spelling keeps the refusal.
- The heartbeat is written before the allow is printed, and its failure never changes the verdict.
- `updatedInput` replaces the whole tool input; the entry carries only `timeout` and `description` over. `run_in_background` and `dangerouslyDisableSandbox` must not ride on the allow.
- `.work` is gone after the removals stage; the knowledge form is `/*/.loom/work` only.
- Unit tests must not read `$HOME` or the host's real binaries.
- Not ported: the `LOOM_CONTROL_TESTING` bypass and the jq-missing fail-closed path (no `jq` in the binary).

## Done when

The guard is reachable through `loom hook run loom-control-complete`. With `LOOM_BIN` naming an installed binary, a worktree session's `loom stage complete <id>` from the main agent prints the pinned allow JSON and updates the heartbeat; the same text from a subagent payload exits 2 with first line `[loom-control-complete/not-pinned] ...`; `bash <<'EOF'` with `loom stage complete <id>` in its body exits 2 the same way.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::finish
```
