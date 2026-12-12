# Brief: liveness-tests

Stage `subagent-handback-consumers` of PLAN-loom-priority-fixes. Worker: `loom-software-engineer` (sonnet, effort medium). Off Codex because the tests are fixture-backed and converge by running them. Starts after `liveness-and-holdoff` returned.

## Files you own (write)

`loom/src/subagent_lifecycle/claude_running_tests.rs`

## Read-only

Everything else, including `claude_running.rs`, the frozen contract file `loom/src/subagent_lifecycle/claude_running/contract_tests.rs`, and `idle_stop_tests.rs` and `park_disposition_tests.rs` (they import `claude_running::tests::{append_stop, write_start}`: keep both helpers and their signatures).

## Interfaces pinned

`started_workers(work_dir, stage_id, loom_session_id) -> Vec<StartedWorker>`, `worker_handed_back(&StartedWorker) -> bool`, `claude_start_running(index, work_dir, stage_id, loom_session_id, now, max_age) -> bool`, struct `StartedWorker { agent_type, agent_id, parent_session_id, started, transcript }`. Rules: a transcript is trusted only when its path is absolute, has no `..`, ends in `.jsonl` and `TranscriptIdentity::from_path` matches the worker's parent and agent; the transcript is terminal only by `transcript_handed_back`; a worker is running unless stopped or handed back, while now minus the later of the start and the proven transcript's mtime is at most `max_age`.

## Steps

Read the existing tests and helpers first (`Setup`, `running()`, `at()`, `write_start`, `append_stop`). Extend `write_start` with a sibling `write_start_with_transcript(work_dir, stage, session, parent, agent, ts, transcript: Option<&Path>)` that adds `worker_transcript_path`; leave `write_start` unchanged. Build handback transcripts by copying rows 11 to 14 of `loom/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl` (a `SubagentHandback` tool_use, its tool_result, an attachment row) into `<tmp>/<parent>/subagents/agent-<agent>.jsonl`; set mtimes with `std::fs::File::set_modified`. Add tests (each under 50 lines):

1. `started_workers_keeps_one_entry_per_agent_with_the_latest_start_and_path`.
2. `a_row_without_a_path_keeps_the_age_only_rule` (running inside `max_age`, not running past it).
3. `a_handed_back_worker_is_not_running_without_a_stop`.
4. `a_resumed_worker_after_a_handback_is_running_again` (a user text row appended after the result, fresh mtime).
5. `a_growing_transcript_keeps_a_start_running_past_the_bound` and `a_silent_transcript_past_the_bound_is_not_running`.
6. `a_path_naming_another_agent_is_not_trusted` (path of `agent-other.jsonl` on the row of `agent-a`, with a handback inside: `worker_handed_back` false, and running follows the age rule).
7. `a_path_with_parent_dir_or_relative_form_is_not_trusted` (both variants).
8. `a_stop_record_wins_before_any_transcript_read` (stop at or after the start with a path that does not exist: not running).
9. `a_wrong_extension_is_not_trusted`.

## Patterns

The file's own `Setup` and `at()` helpers; fixture transcripts through `tempfile::tempdir()`.

## Traps

- Timestamps have one-second precision; an equal start and stop pair counts as stopped.
- Keep existing tests byte for byte; append only. No `#[serial]` unless neighbours have it.
- A test that reads the fixture uses `concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/plan_session/transcripts/p1-resume-agent-1.jsonl")`.

## Check commands

```text
cargo test --manifest-path loom/Cargo.toml --lib -- subagent_lifecycle::
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

If a test fails because the code is wrong rather than the test, stop and report the failing case and your reading of the code; do not edit `claude_running.rs`.

## Report

Under 100 words: tests added and the result of the check command.
