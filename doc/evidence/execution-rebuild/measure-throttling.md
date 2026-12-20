# Measurement: throttling and provider limits

- Question: What does loom know about provider rate limits and quota, how does a throttle surface per provider, and did throttling occur in 30 days?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

## 1. What loom knows about provider limits (measured, `loom usage --quota`, rg, file reads)

- **Pollers and cadence.** `loom/src/quota/poller.rs:29-33` polls every 180 s (`POLL_INTERVAL`). It doubles the interval on failure up to 900 s (`MAX_BACKOFF`). After a 429 it waits at least 300 s, or the server's `Retry-After` (`poller.rs:111`, `claude.rs:55`). Claude is read over HTTP with a 10 s timeout. Codex is read through `app-server` with a 15 s deadline. The pollers run only while the daemon or the plan server runs.
- **Freshness.** A reading is "fresh" under `STALE_AFTER_SECS = 600` (`quota/model.rs:59`). `budget.rs:15-21` also requires no error and at least one window.
- **Current output.** `loom usage --quota` printed:
  - `Claude: 7d 49% used, resets in 7h19m.`
  - `Codex: 7d 0% used, resets in 6d19h.`
  - The Claude cache file `~/.loom/quota/claude-<hash>.json` has `observed_at` 1797766702, which is the current minute. It has one window (`seven-day`) and no five-hour window.
  - There is no agy line yet. agy's quota arrives in the plan's Stage 5 (`IN_PROGRESS-PLAN-agy-support.md:543-549`), polled through `agy usage --json` every 180 s.
  - `~/.loom/quota/` holds 13 stale per-token `.lock` files, a known leak in `claude-quota-poller.md`.
- **Threshold.** `QUOTA_PRESSURE_PERCENT = 75.0` is at `budget.rs:5`. `under_pressure` (`budget.rs:26`) requires a window at 75% or more and more than `PRESSURE_MIN_SECS_TO_RESET` (1800 s) until reset.
- **Readers.** Only the pressure check in `budget.rs` reads the constant. The other quota readers (TUI ledger, web meters, `usage` history and comparison, `global_stats`) display or log used percent.
- **Reaction to pressure.** The only effect is a text line in the `## Model Budget` section of the stage signal. It is a routing hint, such as `CLAUDE_ROUTING`, addressed to the main agent. No code pauses, slows or reroutes work. This was checked by rg over `orchestrator`, `native_worker` and `agent_state`, which found no consumer outside signal text.
- **Fixed admission caps.** The fixed caps are `MAX_ACTIVE_PER_STAGE = 6` and `MAX_QUEUED_PER_STAGE = 32` (`native_worker/ids.rs:8,10`). Admission refuses a seventh worker (`admission.rs:205`). It does not look at quota.

## 2. How a throttle surfaces per provider

- **Claude Code transcripts (measured).** An error appears as an assistant row with `isApiErrorMessage:true`, an `error` field and synthetic text. Loom's own parser at `plan_session/transcript/records.rs:139` reads these rows, but only for plan-session notices (`NoticeKind::ApiError`), not for orchestration.
  - Overload text: `API Error: 529 Overloaded...` (field `error: server_error`).
  - Network text: `Can't reach the API server...` and `Connection lost mid-response`.
  - Login expiry text: `Login reached its time limit · Please run /login` (field `error: authentication_failed`).
  - I found no `system` rows carrying `retryAttempt` or `retryInMs`. Claude's internal retries leave no trace in the transcripts.
  - I did not see any 429 or "usage limit reached" text in the structured rows. Free text containing those phrases appears in 164 transcript files, but I did not classify them. Most are probably discussion of the topic (inferred, not checked).
- **Codex native workers (read from code).**
  - `protocol/wire.rs:40-42,203-209` parses the `error` notification with `message` and `will_retry`.
  - `machine/turns.rs:61-85` has no arm for it, so it falls to `_ => Vec::new()` and is dropped.
  - A `turn/completed` with `status: failed` finishes the unit as `Outcome::Failed`, with the error text or "turn failed" (`turns.rs:128-132`). No classification into rate limit, overloaded or quota, no retry and no backoff.
  - `turn/start` errors also fail the unit (`model.rs:34`).
  - The orchestrator's `FAILURE_RULES` (`orchestrator/retry.rs:84+`) is keyword matching on the failure reason. It has no throttle category.
  - `NATIVE_DEADLINE_SECS = 1500` bounds each unit.
