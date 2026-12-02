# hook-engine / C2a: loom-relay-guard and loom-control-subagents

Tier: codex gpt-6.2-sol, effort high. Read `doc/plans/briefs/code-quality-remediation/common.md` first.

## Goal

Two guards that police a confined session's `loom` commands run inside the binary as `loom hook run loom-relay-guard` and `loom hook run loom-control-subagents`, with the rules, messages, exit codes, stdout JSON and block-ledger rows they have today, plus one change the plan pins: a command the lexer cannot parse blocks with `[<guard>/unparsed]` (`loom-relay-guard.sh` exits 0 on it today). The shell scripts stay until a later worker deletes them; read them as the specification. Do not run the shell corpus; port its cases as unit tests.

## Files owned

All under `loom/src/hooks/guard/relay/`. A module with children is a directory with `mod.rs`.

- `mod.rs` (the registry file the foundation worker left): add only your `pub(crate) mod` lines and your two `Guard` rows.
- Create `relay_guard/**` (the guard, the argv-to-kind mapping of `_relay_kinds.sh`, the stdout-fate walk and the call marker) and `control_subagents/**` (the guard and its grammar).
- Never edit a file directly under `loom/src/hooks/guard/` or another group. The trusted-binary and identity helpers both control guards need are in `loom/src/hooks/guard/control.rs`, finished by the foundation worker; do not copy them.

## Read only

Finished by the foundation worker (S1), pinned. Ignore compile errors in files you do not own: other units write them at the same time.

```text
crate::hooks::guard::registry::{Guard, OnBadPayload}   Guard { name, check, on_bad_payload, requires_env }
crate::hooks::guard::verdict::{Block, Pinned, Verdict, Unparsed, GuardFn}
  Block::new(rule, msg), .with_subject(s); Pinned { command, reason, context }
  Verdict::{Allow, Block(Block), Pinned(Pinned)}
crate::hooks::guard::context::Context
  var(name) -> Option<String>, tool_name(), command() -> Option<&str>, session_id(), tool_use_id() -> Option<&str>,
  tool_input() -> &Value, payload() -> &Value, run_in_background() -> bool,
  parse() -> Result<&Parsed, Unparsed>, is_subagent(), in_live_session()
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
crate::parser::shell_lex::{Parsed, Command, Redirect, Terminator, Word}
  Parsed { commands, .. }, Parsed::pipeline(index) -> Vec<usize>   member indices at the command's depth, in order
  Command { words, redirects, terminator, depth, heredocs, groups }
    groups: indices of the closer commands (} fi done esac) of every enclosing group, innermost first;
    a closer command's redirects and terminator are its group's
  Redirect { op, fd: Option<u32>, target: Option<Word>, glued }   fd: digits glued before the operator (2>f is Some(2))
  Command::{effective, program, invokes, args}
crate::relay::RequestKind                                   is_control(self) -> bool; FromStr on the wire names
```

The entry prints `[<name>/<rule>]` then `message` verbatim (a message that continues line 1 starts with a space), writes the block-ledger row for every `Block` and prints a `Pinned` as the allow JSON. Both of your registry rows use `OnBadPayload::Block`. The entry checks each row's `requires_env` before it reads the payload and exits 0 when one is unset or empty, as the shell scripts' first lines did; your `check` never sees such a call.

## Start from

- `loom-hooks/loom-relay-guard.sh` (`guarded_kind`, `command_words`, `block`, `in_capture`, `check_stdout_rule`, `is_filter_segment`, `check_filter_rule`, `write_call_marker`) and `loom-hooks/_relay_kinds.sh` (`relay_kind_at`, `relay_each_invocation`, `relay_kind_is_control`, `_relay_sep_core`, `_relay_segment_group`, `_relay_group_exit`, `_relay_tail_operand`, `relay_stdout_fate`). The shell keeps `_relay_kinds.sh` for `loom-relay.sh`.
- `loom-hooks/loom-control-subagents.sh` (grammar `WORD_RE`, `FLAG_RE`, `UNIT_RE`, `validate_*`, `rejection_reason`, `emit_pinned_allow`, the main flow at the bottom).
- Cases to port: `loom-hooks/tests/{loom-relay-guard,loom-relay-guard-call-marker,loom-control-subagents,loom-relay-gates,loom-control-tokenized-prefilter}.sh` and `loom/tests/hook_false_positive_contracts/` (ledger cases). These test files are read only.

