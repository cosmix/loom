# Remote Control

>

## Remote Control Module (loom/src/remote_control.rs)

Claude Code's `--remote-control` flag lets the loom orchestrator drive Claude sessions programmatically. It exits non-zero when prerequisites are unmet, so it must be gated by a preflight check before use. `--remote-control [name]` also takes an _optional_ name argument (verified against claude 2.1.226 `--help`) — loom names every spawned session after its stage.

**Key types:**

- `RemoteControlMode` (`auto` | `off`) — operator-facing switch persisted in `.loom/work/config.toml [remote_control]`.
- `RemoteControlConfig` — the persisted config struct (single `mode` field).
- `RemoteControlStatus` (`Enabled` | `Disabled { reason }`) — preflight result.
- `RemoteControlInvocation` (`Disabled` | `Bare` | `Named(String)`) — the concrete per-spawn decision, returned by `resolve_invocation`.

**Key functions:**

| Function                                     | Purpose                                                                                                                                              |
| -------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| `preflight(claude_path)`                     | Combines the version probe with the stage-environment login verdict                                                                                  |
| `claude_supports_remote_control(path)`       | Version gate only (>= 2.1.51)                                                                                                                        |
| `remote_control_eligible(claude_path)`       | Login verdict: `eligibility_from(cached_stage_auth(claude_path))`; a claude.ai login is eligible, other methods, `NotLoggedIn` and `Unknown` are not |
| `resolve(work_dir)`                          | Mode/preflight/in-memory-disable-flag gate — unchanged `bool` contract, now called ONLY by the crash handler's fast-fail check                       |
| `resolve_invocation(work_dir, session_name)` | **The real per-spawn gate.** Layers a memoized `--help` capability probe over `resolve()`; returns `Disabled`/`Bare`/`Named(session_name)`           |
| `run_startup_preflight(path, work_dir)`      | Advisory startup warning if disabled                                                                                                                 |
| `disable_for_this_process(reason)`           | Sets an in-memory, process-lifetime flag so `resolve()` returns false; logs one stderr line; nothing persisted to disk                               |

**`resolve_invocation` resolution model (in order):**

1. `!resolve(work_dir)` (mode off / marker present / preflight fails) → `Disabled`
2. `find_claude_path()` fails → `Disabled` (defensive; `resolve()` already failed closed on this)
3. Memoized `--help` capability probe (`cached_named_arg_supported`, separate `OnceLock` from the version-preflight cache) — does `claude --help` output contain the literal substring `--remote-control [name]`?
   - Yes → `Named(session_name)`
   - No (older claude that accepts the flag but not the optional argument) → `Bare`

**Session naming (`remote_control_session_name`, `orchestrator/terminal/launch/prepare.rs`):**

Derived in `prepare_session_launch` — the shared funnel both native and tmux backends call — from `stage.name` (falls back to `stage.id` when empty after trim):

| `SessionType`  | Session name                  |
| -------------- | ----------------------------- |
| `Stage`        | `<stage.name>`                |
| `Merge`        | `Merge: <stage.name>`         |
| `Knowledge`    | `Knowledge: <stage.name>`     |

**Fallback / fast-fail path (crash_handler.rs):**

