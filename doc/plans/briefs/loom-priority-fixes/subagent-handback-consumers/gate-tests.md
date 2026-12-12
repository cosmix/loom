# Brief: gate-tests

Stage `subagent-handback-consumers` of PLAN-loom-priority-fixes. Worker: `loom-software-engineer` (sonnet, effort medium). Off Codex because it runs fixture-backed tests and re-records a digest from a failing run. Starts after `gates-and-sweep` and `budget-copy` returned.

## Files you own (write)

- `loom/src/commands/verify_timing_tests.rs`
- `loom/src/commands/stage/verdict_wait/tests.rs`
- `loom/src/commands/subagents/wait/evidence_sweep_tests.rs` (new; `wait/evidence.rs` already declares it as `#[cfg(test)] #[path = "evidence_sweep_tests.rs"] mod sweep_tests;`)
- `loom/src/orchestrator/signals/format/sections_contract_tests.rs`

## Read-only

Everything else, including `verify_timing_iv_tests.rs`, `review_harvest_tests.rs`, all production files, and the four frozen contract files.

## Interfaces pinned

`unreturned_workers(work_dir, stage_id, session_id) -> Vec<(String, String)>` drops a worker with a journal stop and a worker whose transcript (at the start row's `worker_transcript_path`, verified) records its handback. `sweep_handed_back_reviewers(work_dir, stage_id, loom_session_id)` records one review round per handed-back reviewer, idempotently. `LifecycleEvidence::sweep_reviews(&self, &WaitIdentity)` calls it once, only when a bound worker is a reviewer.

## Steps

1. `verify_timing_tests.rs`: read its helpers (module `commands::verify::timing`). Add `a_handed_back_worker_is_not_unreturned` (start row with a transcript path holding the fixture handback rows, no lifecycle record: absent from `unreturned_workers`), `a_worker_with_a_forged_transcript_path_stays_unreturned` (path naming another agent), `a_resumed_worker_is_unreturned_again`, and `the_dedupe_by_agent_id_survives` (two start rows for one agent give one entry). Keep the existing tests.
2. `verdict_wait/tests.rs`: next to `a_subagent_blocks_the_wait_until_its_stop_is_recorded` (about line 211) add `a_handed_back_subagent_does_not_block_the_wait` built the same way, with the start row carrying the proven path and the handback transcript.
3. `wait/evidence_sweep_tests.rs`: build a v2 stage the way `commands/hook/review_harvest_tests.rs` does (its helpers are private; copy the minimum you need, do not edit that file): a reviewer start row with `worker_transcript_path`, review-start evidence, a handback transcript holding a well-formed review block. Tests: `sweep_reviews_records_a_handed_back_reviewer_once` (call `sweep_reviews` twice, exactly one round in the review store), `sweep_reviews_does_nothing_without_a_reviewer_worker` (a bound non-reviewer worker: no round, and no harvest attempt), `sweep_reviews_ignores_a_reviewer_that_has_not_handed_back`. If building the stage needs the daemon's fingerprint and the test cannot run without it, assert the observable part you can (no panic, state unchanged) and say so in your report.
4. `sections_contract_tests.rs`: run `cargo test --manifest-path loom/Cargo.toml --lib -- orchestrator::signals::format::sections_contract_tests`. Exactly one row, `standard semi-stable`, may fail (the budget copy gained one hold and one sentence); copy its new length and SHA-256 from the failure message into that row. Any other row failing is NOT re-recorded: stop and report it.

## Patterns

Existing tests in each file for fixtures; the failure message of `sections_contract_tests.rs` prints actual length and hex digest.

## Traps

- Edit only the one digest row; never loosen the check.
- Keep every existing test byte for byte.
- `verdict_wait/tests.rs` and `verify_timing_tests.rs` may be near the 400-line production limit only if they are production files; test files have no cap.

## Check commands

```text
cargo test --manifest-path loom/Cargo.toml --lib -- commands::verify::timing commands::stage::verdict_wait commands::subagents::wait::evidence orchestrator::signals::format
cargo fmt --manifest-path loom/Cargo.toml --all -- --check
```

If a test fails because the production code is wrong, stop and report the failing case; do not edit production files.

## Report

Under 100 words: tests added, the re-recorded row (old and new length), and the check result.
