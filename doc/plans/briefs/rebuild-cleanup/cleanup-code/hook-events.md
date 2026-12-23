Read doc/plans/briefs/rebuild-cleanup/common.md first: its rules 5, 9, 13 and 15 and the section on stage `cleanup-code`.

# cleanup-code / hook-events

Lane: codex luna; common.md rule 15 binds you. Every decision is settled below. Estimate: 12 minutes. Line numbers were read at a70818d95; find each place by its symbol.

## Task

The shell hooks write the hook event journal. Rust only reads it. Delete the Rust writer `log_hook_event` and what only it and tests use.

Search first: `rg -n -w -e log_hook_event -e with_payload -e to_json_line -e read_session_events loom/src loom/tests` and `rg -n 'HookEventLog::' loom/src loom/tests`. When a file outside your list uses one outside a test, change nothing and report it.

## Files you own

```text
loom/src/hooks/events.rs
loom/src/hooks/mod.rs
loom/src/hooks/tests.rs
loom/src/orchestrator/mod.rs
loom/src/fs/append_contract_tests.rs
```

The contract file `loom/tests/unread_code_contracts.rs` is off limits from the start.

## Edits

1. `events.rs`:
   - delete the whole `impl HookEventLog` block (`new`, `with_payload`, `to_json_line`; lines 78 to 110), `log_hook_event` with its doc comment (112 to 140) and `read_session_events` with its doc comment (172 to 179);
   - delete the imports `std::io::Write`, `super::config::HookEvent` and `crate::fs::safe_fs::safe_open_append`;
   - replace the module doc comment with two sentences: the module reads the hook event journal, `.loom/work/hooks/events.jsonl`; the shell hooks write it, one JSON object per line;
   - keep `EVENTS_FILE`, `HookEventLog`, `HookEventPayload`, `read_recent_events` and `read_stage_events` as they are, derives included.
2. `hooks/mod.rs`: remove `log_hook_event` and `read_session_events` from the `pub use events::{...}` list. In the module doc, "Session lifecycle tracking via event logging" stays: the hooks log.
3. `orchestrator/mod.rs`: remove `log_hook_event` from the `pub use crate::hooks::{...}` list. The other three names stay.
4. `hooks/tests.rs`, module `events_tests`: delete `test_hook_event_log_new`, `test_hook_event_log_with_payload` and `test_hook_event_log_to_json_line`. Rename `test_log_and_read_events` to `test_read_events`. It writes the journal as the hooks do: create the directory `hooks` under the temporary work directory and write `events.jsonl` there with these three lines, each ended by a newline:

```json
{"timestamp":"2026-01-01T00:00:00.000Z","stage_id":"stage-1","session_id":"session-1","event":"SessionStart","payload":{"type":"SessionStart","pid":4242}}
{"timestamp":"2026-01-01T00:00:01.000Z","stage_id":"stage-1","session_id":"session-1","event":"PreCompact","payload":{"type":"PreCompact","phase":"allow","handoff_file":"stage-1-handoff-001.md"}}
{"timestamp":"2026-01-01T00:00:02.000Z","stage_id":"stage-2","session_id":"session-2","event":"SessionEnd"}
```

   Its assertions: `read_recent_events(work_dir, None)` returns 3; with `Some(2)` it returns 2 and the first is the `PreCompact` event; the payload of the second line matches `Some(HookEventPayload::PreCompact { handoff_file: Some(name), .. })` with `name == "stage-1-handoff-001.md"`; `read_stage_events` returns 2 for `stage-1` and 1 for `stage-2`. The assertion on `read_session_events` goes with the function. `test_read_events_nonexistent` stays.
5. `fs/append_contract_tests.rs`: delete the test `hook_events_append_refuses_symlink` and the import of `log_hook_event`, `HookEvent` and `HookEventLog`. The refusal of a planted symlink stays covered by `spool_append_refuses_symlink` in the same file, over the same `safe_open_append`. The other tests and the import of `symlink` stay.

Delete an import the compiler reports as unused after these edits, in your files only.

## Check

```bash
rustfmt --edition 2021 <each file you edited>
loom test -- cargo test --manifest-path loom/Cargo.toml --lib hooks::tests::events_tests
loom test -- cargo test --manifest-path loom/Cargo.toml --lib fs::append_contract_tests
```

Three other units edit the same checkout: a compile error in a file you do not own is theirs. Finish your edits and name it in your report.

## Report

Files changed, tests deleted and renamed, assertions removed or changed.
