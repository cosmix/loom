# Brief: unit-tests

Stage `subagent-handback` of PLAN-loom-priority-fixes. Worker: codex terra (gpt-6.1-terra, effort high). Runs after `recognizer` returned, so `loom/src/agent_state/handback.rs` exists. Why Codex: every case and fixture shape is listed below; Codex only compiles the tests, the main agent runs them (they read transcript files, which Codex does not run).

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the files under "Files you own". Run no git command, never touch `.loom/`.
- Plain declarative prose in names and comments: no emoji, no "not X but Y" contrasts, no stock words (robust, seamless, crucial, leverage).
- A test function stays under 50 lines. A test file has no length cap, but keep each under about 300 lines.
- No placeholder test, no `#[ignore]`, no TODO. Finish inside 1500 seconds.

## Files you own (write)

- `loom/src/agent_state/handback_tests.rs` (new; `handback.rs` already declares it as `#[cfg(test)] #[path = "handback_tests.rs"] mod tests;`)
- `loom/src/commands/subagents/wait/stall_tests.rs` (add tests, keep every existing test)
- `loom/src/commands/subagents/wait/engine_tests.rs` (add one test)
- `loom/src/commands/subagents/classify_handback_tests.rs` (new; `classify.rs` already declares it, added by `recognizer`)

## Read-only

Everything else, including `handback.rs` and the frozen contract file `loom/tests/subagent_handback_wait_contracts.rs`.

## Interfaces pinned (from `recognizer`)

```rust
pub(crate) fn handed_back(rows: &[Value]) -> bool;
pub(crate) fn handback_report(rows: &[Value]) -> Option<String>;
pub(crate) fn transcript_handed_back(path: &Path) -> bool;
```

`wait/stall.rs::detect(worker: &BoundWorker, work_dir: &Path, budget: Duration) -> Option<WorkerOutcome>` returns `Some(WorkerOutcome::Succeeded)` for a handed-back Claude worker before any stall rule.

Rule: conversation rows are `type` `assistant` or `user`, all other rows are skipped. The LAST assistant row holding a `tool_use` block named `SubagentHandback` supplies an id; every later conversation row must be a user row of only non-error `tool_result` blocks with that `tool_use_id`, or an assistant row with no `tool_use`; anything else is false; nothing after is true; a handback block in a user row never counts.

## Steps

Row builders for `handback_tests.rs` (local helpers, `serde_json::json!`):

- `handback_call(id, message)`: `{"type":"assistant","message":{"role":"assistant","content":[{"type":"tool_use","id":id,"name":"SubagentHandback","input":{"message":message}}]}}`
- `handback_result(id)`: `{"type":"user","message":{"role":"user","content":[{"type":"tool_result","tool_use_id":id,"content":"ok"}]}}`
- `bookkeeping()`: `{"type":"attachment"}` and `{"type":"api-request"}` rows.
- `text_turn(role, text)` and `tool_call(name, id)` rows.

Tests in `handback_tests.rs` (each one a `#[test]`):

1. `a_handback_followed_by_its_result_and_bookkeeping_is_terminal`: call, result, attachment: `handed_back` true.
2. `a_handback_with_nothing_after_it_is_terminal`.
3. `a_trailing_assistant_text_turn_keeps_it_terminal`.
4. `a_later_user_message_makes_it_non_terminal` (user row with string content, then one with a text block).
5. `a_later_tool_call_makes_it_non_terminal`.
6. `an_error_result_is_not_terminal`: result with `"is_error": true`.
7. `a_result_for_another_id_is_not_terminal`.
8. `an_empty_result_array_is_not_terminal`.
9. `the_last_handback_wins`: call A, result A, resume text, call B, result B is true; call A, result A, call B (no result yet), then a text user row is false.
10. `a_handback_inside_a_user_row_never_counts`.
11. `no_handback_is_not_terminal`: plain turns and an empty slice.
12. `the_report_is_the_message_and_blank_gives_none`: `handback_report` returns `Some("done")` for message `done`, `None` for `""` and `"  "`, `None` when `handed_back` is false.
13. `a_missing_unreadable_or_torn_file_is_not_handed_back`: `transcript_handed_back` on a missing path is false; a file whose only line is a torn JSON fragment is false (use `tempfile::tempdir()`, which the crate already uses in its tests).
14. `the_real_fixture_is_terminal`: `transcript_handed_back(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl")))` is true.
15. `a_file_tail_window_keeps_a_late_handback`: write 600 KiB of filler assistant text rows, then call, result; true (the 512 KiB tail drops the partial first row only).

`wait/stall_tests.rs`: read the existing helpers `aged_transcript`, `text_turn`, `tool_call`, `user_turn`, `BUDGET` first and reuse them. Add: `a_handed_back_worker_is_succeeded_even_when_idle_past_the_budget` (aged transcript ending call, result, attachment, aged far beyond `BUDGET`: `detect` returns `Some(WorkerOutcome::Succeeded)`) and `a_resumed_handed_back_worker_follows_the_stall_table` (same rows plus a user text row, aged: `detect` is `Some(WorkerOutcome::Stalled(_))` or `None` exactly as the existing table gives for a trailing user turn; assert it is not `Succeeded`).

`wait/engine_tests.rs`: it uses `super::tests::{identity, FakeClock, FakeEvidence, FakeSleeper}` and `evidence(&identity, scripts)`. Read the existing Stalled-sibling test and copy its shape. Add `a_succeeded_worker_does_not_hide_a_stalled_sibling`: two workers, the first scripted `Succeeded`, the second `Stalled("...")`; the final result is the stalled terminal, and `stalled_detail` names the second worker only.

`classify_handback_tests.rs`: reuse the style of `classify_tests.rs` (`write_transcript`, `line`). Add: `a_handed_back_transcript_is_done_with_its_message` (rows: user prompt, assistant call with message `report body`, result, attachment, `analyze` of that file gives state `Done` and `final_report == Some("report body")`); `a_blank_handback_message_is_done_without_a_report`; `a_resumed_transcript_is_not_done_by_handback` (a user text row after the result: state is not `Done`).

## Patterns

Copy the file layout of `loom/src/commands/subagents/wait/stall_tests.rs` for transcript fixtures and `classify_tests.rs` for classifier calls. Read the called function's real signature with `loom map --outline <file>` before writing a call.

## Traps

- Do not add `#[serial]` unless an existing neighbouring test in the same file has it.
- Edit no file outside the list under "Files you own".
- A `tool_result` row has no `name` field; the id is `tool_use_id`.
- Keep the existing tests byte for byte; append only.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib --tests
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

Run no test; the main agent runs them.

## Report

Under 150 words: the tests added per file and any helper you could not find.