If a session crashes within `FAST_FAIL_WINDOW_SECS` (15s) of creation with a verified PID while `resolve()` is true, the crash handler calls `disable_for_this_process(reason)` and classifies the crash as an ORDINARY crash: normal exponential-backoff retry, `--remote-control` omitted on the retry (`resolve()` now returns false for the rest of this process's lifetime, so `resolve_invocation` returns `Disabled`). Nothing is persisted — a daemon restart tries remote control again. Every OTHER fast verified-pid crash is a startup refusal (`is_startup_refusal`, `orchestrator/core/crash_classification.rs`): blocked, not retried. `resolve()` itself was untouched by the session-naming work — only its callers changed (the crash handler still calls it directly; the spawn path goes through `resolve_invocation`).

**Config persistence:**

`fs/work_dir.rs` exposes `read_remote_control_config()` / `write_remote_control_config()` using the `[remote_control]` section of `.loom/work/config.toml`. Pattern mirrors `read_plan_sandbox` / `write_plan_sandbox`.

**Eligibility is the stage-environment auth probe (Remote Control requires a claude.ai login):**

`claude/auth.rs` runs `claude auth status --json` with the environment from `agent_session_environment_from` (the minimal list a stage session gets, see [The Host Environment Allowlist](execution-containment.md)) and reads only `loggedIn` and `authMethod`, returning `AuthProbe::{LoggedIn { method }, NotLoggedIn, Unknown(reason)}`. `remote_control::cached_stage_auth` memoizes the verdict in a process-lifetime `OnceLock` (`loom run` seeds it through `auth_preflight::require_stage_login`, so the probe runs once per process); `eligibility_from` turns it into the preflight reason. A reason repeats only the auth method, reduced to `[A-Za-z0-9._-]` and 32 characters by `method_label`, or a fixed probe reason, never the CLI's identity fields. The same probe gates `loom run` itself: see [Stage Login Preflight](orchestrator-daemon-and-sessions.md#stage-login-preflight).
**Known limitations:**

- The three probes memoize through `remote_control/memo.rs::Memo`, one slot each, keyed by the binary's identity (`Key::of(path)`): `cached_version` (`claude --version`) and `cached_named_arg_supported` (`claude --help`) are re-run only when the binary at `claude_path` is replaced, and `cached_stage_auth` (the login probe under the stage environment, seeded by `auth_preflight::require_stage_login`) is also re-run after `AUTH_TTL` = 300 s. The lock is held while probing, so a second caller waits instead of probing again. Two/three `which::which` lookups still happen per spawn (`resolve()` → `find_claude_path()`, then `resolve_invocation` calls it again) — accepted as consistent with existing precedent, not fixed.
- The wrapper script also exports `CLAUDE_REMOTE_CONTROL_SESSION_NAME_PREFIX=loom` (`launch/pid_tracking.rs`) for auto-generated names; claude's own `--help` documents this prefix as applying only to auto-generated names, not an explicit `--remote-control=<name>`. Corroborated by the `--help` text but NOT confirmed against a live claude.ai Remote Control connection — not smoke-testable in this sandbox (no TTY/login flow for an interactive RC session).
- A stage name beginning with `-` is joined to the flag via `=` (`--remote-control=<name>`), not a space, specifically because `--remote-control` takes an _optional_ argument and a space-separated value starting with `-` risks being reparsed as a separate CLI flag by claude's own parser. `shell_escape` alone does not neutralize this: `-` is in its safe, returned-unquoted-verbatim charset.
- The `Bare` vs `Named` branch of `resolve_invocation` cannot be exercised both ways in one `cargo test` binary (shared process-global `OnceLock`). Verified once via an isolated `cargo test --lib <test> -- --exact --nocapture` run against this machine's real claude install (confirmed the full chain: derived name → `Named` → `--remote-control='Merge: ...'` in the generated wrapper script's `exec` line) rather than as a committed test.

## `loom pressure` Command (Plan Pressure-Testing Driver)

`loom pressure <plan> [--rounds N=1] [--{claude,codex,address}-model M] [--{claude,codex,address}-effort E] [--agy-model M] [--agy-effort E] [--dry-run]` (`loom/src/commands/pressure/mod.rs`, on the shared pipeline in [pressure](planning-document-model.md)) is a standalone, **synchronous foreground** driver that hardens a plan. It runs in the user's repo: no worktree, no daemon, no terminal spawn.

