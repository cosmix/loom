# doctrine / w7-live-tick

Read `doc/plans/briefs/native-units-and-admission/common.md` (AD1, AD4, DP2, DP6, DP8, NS5, NS7) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `dispatch/skeleton-surface.md` section 1. Statements about existing code were read at 39d8f92d8; what the seven side-by-side stages wrote is read at the stage base. Anchor every edit by symbol name or by a sentinel for `rg -F`, never by line number.

Lane: opus (agent loom-senior-software-engineer). Why: the first test that runs the merged tick over the code of six stages; a failure has to be traced to the seam that holds the defect. About 30 minutes. Wave 1, beside w1 to w4: you share no file with them.

## Goal

The seven stages before this one ran side by side, so each tested its half against stubs or a fake. This worker proves the halves work together: the real tick runs over the real ports, with the real queue, admission file, claim tokens, native records, review store and statistics archive on disk. Three things are scripted: which provider programs are installed, the provider at the far end of a native worker's stream, and the stage session.

## Files you own

- `loom/src/orchestrator/core/unit_dispatch/live_tick_tests.rs` (new)
- `loom/src/orchestrator/core/unit_dispatch.rs`: the line `#[cfg(test)] mod live_tick_tests;`, and one seam. `tick_units` names `&LivePorts` where it calls the stage pass and the placement; move its body into `pub(super) fn tick_with(&mut self, ports: &dyn ports::UnitPorts)`, and let `tick_units` be the one call `self.tick_with(&LivePorts)`. Nothing else of the file changes. When stage `dispatch` already left such a function, use it.

A visibility inside the test's reach that is too narrow is widened with `pub(crate)`; name each such file in your report.

## Read first

- `loom/src/orchestrator/core/unit_dispatch/{ports,live_ports,fake_ports}.rs`: the trait whose every method your ports delegate.
- `loom/src/host_verify/tests_complete_support.rs`: `Fixture::new(StageType::Standard, 2)` gives a git repository, a linked worktree, an executing stage `STAGE` owned by session `SESSION`, both records on disk, a `config.toml` whose `[plan] plan_id` is `host`, and a `HOME` of its own. Fields `repo`, `work_dir`, `worktree`; `load_stage()`. It pins process-wide variables: every test that uses it is `#[serial_test::serial]`.
- `loom/src/orchestrator/core/stage_executor_tests.rs::orchestrator_for`: an `Orchestrator` for a test. `active_sessions` maps a stage id to its session; `loom/src/fs/session_files.rs::load_session_exact(work_dir, id)` loads one.
- `loom/src/native_worker/testkit/`: `ScriptedPeer::through_turn_start(lines, end)` (Codex), `ScriptedPeer::acp(prompts, end)` (agy), `peer::{line, acp_chunk, AcpPrompt, SESSION}`, `THREAD`, `End`, `SteppingClock`. Mount it as `loom/src/commands/subagents/native_cli_e2e_tests.rs` does, with `#[path = "../../../native_worker/testkit/mod.rs"]`.
- `loom/src/native_worker/supervisor/mod.rs`: `run_session(dir, &mut peer, &clock, SandboxMode::WorkspaceWrite)` is the supervisor's own loop over a record directory. It appends to the record's journal what the provider's frames mean and appends **no** terminal event; `settle(dir, outcome, &reason, Quiescence::Released)` appends that and the release. So after `run_session` alone the daemon still sees a worker that runs.
- `loom/src/native_worker/protocol/wire.rs`: the Codex `error` notification is `{"method":"error","params":{"threadId":..,"error":{"message":..},"willRetry":true}}`.
- `loom/src/native_worker/acp/children_tests.rs` (stage `native-subagents`): the constructed `subagent_update` frames.
- `loom/src/plan_stats/wait_contract_tests.rs`: `finish_plan`, the archived file read as JSON, `waits::figure_line`, and `crate::user_config::redirect_user_config`, which also moves loom's home.

## The fixture

- `struct TestLanes { live: LivePorts, lanes: (bool, bool) }` implements `UnitPorts`: `lanes_available` answers `lanes`, every other method calls the same method of `live`. Without it the result depends on whether the machine has Codex or agy installed.
- `live_fixture(providers, units)`: `Fixture::new`, then `redirect_user_config` at a path in a temporary directory, then the stage record saved with `implementers`, `unit_record.units` (`UnitSpec`s without a `check`, briefs written in the worktree), a description and one acceptance command; then the queue through `unit_dispatch::fill_queue`. No session is launched.
- `daemon(&fixture)`: an orchestrator whose `config` has the fixture's `work_dir`, `repo_root` and `plan_id: Some("host")`, with the stage's session in `active_sessions`. A daemon restart is dropping it and calling `daemon` again.

