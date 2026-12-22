Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# l6-readers: the remaining places that read a stage's one session

Stage `contract-liveness`, worker `l6-readers`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you (why: operator's lane choice), about 20 minutes. Builds K3 for the consumers that neither watch nor kill an agent. Each edit is a few lines. Depends on stage `contract-beside` (merged before this stage runs). Read at d1f0d20c6.

## Files you own

- `loom/src/handoff/generator/lookup.rs` (233 lines) and `loom/src/handoff/generator/lookup_tests.rs`
- `loom/src/orchestrator/core/completion_handler.rs` (246 lines) and `loom/src/orchestrator/core/completion_retire_tests.rs`
- `loom/src/commands/attach/mod.rs` (254 lines) and `loom/src/commands/attach/tests.rs`
- `loom/src/host_verify/test_jobs/queue.rs` (215 lines), `loom/src/host_verify/test_jobs/queue_tests.rs`, `loom/src/host_verify/test_jobs/drain.rs` (239 lines), `loom/src/host_verify/test_jobs/drain_tests.rs`
- `loom/src/commands/subagents/wait/identity.rs` (263 lines)

## Steps

Anchor every edit by symbol and report a name that moved. The stage field is `stage.unit_record.contract_session: Option<String>`.

1. `lookup.rs`, `find_continuation_handoff`, the branch for no outgoing session: it returns the stage's newest handoff document. A verdict, a block or a stall retires both sessions and writes a document for each, so the newest can be the contract writer's, and the next stage session would continue from that. Take the newest document whose session is not a contract writer: walk `numbered_handoffs` (newest first), and skip a document that parses (`parse_handoff_document`) and names a session whose record (`fs::session_files::load_session_exact`) has the kind `Contract`. A document that does not parse, or whose session has no readable record, counts as today. `find_latest_handoff` keeps its meaning and its other callers. The contract writer's own signal reads no handoff.
2. `completion_handler.rs`, `retire_completed_stage_session`: after the stage session, take the entry of `self.contract_sessions` for the stage, if one is left (a writer that outlived its retirement), remove its signal and kill it with the same two warnings. The stage's worktree goes away with the merge that follows.
3. `commands/attach/mod.rs`, `pick_newest`: a contract writer starts after the stage session it works beside, so the newest live session of a stage is the writer. Pick by `(session_type != SessionType::Contract, created_at)`: `loom attach <stage>` and the web terminal, which calls the same function, open the stage session while one lives and the writer when it is alone. The overview still lists both.
4. `test_jobs/queue.rs` `has_agent` and `test_jobs/drain.rs` `session_is_live`: ask for the stage session and for the contract writer; one of them running is enough. In `drain.rs` a session that is alive answers at once, and a probe error counts only when neither is known to live, so `Admission::Dead` still needs proof about both.
5. `subagents/wait/identity.rs`, `scope_from_environment`: replace the comparison of `stage.session` with `crate::stage_service::ownership::matches_any_attempt(&stage, &loom_session_id)`, so a writer that runs subagents can wait for them with `loom subagents watch`. The predicate has its own tests in stage `compiled-skeleton`; this function reads the process environment and has none, add none.

## Tests

- `lookup_tests.rs` `a_continuation_skips_the_contract_writers_handoff`: a stage session's document with number 1 and a contract writer's with number 2, both records on disk: with no outgoing session the result is number 1; with the writer's document alone the result is none; a newer document whose session has no record is taken. Rejects "newest wins".
- `completion_retire_tests.rs` `a_completed_stage_kills_a_writer_that_outlived_its_retirement`: a stand-in process as the writer, tracked in `contract_sessions` of a completed stage: it is gone after `handle_stage_completed` and the entry with it. Rejects a completion that reads one map.
- `attach/tests.rs` `the_stage_session_is_picked_over_a_newer_contract_writer`: a stage session and a younger Contract session of one stage: the stage session; the writer alone: the writer. Rejects the newest of any kind.
- `queue_tests.rs` `a_running_contract_writer_is_an_agent_of_the_stage` and `drain_tests.rs` `a_live_contract_writer_keeps_the_stages_tests`: `stage.session` names an ended session, `contract_session` a running one: the request is admitted, the queued job is not cancelled; with both ended it is refused and cancelled as today. Rejects an admission that reads `stage.session` alone.

No test reads a project.

## Checks to run

```bash
cd loom && cargo check --lib --tests
cd loom && cargo test --lib handoff::generator
cd loom && cargo test --lib orchestrator::core::completion_handler
cd loom && cargo test --lib commands::attach
cd loom && cargo test --lib host_verify::test_jobs
cd loom && cargo test --lib commands::subagents::wait
cd loom && rustfmt --edition 2021 --check src/handoff/generator/lookup.rs src/handoff/generator/lookup_tests.rs src/orchestrator/core/completion_handler.rs src/orchestrator/core/completion_retire_tests.rs src/commands/attach/mod.rs src/commands/attach/tests.rs src/host_verify/test_jobs/queue.rs src/host_verify/test_jobs/queue_tests.rs src/host_verify/test_jobs/drain.rs src/host_verify/test_jobs/drain_tests.rs src/commands/subagents/wait/identity.rs
```

## Report back

Files changed; names that moved; anything unresolved.
