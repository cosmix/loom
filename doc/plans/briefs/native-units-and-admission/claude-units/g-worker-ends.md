# claude-units / g-worker-ends

Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `claude-units/skeleton-surface.md` first. Read every file named below at the stage base and anchor edits by symbol name or by a sentinel for `rg -F`, never by line number.

Lane: codex sol, effort high; common.md rule 13 binds you. About 20 minutes. Wave 1, beside a-token-claim and b-guard-shell. Worker c-bind starts when you return and calls both functions you write.

## Goal

The two readers of a Claude worker's transcript that items CU3 and CU4 rest on: the first line of the Agent call's prompt, and whether and how the worker ended. They live in a private child module of `units::bind`.

## Files owned

- `loom/src/units/bind.rs`: one line, `mod ends;`, after the `use` lines. Worker c-bind owns the rest of the file and starts after you: change nothing else in it.
- `loom/src/units/bind/ends.rs` (new)
- `loom/src/units/bind/ends_tests.rs` (new; `#[cfg(test)] #[path = "ends_tests.rs"] mod tests;` at the end of `ends.rs`)

## Read first

- `loom/src/subagent_lifecycle/claude_running.rs`: `StartedWorker { agent_type, agent_id, parent_session_id, started, transcript }`; `proven_transcript(&StartedWorker) -> Option<&Path>` (absolute, no `..`, `.jsonl`, the path's parent session and agent id equal the row's); `worker_handed_back(&StartedWorker) -> bool`; `recently_active(&StartedWorker, now, max_age: Duration) -> bool` (the start or the transcript's modification time is within `max_age`). The skeleton raised the two private ones to `pub(crate)`.
- `loom/src/subagent_lifecycle/store.rs`: `LifecycleIndex::claude_outcome(stage_id, loom_session_id, parent_session_id, agent_id, transcript_path) -> WorkerOutcome`; `subagent_lifecycle/validation.rs::fold_states`. The journal gives a Claude worker `Succeeded`, `Active` or `Unknown`: every recorded stop has the state `completed`, whatever ended the worker, so an API error has to be read from the transcript.
- `loom/src/fs/safe_read.rs::open_regular_no_follow(root, relpath: &str, flags) -> Result<Option<File>>`: refuses a symlinked final component, a hard link and a FIFO.
- `loom/src/plan_session/transcript/records.rs`, `fn assistant`: how an API error row is read (`isApiErrorMessage`, the text of `message.content`).

## The shape of a worker transcript

One JSON object per line. The Agent call's prompt is the `message.content` of the first row whose `type` is `"user"`, verbatim, normally a plain string. That row is often not the first row of the file: Claude Code 2.1.352 and later writes the parent session's own instructions ahead of it, as rows of this form (one to nine of them were observed, at most 40 KiB together with the prompt row):

```json
{"type":"attachment","attachment":{"type":"queued_command","prompt":"Read the signal file and execute the stage.","origin":{"kind":"unclassified"},"isMeta":true,"forwardedIntent":{"lineage":"l1","source":"unattributed"}},"isSidechain":true,"agentId":"a1"}
```

A row that is not `"user"` before the prompt row is skipped whatever its type. The text of an attachment row is never read as the prompt.

A worker that an API error ended leaves an `assistant` row with `"isApiErrorMessage":true` as its last assistant row, its text in `message.content[0].text`.

## The change (`ends.rs`)

```rust
//! What a Claude worker's transcript says: its prompt's first line and its end (CU3, CU4).

/// A worker with no stop, no handback and no transcript growth for this long has
/// ended, whatever smaller bound the stage sets: a foreground command of ten
/// minutes writes nothing while it runs.
const MIN_SILENCE_SECS: i64 = 1_800;
/// The end of a transcript that is read for its last assistant row.
const MAX_TAIL_BYTES: u64 = 512 * 1024;

/// The first line of the Agent call's prompt, or None when no complete `user`
/// row lies within the first `MAX_HEAD_BYTES` of the transcript.
pub(super) fn prompt_first_line(worker: &StartedWorker) -> Option<String>;

/// How the worker ended, or None while it has not.
pub(super) fn worker_end(
    index: &LifecycleIndex,
    work_dir: &Path,
    stage_id: &str,
    loom_session_id: &str,
    worker: &StartedWorker,
    now: DateTime<Utc>,
) -> Option<ClaudeEnd>;
```

`prompt_first_line`: the path from `proven_transcript`; open `path.file_name()` beneath `path.parent()` with `open_regular_no_follow(.., libc::O_RDONLY)`; read at most `super::MAX_HEAD_BYTES` with `Read::take`. Walk the lines that end in `\n`, in order; parse each as JSON; skip every row whose `type` is not `"user"`. The first `user` row decides: its `message.content` is a string, or an array whose first element is `{"type":"text","text":<string>}`; return the text before its first `\n`. Any other content shape, a line that is no JSON before the `user` row, a cap reached first or any error: `None`. Compare nothing and trim nothing here.

`worker_end`, in this order:

1. `worker_handed_back(worker)`: `Returned`.
2. With a proven path, a private pure `fn recorded_end(outcome: WorkerOutcome, last_assistant: Option<&Value>) -> Option<ClaudeEnd>` over `claude_outcome(..)` and the transcript's last `assistant` row (read only when the outcome is `Succeeded`): `Succeeded` is `Failed("ended on an API error: <text>")` when that row has `isApiErrorMessage: true`, else `Returned`; `Failed(r)` is `Failed(r)`; `Cancelled(r)` is `Cancelled(r)`; any other outcome is `None` and the next step decides.
3. `recently_active(worker, now, bound)` with `bound = max(unpaired_start_bound(work_dir, stage_id), MIN_SILENCE_SECS)`: `None`.
4. `Failed("no stop, no handback and no transcript growth for <bound in seconds> s")`.

A private `last_assistant_row(path) -> Option<Value>` serves step 2: open as above, seek to `len - MAX_TAIL_BYTES` when the file is longer and drop everything up to the first `\n`, then take the last line that parses with `type` `"assistant"`. An unreadable tail counts as no API error. `<text>` is the row's first text block as one line of at most 200 characters (`crate::utils::text::single_line`), or its `error` field when there is no text.

Stage `dispatch` reads a `Failed` end as an own failure, or as a throttle when the worker carries a throttle mark (DP3): the text is what the next attempt's brief quotes.

Keep every function under 50 lines. No `crate::commands` import (`loom/tests/layering_contracts.rs`). The compiler reports both functions as unused until c-bind calls them; leave that warning, add no `allow`.

## Tests (`ends_tests.rs`)

Write transcripts at the path `proven_transcript` accepts, `<root>/<parent>/subagents/agent-<id>.jsonl`. Set a modification time with `File::set_modified`; pass `now` explicitly. `subagent_lifecycle::claude_running::tests` holds `write_start` and `append_stop`; `append_stop` writes the worker's transcript itself (one bare assistant row), so it serves the plain stop only, and the API error cases call `recorded_end` with a row you build.

- `the_first_user_row_is_the_prompt`: a transcript that opens with the prompt row: its first line, without the second.
- `a_prompt_behind_forwarded_rows_is_found`: nine `queued_command` attachment rows as above, then the prompt row. Rejects a reader of the first row, and one that takes an attachment's `prompt`.
- `a_content_list_is_read`: `[{"type":"text","text":"line one\nline two"}]` gives `line one`.
- `a_prompt_row_beyond_the_cap_is_none`: attachment rows of 300 KiB before the prompt row; and a prompt row of 300 KiB. Both `None`, no panic.
- `a_row_still_being_written_is_none`: a prompt row with no newline.
- `a_symlinked_transcript_is_never_read` and `a_transcript_path_of_another_agent_is_never_read`: `None`.
- `a_handback_has_returned`.
- `a_recorded_stop_without_a_handback_has_returned`: `write_start` and `append_stop`, then `worker_end`.
- `a_worker_that_ended_on_an_api_error_has_failed`: `recorded_end(Succeeded, row)` with `isApiErrorMessage: true` and the text `API Error: 529 overloaded`: `Failed` whose text holds it. Rejects a success for a worker that an API error ended.
- `an_api_error_the_worker_recovered_from_is_no_failure`: a transcript with an API error row followed by an assistant row without the flag: `last_assistant_row` gives the later row, and `recorded_end` gives `Returned`.
- `the_last_assistant_row_of_a_long_transcript_is_found`: 600 KiB of rows before it, and a torn last line after it.
- `a_silent_worker_with_no_evidence_has_failed`: start and transcript 1,801 s old, no stop: `Failed`; 1,799 s old: `None`. Rejects an entry that never ends.
- `a_running_worker_has_not_ended`.

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::bind::ends
cargo test --manifest-path loom/Cargo.toml --lib subagent_lifecycle::claude_running
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/units/bind/ends.rs loom/src/units/bind/ends_tests.rs
wc -l loom/src/units/bind/ends.rs
```

## Traps

- A transcript is written by another process while you read it: a short read, a torn last line and an absent file are normal and are never an error.
- Do not change `subagent_lifecycle`.

## Report

Files changed with line counts, the test helpers you reused, each check and its result, any statement here the tree contradicted, lines added and deleted outside tests.