No test starts a provider, a supervisor process or a host job: units have no `check`, and `Orchestrator::tick_native_workers`, which would spawn supervisors, is never called.

## Tests

1. `an_unavailable_lane_shifts_once_into_the_archive_and_the_figure`: a stage that licenses Codex only, one unit on `codex terra`, lanes `(false, true)`.
   - After one tick the queue file holds the entry `Admitted` on `Lane::Haiku` with agent type `loom-software-developer`, `units::token::admitted` holds its token, and no native record of the stage exists.
   - Two more ticks, the second on a new `daemon`: `waits.json`, read through `units::waits::load(work_dir, "host")`, holds `codex.shifted_unavailable == 1` and no other shift.
   - `plan_stats::finish_plan` twice, as a retried plan end does: the one archived file holds `waits.codex.shifted_unavailable` 1, and `figure_line("ceilings.shift_percent", ..)` for the fixture's project is exactly `units shifted (runs: 1): 1 from codex for an unavailable lane`.
   - Rejects: placement that reads another lane verdict than the tick passes, a shift counted per tick or per restart, a count written under another plan id than the archive reads, and an archive the figure does not find.
2. `a_running_codex_retry_cuts_admission_once_across_a_restart`: a stage that licenses Codex, four independent units on `codex terra`, lanes `(true, true)`.
   - One tick starts all four: four `Started` entries with native workers, four records, and no limit in `admission.json`.
   - `run_session` on the first record with a Codex peer that sends, after the turn started, an `error` notification for `THREAD` with `willRetry: true` and the message `Rate limit reached; retrying in 2s`, then closes. Assert that the journal holds one `Throttled` event with `will_retry: true` and no `Terminal`.
   - One tick: `units::admission::load` gives Codex `limit: Some(2)` and `cut_from: Some(4)`, Claude and agy no limit, and all four entries are still `Started`.
   - A new `daemon` and one more tick: the Codex value is equal to the one before, field for field.
   - Rejects: a reducer, journal fold, tick or admission step that drops a retry the worker survives, a cut that waits for the worker's end, and a second cut when a restarted daemon reads the journal again.
3. `a_childs_work_reaches_the_review_brief_and_the_statistics`: a stage that licenses agy, one unit on `agy helium` that owns `src/a.txt`, lanes `(true, true)`.
   - One tick starts it. Write `src/a.txt` in the worktree, then `run_session` with an agy peer whose one prompt carries: a `subagent_update` with the title `Count the rows` that is running, a text chunk, the same child `idle` with stop reason `end_turn`, then the answer `end_turn`. The answer's usage is the worker's own, and no frame carries figures of the child. Mark the child frames `// constructed from the ACP draft; not observed`. `settle` with `Quiescence::Released`.
   - Ticks until the queue holds a review entry of the unit (at most three): the file its `brief` names holds the heading `## Subagents of this unit`, `Count the rows` and `src/a.txt`, and the entry's scope is `src/a.txt`.
   - `plan_stats::finish_plan`: the archived file holds `native_children_unreported` 1.
   - Rejects: a child event that never reaches the unit's state, a brief written without the family, a scope that leaves out what the family wrote, and a missing count that reads as zero.

Read every result back from its file, never from a value the tick returned. Keep each test under 50 lines with helpers.

## When a test fails

These tests are expected to pass on the merged tree, so they are no contracts. A failure names a seam two merged stages disagree on. Trace it to the file that holds the defect and report the file, the two sides and the smallest fix; change no production file but `unit_dispatch.rs` as above, and never weaken an assertion or give `TestLanes` another override to make a test pass. The stage's main agent has the defect fixed there and runs the test again.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch
rustfmt --edition 2021 --check loom/src/orchestrator/core/unit_dispatch.rs loom/src/orchestrator/core/unit_dispatch/live_tick_tests.rs
wc -l loom/src/orchestrator/core/unit_dispatch.rs
```

Workers w1 to w4 edit Rust test files beside you: when the build fails only in files of theirs, wait for nothing, finish your own edits and name the commands still to run.

## Report

Files changed with line counts; each test and its result; each defect found, with file and the two sides; each visibility widened; any name of the merged tree that differs from this brief.
