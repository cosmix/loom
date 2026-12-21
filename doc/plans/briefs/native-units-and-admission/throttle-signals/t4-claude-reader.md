Read `doc/plans/briefs/native-units-and-admission/common.md` and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/throttle-signals/skeleton-surface.md` (its section "Seam with stages `admission` and `dispatch`" states the offset's life between ticks).

# throttle-signals / t4-claude-reader

Lane: codex sol, effort high; common.md rule 13 binds you. About 25 minutes. Starts when t1-marker-table returns, in the same message as t2 and t3.

## Goal

Item TH3. One function the daemon's tick (stage `dispatch`) calls for each started Claude entry: it reads the rows appended to the worker's transcript since a saved byte offset and returns the throttle signals among them with the new offset. A row is a throttle signal when it carries `isApiErrorMessage: true` and its `error` code or its text matches the marker table (`classify_text`). Rows with `authentication_failed` and network rows are no throttle. A row without `isApiErrorMessage: true` is never a signal, whatever its text says: only the error fields are classified, never a worker's ordinary output. This stage only emits signals; what a signal does is stage `admission`'s. Claude's own retries leave no row, so this reader sees a throttle only once Claude's retries are spent.

## Files you own

- `loom/src/units/throttle_claude.rs` (created by the skeleton as the child module `crate::units::throttle::claude`; you replace the stub body)
- `loom/src/units/throttle_claude_tests.rs` (created empty and declared at the end of `throttle_claude.rs` as `#[cfg(test)] #[path = "throttle_claude_tests.rs"] mod tests;` by the stage's main agent)

Read only, never edited: `loom/src/units/throttle.rs` (t1), `loom/src/units/throttle_contract_tests.rs` (contract file), `loom/src/subagent_lifecycle/**`, `loom/src/tokens/**`, `loom/src/agent_state/**`.

## Read first (at the stage base; read at 3d7d3271f unless the skeleton made it)

Read each again before writing and anchor by symbol name.

