# Brief: liveness-and-holdoff

Stage `subagent-handback-consumers` of PLAN-loom-priority-fixes. Worker: codex astra (gpt-6.2-astra, `--effort xhigh`). Algorithmically hard: the rule must trust a transcript path only after four checks and must keep both an age bound and a growing-transcript release; a wrong rule reads fine and fails only in a live session. Siblings: `budget-copy`, `start-hook` (parallel), `gates-and-sweep` and `liveness-tests` (start after you return).

## Rules you must follow (Codex opens no CLAUDE.md)

- Edit only the files under "Files you own". Run no git command, never touch `.loom/`. Do not write tests (`liveness-tests` does).
- Plain declarative prose in comments and docs: no emoji, no "not X but Y" contrasts, no stock words (robust, seamless, crucial, leverage).
- A production file stays under 400 lines, a function under 50 lines.
- A doc comment (`///` or `//!`) contains no bare `<` or `>` outside backticks (rustdoc runs with `-D warnings`).
- No placeholder code, no TODO, no unused code. Finish inside 1500 seconds.

## Files you own (write)

- `loom/src/subagent_lifecycle/claude_running.rs`
- `loom/src/orchestrator/core/event_handler/recover_hung_forward.rs`

## Read-only

Everything else, including the frozen contract files `loom/src/subagent_lifecycle/claude_running/contract_tests.rs` and `loom/src/orchestrator/core/event_handler/recover_hung_subagent_contract_tests.rs` (the plain `mod` lines that declare them are already in `claude_running.rs` and `event_handler.rs`; do not remove them) and `loom/src/subagent_lifecycle/claude_running_tests.rs`.

## Interfaces pinned

In `claude_running.rs`, all `pub(crate)`:

```rust
pub(crate) struct StartedWorker {
    pub agent_type: String,
    pub agent_id: String,
    pub parent_session_id: String,
    pub started: DateTime<Utc>,
    pub transcript: Option<PathBuf>,
}
pub(crate) fn started_workers(work_dir: &Path, stage_id: &str, loom_session_id: &str) -> Vec<StartedWorker>;
pub(crate) fn worker_handed_back(worker: &StartedWorker) -> bool;
// unchanged signatures:
pub(crate) fn unpaired_start_bound(work_dir: &Path, stage_id: &str) -> Duration;
pub(crate) fn claude_start_running(index: &LifecycleIndex, work_dir: &Path, stage_id: &str, loom_session_id: &str, now: DateTime<Utc>, max_age: Duration) -> bool;
```

`crate::agent_state::{transcript_handed_back, TranscriptIdentity}` exist after stage `subagent-handback` (read their signatures with `loom map --outline loom/src/agent_state/handback.rs` and `transcript_identity.rs`).

## Steps

1. `started_workers`: read `work_dir/subagents/<stage_id>/starts.jsonl` with `json_lines` (already imported). A row counts when `stage_id` and `loom_session_id` equal the arguments and `agent_id`, `parent_session_id`, `ts` (RFC 3339) and `agent_type` are non-empty strings (generalise the existing private `start_row`; keep `agent_type` as an empty-tolerant `String`: use the empty string when the key is absent so older rows still count). One entry per `(parent_session_id, agent_id)` in order of first appearance; later rows of the same pair raise `started` to the later `ts` and replace `transcript` with that row's `worker_transcript_path` (a non-empty string becomes `Some(PathBuf)`, anything else `None`).
2. `proven_transcript(worker: &StartedWorker) -> Option<&Path>` (private): the path is `Some`, absolute, has no `Component::ParentDir`, has the extension `jsonl`, and `TranscriptIdentity::from_path(path)` yields the worker's own `parent_session_id` and `agent_id` (read the type for its field names). Any miss is `None`.
3. `worker_handed_back(worker)`: `proven_transcript(worker).is_some_and(transcript_handed_back)`.
4. Rewrite `claude_start_running` over `started_workers`: for each worker, running means all of: (a) no journal stop record of the same agent (same stage, loom session, parent, agent id) with `observed_at >= started` (keep the existing record test, extract it into a helper `stopped_since(index, stage_id, loom_session_id, worker) -> bool`); (b) `!worker_handed_back(worker)`; (c) `now - last_activity <= max_age` where `last_activity` is the later of `started` and the modified time of `proven_transcript(worker)` converted to `DateTime<Utc>` (an unreadable mtime or no proven path means `started`). Evaluate (a) first, then (c) using `started` only, and only when that already fails read the transcript (so a fresh start never costs a file read), then (b) last. Return true when any worker is running. Keep the function under 50 lines by splitting helpers.
5. Rewrite the doc of `unpaired_start_bound`: the bound is how long a start with no stop record and no transcript growth counts as running (silence, not age). Delete the sentence "Revisit if SubagentStart rows gain the worker transcript path, so liveness can use transcript growth instead of age." Add: "Revisit if a subagent that loops forever is reported: its transcript keeps growing and holds the session, so add an absolute cap then; its context ceiling ends it today." Keep the function body and value.
6. `recover_hung_forward.rs::foreground_stall_facts`: the second element becomes `foreground_held || native_held || matches!(self.session_child_disposition(stage_id, report.session_id), ChildDisposition::Active)`. Read the file and `loop_recovery/park.rs` (the method `session_child_disposition`) first; use the method's real signature and import `ChildDisposition` from `crate::subagent_lifecycle`. Evaluate the cheap checks first so the disposition read runs only when neither earlier hold applies. Add one doc line: a running subagent of the session holds the kill; `Unknown` and `NoChildren` do not.
7. Keep the declaration `#[cfg(test)] #[path = "claude_running_tests.rs"] pub(crate) mod tests;` and the plain `mod contract_tests;` line.

## Patterns

The existing `claude_start_running` pairing logic (copy its stop-record predicate exactly: `record.observed_at >= started` and the five-field match on `WorkerIdentity::ClaudeSubagent`). Path validation precedent: `loom-hooks/subagent-stop.sh` lines 142 to 150 (layout rule) and `commands/hook/review_transcript.rs::ensure_plain_path` (rejects `..`).

## Traps

- Never read, stat or open a path before `proven_transcript` passes. A forged `worker_transcript_path` is an attack on loom's file reads.
- A row without `worker_transcript_path` (every worker started before the hook change, and every reviewer started with no path) keeps the age-only rule: running while `now - started <= max_age`.
- The latest start of an agent wins: a resumed worker writes a new start row, and a handback recorded before the resume must read as running again; the recognizer already returns false when rows follow the handback, so just call it.
- `unpaired_start_bound` is `timeout x STALL_ESCALATION_MULTIPLIER` (900 only at the default). Do not hard-code a number.
- Other tests import `claude_running::tests::{append_stop, write_start}`; keep the module declaration and visibility.
- `claude_running.rs` is 102 lines; stay under 400.

## Check commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

Run no test (the contract and unit tests are fixture-backed; the main agent runs them).

## Report

Under 150 words: the final signature list, and anything you could not do.
