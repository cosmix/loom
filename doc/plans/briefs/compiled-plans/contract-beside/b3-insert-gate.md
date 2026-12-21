Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# b3-insert-gate: session tracking routes a contract session beside a live stage session

Stage `contract-beside`, worker b3, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you (why: the stranded-block path and the dead-entry replacement rule are easy to break). Builds decisions D1 and D2 of the stage (companion slot; the writer launches beside the stage session). Estimate 20 minutes. Wave 1, beside b1, b2, b4 and the contract session. Read at commit 62beb743c.

## Files you own

- `loom/src/orchestrator/core/session_lifecycle.rs`
- `loom/src/orchestrator/core/stage_executor_tests.rs`

## Files you read only

- `loom/src/orchestrator/core/companion.rs`: the main agent's foundation declares it with the pinned signatures below; b1 writes the bodies. You call them. Never edit it.
- `loom/src/orchestrator/core/orchestrator.rs`: field `contract_sessions: HashMap<String, Session>` (foundation, b1 owns the file).
- `loom/src/orchestrator/core/session_adoption.rs` line 112 calls `insert_active_session`; `loom/src/orchestrator/core/stage_executor.rs` and `stage_spawn.rs` reach `track_spawned_session`. Keep both signatures.

## Code map (read at 62beb743c)

| File | Symbol | Today |
|---|---|---|
| session_lifecycle.rs | `Orchestrator::insert_active_session(&mut self, stage_id, session: Session) -> bool` (about :239) | Refuses (false, logs an error) when `active_sessions[stage_id]` exists and `backend.is_session_alive` is not `Ok(false)`; replaces a proven dead entry; else inserts. |
| session_lifecycle.rs | `Orchestrator::track_spawned_session` (about :266) | Calls `insert_active_session`; on refusal reads the incumbent id from `active_sessions` and calls `block_stranded_stage` with a message naming both sessions. |
| stage_executor_tests.rs | `insert_active_session_refuses_to_evict_a_live_entry` (about :336) | Two sessions of one stage via `session_for`; the second insert returns false and the first stays in `active_sessions`. |
| stage_executor_tests.rs | `insert_active_session_replaces_a_dead_entry` (about :363) | Kept as is. |
| stage_executor_tests.rs | helpers `work_dir`, `orchestrator_for`, `session_for(stage_id, status)`, `spawn_a_live_agent(work, &session)` | `session_for` builds `Session::new()` of the default type (a stage session). |

Read the map again at the stage base before the first edit, anchor by symbol and never by line number, and report any name that moved.

## Pinned signatures you call

```rust
// loom/src/orchestrator/core/companion.rs (foundation stub; b1 writes the bodies)
pub(crate) fn track_contract_session(orch: &mut Orchestrator, stage_id: &str, session: Session);
pub(crate) fn live_contract_session<'a>(orch: &'a Orchestrator, stage_id: &str) -> Option<&'a Session>;
```

The session type enum at the tree is `SessionType` (`crate::models::session`): `Stage`, `Contract`, and others. A stage session is `SessionType::Stage`; the design's word "Implementation" names the agent kind, not this field. Branch on `session.session_type == SessionType::Contract`.

## Steps

1. `insert_active_session`: at the top, when `session.session_type == SessionType::Contract`, take the companion path and return:
   - if `live_contract_session(self, stage_id)` is `Some(existing)` and `!matches!(self.backend.is_session_alive(existing), Ok(false))`: log the same error as the stage path (fields `stage_id`, `incumbent_session`, `rejected_session`), return `false`;
   - otherwise (no entry, or a proven dead one: log a warn like the stage path) call `track_contract_session(self, stage_id, session)` and return `true`.
   A Contract session never enters `active_sessions`. A non-Contract session keeps the existing body unchanged: a second live stage session is still refused.
2. `track_spawned_session`: take the incumbent id by the new session's type: for a Contract session from `live_contract_session(self, stage_id)`, otherwise from `active_sessions`. Everything else (the `block_stranded_stage` call and its message) stays. Extract the lookup as a small private helper if the function would pass 50 lines.
3. Update the doc comment of `insert_active_session` to state the companion rule (one sentence).

## Tests (stage_executor_tests.rs)

Rewrite `insert_active_session_refuses_to_evict_a_live_entry` into two tests; keep the first body under the same name for the stage-session case:
- `insert_active_session_refuses_to_evict_a_live_entry`: unchanged assertions (live stage incumbent, second stage session refused, incumbent kept). Rejects a gate that now admits a second live stage session.
- `a_contract_session_is_tracked_beside_a_live_stage_session` (new): stage session alive and inserted; then a session with `session_type = SessionType::Contract` for the same stage: insert returns true; `active_sessions["alpha"].id` is still the stage session; `live_contract_session(&orchestrator, "alpha")` returns the writer id. Rejects both a gate that refuses the writer and one that evicts the stage session.
- `a_second_live_contract_session_is_refused` (new): writer alive (`spawn_a_live_agent`), second Contract insert returns false, first writer kept. Rejects replacing a live writer.
- `insert_active_session_replaces_a_dead_entry`: kept unchanged.

These tests compile only with b1's companion.rs bodies. Until the foundation stubs are replaced they fail loudly with "replaced by stage contract-beside"; compile checks pass regardless.

## Checks to run

```bash
cargo check -p loom --tests
cargo test -p loom stage_executor_tests
rustfmt --check --edition 2021 loom/src/orchestrator/core/session_lifecycle.rs loom/src/orchestrator/core/stage_executor_tests.rs
```

If the tests fail on the stub message alone, report that: b1's bodies are the missing part.

## Traps

- `insert_active_session` has two callers outside this file: `session_adoption.rs` (adoption of a found session) and `track_spawned_session`. A Contract session adopted at restart now lands in the companion map through step 1; stage contract-liveness owns the adoption logic, so touch nothing there.
- `stage_executor_tests.rs` ends with `#[path = "stage_executor_pass_tests.rs"] mod pass_tests;`: keep it.
- Dead-entry replacement relies on `is_session_alive` returning `Ok(false)`; a probe error counts as alive (source: the function's own doc comment).

## Report back

Files changed; any name that moved; whether the stub message blocked the tests; nothing for the doctrine stage.
