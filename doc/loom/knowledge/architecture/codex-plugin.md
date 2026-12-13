# Codex Plugin

>

## Install and identity

- Marketplace `openai-codex` from GitHub `openai/codex-plugin-cc`; plugin name `codex`.
- Observed installed version **1.0.6** (`claude plugin list --json`), install path
  `~/.claude/plugins/cache/openai-codex/codex/<version>/`.
- Needs the `codex` CLI on PATH (observed `codex-cli 0.146.0`) and an authenticated `~/.codex/auth.json`.
  Codex initialises a sqlite state runtime under `~/.codex`; a sandbox that denies writes there kills
  every run with `failed to initialize state runtime` (exit 1) before any model call is made — and
  some wrapper paths still exit 0, so read stderr, not the exit code.

Non-interactive CLI:

```bash
claude plugin marketplace add openai/codex-plugin-cc    # add <source>
claude plugin install codex@openai-codex --scope user   # user|project|local, default user
claude plugin list [--json]
```

## The codex-rescue subagent

Outside Loom stages, use the Agent tool with `subagent_type: "codex:codex-rescue"` or run `/codex:rescue`. In a gated stage, `loom-hooks/spawn-guard.sh` refuses `codex:*` and directs the main agent to `loom subagents start --provider codex`. See [Native Codex Workers](codex-concurrency.md#codex-lane-availability).

The installed plugin's `agents/codex-rescue.md` declares a Sonnet agent that invokes Codex. Specify the requested Codex model and reasoning effort in the prompt.

Wrapper contract (all from the plugin's agents/codex-rescue.md):

- Exactly ONE Bash call to `node "${CLAUDE_PLUGIN_ROOT}/scripts/codex-companion.mjs" task ...`, and it
  returns that stdout **verbatim**, with no commentary before or after.
- It forwards `--model` / `--effort` **ONLY when the request names them** ("Leave `--effort` unset unless
  the user explicitly requests a specific reasoning effort"; "Leave model unset by default").
  **Therefore model and effort MUST be written into the prompt text you hand the subagent.**
- Valid `--effort` values: `none`, `minimal`, `low`, `medium`, `high`, `xhigh`
  (`VALID_REASONING_EFFORTS`, `scripts/codex-companion.mjs:71`).
- It adds `--write` by DEFAULT unless read-only / review-only behaviour is requested.
- `spark` maps to `--model gpt-5.3-codex-spark`; `--resume` adds `--resume-last`, `--fresh` does not.
- Left to itself it picks **background** for open-ended tasks — so say foreground explicitly.

## Plugin-owned hooks and Loom-native hooks

| Event        | Script                       | Timeout |
| ------------ | ---------------------------- | ------- |
| SessionStart | `session-lifecycle-hook.mjs` | 5s      |
| SessionEnd   | `session-lifecycle-hook.mjs` | 5s      |
| Stop         | `stop-review-gate-hook.mjs`  | 900s    |

The Stop gate is **OPT-IN**: `main()` returns early unless `config.stopReviewGate` is set
(`stop-review-gate-hook.mjs:154-156`; `defaultState()` sets it `false`), and
`STOP_REVIEW_TIMEOUT_MS = 15 * 60 * 1000`. When it does run and fails it emits
`{"decision":"block", ...}`. loom also binds Claude Stop, via `loom-relay-stop.sh` — **both run**.

Those are the external Claude plugin's hooks. Loom separately installs a Codex-native subset under
`~/.codex/hooks/loom/`; see [Hook System](hook-system.md#codex-native-subset).

## Install scope: user or project, not local

Enable the plugin at user or project scope for ordinary Claude Code sessions. User scope uses `~/.claude/settings.json`, project scope uses `.claude/settings.json`, and local scope uses `.claude/settings.local.json`.

Loom launches its sessions with `--setting-sources user,project` (`orchestrator/terminal/launch/capsule.rs`). The capsule skips local plugin keys. The Codex implementer license adds no plugin settings. See [Claude Code Plugin Scope in Loom Repos](../conventions/guidance-channels-and-plugin-scope.md).

## What Codex Actually Reads

Codex reads an AGENTS.md file for project instructions. `loom install-assets` installs the user copy at `~/.codex/AGENTS.md` (`assets/install.rs::install_doctrine`). Native stage workers receive their brief and navigation instructions from `native_worker/prompt.rs`. See [Native Codex Workers](codex-concurrency.md#codex-lane-availability).
