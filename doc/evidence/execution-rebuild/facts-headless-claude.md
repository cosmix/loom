# Facts: headless Claude Code

- Question: What do the Claude Code documents state about running `claude -p` as a headless worker, including follow-ups, sessions, caching, limits and subscription use?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

All URLs are under `https://code.claude.com/docs/en/`. Where the docs are silent I say "not documented".

1. **`claude -p` capabilities.** Yes to all of it.
   - Tools: `--allowedTools "Bash,Read,Edit"`. Without a permission mode, `-p` starts in Manual mode (v2.1.302+) and denies calls that need approval.
   - Permission: `--permission-mode` (`default|manual|acceptEdits|plan|auto|dontAsk|bypassPermissions`), `--permission-prompts none` (v2.1.259+), `--permission-prompt-tool`.
   - Settings and hooks: `--settings <file-or-json>` (regular file, max 2 MiB). Without `--bare`, `-p` runs hooks from settings and discovers MCP servers. With `--bare`, hooks passed via `--settings` do NOT run, so don't use `--bare` if you need your hooks.
   - MCP: `--mcp-config` (waits for pending servers up to `MCP_TIMEOUT`, 30 s) and `--strict-mcp-config`.
   - Model and effort: `--model`, `--effort low|medium|high|xhigh|max|ultracode`, `--fallback-model`.
   - Sandbox: the `sandbox` settings key applies in `-p` (sandbox troubleshooting is covered on the headless page). I did not find a dedicated `--sandbox` flag.
   - Documented hook events: PreToolUse, PostToolUse, Stop, SubagentStart and SubagentStop. SubagentStart is shown configured in `settings.json` on sub-agents.md.
   - URLs: headless.md, cli-reference.md, permission-modes.md, sub-agents.md, agent-sdk/agent-loop.md.

2. **Follow-ups.**
   - `--input-format stream-json` with `--output-format stream-json --verbose`: each stdin message must be one newline-terminated JSON line. Stdin is capped at 256M characters without a newline; beyond that it exits with code 1.
   - `--replay-user-messages` echoes your messages back.
   - A message sent during tool calls reaches Claude after those tools finish. If the turn has ended, it starts a new turn.
   - The exact CLI stdin message schema is not documented as a wire protocol. The documented shape is the SDK's `SDKUserMessage`: `{type:"user", message:{role:"user",content:...}, parent_tool_use_id:null}`. A raw stdin interrupt message is not documented either. For cancel, `interrupt()` (SDK, streaming input only) or SIGINT ends the turn.
   - Resume: `claude -p --resume <id> "prompt"` or `-p --continue` both work, and `--resume` takes a session ID or an absolute path to the `.jsonl` file. `--fork-session` is available. If two `-p` runs resume the same session at once, both write one transcript and messages can be lost.
   - Cache: the main conversation, including `-p` and SDK turns, gets a one-hour TTL only on a Claude subscription within plan usage. It gets five minutes on an API key, a cloud provider, or credit overage. `promptCacheTtl` or `CLAUDE_CODE_PROMPT_CACHE_TTL` (`5m` or `1h`, v2.1.242+) overrides this. Subagent and other non-main requests default to five minutes, set via `CLAUDE_CODE_SUBAGENT_PROMPT_CACHE_TTL`. A resume reads from cache whatever prefix is unchanged and still within the TTL.
   - URLs: headless.md, errors.md, agent-sdk/streaming-vs-single-mode.md, prompt-caching.md, sessions.md.

3. **Agent SDK.**
   - Programmatic equivalent: yes. TypeScript `query()` with `prompt: AsyncIterable<SDKUserMessage>` plus `interrupt()`, `setModel()`, `setPermissionMode()`, `close()`. Python `ClaudeSDKClient`.
   - Options: `cwd`, `settings`, `sandbox`, `hooks` (callbacks), `agents`, `agent`, `maxTurns`, `maxBudgetUsd`, `effort`, `model`, `sessionId`, `resume`, `persistSession`, `abortController`.
   - Mechanism: the SDK spawns a `claude` CLI subprocess per session (hosting.md).
   - Credentials: the quickstart documents `ANTHROPIC_API_KEY` or Bedrock, Vertex, Foundry. The overview says: "Unless previously approved, Anthropic does not allow third party developers to offer claude.ai login or rate limits for their products, including agents built on the Claude Agent SDK."
   - Subscription use: whether the SDK reuses the CLI's subscription login is not documented. `CLAUDE_CODE_OAUTH_TOKEN` from `claude setup-token` is documented for scripts and CI on Pro, Max, Ultra, Team and Enterprise plans. `--bare` ignores it.
   - Legal: legal-and-compliance.md says developers building products should use API keys. It also says an end user may sign in to the unmodified Claude Code binary with their own subscription.
   - Concurrency: no documented per-login cap on concurrent sessions. The docs state only "N concurrent sessions takes N subprocesses" (about 1 GiB RAM and 1 CPU each as a starting point) and that large parallel-subagent fan-outs can hit rate limits.
   - URLs: agent-sdk/overview.md, agent-sdk/quickstart.md, agent-sdk/hosting.md, authentication.md, legal-and-compliance.md.

