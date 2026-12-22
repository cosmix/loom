Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

# l4-quiet-phases: the writer counts as a writer, and the phase shows it

Stage `contract-liveness`, worker `l4-quiet-phases`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: plan 1's names are conditions and the phase change touches the persistence path), about 25 minutes. Builds K6 and K7.

## Files you own

- `loom/src/host_verify/submit_quiet.rs` (plan 1's file; module `crate::host_verify::submit::quiet`), its child `loom/src/host_verify/submit_quiet_writers.rs` (`TreeWriters`, `writing`, `tree_writers`, `quiet_key` live there at d1f0d20c6 and are re-exported by `submit_quiet.rs`) and `loom/src/host_verify/submit_quiet_tests.rs`
- `loom/src/commands/verify_timing.rs` and `loom/src/commands/verify_timing_tests.rs` (`worker_refusal`)
- `loom/src/models/stage/phases.rs` and `loom/src/models/stage/phases_tests.rs`
- `loom/src/fs/stage_store/persistence.rs` (the one caller of `phase_for`) and `loom/src/fs/stage_store/persistence_phase_tests.rs` (new; declare it in `persistence.rs` with `#[cfg(test)] #[path = "persistence_phase_tests.rs"] mod phase_tests;`)
- `loom/src/status/attention_model.rs` and `loom/src/status/attention_model_tests.rs` (`is_contract_phase`)
- `loom/src/status/data/mod.rs` (`StageSummary` gains one field) and `loom/src/status/data/collector.rs` (sets it; `contract_testing_for`)
- every other literal construction of `StageSummary` that does not end in `..Default::default()` (found by compile error, see step 9)

## Files you read only

- `loom/src/orchestrator/core/gate_autorun.rs` (plan 1; the tick returns idle for a standard stage with contracts and no freeze record: the rule stays, the file is not edited)
- `loom/src/status/data/contract_testing.rs`, `loom/src/commands/status/render/graph.rs`, `loom/src/commands/status/ui/tui/ledger/cells_activity.rs` (callers of `is_contract_phase`; they need no edit)
- `loom/src/commands/status/web/feed_split.rs` (key lists, see Traps), `loom/src/fs/session_files/exact.rs` (`load_session_exact`)
- `loom/src/orchestrator/core/companion.rs` (stage `contract-beside`; read for the liveness rule it uses and keep yours the same, but import nothing from it: the quiet predicate also runs in `loom check`, outside the daemon's memory)
- plan 1's settled-decisions file and the stage `gate-autorun` YAML of `doc/plans/execution-rebuild/DONE-PLAN-tail-and-shape.md` (the `crate::host_verify::submit::quiet` entry of the stage's context block)

## Code map

Plan 1 names (merged; read at d1f0d20c6):

| Name | Plan 1 shape |
|---|---|
| `tree_writers(work_dir: &Path, stage_id: &str, session_id: &str) -> TreeWriters` | in `host_verify/submit_quiet_writers.rs` |
| `TreeWriters { out: Vec<(String, String)>, native: Option<String>, started: bool, quiet_key: String }`, all `pub(crate)`, and `fn writing(&self) -> bool` | `writing()` is `!out.is_empty() || native.is_some()`; `out` = subagents out of the session (agent type, agent id); `native` = the native-unit blocker text |
| `settled_quiet`, `decide_autorun`, `AutorunView { writing, settled, ... }` | the quiet period counts only observations with `writing` false |
| `worker_refusal(work_dir, stage_id, session_id) -> Option<String>` in `commands/verify_timing.rs` | plan 1 stage `gate-autorun`, worker f2: returns `None` unless `tree_writers(..).writing()`; prints the first line "loom check refused: a worker of this session has not returned.", one line `"\n  <type> <id>"` per `out` entry, the native blocker as `"\n  <text>"`, then the closing sentences |

Read at 62beb743c (the base before plan 1):

| File | Symbol | Today |
|---|---|---|
| `models/stage/phases.rs` | `phase_for(status, session_type, retry_count, has_history) -> Option<Phase>` | `Executing` maps `Some(SessionType::Contract)` to `Phase::Contract`, Stage and Knowledge to `Executing` or `Retry` |
| `fs/stage_store/persistence.rs` | `update_stage_file_locked`, `record_phase_change(stage, session_type)`, `session_type_of` | `record_phase_change` runs only when `stage.status != before || stage.session != previous_session`; `session_type` is read from the record of `stage.session` |
| `status/attention_model.rs` | `is_contract_phase(&StageSummary) -> bool` | `Executing` and `session_type == Some(SessionType::Contract)` and `stage_type == Standard` |
| `status/data/collector.rs` | `build_stage_summary`, `session_facts`, `contract_testing_for(stage, session_type, work_dir, now)` | `session_type` is the kind of `stage.session`; `contract_testing_for` passes `stage.session` to `contract_testing(...)` as the writer's session id |
| `commands/verify_timing.rs` | `worker_refusal`, `outstanding_workers`, `workers_out`, `unreturned_workers` | refusal text as in plan 1's row above, before f2 rewrites it |
| `models/stage` | `Stage.unit_record.contract_session: Option<String>` | does not exist at 62beb743c; declared by stage `compiled-skeleton` (common.md U6) and written by stage `contract-beside` in the locked update that also writes `stage.session` |

`phase_for` has 8 callers in `phases_tests.rs` and one in `persistence.rs` (`loom map --impact phase_for` at 62beb743c). `is_contract_phase` has callers in `status/render/graph.rs` (3), `ui/tui/ledger/cells_activity.rs` (1) and a doc mention in `collector.rs`.

Read this map again at the stage base before your first edit. Anchor by symbol or sentinel phrase, never by line number. If a plan 1 name differs (`TreeWriters`, its fields, `writing`, `tree_writers`, `worker_refusal`, the test file), find the renamed symbol with `loom map --find-all <name>` and `rg -n "fn writing" loom/src/host_verify`, apply the same steps to it, and report the rename. If plan 1 has not merged (no `submit_quiet.rs`), stop and report: this stage depends on it.

## Pinned signatures

```rust
// host_verify/submit_quiet_writers.rs: one new field; the others are plan 1's
pub(crate) struct TreeWriters {
    pub(crate) out: Vec<(String, String)>,
    pub(crate) native: Option<String>,
    pub(crate) contract_writer: Option<String>, // session id of the stage's live contract writer
    pub(crate) started: bool,
    pub(crate) quiet_key: String,
}
// writing(): !out.is_empty() || native.is_some() || contract_writer.is_some()

// models/stage/phases.rs
pub fn phase_for(
    status: StageStatus,
    session_type: Option<SessionType>,
    retry_count: u32,
    has_history: bool,
    contract_writer: bool,
) -> Option<Phase>;

// status/data/mod.rs, in StageSummary
#[serde(default, skip_serializing_if = "std::ops::Not::not")]
pub contract_writer: bool, // a live session writes the stage's contracts beside its stage session
```

## Steps

1. K6, `submit_quiet_writers.rs` (where `TreeWriters` and `tree_writers` are): add `contract_writer: Option<String>` to `TreeWriters` (derive lines unchanged). In `tree_writers`, read the stage with `crate::fs::stage_store::load_stage(stage_id, work_dir)` (an unreadable stage gives `None`), take `stage.unit_record.contract_session`, load it with `crate::fs::session_files::load_session_exact(work_dir, id)`, and set `contract_writer = Some(id)` only when the record exists, is `SessionType::Contract`, its status is `Spawning` or `Running`, and, when it has a pid, `crate::process::is_process_alive(pid)` holds. A record that cannot be read, a terminal status or a dead pid is not live. Extract the liveness test into one private function `live_contract_writer(work_dir, stage_id) -> Option<String>` (about 20 lines) in the same file (124 lines at d1f0d20c6). `writing()` gains `|| self.contract_writer.is_some()`. Update the field doc comment of the struct: each source of writers is its own field.
2. The quiet period starts again when the writer ends. At d1f0d20c6 `settled_quiet` (`submit_quiet.rs`) returns false while `writing()` and leaves the stored `QuietSeen` as it is, so a record from before the writer, with the same key and an elapsed period, would settle the tree at the first look after the freeze. Two edits. `quiet_key` (`submit_quiet_writers.rs`) adds the line `"contract\t<writer session id>\n"` to the key text while the writer is live. `settled_quiet`, when `writers.contract_writer.is_some()` and the stored key differs from the live key, stores a `QuietSeen` with the live key and the current time (one write per writer, not one per tick) and returns false. After the writer retires the key has no such line, differs from the stored one, and the existing branch for a changed key starts a fresh period. The tick asks `settled_quiet` only once a freeze record exists (`autorun_kind`), so in practice this covers the ticks between the freeze and the writer's retirement. Subagents and native units keep today's behaviour: their start already changes the key.
3. K6, `verify_timing.rs` `worker_refusal`: the first condition becomes `writing()` (it already is, through the new term). Print the writer after the `out` entries and before the native blocker as `"\n  contract writer {id}: the session that writes this stage's contract tests is still working"`. When `contract_writer` is set add one closing sentence ahead of the existing ones: "The contract writer ends when the contracts are frozen; a check before then runs against a tree it can still change." Keep every existing sentence and the `--force` sentence. `refusal` and its `applies`, `force` and `joins_pending` rules are untouched.
4. K7, `phases.rs`: add the fifth parameter. In the `Executing` arm, `Some(SessionType::Stage | SessionType::Knowledge)` with `contract_writer` true gives `Some(Phase::Contract)`; every other arm is unchanged (a Contract session still gives `Phase::Contract`). Update the doc comment: the stage session runs beside the writer, so the contract phase lasts while the writer is live and the executing phase opens when it retires. `phase_for` stays pure: it reads no freeze record.
5. K7, `persistence.rs`: `update_stage_file_locked` records `previous_writer = stage.unit_record.contract_session.clone()` beside `previous_session`; `moved` gains `|| stage.unit_record.contract_session != previous_writer`; `record_phase_change` takes the stage, reads `stage.unit_record.contract_session.is_some()` itself and passes it as the fifth argument. The status-change journal below it (`record_status_change`) is unchanged. Keep both functions under 50 lines.
6. K7, `status/data/mod.rs`: add the pinned field to `StageSummary` with the doc comment above it. `collector.rs`: add `contract_writer: bool` to `SessionFacts` (or compute it in `build_stage_summary`), true when `stage.unit_record.contract_session` names a record in `sessions` of kind Contract whose status is `Spawning` or `Running` and whose pid is alive (`crate::process::is_process_alive`), the same rule as step 1; set the new summary field from it. `contract_testing_for` takes the writer flag instead of `session_type`: in phase when `status == Executing`, `stage_type == Standard` and the flag is true; it passes `stage.unit_record.contract_session.as_deref()` to `contract_testing(...)` where it passed `stage.session`. Read `status/data/contract_testing.rs` at the base to confirm what that parameter means (the writer's session id) and report it if it differs.
7. `attention_model.rs`: `is_contract_phase` becomes `stage.status == Executing && stage.stage_type == Standard && stage.contract_writer`. Remove the `session_type == Some(SessionType::Contract)` term: after stage `contract-beside`, `stage.session` is only ever an Implementation session (common.md K3) so the term can never hold, and loom keeps no code for a case that cannot occur. Rewrite its doc comment (a stage in the contract phase has a live writer session beside its stage session) and drop the `SessionType` import if unused. Update the doc mention in `collector.rs`.
8. Search the test literals of the changed behaviour: `rg -n "session_type: Some\(SessionType::Contract\)|SessionType::Contract" loom/src/status loom/src/commands/status loom/src/models/stage loom/src/daemon`. Every test that built a contract-phase `StageSummary` through `session_type` now sets `contract_writer: true`. Those in `attention_model_tests.rs`, `phases_tests.rs`, `verify_timing_tests.rs`, `status/data/contract_testing_tests.rs` and the `collector.rs` and `mod.rs` literals are yours; for any other file the search names (for example `commands/status/render/graph_tests_contracts.rs`, `ledger/rows.rs`, `web/model_tests_stages.rs`, `feed_tests.rs`), edit only that one construction and list the file in your report.
9. Compile with tests: `cd loom && cargo check --tests`. An E0063 that names `TreeWriters` (your new field missing from a literal in plan 1's tests of `submit_quiet` or in `verify_timing_tests.rs`) gets the field with the empty value. Every E0063 (missing field `contract_writer`) names a `StageSummary` literal without a struct update; add `contract_writer: false`, or the pinned value when it models a contract phase. List the files in your report. Every error about `phase_for` arity in `phases_tests.rs` gets `false` as the fifth argument except in the new tests.

## Tests

`submit_quiet_tests.rs` (copy its existing fixtures; the `Fixture` of `host_verify/tests_complete_support.rs` provides the stage, its worktree and a session; a session record of kind Contract is built with the `Session` constructor and `load_session_exact`'s file helpers used by `loom/src/orchestrator/core/session_adoption_tests.rs`):

- `a_live_contract_writer_is_writing`: the stage names a Contract session in `contract_session` whose record is `Running` with the test process's own pid; no subagent started. Assert `tree_writers(..).contract_writer == Some(id)` and `writing()`. Rejects a predicate that reads only subagent ledgers and native units.
- `a_retired_or_dead_contract_writer_is_not_writing`: three cases, each `writing()` false: `contract_session` unset; the record `Completed`; the record `Running` with a pid that is not alive. Rejects a predicate that trusts `contract_session` alone.
- `a_writer_out_blocks_settling`: with the quiet period elapsed under one key and no subagents, `settled_quiet` is false while the writer is live, false at the first look after it is retired, and true `QUIET_PERIOD_SECS` after that look (use plan 1's clock parameter as its tests do). Rejects `writing()` not feeding `settled`, and a period counted from before the writer.

`verify_timing_tests.rs`:

- `a_live_contract_writer_refuses_and_is_named`: only the writer is out; `refused(...)` for a full check returns text holding "contract writer " and the id and "ends when the contracts are frozen"; the same call with the writer retired is `None`; `force` passes it. Rejects a refusal that lists subagents only.

`phases_tests.rs`:

- `phase_is_contract_while_writer_beside_stage_session`: `phase_for(Executing, Some(Stage), 0, true, true) == Some(Phase::Contract)`; the same with `false` is `Some(Phase::Executing)`; with retry count 1 and the writer `Some(Phase::Contract)`, without it `Some(Phase::Retry)`; Knowledge likewise; Merge with the writer flag stays `Some(Phase::Waiting)`. Rejects a `phase_for` that ignores the writer.

`persistence_phase_tests.rs` (uses the stage store as its neighbours do): `retiring_the_writer_opens_the_executing_phase`: a stage Executing with a Stage session record and `contract_session` set, written through `update_stage`, holds an open Contract span; a second `update_stage` that clears `contract_session` (status and session unchanged) closes it and opens Executing. Rejects `moved` ignoring `contract_session`.

`attention_model_tests.rs`: `is_contract_phase_follows_the_writer_not_the_session_kind`: a summary with `session_type: Some(Stage)` and `contract_writer: true` is in the phase; the same with `false` is not; `stage_type` Knowledge with the writer is not; status `Completed` with the writer is not. Rejects the old `session_type` term.

The status surfaces read a stage, not a project, so no non-Rust fixture applies to these tests; the quiet predicate reads loom's own session records, which are the same for every project language.

## Checks to run

```bash
cd loom && rustfmt --edition 2021 --check src/commands/verify_timing_tests.rs src/models/stage/phases_tests.rs src/fs/stage_store/persistence_phase_tests.rs src/status/attention_model_tests.rs src/host_verify/submit_quiet.rs src/host_verify/submit_quiet_writers.rs src/commands/verify_timing.rs src/models/stage/phases.rs src/fs/stage_store/persistence.rs src/status/attention_model.rs src/status/data/collector.rs src/status/data/mod.rs
cd loom && cargo check --tests
cd loom && cargo test -p loom host_verify::submit::quiet
cd loom && cargo test -p loom commands::verify::timing
cd loom && cargo test -p loom phases
cd loom && cargo test -p loom attention_model
cd loom && cargo test -p loom stage_store
cd loom && cargo test -p loom status::data
```

Add `cd loom && cargo test -p loom feed_split` when step 8 or 9 touched the web model. Run no other tests.

## Traps

- Plan 1 names are merged; read them again at the stage base (common.md rule 1). The tick `autorun_stage` already declines a standard stage in its contract phase; do not edit `gate_autorun.rs` and do not duplicate its rule in `tree_writers`.
- `tree_writers` runs in the daemon tick and in the `loom check` process of a stage session. Do not import `orchestrator::core::companion` or read the daemon's memory; read the session record from disk (source: common.md K6, "the daemon's quiet test and the worker-out refusal of loom check both count it").
- `load_session_exact` takes the session-file lock; `persistence.rs` callers hold the sessions-directory lock in places (`load_session_exact_unlocked` doc in `fs/session_files/exact.rs`). `tree_writers` is not called from inside `update_stage`, so the locked read is right there; `record_phase_change` reads no session record for the writer and needs none.
- `StageSummary` crosses the daemon wire and the web feed. The field serialises only when true, so frames of stages without a writer are unchanged. The web side is in place since stage `compiled-skeleton`: `stageSummarySchema` (strict, so an unknown key would make the dashboard drop every frame) accepts the optional boolean `contract_writer`, and `isContractPhase` reads it. Send the key under exactly that name; no web file is yours. If `commands/status/web/feed_split.rs` has a key classification test that now fails, add `contract_writer` to the list the test names.
- `phase_for` cannot see "nothing frozen" without a disk read, and it runs under the stage-directory lock. The contract phase therefore lasts exactly while `contract_session` is set, which stage `contract-beside` clears in the locked update that retires the writer; a dead writer awaiting replacement keeps its id until then. Report this to the main agent as an assumption.
- A merge session with `contract_writer` true is unreachable; the test pins `Waiting` so an arm order change is caught.
- A new file named `*_tests.rs` is test code for the size limits; `persistence.rs` stays under 400 lines (it holds one `#[path]` declaration).

## Report back

Files changed, plan 1 names that differed, the `StageSummary` literal files you edited, that the two edits of step 2 fit the code at the base, the assumption about the contract phase and the dead writer. Sentences made false for the doctrine stage: none expected; if a skill text says a status line shows the contract phase only for a Contract session, name the file.
