# claude-units / c-bind

Read `doc/plans/briefs/native-units-and-admission/common.md`, `queue-skeleton/shared-types.md` and `claude-units/skeleton-surface.md` first. Statements about the tree were read at 3d7d3271f; the stage base holds the skeleton and plans 1 to 3. Read every file named below again at the stage base and anchor edits by symbol name or by a sentinel for `rg -F`, never by line number.

Lane: opus (agent loom-senior-software-engineer). About 30 minutes. Wave 2: starts when a-token-claim returns (you call `token::claimed_at`), beside d, e and f.

## Goal

Items CU3 and CU4. The SubagentStart payload carries no prompt, so the daemon binds a start row to its unit on its tick: it reads the first row of the worker's transcript and matches its first line with a claimed token's prompt head. You also report, for each started Claude entry, whether its worker ended and how, and which claimed tokens go back to `admitted/` after 120 seconds. When a start cannot be bound (its first row is unreadable, too long, or names no token), the token is never given back: after the grace the entry becomes unbound, is paired when one entry and one row of its type remain, and otherwise ends when every unbound row of its type has returned. You return values; stage `dispatch` applies them inside its own `queue::update` closure and publishes one alert line per unbound entry.

## Files owned

- `loom/src/units/bind.rs` (created by the skeleton with the types of skeleton-surface.md section 3; you replace `bind_starts` and `apply_report`)
- `loom/src/units/bind_tests.rs` (new; `#[cfg(test)] #[path = "bind_tests.rs"] mod tests;` at the end of `bind.rs`)

## Read first

- `loom/src/subagent_lifecycle/claude_running.rs` (read at 3d7d3271f): `StartedWorker { agent_type, agent_id, parent_session_id, started, transcript }`; `started_workers(work_dir, stage_id, loom_session_id)` reads `subagents/<stage>/starts.jsonl`, keeps rows of that loom session, one per (parent, agent id), latest start; `proven_transcript(&StartedWorker) -> Option<&Path>` (made `pub(crate)` by the skeleton: absolute, no `..`, `.jsonl`, and the path's parent session and agent id equal the row's); `worker_handed_back(&StartedWorker) -> bool`. Its test module (`pub(crate) mod tests`) has helpers that write start rows and transcripts with a handback: reuse them and name them in your report.
- `loom/src/subagent_lifecycle/store.rs`: `replay(work_dir) -> Result<LifecycleIndex>`; `LifecycleIndex::claude_outcome(stage, loom_session, parent, agent_id, transcript_path) -> WorkerOutcome`. `WorkerOutcome` (`subagent_lifecycle/model.rs`): `Active`, `Succeeded`, `Failed(String)`, `Cancelled(String)`, `Stalled(String)`, `Unknown(String)`.
- `loom/src/fs/safe_read.rs`: `open_regular_no_follow(root, relpath, flags) -> Result<Option<File>>` refuses a symlinked final component, a hard link and a FIFO.
- Transcript fixtures `loom/tests/fixtures/plan_session/transcripts/subagent-agent.jsonl` and `p1-background-agent-agent-1.jsonl`: the first row is `{"type":"user", ..., "message":{"role":"user","content":"<the Agent call's prompt>"}}`; hook context arrives in later rows.
- `units::queue::Worker` with the variant `Unbound { agent_type, since }` (shared-types.md).
- `units::token`: `claimed`, `claimed_at`, `ClaimToken { unit_id, attempt, agent_type, prompt_head, admitted_at, .. }`. `units::queue`: `UnitQueue`, `QueueEntry`, `UnitState`, `Worker::Claude { agent_id }`, `Lane.provider`.

## The change

### The head reader (private, in `bind.rs`)

