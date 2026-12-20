# Measurement: subagent context size

- Question: How many tokens does each kind of session or subagent receive before it starts work, and which figures in the doctrine have no recorded source?
- Date: 2026-12-20
- Scope: one installation: its completed runs and 30 days of session transcripts. Most runs are loom building loom. No data from other installations exists.
- Tree: the repository between commits 9740b8c7a and 27253c181. File and line references drift, so read the code again before relying on one.
- Produced by: a read-only subagent (sonnet)
- Status: evidence, not instructions

## 1. Claude typed subagents

**(a) Agent definition bodies.** Measured with `wc -c agents/*.md`:

| Agent | Bytes | Tokens (est.) |
|---|---|---|
| loom-software-developer | 1,859 | ~460 |
| loom-software-engineer | 5,876 | ~1,470 |
| loom-senior-software-engineer | 5,971 | ~1,490 |
| loom-lead-engineer | 8,110 | ~2,030 |
| loom-code-reviewer | 9,284 | ~2,320 |
| loom-logic-prober | 4,944 | ~1,240 |
| Explore | n/a | n/a |

Explore is built in, so there is no loom body. I did not measure the size of Claude Code's own system prompt and tool block.

**(b) What the SubagentStart hook injects.** The hook is `loom-hooks/subagent-start.sh`, and `emit_context` is at lines 144-178. It builds one `additionalContext` string with a hard cap of `CONTEXT_MAX_BYTES=10000` (line 69).

- Untyped agents (`""`, `general-purpose`, `claude`, `Plan`, `codex:*`) get nothing (line 147). Explore is not excluded, so it gets the preamble.
- Every typed agent gets `_subagent-preamble.txt`: 3,770 bytes measured, ~940 tokens. It is not gated. Its first line says "CLAUDE.md is already in your context".
- Inside a live stage, contract or knowledge session (`briefs_gate`, lines 113-124) the hook adds up to two more parts. The first is the worker brief that `spawn-guard.sh` computed at PreToolUse and handed over through `brief-handoff/`. The second is, for loom-code-reviewer only, the reviewer brief. Worker brief and reviewer brief are each cut to the room left under the 10,000-byte cap (`fit_brief`, lines 77-98).
- The worker brief is knowledge retrieval, not plan text.
  - `loom hook worker-brief` (`loom/src/commands/hook/worker_brief.rs`) builds a query from the spawn description and prompt, capped at 2,048 bytes (`WORKER_QUERY_MAX_BYTES`, line 113).
  - It calls `retrieve_for_stage` with `stage_brief_budget_tokens`, default 3000 (`loom/src/context/config.rs:178`).
  - It drops plan documents (`scope_pack`, `worker_material`).
  - After the cap, the worker brief has about 6,200 bytes (~1,550 tokens) at most.
- The reviewer brief (`reviewer_brief.rs`) holds the stage's test-integrity events and lost assertions. A non-integration stage also gets its changed files with outline rows. Its cap is `MAX_BRIEF_BYTES = 10_000 - preamble.len() - 2`, which is 6,228 bytes.
- The hook also runs `loom hook review-start` and `review-sweep`. These write ledger rows and inject nothing.
- The worst-case hook payload is 10,000 bytes (~2,500 tokens). A resumed agent gets none (`agent_resumed`).

**(c) CLAUDE.md in a subagent.**

- Subagents do receive `~/.claude/CLAUDE.md`: `doc/loom/knowledge/conventions/guidance-channels-and-plugin-scope.md:112` says "subagents do receive `~/.claude/CLAUDE.md`".
  - The same line says a SessionStart `additionalContext` "does not reach subagents (probe-verified)".
  - So the user-level file reaches them whole: 21,044 bytes, ~5,260 tokens (`wc -c CLAUDE.md.template`).
- The project `CLAUDE.md` is 1,943 bytes here (`wc -c CLAUDE.md`). I did not probe whether it loads into a subagent. Estimated yes, ~490 tokens.

**(d) Skill listing, MCP schemas, stage signal.**

- The stage signal does not reach subagents. It goes only to the main agent. The preamble says subagents get only the preamble and brief parts above.
- I did not measure the skill listing or MCP tool schemas that reach a subagent.
- No doc in the repo says they are excluded. Claude Code's harness decides this.

**(e) Knowledge retrieval into subagent prompts.** The only injection I found is the SubagentStart worker brief above. It is bounded to ~1,550 tokens and sits inside the 10,000-byte cap.

- I saw no prompt-submit hook that targets subagents. `user-prompt-context.sh` has no `agent_id` handling.
- `read-guard.sh` uses `agent_id` for per-agent read ledgers, not for injecting content.
- I did not size the PreToolUse hints.

## 2. Where the doctrine figures come from

- **28,000 boot:** `doc/loom/knowledge/mistakes/subagent-orchestration.md:99` says "every spawn pays a boot cost (median first request about 28k tokens in September 2026)".
  - `skills/loom-orchestration/SKILL.md:151` repeats it as "about 28,000 tokens before it reads anything".
  - No raw measurement file is checked in.
  - `loom/src/commands/usage/sections/peaks.rs` computes the "first request's resident size" per subagent. That is probably the tool that produced it.
- **55,000 startup and orientation:** `skills/loom-plan-writer/references/stage-sizing.md:79` and `SKILL.md:166` state it as "about 55,000 tokens" with no source.
  - The only other hit is an unrelated "about 55,000 tokens" in `doc/plans/optim-token/index.md:114`, about rereads.
