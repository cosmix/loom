# Brief: recognizer

Stage `subagent-handback` of PLAN-loom-priority-fixes. Worker: codex sol (gpt-6.2-sol, effort high). Siblings: `unit-tests` (runs after you, writes the tests for your code) and `doctrine-sync` (docs only). Why Codex: the rule and every signature are settled and the compiler checks the result; why not terra: seven files change around one new module.

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the files under "Files you own". Run no git command, never touch `.loom/`, do not write tests (the `unit-tests` row does).
- Plain declarative prose in comments and docs: no emoji, no "not X but Y" contrasts, no stock words (robust, seamless, crucial, leverage).
- A production file stays under 400 lines, a function under 50 lines.
- A doc comment (`///` or `//!`) contains no bare `<` or `>` outside backticks (rustdoc runs with `-D warnings`).
- No placeholder code, no TODO, no unused code. Finish inside 1500 seconds.

## Files you own (write)

- `loom/src/agent_state/handback.rs` (new)
- `loom/src/agent_state/mod.rs`
- `loom/src/agent_state/transcript_tail.rs`
- `loom/src/commands/hook/review_transcript.rs`
- `loom/src/commands/subagents/wait/stall.rs`
- `loom/src/commands/subagents/wait/evidence.rs` (doc comment of `outcome_from_index` only)
- `loom/src/commands/subagents/classify.rs`

## Read-only

Everything else. Do not create `handback_tests.rs` or `classify_handback_tests.rs`, and do not edit any `*_tests.rs` file; `unit-tests` owns them and `loom/src/commands/hook/review_harvest_tests.rs` must pass unchanged. The frozen contract file is `loom/tests/subagent_handback_wait_contracts.rs`: never edit it.

## Interfaces pinned

New `loom/src/agent_state/handback.rs`; every item `pub(crate)`; re-export from `agent_state/mod.rs` with `pub(crate) use handback::{handback_message, handback_report, handed_back, is_handback_block, transcript_handed_back};` and declare `mod handback;` (private module). The test module is declared inside `handback.rs` as `#[cfg(test)] #[path = "handback_tests.rs"] mod tests;` (the file is written by `unit-tests` after you).

```rust
pub(crate) fn is_handback_block(block: &Value) -> bool;
pub(crate) fn handback_message(entry: &Value) -> Option<String>;
pub(crate) fn handed_back(rows: &[Value]) -> bool;
pub(crate) fn handback_report(rows: &[Value]) -> Option<String>;
pub(crate) fn transcript_handed_back(path: &Path) -> bool;
```

- `is_handback_block` and `handback_message` are moved VERBATIM (bodies and doc comments) from `loom/src/commands/hook/review_transcript.rs` (lines 156 to 173); delete them there and import `use crate::agent_state::{handback_message, is_handback_block};` (only `handback_message` is called in that file today: `rg -n 'is_handback_block|handback_message' loom/src` shows every use; import only what remains used).
- `transcript_tail.rs`: `fn read_tail_entries(file: &mut File) -> Result<Vec<Value>>` becomes `pub(super)`. Nothing else changes there.
- `wait/stall.rs::detect` keeps its signature `(worker: &BoundWorker, work_dir: &Path, budget: Duration) -> Option<WorkerOutcome>`.

### The rule: `handed_back(rows)`

Rows are in file order. A conversation row has `type` equal to `assistant` or `user`; every other row (`attachment`, `api-request`, `system`, `last-prompt`, anything) is skipped. Steps:

1. Find the LAST assistant row whose `message.content` array holds a block for which `is_handback_block` is true. Take that block's `id` string. No such row, or no `id`: return `false`. A handback block inside a `user` row never counts.
2. Look at every conversation row after that row. Each must be one of: (a) a `user` row whose `message.content` is a NON-EMPTY array in which every block has `type` `tool_result`, `tool_use_id` equal to the id, and `is_error` absent or not `true`; (b) an `assistant` row whose content array holds no `tool_use` block. Any other later conversation row (a `user` row with string content or a text block, a `tool_result` for another id, an error result, an empty array, an assistant row holding any `tool_use`) returns `false`.
3. Nothing violated: `true`. Nothing after the call at all is `true`.