`fn first_line_of_prompt(path: &Path) -> Option<String>`: open `path.file_name()` beneath `path.parent()` with `open_regular_no_follow(parent, name, libc::O_RDONLY)`; read at most `MAX_HEAD_BYTES` with `Read::take`; take the bytes before the first `\n`; when there is none (the row is longer than the cap, or still being written) return `None`. Parse that row as JSON: `type` must be `"user"`; `message.content` is a string, or an array whose first element is `{"type":"text","text":<string>}`; return the text before its first `\n`. Any other shape, any error: `None`. It lives here because the existing readers refuse a file larger than their cap (`read_bounded`) and `fs/safe_read` is outside this stage's files; revisit by moving it beside `safe_read::tail::read_tail` when a second caller appears.

### `bind_starts(work_dir, stage_id, loom_session_id, queue, now) -> Result<BindReport>`

Keep each function under 50 lines by private helpers. Terms: a **row** is a `StartedWorker` of `started_workers(work_dir, stage_id, loom_session_id)`; a row is **held** when an entry's worker is `Worker::Claude { agent_id }` with its agent id; the **window** of a claim at time `t` is `[t - 2 s, t + CLAIM_GRACE_SECS]` (the start row is written right after the guard's claim; the 2 s absorb clock rounding).

1. Pending tokens: `token::claimed(work_dir, stage_id)?` (an error is the function's error), kept only when the queue holds an entry with `id == token.unit_id`, `lane.provider == Implementer::Claude`, `state == UnitState::Admitted` and `attempt == token.attempt`. Each gets its claim time from `token::claimed_at` (`None` means it is no longer claimed: drop it).
2. Binding by head: for each row not held, in start order, whose agent type equals a pending token's and whose `started >= token.admitted_at`: read the head through `proven_transcript` and the head reader. A head equal byte for byte to a pending token's `prompt_head` with the same agent type, that token not yet bound in this report, gives `Binding { unit_id, agent_id, started_at: row.started }`. Every other row is **unresolved**.
3. Past the grace: a pending token not bound in step 2 with `now - claimed_at >= CLAIM_GRACE_SECS`:
   - no unresolved row of its agent type started inside its window: its id goes to `give_backs`;
   - otherwise it goes to `unbound` as `UnboundStart { unit_id, agent_type, since: claimed_at }`, and the agent ids of those rows go to `unread_rows` (no duplicates). The token stays in `claimed/` for good: once a start row of its type exists, giving it back could let the session spawn the unit twice.
4. Pairing: group the entries whose worker is `Worker::Unbound { agent_type, since }` (state `Started`) together with this report's `unbound` by agent type. For each type, the unbound rows are the unresolved rows of that type started inside the window of any member. When a type has exactly one unbound entry and exactly one unbound row, they are bound: `Binding { unit_id, agent_id, started_at: row.started }`.
5. Ended (CU4):
   - an entry with `state == Started` and `Worker::Claude { agent_id }`: no row has that agent id: `ClaudeEnd::Lost`; else, with the lifecycle index (`replay` once per call; on an error skip step 5 and still return the rest), `claude_outcome(stage_id, loom_session_id, parent, agent_id, proven path)` `Succeeded` is `Returned`, `Failed(r)` is `Failed(r)`, `Cancelled(r)` is `Cancelled(r)`; any other outcome or no proven path: `Returned` when `worker_handed_back`, else not ended. A stop row alone is never the evidence.
   - entries with `Worker::Unbound` of one agent type and not bound in step 4: when their unbound rows (step 4's set) are empty, each is `Lost` (the session that started them no longer holds the stage); when every one of those rows has ended by the rule above (any of `Returned`, `Failed`, `Cancelled`), each entry is `Returned`; its check then decides the attempt. Otherwise not ended.

The head reader's failure is never an error of the call: such a row is unresolved.

### `apply_report(queue, report)`

- Each binding: the entry with `id == unit_id` whose state is `Admitted`, or `Started` with `Worker::Unbound`: `state = Started`, `worker = Some(Worker::Claude { agent_id })`, `started_at = Some(started_at)`. Any other entry is left as it is.
- Each `unbound`: the entry with that id in state `Admitted`: `state = Started`, `worker = Some(Worker::Unbound { agent_type, since })`, `started_at = Some(since)`.

The skeleton named this function `apply_report` (skeleton-surface.md section 3).

## Tests (`bind_tests.rs`)

Fixture: a temp work dir with a queue value built in memory, tokens written with `token::write` and claimed with `token::claim`, start rows appended to `subagents/<stage>/starts.jsonl` in the row shape `{agent_id, agent_type, stage_id, parent_session_id, loom_session_id, ts, worker_transcript_path}` (agent_id first), and transcripts at the path `proven_transcript` accepts (copy the layout the claude_running tests use). Set a claim time with `File::set_modified` on the claimed file; pass `now` explicitly.

- `two_units_of_one_type_bind_by_prompt_head`: units u1 and u2, both `loom-software-developer`, claimed; start rows a1 then a2 in one second; a1's transcript names u2's head, a2's names u1's: bindings u2 to a1 and u1 to a2. Rejects binding in start order or by agent type. The plan's acceptance.
- `a_start_older_than_the_admission_never_binds`.
- `a_start_of_another_agent_type_never_binds` (same head, `loom-software-engineer` row).
- `an_agent_held_by_an_entry_is_not_bound_again`.
- `a_symlinked_transcript_is_never_read`: nothing bound; after the grace the entry is unbound, not given back. Rejects a following open.
- `a_transcript_path_of_another_agent_is_never_read`.
- `a_first_row_over_the_cap_binds_nothing`: a first row of 70 KiB holding the head: nothing bound, no panic.
- `a_claim_with_no_start_is_given_back_after_the_grace`: 121 s: `give_backs == ["u1"]`; 119 s: empty.
- `a_start_of_the_type_keeps_the_token_claimed`: claimed 300 s ago, one start row of its type in the window whose transcript does not exist: `give_backs` empty, `unbound == [u1]`, `unread_rows == [a1]`.
- `a_start_outside_the_window_does_not_hold_the_token`: the only row of the type started 10 minutes before the claim: given back.
- `one_unbound_entry_and_one_unbound_row_are_paired`: after `apply_report`, the next call binds u1 to a1; a second `apply_report` makes the worker `Worker::Claude { a1 }`.
- `two_unbound_entries_of_one_type_end_together`: u1 and u2 unbound, rows a1 and a2 unresolved; a1 handed back only: nothing ended; both handed back: both `Returned`.
- `an_unbound_entry_of_a_replaced_session_is_lost`.
- `a_started_entry_of_a_replaced_session_is_lost`: entry Started with worker a1, a1's row under `old-session`; call with `new-session`: `[("u1", Lost)]`.
- `a_handed_back_worker_has_returned` and `a_running_worker_has_not_ended`.
- `apply_report_starts_bound_and_unbound_entries` and `apply_report_ignores_an_entry_no_longer_admitted`.

## Check

```bash
cargo test --manifest-path loom/Cargo.toml --lib units::bind
cargo test --manifest-path loom/Cargo.toml --lib subagent_lifecycle::claude_running
cargo test --manifest-path loom/Cargo.toml --test layering_contracts
rustfmt --edition 2021 --check loom/src/units/bind.rs loom/src/units/bind_tests.rs
wc -l loom/src/units/bind.rs
```

## Traps

- `crate::units` imports no `crate::commands` (`loom/tests/layering_contracts.rs`).
- Never trust memory across ticks: every call reads the files again; no cache.
- The head comparison is exact: no trimming, no case folding. A `\r` before the newline is a mismatch.
- `claimed_at` reads the file's modification time, which `token::claim` sets; never use `admitted_at` for the grace.
- Do not write the queue, a token or a ledger: dispatch applies the report.
- A lead engineer's own subagents write start rows of the same agent types in the same session; the window keeps a row far from a claim out of the give-back and pairing decisions. Name any case you find where it does not.

## Report

Files changed with line counts, the test helpers you reused, each check and its result, any statement here the tree contradicted, lines added and deleted outside tests.