- `loom/src/units/throttle_claude.rs` (skeleton): `MAX_CLAUDE_READ_BYTES` (512 KiB), `ClaudeRead { signals: Vec<ThrottleSignal>, offset: u64 }`, the stub `pub fn claude_rows(transcript: &Path, parent_session_id: &str, agent_id: &str, offset: u64) -> anyhow::Result<ClaudeRead>`. Keep the signature and the two items exactly.
- `loom/src/units/throttle.rs`: `ThrottleSignal { provider: Implementer, at: DateTime<Utc>, source: ThrottleSource }`, `ThrottleSource::ClaudeApiError`, `pub fn classify_text(code: Option<&str>, text: &str) -> bool` (t1's body).
- `loom/src/subagent_lifecycle/claude_running.rs`: `pub(crate) fn proven_path(path, parent_session_id, agent_id) -> Option<&Path>` (added by the skeleton: absolute, no `..`, `.jsonl`, and `TranscriptIdentity::from_path` naming this parent session and agent id, i.e. `<dir>/<parent_session_id>/subagents/agent-<agent_id>.jsonl`). `StartedWorker` holds the start row's `transcript`, `parent_session_id` and `agent_id`; the tick passes those three.
- `loom/src/tokens/tail.rs` (`pub(crate) mod tail`): `stat(path) -> Option<FileStat { len, inode }>` (`None` for a missing file, a symlink or a non-regular file), `read_lines(path, &mut offset, len, &stop, on_line)` (opens no-follow with `O_NONBLOCK`, hands over each complete line between `*offset` and the absolute end `len`, moves `*offset` past each line, leaves an unfinished last line for a later read), `Line::{Text, TooLong}`.
- `loom/src/plan_session/spool.rs`, `Tail::read_lines`: the pattern to copy (stat, reset to 0 when the file shrank below the offset, then `tail::read_lines`).
- `loom/src/agent_state/progress.rs` (`pub mod progress`): `timestamp(entry) -> Option<DateTime<Utc>>`, `message_content_blocks`, `block_type`, `block_text` (all `pub(crate)`).
- `loom/src/plan_session/transcript/records.rs`, `fn assistant`: how plan sessions read the same rows (`isApiErrorMessage`, text of `message.content`). It drops the `error` code; you keep it.
- `doc/evidence/execution-rebuild/measure-throttling.md`, section 2, for the measured row shapes.

## The change

Replace the stub body; add private helpers in the same file. `throttle_claude.rs` ends near 110 lines.

```rust
pub fn claude_rows(
    transcript: &Path,
    parent_session_id: &str,
    agent_id: &str,
    offset: u64,
) -> anyhow::Result<ClaudeRead>
```

1. `let unchanged = ClaudeRead { signals: Vec::new(), offset };`
2. `proven_path(transcript, parent_session_id, agent_id)`; `None` returns `Ok(unchanged)`. No other path is ever opened or stat'ed.
3. `tail::stat(path)`; `None` (missing, symlink, not a regular file) returns `Ok(unchanged)`.
4. `let start = if stat.len < offset { 0 } else { offset };` A transcript that shrank is read again from 0; a row read twice is harmless because each signal carries its row's own timestamp (skeleton-surface.md, the seam section).
5. `let end = stat.len.min(start.saturating_add(MAX_CLAUDE_READ_BYTES));` Call `tail::read_lines(path, &mut next, end, &AtomicBool::new(false), ..)` with `next = start`, handing each `Line::Text` to `row_signal` and pushing what it returns. Map an I/O error with `anyhow::Context` naming the path, and return it.
6. When `next == start` and `end - start == MAX_CLAUDE_READ_BYTES`, the window held no complete line: set `next = end`. The next call starts inside that long line; its first fragment is no JSON and is skipped, so one oversized row (a large tool result) never stalls the reader. An API error row is a few hundred bytes, so no throttle row is lost this way.
7. Return `Ok(ClaudeRead { signals, offset: next })`.

```rust
/// One transcript line as a throttle signal: an `isApiErrorMessage` row whose
/// `error` code or text names a throttle, at the row's own timestamp.
fn row_signal(line: &str) -> Option<ThrottleSignal>
```

- Return `None` unless `line.contains("isApiErrorMessage")` (no JSON parse for the other rows).
- Parse with `serde_json::from_str::<Value>`; a parse error is `None`.
- `row.get("isApiErrorMessage").and_then(Value::as_bool) == Some(true)`, else `None`.
- `code = row.get("error").and_then(Value::as_str)`; `text = row_text(&row)`; `classify_text(code, &text)` false is `None`.
- `at = progress::timestamp(&row)?`: a row without a parsable timestamp is skipped, because the timestamp is what makes a second read harmless.
- `Some(ThrottleSignal { provider: Implementer::Claude, at, source: ThrottleSource::ClaudeApiError })`.

```rust
/// The text of a row's `message.content`: the string itself, or its text
/// blocks joined by newlines.
fn row_text(row: &Value) -> String
```

Imports: `crate::agent_state::progress::{block_text, block_type, message_content_blocks, timestamp}`, `crate::models::stage::Implementer`, `crate::subagent_lifecycle::claude_running::proven_path`, `crate::tokens::tail::{self, Line}`, `super::{classify_text, ThrottleSignal, ThrottleSource}`. Nothing from `crate::commands`.

## Tests (`throttle_claude_tests.rs`, `use super::*;`, `tempfile::TempDir`)

Helpers in the test file: `const PARENT: &str = "parent-a"; const AGENT: &str = "a1";`; `fn transcript(root: &Path) -> PathBuf` giving `root/PARENT/subagents/agent-a1.jsonl` with its directories created; `fn api_error_row(ts: &str, code: Option<&str>, text: &str) -> String` giving one compact JSON line ending in `\n` with `type: "assistant"`, `uuid`, `timestamp`, `isApiErrorMessage: true`, the `error` field when `code` is `Some`, and `message.content` as one text block; `fn append(path, text)`; `fn read(path, offset) -> ClaudeRead` calling `claude_rows(path, PARENT, AGENT, offset).unwrap()`.

- `a_529_row_is_one_signal_at_its_row_time`: one 529 row (`server_error`, "API Error: 529 Overloaded") at `2026-12-07T10:00:00.000Z`: one signal, provider `Claude`, source `ClaudeApiError`, `at` equal to that time; `offset` equals the file length. Rejects `Utc::now()` as the time.
- `a_string_content_row_is_read`: `message.content` as the string "API Error: 429 Too Many Requests": one signal.
- `rows_without_the_api_error_flag_are_ignored`: an assistant row whose text discusses "rate limit" and "429" with no `isApiErrorMessage`, and one with `isApiErrorMessage: false`: no signal, offset at the end.
- `authentication_and_network_rows_are_no_throttle`: `authentication_failed` with "Login reached its time limit · Please run /login", then rows "API Error: Connection error. Can't reach the API server" and "Connection lost mid-response": no signal.
- `a_row_without_a_timestamp_is_skipped`: a 529 row with no `timestamp`: no signal, offset past it.
- `a_torn_last_line_is_left_for_the_next_read`: a 529 row, then the first half of a second 529 row with no newline: one signal, offset at the end of the first row; append the rest of the second row: reading from that offset gives one signal and the offset at the file end. Rejects consuming a partial line.
- `a_second_read_returns_only_appended_rows`: read once (one signal), read again with the returned offset (no signal, same offset), append a rate-limit row, read again (one signal). Rejects reading from 0 each time.
- `a_window_without_a_newline_is_skipped`: a line of 600 KiB of `x` with a newline at its end, then a 529 row: first read gives no signal and offset `MAX_CLAUDE_READ_BYTES`; the second read gives one signal and the offset at the file end. Rejects a reader that stalls on a long line and one that reads more than the bound.
- `a_shorter_file_is_read_again_from_the_start`: read a two-row file, rewrite the file with one 529 row (shorter than the saved offset), read with the old offset: one signal, offset equal to the new length.
- `an_unproven_path_reads_nothing`: a 529 row written at `root/PARENT/subagents/agent-other.jsonl` read with agent `a1`, at a relative path, and at a `.json` path: each `Ok` with no signal and the offset it was given.
- `a_symlinked_transcript_reads_nothing`: the proven name is a symlink (`std::os::unix::fs::symlink`) to a file holding a 529 row: `Ok`, no signal, offset unchanged.
- `a_missing_transcript_reads_nothing`: `Ok`, no signal, offset unchanged.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::throttle::claude
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/units/throttle_claude.rs loom/src/units/throttle_claude_tests.rs
wc -l loom/src/units/throttle_claude.rs
```

Run them in the foreground.

## Traps

- Never open, stat or join a path the start row did not prove: `proven_path` runs before any filesystem call. The transcript lives under the host's Claude directory, outside the work directory, so the work directory's no-follow helpers (`fs::safe_read::open_regular_no_follow` with a root) do not apply; `tail::stat` refuses a symlink at the file and `tail::read_lines` opens with `O_NOFOLLOW | O_NONBLOCK`, which is what `transcript_handed_back` relies on too.
- `read_lines` takes the absolute end, not a length.
- The offset lives in the caller (stage `dispatch`); this module keeps no state and no static.
- After a daemon restart the caller starts again at offset 0, so this reader may return a row it returned before. That is harmless: each signal carries its row's own timestamp, and stage `admission` drops a signal whose time is at or before the last one it applied. Never stamp a signal with the time of the read.
- Tests must not depend on the host: build every path under a `TempDir`, never under a home directory.
- `throttle_claude.rs` is a production file: functions under 50 lines.

## Report

Files changed with line counts; each command and its result; lines added and deleted outside tests (expected about +105, -4); assumptions you made about row shapes beyond the measured ones; any sentence of doctrine or knowledge your change makes false (expected: none).