**Two optional second reviewers.** Codex and agy each review beside Claude. The agy review is a one-shot read-only `agy` print run inside the native boundary (`commands/pressure/agy.rs`, `pressure/agy_review.rs`, [agy worker lane](agy-worker-lane.md)); loom writes its report from the run's answer to `agy-<plan file name>` beside the plan (`codex-<plan file name>` for Codex). It runs when the host's agy lane is Native and the plan lives inside the repository; a Native host with an outside plan prints `agy review skipped: <reason>`, and a host without the lane prints exactly what a run printed before agy existed. A configured agy model and effort pair the model does not offer is an error. Both reports are deleted at the start of every round and at the end of the run. `/address` runs when either report holds a review and reads whichever exist. The record line `Claude review only (Codex not installed)` stays as written when neither reviewer ran, so records of runs without agy stay byte for byte what they were; a run with agy records `Agy <model>-<effort>` ([planning pipeline](planning-document-model.md#one-pipeline-two-drivers)). Ctrl-C stops the agy run through its `PrintStop` and waits up to 10 s for teardown.

**Codex is optional.** `CodexAvailability::detect()` (`loom/src/pressure/availability.rs`) is read once per run: `find_codex_path` plus the installed Codex pressure skill, a missing binary winning over a missing skill. Per round (default 1, or `pressure.rounds`): delete the codex report, run Claude `/pressure` (foreground) and Codex `$pressure` (background) **concurrently**, then run Claude `/address <plan>`, only when `review_present(report)` finds a review. Without Codex a round is the report deletion and `/pressure` alone, with no `/address`, and the terminal, the dry run and the record say so. One final report deletion after all rounds. Because the two reviews run in parallel, Codex reviews the pre-edit plan while Claude edits it.

**TTY constraint:** Claude Code enters its non-interactive `-p` path whenever **stdout is not a TTY** (piped/redirected), even without `-p`. `/pressure` and `/address` run in the **foreground** with the real terminal. Codex, which has separate auth and floods stdout with events, is the one backgrounded, its stdout+stderr captured to `<repo>/.loom/work/pressure/codex-<pid>.log` (`commands/pressure/paths.rs::codex_log_path`; a private directory, never the shared temp directory); the tail is printed on a non-clean exit.

**Auto-exit without `-p`:** interactive Claude never exits after a slash command, and EOF on stdin quits the REPL before the work finishes. The driver injects a completion instruction via `--append-system-prompt` (`pressure/instruction.rs::completion_instruction`) telling the agent to run `touch -- <marker>` as its final action, also when its command finds nothing to do or stops without changes, polls for the marker, then SIGTERMs (then SIGKILL after a grace period) the idle session. Claude steps have no timeout; a user can exit manually. One `--settings` argument adds a PreToolUse hook on `Bash`, `<loom> hook pressure-marker <marker>` (`commands/pressure/spawn.rs`, `commands/hook/pressure_marker.rs`), that allows exactly the marker command and stays silent for anything else, so the auto-mode classifier cannot refuse it.

Children run with `current_dir(repo_root)` (`git rev-parse --show-toplevel`), so the plan argument is **repo-relative**. Claude argv: `--permission-mode auto --model <m> --append-system-prompt <marker-instruction> --settings <hook JSON> <slash>` with `CLAUDE_CODE_EXPERIMENTAL_AGENT_TEAMS=1` and inherited stdio. Codex argv: `exec --sandbox workspace-write -m <model> -c model_reasoning_effort=<effort> -C <repo_root> <skill>`, stdin `/dev/null`. Models and efforts resolve per slot through `PressureModels::resolve` (`pressure/models.rs`): CLI flag, project `[pressure]`, `~/.loom/config.toml` `pressure.*`, built-in default (`opus`/`gpt-6.2-sol`/`opus`; codex effort `xhigh`, passed as `-c` because codex has no effort flag). The accepted vocabularies are the `CLAUDE_MODELS`/`CODEX_MODELS`/`CODEX_EFFORTS` slices, shared by clap, the config registry and completions. The header prints the resolved models; a Claude-only header reads `codex=not installed` and names no address model.

When the codex model is unavailable, the background runner (`pressure/codex_run.rs`) retries within the family ([Codex Model Fallback](../conventions/model-and-effort-config.md#codex-model-fallback)). Codex is silent on the terminal, so the driver prints status lines: `→ codex review started in background (log: …)`, `✓ codex review written → <report>` (or a warning when codex exits cleanly without one), the unavailable-model line, and `round N: Codex wrote no review; /address skipped`. Codex may print a non-fatal `worker transport error / authorization required` warning at startup while logged in; it stays in the log.

Supporting pieces:

- `loom/src/codex.rs::find_codex_path` resolves the binary (`which::which`, then install paths), because spawned children may not inherit `PATH`.
- `install.sh` installs `commands/{pressure,address,distill}.md` into `~/.claude/commands/` and `codex/skills/pressure/SKILL.md` into `~/.codex/skills/pressure/`. `commands/address.md` treats an empty review as missing.
- `Commands::Pressure(PressureArgs)` is a tuple variant in `cli/types.rs` with its args in `cli/types_pressure.rs`; completions register `--rounds`, `--dry-run` and the model flags.