- **agy.** The plan says nothing on throttle, rate-limit or error classification. rg for throttle, rate or exhaust finds only quota polling (`agy usage --json`) and the shared 6-active/32-queued limits.
- **Stuck on a usage-limit prompt.** Not detected (inferred from rg over `orchestrator` and `agent_state` for "usage limit", "limit reached" and "stuck"). Hung-session detection (`orchestrator/monitor/parked.rs`) is activity-based and never looks at text.

## 3. History, last 30 days (measured: Python scan of 2,899 Claude JSONL files, 6.3 GB, deduped by message id; 840 Codex rollouts)

- **Claude events.** 14 API-error rows in total. There were no 429s and no genuine usage-limit events.

| Kind | Count | Days |
|---|---|---|
| 529 Overloaded | 6 | 2026-11-23 (4), 2026-12-07 (2) |
| Login expired (authentication_failed) | 5 | 2026-12-10, at 14:51, 15:08 and 15:21 |
| Network or DNS (ENOTFOUND) | 2 | 2026-11-24 |
| Connection lost mid-response | 1 | 2026-12-08 |

- **Worst days.**
  - 11-23, 09:42-09:48: agents with a request in the same minute were 7, 4, 1 and 2, and 10 within ±1 minute. 1 to 2 of them were main sessions.
  - 12-07, 07:27: 6 agents in the same minute, 7 within ±1 minute.
  - 12-10: the login expiry hit with 0 agents active, so it was not load related.
- **Concurrency.** The highest seen in one minute was 23 transcript files (3 main sessions, so about 20 subagents) on 2026-12-07 08:33, with no error. Peaks of 19 and 18 files on 12-02 also had none.
- **Codex.** I found no error events in the 840 rollouts. Those hold 11 `turn_aborted` and no error-type payloads, and `rate_limits` is present in every `token_count` event. The highest `used_percent` seen was 96.0. Up to 23 rollouts had a `token_count` in one minute (2026-12-15 07:59), with no error.

## 4. Peak requests and tokens per minute (measured, same scan)

Tokens are input (including cache creation and cache read) plus output, over all agents on one account.

| Family | Peak requests/min | Date (UTC) | Peak tokens/min | Date (UTC) |
|---|---|---|---|---|
| opus | 105 | 12-18 19:28 | 12.36M (12.33M in, 27k out) | 12-18 19:28 |
| sonnet | 172 | 12-02 10:22 | 25.30M (25.22M in, 84k out) | 12-02 10:27 |
| haiku | 85 | 12-07 08:33 | 4.23M | 12-07 08:36 |
| all families | 405 | 12-19 08:07 | 31.93M (142 requests) | 12-02 10:27 |

- About 25k requests in the scan carry a model name matching none of the three. They are likely synthetic or non-Claude names, and I did not classify them.
- Request counts are not fully comparable across families. Some rows have no id and are keyed by `requestId` or `uuid`.
- Input is nearly all cache reads, so a count of billable or uncached tokens would be far lower. I did not compute it.

## 5. What an admission controller is missing (inferred from sections 1 to 4)

- **Machine-readable now.**
  - Claude and Codex quota windows (`used_percent`, `resets_at`) in `~/.loom/quota/*.json`, polled every 180 s. agy will join in Stage 5.
  - Codex per-turn `rate_limits` in rollout `token_count` events. Loom does not read this live.
  - Codex `error` notifications carrying `will_retry`. Loom drops them.
  - Terminal turn status and message for Codex workers.
  - The Claude `isApiErrorMessage` rows with an `error` code. Loom parses them only for plan sessions.
  - Admission counts: active and queued per stage.
- **Only text in a session.**
  - Which Claude error occurred (overloaded, network or login). Loom has no class for it.
  - Claude's internal retries, which leave no transcript row.
  - Codex failure causes, which sit in free-text error strings.
  - Any "usage limit reached" prompt, if one appears.
- **Absent.**
  - Any provider-level count of in-flight requests or agents, since admission is only per stage and per native lane.
  - Requests per minute and tokens per minute tracked live.
  - Per-model quota. Claude's cache holds only the seven-day window here.
  - Provider response headers (`Retry-After` and rate-limit headers) for the agent sessions themselves.
  - Throttle classification and backoff for Codex or agy workers.
  - A feedback path from any quota reading to admission. The 75% signal reaches the main agent only as text.
  - Any throttle event to calibrate against. The corpus has no 429 and no usage-limit event, so no observed concurrency threshold exists, and the highest observed concurrency without a throttle was about 23 agents (3 main sessions).

The scripts and data (`scan.py`, `scan.json`, `an1.py`, `an2.py`, `an3.py`, `an4.py`) were scratch files that were not kept.
