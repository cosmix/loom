# Brief: w2-budget-copy

Stage `signal-defects` of PLAN-loom-priority-fixes. Worker: codex terra. One concern: rewrite the subagent budget copy so it states what the orchestrator really does. Siblings in the same tree: w3-merge-rules, w4-feedback, w5-memory, w6-doctrine, w1-baseline. You touch one file.

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the file named under "Files you own". Run no git command, never touch `.loom/`.
- Plain declarative prose in every string and comment: no emoji, no "not X but Y" contrasts, no stock words (robust, seamless, crucial, leverage).
- A production file stays under 400 lines, a function under 50 lines (test functions too).
- A doc comment (`///`) contains no bare `<` or `>` outside backticks (rustdoc runs with `-D warnings`).
- No placeholder code, no TODO. Finish inside 1500 seconds.

## Files you own (write)

`loom/src/orchestrator/signals/format/helpers.rs`

## Read-only

Everything else. Do not edit `tests_cache.rs` (w5-memory owns it and updates the `ADVISORY` needle to the phrases below), `sections_contract_tests.rs` or `tests_size.rs` (w1-baseline re-records them afterwards). The frozen contract file is `loom/tests/signal_defects_contracts.rs`: read it if it exists, never edit it.

## Interfaces pinned

- `pub(crate) fn format_subagent_timeout_section(timeout_secs: u64) -> String` keeps its name, visibility and signature. Callers: `format/sections/semi_stable.rs` and the recovery path through `recovery_sections.rs`.
- New private `const STALL_HOLDS: &[&str]` in the same file, and one private helper `fn join_holds(holds: &[&str]) -> String` that renders `a`, `a and b`, or `a, b, and c`. A later stage appends one entry to `STALL_HOLDS`; nothing else may need to change for that. Doc comment on the const: what the entries are (checks in `loom/src/orchestrator/core/event_handler/recover_hung.rs` and `recover_hung_forward.rs` that keep a stall takedown back) and that a hold is added here when one is added there.
- Imports: `crate::orchestrator::monitor::stall_line::STALL_ESCALATION_MULTIPLIER` (a `u64`) and `crate::orchestrator::core::MAX_STALL_RECOVERIES` (a `u32`); both are `pub(crate)`.

## What the code does (so the copy says it)

- `recover_hung.rs::on_session_hung_with`: the first report for a session is a warning. The takedown needs a silence of `STALL_ESCALATION_MULTIPLIER` budgets (`monitor/stall_line.rs::is_stall_escalation`), or one budget for a session that never made a tool call (`monitor/never_worked.rs`).
- `requeue_stalled_stage`: writes a stall handoff, charges a recovery, takes down every agent the stage owns, and re-queues the stage for a continuation session. After `MAX_STALL_RECOVERIES` recoveries `park_exhausted` parks the stage for human review. A never-worked session is parked, not re-queued, and no recovery is charged.
- Holds that keep the takedown back, and exist at HEAD: a running host job of the stage that the session relayed (`escalation_held` -> `monitor/hung_latch.rs::host_job_holds_session`); a foreground command whose CPU time is still growing (`recover_hung_forward.rs::foreground_stall_facts` -> `foreground_command_holds`); a native Codex worker that has not stopped (the same function, `native_worker/index.rs::NativeDisposition::blocker`); a completion blocker recorded for the stage (`recover_hung.rs::completion_blocker_owns_stage`).
- A running pinned `loom stage complete` is not a hold: it extends the line to the completion's own allowance (`stall_line.rs::running_completion_line`), still finite.
- Do NOT name any hold for a Claude subagent: it does not exist at HEAD; another stage adds it to `STALL_HOLDS` later.

## Steps

1. Replace the body of `format_subagent_timeout_section` so the section reads, with the braces filled in by `format!` (`{e}` is `timeout_secs.saturating_mul(STALL_ESCALATION_MULTIPLIER)`, `{m}` is `STALL_ESCALATION_MULTIPLIER`, `{n}` is `MAX_STALL_RECOVERIES`, `{holds}` is `join_holds(STALL_HOLDS)`):

```text
## Subagent Response Budget

This stage's heartbeat budget is {t}s. A worker started in the foreground returns its own result and needs no watch. For workers started with `run_in_background: true` (and for Codex workers), run ONE `loom subagents watch --worker ... --timeout 3600` through the Bash tool's `run_in_background`, naming every such worker in that single owned wait; never issue another watch. The budget is the idle threshold for a stall, never a deadline on the subagent's own work: only idle time past {t}s with no transcript growth signals a stall, and a stall is no proof of death.

The orchestrator acts on a silent session. After {t}s without a heartbeat it warns. After {e}s ({m} budgets) of silence loom kills the session, writes a stall handoff and re-queues the stage for a continuation session. After {n} such recoveries the stage parks for human review instead. A session that never made a tool call is not re-queued: the stage parks after {t}s. These hold a kill back while they last: {holds}. While `loom stage complete` runs, the line extends to that completion's own allowance; a completion that truly hangs is still recovered.
```

   Required literal fragments: `kills the session`, `re-queues the stage`, `After {n} such recoveries`, `{m} budgets`, `{e}s`, `never a deadline on the subagent's own work`, `a stall is no proof of death`, `loom subagents watch`. The text must not contain `ADVISORY`, `never kills or retries`, `report back within` or `take the work over`. Each paragraph ends with a blank line (`\n\n`) as the old text did.
2. `STALL_HOLDS` entries, exactly these four strings, in this order: `a running host job of this stage`, `a foreground command whose CPU time is still growing`, `a native Codex worker that has not stopped`, `a completion blocker recorded for this stage`.
3. Rewrite the function's doc comment: say what the section states (idle threshold, warn, kill and re-queue at the multiple, park after the recovery cap, never-worked park, holds, completion allowance) and drop the "death is judged against" and "ADVISORY ONLY" framing. Keep the note that the doctrine for how to wait lives in `skills/loom-orchestration/SKILL.md` Rule 6.
4. Add to the existing `#[cfg(test)] mod tests` at the bottom of the file (do not create a second module) two tests:
   - `the_budget_copy_computes_its_numbers_from_the_monitor_constants`: for `timeout_secs` in `[450, 900]` the section contains `format!("{}s", t * STALL_ESCALATION_MULTIPLIER)`, `format!("{} budgets", STALL_ESCALATION_MULTIPLIER)`, `format!("After {} such recoveries", MAX_STALL_RECOVERIES)`, `kills the session`, `re-queues the stage`; it does not contain `ADVISORY`, `never kills or retries`.
   - `every_hold_in_the_list_is_rendered_and_no_subagent_hold_is_named_yet`: for each entry of `STALL_HOLDS` the section contains it; the section does not contain `subagent of this session`.

## Patterns

Copy the `format!` string layout of the old function body (one `\n\` continued literal). Do not type the numbers 3, 2, 900, 300 or 2700 into the production string; they come from the constants.

## Traps

- `tests_cache.rs` (w5-memory) asserts `kills the session` and `re-queues the stage` for a 900 second stage: keep both phrases verbatim.
- `loom-hooks/no-preexisting-failures.sh` contains the word ADVISORY in a comment: unrelated, never touch it.
- The file is 303 lines; stay under 400.

## Check commands

```text
cargo build --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals::format::helpers
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

The module tests in `tests_cache.rs` stay red until w5-memory returns; ignore them.

## Report

Files changed, the check results, the final text of the section for `timeout_secs` 900 (copy it), anything unresolved.