## Steps

1. **`relay_guard/`** (`pub(crate) fn check`). Act only when `tool_name` is Bash and the command text contains `loom`, `LOOM_R` or `RELAY_V1`; then `ctx.parse()?`.
   - **Kinds.** Port `relay_each_invocation` and `relay_kind_at`: every command whose effective program is `loom` gives a kind from its next words (`memory note|decision|change|question|resolve`, `stage block|commit|complete|dispute-criteria|dispute-findings|dispute-contract|dispute-integrity|merge --resolved|adjudicate|contracts freeze`, `knowledge context`, `subagents start|message|cancel`, `check`, `handoff`) as a `crate::relay::RequestKind` (parse the shell's wire name with `RequestKind::from_str`). Add no kind list of your own for the control test: a control kind is `RequestKind::is_control`, so a kind added there is guarded here. The stdout-guarded kinds are `guarded_kind`'s nine, as a `matches!` over `RequestKind` variants: `Block | Commit | Dispute | FileDispute | MergeResolved | Verdict | FreezeContracts | Handoff | Check`.
   - **Rule `relay-stdout`**, per guarded invocation, reasons exactly as `check_stdout_rule`: `it runs in the background` when `ctx.run_in_background()` (the payload's `run_in_background` read as `tostring == "true"`); `it runs inside a command substitution, subshell or sh -c payload; run it as a bare top-level command` when `depth > 0`; otherwise the stdout fate (`relay_stdout_fate`) gives `its stdout is redirected or piped away` (captured) or `it is detached with &` (detached). Fate walk: look at the invocation's own `redirects` and `terminator`, and while the terminator is `Semi`, `Newline`, `And` or `Or` (the command ends), move to the next entry of `Command::groups` (the enclosing group's closer command) and look at its `redirects` and `terminator`; no further group means free. A redirect with `fd` other than `None` or `Some(1)` (`2>/dev/null`, `2>&1`) leaves stdout alone; `>&` with a numeric target leaves it alone; `>`, `>>`, `>|`, `&>`, `&>>`, `1>` and `>&` with a non-numeric target capture it. A `Background` terminator detaches it. A `Pipe` or `PipeAmp` terminator is allowed once, only into a consumer that is exactly `tail -N` or `tail -n N` (N from 1, no other words; `_relay_tail_operand`), found as the next member of `Parsed::pipeline`; any other consumer, or a second pipe, captures.
   - **Rule `relay-filter`**, reason `a pipe consumer filters on the relay line`: a pipeline stage that holds a relay invocation, directly or inside a group whose closer is that stage (`Command::groups`), is piped into a filter: a consumer whose program is `grep egrep fgrep rg ag sed awk perl python python3 jq head cut tr sort uniq tee wc cat` with a word containing `LOOM_R`, `RELAY_V1` or `^LOOM` (`is_filter_segment`). Report the first relay invocation of that stage.
   - **Messages**: `block` of the shell after the tag, starting with a space: ` BLOCKED: \`<command_words>\` relays a <kind> request through the LOOM_RELAY_V1 line on its stdout, and this call would hide it (<reason>). Run it alone, in the foreground, unredirected; \`2>&1 | tail -N\` is the only filter allowed.` where `command_words` is `loom` plus at most the next two words before the first word starting with `-` and the kind is the wire name.
   - **Call marker** (`write_call_marker`), after every refusal passed: when any invocation's kind `is_control` and `tool_use_id` matches `^[A-Za-z0-9_-]{1,128}$`, remove `.pre-*` regular files older than 60 minutes in `$LOOM_SCRATCH_DIR`, remove an existing `$LOOM_SCRATCH_DIR/.pre-<tool_use_id>` (not found is fine), then create it empty with `O_CREAT|O_EXCL`, mode 0600. Every failure is ignored.
2. **`control_subagents/`** (`pub(crate) fn check`, rule `not-pinned`; identity failures use `control::control_error`). Tool Bash only; `control::worktree_root` must be `Some` (otherwise allow); `control::check_ids` passes. Detect a worker command (`is_worker_verb`, `detect_worker_command`); anything else allows. Only the main agent (`control::caller_is_main`) may start, message or cancel a native worker; another caller is `Block` `not-pinned` ` only the stage's main agent may start, message or cancel a native Codex worker`. Resolve the binary with `control::resolve_trusted_loom(&control::default_candidates(ctx), Some(&worktree))`; none is `control_error("no trusted loom binary was found (LOOM_BIN or a fixed install location)")`. The pinned command is built by plain concatenation, so the path must match `^/[A-Za-z0-9._/@%+=:,-]+$`, else `control_error` with the shell's text. A payload that `control::carries_result` allows. Port the grammar (`WORD_RE`, `FLAG_RE`, `UNIT_RE`), the per-verb flag validation, the 8192 byte cap and the refusal of newline, carriage return and NUL in the command. The shell's separator test counts any redirection except one trailing ` 2>&1`: map it to `Command::redirects` (only a final `>&` with `fd == Some(2)` and target `1` is allowed) plus any terminator other than `End`. A matching command returns `Verdict::Pinned` with the shell's reason and context strings; a non-matching one is `Block` `not-pinned` with the shell's text ` a native worker command must be one exact spelling: loom subagents start|message|cancel followed by --flag value pairs and at most one trailing 2>&1 (<rejection_reason>)`.
3. **Register** in `relay/mod.rs`: `pub(crate) mod relay_guard; pub(crate) mod control_subagents;` and the rows `Guard { name: "loom-relay-guard", check: relay_guard::check, on_bad_payload: OnBadPayload::Block, requires_env: &["LOOM_SESSION_ID", "LOOM_SCRATCH_DIR"] }` and `Guard { name: "loom-control-subagents", check: control_subagents::check, on_bad_payload: OnBadPayload::Block, requires_env: &["LOOM_STAGE_ID", "LOOM_SESSION_ID"] }`, importing `OnBadPayload` next to `Guard`.
4. **Tests** in `tests.rs` per directory: one per rule and per allow case of the shell tests above, every `blocked` and `passes` line of `loom-hooks/tests/loom-relay-guard.sh` included (the group cases: `{ loom stage commit s; } | rg x` blocks, `{ loom stage commit s; } 2>&1 | tail -3` and `for i in 1; do loom stage block s x; done` pass, `if x; then { loom stage commit s; echo; } 2>&1 | rg y; fi` blocks, `for i in 1; do loom memory note a; { echo; }; done | grep -v LOOM_RELAY` blocks), a control kind writing the marker and a non-control kind (`memory`) writing none, a stale marker replaced. Marker tests use a `tempfile` directory as `LOOM_SCRATCH_DIR`. Each file at most 360 lines, each function at most 45.

## Traps

- Parse lazily: `ctx.parse()?` only after the activity gates, so a session-less call never blocks on `unparsed`.
- `updatedInput` replaces the whole tool input; the entry carries over only `timeout` and `description` for a `Pinned`. Add no fields.
- The call marker is written last, after every refusal, so a blocked call leaves none.
- A block with no ledger row is invisible to `commands/hook/blocks.rs`: return `Block`, never print and exit yourself.
- `loom-relay-guard.sh` allows when tokenizing fails; the port blocks (`ctx.parse()?`). That is the plan's one change. Grouped commands are never a parse failure: the lexer reports their closers.
- Unit tests pass explicit `candidates` to `resolve_trusted_loom`; the shell's `LOOM_CONTROL_TESTING` bypass does not exist.
- Dropped on purpose: the jq-missing fail-closed path of both scripts (the binary needs no `jq`).

## Done when

Both guards are reachable through `loom hook run <name>`. A relay command in the background is `[loom-relay-guard/relay-stdout]`; an unterminated quote with a relay session set is `[loom-relay-guard/unparsed]`; a `loom subagents start ...` from the main agent with `LOOM_BIN` naming an installed binary prints the pinned allow JSON.

## Proof

```bash
cargo check --manifest-path loom/Cargo.toml --all-targets
cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay
```
