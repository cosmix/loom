# Brief: w6-doctrine

> README hand-over: `README.md` is not in this stage's `files:`. Do not edit it. Where this brief names a README sentence, put the old and new text in your report instead; the plan's `knowledge-distill` stage applies every README sentence once all stages have merged.

Stage `signal-defects` of PLAN-loom-priority-fixes. Worker: codex terra. One concern: two README sentences that the stage's fixes make false. Siblings: w2 to w5 and w1-baseline. You touch one file and change no code.

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only `README.md`. Run no git command, never touch `.loom/`.
- Plain declarative prose: no emoji, no "not X but Y" contrasts, no stock words (robust, seamless, crucial, leverage).
- Change only the two passages below. Do not realign the table, do not touch any other line. Other stages edit other lines of this file at the same time.
- Finish inside 1500 seconds.

## Files you own (write)

`README.md`

## Read-only

Everything else.

## Steps

1. Find the configuration table row whose first cell is `subagent_timeout_secs` (`rg -n 'subagent_timeout_secs' README.md`; the row near line 1147, in the table with the columns Field, Required, Notes). Its Notes cell today says the budget is "Seconds of tool silence before the monitor warns `appears hung` (default 300); the advisory idle budget death is judged against - never the `--timeout` on the single owned `loom subagents watch --worker ... --timeout 3600` call". The budget is not advisory: three budgets of silence make the orchestrator kill the session and re-queue the stage. Replace the Notes cell text (keep the cell's leading and trailing pipe and the row on one line) with: `Seconds of silence before the monitor warns `appears hung` (default 300). The monitor kills a session that stays silent for three budgets, writes a stall handoff and re-queues the stage; after two such recoveries the stage parks for a person, and a session that never made a tool call parks after one budget. A running host job, a growing foreground command, a native Codex worker or a recorded completion blocker holds the kill back. Never the `--timeout` on the single owned `loom subagents watch --worker ... --timeout 3600` call`. Keep the other two cells of the row as they are.
2. Find the paragraph that begins `Entries are typed (` in the memory section (`rg -n 'carries no recitation' README.md`). In it the sentence `A recovery signal, written when a crashed, hung or retried session is recovered, carries no recitation, so a recovered session reads its journal with `loom memory list --stage <stage-id>`.` is wrong: a recovery signal carries the same recitation section. Replace that sentence with: `A recovery signal, written when a crashed, hung or retried session is recovered, carries the same recitation section; when the journal is empty it says so, while a fresh signal says so only when it resumes a stage from a handoff. A session can also read its journal with `loom memory list --stage <stage-id>`.` Leave the rest of the paragraph unchanged.

## Traps

- The README also says "flags hung sessions after 300s and parks stalled stages for a person": still true, leave it.
- The numbers in step 1 (three budgets, two recoveries) mirror `STALL_ESCALATION_MULTIPLIER` and `MAX_STALL_RECOVERIES` in the code; do not change them to anything else.

## Check commands

```text
rg -n 'carries the same recitation section' README.md
rg -n 'advisory idle budget' README.md
```

The first command prints one line; the second prints nothing.

## Report

The two lines changed (line numbers), anything unresolved.
