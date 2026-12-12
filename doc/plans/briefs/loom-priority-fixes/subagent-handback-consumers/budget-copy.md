# Brief: budget-copy

Stage `subagent-handback-consumers` of PLAN-loom-priority-fixes. Worker: codex terra (gpt-6.1-terra, effort medium). One concern: the budget copy names the hold the code now has. One file. Siblings: `liveness-and-holdoff`, `start-hook` (parallel), `gate-tests` (re-records the digest after you).

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the file under "Files you own". Run no git command, never touch `.loom/`.
- Plain declarative prose in strings and comments: no emoji, no "not X but Y" contrasts, no stock words (robust, seamless, crucial, leverage).
- A production file stays under 400 lines, a function under 50 lines (tests too).
- A doc comment contains no bare `<` or `>` outside backticks.
- No placeholder code, no TODO. Finish inside 1500 seconds.

## Files you own (write)

`loom/src/orchestrator/signals/format/helpers.rs`

## Read-only

Everything else, including `format/sections_contract_tests.rs` (`gate-tests` re-records one row), `tests_cache.rs`, and the frozen contract file `loom/src/orchestrator/signals/budget_hold_contract_tests.rs`.

## Interfaces pinned

`pub(crate) fn format_subagent_timeout_section(timeout_secs: u64) -> String` keeps its signature. Stage `signal-defects` rewrote it: it holds a private `const STALL_HOLDS: &[&str]` with four entries, a helper `join_holds`, and numbers from `STALL_ESCALATION_MULTIPLIER` and `MAX_STALL_RECOVERIES`. Read the current file first.

## Steps

1. Append to `STALL_HOLDS` the fifth entry `a Claude subagent of this session that is still running` (last, after `a completion blocker recorded for this stage`). Update the const's doc comment: the entries mirror the checks in `recover_hung.rs` and `recover_hung_forward.rs`; the subagent hold is `foreground_stall_facts` holding the kill while `session_child_disposition` is `Active`.
2. In the format string, directly after the sentence that lists the holds ("These hold a kill back while they last: {holds}."), add the sentence `A Claude subagent counts as running while its transcript has grown within the last {e}s.` where `{e}` is the same escalation value the section already prints (`timeout_secs.saturating_mul(STALL_ESCALATION_MULTIPLIER)`); keep one space between sentences and the paragraph end unchanged.
3. Tests in the file's existing `#[cfg(test)] mod tests`: rename `every_hold_in_the_list_is_rendered_and_no_subagent_hold_is_named_yet` to `every_hold_in_the_list_is_rendered` and delete its assertion that the section lacks `subagent of this session`; add `the_subagent_hold_names_its_growth_window` asserting, for `timeout_secs` in `[450, 900]`, that the section contains `a Claude subagent of this session that is still running` and `format!("transcript has grown within the last {}s", t * STALL_ESCALATION_MULTIPLIER)`.
4. Do not change any other sentence. If the file does not hold `STALL_HOLDS` (the earlier stage did not land), stop and report.

## Patterns

The `format!` layout and the `join_holds` helper already in the file.

## Traps

- `tests_cache.rs` pins `900s`, `kills the session`, `re-queues the stage`: keep them.
- Do not type 2700, 1350, 3 or 2 into production text; numbers come from the constants.
- The section feeds `format/sections_contract_tests.rs` digests; that is expected and handled by `gate-tests`.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

## Report

Under 100 words.