4. **Rate and usage limits.**
   - Result: with `--output-format json`, check `is_error` first. A rate limit or failed sign-in gives `is_error: true` while `subtype` stays `"success"`. `result` holds the error text, which may be empty.
   - Result fields: `api_error_status` (HTTP status) and `terminal_reason` (e.g. `api_error`, `blocking_limit`).
   - Stream: `system/api_retry` events carry `attempt`, `max_retries`, `retry_delay_ms`, `error_status`, `error` (category such as `rate_limit` or `overloaded`) and an optional `usage_limit{resets_at, rate_limit_type}`. `rate_limit_event` carries `status: allowed|allowed_warning|rejected`, `resetsAt`, `utilization`, `errorCode: "credits_required"`.
   - Retry: built in. `CLAUDE_CODE_MAX_RETRIES` is capped at 15. `CLAUDE_CODE_RETRY_WATCHDOG=1` keeps retrying 429 and 529 for unattended runs, bounded by `..._MAX_WAIT_MS` and `..._MAX_USAGE_LIMIT_WAIT_MS`.
   - Exit codes: 0 on success, non-zero on failure, 143 on SIGTERM, 1 for bad stdin. A full per-cause exit-code table is not documented. The SDK page says an error result makes the process exit non-zero.
   - Usage-limit auto-resume is documented for interactive sessions only.
   - URLs: headless.md (Handle API retries), agent-sdk/agent-loop.md (Handle the result), agent-sdk/typescript.md (`SDKRateLimitEvent`, `SDKResultMessage`), agent-sdk/python.md (`ResultMessage`), errors.md (Tune retry behavior).

5. **Subagents and `--agent`.**
   - Subagents (Agent tool) work in `-p` and the SDK. They start in the background, and Claude decides whether to wait. Nesting is up to three layers, set by `CLAUDE_CODE_MAX_SUBAGENT_SPAWN_DEPTH`. `--forward-subagent-text` puts subagent output in the stream with `parent_tool_use_id`.
   - `--agent <name>` runs the main thread as a custom agent. It overrides the `agent` setting. `--agents '<json|file>'` defines agents inline, and the file form is print-mode only (v2.1.281+). SDK equivalents are `agent` and `agents`.
   - URLs: sub-agents.md, headless.md (Follow subagent messages), cli-reference.md.

6. **Transcript and session ID.**
   - Transcript path: `~/.claude/projects/<project>/<session-id>.jsonl`, where `<project>` is the working-directory path with non-alphanumerics replaced by `-`. You can relocate it with `CLAUDE_CONFIG_DIR` and `CLAUDE_CODE_PROJECT_DIR_NAME`. `--no-session-persistence` (print mode) disables writing, and the default retention is 30 days (`cleanupPeriodDays`). The entry format is internal and changes between versions.
   - Session ID: `--session-id <uuid>` (SDK `sessionId`) lets you choose it.
   - `-p` sessions are hidden from the picker and from plain `--continue`, but `--resume <id>` finds them in any project.
   - URLs: sessions.md, cli-reference.md.

7. **Caps.**
   - Turns: `--max-turns n` (print mode only) ends with subtype `error_max_turns`. A queued stream-json message starts a fresh turn with its own limit.
   - Budget: `--max-budget-usd` (print mode only) ends with `error_max_budget_usd`. It is a client-side estimate and can overshoot by one response plus running subagents. Totals restored from a resumed session do not count toward it.
   - Time: no top-level session timeout is documented. Use `maxTurns`, and `CLAUDE_ASYNC_AGENT_STALL_TIMEOUT_MS` as a subagent stall watchdog. `BASH_DEFAULT_TIMEOUT_MS` and `CLAUDE_CODE_PRINT_BG_WAIT_CEILING_MS` (10 minutes) cover Bash and background work.
   - URLs: cli-reference.md, agent-sdk/agent-loop.md, agent-sdk/hosting.md (Known limitations), headless.md.

8. **Cache sharing.**
   - Same directory: sessions run in parallel in the same directory build matching prefixes and can read each other's cache.
   - Different directories: they build different prefixes (the auto-memory path and working-directory announcement differ) and miss each other's cache.
   - Same model, speed and effort level are also required. Caches are isolated between organizations and, on some providers, between workspaces.
   - Mitigation: `--exclude-dynamic-system-prompt-sections` moves per-user context out of the system prompt to improve reuse across machines.
   - Subagents warm a separate cache from their parent's.
   - URL: prompt-caching.md (Cache scope).
