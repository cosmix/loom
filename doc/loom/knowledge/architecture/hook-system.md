---
sources:
- loom/src/hooks/mod.rs
- loom/src/hooks/generator.rs
- loom/src/hooks/config.rs
- loom/src/fs/permissions/hooks.rs
- loom/src/fs/permissions/codex_hooks.rs
- loom-hooks/_common.sh
verified: 5546d3c47ddc1f8890b40157134f057393b8b90e
---

# Hook System

>

## Hook System Architecture (loom/src/hooks/)

The top-level `loom/src/hooks` module owns `HookEvent`, hook discovery, event-log readers and the built-in guards (`hooks/guard/`, [Built-in Guards](#built-in-guards-loom-hook-run)). Global guard registrations come from `fs/permissions/hooks/config.rs`. The capsule builder combines those guards with shared session event rules, relay hooks and interpreter handling; stage, contract and knowledge capsules register every event, while other capsules register heartbeat.

The remaining shell guards consume the shared `loom-hooks/worktree-policy.json` rule data and enforce context, filesystem and shared-root boundaries. The production capsule builder consumes the session-event rules through `session_event_rules`, while guard and relay registration remain capsule-specific. Installed guard, mutation and installer tests exercise the shared owner.

## Hook System — Session-Start Behavior and hookSpecificOutput Pattern

### session-start.sh Behavior

- Captures stdin into a variable (not drained) using cross-platform gtimeout/timeout/cat, 1s timeout
- Validates LOOM_STAGE_ID, LOOM_SESSION_ID, LOOM_WORK_DIR — silently exits if missing
- Writes initial heartbeat: `.loom/work/heartbeat/<LOOM_STAGE_ID>.json`, through the shared
  ownership-checked lock and atomic-replacement protocol
- Logs SessionStart event to `.loom/work/hooks/events.jsonl`
- **Parses `.source` field from stdin JSON**: when `.source == "compact"` or `"resume"`, emits `hookSpecificOutput.additionalContext` JSON with a re-anchor pointer (signal file path), redirecting the agent back to its signal after context compaction or resume
- Stdin must be captured (not drained with `>/dev/null`) so the source field can be parsed — same pattern as `post-tool-use.sh`

**Compaction recovery flow (current):**

```text
pre-compact.sh phase 1 → blocks compaction + creates handoff
pre-compact.sh phase 2 → allows compaction
Claude Code emits SessionStart with source="compact"
session-start.sh → parses source → emits hookSpecificOutput additionalContext re-anchor
```

### hookSpecificOutput JSON Pattern

Used by hooks to inject context into Claude's next turn:

```json
{
  "hookSpecificOutput": {
    "hookEventName": "<EventType>",
    "additionalContext": "<string content>"
  }
}
```

**Examples:**

- `prefer-modern-tools` (built-in guard): PreToolUse warning when a command-position token invokes `grep`/`find`
- `skill-trigger.sh`: UserPromptSubmit skill suggestions
- `session-start.sh`: SessionStart re-anchor pointer on compact/resume source

**Why JSON over plain text:** Claude Code has reliability issues with plain-text stdout from certain hook types (see issue claude-code#13912); JSON additionalContext is more reliable for context injection.

**Construction:** Always use `jq -nc --arg ctx "..."  '{hookSpecificOutput: {hookEventName: "...", additionalContext: $ctx}}'` — never manually escape JSON strings.

**jq availability:** a hook never fails silently when jq is missing. Blocking guards
(header documents exit 2) call `loom_require_jq` at the top of the script, right after sourcing
`_common.sh`; advisory hooks call `loom_warn_no_jq` instead — both defined in `loom-hooks/_common.sh`. The built-in guards read their payload with `serde_json` and need no `jq`.
Lifecycle hooks (`session-start.sh`, `post-tool-use.sh`, `subagent-start.sh`, `subagent-stop.sh`)
keep their own explicit `command -v jq` skip rather than either helper. See
[stack.md](../stack.md#hook-runtime-dependencies-jq-rg-fd) for the Rust-side preflight/repair checks.

### PostToolUse context-ceiling boundary

`loom-hooks/post-tool-use.sh` owns transcript-tail usage measurement and threshold messaging, but it owns no
configuration parsing. It calls the hidden, deterministic `loom hook context-ceilings` command,
which uses Rust's stage loader and `ContextConfig` TOML deserializer and returns
`<main>:<subagent>`. The hook validates and caches that complete pair per Loom session before
selecting the branch for the classified caller. This keeps teammates/subagents on the plan-wide
subagent ceiling while the parent receives the stage-aware main ceiling, with one canonical config
read and no shell TOML/YAML grammar to drift from Rust. Missing, failed, malformed, or out-of-range
command output uses the shell fallback constants; a valid main zero is instead Rust's explicit
disabled sentinel for a stage record it could not verify.

### PostToolUse main-session size advisory

`_loom_main_edit_advisory` in `loom-hooks/post-tool-use.sh` is the single owner of the small-change limit
(20 changed lines, 2 files; BLOCK-B point 1). It acts only when `LOOM_SESSION_TYPE=stage`, the caller is the
main agent (never a subagent) and the edited path lies inside `LOOM_WORKTREE_PATH`. Each Write/Edit/MultiEdit/
NotebookEdit call appends an `edit` row (path, changed lines) to the `mainedits` ledger of the session; past the
limit it appends a `warned` row and prints one `additionalContext` JSON object on stdout, so the model sees it, and
the ledger stops growing. It never denies and exits 0. It runs after the ceiling checks, whose exit 2 would discard
its stdout. Exempt paths: `.loom/`, `doc/`, `*.md`, `.kb_tmp_*`, `.distill-body-*` and any path containing `/../`.
Pinned by `loom-hooks/tests/post-tool-use-main-edit-advisory.sh` and
`loom/tests/guidance_gate_contracts.rs`; the review-time hardening candidates are in
[code-quality-and-hook-debt.md](../concerns/code-quality-and-hook-debt.md).

## Subagent Isolation

Three-layer defense: documentation (the subagent preamble `subagent-start.sh` delivers to every typed subagent as SubagentStart `additionalContext`; CLAUDE.md Rule 5), signal injection (cache.rs prefix), and hook enforcement, split across these hooks:

| Hook | Enforces |
| ---- | -------- |
| `commit-filter` (built in) | Subagents may not run git operations; blocks AI attribution in commit messages. A command whose every git segment provably targets a scratch repository is exempt from the subagent `git commit`/`git add` rule and the no-git-commit rule; the subagent completion deny and the isolation-bypass rule are never exempt |
| `subagent-verify-guard` (built in) | Reads the parsed command and deters rather than enforces, since it sees only the command line. A subagent may compile (`cargo check`, `cargo build`, `cargo test --no-run`, `tsc --noEmit`, `<pm> run build`) and is blocked on every `cargo fmt` form, `cargo clippy`, unfiltered test suites and `lint`/`typecheck` scripts. In a live standard stage it also blocks the main agent from an unfiltered test suite of any adapter runner; build, clippy and fmt stay allowed. Subagents of `integration-verify` stages are carved out. Ordinary sessions are never blocked. No opt-out env var |
| `worktree-isolation` (built in) | Resolves `../` tokens and `git -C`/`--git-dir` targets against the tracked effective cwd and blocks a target outside the worktree and scratch, plus absolute paths into the main checkout and cross-worktree paths |
| `worktree-file-guard.sh` | Component-aware file boundary for the file tools. The Read tool may open this session's `tool-results/*` files and regular uid-owned files under `/tmp/claude-<uid>` (outside other sessions' uuid directories); Read, Glob and Grep may open plain files under an installed skill's directory |
| `loom-control-complete` (built in) | Only a payload classified main gets the hook's `allow` for the pinned completion command, and the plain `loom stage complete <own-id>` (bare, `2>&1`, one `\| tail/head -N`) is rewritten to it; a subagent gets none |
| `read-guard.sh` and `poll-guard` | The deny-once gate on whole reads of large files ([Read Gate](read-gate.md#rule-1-is-deny-once)) |

Blocks are recorded in `$LOOM_WORK_DIR/heartbeat/<stage>.blocks.jsonl` on the Claude lane only (the codex lane's hooks cannot write it); `loom hook blocks [--since-hours N] [--by-rule]` reads that directory.

**Detection is payload-first, not a PPID comparison.** The built-in guards (`hooks/guard/identity.rs`)
and the remaining scripts (`loom_is_subagent()` in `loom-hooks/_common.sh`) both require
`LOOM_MAIN_AGENT_PID` to be a **live ancestor** of the hook process, which scopes the globally
installed hooks to a loom session. They then classify the caller from the hook's stdin payload
(`agent_type`, `transcript_path`, `session_id`, which the caller cannot forge): a Task-spawned
subagent carries a non-empty `agent_type`, and a main-session payload is recognized by its
main-shaped `transcript_path`. Only a payload with an unknown verdict falls back to the
process-tree walk, in which a 2-level claude chain is the main agent and a 3-level chain a subagent.

**Consequence worth knowing:** agent-team _teammates_ are not in the main agent's process tree,
so `LOOM_MAIN_AGENT_PID` is set but is not a live ancestor and the caller is not classified as a
subagent. Globally installed enforcement hooks gated on it therefore do **not** fire inside
teammates. The per-session `loom-hooks/post-tool-use.sh` is intentionally different: its validated
`LOOM_*` identity already scopes it to the stage, so a positive payload verdict marks a teammate as
a subagent before ancestry. A Task-tool subagent runs **in-process** (the same claude process as
the main agent), so payload identity is what classifies both shapes correctly.

## Portable Shell Helpers and the SubagentStop Ledgers

Hook scripts run on GNU and BSD (macOS) userlands under bash 5 and macOS `/bin/bash` 3.2, and the forms
differ where it matters. The rules, in `loom-hooks/_lifecycle.sh` unless noted:

- **Padded `wc`.** BSD `wc -c` left-pads its count, so a raw value fails `^[0-9]+$`. Every `wc -c`
  site strips whitespace inline with `| tr -d "[:space:]"` before testing it (never `$(( ))`); an
  unstripped count makes a hook skip silently, which can suppress a review round on macOS.
- **`loom_lifecycle_sha256`** uses `sha256sum`, else `shasum -a 256`; `loom_lifecycle_have_sha256`
  tells the caller whether either exists, and every bare `sha256sum` goes through the helper.
- **`loom_lifecycle_epoch`** tries the BSD form first (`loom_lifecycle_bsd_epoch`: `date -j -f`,
  accepting fractional seconds and a `Z` or `+hh:mm` zone) and falls back to GNU `date -u -d`. On macOS
  `date -u -d` is the set-kernel-DST option and can change the DST flag when run as root, while GNU
  date rejects `-j`, so the BSD attempt fails harmlessly there.
- **`loom_run_bounded <secs> <cmd...>`** (`_bounded.sh`, sourced by `_read_ledger.sh`) bounds a command with `gtimeout`, else
  `timeout`, else a pure-bash watchdog for stock macOS: a plain pipe from `_loom_bounded_start` (runs
  the command in the background on the caller's stdin and on fd 8, the caller's stdout, then writes the
  pid and, after `wait`, the exit status) into `_loom_watchdog` (keeps time with `read -t`, TERMs the
  pid after `<secs>` and KILLs it a second later, returns the reported status). Nothing signals the
  starter, the watchdog or the caller, because a signal reaching a freshly forked bash runs the
  caller's EXIT trap there (see [Hooks Shell Portability](../mistakes/hooks-shell-portability.md)).
  No process substitution: a macOS host job's Seatbelt profile denies opening `/dev/fd/<n>`. The
  fallback signals only the direct child (not its process group) and returns 143/137 where `timeout`
  returns 124; `subagent-stop.sh` counts all three as a harvest timeout. Every hook reads stdin
  through `loom_read_input`, which uses it, and `_read_discipline.sh` bounds `loom map --outline` with it.
- **Bash 3.2.** Guard every value expansion of a possibly empty array with `${arr[@]+"${arr[@]}"}`
  (`${#arr[@]}` is safe). Use `$$`, never `$BASHPID`. Here-strings and here-documents need a temp file
  (`$TMPDIR`, `/tmp`, `/var/tmp`, `/usr/tmp`, then the current directory; `set -e` does not stop the
  script when none is writable, the command just reads nothing), so a block path prints with `printf` inside `{ ... } >&2 || true` after `trap '' PIPE`, and trims
  with parameter expansion, never `read <<<`.
- **Blocking guards fail closed on a bad payload.** All ten blocking PreToolUse guards (`worktree-isolation`, `commit-filter`, `worktree-file-guard`, `plans-path-guard`, `codex-apply-patch`, `git-add-guard`, `loom-relay-guard`, `credential-guard`, `loom-control-subagents`, `loom-control-complete`) read stdin through `loom_read_payload_or_block <secs> <hook>` (`_bounded.sh`) or call `loom_require_payload` on the INPUT_JSON they already hold. Both refuse with exit 2, one `[<guard>/bad-payload]` stderr line and a ledger row, when the input is empty, not a JSON object, or has no non-empty string `tool_name`, and, without `jq`, with the missing-jq message (`loom_jq_missing_message` when `_common.sh` is sourced, else a fallback text). Call both as plain statements, never inside `$(...)`, whose `exit` would end only the subshell. `loom-hooks/tests/blocking-guards-bad-payload.sh` covers every guard and `worktree-file-guard-truncated-input.sh` expects exit 2. `loom-control-complete` writes the completion heartbeat for the main agent's pinned command, and on its fall-through path only when `loom_is_subagent` finds no subagent, so a subagent's call cannot refresh the lead's stall clock.
- **Ledger appends** (`loom_lifecycle_journal_ready`, the stop-skips append) require a regular file or an
  absent path, never a symlink: a planted FIFO would block the hook.
- **Heartbeat lock** (`_heartbeat.sh`). Every shell heartbeat and lifecycle-journal writer serializes with `mkdir` and `rmdir` alone: stock macOS Bash 3.2 has no `flock(1)`, and a hook primitive must not depend on the `loom` binary on `PATH`. A held lock is `<lock-dir>/owner.<pid>.<created>.<nonce>/`. A reclaimer removes only the name it examined and `rmdir` of the lock directory refuses while an owner is published, so a stale decision cannot hit a later owner. An unparseable entry is never removed, so the lock stays held and writers skip their refresh. Residuals: a clock step of over 5 s, and PID reuse within 5 s.
- **Tests.** `loom-hooks/tests/run-all.sh` runs in the `hook-syntax` CI job twice, plain and with
  `LOOM_HOOK_TEST_BSD=1`, which puts `loom-hooks/tests/bsd-shims/` (padded `wc`, BSD `stat` including
  `-f '%Lp'`, BSD `date` with `-r` and `-j -f`) first on PATH. Each shim carries a `# loom-bsd-shim`
  marker line, resolves the real tool from the PATH entries after its own position (skipping marked
  copies), stops with exit 125 when re-entered three deep (`LOOM_BSD_SHIM_DEPTH`), and execs the real
  tool unchanged when it is already BSD. `scripts/check-hook-syntax.sh` parses the extensionless shims as well. The
  `hooks-macos` job runs the suite on macOS with the real BSD tools, under `/bin/bash` 3.2. See
  [macOS CI Jobs](../concerns/platform-and-commit-gaps.md#macos-ci-jobs-and-remaining-bsd-gaps).

**Stop-skips ledger.** A skipped `loom-code-reviewer` stop leaves the review gate with no round and no
message, so `subagent-stop.sh` (`loom_subagent_stop_skip`) appends one row to
`.loom/work/subagents/<stage>/stop-skips.jsonl`: `{"ts":"<UTC>","agent_id":"<id>","agent_type":
"loom-code-reviewer","reason":"<code>"}`. It is diagnostic only: it never creates the directory,
follows a symlink, or changes the hook's exit code. A harvest that failed writes `review_harvest_failed`, suffixed with its cause when one is known: `.transcript_unusable`, `.no_start_evidence`, `.worktree_changed` (`commands/hook/review_harvest_failure.rs`) or `.timed_out`. A repeated stop for a round already recorded is a duplicate and writes no row. `verify/review/gate.rs::harvest_hint` compares the
`starts.jsonl` reviewer spawns with the recorded rounds, opens both ledgers read-only (no symlink, regular
file, size cap), and `loom stage review status` and the review gate's failure message print
`N reviewer spawns, M rounds, K stop events not harvested` with the last recorded skip reasons and a
pointer to re-run with `LOOM_HOOK_DEBUG=1`. Ledger text is filtered through `ledger_text` because a
session can write these files.

## Prompt-Submit Hooks and the `loom hook` Delegates

Two global `UserPromptSubmit` hooks run as separate processes on every prompt, each
printing at most one `hookSpecificOutput` object (`fs/permissions/hooks/config.rs`;
Codex registers `user-prompt-context.sh` as well, through
`fs/permissions/codex_hooks.rs`):

- **`skill-trigger.sh`** — a Python script despite the extension. It tokenizes the
  prompt (words, 2- and 3-word phrases, a plural-stripping stem pass, and a
  stopword list that a keyword present in the index overrides) and scores skills
  from `hooks/loom/skill-keywords.json`: a multi-word phrase scores 2, a single word 1, and one
  prompt word counts once per skill. A skill qualifies on a score of 2 from prompt keywords, or on a
  hit matching its own name beside its own repo marker. Skills with no `SKILL.md` on disk are dropped.
  Repository detection (`loom hook project-types`, which returns `root`, `types` and `truncated` from
  `ProjectProfile::discover`) runs only when a keyword scored: a detected type adds 1 ordering point
  and a marker, and never qualifies a skill by itself. At most `MAX_SUGGESTIONS = 5` are printed,
  strongest first; `loom-skills` is dropped whenever another skill qualifies. Each match is one line
  with the installed `SKILL.md` path, under a neutral "skills matching this request" header that makes
  no mandatory claim. The per-session ledger of already suggested skills is read only after a skill
  qualifies, and a failed ledger lookup does not suppress the suggestion. A prompt with no keyword
  match spawns no subprocess (`loom-hooks/skill-trigger.sh`).
- **`user-prompt-context.sh`** — a thin wrapper around `loom hook user-prompt`. It
  exits silently unless `LOOM_WORK_DIR` names a directory or a `.loom/work`,
   `doc/loom/knowledge` or `.loom/cache/context-v1` directory exists walking
  up from the working directory, runs the delegate under a 5 s timeout, and re-checks
  the 16 KiB payload ceiling on its own side because the `loom` on PATH may be older
  than the script. All retrieval, gating and delivery logic is Rust — see
  [Context Retrieval](context-retrieval.md).

**The delegates** (`commands/hook/`, filesystem-only — no subcommand may make a
model or network call; `loom hook --help` lists only `user-prompt`, `reconcile-graph` and
`pre-compact`, the rest are hidden): `user-prompt`, `pre-compact` (deletes only the compacting
session's prompt delivery record; `pre-compact.sh` calls it in worktree sessions and
`knowledge-orient.sh` on SessionStart `compact` in ordinary ones),
`reconcile-graph` (the detached, debounced source-graph self-heal), `context-ceilings` (the
`<main>:<subagent>` pair `post-tool-use.sh` caches), `project-types`, `relay` (behind
`loom-relay.sh`), `review-sweep` (records a handed-back reviewer whose stop event was dropped), `idle-stop` (the contract-writer block, relayed by `loom-relay-stop.sh`), `review-harvest` (`subagent-stop.sh`), and the brief delegates,
`worker-brief` (`spawn-guard.sh`, skipped for Codex-bound spawn types) and `reviewer-brief` (`subagent-start.sh`, only for a starting `loom-code-reviewer`; see "Reviewer Brief Hook"). The shell runs the hook-called delegates through `loom_run_bounded`
(`_bounded.sh`): 3 s for `context-ceilings` and `pre-compact`, 5 s for `worker-brief` and `reviewer-brief`, 10 s for `review-harvest`; every failure is a silent no-op.
Phases and state files: [Token Accounting and Receipts](token-accounting-and-receipts.md).

**`HookTarget`** (`context/hook_target.rs`, in the context layer so `map::quick` and the guards can reach it without importing `commands`) is the one environment-to-scope
resolution the `user-prompt`, `pre-compact` and `reconcile-graph` delegates share,
so the prompt-time reader and the background writer cannot derive different overlay
addresses. `from_environment` tries a real stage first — `LOOM_STAGE_ID` (validated
with `validate_id`) plus `LOOM_WORK_DIR`, the stage record loaded, the plan from
`delivery::plan_key`, overlay `OverlayScope::Stage`, and a `pull_stage` the brief's
"Pull more" footer may name — then falls back to the checkout: `local_overlay_key`
(`_local` / `map-<dir>`), `OverlayScope::Local`, no `pull_stage`.
`snapshot_policy()` maps those to `SnapshotPolicy::StageOverlay` and
`SnapshotPolicy::LocalCurrent`, and `retrieval_config()` loads `RetrievalConfig`
from the MAIN project root behind a worktree.

**Telemetry.** The prompt hook appends a `prompt-brief` event (`items`,
`estimated_tokens`, `omitted`) when it prints a brief, and `prompt-abstained` with a
reason — `floor`, `all-delivered`, `over-ceiling`, `no-retrieval` or `no-target` —
when it does not. Both are written only when the state directory already exists, so
an unrelated repository never grows a `.loom/work/` tree. `loom knowledge telemetry`
summarizes them per stage.

## Hook Environment Variables and Embedding (constants.rs)

### LOOM_* Env Vars Available to All Hooks

Set by the wrapper script before `exec claude` (`orchestrator/terminal/launch/wrapper.rs`: `kind_env`,
`work_dir_env`, and `LOOM_SESSION_TYPE`):

| Variable               | Purpose                                                                                    |
| ---------------------- | ------------------------------------------------------------------------------------------ |
| `LOOM_SESSION_ID`      | Current session ID                                                                         |
| `LOOM_STAGE_ID`        | Current stage ID                                                                           |
| `LOOM_SESSION_TYPE`    | Session kind (`stage`, `knowledge`, `merge`, `adjudication`, `contract`), every kind       |
| `LOOM_WORK_DIR`        | Absolute path to the state directory (`.loom/work`)                                        |
| `LOOM_MAIN_AGENT_PID`  | Process PID (set dynamically, NOT in settings.json)                                        |
| `LOOM_WORKTREE_PATH`   | Absolute worktree path (worktree sessions only)                                            |
| `LOOM_MERGE_SESSION=1` | Set for merge resolution sessions only                                                     |

**Per-session identity gotcha (LOOM_MAIN_AGENT_PID, LOOM_STAGE_ID, LOOM_SESSION_ID):** Must NOT be in ANY settings-file env block: settings `env` overrides the process environment, so a persisted value from an earlier session shadows the wrapper's fresh exports (wrong-stage `loom memory` entries, heartbeats for the wrong session, commit-filter misidentifying the main agent). The wrapper script is the ONLY writer; `fs/permissions/settings/identity.rs::scrub_session_identity_env()` strips these keys wherever settings are generated, copied, or merged (`generate_hooks_settings`, `create_worktree_settings`, worktree settings.local.json copy, `refresh_worktree_settings_local`, `ensure_loom_hooks_local`). Only the stable `LOOM_WORK_DIR` is persisted in settings env. `refresh_worktree_settings_local` merges main-repo permissions INTO the worktree's own settings (worktree base wins for env/hooks/defaultMode). **Claude Code applies the MAIN repo's settings env to sessions in linked worktrees** (observed v2.1.217), so worktree-side scrubbing alone is insufficient: the run path heals the main files too, `scrub_main_repo_settings_identity()` at `loom run` startup (`prepare_repo_for_run`) and `scrub_session_identity_env()` inside the sync fold-back (`merge_permissions_with_lock`), which rewrites the main settings.local.json on every stage completion (see mistakes.md 2026-07-23).

### Hook Embedding (constants.rs)

`LOOM_HOOKS` in `loom/src/fs/permissions/constants.rs` embeds the hook scripts with `include_str!`; `install_loom_hooks()` installs them under `~/.claude/hooks/loom/`. The binary uses the embedded sources, so a script change needs a rebuild and asset installation. The inventory includes invoked hooks and sourced libraries; sourced libraries have no event trigger. The nine guards that decide whether a Bash command runs are built into the binary and have no script ([Built-in Guards](#built-in-guards-loom-hook-run)). Global registration is defined in `fs/permissions/hooks/config.rs`, session registration in `loom/src/hooks/config.rs` and the capsule builder, and Codex registrations in `fs/permissions/codex_hooks.rs`.

`knowledge-orient.sh` is registered globally on `SessionStart` and points a fresh non-stage session to `doc/loom/knowledge/INDEX.md`. It exits silently inside a stage, on `compact` or `resume`, and when no index exists inside the git root.

## Pre-commit chaining and control paths

`install_pre_commit_hook` (`git/hooks.rs`) installs in the directory git runs hooks from (`git/hooks/location.rs`): `.git/hooks`, or a `core.hooksPath` inside the repository, untracked and reached through no symlink. Another `core.hooksPath` is refused with its reason, unless the hook is already there, which is how an operator serves a shared one. A foreign executable hook is preserved byte-for-byte as `pre-commit.loom-original` and invoked after Loom through the installed wrapper. An earlier Loom section is replaced in place, keeping every other byte; markers that do not bound one section, a hook without an executable shebang, and a symlink whose target is missing are refused untouched. Hook control-path classification refuses existing symlink ancestors when their link and destination cannot be represented by one protected prefix.

## Spawn Guard: Untyped Spawns (`loom-hooks/spawn-guard.sh`)

The `"" | general-purpose | claude | Plan)` arm in `loom-hooks/spawn-guard.sh` handles
untyped spawns. The behavior depends on whether the stage gate passes.

- **Inside a live stage session** (`GATE_PASSED`: `LOOM_STAGE_ID` set and `LOOM_MAIN_AGENT_PID` a live ancestor) the spawn is denied with exit 2, whether or not a `model` was passed.
- **Anywhere else** an untyped spawn that names a `model` proceeds with a `LOOM_HOOK_WARN` in `additionalContext`, and one that names none is denied with exit 2: it would inherit the spawning session's model. `LOOM_STAGE_ID` leaks into plain shells ([session-identity-env](../mistakes/session-identity-env.md)), which is why the live-ancestor test gates the stricter denial.
- **No rewrite anywhere.** The hook never changes the call's `model` or prompt and sets no permission decision: auto permission mode refuses an Agent call whose input a PreToolUse hook rewrote ([mistake](../mistakes/hooks-shell-portability.md#spawn-guard-rewrote-agent-calls-that-auto-mode-then-refused)). It prints only a denial (exit 2) or an `additionalContext` warning or advisory; `hooks_spawn_guard_gate.rs::spawn_guard_source_never_rewrites_a_call` pins it. A typed spawn with no `model` is resolved (agent definition, else a built-in table) for the `spawns.jsonl` row only.
- **Briefs arrive at SubagentStart.** Inside a live stage, contract or knowledge session (`GATE_PASSED` and `LOOM_SESSION_TYPE`, the kinds whose starts claim briefs) the guard computes the worker brief (only PreToolUse sees the prompt) for every typed spawn except `loom-code-reviewer` and `codex:*`, and leaves it in the brief handoff; `subagent-start.sh` claims it and delivers it with the Rule 5 preamble as one SubagentStart `additionalContext`. A `loom-code-reviewer` gets the reviewer brief instead, in all the room the preamble leaves ([Brief Handoff](#brief-handoff-spawn-guardsh-to-subagent-startsh)).
- **Reviewer model.** A `loom-code-reviewer` spawn whose `model` or `effort` differs from the pair `loom hook reviewer-model` prints is denied, and the message names the values to re-issue with (`loom_reviewer_model_override`, `_spawn_policy.sh`). `loom stage review status <stage-id>` prints that pair as `Next reviewer: model=<m> effort=<e>`.
- `TYPED_AGENTS` names the typed alternatives. `tests/spawn-guard-*.sh` pin both arms.

## Brief Handoff (`spawn-guard.sh` to `subagent-start.sh`)

SubagentStart carries `session_id` (the parent's), `prompt_id`, `agent_id` and `agent_type`, but no prompt or description, and when it fires neither the subagent's transcript nor the parent's Agent `tool_use` exists yet. The prompt-dependent worker brief is therefore computed at PreToolUse and handed over through files (`_spawn_policy.sh`):

- **Write.** Every such spawn leaves one entry: `loom_brief_handoff_put` writes `{session_id, prompt_id, agent_type, brief}`, `brief` `null` (a marker) when the worker brief is empty (no selection, a failed or slow `loom hook worker-brief`, a non-string prompt), to a `tmp-<epoch>-...` file in `$LOOM_WORK_DIR/subagents/<stage-id>/brief-handoff/` (directory 0700, symlinks refused) and renames it to `<epoch>-<key>-<pid>-<random>.json`, so a reader never sees a partial entry. `<key>` is `<crc>x<length>` from `cksum` over the session, `prompt_id` and agent type, so one directory listing shows a start every entry of its key. Each write purges files older than `LOOM_BRIEF_HANDOFF_TTL` (600 s) by the epoch leading their name.
- **Validation.** The worker envelope is checked as strictly as the reviewer's (`_loom_brief_json ... first`): its marker is the first line and no other line starts, after leading whitespace, with `<!-- loom-`. `worker_brief.rs::render_brief` refuses such a line too, so it never files a delivery record for a brief the hook drops.
- **Claim.** SubagentStart carries no prompt or `tool_use_id`, so with two pending entries of one key `loom_brief_handoff_take` cannot tell a parallel same-type wave from a refused spawn's leftover (a later hook, auto mode, the user) followed by a new spawn, and a wrong brief is worse than none. It delivers a brief only when exactly one unexpired entry of its key is pending and none is being claimed (a `.claimed-<pid>` name of its key); a marker counts as an entry and delivers nothing. The count comes from the names of one listing. The one entry is taken by renaming it to `.claimed-<pid>`, then read (checking the whole key stored in it) and deleted: only the winner of the rename reads it, so two concurrent starts never both deliver one, and a start whose entry another start removed delivers nothing. With more than one, the start renames every pending entry to its claimed name before deleting any, so a start that lists in between sees a claimed name beside any entry still pending and delivers nothing either. `prompt_id` usually stays the same for a whole stage session, so the key separates sessions and agent types, rarely turns.
- **Resumed agents.** Claude Code fires SubagentStart again for the same `agent_id` when it resumes an agent (SendMessage). Briefs are delivered only where the start's `starts.jsonl` row is written (`briefs_gate`): a live stage, contract or knowledge session with an existing `LOOM_WORK_DIR` and safe stage, `LOOM_SESSION_ID`, payload session and agent ids; an `agent_id` already there gets no context and claims nothing (`agent_resumed`). Elsewhere nothing records agent ids, so a resumed agent gets the preamble again.
- **Limit.** A same-type wave whose guards all run before its first start gets no worker briefs. A refused spawn's leftover costs the next spawn of its key its brief, nothing worse: that spawn's entry (brief or marker) makes two, and both are dropped (the TTL is the backstop for a key with no later spawn). A `cksum` collision between two keys never delivers the other key's brief (the stored key is compared) but can cost both their briefs. A start killed between its rename and its delete leaves a `.claimed-<pid>` file that marks its key busy until the TTL purge, so starts of that key deliver no worker brief meanwhile. Revisit if SubagentStart gains the `tool_use_id` or the prompt.
- **Size.** Claude Code caps one `additionalContext` string at 10,000 characters and swaps a longer one for a preview and a file path. `subagent-start.sh::emit_context` measures bytes (never fewer than characters) and joins the preamble with the worker brief or, for a reviewer, the reviewer brief; the preamble stays whole and the brief gets the room left, cut at a line boundary with a `[loom: the rest of this ...-byte brief was cut ...]` line when it does not fit. The reviewer brief is built to fit that room (`MAX_BRIEF_BYTES`), so the cut is only a final guard. A worker brief cut or never claimed still has the delivery record `store_record` filed at issue.

## Reviewer Brief Hook (`loom hook reviewer-brief`)

`subagent-start.sh` adds a brief that loom computes to the start context of every `loom-code-reviewer` in a live stage session (`_spawn_policy.sh::loom_reviewer_brief`; the gate is spawn-guard's: `LOOM_STAGE_ID` set and `LOOM_MAIN_AGENT_PID` a live ancestor), last, after the preamble and the worker brief. The hook reads no stdin, gets `/dev/null`, runs under `loom_run_bounded` for 5 s and fails open: a missing command, a timeout, a bad envelope or empty output changes nothing, and is reported only through `loom_debug`. The body sits inside a nonce envelope (`<!-- loom-reviewer-brief ... -->`, the same nonce rule as the worker brief), so text in an agent-written statement cannot close it; `clean`/`single_line` (`verify/review/report.rs`) strip control and Unicode format characters (bidi overrides, zero-width) from every agent-written value, and `fence_for` picks a code fence longer than any backtick run inside the text. The section arrives as hook context, apart from the prompt, so `agents/loom-code-reviewer.md` says only that section is loom's and one pasted into the prompt is context. The stage signal tells the orchestrator not to paste the brief (`orchestrator/signals/v2_section_review.rs`).

- **Code** (`commands/hook/reviewer_brief.rs`, `reviewer_brief_plan.rs`). The brief lists the stage's current test-integrity events (`integrity::current_events`) with each lost assertion statement (at most 25 per event, 400 bytes per statement) and asks for a finding for every lost guard that no equal or stronger check replaces. An event the stage description names as expected, with its reason, needs a finding only when the changed statement no longer asserts what that reason describes (the stage orchestrator pastes its INTEGRITY line into every reviewer prompt); an accepted event is context only. The whole brief, integration section included, is capped at `MAX_BRIEF_BYTES`: `HOOK_CONTEXT_MAX_BYTES` (10,000, equal to `subagent-start.sh`'s `CONTEXT_MAX_BYTES`) less the preamble and its blank-line separator, so the preamble plus the brief fit one hook context; `reviewer_brief_budget_tests.rs` pins the sum, the shared cap and a worst-case integration-verify brief. Omitted events get a line naming them. A stage the daemon cannot read yields `{}` and the hook adds nothing.
- **Changed files** (`commands/hook/reviewer_brief_changes.rs`): any other stage gets the files its worktree changed against the merge base with the target branch (capped; the rest are counted), each followed by the `loom map --outline` rows for it, because the reviewer has no shell and learns where to Read first. Outline rows come only from `map::views::render_outline`; with no overlay and no base at the main checkout's HEAD the outlines are silently omitted ([concern](../concerns/knowledge-retrieval-reach.md)).
- **Integration-verify** also gets the files the plan's merged stages changed, the plan's brief directory and every stage's `consumer_deferred`. Loom records no plan base commit, so the files are the sorted union, over every other non-knowledge stage with a `completed_commit`, of the paths between `merge-base(<merge>^1, completed_commit)` and `completed_commit`, where `<merge>` is the merge in the target's first-parent history whose second parent is that commit (`plan_changed_files`, using `control_paths::{accepted_change_base, changed_paths}` as `orchestrator/signals/retrieval.rs` does). A stage with no such merge is listed as not found and adds no files; knowledge stages commit on the target directly and are skipped. The fixed part (`integration_head`: heading, brief directory, `consumer_deferred` stages, stages not found, each list byte-capped) is reserved before the events; the file list comes last and takes the room the events leave, so any cut drops files first, and a `... <n> more not listed, by directory: ...` line counts the rest. A failed stage listing reports `stage listing failed: ...` rather than "no stage of this plan has completed".
- **Fixtures** for a command that spawns a stage-bound `loom` write `test_support::write_main_checkout_identity(repo, work_dir)` first: every pinned-git path requires `main-checkout-identity.json`, and a fixture without it can never pass against a correct implementation ([mistakes/contract-autonomy-delivery](../mistakes/contract-autonomy-delivery.md#a-reviewer-brief-fixture-spawned-a-stage-bound-command-without-a-checkout-identity)).
- **Reviewers have no Skill tool** (`tools: Read, Glob, Grep`), so a brief that tells a reviewer to load a security or concurrency skill cannot be followed; quote the checklist into the brief instead.
- Integration-verify's parallel review gains a performance dimension; its reviewer reads the whole plan's change and the briefs.

## Path Resolution and Working-Directory Tracking

Two resolvers carry the same rules: `hooks/guard/paths/containment/` for the built-in Bash guards and `loom-hooks/_containment.sh` for the file-tool scripts. Each decides soundly or says it cannot. The function names below are the shell ones.

- **Physical resolution.** `loom_normalize_path <base> <path>` returns the absolute physical path a token names from `<base>`. Before a `..` pops a component the prefix built so far is made physical (`cd -P`), so `<wt>/.loom/work/../x` is `<repo>/.loom/x` (every worktree's `.loom/work` is a symlink into the main checkout). `loom_normalize_word` wraps it for git targets, the scratch exemption and `cd` tracking: it rejects a word with a glob, brace or backslash-escape component, which bash expands before `..` applies. The resolver returns 1 for `~user`, any other `$` and a backtick.
- **`loom_track_cwd`** (after `loom_tokenize_command`) fills `LOOM_TOKEN_CWD[i]`, the physical directory token `i` runs in, or `""` when unknown. It follows `cd` through `&&`, `;` and newline only. A `cd` behind `&&` after an unverified one stays unverified; behind `||`, `|`, `&` or a redirection the cwd becomes unknown. **Taint rule:** a separator holding `(`, `)`, a backtick or an empty body (a `$(` or `sh -c` splice) makes every segment after the first directory change unknown, and a segment with `cd`, `pushd`, `popd`, `eval`, `source` or `.` counts as a directory change. A `CDPATH` mention makes later `cd` unknown. Every extension only adds unknown cases (fail closed).
- **`loom_path_class <abs>`** prints `state` (`<repo>/.loom/work`, `.git`), `sibling` (another stage's worktree), `worktree`, `scratch` or `outside`. The scratch class is keyed on `LOOM_SCRATCH_DIR` alone, never on `TMPDIR`: the root must be absolute, an existing non-symlink directory owned by the uid (`_loom_scratch_root`), and a root inside the repo is never scratch. Hooks inherit the daemon environment, and the Bash tool's `TMPDIR=/tmp/claude-<uid>` exists only inside each command, so a TMPDIR key would class every uid-owned fixture as scratch.
- **Scratch expansion.** A `$LOOM_SCRATCH_DIR` or `${LOOM_SCRATCH_DIR}` token expands to the hook's value only while `LOOM_SCRATCH_EXPAND=1` (`_loom_scratch_expand_allowed`). The command forfeits it when it could reassign the variable (`${LOOM_SCRATCH_DIR:=x}`, `eval`, `source`, `.` at a command word) or when the tokenizer set `LOOM_TOKEN_LITERAL_DOLLAR`, which it does for a single-quoted, backslash-escaped or nameless `$`. The tokenizer owns that test because it drops quotes and escapes, and `$\LOOM_SCRATCH_DIR` or `"$"LOOM_SCRATCH_DIR` produce the same token text as a real read.

## What Each Changed Guard Decides

- **`worktree-isolation`** (`hooks/guard/isolation/`). A `../` token is resolved against the tracked cwd and blocks only a target whose class is neither `worktree` nor `scratch`. A `..` pair whose cwd is unknown is warned; one whose glob, brace or escape component precedes a later `..` cannot be resolved and blocks. A single `..` that cannot be resolved stays allowed. Accepted residual: a glob component before one `..` (`cat .loom/w*/../x`) resolves lexically and reaches only `<repo>/.loom`. `git -C`, `--git-dir` and `--work-tree` are blocked unless the target is this worktree or scratch, and always when the cwd is unknown. A `$PWD` or bare `pwd` decision uses the logical working directory, `pwd -P` the physical one ([the mistake](../mistakes/shell-command-matchers.md#a-ported-containment-check-used-the-physical-cwd-for-the-shells-logical-pwd)).
- **`worktree-file-guard.sh`.** Write confinement covers the worktree. The Read tool may open this session's harness `tool-results/*` files (`allow_tool_results`) and a regular uid-owned file under the literal `/tmp/claude-<uid>` outside another session's uuid directory (`allow_tmpdir`); Grep and Glob get neither. Read, Glob and Grep also pass for plain uid-owned single-link files under an installed skill's directory (`allow_skill_file`). The root is the literal `/tmp/claude-<uid>` because hooks never see the Bash tool's TMPDIR. A hook test whose fixtures sit under that root cannot prove a block, so fixtures live outside it (`loom-hooks/tests/_fixture_base.sh`: `<uid-root>/loom-fixtures/<fixed uuid>`).
- **`loom-control-complete`** (`hooks/guard/finish/`). Only a payload classified main gets the hook's `allow`, with `updatedInput` carrying `timeout` and `description` only: for the exact pinned command and for `loom stage complete <own-id>`, bare or followed by `2>&1` and one `| tail/head -N`, rewritten to the pinned one. A subagent gets no allow and the plain spelling stays refused. `run_in_background` and `dangerouslyDisableSandbox` never ride on the allow. It refuses any Bash command whose text reads as a stage completion, heredoc and quoted script text included, so write such text with the Edit or Write tool.
- **`commit-filter`** (`hooks/guard/git/commit_filter/`). The scratch exemption lifts the subagent `git commit`/`git add` rule and the no-git-commit rule only when every git segment targets a verified scratch repository and the other words are harmless; a command with no git segment is never exempt, and a redirected git segment never is. The subagent completion deny and the isolation-bypass rule (`unset LOOM_MAIN_AGENT_PID`) are unchanged. A relay or filter consumer wrapped in `{ }`, `if` or `while` hides the relay line and is refused.
- **`subagent-verify-guard`** (`hooks/guard/verify/`). A subagent may compile: `cargo check`, `cargo build`, `cargo test --no-run` (the flag counts only before `--`), `tsc --noEmit` without a watch flag or `false`, `<pm> run build`. It blocks every `cargo fmt` form, `cargo clippy`, unfiltered test suites and `lint`/`typecheck` scripts, whose bodies are not inspected. `tsc --noEmit false` is read as tsc with file argument `false` and passes. The main agent of a live standard stage is blocked only on an unfiltered test suite.
- **`loom-relay-guard`** (`hooks/guard/relay/relay_guard/`). Runs only with `LOOM_SESSION_ID` and `LOOM_SCRATCH_DIR` set. A relayed control or `check` command may not run in the background, be captured, redirected, or piped into anything but a final `tail -N`, and no loom pipeline may filter a `LOOM_RELAY` line. An invocation whose command word sits inside a substitution, backticks, subshell or `sh -c` payload is refused as captured. A pipe or redirect on a brace group, `if` or loop is charged to the loom call inside it. The first stderr line of a block starts with `[loom-relay-guard/<rule>]`.
- **Read gate** (`read-guard.sh`, `hooks/guard/discipline/`). An unoutlined first whole read warns; an outlined one keeps the deny-once ([Read Gate](read-gate.md#rule-1-is-deny-once)).

## Block Ledger and `loom hook blocks`

`loom_record_block <guard> <rule> <tool> <subject>` (`_common.sh`, for the scripts) and `hooks/guard/block_ledger.rs` (for the built-in guards) append one JSON line `{ts,stage,session,role,guard,rule,tool,subject}` to `$LOOM_WORK_DIR/heartbeat/<stage>.blocks.jsonl`. `role` is `subagent` when `loom_payload_agent_verdict` says so, else `main`; `subject` keeps its first 300 bytes (UTF-8 safe). The Claude lane only: it writes nothing when `LOOM_CODEX_FORWARD` is set (the codex sandbox denies `<repo>/.loom`), when `LOOM_WORK_DIR` is not an absolute existing directory, or when `jq` is missing. It appends only when the ledger is absent or a regular non-symlink file of at most 4 MiB (size read with `stat`, never `wc`, which would open a swapped-in FIFO), under `umask 077`, with no lock, and every failure is silent. `loom init` and `loom clean` delete it unarchived.

Recorded guards and rules: `worktree-isolation` (the isolation rules, `policy-load`), `worktree-file-guard` (per rule), every blocking guard (`bad-payload`), `loom-control-complete` and `loom-control-subagents` (`not-pinned` and `control-error`), the built-in guards' `unparsed` and `internal` refusals, `subagent-verify-guard` (`subagent-verify`, `gate-once`), `commit-filter` (`subagent-git`, `no-git-commit`, `subagent-complete`, `isolation-bypass`, `ai-attribution`), `git-add-guard` (`dangerous-add`), `loom-relay-guard` (`relay-stdout`, `relay-filter`) and `read-discipline` (`first-read`). Every recorded block's first non-empty stderr line starts with `[guard/rule]`. The guards that record nothing are listed in [Hook and Code-Quality Debt](../concerns/code-quality-and-hook-debt.md).

`loom hook blocks [--since-hours N] [--by-rule]` (`commands/hook/blocks.rs`) reads `$LOOM_WORK_DIR/heartbeat` verbatim when the variable is set (non-UTF-8 included), else `WorkDir::new(".")`, and prints `reading <dir>` first. It reads the last 4 MiB and 50,000 lines of each `*.blocks.jsonl`, opened `O_NOFOLLOW|O_NONBLOCK` and checked as a regular file on the opened handle, counts a line over 4,096 bytes as malformed, and prints every control character as `?`. The default window is 168 hours and lists the 20 newest blocks; `--by-rule` prints counts per `guard/rule`, split by role, with three sample subjects each.

## Testing Guards

- **Fixture base.** Fixtures that must not sit under `/tmp/claude-<uid>` (`allow_tmpdir` opens every plain uid-owned file there, and the Bash tool's `TMPDIR` is that root) go to `<uid-root>/loom-fixtures/<fixed uuid>` (`loom-hooks/tests/_fixture_base.sh`), not `<checkout>/loom/target/tmp`: in a stage worktree the checkout path holds `.worktrees/<id>`, so `loom_cwd_worktree` would put every fixture cwd inside that worktree. A test whose fixtures come from `mktemp` in `${TMPDIR:-/tmp}` and expects a Read outside the worktree to block passes no more.
- **Rust contract fixtures** (`loom/tests/hook_false_positive_contracts/`) set `GIT_CEILING_DIRECTORIES=<temp root>` for every hook run, because the temp root (`CARGO_TARGET_TMPDIR`) sits inside the checkout and `git rev-parse` in a scratch dir would find the outer repository. Their temp paths hold `.worktrees/`, which is why the cross-worktree rule exempts absolute tokens that resolve to class `worktree` or `scratch`. Hook tests drive the built-in guards through `loom hook run <name>`; a harness that needs a hook file path uses `test_support::write_guard_shim`, a bash shim that execs the binary and keeps the process-tree shape. A new test file that spawns the built binary, a frozen contract included, must be listed in `SANCTIONED_SPAWNERS` (`loom/tests/integration/binary_spawn_guard.rs`).
- **Ledger contract.** The first non-empty stderr line of every recorded block, after `trim_start`, starts with `[guard/rule]`; for `worktree-isolation`'s heredoc banners that is the `=====` line, so the tag goes there.
- **Run hook tests plainly.** The installed `commit-filter` guard blocks any command line containing `env -u LOOM_MAIN_AGENT_PID` as an isolation bypass, even one that only runs a hook test; the scripts scrub the hook environment inside `run_hook`. A functional test of a subagent verdict builds its own claude chain: the session's `LOOM_MAIN_AGENT_PID` is not visible in the stage Bash sandbox (PID namespace).
- **Sandbox limits.** `UnixListener::bind` fails with `EPERM` inside the stage Bash sandbox; `commands/hook/tests_blocks_files.rs` makes the socket inode with `nix` `mknod(S_IFSOCK)`. `loom/tests/integration/hooks_subagent_verify_guard.rs` asserts `std::env::temp_dir()` holds no `claude`, so run it with `TMPDIR` set to a claude-free writable directory.

## Built-in Guards (`loom hook run`)

Ten PreToolUse guards are compiled into the binary and registered as `<absolute loom binary> hook run <name>`: `commit-filter`, `git-add-guard`, `worktree-isolation`, `subagent-verify-guard`, `loom-relay-guard`, `loom-control-complete`, `loom-control-subagents`, `poll-guard`, `prefer-modern-tools`, `graph-answer`. Nine judge Bash commands and can block; `graph-answer` is advisory and judges Bash and Grep calls (`TOOL_SCOPES` in `registry.rs`, read through `Guard::handles`, instead of a field on every guard literal). `no-preexisting-failures.sh` is an advisory Bash shell hook. The shell libraries (`_parser.sh` and friends) remain for scripts that act after a command ran and cannot block it.

**`graph-answer`** (`hooks/guard/tools/graph_answer/`) answers an `rg`/`grep` command or Grep call that searches for ONE identifier (`pattern.rs` finds the pattern, honouring shell substitutions and GNU option values) with the definition sites from `map::quick::definitions`: `Source graph: <name> is defined at <path:line (kind)>; ... This search still runs`. It never blocks, fires once per symbol per agent (the `symbols` session ledger, appended under a lock so concurrent calls answer once), stays silent when the identifier has 0 or more than 8 definitions, when no graph is persisted, or when the lookup passes `LOOKUP_BOUND` (1 s, run on a thread the process abandons at exit). A debug build exceeds the bound on this repository, so measure with a release binary. The lookup resolves the checkout root from the hook cwd, so a subdirectory cwd works.

**Layout** (`loom/src/hooks/guard/`): `registry.rs` (one `Guard { name, check, on_bad_payload, requires_env }` row per guard), `entry.rs` (payload, deadline, verdict to exit code), `context.rs` and `identity.rs` (environment, parsed command, caller classification), `paths/`, `block_ledger.rs`, `session_ledger.rs` (TSV counters byte-compatible with the shell hooks), and one group directory per concern (`git/`, `isolation/`, `verify/`, `relay/`, `finish/`, `discipline/`, `tools/`). `hooks/guard/context.rs::Context::parse` parses the command once with `parser::shell_lex`.

**Registration.** `fs/permissions/hooks/config.rs` rows are `Handler::Script` or `Handler::Loom("hook run <name>")`; `fs/permissions/codex_hooks.rs` writes the Codex `hooks.json` the same way, and session capsules take the binary from `CapsuleInputs.loom_bin`. The global table has 42 PreToolUse rows (`graph-answer` registers for Bash and for Grep) and one PostToolUse row (`AskUserQuestion`). Session capsules add their own event hooks. The path is the absolute path of the running binary (`hooks/loom_bin.rs::resolve`): when it cannot be resolved, install and repair fail and write nothing. A bare `loom` would resolve through the inherited `PATH`, and a registration naming a missing program exits 127, which does not block, so every guard would fail open. `ownership::is_loom_guard_command` recognises the rows loom wrote. Programs a guard runs are resolved on `LOOM_HOOK_PATH`, else `PATH`, because hooks run outside the sandbox.

**Fail-closed rules.** Exit 0 allows (a warning or a pinned command rides on stdout); exit 2 blocks with `[<guard>/<rule>]` starting the first stderr line; exit 1 would not block, so no failure path uses it. Nothing in the entry logs, because a tracing line would precede the tag.

| Case | Result |
| ---- | ------ |
| Unknown guard name | exit 0 with a stderr warning (a settings file can outlive the binary that wrote it) |
| `tool_name` outside the guard's tools (Bash; `graph-answer` also Grep) | allow |
| Command the lexer refuses | `[<guard>/unparsed]`, exit 2, only for a `Blocking` guard whose needles the command names; every other guard allows |
| Guard panic, or past `GUARD_DEADLINE` (20 s watchdog; Claude Code allows 60 s) | `[<guard>/internal]`, exit 2 |
| Unreadable payload | block for `git-add-guard`, `commit-filter`, `worktree-isolation`, `loom-relay-guard`, `loom-control-complete`, `loom-control-subagents`; allow for `subagent-verify-guard`, `poll-guard`, `prefer-modern-tools`, `graph-answer` |
| `requires_env` unset | allow before reading the payload (`loom-relay-guard`: session id and scratch dir; the two control pins: stage and session id) |

`registry/interest.rs` holds each guard's `ParseInterest`: `worktree-isolation` (path blocks cannot be listed as needles; the sandbox confines writes), `poll-guard`, `prefer-modern-tools` and `graph-answer` are `Never`, so they allow an unparsed command; `entry.rs::refuse_unparsed` applies the rest.

**Lexer** (`loom/src/parser/shell_lex.rs`, shared with the criterion hazard lints and the base-tree evaluator): `lex` gives a flat token stream, `parse` gives commands with redirects, nesting depth, heredoc bodies and enclosing groups, with `$(..)`, backtick, `sh -c` and `env -S` scripts parsed in turn. Limits that fail closed (`parse.rs`, `scan.rs`): 4 splice levels, 131072 bytes per `sh -c` script (splice extraction in `splice.rs`), 32 nested substitutions, depth 64, 16384 commands, 8 MiB of nested scripts, a step budget for arithmetic probes, and `ParseError::Ambiguous` where bash reads text two ways. Inside `[[ ]]` operators scan as ordinary operators, except inside the parenthesis groups of the `=~` operand, where `<` and `>` are regex text; a word-initial `#` is regex text inside that operand and a comment elsewhere in `[[ ]]` (`syntax/conditional.rs`). An extended glob where a command name stands fails with `ParseError::ExtglobCommand`. `bash_differential_tests.rs` compares the lexer with real bash. Gap: substitutions inside an unquoted heredoc body run in bash and no guard parses them ([Hook and Code-Quality Debt](../concerns/code-quality-and-hook-debt.md#built-in-guard-gaps)). Before probing the lexer with deep or adversarial input, cap memory and time ([the mistake](../mistakes/shell-command-matchers.md#an-uncapped-probe-of-the-shell-lexer-took-67-gb)).

## Shell Lexer Design Choices

- Each `$(..)` body is scanned by a nested scanner, so quotes and heredocs inside it cannot close it; the nesting cap keeps an adversarial payload from overflowing the stack, which would exit by signal instead of 2.
- A subshell closer followed by a pipe, `&` or a redirect emits a wordless closer command at the enclosing depth, so a group's pipe or redirect reaches guards without adding commands to the common unpiped subshell shape. To find a pipe's consumer take the command right after the pipe: a depth-filtered search skips a subshell whose closer is dropped.
- Reserved-word position is scanner state. Bash reads reserved words after `fi done esac } ]] ))`, `coproc NAME`, `function NAME`, `time -p` and `for NAME do`; missing one lets a case-pattern closer end a `$(..)` early.
- `env -S` strings are parsed as nested scripts sharing the `sh -c` splice budget.
- `$$` is consumed as one parameter; `$$` followed by an opener is ambiguous inside quoted or balanced text. `${..}` nests only at `${`.
- Arithmetic probes charge a per-scan step budget; exhausting it fails closed.
- The guard entry builds hook JSON by hand (`block_ledger::json_object`) because `serde_json` without `preserve_order` sorts keys.
- A shell hook's behaviour is established by running it, never by reading it; a port's differential tests compare with real bash.

- Bash 3.2 reads several constructs twice or textually, and the lexer models each or refuses as `Ambiguous`: a `$(..)` is walked once to find its extent (`#` is a comment first in the body or after a blank or newline) and again when expanded (only after a blank or newline); the outermost `<(`/`>(` end is found by counting parentheses; an unquoted heredoc body line ending in an odd number of backslashes joins the next before the terminator comparison; `$` split by backslash-newline from `( { [ ' "` is refused (`bash32.rs`, `heredoc.rs`, `expand.rs`).
- Every single-quoted span inside `${..}` and arithmetic is read for substitutions, because quotes set the extent there and are literal at expansion.
- `=~` is armed only as the binary operator of a `[[` term, tracked the way bash parses terms, including word continuation across a substitution or glob.

## Codex-Native Subset

Loom installs scripts under `~/.codex/hooks/loom/` and merges its registrations into
`~/.codex/hooks.json` (`loom/src/fs/permissions/codex_hooks.rs`), preserving other registrations.

- `SessionStart` runs `knowledge-orient.sh` on startup or clear.
- `UserPromptSubmit` runs `skill-trigger.sh --codex` and `user-prompt-context.sh`.
- `PreToolUse` on `Bash` runs the modern-tools, commit, subagent verification, Git staging,
  worktree and polling guards, plus `no-preexisting-failures.sh`.
- `PreToolUse` on `apply_patch` runs `codex-apply-patch.sh pre` and `no-preexisting-failures.sh`.
- Codex has no `PostToolUse` registration.

The stage worker uses an isolated Codex home. Its native boundary sets `LOOM_CODEX_FORWARD=1`
(`native_worker/boundary/environment.rs`). That marker suppresses Codex skill suggestions,
prompt context, knowledge orientation and writes to the stage's block ledger.