`handback_report(rows)`: `None` unless `handed_back(rows)`; then `handback_message` of the row found in step 1; `None` when that message is empty or only whitespace.

`transcript_handed_back(path)`: `File::open(path)`, `read_tail_entries(&mut file)`, `handed_back(&rows)`; any error returns `false`. No logging.

### Hook-ups

- `wait/stall.rs::detect`: in the `ClaudeSubagent` arm, `if transcript_handed_back(transcript_path) { return Some(WorkerOutcome::Succeeded); }` before the `claude_stall` call (rewrite the arm as a block; the arm is under 50 lines). Rewrite the module doc paragraph that says the evidence "is deliberately weaker than a terminal record" so it also says: a recorded `SubagentHandback` call is terminal evidence the worker wrote itself, and `detect` returns `Succeeded` for it. Rewrite the `detect` doc: it returns `Succeeded` for a handed-back worker, `Stalled` for a hung one, `None` otherwise.
- `wait/evidence.rs`: change only the doc comment of `outcome_from_index` (or the line comment above its `Active` arm) to say a lifecycle `Active` worker whose transcript records its handback leaves `detect` as `Succeeded`. No code change.
- `classify.rs::analyze_with_evidence_at_ceiling` (lines 105 to 152 today; it is near 50 lines, so move the new logic into a helper): add `fn handed_state(entries: &[Value], resolved: SubagentState) -> SubagentState { if handed_back(entries) { SubagentState::Done } else { resolved } }` and compute the report as `handback_report(&entries).or_else(|| final_report_for(state, last))`. `transcript_activity` takes the finished `final_report: Option<String>` instead of computing it. `apply_evidence` is unchanged (exact lifecycle evidence still overrides after). Import from `crate::agent_state::{handback_report, handed_back}`. Declare the new test module beside the four existing `#[cfg(test)] #[path = "classify_*_tests.rs"]` declarations at the bottom: `#[cfg(test)]`, `#[path = "classify_handback_tests.rs"]`, `mod handback_tests;`. A blank handback message gives state `Done` and, through `apply_evidence`, the last row's text or `None`.

## Steps

1. Create `handback.rs` with the five functions, a module doc comment, and the test-module declaration. Reuse `crate::agent_state::progress::{entry_type, message_content_blocks, block_type}` (all `pub(crate)`; read their signatures with `loom map --outline loom/src/agent_state/progress.rs`) instead of writing new JSON helpers.
2. Wire `agent_state/mod.rs`.
3. Make `read_tail_entries` `pub(super)`.
4. Move the two functions out of `review_transcript.rs`.
5. Edit `stall.rs`, `evidence.rs` (doc only) and `classify.rs` as above.
6. Keep every touched function under 50 lines and `classify.rs` under 400 lines (`wc -l`).
7. Compile: `cargo check --manifest-path loom/Cargo.toml --lib`. The two test modules are `#[cfg(test)]`, so the missing test files do not matter for this check; never add `--tests` to it.

## Patterns

Copy `review_candidates` in `review_transcript.rs`: it reads only `assistant` rows through the same block helpers and skips rows it cannot read. Do not copy its 4 MiB tail or `open_regular_no_follow` identity proof; the wait already proved the path through the lifecycle index.

## Traps

- The real transcript ends the handback with a user `tool_result` row and then bookkeeping rows (`attachment`, `api-request`). A rule that tests only the last row fails. The fixture `loom/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl` rows 11 to 14 show the shape.
- A resumed worker appends a user row with text or string content after the handback; that row must make `handed_back` false.
- `read_tail_entries` drops a partial first row; do not re-add that logic.
- Do not change `SubagentState`, `resolve_state` or `progress.rs`.
- `plan_session/transcript/notification.rs` has its own handback parser for the planner; leave it.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

Run no test; the main agent runs the scoped tests after `unit-tests` returns.

## Report

Under 150 words: files changed, the final signature list, and anything you could not do.