- **Sonnet peak median 86,000:** `stage-sizing.md:77` and `SKILL.md:164`. I found no source.
- **Codex "each job starts near 23,000":** `skills/loom-plan-writer/references/codex-implementers.md:125` and `SKILL.md:200`. A brief repeats it at `doc/plans/briefs/stage-throughput/common.md:96`: "a cold job costs about 23,000 tokens". No raw source.

I could not trace the 55,000, 86,000 and 23,000 figures to a measurement file. They look like outputs of `loom usage` that were pasted into doctrine.

## 3. Briefs mechanism

- **Delivery.**
  - A plan brief file under `doc/plans/briefs/<plan>/<stage>/<worker>.md` is a plain file. The loom code I read does not deliver it.
  - The orchestrator's spawn prompt names the file, and the subagent reads it with Read. That read counts as the subagent's own tool result.
  - The hook-delivered "brief" (section 1b) is a separate thing: retrieved knowledge, not the plan brief.
- **Verification.** I did not trace `loom plan verify` brief-reference checks. `loom/tests/reviewer_brief_guard_contracts.rs` and `worker_table.rs` exist but I did not open them.
- **Size of real briefs.** Measured with `fd -e md . doc/plans/briefs -x wc -c {}`: count 577, median 7,401 B (~1,850 tokens), p90 16,015 B (~4,000 tokens), max 64,674 B (~16,200 tokens). The max is `stage-throughput/doctrine/doctrine-text.md`. It contains a pasted doctrine text, not a worker task.
- **Three samples.**
  - `planner-polish/visual-and-chat/b1-busy-text.md` (1,284 B). It is a haiku-tier mechanical edit with a table of 7 files and the exact messages to wrap. It also has a one-line vitest command and a pointer to `common.md` D10. No pasted code.
  - `pressure-fallback-and-plan-stats/.../w4-plan-statistics-dialog.md` (7,504 B). Sections: Problem, Files you own, What to build, Check before reporting, Report. It has 2 code fences.
  - `planner-background-activity-and-skills/.../w3-bridge-table.md` (16,049 B). It has "What exists (verified 2026-11-10; anchor by symbol, lines drift)", a settled Design, Tests, Done-when and Traps. It has code fences, which I did not count.

## 4. Codex workers

- `AGENTS.md.template` is 9,162 B (~2,290 tokens), against a ceiling of 12,288 (`loom/src/assets/mod.rs:22`). That file's own comment says "Codex loads ~/.codex/AGENTS.md into every session".
- The codex prompt text is `loom/src/orchestrator/signals/format/codex_native.rs` and `codex.rs`. I did not find or size a codex worker preamble file.
- The per-job prompt is the orchestrator's own text.
  - The doctrine says the job gets "A shell plus the navigation kit" and "Doctrine comes from AGENTS.md and the worker prompt" (`codex-implementers.md:30`).
  - Codex does not get CLAUDE.md, the preamble or loom skills.
- Unverified by me: the exact kit text size and the launch command in `native_start.rs`. My grep there returned nothing.

## 5. Stage main agent

- Measured with `wc -c .loom/work/signals/*`: only one signal file exists, `session-<session>-<timestamp>.md`, at 73,707 B (~18,400 tokens). It is one sample from a heavy stage, with a prior dispute and frozen contracts.
- Section bytes from `awk` over its `##` headings:

| Section | Bytes |
|---|---|
| Assignment (the plan stage text) | 25,707 |
| Execution Rules | 7,694 |
| Knowledge Brief | 7,490 |
| Review Gate | 5,749 |
| Frozen Contracts | 4,497 |
| Runtime interfaces (§12) | 4,428 |
| Goal-Backward Verification | 3,400 |
| Stage Memory | 3,113 |
| Acceptance Criteria | 2,324 |
| Immediate Tasks | 1,990 |
| Recommended Skills | 1,625 |
| Sandbox Restrictions | 1,539 |

- Signal line 18 says "Binding rules: ~/.claude/CLAUDE.md". CLAUDE.md is loaded separately, not inlined.

## Totals (fixed token load before any task reading)

All are estimates (bytes/4) and add up measured parts only. Add the unmeasured harness block: system prompt, tool schemas, skill listing and MCP. The 28k median boot implies roughly 17-19k for that block.

- **Haiku developer:** body 0.46k + preamble 0.94k + worker brief up to 1.55k + user CLAUDE.md 5.26k + project CLAUDE.md 0.49k ≈ 8.7k loom-controlled. About 28k with the harness block. The spawn-prompt brief file, median ~1.85k, is read afterwards.
- **Sonnet implementer (`loom-software-engineer`):** same sum with the 1.47k body ≈ 9.7k loom-controlled, about 28k with the harness block.
- **Code reviewer:** body 2.32k + up to 2.5k hook payload (preamble plus reviewer brief) + 5.26k + 0.49k ≈ 10.6k loom-controlled, about 28-29k with the harness block.
- **Codex job:** AGENTS.md 2.29k + prompt (unmeasured). The doctrine figure is ~23k, unsourced.
- **Stage main agent:** signal 18.4k (one sample) + CLAUDE.md 5.26k ≈ 23.7k loom-controlled, plus the harness block. Orchestration skill 26,373 B (~6.6k) loads on demand.
