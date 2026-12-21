# Plan: Tail and Shape

Implements: none

## Overview

First plan of the execution rebuild (`doc/plans/execution-rebuild/index.md`). It removes waste around the code of a stage without changing how stages run. A gate run after a fix executes what failed and holds what passed: a check that passed is not run again in the stage attempt, a failed test-runner check reruns only its failed tests where the runner names them, and integration-verify confirms once on its last tree. The kept-pass ledger and the impact gate's vouching are deleted with it. The gate starts when a stage's last worker returns and answers from its record when nothing changed. A failing contract prints its output, and a failed report lists the recorded mistakes that match. A contract dispute names its contracts itself, one wait covers the filing and the verdict, and a verdict no longer replaces a session that is waiting for it. `loom plan verify` prints a plan's depth and width, and warns on a worker row above the floor lanes, or a dependency that makes a plan deeper than two, that states no reason. The doctrine stage then makes new plans wide and their stages' checks scoped: skeleton first, one worker per independent piece, floor lanes first, whole-codebase checks in integration-verify only.

Depth 2, width 5: five code stages side by side, then the doctrine stage. `loom run -p 5` runs the widest level at once; the default of 4 runs four and queues the fifth. On 2026-12-21 the operator restaffed this plan onto codex and agy (sol and neon for the substantial pieces, terra and helium for the rest; Claude keeps fixes, review, the logic probe and the bookend stages).

## Goals

- After a fix, a gate run executes the checks that failed, and of a failed test-runner check only its failed tests where the runner names them; a check that passed is not run again in the stage attempt. This holds for any language and runner: a check no adapter recognises reruns whole, so no project is worse off than at the stage base.
- The first gate result exists minutes after the last worker returns, and no tree is checked twice.
- A faulty contract fixture is repaired without a refused filing and without a new session.
- New plans come out two levels deep unless a behaviour dependency is named, staffed on floor lanes unless a row says why, and their standard stages list checks scoped to what each stage touches.
- The plan deletes the mechanisms it replaces: the kept-pass ledger with its phases and tests, the impact gate's vouching, the three check-timing refusals and the grouping warning of `loom plan verify`. It reports lines added and deleted outside tests, and no size bar binds it (operator's decision of 2026-12-20). Estimated from the briefs and the tree at 3d7d3271f: about 5,800 lines added (4,700 to 7,250) against about 3,200 deleted (2,650 to 3,950); `integration-verify` measures the real numbers.
- Not in this plan: failed-test names for the 17 adapters that lack them, review tracked per file, concurrent checks and their ceiling, typed units, daemon-launched workers. They are plans 2 to 4 of the program. A continued check job holds acceptance criteria only; holding contract tests that passed is left to plan 2 of the program, because the code that runs contracts is owned by `gate-evidence` in this plan.

## Before this plan runs

1. `PLAN-agy-support` runs first (operator decision, 2026-12-20). It completed on 2026-12-20, so this precondition is met once the operator has installed its build. It changes files this plan also changes; rule 1 of `doc/plans/briefs/tail-and-shape/common.md` lists them. After it, this plan runs, and no other plan is ordered against it. Its code is merged at 30ecfcef1. Nine files this plan or its briefs name changed between 3d7d3271f and that commit, and each was re-read at 30ecfcef1 on 2026-12-20 against every claim made about it: `README.md`, `CLAUDE.md.template`, `loom/src/orchestrator/signals/format/agy.rs`, `loom/src/native_worker/index.rs`, `loom/src/plan_stats/record.rs`, `loom/src/plan_stats/build.rs`, `loom/src/commands/status/web/model_tests_plan_stats.rs`, `web/src/components/plan-overview/sample-record.ts` and `web/src/api/fixtures/plan-stats-snapshot.json`. No sentence a doctrine row anchors on, no signature a brief calls and no literal a brief pins moved; the one change of substance is the statistics schema version, now 2 where every archived record is version 1, so by the operator's decision of 2026-12-20 decision G-R9 reads version 1 as well.
2. Commit the plan, its briefs and the evidence it cites: `doc/plans/execution-rebuild/PLAN-tail-and-shape.md`, `doc/plans/briefs/tail-and-shape/` and `doc/evidence/execution-rebuild/`. `loom run` refuses a plan that is not committed.
3. The plan was verified with `loom plan verify --strict` only, because a plan was running when it was written. By the operator's decisions of 2026-12-20 (recorded in `doc/plans/execution-rebuild/index.md`) it is neither dry-run nor pressure-tested again after its revision.
4. After the plan merges, the operator installs the changed skills, template and hooks.

## Decisions

The settled decisions of every stage are in `doc/plans/briefs/tail-and-shape/common.md`. Every brief starts from it.

YAML is authoritative where the prose and the YAML differ.

## Execution Diagram

```mermaid
graph LR
    DFP[dispute-fast-path] --> DOC[doctrine]
    GE[gate-evidence] --> DOC
    GR[gate-results] --> DOC
    GA[gate-autorun] --> DOC
    PS[plan-shape] --> DOC
    DOC --> IV[integration-verify]
    IV --> KD[knowledge-distill]
```

`dispute-fast-path` & `gate-evidence` & `gate-results` & `gate-autorun` & `plan-shape` run concurrently, then `doctrine`, then `integration-verify`, then `knowledge-distill`.

## Environment inventory

| Need | Stages | State |
| --- | --- | --- |
| crates.io for `cargo` builds | every code stage, `integration-verify` | allowed (`sandbox.network.allowed_domains`) |
| `web/node_modules` for `markdownlint-cli2` and the web tests | `gate-results`, `doctrine`, `knowledge-distill` | provisioned (`loom.provision`, `bun install --frozen-lockfile --ignore-scripts`) |
| The repository's commit hooks (`cargo fmt`, the maintainability limits) | every stage | each stage's acceptance runs them |
| The native codex and agy lanes (`loom subagents start --provider codex` and `--provider agy`) | the six standard stages | the lane verdict reads available on the host (the Codex and agy sections of the first stage signal); confirm the first unit of each provider starts |
| Unix sockets, credentials, host daemons | none | not needed |

## Stages

### Stage: dispute-fast-path (one filing, one wait, a kept session, a fast judge for setup repairs)

**Purpose.** A dispute costs one filing and one wait, a session that waits is never replaced, and an assertion-keeping contract repair is judged on the fast slot. Four changes. A1: `loom stage dispute-contract` adds every contract a replaced file holds and prints the set it files. A2: `loom stage verdict --wait` waits for a relayed filing still on its way and reports a refused one with the reason and the complete command to run again, so the `loom request status` step between filing and waiting goes; the Stop hook refuses a turn end while the session waits for a filing, a verdict or a held completion. A3: a verdict that lets the daemon complete the stage keeps the waiting session while the completion runs, a failed or unstartable completion resumes it with the failures, and a fresh session starts only when no session waits. A4: a contract filing whose replacements keep every assertion statement goes to the `AssertionEdit` slot (sonnet at medium by default) with a one-question briefing.

**Stage Necessity Test: Q4.** The five code stages together would pass the context and time ceilings of one stage, so the change is split by territory into stages that share no file and run side by side. This stage depends on nothing and runs beside `gate-evidence`, `gate-results`, `gate-autorun` and `plan-shape`; its territory is disjoint from theirs. The doctrine stage depends on it because the dispute doctrine quotes its texts.

**Base.** The stage builds on commits 13fb62bf6 and 8da9396e8, which are in the history of the target branch: `contracts_held_by`, `undisputed_refusal` and `trial_filing_line` in `loom/src/verify/contracts/record_view.rs` (re-exported from `store.rs`), the client precheck `check_names_every_contract` in `loom/src/commands/stage/dispute_kinds.rs`, the admission call to `undisputed_refusal` in `loom/src/stage_service/dispute_admission.rs`, and the refused-filing report `latest_refused` in `loom/src/commands/stage/verdict_wait/refused_filing.rs`. Every stage worktree starts from a commit that holds them.

**A2: two commands, and a Stop hook that holds the session.** In a stage session every dispute command travels as a relay ticket that the PostToolUse hook files after the command exits (`relay/emit.rs::emit_ticket`; `commands/stage/dispute_transport.rs::send` takes the relay path whenever `LOOM_SESSION_ID` and `LOOM_SCRATCH_DIR` are set), so the command cannot wait for its own verdict. The session files, then runs `loom stage verdict <stage> --wait 540`; that wait confirms the filing reached the daemon, reports a refused filing with the complete corrected command, and prints the verdict. The dispute command records the relayed request in the verdict-wait round file (w2 calls w1's `record_filing`). The Stop hook (`loom hook idle-stop`, `commands/hook/idle_stop.rs`) acts at the stage base only on an `Executing` stage (`stop_role`), so a session on a `NeedsAdjudication` stage may end its turn and is then retired at the verdict for holding no lease. w2 adds a dispute decision: while the stage names the session and is `NeedsAdjudication`, or is `Executing` with a recorded filing in flight, the hook blocks the stop and names the wait command. It is bounded four ways, because a block limited only by heartbeat changes is a recorded fault ("The Idle-Stop Background Notice Re-Armed on Every Heartbeat", `mistakes/stage-throughput.md`): never while a wait of the session holds the verdict-wait lease, only when the heartbeat moved since the last dispute block, only when the session's child processes are quiet, and at most 20 times per session in its own `.dispute-stop` marker. The idle block, its marker and its tests do not change.

**A3: the hold keeps the waiting session.** A re-queueing verdict already resumes the waiting session for every dispute kind (`orchestrator/adjudication/apply_persist.rs::persist_verdict_result`). The hold did not: `is_verdict_held` (`orchestrator/adjudication/requeue.rs`) required no session, so `orchestrator/core/verdict_resume.rs::settle_kept_session` retired the waiting session, and a completion that failed or could not start re-queued the stage for a fresh one (`hand_back_held_stage`, from `orchestrator/core/verdict_completion.rs::start_verdict_completion` and `host_verify/verdict_complete.rs::{hand_back, give_up}`). The test `event_handler/verdict_resume_contract_tests.rs::a_held_verdict_retires_the_kept_session` pinned that. w5, w6 and w7 change it, by the seams the code gives (w5 the hold predicate, the resume and the keep decision; w6 the sweep and the pinned test; w7 the passed-completion kill, the stopped-run feedback and the texts):

- `is_verdict_held` admits a named session when the newest published dispute carries `applied.marker` (the check moves from `verdict_completion.rs::is_settled_with_session`, which pins recorded mistake (1) of "Keeping a Waiting Session Opened Three Wrong Retire and Resume Paths").
- `settle_kept_session` keeps the session at a hold that is not operator-held; escalation, an operator hold and a hold written after the probe still retire it.
- The sweep keeps a named session while `kept_session_waits`: a live `Running` stage session that holds the verdict-wait lease, or whose stage heartbeat names it and is younger than `MAX_VERDICT_WAIT_SECS` + 120 s. That covers the gap between two wait calls, since one call ends at 540 s while a completion can run longer. A session that dies, stops waiting or meets an operator hold is retired by `retire_left_session` after a confirmed kill, and the stage falls back to the stage base's sessionless hold, so a dead kept session still leaves the stage with a session or a queued one.
- `hand_back_held_stage` resumes the named session (`Stage::resume_from_verdict`, checking `held` inside the write), appends the failures to its feedback, which the wait's `resumed` report prints, and refreshes the stage heartbeat for it (through `orchestrator/monitor/heartbeat.rs::refresh_for_resume`, which the verdict-apply resume also calls), so the hung watchdog does not read the heartbeat of a 540 s wait as silence; it re-queues only a sessionless stage. A completion the daemon cannot start (`VerdictStart::Ineligible`) hands back with its reason as the failure text, so the resumed session reads why. A held completion that was cancelled or interrupted and hands back to the kept session writes one line of feedback that names the cause and tells the session to run `loom stage complete` again (`host_verify/verdict_complete.rs::apply_verdict_completion`); a sessionless stage still gets no feedback for it, as `a_cancelled_run_goes_to_a_fresh_session_without_failures` pins. A resumed session that turns out dead is the crash path's (`crash_handler.rs::crash_applicable` accepts `Executing`) and the coherence pass's.
- `Stage::complete_from_verdict` accepts a named session; `completion_handler.rs::handle_stage_completed` then ends it. At the stage base it kills only a session in `active_sessions`; w7 makes it also kill the session the stage names when the daemon tracks none (a kept session after a daemon restart).
- On the wait side (w3, with the text in w7's `held.rs`) a held stage naming the session is `Waiting`, its deadline text says the daemon runs the completion, a `Completed` stage tells the session to end its turn, and an `Executing` stage after a failed completion is `resumed`.

The verdict-wait lease and the stage agree: a held stage names a session only while that session holds the lease or its heartbeat is inside the grace, and the sweep, which runs every tick, retires it otherwise, so the two can disagree for at most one tick.

**Workers.** Seven workers, one more than the usual six, because the four decisions come to about 215 minutes of worker time by these estimates and six workers would each pass 35 minutes; the pieces that merge cheaply already did: w1 holds the contract set and the filing record (both in the dispute command's own client and the round file), w2 the filing path and the Stop hook (both consumers of w1's functions), w7 the edges of the held completion. No worker is estimated above about 32 minutes: w1 30, w2 30, w3 30, w4 30, w5 28, w6 30, w7 32. Territories are disjoint, workers never spawn subagents, and the frozen contract files are read-only for every worker. w5 and w6 split what was one 60-minute worker (A3) along the seam the code gives: w5 owns the hold predicate, the resume path and the keep decision (`orchestrator/adjudication/requeue.rs`, `orchestrator/core/verdict_resume.rs`), w6 owns the sweep that applies them (`orchestrator/core/verdict_completion.rs`) and the tests that drive it, w7 the files neither touches. w3 and w1 split what was one 45-minute worker (A2 and A3, wait side) the same way: w1 writes the record of filings and its readers, w3 the wait protocol that calls them, w7 the held-completion text.

**Order.** Start all seven as native units in one message with `loom subagents start --provider codex|agy --model <id> --effort <e>`, each with its brief's absolute path in this worktree: w1-client-records and w4-fast-slot as codex units on gpt-6.1-terra at effort high; w5-held-state and w6-held-sweep as codex units on gpt-6.2-sol at effort high; w2-filing-stop as an agy unit on gemini-helium at effort high; w3-verdict-wait and w7-held-edges as agy units on gemini-4-neon at effort medium. No count bounds a stage's running native units, so all seven run together, and the main agent waits with one background `loom subagents watch`. Before any unit starts the main agent adds the declarations that let every new file compile (the foundation below). Each worker writes the items others call first: w1 `expand_contract_ids` (about minute 5), then `record_filing` and `has_filing_in_flight` (about 12), then `check_filings` and the refusal texts (about 20); w2 `block_line` as `pub(crate)` (first); w4 `slot_for`; w5 `is_verdict_held` (first) and `kept_session_waits` (about 20); w7 `held::completion_pending` (about 10). w2 calls w1's two functions through w3's re-exports (`super::verdict_wait::record_filing`, `crate::commands::stage::has_filing_in_flight`, which w3 adds once w1's functions exist); w3 calls w1's `check_filings` and refusal texts and w7's `completion_pending`; w6 calls w5's three items; w7's two daemon tests stand on w5's `is_verdict_held`. Every pinned item is one level deep except one chain of three that matters only to the compiler: w2's two calls reach w1's functions through w3's re-exports. w1 has the functions in place by about minute 12 and w3 adds the re-exports right after its extraction, so the calls compile by about minute 15; nothing waits on a worker's finished work. If w2 returns without its two calls or w3 without its re-exports, the main agent adds them after w1 and w3 return (three lines in `dispute_transport.rs::send_via_relay`; one line in `idle_stop_dispute.rs::awaiting`; two lines in `verdict_wait.rs` and one in `commands/stage/mod.rs`). The test profile compiles only once w1 `expand_contract_ids` and `record_filing`, w3 its re-export of `record_filing` in `verdict_wait.rs` (the frozen `verdict_filing_contract_tests.rs` reaches it as `super::verdict_wait::record_filing`), w2 a `pub(crate)` `block_line` and w4 `slot_for` exist; every brief tells its worker to check with `cargo check --lib` until then. After a unit returns, check `git status --short` for edits outside its files; after w1 returns, also run `cargo test --manifest-path loom/Cargo.toml --lib verify::contracts::record_view`, `--lib commands::stage::dispute_kinds`, `--lib commands::stage::verdict_wait::filings` and `--lib cli::types_stage_disputes`; a failure in code a codex or agy unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which case the unit hands off partial work and the main agent starts the remainder as a new unit on the same lane against the partial tree (one concern per unit).

**Foundation (the main agent, before any spawn).** In `loom/src/commands/stage/verdict_wait.rs` add `mod disputes;`, `mod filings;`, `mod held;`, `mod refusals;` and `#[cfg(test)] mod filings_tests;`, and create `verdict_wait/{disputes,filings,held,refusals,filings_tests}.rs`, each holding one `//!` doc line; run `cargo check --manifest-path loom/Cargo.toml --lib --profile test`. The re-exports of `record_filing` and `has_filing_in_flight` are w3's, added when w1's functions exist.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| w1-client-records | A1 and the record side of A2: add every contract a replaced file holds, print the set, corrected command lines, `--contract` optional with a replacement; the round file's record of filings, `record_filing`, `has_filing_in_flight`, `check_filings` and the refusal texts | codex terra | loom/src/verify/contracts/record_view.rs, loom/src/verify/contracts/record_view_tests.rs, loom/src/verify/contracts/store.rs, loom/src/commands/stage/dispute_kinds.rs, loom/src/commands/stage/dispute_replacement_tests.rs, loom/src/cli/types_stage_disputes.rs, loom/src/cli/types_stage_disputes_tests.rs, loom/src/commands/stage/verdict_wait/round.rs, loom/src/commands/stage/verdict_wait/filings.rs, loom/src/commands/stage/verdict_wait/refusals.rs, loom/src/commands/stage/verdict_wait/filings_tests.rs | `expand_contract_ids`, `record_filing` and `has_filing_in_flight` signatures pinned in the brief and the stage description; written first | doc/plans/briefs/tail-and-shape/dispute-fast-path/w1-client-records.md |
| w2-filing-stop | A2: record each relayed filing, one-command next step, transport extraction; the Stop hook refuses a turn end while the session waits for a filing, a verdict or a held completion | agy helium | loom/src/commands/stage/dispute_transport.rs, loom/src/commands/stage/dispute_wording.rs, loom/src/commands/stage/dispute_next_step.rs, loom/src/commands/stage/dispute_next_step_tests.rs, loom/src/commands/stage/dispute_criteria_tests.rs, loom/src/commands/hook/idle_stop.rs, loom/src/commands/hook/idle_stop_dispute.rs, loom/src/commands/hook/idle_stop_dispute_tests.rs | calls `record_filing` and `has_filing_in_flight` from w1 (w3 re-exports them); `block_line` made `pub(crate)` first, for the frozen contract; the dispute branch lives in `dispute::dispute_block` | doc/plans/briefs/tail-and-shape/dispute-fast-path/w2-filing-stop.md |
| w3-verdict-wait | A2 and A3 wait side: the wait covers a recorded filing in flight, reports a refused one with its command, keeps waiting through a held completion, re-exports `record_filing` and `has_filing_in_flight` | agy neon (why: the wait's resume, refuse and hold order against relayed filings and a held completion is a stateful protocol whose fixture tests must be run and iterated to converge) | loom/src/commands/stage/verdict_wait.rs, loom/src/commands/stage/verdict_wait/disputes.rs, loom/src/commands/stage/verdict_wait/tests.rs, loom/src/commands/stage/mod.rs | calls `check_filings` and the refusal texts from w1 and `held::completion_pending` from w7, all pinned | doc/plans/briefs/tail-and-shape/dispute-fast-path/w3-verdict-wait.md |
| w4-fast-slot | A4: slot predicate, fast briefing, golden pin, the two adjudication_edit help strings | codex terra | loom/src/orchestrator/adjudication/slot.rs, loom/src/orchestrator/adjudication/slot_tests.rs, loom/src/orchestrator/adjudication/mod.rs, loom/src/orchestrator/adjudication/session.rs, loom/src/orchestrator/adjudication/record.rs, loom/src/orchestrator/adjudication/prompt/contract.rs, loom/src/orchestrator/adjudication/prompt/contract_fast.rs, loom/src/orchestrator/adjudication/prompt/contract_fast_tests.rs, loom/src/user_config/keys_models.rs, web/src/api/fixtures/config.json | `slot_for` (written first) and the fast briefing text pinned in the brief | doc/plans/briefs/tail-and-shape/dispute-fast-path/w4-fast-slot.md |
| w5-held-state | A3 state side: the hold predicate may name a session, a hand-back resumes the named session with a fresh heartbeat, `kept_session_waits`, the settle at a hold | codex sol (why: the invariant that a stage is never Executing with nobody working and never gets a fresh session beside a live one crosses the hold predicate, the resume path and the heartbeat, and its races are reached only through stand-in processes) | loom/src/orchestrator/adjudication/requeue.rs, loom/src/orchestrator/adjudication/verdict_hold_tests.rs, loom/src/orchestrator/core/verdict_apply.rs, loom/src/orchestrator/core/verdict_resume.rs, loom/src/orchestrator/monitor/heartbeat.rs | `is_verdict_held` (written first), `hand_back_held_stage` (signature unchanged) and `kept_session_waits` (`pub(in crate::orchestrator::core)`) pinned in the brief; adds no re-export to `adjudication/mod.rs` | doc/plans/briefs/tail-and-shape/dispute-fast-path/w5-held-state.md |
| w6-held-sweep | A3 sweep side: the sweep keeps a session that still waits and retires one that stopped, an unstartable completion resumes the session, the pinned retirement test becomes the keep test | codex sol (why: the keep-or-retire decision of the sweep races a verdict-wait call, a daemon restart and a session that died; the same cross-module invariant, proven only through stand-in processes) | loom/src/orchestrator/core/verdict_completion.rs, loom/src/orchestrator/core/verdict_completion/tests.rs, loom/src/orchestrator/core/verdict_resume_tests.rs, loom/src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs | calls `is_verdict_held`, `hand_back_held_stage` and `kept_session_waits` from w5; the test `the_sweep_retires_a_kept_session_that_died` is pinned by name | doc/plans/briefs/tail-and-shape/dispute-fast-path/w6-held-sweep.md |
| w7-held-edges | A3 edges: a passed completion completes a held stage that names a session and ends a kept session the daemon does not track, the stopped-run feedback line, the texts A3 makes false, the wait's held-completion text, the `resumed` paragraph | agy neon (why: the tests of the passed-completion kill and the stopped-run feedback build a daemon fixture around a stand-in process and a recorded dispute, a setup the brief points to but cannot spell out and that converges only by running it) | loom/src/models/stage/verdict_completion.rs, loom/src/host_verify/verdict_complete.rs, loom/src/host_verify/verdict_complete_tests.rs, loom/src/host_verify/verdict_reuse.rs, loom/src/host_verify/apply.rs, loom/src/orchestrator/adjudication/feedback.rs, loom/src/orchestrator/adjudication/feedback/completion.rs, loom/src/orchestrator/core/completion_handler.rs, loom/src/orchestrator/core/completion_retire_tests.rs, loom/src/commands/stage/verdict_wait/held.rs, loom/src/commands/stage/verdict_wait/report.rs | `held::completion_pending` pinned and written first; its tests stand on w5's `is_verdict_held` | doc/plans/briefs/tail-and-shape/dispute-fast-path/w7-held-edges.md |

**Risk checklist (`references/v2-contracts.md` Section 2).**

| Area | Applies | Covered by |
| --- | --- | --- |
| 1 Untrusted input | The recorded command line, the daemon's refusal reason and replacement content reach a terminal and a judge's prompt | `refused-filing-ends-with-its-command`; control characters stripped and byte cuts made on char boundaries by `strip_control` and `truncate_to_byte_limit`, unit-tested by w1 |
| 2 Paths and symlinks | Frozen copies are read for the slot decision; the hook reads a marker in the scratch directory | the read moves unchanged from `prompt/contract.rs::frozen_content`; the dispute marker uses `read_bounded_at` and `publish_in_dir` as the idle marker does |
| 3 Process I/O volume | No | none |
| 4 Configuration propagation | The fast path must reach the `adjudication_edit_model` setting | `fast-slot-needs-every-assertion-kept` pins the slot; `terminal/launch/prepare.rs::model_and_effort` already maps the slot to the setting |
| 5 Lifecycle | A wait called while its filing is in flight; a refusal seen across reruns; a held stage whose waiting session must survive the hold, be resumed by a failed completion, and be retired when it dies; a session ending its turn while it waits | `wait-holds-for-a-filing-in-flight`, `refused-filing-ends-with-its-command`, `held-verdict-keeps-the-waiting-session`, `failed-held-completion-resumes-the-waiting-session`, `stop-hook-holds-a-session-with-an-open-dispute`; w6's stand-in tests for death, grace and operator hold and w2's lease and cap tests, each named in the acceptance `stdout_contains` |
| 6 Reachability | New units reached from the CLI, the daemon and the hook | `wiring` on the consumer call sites of `expand_contract_ids(`, `record_filing(`, `slot_for(`, `fast::instructions(`, `kept_session_waits(`, `resume_from_verdict(` in `requeue.rs`, `dispute::dispute_block(` in `idle_stop.rs`, `decide_dispute(` and `has_filing_in_flight(` in `idle_stop_dispute.rs` |
| 7 External data | No: the inbox ledger, the freeze record, the lease and the heartbeat are loom's own | none |
| 8 Check-then-use and rule scope | The client's contract map must equal admission's; the slot and the briefing must read one predicate; the fast predicate must read the freeze the replacement was filed against; the hold's keep decision is read at apply time and again every sweep | `expand-adds-every-contract-of-a-replaced-file`, `expand-skips-a-contract-an-amendment-deleted`, `fast-slot-and-briefing-agree`, `fast-slot-needs-a-profile-and-the-filed-freeze`; `retire_left_session` re-checks `kept_session_waits` under the dispute lock; `hand_back_held_stage` checks `held` inside the stage write |

**Estimated critical path.** About 87 minutes: contract session 20 (ten contracts over five files), the seven workers side by side about 32 (the test profile builds about ten minutes in, once the pinned items exist; the longest are w7 at about 32 and w1, w2, w3, w4 and w6 at about 30), the main agent's missing calls if any 5, logic probe beside the gate 10, one review round and its fix worker 20. That is under the 90-minute target, and the stage is not split (operator decision of 2026-12-20, recorded in `doc/plans/execution-rebuild/index.md`): a separate stage for the hold would merge a daemon that keeps the session before (or after) a wait that reports retirement for that state, so each half alone breaks the invariant that a held stage never sits `Executing` with nobody working.

**Sibling plan (`PLAN-agy-support`, complete and merged; its plan file was read while it ran and is no longer in the tree).** Checked against its stage `files:` lists as read at eb75f61ec: no stage of it owns a file this stage changes. Its `agy-worker-lane` stage owns `loom/src/commands/stage/human_review_tests.rs`, which builds `DisputeKind::Contract` literals; this stage leaves that variant's fields unchanged for that reason. Its `agy-reviewer-backends` stage owns `loom/src/user_config/**` and `loom/src/fs/work_dir/config_sections/**`; this stage reads the existing `adjudication_edit_model` key through them, and after that plan has merged w4 rewrites only the `help` strings of `models.adjudication_edit_model` and `models.adjudication_edit_effort` in `loom/src/user_config/keys_models.rs` and in `web/src/api/fixtures/config.json`.

**Files beyond the core dispute files (common.md lists them in the territory).** `loom/src/commands/hook/{idle_stop,idle_stop_dispute,idle_stop_dispute_tests,idle_stop_dispute_contract_tests}.rs` and `commands/hook/mod.rs` (the A2 Stop hook), `loom/src/commands/stage/mod.rs` (one re-export), `loom/src/models/stage/verdict_completion.rs` (A3: a completion with a named session), `loom/src/host_verify/verdict_complete.rs` and `loom/src/host_verify/verdict_reuse.rs` (doc comments only), `loom/src/host_verify/apply.rs` (the `HandedBack` text), `loom/src/orchestrator/adjudication/feedback{,/completion}.rs` (the completion-failures text and its pin), `loom/src/orchestrator/monitor/heartbeat.rs` (the shared resume heartbeat refresh), `loom/src/orchestrator/core/completion_handler.rs` with `completion_retire_tests.rs` (a passed completion kills an untracked kept session), `loom/src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs` (the pinned retirement test), `loom/src/orchestrator/core/event_handler.rs` (the contract scaffold's `mod` line for `event_handler/verdict_keep_contract_tests.rs`, which sits there to reach the `pub(super)` fixtures of `event_handler/tests.rs`), `loom/src/cli/types_stage_disputes.rs` with its tests (A1: `--contract` optional with a replacement), `loom/src/user_config/keys_models.rs` and `web/src/api/fixtures/config.json` (two help strings, A4). No other stage of this plan owns any of them.

**Left for the doctrine stage.**

- `names every contract with the same cause`: `loom/src/orchestrator/signals/v2_section.rs` (and its copy in `v2_section_tests.rs`), `skills/loom-plan-writer/SKILL.md`, `skills/loom-plan-writer/references/v2-contracts.md`. True text: the agent names the contracts it disputes, and loom adds every other contract a replaced file holds and prints the set.
- The dispute wait (decision E5, text D of `doc/plans/briefs/tail-and-shape/doctrine/blocks.md`). A dispute command never returns its verdict: a relayed filing reaches the daemon only after the command exits. True text: file every dispute, each kind with its own command, then run `loom stage verdict <stage-id> --wait 540` once; it waits for the filings to reach the daemon and reports a refused one with the command to rerun, so nothing runs between filing and waiting. Sentinels: `` Then run `loom stage verdict <stage-id> --wait 540` `` in `skills/loom-orchestration/SKILL.md`; `` then run `loom stage verdict {stage_id} --wait 540` `` in `loom/src/orchestrator/signals/v2_section_review.rs`.
- `lets the daemon complete the stage without a session` and `a failing rerun starts a fresh session with the verdict`: `skills/loom-plan-writer/SKILL.md` Section 9 and `skills/loom-plan-writer/references/v2-contracts.md` (Disputes), pinned in `loom/src/orchestrator/signals/tests_doctrine_v2.rs`. True text: such a verdict lets the daemon complete the stage while the session that waited keeps waiting; a passed completion ends the session, a failing or unstartable one resumes it with the failures, and a fresh session starts only when none waits.
- Sentinel: the stage stays in NeedsAdjudication with no session (README.md, Disputes, the held completion paragraph). The paragraph stays true only in part: a failure, a cancel or an interrupt no longer re-queues a fresh session while one waits. True text: the stage stays in `NeedsAdjudication` and the waiting session stays named; a pass ends that session; a failure, a cancel, an interrupt or a completion the daemon cannot start resumes it with the failures; a kept session that dies, or holds no verdict-wait lease and has a heartbeat older than 660 seconds, is retired and the stage falls back to the sessionless hold. Doctrine brief lanes-readme, row R10.
- `An integrity dispute made only of assertion edits uses`: `README.md` (configuration table rows `models.adjudication_edit_model` and `models.adjudication_edit_effort`, and the adjudication paragraph). True text adds: and a contract dispute whose replacements keep every assertion statement. The same help strings in `loom/src/user_config/keys_models.rs` and `web/src/api/fixtures/config.json` are code: w4 rewrites them in this stage.
- `every contract the replaced files hold` in `loom/src/host_verify/wait_report.rs` (gate-evidence territory) stays true but is no longer needed: the dispute command adds those contracts itself.

**Stale knowledge for knowledge-distill** (this stage records each as a `stale-knowledge:` memory): `architecture/adjudication-lifecycle.md` "Retirement and Fresh Session Boundary"; `patterns/stage-lifecycle-and-verification.md` (the verdict-completion paragraph: "Loom retires the disputing agent, keeps the stage in NeedsAdjudication with no session"); `conventions/dispute-and-adjudication.md` ("After a filed dispute the stage agent stops"); `concerns/agent-rule-bending-hardening.md` (BLOCK-F paragraph); `mistakes/adjudication-autonomy-deadlock.md` "The Disputing Agent Was Never Retired" (its Fix names the hold retirement as current behaviour).

### Stage: gate-evidence (a failed gate prints why)

Purpose. A failed gate names its failing contracts and prints none of their output; the cause of the agy-boundary failures (fixtures created under umask 002) was already recorded in the knowledge base and the report never said so. This stage makes a failed report carry two things. First, the failing contract's own output: a bounded excerpt chosen without any knowledge of Rust (the output around the tests the runner adapter names as failed, else the end of the output), sanitized, fenced and stored in the existing `CriterionOutcome.summary`. Second, up to three recorded causes: `mistakes` entries that match the failure text on an exact symbol or path, found through loom's retrieval in the `loom check` process, within 1,500 bytes, and absent when nothing matches strongly.

**Stage Necessity Test: Q4.** The five code stages together would pass the context and time ceilings of one stage, so the change is split by territory into stages that share no file and run side by side. This stage waits for nothing (`dependencies: []`) and runs beside dispute-fast-path, gate-results, gate-autorun and plan-shape. Folded into gate-autorun it would add 17 files and three workers to a stage that already changes daemon submission, tree digests and two refusals, past what one session and 90 minutes carry. Q1, Q2 and Q3 do not apply: no stage needs this code merged first (gate-autorun stores and returns the summary text unchanged), no stage writes these files, and the doctrine stage is the only checkpoint after it.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| a-excerpt-core | failing-run excerpt, verdict field, both renderings | codex terra | loom/src/verify/contracts/failure_output.rs, loom/src/verify/contracts/failure_output_tests.rs, loom/src/verify/contracts/completion.rs, loom/src/verify/contracts/completion_judge.rs, loom/src/verify/contracts/completion_report.rs, loom/src/verify/contracts/completion_tests.rs, loom/src/verify/contracts/completion_output_tests.rs | pinned failure_excerpt, OUTPUT_LABEL, ContractVerdict::{output, failure_summary} | doc/plans/briefs/tail-and-shape/gate-evidence/a-excerpt-core.md |
| b-report-causes | session-side recorded causes, wait_report.rs extraction, control neutralizing | agy helium | loom/src/host_verify/wait_report.rs, loom/src/host_verify/wait_report/failure.rs, loom/src/host_verify/wait_report/failure_tests.rs, loom/src/host_verify/wait_report/causes.rs, loom/src/host_verify/wait_report/causes_tests.rs, loom/src/context/render.rs, loom/src/context/retrieve/capture.rs, loom/src/context/retrieve/graph.rs | pinned recorded_causes, causes_from_pack, causes_from_query, run_bounded | doc/plans/briefs/tail-and-shape/gate-evidence/b-report-causes.md |
| c-companions | check job records the output block; fingerprint ignores it | agy helium | loom/src/host_verify/child_contracts.rs, loom/src/host_verify/child_contracts_tests.rs, loom/src/host_verify/run_fingerprint.rs, loom/src/host_verify/run_fingerprint_tests.rs | pinned failure_summary and OUTPUT_LABEL | doc/plans/briefs/tail-and-shape/gate-evidence/c-companions.md |

Every row starts on a floor lane: a-excerpt-core on codex terra, b-report-causes and c-companions on agy helium. Rows a and b are cohesive pieces with every decision pinned in the brief (algorithm, constants, signatures, visibility, the pattern to copy), so the floor lanes fit; a failing test or finding in code a codex or agy unit wrote goes to a Claude fix worker (sonnet), never back to a native unit. Row c is the mechanical companion of a (a call-site swap, a three-line fingerprint cut, their tests). The main agent starts the three native units in one message: a-excerpt-core (codex, gpt-6.1-terra, effort high) and b-report-causes (agy, gemini-helium, effort high) start together, and c-companions (agy, gemini-helium, effort high) is queued with `--after codex:a-excerpt-core --after agy:b-report-causes`, so it starts when both have reported, because the test profile compiles only once the frozen contract modules of all three territories resolve. A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which case the unit hands off partial work and the main agent starts the remainder as a new unit on the same lane against the partial tree (one concern per unit).

Estimated critical path. Contract session about 15 minutes (six contracts in three modules), a-excerpt-core about 14 (six file-sized changes on terra) beside b-report-causes about 15, c-companions about 8, logic probe about 10 (the stage renders untrusted output and bounds a lookup), one review round about 12, fixes about 10, gate and completion about 8: about 80 minutes, inside the 90-minute target. No chain of three sequential workers; the two native units run in parallel.

Territory detail. The stage also owns `loom/src/host_verify/run_fingerprint.rs` with its tests (a failure fingerprint hashes the whole summary; see the risk walk), `loom/src/context/render.rs` (one visibility word: `render_pointer` becomes `pub(crate)`) and `loom/src/context/retrieve/{capture,graph}.rs` (`capture` loads the source graph for every query, and reads the working tree's state to do it, though only the source channel uses it; a knowledge-only query, which the recorded-causes lookup is, stops loading it, and `GraphLoad::empty` becomes `pub(super)`). None of these is in the territory of another stage of this plan; the stage does not edit `loom/src/verify/contracts/mod.rs`, which dispute-fast-path edits, because it declares its new module inside `completion.rs` with a path attribute and puts its frozen contract file under `loom/src/verify/contracts/completion/`; gate-autorun reads `failing_fingerprint` through `churn.rs` and `wait_report.rs` unchanged. Seam with gate-autorun: `wait_report.rs` and its new `wait_report/` directory belong to this stage. A "recorded result" marker line that gate-autorun prints comes from `wait.rs` after `report` returns, so the report's first line stays `Host job: <state>`; this stage's lookup lives inside `finished_text`, so a recorded result and a fresh one print the same report.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: command output written by the code under test, and knowledge text, reach an agent-facing report. `failure-output-is-bounded-and-inert` (1 MiB line, terminal escape, a backtick run that closes the fence, a fake `Host job:` line) and `recorded-causes-need-a-strong-mistakes-match` (a heading with a newline, a backtick and an escape; flattening to one indented line under a fixed heading).
- Filesystem paths and symlinks: no new path is opened or written. The criterion log read keeps its `refuse_unsafe` guard (moved unchanged); retrieval reads the knowledge tree through the existing snapshot code. No contract.
- Process I/O volume and scale: outputs up to 10 MiB and single lines of 1 MiB. `failure-output-is-bounded-and-inert` for the excerpt; `a-failed-or-slow-lookup-adds-nothing` for the lookup (4-second bound, 2,048-byte query).
- Configuration propagation: no setting is added; the constants are named and tested at their edge. No contract.
- Lifecycle and concurrency: the run limit counts repeated failures by fingerprint, and test output varies per run (`contract-output-does-not-change-the-failure-fingerprint`); the lookup thread outlives its deadline harmlessly (`a-failed-or-slow-lookup-adds-nothing`).
- Reachability from the entry point: the new units are reached from `run_job` (excerpt, summary) and `wait_or_request` (causes). `reachable` checks and `wiring` patterns at the consumer sites, plus the unit tests `a_failing_contract_carries_the_runs_output` and `a_failed_report_ends_with_the_recorded_causes` that the acceptance requires by name. The six contracts call the pure units; a gap in the graph's binding has no dispute route, so the orchestrator runs `loom check gate-evidence --static` once the workers return.
- External data correctness: runner output shapes. The contract and unit tests load recorded runs from loom/src/testrun/fixtures (cargo-test, go-test, pytest, jest); the retrieval pack shape is exercised by `real_retrieval_returns_a_mistakes_entry_for_an_exact_symbol` against the real `retrieve_for_stage`.
- Check-then-use and rule scope: the strong-match rule and the mistakes-category rule are each written for one form and applied to its sibling: the category is a file named `mistakes.md` or a directory named `mistakes` (both forms appear in `recorded-causes-need-a-strong-mistakes-match`), and the excerpt rules apply to a runner with no adapter (`failure-output-needs-no-adapter`).
- The behaviour the stage exists to add: `failed-contract-output-names-the-failing-test`.

Grounding behind B1 and B2 (common.md states each):

- B1 for a failing acceptance criterion: at c24e32a81 every failing acceptance summary already carries the last 20 lines of stderr and stdout (loom/src/verify/criteria/output.rs `format_criterion_result`), and the report prints the head and tail of the criterion log (`write_failure` in wait_report.rs). The stage changes the acceptance text only by neutralizing terminal controls where it is printed.
- B2 reads "each as its heading, its pointer and its Prevention and Fix lines". The lines come from the retrieved excerpt, which is match-centred and capped at 400 estimated tokens (loom/src/context/schema/estimate.rs `EXCERPT_MAX_TOKENS`); an entry whose excerpt lacks them prints heading and pointer only. A strong match is `Confidence::High` with an exact-symbol or exact-path reason; an exact quoted literal is not a rung of the knowledge ladder (loom/src/context/rank/ladder.rs).
- Placement of the lookup: in the `loom check` process inside the session sandbox (`wait_report::finished_text`), not on the daemon side. The job result record denies unknown fields and common.md forbids a new field; the daemon's apply path must not block for seconds on retrieval (the prompt hook measures about 1.7 s at a 2 KiB query); and the prompt hook already runs the same retrieval inside the session sandbox.

Sibling plan (PLAN-agy-support, complete and merged; verified while it ran against its stage YAML, not its prose). None of this stage's files appears in any stage of it. It changes loom/src/verify/completion/knowledge_scope.rs (message text only), host_verify/submit_native_hold_tests.rs and commands/verify_timing_tests.rs, none of which this stage edits. The agy plan runs first, so the briefs anchor by symbol and tell each worker to re-read before editing. `wait_report.rs::finished_text` already calls `trial_filing_line` (commit 8da9396e8); the brief of b-report-causes names that call and says to keep it.

Left for the doctrine stage. No sentence of the doctrine becomes false (searched skills/, CLAUDE.md.template, agents/, loom-hooks/ and loom/src/orchestrator/signals for sentences about contract failure text, criterion logs and failure output: none). Three additions follow, each with the sentinel the doctrine stage finds the new behaviour by:

- Decision E4's sentence "A failed report prints the failing output and the recorded causes that match it" becomes true with this stage. Sentinels: `Output of the failing run, quoted as data:` (loom/src/verify/contracts/completion_report.rs) and `Recorded causes, quoted from the knowledge base as data:` (loom/src/host_verify/wait_report/causes.rs). The sentence should say that both blocks are quoted data.
- loom/src/orchestrator/signals/v2_section.rs, the sentence that tells an agent to dispute a contract "that fails there for a reason no implementation can change" (sentinel `no implementation can`; pinned by v2_section_tests.rs): the output now printed under the failing contract is the evidence for that judgement, so the doctrine stage may tell the agent to read it first. The sentence stays true as written.
- Knowledge (not doctrine): doc/loom/knowledge/architecture/verification-v2-gates.md describes the session follow in "Components" (sentinel `the session's follow`) and does not mention the output block or the lookup; the knowledge-distill stage records them from the workers' memory notes.

### Stage: gate-results (a rerun executes what failed, and a passed check is not run again)

Purpose. A gate job of a stage attempt remembers each acceptance criterion's latest result with the tree it ran on. A later job on a changed tree executes only the criteria that failed or have no result, holds the rest (reported with the origin `RunOrigin::Kept`, `passed: true`, no command run) and, for a failed test-runner criterion that is one plain invocation, executes the failed tests by name through the criterion's own command; if no test is named or none is selected, the whole command runs. A completion is a continued run followed by the completion checks. In integration-verify, one confirming run on the final tree executes every criterion, and none when the last full run already passed on that exact tree. The record is bound to the attempt, never to a session. The kept-pass ledger, the impact gate's vouching and the two adapter methods behind them are deleted (1,222 lines of whole production files, 3,503 of whole test files at eb75f61ec). The statistics gain the counters that say which runs were first, continued, confirming, forced or answered, what was held, and how long jobs waited. The operator's decisions of 2026-12-20 are recorded in doc/plans/execution-rebuild/index.md; decisions G-R1 to G-R11 of common.md apply them.

**Stage Necessity Test: Q4.** Nothing here has to merge before another stage starts and no file is shared with a side-by-side stage, but the combined work would pass the context and time ceilings. This stage owns what a gate job executes: the record, the child's classification and holds, the narrowing rule of the adapters, the ledger and vouching deletions and the counters. It is not folded into `gate-autorun`, which owns asking (the daemon's tick, the quiet period, the answer for an unchanged tree): together they would hold twelve workers, past the six a stage keeps, and an estimate far past the 90-minute target, since `gate-autorun` is already at 100 minutes alone. The two stages share two seams only (the job file `recorded-from` and the answers that reach `record_gate_run`), pinned in common.md (G-R10). The stage depends on nothing and runs beside `dispute-fast-path`, `gate-evidence`, `gate-autorun` and `plan-shape`; `doctrine` waits for it.

Base facts (read in the tree at eb75f61ec):

- Every criterion execution ends in `host_verify/child.rs::run_configured` -> `verify/criteria/runner.rs::run_acceptance_with_config` -> `run_criterion` -> `run_with_cache`: a Check job through `child.rs::check`, a Complete or VerdictComplete job through `child_complete.rs::verify`. `host_verify/runner.rs` is the daemon's job scheduler and not part of that chain.
- `CriterionOutcome` carries the label `acceptance-<i>`, `passed`, a summary (8 KiB), a log name, a duration and an origin (`Ran`, `Cached`, `Kept`). `wait_report.rs` prints `Kept` as `(kept)`, `apply_rejection.rs` reads it, `plan_stats/gates.rs` counts it.
- Criterion logs live in the job directory, which `store/retention.rs` prunes to three per stage; files directly under `verification/<stage>/` survive. The record is such a file.
- A criterion's identity is its contract digest (`CriterionContract::digest`) and its execution digest (`ExecutionIdentity::digest`, absent for inherited confinement), both from `contract_and_execution_digests`, which gives `None` for a command the pass cache refuses and for criteria that read memory journals. The stage base is `verify/contracts/changes.rs::stage_base`, the merge base with the target branch.
- Nothing in the tree marks a stage attempt. `Stage::begin_attempt` runs at every session spawn or adoption; `loom stage reset` leaves the worktree and `verification/` alone; `git::get_or_create_worktree` reuses an existing worktree.
- Six adapters name failed tests (`failed.rs`): cargo-test, cargo-nextest, go-test, jest, pytest, vitest. `select_command` and `single_test_command` rebuild a command from a file and a name.
- `orchestrator/core/host_jobs.rs::record_gate_run` calls `history::record_ended` for each terminal Check, Complete or VerdictComplete job; `GateRun` has no class and no queue wait.
- The vouching reaches past `ImpactOutcome::vouched`: `impact_tests/runs.rs` (`Selection::{candidates, names, passed}`, `unambiguous_passes`, `Run::Passed.passed`), `scoped.rs::has_unscoped_part` and `replay.rs` carry bookkeeping only it reads, and `runs_contract_tests.rs` is a contract about it. The workers list them.
- `RECORD_MAX_BYTES` in `store.rs` is private; `results.rs` defines its own 1 MiB cap.

Where the tree contradicts the operator's decisions, and what this stage does:

1. The decisions run failed tests through `select_command`, else `single_test_command`. Both rebuild a command from a file and a name and drop the criterion's package, flags and config, and go-test and jest names carry no file. The stage adds one adapter method, `failed_only_argv`, that narrows the criterion's own argv, and implements it for the six adapters (G-R4). The deviation is recorded in `doc/plans/execution-rebuild/index.md` under "Added by the authors".
2. The decisions bind the record to a stage attempt; the tree has no attempt marker. The attempt ends where `loom stage reset`, `loom stage retry` and the creation of a new worktree call `results::forget`, and the record names its merge base, so a moved base drops it (G-R6).
3. The decisions say a continued run executes nothing but failed and unrecorded checks. A full check also runs goal-backward, the stage's contracts and test integrity, and a completion the static phase and the completion checks. `child_contracts.rs` belongs to `gate-evidence`. The record covers acceptance criteria; the other checks keep executing, as the decisions require for a completion, all scoped to the stage by construction. Holding contract tests is left for plan 2's ground questions (G-R1).
4. The decisions want the selected tests to select from the files changed since the tree they passed on. `impact_tests::run` has no base parameter and its change list starts at the merge base. The selection stays as at the stage base, which the decisions allow (G-R5).

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| r1-record | the record, the rule that classifies a job and plans its checks, the run facts file, forget at reset, retry and new worktree | codex terra | loom/src/host_verify/results.rs, loom/src/host_verify/results_tests.rs, loom/src/host_verify/results_facts.rs, loom/src/commands/stage/state.rs, loom/src/commands/stage/skip_retry.rs, loom/src/orchestrator/core/spawn_setup.rs | every signature of results.rs, pinned in the stage description | doc/plans/briefs/tail-and-shape/gate-results/r1-record.md |
| r2-rerun-names | failed_only_argv on the adapter trait and its six rules, the one-plain-invocation test, the narrowed command, delete selection_equivalent and selection_closed | codex terra | loom/src/testrun/mod.rs, loom/src/testrun/rerun.rs, loom/src/testrun/rerun_argv.rs, loom/src/testrun/rerun_tests.rs, loom/src/testrun/tests.rs, loom/src/testrun/adapters/cargo_test.rs, loom/src/testrun/adapters/cargo_nextest.rs, loom/src/testrun/adapters/go_test.rs, loom/src/testrun/adapters/jest.rs, loom/src/testrun/adapters/pytest.rs, loom/src/testrun/adapters/vitest.rs, loom/src/testrun/adapters/cargo_test/evidence.rs, loom/src/testrun/adapters/cargo_test/evidence_tests.rs, loom/src/testrun/adapters/cargo_test/closed.rs, loom/src/testrun/adapters/cargo_test/closed_tests.rs | failed_only_argv, sole_runner_invocation, narrowed_command | doc/plans/briefs/tail-and-shape/gate-results/r2-rerun-names.md |
| r3-job-wiring | replace the ledger in the host child by the record: classify, hold, run by name, store, run facts; remove the ledger's callers and its module declarations (r6 deletes its files) | codex sol (why: the check, completion and integration-verify paths share one record whose classification, hold, narrowed rerun and store order must agree with the tree-move and error rules of child.rs, and removing the ledger's callers crosses the same functions) | loom/src/host_verify/child.rs, loom/src/host_verify/child_complete.rs, loom/src/host_verify/child_progress.rs, loom/src/host_verify/child_results.rs, loom/src/host_verify/child_results_tests.rs, loom/src/host_verify/mod.rs, loom/src/host_verify/store.rs, loom/src/host_verify/tests_child_complete.rs, loom/src/host_verify/tests_child.rs, loom/src/host_verify/tests_child_reuse.rs, loom/src/host_verify/child_results_name.rs, loom/tests/host_verification_e2e.rs | results API (r1), rerun API (r2), run_checks without a slot (r4) | doc/plans/briefs/tail-and-shape/gate-results/r3-job-wiring.md |
| r4-vouch-removal | delete the impact gate's vouching: the slot, the vouched set, vouch.rs and the pass bookkeeping only it read | agy helium | loom/src/verify/completion/mod.rs, loom/src/verify/completion/complete_verification_v2.rs, loom/src/verify/completion/knowledge_contract_tests.rs, loom/src/verify/completion/vouch_slot_tests.rs, loom/src/verify/impact_tests.rs, loom/src/verify/impact_tests_tests.rs, loom/src/verify/impact_tests/reach.rs, loom/src/verify/impact_tests/reach/vouch.rs, loom/src/verify/impact_tests/reach/vouch_tests.rs, loom/src/verify/impact_tests/report.rs, loom/src/verify/impact_tests/report_tests.rs, loom/src/verify/impact_tests/runs.rs, loom/src/verify/impact_tests/runs_tests.rs, loom/src/verify/impact_tests/runs_contract_tests.rs, loom/src/verify/impact_tests/scoped.rs, loom/src/verify/impact_tests/replay.rs, loom/tests/impact_vouch_contracts.rs | run_checks(checks, sink) and run_v2(checks, target_branch, sink) without a slot | doc/plans/briefs/tail-and-shape/gate-results/r4-vouch-removal.md |
| r5-gate-counters | run facts and wait time on the history line, the new GateStats counters, the web schema and its fixtures | agy helium | loom/src/host_verify/history.rs, loom/src/host_verify/tests_history.rs, loom/src/host_verify/history_contract_tests.rs, loom/src/plan_stats/record.rs, loom/src/plan_stats/gates.rs, loom/src/plan_stats/gates_contract_tests.rs, loom/src/plan_stats/tests_gates.rs, loom/src/plan_stats/tests_files.rs, loom/src/plan_stats/publish.rs, loom/src/plan_stats/tests.rs, loom/src/global_stats/tests.rs, loom/src/commands/status/ui/tui/plan_overview_tests.rs, loom/src/commands/status/web/model_tests_plan_stats.rs, web/src/api/schema-gates.ts, web/src/api/fixtures/plan-stats-snapshot.json, web/src/components/plan-overview/sample-record.ts, web/src/components/plan-overview/gate-time.contract.test.tsx | RunFacts, load_run_facts, RunClass (r1) | doc/plans/briefs/tail-and-shape/gate-results/r5-gate-counters.md |
| r6-ledger-deletion | delete the kept-pass ledger's whole files; r3 removes the callers, the declarations and the one test of its stored pass | agy helium | loom/src/host_verify/kept.rs, loom/src/host_verify/kept/tests.rs, loom/src/host_verify/child_kept.rs, loom/src/host_verify/child_kept_tests.rs, loom/src/host_verify/store/kept.rs, loom/src/host_verify/tests_kept.rs, loom/src/host_verify/tests_kept_vouched.rs, loom/src/host_verify/kept_contract_tests.rs, loom/src/host_verify/kept_reuse_contract_tests.rs, loom/tests/kept_ledger_contracts.rs | the files of the ledger, listed in r3's brief | doc/plans/briefs/tail-and-shape/gate-results/r6-ledger-deletion.md |

Order and compile seams: before starting any unit, the main agent declares `pub(crate) mod results;` in `host_verify/mod.rs` and writes `results.rs` as one doc comment line (as plan-shape's main agent does for its modules), because `mod.rs` belongs to r3 and r1 needs the module to compile. It then starts all six as native units in one message, each with its brief's absolute path in this worktree: r1 and r2 as codex units on gpt-6.1-terra at effort high, r3 as a codex unit on gpt-6.2-sol at effort high, and r4, r5 and r6 as agy units on gemini-helium at effort high; all six start together and the main agent waits with one background `loom subagents watch`. r1's API is pinned in the stage description and in r3's and r5's briefs; r3 and r5 compile against it once r1 returns. r6 deletes the ledger's whole files at once and edits nothing else; r3 removes the ledger's callers and its module declarations first (so the crate stops naming `selection_*` and `VouchSlot`); r2 removes `selection_equivalent` and `selection_closed` last; r4 removes the `VouchSlot` parameter (r3 calls `run_checks` without it from its first step). The crate compiles once r1, r2, r3, r4 and r6 have returned (r3 calls the APIs of r1 and r2, and r2's last step deletes methods whose callers r3 and r6 remove); until then each worker checks with `cargo check --lib` after its own first step and reports. The main agent compiles once all six return, then runs `loom check gate-results --static`. A failure in code a codex or agy unit wrote goes to a loom-software-engineer fix worker, never back to a native unit. A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which case the unit hands off partial work and the main agent starts the remainder as a new unit on the same lane against the partial tree (one concern per unit).

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: test names read from a run's output reach a shell command, and a stage id reaches a path. `narrowed_command` quotes every word (`rerun_tests`: `a_narrowed_command_keeps_its_directory_and_quotes_its_words`; contract `failed-tests-rerun-by-name-in-any-language` asserts the argv); every path is built after `validate_id` (`results_tests`: `a_unsafe_stage_id_is_refused`).
- Filesystem paths and symlinks: `results.json` and `run-facts.json` are written through `store_fs` and `store::save_job_file`, which follow no symlink (`results_tests`: `a_symlinked_results_file_is_refused`).
- Process I/O volume and scale: failed names are bounded by `FAILED_TEST_CAP` (50) and the record by 1 MiB (`more_failed_tests_than_the_cap_run_whole`); the child reads the record once per job. The history line stays inside its 64 KiB cap with 256 criteria (`tests_history`, existing).
- Configuration propagation: no setting is added. `--rerun` and `--no-cache` already send `CachePolicy::Refresh`; `a-forced-run-executes-every-check` sets it and asserts the effect.
- Lifecycle and concurrency: a new session keeps the record (`held-results-survive-a-new-session`); a reset, a retry, a new worktree and a moved base drop it (`a-moved-base-or-amended-check-drops-its-result`); the record is written under the stage lock; a confirming run follows a failing one (`integration-verify-confirms-once-on-its-last-tree`).
- Reachability from the entry point: `reachable` checks from `run_job` and `tick_host_jobs`, and three `wiring` literals (`results::forget(` in `state.rs`, `skip_retry.rs` and `spawn_setup.rs`) for `forget` at reset, retry and a new worktree; contracts 1 and 4 drive `run_job`.
- External data correctness: the failed-name formats of the six adapters come from the recorded failing runs under `testrun/fixtures/<adapter>/one-fail` (`rerun_tests` read them with `fixture_support::load`; contract 3 replays them through stub executables).
- Check-then-use and rule scope: a result proved on one tree or under one definition must not stand for another: `a-continued-run-executes-only-what-failed` (a failed criterion is never held), `a-moved-base-or-amended-check-drops-its-result` (digests, base, forget), `integration-verify-confirms-once-on-its-last-tree` (a held pass never completes integration-verify). The same rule is applied to its siblings: the Check and Complete kinds, and the standard and integration-verify stage types.

Estimated critical path: contract session about 20 minutes (six contracts in one file, one shared fixture), the six workers side by side about 30 (r3 falls from about 30 to 35 to about 28 to 30 once r6, about 8 minutes, takes the ledger's file deletions and the one test edit; none of the other four is estimated above about 30, so they now hold the wave, not r3), the main agent's compile and seam fixes about 5, the logic probe about 10 (the record decides what the gate trusts), one review round about 15 and its fix worker about 10, the gate about 10: about 100 minutes, above the 90-minute target. The deletions moved to r6 because they share no file with r3's, which shortens r3 and leaves the stage where it was. The record, the job paths and the ledger's removal are one trust decision over files that compile together; split in two, either half would merge a gate that trusts what the other has not built.

Left for the doctrine stage (sentences this stage makes false; each with a sentinel for `rg -F` and its file):

- "In a version 2 plan, a `standard` stage keeps the passes of its earlier" and "so a pass the impact-selected tests do not vouch for never completes a stage on its own": README.md (Verification Model, the paragraph on `loom stage complete`).
- "the test-runner criteria whose change those tests do not vouch for; it keeps the other test passes": skills/loom-usage/SKILL.md (the bullet on `loom check` and `loom stage complete`). The sentences before it, "runs the criteria that failed or never ran, every criterion that is not a test-runner criterion", describe the ledger too.
- "runs again only what a change can affect": skills/loom-orchestration/SKILL.md (review loop; also on `gate-autorun`'s list). The new sentence: after a fix only what failed runs, a passed check is not run again in the stage, `--rerun` forces, integration-verify confirms once on its last tree (decision E4).
- The sentinels "kept-pass", "kept pass", "vouch" and "ledger" appear in no other file of skills/, CLAUDE.md.template, AGENTS.md.template, agents/, loom-hooks/ or loom/src/orchestrator/signals (searched with `rg -i` at eb75f61ec; the `ledger` hits there are hook ledgers and the ratchet-file text, which stay true).
- Text and doc comments in code owned by other stages. Each is fixed by the worker that owns the file, whose brief carries the edit; `gate-results` edits none of them and reports any other it finds: "keeps the test passes the impact-selected tests vouch for" in the `FULL_PASSED` constant of loom/src/commands/verify_timing.rs (`gate-autorun`, worker f2, which corrects the check texts); "`kept::eligible` admits only" and "`child_complete::forget_unless_eligible` drops the stored passes" in the doc comment of `run_counts` in loom/src/host_verify/verdict_reuse.rs (`dispute-fast-path`, worker w7-held-edges, which already owns that file for doc comments); "so it may read a kept outcome of a `Use` completion" in the doc comment of `covers` in loom/src/host_verify/submit_coverage.rs (`gate-autorun`, worker f3-recorded-reuse, which owns the file for this one edit).
- New surface the doctrine text may name: the report line `✓ held: passed on <head> in job <id>` and the `(kept)` mark; `loom check --rerun` runs every criterion again; a failed test-runner criterion reruns its failed tests by name through its own command and falls back to the whole command; the statistics counters of G-R9.

Stale knowledge for knowledge-distill (through `loom memory`; each heading is the one to rewrite with `replace-section`):

- doc/loom/knowledge/architecture/kept-pass-reuse.md, all four sections ("Kept Passes: Ledger", "Kept Passes: Check Jobs Record Passes", "Kept Passes: Completion Phases", "Kept Passes: Decisions Behind the Shape"): the topic is replaced by the record (its file, the run classes, the hold, the narrowing, the confirming run, what drops a result); its INDEX blurb and the tier-1 pointers follow.
- doc/loom/knowledge/architecture/verification-v2-gates.md: "Kept Passes: Ledger and Completion Phases" (whole section); "Verification v2 Gates: Order, Owners, and What Each Gate Reads" (the sentences on what a completion runs after a fix round and on the test-runner criteria the impact gate does not vouch for); "Impact-Selected Tests: Selection, Base Comparison, Observed Record" (the paragraphs "What the run vouches for" and "Runner answers for kept passes"); "Job Records and State" (the sentence that `kept.json` outlives the jobs); "Child Run" (the acceptance bullet naming `run_completion_acceptance` and the kept phases); "Gate Run History" (the line now carries the class, the wait and the per-criterion facts).
- doc/loom/knowledge/concerns/stage-throughput-followups.md, "Kept Passes: Open Work and Residual Risks"; doc/loom/knowledge/patterns/stage-lifecycle-and-verification.md, "Testing the Pass Cache, Kept Passes and Gate History"; doc/loom/knowledge/architecture/plan-lifecycle-and-fields.md, "Finished-Plan Statistics and the Plan Overview" (the gate figures paragraph names `criteria_kept`).
- mistakes/ entries that describe the ledger stay: they are history.

INVARIANTS: a held result never stands for a failure; a check executes on every tree whose digests differ from its recorded pass; nothing is held across a moved merge base, an amended criterion, a forced run or a new attempt; integration-verify completes only on a tree whose every criterion executed and passed.

### Stage: gate-autorun (the gate starts itself and answers an unchanged tree)

Purpose. The gate starts itself and never runs twice on one tree. When the last writing worker of a standard stage returns, the daemon submits the stage's gate job (decision C1): the same Check request a session would file, with no criterion selection. Whether the job executes every check or only what the record shows failed or unrun is decided inside the job by stage `gate-results`, which runs beside this stage; an integration-verify stage gets its gate job one quiet period (90 seconds) after its session starts. `loom check` and `loom stage complete` on an unchanged tree return the last ended result of the same kind and selection, pass or fail, marked `Recorded:`, and run nothing (C2); `loom check --rerun` and `--no-cache` force a run. Three timing refusals go (C3): a second full check after a review round, integration-verify's full check before a clean round, and integration-verify's reviewer-out refusal, which only sequenced it. The refusal of a check while a writing worker is out stays, with `--force`.

**Stage Necessity Test: Q4.** The code stages together would pass the context and time ceilings of one stage, so the change is split by territory into stages that share no file and run side by side. This stage owns asking: the gate's submission state machine (`host_verify/{submit*,wait,wait_state,churn}.rs`, `commands/verify*.rs`, `orchestrator/core/host_jobs.rs` and one module beside it), which no other stage of this plan touches (`gate-evidence` owns `wait_report.rs` and the contract verdicts, `dispute-fast-path` the dispute and verdict files, `gate-results` what a job executes: `host_verify/mod.rs`, `child*.rs`, `history.rs`, the record and the deletions). It depends on nothing and runs beside `dispute-fast-path`, `gate-evidence`, `gate-results` and `plan-shape`; `doctrine` waits for it. `host_verify/mod.rs`, `history.rs` and `runner*.rs` are not in its territory. Two seams with `gate-results` are pinned: a job request keeps its shape (the job reads the record and decides), and the job file `recorded-from`, which a recorded answer carries, is the literal both stages read to tell an answered job from a run (f1 pins it in a unit test, `gate-results` in its own `history.rs` tests).

Grounded facts the design rests on (read in the tree):

- The worker-out predicate is `commands/verify_timing.rs::workers_out` over `subagents/<stage>/starts.jsonl`, `lifecycle.jsonl` and each worker's transcript handback, plus `native_worker::index::stage_disposition`. A Claude subagent's stop reaches only the lifecycle journal (mistakes/stage-throughput.md, "The Idle-Stop Background Notice Re-Armed on Every Heartbeat"), so the daemon observes a return on its tick, not as an event. `loom/tests/layering_contracts.rs::only_cli_and_commands_import_commands` forbids the daemon to import `commands`, so the predicate moves to `host_verify/submit_quiet.rs` and both sides call it.
- `host_verify/digest.rs::tree_digest` hashes `git status` entries and the content of each changed path, uncommitted and untracked files included; a clean tree hashes the empty input at every commit. A tree is therefore named by HEAD and digest together, as `submit_coverage::covers` and `child.rs::JobTree::differences` already do. The child refuses a run whose tree moved (`differences` before and after; the result then carries `error`), and only results without `error` are recorded, so a recorded result always belongs to the tree it names.
- State outside the tree that changes a result: the stage's check definition, config, plan source, freeze record and amendment count (`handoff/completion/policy.rs::effective_policy_hash`), the accepted integrity events (`reviews/<stage>/integrity.json`, read by the full check's `test-integrity` outcome) the accepted impact-test failures (`reviews/<stage>/impact.json`, read by the completion child), the commit the target branch names (`fs::resolve_target_branch_from_config`, read by the completion's knowledge, unwired, duplicate and v2 checks in `verify/completion/mod.rs::run_checks_with`, and moved by every sibling merge) and the stage's memory journal (`<work_dir>/memory/<stage>.md`, read by `memory_covers_unwired`; a knowledge-distill stage's criteria read every journal, `memory_journals_grant`). Their digest, the gate inputs, is noted when a job is queued, checked again when it ends, and compared at reuse. The review gate and test integrity of a completion run in the daemon before the job is queued (`inbox_drain/complete.rs`, `gates::refusal`) and again at application (`apply.rs`), so they run on every request, recorded or not.
- A recorded answer is a new terminal job: it keeps its source's `submission_order`, so `RetryBounds::is_replay` charges and clears nothing when `apply_pending` applies it on the next tick, except for the one source applied without recording its order, a daemon check no session joined (`churn.rs::charge_check` leaves it uncharged), whose first answer is charged as the reading session's check; a recorded passing completion then completes the stage through the unchanged binding checks of `apply.rs::bind_and_complete`. Job directories are pruned to three per stage (`store/retention.rs::KEPT_JOB_DIRS`), so the record lives in `verification/<stage>/recorded-<key>.json`.
- Selection equality is exact: a recorded full check answers only a full check, a recorded `--criterion` set only the same set. The pass cache already serves a selected criterion that passed on the same tree.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| f1-gate-foundation | writer predicate, autorun decision and marker, recorded-run store and lookup (about 20 min) | codex terra | loom/src/host_verify/submit_quiet.rs, loom/src/host_verify/submit_quiet_tests.rs, loom/src/host_verify/submit_recorded.rs, loom/src/host_verify/submit_recorded_tests.rs | every signature of submit::quiet and submit::recorded, pinned in the stage description | doc/plans/briefs/tail-and-shape/gate-autorun/f1-gate-foundation.md |
| f2-timing-refusals | delete two refusals and the reviewer refusal, keep the worker refusal on the new predicate, add --rerun, correct the check texts (about 20 min) | codex terra | loom/src/commands/verify_timing.rs, loom/src/commands/verify_timing_tests.rs, loom/src/commands/verify_timing_iv_tests.rs, loom/src/commands/verify_selection.rs, loom/src/commands/verify_relay.rs, loom/src/commands/verify.rs, loom/src/host_verify/tests_child_base.rs, loom/tests/check_timing_contracts.rs, loom/tests/check_timing_rule_contracts.rs | tree_writers, workers_out | doc/plans/briefs/tail-and-shape/gate-autorun/f2-timing-refusals.md |
| f3-recorded-reuse | answer a request from the recorded run inside submit; correct one doc comment in submit_coverage.rs (about 25 min) | codex sol (why: the answer is written inside submit's stage lock and must leave the job files, the result and the current slot in an order the runner, apply_pending and the session's find_job all accept, and must charge no retry budget) | loom/src/host_verify/submit.rs, loom/src/host_verify/submit_answer_tests.rs, loom/src/host_verify/submit_coverage.rs | recorded_answer, persist_recorded_answer, note_gate_inputs | doc/plans/briefs/tail-and-shape/gate-autorun/f3-recorded-reuse.md |
| f4-autorun-tick | run the decision for each stage: the per-stage module and its tests (about 28 min) | agy neon (why: the decision runs against worker starts that arrive between ticks and against the session's own requests, and its tests need a git worktree fixture and the subagent ledgers) | loom/src/orchestrator/core/gate_autorun.rs, loom/src/orchestrator/core/gate_autorun_tests.rs | decide_autorun, settled_quiet, marker_holds, submit_if_idle, cancel_own_autorun, tree_writers, last_full_check, gate_inputs | doc/plans/briefs/tail-and-shape/gate-autorun/f4-autorun-tick.md |
| f5-recorded-line | print the Recorded line; charge the first answer to an unjoined daemon failure once (about 25 min) | agy helium | loom/src/host_verify/wait.rs, loom/src/host_verify/wait_state.rs, loom/src/host_verify/tests_wait_recorded.rs, loom/src/host_verify/churn.rs, loom/src/host_verify/churn_tests.rs | recorded_line, requested_only_by_autorun | doc/plans/briefs/tail-and-shape/gate-autorun/f5-recorded-line.md |
| f6-tick-wiring | call the decision from the tick, remember every ended job, record each answered job in the gate history once (about 20 min) | agy helium | loom/src/orchestrator/core/host_jobs.rs, loom/src/orchestrator/core/host_jobs_tests.rs | autorun_gates, remember_run, RECORDED_FROM_FILE | doc/plans/briefs/tail-and-shape/gate-autorun/f6-tick-wiring.md |

Order: before anything starts, the main agent writes two declarations into `host_verify/submit.rs` (`#[path = "submit_quiet.rs"] pub(crate) mod quiet;` and `#[path = "submit_recorded.rs"] pub(crate) mod recorded;`, the file's own pattern), one into `orchestrator/core/host_jobs.rs` (`#[path = "gate_autorun.rs"] mod gate_autorun;`) and the three empty files, because those two files belong to later workers (f3 and f6). The new modules are `crate::host_verify::submit::quiet` and `::recorded`; the files keep their names. The two in-crate contract files are `host_verify/submit/recorded_contract_tests.rs` and `host_verify/submit/autorun_contract_tests.rs`, so their derived scaffold lines land in `submit.rs` (precedent: dispute-fast-path's `event_handler/verdict_keep_contract_tests.rs`). The main agent starts all six as native units in one message with `loom subagents start`, each with its brief's absolute path in this worktree: f1 and f2 as codex units on gpt-6.1-terra at effort high, f3 as a codex unit on gpt-6.2-sol at effort high, f4 as an agy unit on gemini-4-neon at effort medium, f5 and f6 as agy units on gemini-helium at effort high; f2 and each of f3 to f6 are queued with `--after codex:f1-gate-foundation`, so they start when f1 returns, and the main agent waits with one background `loom subagents watch`. They run side by side; f4 and f6 link only together (f6 calls f4's `autorun_gates`), so the main agent compiles when both return. f1 is one codex job of about 8 file-sized changes (two modules and their tests); f2 about 7, mostly deletions. A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which case the unit hands off partial work and the main agent starts the remainder as a new unit on the same lane against the partial tree (one concern per unit). A failure in code a codex or agy unit wrote goes to a loom-software-engineer fix worker, never back to a native unit.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Check-then-use and rule scope (a result proved on one tree or under one definition, returned for another): `recorded-failure-not-returned-for-changed-tree`, `recorded-result-not-returned-after-gate-inputs-change`, `recorded-completion-not-returned-after-memory-note-or-target-move`, `forced-request-runs-despite-record`.
- Lifecycle and concurrency (a daemon job beside session requests, a worker that starts after the gate started, a repeated tick, a retried completion): `autorun-holds-while-a-writer-is-out`, `autorun-submits-once-per-quiet-point`, `autorun-never-supersedes-a-live-job`, f3's unit test `an_answered_completion_charges_no_failed_run`, f4's unit tests `the_gate_waits_the_quiet_period_after_the_last_return` (a gap between two waves starts no check) and `an_interrupted_autorun_is_submitted_again` (a daemon restart during the daemon's job), f5's `an_unjoined_daemon_check_that_fails_is_not_charged` and `the_first_answer_to_an_unjoined_daemon_failure_is_charged_once` (the failed-run budget counts only checks a session asked for or read), and f6's `an_answered_job_reaches_the_gate_history_once` (a recorded answer reaches the statistics once, as every terminal job does).
- Reachability from the entry point: `reachable` checks from `apply_check`, `tick_host_jobs`, `request_or_wait` and `wait_or_request`; `only-the-worker-refusal-remains` drives the `loom check` binary.
- The behaviour the stage exists to add: `recorded-result-returned-for-unchanged-tree`, `only-the-worker-refusal-remains`.
- Filesystem paths and symlinks: the new files (`autorun.json`, `autorun-quiet.json`, `recorded-<key>.json`, the job files `gate-inputs`, `recorded-from` and `gate-run-recorded`) are written only through `host_verify/store_fs.rs` and `store::save_job_file`, which open beneath the state root without following a symlink, after the stage id is validated. No new path primitive, so no contract.
- Process I/O volume and scale: the tick reads the tree only once per quiet point; reads of the new files are bounded (`MAX_LOG_BYTES`, 4 KiB for the marker). Untrusted input, configuration propagation and external data do not apply: no new parser, setting or foreign format; the cache policy is the existing `CachePolicy::from_env`.

Critical path: f1 about 20 minutes, then the widest of f3 to f6 about 28, the main agent's compile and seam fixes about 5, the logic probe about 10, one review round about 15 and its fixes about 10, the gate about 10: about 98 minutes, above the 90-minute target. The submission state machine, the recorded store and the tick decision are one trust decision over files that compile together; a second stage for the tick would wait for this one's whole life and lengthen the plan far more than the foundation wave costs. No worker is estimated above about 30 minutes.

Sibling plan (PLAN-agy-support, which ran first and is complete; verified against the YAML of its stage `agy-worker-lane` and its briefs w0 and w3): it widens `native_worker::index::stage_disposition` and `stage_units` to agy units and rewrites their blocker text to "native workers", edits the expected text in `commands/verify_timing_tests.rs` (the native refusal test) and `host_verify/submit_native_hold_tests.rs`, and changes `orchestrator/core/{orchestrator.rs,stage_executor.rs,inbox_drain/**}`. This stage calls `stage_disposition` and `stage_units` by name and signature only, so units of both providers count as writers; it edits none of those orchestrator files (gate_autorun is a child module of `host_jobs.rs` and reads `Orchestrator::active_sessions`, which the sibling does not change); f2 re-reads `verify_timing_tests.rs` before editing. The `Submission` consumers in `inbox_drain/check.rs` and `complete.rs` keep working: a recorded answer is `Submission::Joined`, no new variant.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F` and its file):

- "Never run a second full one" and "refuses both (exit 3;": skills/loom-orchestration/SKILL.md.
- "run `loom check` once beside the final review": skills/loom-orchestration/SKILL.md, loom/src/orchestrator/signals/v2_section_review.rs (`REVIEW_ORDER`), and its copies `BLOCK_E` in loom/src/orchestrator/signals/v2_section_tests.rs and tests_doctrine_v2.rs.
- "`loom check` is refused until a review round is clean": loom/src/orchestrator/signals/v2_section_review.rs (doc comment).
- "`loom check` ran once beside the final review" and "no `loom check` runs between the last review round": CLAUDE.md.template (Rule 4).
- "the stage's one `loom check` passed, beside the final review": loom/src/orchestrator/signals/cache.rs (`CODE_STAGE_GATE`).
- "It runs that full gate ONCE" and "`loom check` refuses a full run earlier (exit 3)": loom/src/orchestrator/signals/cache.rs (`INTEGRATION_VERIFY_OVERRIDE`).
- "or run a second full check": loom/src/orchestrator/signals/cache/blocks.rs (`ORCHESTRATOR_GATE`).
- "ONCE, beside the final review round": loom/src/orchestrator/signals/format/helpers.rs (stage end sequence).
- "refuses it once a review round is recorded": skills/loom-usage/SKILL.md.
- "run one `loom check <stage-id>` beside the final review round": skills/loom-plan-writer/references/v2-contracts.md (Token discipline, Review order).
- "runs it once on the formatted tree, beside the final review round": README.md (Verification Model).
- "The gate is one `loom check`." and "one `loom check` is the gate": README.md (the Key Capabilities bullets on cost control). Doctrine brief lanes-readme, row R12.
- "a fix round re-checks with" and "as few workers as the work allows": README.md (the orchestrator paragraph of Model Allocation). Row R11.
- "failed criteria are re-checked with `--criterion` after those fixes": loom/src/orchestrator/signals/cache.rs (`CODE_STAGE_REVIEW`, used by the standard and the integration-verify prefix), pinned in tests_doctrine_prefixes.rs. Doctrine brief gate-text, rows N13 and N14.
- "Run no `loom check` between the last review round and `loom stage complete`": loom/src/orchestrator/signals/format/helpers.rs, the second sentence of the stage end sequence. Row N5.
- "The IV orchestrator runs `loom check integration-verify`": loom/src/orchestrator/signals/cache.rs (`INTEGRATION_VERIFY_OVERRIDE`). Row N3.
- New surface the doctrine text may name: `loom check --rerun` (a full run of every criterion, as `--no-cache`), the `Recorded: nothing ran.` line, request ids starting `autorun-` on the daemon's check, the 90-second quiet period after the last worker returns before the daemon starts it, and that a failed daemon check counts against the stage's run limit only once the session reads it with `loom check` (no sentence of the doctrine becomes false through this; decision E4's text stays true).
- For knowledge-distill, through `loom memory`: doc/loom/knowledge/architecture/verification-v2-gates.md, "Check Timing Refusals in Stage Sessions", describes the deleted refusals.

### Stage: plan-shape (the plan's shape, a reason for every row above the floor and for every deep dependency)

Purpose. `loom plan verify` prints one block for the shape of the plan: how many implementation stages it has, how deep the longest chain of them runs, how wide each level is, the `loom run -p` value that runs the widest level at once (with the default it replaces), and for every dependency edge between two implementation stages the `files:` entries the two share. The block is information: it adds no warning and no error, and the JSON document does not change. The same stage makes a worker row above the floor lanes (`haiku`, `codex terra`, `codex luna`, `agy helium`) state in its Tier cell, as `(why: <reason>)`, what moved it up; a row without a reason is a structural warning, so `--strict` fails it. The last line of the block is the count of floor rows and rows above, printed when the plan has at least one worker row with a Worker name and a Tier cell. The same stage deletes `check_worker_granularity`, the warning for four or more worker rows that each own one path (decision D3), with its three tests. Decision D4 adds a reason for every dependency that makes a plan deeper than two: for each dependency of a standard stage B on a standard stage A, where A itself has a standard stage among its dependencies (directly or through stages that are not standard), B states the reason in a new optional stage key `dependency_why`, a map from the dependency's id to one sentence naming what B needs from A's finished work: behaviour its tests call, or output its text quotes. A missing or blank reason is a structural warning, so `--strict` fails it; the text names the edge and tells the author to state what B needs from A's finished work or to move the shared file or type into the first stage. A reason for an id that is not a dependency is a warning too. The shape block prints each reason beside its edge.

**Stage Necessity Test: Q4.** The five code stages together would pass the context and time ceilings of one stage, so the change is split by territory into stages that share no file and run side by side. In detail: Q1 no, no other stage needs this code merged before it starts. Q2 no, its files are disjoint from the four other code stages. Q3 no. Q4 yes, by time: the other four code stages are estimated near or above the 90-minute target, and folding about 55 minutes of serial work into any of them would push it past; its two core pieces and its wiring touch files none of them touch, so a separate worktree costs one merge. It depends on nothing and runs beside `dispute-fast-path`, `gate-evidence`, `gate-results` and `gate-autorun`. The `doctrine` stage waits for it, because the doctrine sentences about worker tiers and plan shape rest on what this stage prints.

Workers (every row starts on a floor lane and stays there: w1 and w4 are codex terra and w2 is agy helium because their briefs give the algorithm, the signatures, the exact warning text and the test list, so no decision is left open; w3 is agy helium because its edits are listed one by one and its tests have literal expected values):

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| ------ | ---- | ---- | ----------- | -------------- | ---------- |
| w1-tier-why | Tier cell: floor test, (why: ...) rule, warning, row counts, preflight call; delete the grouping warning (D3) | codex terra | loom/src/plan/schema/structural_checks/worker_table.rs, loom/src/plan/schema/structural_checks/worker_table/tier.rs (new), loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs (new), loom/src/plan/schema/validation.rs, loom/src/plan/schema/structural_checks/worker_table_tests.rs | pinned tier.rs signatures; D3 deletes check_worker_granularity and its tests | doc/plans/briefs/tail-and-shape/plan-shape/w1-tier-why.md |
| w2-shape-core | plan_shape: depth, level widths, -p value, edge file overlap, the reason of each edge (D4) | agy helium | loom/src/plan/schema/structural_checks/shape.rs (new), loom/src/plan/schema/structural_checks/shape_tests.rs (new) | pinned PlanShape types, ShapeEdge.why included; models/levels.rs (read-only) | doc/plans/briefs/tail-and-shape/plan-shape/w2-shape-core.md |
| w3-shape-wiring | report field, checks wiring, re-exports, printer with the reason beside each edge, binary tests | agy helium | loom/src/plan/schema/mod.rs, loom/src/plan_check/report.rs, loom/src/plan_check/checks.rs, loom/src/plan_check/report_tests.rs, loom/src/commands/plan/verify.rs, loom/src/commands/plan/verify/human.rs, loom/src/commands/plan/verify/shape_print.rs (new), loom/src/commands/plan/verify/shape_print_tests.rs (new), loom/src/commands/plan/verify/tests.rs, loom/tests/integration/plan_verify.rs | pinned w1, w2 and w4 signatures; frozen contract file (read-only) | doc/plans/briefs/tail-and-shape/plan-shape/w3-shape-wiring.md |
| w4-dependency-why | D4: the reason check for deep dependency edges, its call in check_file_ownership, the schema key and its tests | codex terra | loom/src/plan/schema/structural_checks/dependency_why.rs (new), loom/src/plan/schema/structural_checks/dependency_why_tests.rs (new), loom/src/plan/schema/structural_checks.rs, loom/src/plan/schema/types.rs, loom/src/fs/tests_stage_loading_round_trip.rs | pinned check_dependency_reasons signature and the two warning texts; the key is declared by the main agent before any spawn | doc/plans/briefs/tail-and-shape/plan-shape/w4-dependency-why.md |

Territories are disjoint. w1 and w4 start as codex units on gpt-6.1-terra and w2 as an agy unit on gemini-helium, all at effort high and together in one message with the brief's absolute path in this worktree; the main agent waits with one background `loom subagents watch`. Before starting any unit, the main agent adds the declarations that let all three compile: `mod tier;` and a one-line `tier.rs` for w1; `pub(super) mod shape;`, `#[cfg(test)] mod shape_tests;`, `pub(super) mod dependency_why;` and `#[cfg(test)] mod dependency_why_tests;` in `structural_checks.rs`, and four files that hold only a `//!` line each (`shape.rs`, `shape_tests.rs`, `dependency_why.rs`, `dependency_why_tests.rs`) for w2 and w4; and, for D4, the field itself in `types.rs` (`use std::collections::BTreeMap;` and `#[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub dependency_why: BTreeMap<String, String>,` with a doc comment, below `consumer_deferred`) and `dependency_why: BTreeMap::new(),` in the literal of `build_full_stage_definition` in `fs/tests_stage_loading_round_trip.rs`, the only `StageDefinition` literal in the tree that lists every field (read at eb75f61ec; every other literal ends in `..Default::default()`). w2 and w4 compile against that field, and w4 owns `types.rs` and the round-trip test file afterwards. w3 is an agy unit on gemini-helium at effort high, queued in the same message with `--after codex:w1-tier-why --after agy:w2-shape-core --after codex:w4-dependency-why`, so it starts after the three return, because it calls their pinned functions and its binary test reads w4's warning. No chain of three sequential workers; the longest chain is w1, w2 or w4, then w3. Expected worker times: w1 about 20 minutes, w2 about 23, w4 about 22, w3 about 23. A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which case the unit hands off partial work and the main agent starts the remainder as a new unit on the same lane against the partial tree (one concern per unit). A failure in code a codex or agy unit wrote goes to a loom-software-engineer fix worker, never back to a native unit.

Risk-checklist walk (references/v2-contracts.md Section 2):

- Untrusted input: a `dependency_why` sentence is plan text printed to a terminal; the printer strips control characters (`strip_control`) before it prints, and the warning texts name ids only, never the sentence. The Tier cell is plan text too. `split_why` takes an offset from an ASCII-only lowercase copy and slices the original; a Unicode lowercase would shift it on U+0130 and panic or mis-slice. Contract `tier-floor-forms-and-reasons` (it includes a cell that starts with U+0130).
- Filesystem paths and symlinks: not touched; the shape reads stage ids, dependencies and `files:` strings and never expands a glob on disk.
- Process I/O volume and scale: not touched; the work is O(stages squared) set arithmetic and O(files squared) string compares per edge, over text an operator wrote. The edge list is not capped (one line per edge); each edge cuts its shared list at five entries in the printer.
- Configuration propagation: the `-p` default shown is read from `OrchestratorConfig::default()`, the value `loom run` falls back to (`wiring` on `plan_check/checks.rs` names it; the unit test of `shape_of` passes a non-default value through `plan_shape` and asserts it comes back).
- Lifecycle and concurrency: not touched; pure computation over parsed metadata.
- Reachability from the entry point: `reachable` checks from `verify_text` for `plan_shape`, `check_worker_tiers` and `worker_tier_counts`, a `wiring` check on the printer's call site, and the binary tests in `loom/tests/integration/plan_verify.rs` that run `loom plan verify` and read the block.
- External data correctness: the Tier cells in the tests are copied from real plan tables under `doc/plans/` (sonnet, opus, opus/xhigh, haiku (effort high), codex terra, Terra, Sol, gpt-6.2-sol, lead (opus), opus (loom-senior-software-engineer), codex astra (gpt-6.2-astra, effort high)); `agy helium` comes from the sibling plan's tier words. Contract `tier-floor-forms-and-reasons`.
- Check-then-use and rule scope: the reason is asked for on exactly the edges the shape computes as second level, because both read the same notions (standard stages by `detect_stage_type`, ancestors through any stage; contract `dependency-reason-follows-the-dependencys-own-chain`); a reason for a stage that is no dependency warns (`dependency-reason-keys-are-checked`); the edge comparison must be the overlap warning's own function, not a copy (`shape-edge-files-follow-the-overlap-rule`); the floor rule applies to the first worker table of every stage's description, whatever the stage type, not only standard stages (`worker-counts-count-rows-once`); a table with no Tier column, two Tier columns or a malformed row is never read for tiers (`tier-check-needs-a-tier-column-and-a-sound-table`); depth is counted over standard stages through any stage in between (`shape-counts-standard-stages-through-bookends`); and the shape never warns (`shape-adds-no-warning`).
- The behaviour D3 removes: four single-path floor rows draw no grouping warning (`grouping-warning-is-gone`).
- The behaviour D4 adds: a deep edge without a reason draws one warning and a reason silences it (`dependency-reason-is-required-past-depth-two`); the shape check still adds no warning of its own (`shape-adds-no-warning`, whose chain of six stages now carries its reasons).
- Reachability of the key: `StageDefinition` is `deny_unknown_fields`, so a plan using `dependency_why` fails to parse on a loom without the field; the field is declared before any worker starts, and the stage record built by `loom init` does not carry it (`dependency_why_stays_in_the_plan_and_not_in_the_stage_record`).

Expected critical path: about 88 minutes (contracts 12, w1, w2 and w4 side by side about 23, w3 about 23, the static reachability check 3, one review round with its fixes 17, the final gate 10). Under the 90-minute target; the stage holds no logic-risk file, so no logic probe runs.

Notes on the sibling plan (`PLAN-agy-support`, complete and merged; read from its stage YAML while it ran, not its prose):

- `agy-worker-lane` lists `loom/src/plan/schema/**` in `files:`, but the only file under it that its worker rows name is `loom/src/plan/schema/validation/preflight_stage.rs` (row w0-seams, the knowledge-stage warning), and `loom/src/models/stage/implementers.rs` gains `Implementer::Agy`. This stage edits `structural_checks.rs`, `structural_checks/**`, `validation.rs` and `mod.rs` of that tree and none of those files. The briefs anchor by symbol anyway and tell each worker to read the range again.
- `agy-lane-guidance` adds the tier words `agy helium` and `agy neon` to the plan-writer skill and the worker tables it teaches. The worker-table parser never read the Tier cell, so the sibling plan changes nothing it depends on. D2's floor list names `agy helium` as a literal word; no import of `Implementer` or any agy type is involved, so the schema keeps no dependency on the agy lane.
- After this plan the tables in the sibling plan's own stage descriptions (rows such as `sonnet` and `haiku (effort high)`) draw the new warning when someone verifies that plan with `--strict`. The plan is in progress and its verification is behind it; no file is changed for that.
- `types.rs`, where the new `dependency_why` field lives, falls under the glob `loom/src/plan/schema/**` that `agy-worker-lane` lists in `files:`; no worker row of that plan names `types.rs`, and the tier words it adds do not touch `StageDefinition` (read at eb75f61ec). `loom/src/fs/tests_stage_loading_round_trip.rs` is in no stage of that plan. The briefs anchor by symbol and tell each worker to read the range again.
- This plan runs after the sibling plan is done, so `worker_table.rs` and `validation.rs` are read at their merged state; the base the stage sees is the committed tree, and the briefs name `worker_claims`, `table_claims`, `validate_structural_preflight` and `soft_checks` by symbol.

Left for the doctrine stage (sentences this change makes false or incomplete; each is found with `rg -F` on its sentinel; the doctrine stage rewrites them and no worker of this stage edits them):

- `skills/loom-plan-writer/SKILL.md`, Section 4, sentinel `Tier every row downward.` (the paragraph says a row moves up only when "the plan prose names the decision the brief cannot settle"): the reason for a row above the floor now goes in the Tier cell as `(why: <reason>)`, the floor is `haiku`, `codex terra`, `codex luna` and `agy helium`, and `loom plan verify` warns on a row without a reason.
- `skills/loom-plan-writer/SKILL.md`, pre-STOP list, sentinel `Every row starts at haiku or codex terra and states what moved it up`: the statement lives in the Tier cell and the checker reads it.
- `skills/loom-plan-writer/SKILL.md`, Section 5, sentinel `treats every remaining string as a path` (the paragraph that begins "A Files owned cell holds paths only"): add that the Tier column is read too, and that the verify output prints the floor and above counts.
- `skills/loom-plan-writer/SKILL.md`, same paragraph, sentinel `and when four or more rows each own exactly one path (group them)`: the warning behind it (`check_worker_granularity` in `worker_table.rs`, message text "group small tasks into one subagent: every spawn pays the boot cost") contradicts the E2 doctrine "one worker per independent piece". This stage deletes the check (decision D3); the doctrine stage deletes the sentence, and the Section 4 sentence that says one companion row keeps a table clear of the warning (row P25 of the plan-writer brief).
- `skills/loom-plan-writer/references/authoring-detail.md`, sentinels `| W1     | Auth     | sonnet |` and `| L1     | Export pipeline | lead (opus) |`: the example tables name rows above the floor with no reason, so a plan copied from them warns under `--strict`.
- `skills/loom-plan-writer/references/parallelization.md`, sentinels `| Coordinator A | REST | lead (sonnet) |` and `| A4 | REST tests | sonnet |`: the same.
- `README.md`, the `loom plan verify` paragraph, sentinel `a claim outside the stage's declared`: add the plan-shape block, the Tier-reason warning and the dependency-reason warning (D4).
- `skills/loom-plan-writer/SKILL.md`, Section 5, the paragraph the doctrine stage writes for decision E1 ("A stage depends on another implementation stage only when it needs that stage's finished work: behaviour its own tests call, or output its own text quotes."): what the stage needs is stated in the dependent stage's YAML under `dependency_why`, a map from the dependency's id to one sentence naming what the dependent stage needs from the dependency's finished work (behaviour its tests call, or output its text quotes), for every edge whose dependency itself depends on an implementation stage; `loom plan verify` warns on a missing or blank reason and on a key that is no dependency, and `--strict` fails it; the remedies are to state what the stage needs or to move the shared file or type into the first stage. The same key joins the example stage in `skills/loom-plan-writer/references/plan-template.md` (row V24 of the signal-blocks brief), the sequential-stages example in `references/authoring-detail.md` (row P30 of the plan-writer brief) and the Stage Fields table of `README.md` (row R15 of the lanes-readme brief).
- Knowledge, for the knowledge-distill stage (not doctrine): `architecture/plan-lifecycle-and-fields.md` section "What `loom plan verify` Rejects Before a Stage Runs" and `conventions/plan-yaml-and-hooks.md` (the worker-table path rule and the stage keys) gain the shape block, the Tier rule and the `dependency_why` key.

### Stage: doctrine (the text that says what the tail and the shape now are)

Purpose. Rewrite every sentence of doctrine that the five code stages make false, and add the plan-shape, worker, lane, acceptance and review doctrine of decisions E1 to E7 of doc/plans/briefs/tail-and-shape/common.md. The gate starts itself; after a fix only the checks that failed run again, a passed check is not run again in the stage attempt, `loom check --rerun` runs every check and integration-verify confirms once on its last tree; one `loom stage verdict --wait` after the filings reports a refused filing with the command to rerun and prints the verdict; a plan is shaped for the shortest critical path with a skeleton stage, a reason for each deep dependency and a stage per checkout fight; every independent piece gets a worker; the floor lanes are `haiku`, `codex luna` (mechanical work only), `codex terra` and `agy helium`, each provider has a ladder, and a row above the floor states why; a standard stage lists acceptance scoped to what it touches, with examples in four ecosystems, and unscoped gates belong to integration-verify; the first review round starts beside the logic probe. It also sets the byte ceilings that pin doctrine text to the sizes the new text measures. Sentences about the kept-pass ledger and the impact gate's vouching, which `gate-results` deletes, are rewritten too.

**Stage Necessity Test: Q1 and Q2.** Rule 2 of common.md makes this stage the only owner of doctrine text: the template, the skills, the agents, the preamble, the text constants under loom/src/orchestrator/signals and the tests that pin them. Q1 (a merge-order dependency) forces the five edges, and the edges are text edges, not test edges: no test of this stage calls the code stages' behaviour. The text names behaviour and spellings that exist only once they have merged: the daemon starting the gate when the last worker returns (`gate-autorun`), `loom check --rerun` and the recorded report (`gate-autorun`), a continued run that executes only what failed, failed tests by name, held results and the confirming run (`gate-results`), the failing output and recorded causes in a failed report (`gate-evidence`), a verdict wait that covers the filings, a held completion that keeps the waiting session, and `dispute-contract` naming the contracts of each replaced file (`dispute-fast-path`), and `loom plan verify` printing the plan's shape, warning on a row above the floor without `(why: <reason>)` and warning on a missing `dependency_why` reason (`plan-shape`). Workers confirm each spelling against the help text of the worktree's own build (`cargo run --quiet --manifest-path loom/Cargo.toml -- <subcommand> --help`); the installed `loom` predates this plan and lacks `--rerun`. Q2 (file overlap) keeps the work in one stage: the shared blocks (BLOCK-B, BLOCK-E, BLOCK-F and the gate paragraph) sit on several surfaces, and two stages cannot own one block. Q4 does not force a split: the briefs carry the replacement text, so no worker reads past its own files.

**Stub exception (decision E1).** A skeleton stage is the one place where a body may be a stub, so rule 2 of `CLAUDE.md.template` (NO PLACEHOLDERS) gains one sentence naming that exception (text T7 of the skill-template brief), and the plan-writer skill carries it in the shape rule: the stub fails loudly when called and names the stage that replaces it, and the plan's integration-verify lists a check that none remains. The template's measured size grows by that sentence, so the ceilings worker measures it in.

Workers. Territories are disjoint. Wave 1 runs the first five rows together; the ceilings row runs after them because its numbers are the measured sizes of what they wrote. No worker is estimated above about 30 minutes (decision E2); the stage holds six. The main agent starts wave 1 as five native units in one message, each with its brief's absolute path in this worktree: plan-writer, skill-template and lanes-readme as agy units on gemini-helium at effort high, signal-blocks as a codex unit on gpt-6.1-terra at effort high and gate-text as a codex unit on gpt-6.2-sol at effort high; it queues ceilings as a codex unit on gpt-6.1-terra at effort high with `--after` on all five (`--after agy:plan-writer --after agy:skill-template --after codex:signal-blocks --after codex:gate-text --after agy:lanes-readme`), and waits with one background `loom subagents watch`. A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which case the unit hands off partial work and the main agent starts the remainder as a new unit on the same lane against the partial tree (one concern per unit). A failure in code a codex or agy unit wrote goes to a loom-software-engineer fix worker, never back to a native unit.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| plan-writer | Plan-writer skill and references: shape rule with the dependency reason and the checkout rule, worker rule, floor lanes and ladders, acceptance scoping, gate and dispute text (E1, E2, E3, E4, E5, E6; about 30 min) | agy helium | skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/authoring-detail.md, skills/loom-plan-writer/references/stage-sizing.md, skills/loom-plan-writer/references/parallelization.md, skills/loom-plan-writer/references/codex-implementers.md, skills/loom-plan-writer/references/grounding-protocols.md, skills/loom-plan-writer/references/verification-rules.md | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/plan-writer.md |
| skill-template | Template and orchestration skill: worker rule, floor lanes and native ladder, gate paragraph, completion sentence, review order, probe beside the review, dispute step; their pin tests (E2 to E5, E7; about 30 min) | agy helium | CLAUDE.md.template, skills/loom-orchestration/SKILL.md, skills/loom-orchestration/references/logic-probe.md, skills/loom-usage/SKILL.md, skills/loom-code-review/SKILL.md, agents/loom-lead-engineer.md, loom/src/orchestrator/signals/tests_doctrine_blocks.rs, loom/src/orchestrator/signals/tests_guidance_manifest.rs | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/skill-template.md |
| signal-blocks | Review-order, probe and exit blocks of the v2 signal and the stable prefixes; the plan-template, bookend and v2-contracts references; their pin tests (E4, E5, E7; about 28 min) | codex terra | loom/src/orchestrator/signals/helpers.rs, loom/src/orchestrator/signals/v2_section_review.rs, loom/src/orchestrator/signals/v2_section.rs, loom/src/orchestrator/signals/tests_doctrine_v2.rs, loom/src/orchestrator/signals/v2_section_tests.rs, loom/src/orchestrator/signals/verdict_doctrine_contract_tests.rs, skills/loom-plan-writer/references/plan-template.md, skills/loom-plan-writer/references/bookend-stages.md, skills/loom-plan-writer/references/v2-contracts.md | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/signal-blocks.md |
| gate-text | Gate text of the stable prefixes, the stage end sequence, the review dimension line and the failed-completion guidance; their pin tests (E4, E5, E7; about 30 min) | codex sol (why: the prefix and commit-timing pin tests are reworded against assertions the worker reads, and each needle stays an open decision until its failing test names it) | loom/src/orchestrator/signals/cache.rs, loom/src/orchestrator/signals/cache/blocks.rs, loom/src/orchestrator/signals/format/helpers.rs, loom/src/orchestrator/signals/tests_doctrine_gate.rs, loom/src/orchestrator/signals/tests_doctrine_prefixes.rs, loom/src/orchestrator/signals/tests_commit_timing.rs, loom/src/verify/completion/guidance.rs, loom/src/verify/completion/guidance_tests.rs | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/gate-text.md |
| lanes-readme | Codex and agy section lane wording and the golden pins; README gate, completion, dispute, probe and lane text (E3, E4, E5, E7; about 30 min) | agy helium | README.md, loom/src/orchestrator/signals/format/codex.rs, loom/src/orchestrator/signals/format/codex_native.rs, loom/src/orchestrator/signals/format/native_doctrine.rs, loom/src/orchestrator/signals/format/agy.rs, loom/src/orchestrator/signals/format/codex_golden_tests.rs, loom/src/orchestrator/signals/format/fixtures/**, loom/src/orchestrator/signals/agy_lane_contract_tests.rs, loom/src/orchestrator/signals/tests_cache.rs, loom/src/models/stage/defaults.rs | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/lanes-readme.md |
| ceilings | Byte ceilings set to the measured sizes (runs after the five above; about 12 min) | codex terra | loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs, loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs | common.md | doc/plans/briefs/tail-and-shape/doctrine/ceilings.md |

Every row except gate-text starts on a native floor lane (codex terra or agy helium). The gate-text row is codex sol, above the floor for the reason in its Tier cell.

Contract risk walk (references/v2-contracts.md Section 2). The stage edits text and test constants; it spawns no process, parses no untrusted input and opens no path at run time.

| Risk area | Applies | Covered by |
| --- | --- | --- |
| 1 Untrusted input | No: no value from a user or a file is parsed | none needed |
| 2 Filesystem paths and symlinks | No: the tests read files compiled in with include_str! | none needed |
| 3 Process I/O volume and scale | No: no process is spawned | none needed |
| 4 Configuration propagation | Yes: the byte ceilings must hold the measured size, not a default | the existing tests_size.rs, delegation and exit contracts, which the ceilings worker sets and the gate runs; no new contract, because a test that sets the ceiling cannot tell a stale one from a measured one |
| 5 Lifecycle and concurrency | No: stateless text | none needed |
| 6 Reachability from the entry point | Yes: the text must reach the agent through the real generators | contracts gate-doctrine-agrees-on-every-surface and dispute-doctrine-waits-once-for-filing-and-verdict drive generate_stable_prefix, the integration-verify prefix and append_v2_section; five wiring entries name the consumer text |
| 7 External data correctness | Yes: command spellings (`--rerun`, `--replacement`, `loom run -p`) belong to the merged CLI | tests_doctrine_commands.rs resolves every subcommand path; flag spellings have no machine check, so each worker reads `--help` and the reviewer re-checks; contract contract-replacement-lists-no-ids pins the replacement spelling |
| 8 Check-then-use and rule scope | Yes: one rule is written on several sites (BLOCK-B, BLOCK-E, BLOCK-F, the floor words and ladders, the gate paragraph, the acceptance scoping, the probe placement) | contracts plan-writer-states-shape-and-worker-rules, delegation-surfaces-state-one-worker-per-piece, floor-lanes-name-luna-and-helium-with-a-stated-reason, gate-doctrine-agrees-on-every-surface, dispute-doctrine-waits-once-for-filing-and-verdict, acceptance-doctrine-scopes-standard-stages-and-gives-three-ecosystems and logic-probe-runs-beside-the-first-review-round assert the new text is on every surface and the retired text on none |

Estimated critical path: about 92 minutes, above the 90-minute target. Wave 1 about 30 minutes (five workers side by side, none above about 30), ceilings about 12, the logic probe and one review round about 20, one fix round about 10, the gate and completion about 20. The stage is not split further: the ceilings measure the sum of the wave and the shared blocks must agree across its workers.

Notes on the sibling plan. PLAN-agy-support ran before this plan, is complete and merged, and its stage agy-lane-guidance edits the same files. This stage's briefs were written against that stage's YAML and its briefs w2 and w3, not against the tree: each edit is anchored by a sentinel phrase and its worker reads the range again, because the sibling's text (the agy tier words in the template row, Rule 7 and the plan-writer skill, the new references/agy-implementers.md, "no lane is first or default", the raised byte ceilings, the Codex section golden renderings) merges first. The stage keeps every agy sentence, edits the neighbouring luna and floor sentences only, resets the ceilings from the measured sizes, and regenerates the sibling's four golden fixtures under loom/src/orchestrator/signals/format/fixtures/ and updates its digest contract only where the Codex-section sentences it changes appear, and leaves the sibling's other pin tests (agy_doctrine_contract_tests.rs, and agy_lane_contract_tests.rs apart from those digests) as they are. After the sibling merges, the Codex section sits in format/codex.rs, format/codex_native.rs and format/native_doctrine.rs; the lanes-readme brief names each sentence by sentinel, so its worker edits it where it is. These paths come from the sibling's stage YAML and briefs, not from the tree this plan was written against; each worker finds each sentence with `rg -nF` in its own worktree, which holds the merged sibling at the stage base, and edits it where it finds it.

Install. The changed assets (the template, the skills, the agents and the signal text compiled into the binary) take effect for later runs only after the operator installs them once this plan has merged. The binary that runs this plan predates them, so this stage's own signal still describes the old gate; the stage installs nothing.

### integration-verify

**Stage type: bookend.** It runs after `doctrine` on the merged tree. Its acceptance is the repository's full gate: every Rust test target, the doc tests, clippy with warnings as errors, the formatter and the docs build. Under the gate rule this is where the whole-codebase checks belong; the installed `loom` that runs this plan predates the rule, so it runs them as the stage base does. The stage's session and the gate run the installed `loom`, so they cannot show these changes. The acceptance proves each stage's change through a test it names in the full suite's `stdout_contains`, or through `cargo run` of the worktree's own binary; the stage reads no log of its own run for them:

- `gate-autorun`: `check --help` lists `--rerun`; the tests `a_recorded_answer_prints_the_recorded_line_after_the_report` (a check on an unchanged tree prints `Recorded: nothing ran.`), `a_full_check_on_an_unchanged_tree_is_answered_without_a_run` and `a_returned_writer_gets_one_full_check` (the daemon's gate job carries a request id starting `autorun-`) pass.
- `gate-evidence`: the tests `a_failing_contract_carries_the_runs_output` (the report carries `Output of the failing run, quoted as data:` and the excerpt under it) and `a_failed_report_ends_with_the_recorded_causes` pass.
- `gate-results`: the contract tests `a_continued_run_executes_only_what_failed` (a job after an edit executes the failed criterion only and reports the others as held), `held_results_survive_a_new_session`, `failed_tests_rerun_by_name_in_any_language` (the criterion's own command, narrowed to the failed test, for a Python, a Go and a Rust runner), `integration_verify_confirms_once_on_its_last_tree`, `a_moved_base_or_amended_check_drops_its_result` and `a_forced_run_executes_every_check`, and the tests `a_continued_run_holds_a_pass_and_runs_a_failure`, `nextest_strips_the_binary_id` and `an_answered_job_counts_as_answered` pass; the full suite and the web test of the gate statistics pass with no `KeptPasses`, `VouchSlot`, `selection_equivalent` or `selection_closed` left in `loom/src`, `web/src` or `loom/tests`, and no `criteria_kept` in `web/src`; in `loom/src` that name remains only as the key `GateStats` reads from a record written before this plan, and in the test of that reader (the operator's decision of 2026-12-20 to keep archived statistics readable).
- `dispute-fast-path`: `stage verdict --help` lists `--wait`; the tests `a_filing_naming_one_contract_files_every_contract_of_the_replaced_file`, `a_failed_held_completion_resumes_the_session` and `the_sweep_retires_a_kept_session_that_died` pass.
- `plan-shape`: the binary tests `test_verify_prints_the_plan_shape`, `test_tier_above_the_floor_needs_a_reason` and `test_dependency_reason_is_required_past_depth_two` run `loom plan verify` through the built binary on a fixture plan, check its shape block (the reason of an edge printed beside it), the Tier-reason warning and the dependency-reason warning, and `plan_shape_contracts` passes, including the contract that four single-path rows draw no grouping warning.
- `doctrine`: no acceptance entry checks it beyond the doctrine contracts and pin tests in the full suite (eight contracts in `tail_shape_doctrine_contract_tests.rs`: the shape, worker, lane and ladder text, the gate rule, the dispute wait, the contract replacement, the scoped acceptance with examples in four ecosystems, and the probe beside the first review round). The doctrine-against-code reviewer reads every command, flag, key and message the template, the skills and the signals name against the worktree's build (`cargo run --quiet --manifest-path loom/Cargo.toml -- <subcommand> --help`), including `check --rerun` and the `dependency_why` key.
- The `wiring` entries repeat four of the stages' own wiring checks on the merged tree.
- The plan reports lines added and deleted outside tests. The report is a step of the stage's session and no acceptance entry: it states two numbers and has no pass or fail, since no size bar binds the plan. The stage's session measures it from the worktree root with the command its description gives (`git diff --numstat` from the first parent of the earliest merge of one of the five code stages, over `loom/src`, split by the test-path rule of `loom/tests/maintainability/scanner.rs`), records both numbers with `loom memory` and states them in its final message.

Reviewers run in parallel: concurrency (the autorun tick against session requests, the record of results under the stage lock against a session's check and the daemon's job, the kept session against the sweep), security (the failure excerpt and the recorded causes as untrusted text in an agent-facing report; `results.json` and `run-facts.json` under `verification/<stage>/`, no symlink followed; the narrowed command built from recorded test names), and doctrine against code. The gate-results reviewer also walks a one-line fix through a single-package project in another language (a Python service with pytest, a Go module) and states what reruns.

### knowledge-distill

**Stage type: bookend.** It curates the stage memories into `doc/loom/knowledge/`, applying every `stale-knowledge:` memory first. The code stages named these sections as made stale: `architecture/adjudication-lifecycle.md` ("Retirement and Fresh Session Boundary", "The waiting session is kept"), `patterns/stage-lifecycle-and-verification.md` (the verdict-completion paragraph), `conventions/dispute-and-adjudication.md` ("After a filed dispute the stage agent stops"), `concerns/agent-rule-bending-hardening.md` (the BLOCK-F paragraph), `mistakes/adjudication-autonomy-deadlock.md` ("The Disputing Agent Was Never Retired", its current-state pointer only), `architecture/verification-v2-gates.md` ("Check Timing Refusals in Stage Sessions" and "Components"), `architecture/plan-lifecycle-and-fields.md` ("What `loom plan verify` Rejects Before a Stage Runs"), `conventions/plan-yaml-and-hooks.md` (the worker-table rule), `patterns/cli-process-and-conventions.md` ("Stage Necessity Test"), `patterns/doctrine-cross-surface.md` (the block table of "Doctrine Block Cross-Surface Pinning"; that section states no byte figure and names the ceiling constants of `tests_size.rs`, which stays true), `entry-points.md` (the verdict wait line), `architecture/kept-pass-reuse.md` (the whole topic, replaced by the record of results), the kept-pass and vouching sections of `architecture/verification-v2-gates.md`, `concerns/stage-throughput-followups.md` ("Kept Passes: Open Work and Residual Risks"), `patterns/stage-lifecycle-and-verification.md` ("Testing the Pass Cache, Kept Passes and Gate History") and `architecture/plan-lifecycle-and-fields.md` (the gate figures and the `dependency_why` key). It records the stage of 2026-12-20 described in common.md as a mistake entry. It checks `README.md` against the merged binary where the fragments named stale lines: the Verification Model paragraph on `loom check`, the dispute and verdict-wait text, the `models.adjudication_edit_model` rows, and the `loom plan verify` paragraph.

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read:
        ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains:
        [
          "crates.io",
          "index.crates.io",
          "static.crates.io",
          "registry.npmjs.org",
        ]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: dispute-fast-path
      name: "Disputes: one filing, one wait, a kept session, a fast judge for setup repairs"
      summary: "A contract dispute adds every contract a replaced file holds, the verdict wait covers a filing on its way and a held completion, the session that waits is kept until the daemon's completion decides the stage, and a contract repair that keeps every assertion is judged on the fast adjudicator slot."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        BASE. This stage builds on commits 13fb62bf6 and 8da9396e8, which are in the history
        of the target branch: contracts_held_by, undisputed_refusal and trial_filing_line in
        record_view.rs (re-exported from store.rs), the client precheck check_names_every_contract,
        the admission call to undisputed_refusal, and the refused-filing report latest_refused.

        Shorten the dispute round trip and keep the session that waits. Read the plan's
        section for this stage and doc/plans/briefs/tail-and-shape/common.md (decisions A1 to
        A4) before starting.
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        WHAT CHANGES
        - A1: loom stage dispute-contract adds to its --contract set every current contract
          a --replacement file holds (freeze record file map plus the stage's contracts,
          the map stage_service/dispute_admission.rs reads), prints the set and the files
          to stderr, and drops the client precheck that refused such a filing. --contract
          becomes optional when at least one --replacement is given (cli/types_stage_disputes.rs:
          required_unless_present = "replacement"); with none named the command files the
          expanded set, and refuses before sending when that set is empty. Admission is
          unchanged. A ticket-size refusal and a replacement-inside-the-worktree refusal end
          with the complete corrected command line.
        - A2: two commands stay: the filing, then loom stage verdict <stage> --wait 540. A
          relayed filing is recorded in $LOOM_SCRATCH_DIR/verdict-wait-round.json; the wait
          waits for a recorded filing in flight, reports a refused one with its reason and its
          command as the last line, and never prints resumed while a filing is in flight. The
          printed next step after a relayed filing drops the loom request status step. The
          Stop hook (loom hook idle-stop) refuses a turn end while the stage names the session
          and is NeedsAdjudication, or is Executing with a recorded filing in flight, naming
          the wait command; never while a wait holds the verdict-wait lease, only while the
          session's child processes are quiet, once per heartbeat, at most 20 times per session.
        - A3: a verdict that lets the daemon complete the stage keeps the waiting session:
          the stage stays NeedsAdjudication naming it while the completion runs; the sweep
          keeps it while it holds the lease or its heartbeat is younger than
          MAX_VERDICT_WAIT_SECS + 120 s, and retires it after a confirmed kill otherwise; a
          passed completion completes the stage and the completion handler ends the session,
          tracked by the daemon or not; a failed or unstartable completion resumes it with
          the failures in its feedback (for an unstartable one, the reason; for a
          cancelled or interrupted one, one line naming that cause and telling the
          session to run loom stage complete again) and a fresh heartbeat; a fresh session starts only when the stage names none. Escalation and
          an operator hold retire the session as at the stage base.
        - A4: a dispute-contract filing whose every replacement has a language profile,
          names the frozen sha256 it was filed against, and loses no assertion statement
          (verify::integrity::lost_statements empty) is judged on AdjudicationSlot::AssertionEdit
          with a one-question briefing. Every other filing keeps the stage base's slot and briefing.
          The trial receipt stays required.

        PUBLIC SURFACE (the contract session writes against these; all crate-internal):
        - crate::verify::contracts::store::expand_contract_ids(record: Option<&FreezeRecord>,
          contracts: &[ContractSpec], named: &[String], files: &[&str]) -> Vec<String>,
          pub(crate), re-exported from the private module record_view. Returns named in its
          order, then every other contract of the stage's current contracts list whose file
          (store::contract_files: the record's file for the id, else the spec's normalized
          file) is one of files, in contract id order, each once. A contract the freeze record
          holds but the stage no longer lists is never added. FreezeRecord { version,
          stage_id, session_id, frozen_at, base, files: Vec<FrozenFile { path, sha256 }>,
          contracts: Vec<FrozenContract> } and FrozenContract { id, adapter, outcome,
          exit_code, file, cwd, test } are pub in verify/contracts/store.rs;
          record_view_tests.rs shows how a test builds them.
        - In module commands::stage (a test module declared there reaches these as
          super::verdict_wait::...): record_filing(scratch_dir: &Path, stage_id: &str,
          session_id: &str, request_id: &str, command_line: &str) -> anyhow::Result<()>;
          run_wait(request: &WaitRequest<'_>, now: &mut dyn FnMut() -> Instant,
          sleep: &mut dyn FnMut(Duration)) -> Result<WaitOutcome>; WaitRequest { work_dir,
          scratch_dir, stage_id, session_id, timeout }; WaitOutcome::{Resumed, Pending, Busy,
          Retired, Refused}(String). A recorded filing whose request status
          (crate::fs::inbox::request_status) is RelayedAwaitingDaemon or Applying is in flight;
          while one is, run_wait returns Pending at its deadline, never Refused and never
          Resumed. A recorded filing the ledger shows Refused (crate::fs::inbox::append_ledger
          with LedgerRecord { id, kind, state, outcome: Some(LedgerOutcome::Refused), reason,
          at }) on an Executing stage with no open dispute gives Refused whose text holds the
          reason and whose last line is the recorded command line exactly; a later call no
          longer names it. Inbox entries are written with crate::fs::inbox::write_entry;
          commands/stage/verdict_wait_contract_tests.rs shows the stage, session and scratch
          fixture.
        - crate::orchestrator::adjudication::slot::slot_for(work_dir: &Path,
          request: &DisputeRequest) -> AdjudicationSlot, pub(crate) module slot. AssertionEdit
          exactly when the request is DisputeKind::Contract with at least one replacement and,
          for every replacement: crate::testrun::languages::for_path(file) is Some, the freeze
          record (crate::verify::contracts::store::load_freeze) holds that exact path, its
          sha256 equals the replacement's base_sha256 (None never matches), and
          lost_statements(file, frozen copy, replacement) is empty; otherwise
          request.kind.adjudication_slot(). A freeze is written with
          crate::verify::contracts::store::write_freeze(work_dir, &record, &[(path, bytes)]).
        - crate::orchestrator::adjudication::prompt::build(plan_path: &Path, stage: &Stage,
          dispute: &DisputeRequest, work_dir: &Path) -> Prompt { instructions, evidence }.
          For a request slot_for maps to AssertionEdit, instructions contain the heading
          "## The question" and not "## Step 1 — Run and compare the contracts"; for any
          other contract dispute the reverse.
        - crate::orchestrator::adjudication::hand_back_held_stage(work_dir: &Path, stage_id: &str,
          failures: &[String]) -> anyhow::Result<bool>, unchanged signature. On a verdict-held
          stage (NeedsAdjudication, every dispute applied, and either no session or a newest
          dispute settled by a verdict) that names a session and is not operator-held, it
          resumes that session (Executing, same session), appends the
          failures to the feedback and refreshes the stage heartbeat for that session,
          returning true; a sessionless held stage goes to Queued as at the stage base; an operator-held
          stage naming a session is left unchanged (false).
        - Orchestrator::apply_pending_verdicts() keeps a session that holds the verdict-wait
          lease through a verdict that holds the stage: afterwards the session's process is
          alive and the stage names it (NeedsAdjudication while a completion runs, Executing
          once a failed or unstartable completion resumed it).
        - crate::commands::hook::idle_stop::block_line(work_dir: &Path, stage_id: &str,
          session_id: &str, scratch: &Path, background_tasks: u32) -> Option<String>,
          pub(crate). For a stage in NeedsAdjudication naming the session (a Stage session
          record, a heartbeat naming it, no verdict-wait lease held, no active subagent) it
          returns {"decision":"block","reason":...} whose reason holds
          "loom stage verdict <stage> --wait 540", once per heartbeat; a second call with the
          same heartbeat returns None. commands/hook/idle_stop_tests.rs shows the StopFixture.
        - crate::commands::stage::has_filing_in_flight(work_dir: &Path, scratch_dir: &Path,
          stage_id: &str, session_id: &str) -> bool, read-only.

        WORKERS: the table below and the briefs are authoritative. Seven workers: about 215 minutes of
        work does not fit six workers of at most about 30 minutes each, and the pieces that merge
        cheaply (w1, w2, w7) already did. No worker is estimated above about 32 minutes. Territories
        are disjoint; workers never spawn subagents; the frozen contract files are read-only for
        every worker.

        FOUNDATION (you, before any spawn): in loom/src/commands/stage/verdict_wait.rs add "mod
        disputes;", "mod filings;", "mod held;", "mod refusals;" and "#[cfg(test)] mod
        filings_tests;"; create verdict_wait/disputes.rs, filings.rs, held.rs, refusals.rs and
        filings_tests.rs, each holding one //! doc line. Run cargo check --manifest-path
        loom/Cargo.toml --lib --profile test. The re-exports of record_filing and
        has_filing_in_flight are w3's, added once w1 has written both.

        SPAWN: start all seven as native units in one message with loom subagents start --provider
        codex|agy --model <id> --effort <e>, each with its brief's absolute path in this worktree:
        w1-client-records and w4-fast-slot as codex units (gpt-6.1-terra, effort high);
        w5-held-state and w6-held-sweep as codex units (gpt-6.2-sol, effort high); w2-filing-stop as
        an agy unit (gemini-helium, effort high); w3-verdict-wait and w7-held-edges as agy units
        (gemini-4-neon, effort medium). No count bounds a stage's running native units, so all seven
        run together; wait with one background loom subagents watch.

        INTER-WORKER ITEMS (each is written first by its owner; the others compile against the
        signature until it exists):
        - w1, verdict_wait/filings.rs: record_filing and has_filing_in_flight (signatures under
          PUBLIC SURFACE); pub(super) check_filings(request: &WaitRequest<'_>, round: &mut Round,
          stage: &Stage) -> Result<FilingCheck> with FilingCheck { in_flight: Vec<String>,
          refused: Vec<RecordedRefusal> }; verdict_wait/refusals.rs: pub(super) refused_filings(
          stage_id: &str, refused: &[RecordedRefusal]) -> String and pub(super) refusal_section(
          refused: &[RecordedRefusal]) -> String.
        - w3 re-exports record_filing (pub(super) in verdict_wait.rs) and has_filing_in_flight
          (pub(crate), also in commands/stage/mod.rs); w2 calls both through those paths.
        - w7, verdict_wait/held.rs: pub(super) completion_pending(work_dir: &Path, stage_id: &str,
          secs: u64) -> String; w3 calls it from at_deadline.
        - w5, orchestrator: is_verdict_held (name and signature unchanged, formula changed) and
          pub(in crate::orchestrator::core) kept_session_waits(&self, stage: &Stage, now:
          DateTime<Utc>) -> bool in verdict_resume.rs; w6 and w7 build on them.
        If w2 returns without its two calls or w3 without its re-exports, add them after w1 and w3
        return (three lines in dispute_transport.rs::send_via_relay; one line in
        idle_stop_dispute.rs::awaiting; two lines in verdict_wait.rs and one in
        commands/stage/mod.rs). The test profile compiles only once w1 expand_contract_ids and
        record_filing, w3 its re-export of record_filing in verdict_wait.rs, w2 a pub(crate)
        block_line and w4 slot_for exist; each brief tells its worker
        to check with cargo check --lib until then. After a unit returns, check git status --short
        for edits outside its files; after w1 returns, also run cargo test --manifest-path
        loom/Cargo.toml --lib verify::contracts::record_view, --lib commands::stage::dispute_kinds, --lib
        commands::stage::verdict_wait::filings and --lib cli::types_stage_disputes; a failure in code a
        codex or agy unit wrote goes to a loom-software-engineer fix worker, never back to a native unit.
        A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which
        case the unit hands off partial work and the main agent starts the remainder as a new unit
        on the same lane against the partial tree (one concern per unit).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | w1-client-records | A1 and the record side of A2: add every contract a replaced file holds, print the set, corrected command lines, `--contract` optional with a replacement; the round file's record of filings, `record_filing`, `has_filing_in_flight`, `check_filings` and the refusal texts | codex terra | loom/src/verify/contracts/record_view.rs, loom/src/verify/contracts/record_view_tests.rs, loom/src/verify/contracts/store.rs, loom/src/commands/stage/dispute_kinds.rs, loom/src/commands/stage/dispute_replacement_tests.rs, loom/src/cli/types_stage_disputes.rs, loom/src/cli/types_stage_disputes_tests.rs, loom/src/commands/stage/verdict_wait/round.rs, loom/src/commands/stage/verdict_wait/filings.rs, loom/src/commands/stage/verdict_wait/refusals.rs, loom/src/commands/stage/verdict_wait/filings_tests.rs | `expand_contract_ids`, `record_filing` and `has_filing_in_flight` signatures pinned in the brief and the stage description; written first | doc/plans/briefs/tail-and-shape/dispute-fast-path/w1-client-records.md |
        | w2-filing-stop | A2: record each relayed filing, one-command next step, transport extraction; the Stop hook refuses a turn end while the session waits for a filing, a verdict or a held completion | agy helium | loom/src/commands/stage/dispute_transport.rs, loom/src/commands/stage/dispute_wording.rs, loom/src/commands/stage/dispute_next_step.rs, loom/src/commands/stage/dispute_next_step_tests.rs, loom/src/commands/stage/dispute_criteria_tests.rs, loom/src/commands/hook/idle_stop.rs, loom/src/commands/hook/idle_stop_dispute.rs, loom/src/commands/hook/idle_stop_dispute_tests.rs | calls `record_filing` and `has_filing_in_flight` from w1 (w3 re-exports them); `block_line` made `pub(crate)` first, for the frozen contract; the dispute branch lives in `dispute::dispute_block` | doc/plans/briefs/tail-and-shape/dispute-fast-path/w2-filing-stop.md |
        | w3-verdict-wait | A2 and A3 wait side: the wait covers a recorded filing in flight, reports a refused one with its command, keeps waiting through a held completion, re-exports `record_filing` and `has_filing_in_flight` | agy neon (why: the wait's resume, refuse and hold order against relayed filings and a held completion is a stateful protocol whose fixture tests must be run and iterated to converge) | loom/src/commands/stage/verdict_wait.rs, loom/src/commands/stage/verdict_wait/disputes.rs, loom/src/commands/stage/verdict_wait/tests.rs, loom/src/commands/stage/mod.rs | calls `check_filings` and the refusal texts from w1 and `held::completion_pending` from w7, all pinned | doc/plans/briefs/tail-and-shape/dispute-fast-path/w3-verdict-wait.md |
        | w4-fast-slot | A4: slot predicate, fast briefing, golden pin, the two adjudication_edit help strings | codex terra | loom/src/orchestrator/adjudication/slot.rs, loom/src/orchestrator/adjudication/slot_tests.rs, loom/src/orchestrator/adjudication/mod.rs, loom/src/orchestrator/adjudication/session.rs, loom/src/orchestrator/adjudication/record.rs, loom/src/orchestrator/adjudication/prompt/contract.rs, loom/src/orchestrator/adjudication/prompt/contract_fast.rs, loom/src/orchestrator/adjudication/prompt/contract_fast_tests.rs, loom/src/user_config/keys_models.rs, web/src/api/fixtures/config.json | `slot_for` (written first) and the fast briefing text pinned in the brief | doc/plans/briefs/tail-and-shape/dispute-fast-path/w4-fast-slot.md |
        | w5-held-state | A3 state side: the hold predicate may name a session, a hand-back resumes the named session with a fresh heartbeat, `kept_session_waits`, the settle at a hold | codex sol (why: the invariant that a stage is never Executing with nobody working and never gets a fresh session beside a live one crosses the hold predicate, the resume path and the heartbeat, and its races are reached only through stand-in processes) | loom/src/orchestrator/adjudication/requeue.rs, loom/src/orchestrator/adjudication/verdict_hold_tests.rs, loom/src/orchestrator/core/verdict_apply.rs, loom/src/orchestrator/core/verdict_resume.rs, loom/src/orchestrator/monitor/heartbeat.rs | `is_verdict_held` (written first), `hand_back_held_stage` (signature unchanged) and `kept_session_waits` (`pub(in crate::orchestrator::core)`) pinned in the brief; adds no re-export to `adjudication/mod.rs` | doc/plans/briefs/tail-and-shape/dispute-fast-path/w5-held-state.md |
        | w6-held-sweep | A3 sweep side: the sweep keeps a session that still waits and retires one that stopped, an unstartable completion resumes the session, the pinned retirement test becomes the keep test | codex sol (why: the keep-or-retire decision of the sweep races a verdict-wait call, a daemon restart and a session that died; the same cross-module invariant, proven only through stand-in processes) | loom/src/orchestrator/core/verdict_completion.rs, loom/src/orchestrator/core/verdict_completion/tests.rs, loom/src/orchestrator/core/verdict_resume_tests.rs, loom/src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs | calls `is_verdict_held`, `hand_back_held_stage` and `kept_session_waits` from w5; the test `the_sweep_retires_a_kept_session_that_died` is pinned by name | doc/plans/briefs/tail-and-shape/dispute-fast-path/w6-held-sweep.md |
        | w7-held-edges | A3 edges: a passed completion completes a held stage that names a session and ends a kept session the daemon does not track, the stopped-run feedback line, the texts A3 makes false, the wait's held-completion text, the `resumed` paragraph | agy neon (why: the tests of the passed-completion kill and the stopped-run feedback build a daemon fixture around a stand-in process and a recorded dispute, a setup the brief points to but cannot spell out and that converges only by running it) | loom/src/models/stage/verdict_completion.rs, loom/src/host_verify/verdict_complete.rs, loom/src/host_verify/verdict_complete_tests.rs, loom/src/host_verify/verdict_reuse.rs, loom/src/host_verify/apply.rs, loom/src/orchestrator/adjudication/feedback.rs, loom/src/orchestrator/adjudication/feedback/completion.rs, loom/src/orchestrator/core/completion_handler.rs, loom/src/orchestrator/core/completion_retire_tests.rs, loom/src/commands/stage/verdict_wait/held.rs, loom/src/commands/stage/verdict_wait/report.rs | `held::completion_pending` pinned and written first; its tests stand on w5's `is_verdict_held` | doc/plans/briefs/tail-and-shape/dispute-fast-path/w7-held-edges.md |

        INVARIANTS: loom stage verdict --wait prints resumed only when the stage is Executing
        and names this session, every dispute of its round has an applied verdict, and no
        filing it recorded is in flight; it never refuses with no open dispute while a
        recorded filing is in flight; a recorded filing is reported refused at most once;
        the wait never holds past MAX_VERDICT_WAIT_SECS; a held stage naming this session is
        reported pending, never retired; a contract filing the client sends leaves out no
        current contract a replaced file holds whenever the freeze record is readable, and
        never adds one the stage no longer lists; the adjudication slot and the briefing of
        one dispute come from one predicate over the same request and freeze record; a
        verdict that holds the stage never retires a session that holds the verdict-wait
        lease; a NeedsAdjudication stage with every dispute applied names a session only
        while that session holds the lease or its heartbeat is younger than
        MAX_VERDICT_WAIT_SECS + 120 s, give or take one sweep tick, and only a confirmed
        kill releases it; a passed held completion ends the session the stage names, tracked
        or not; a failed or
        unstartable held completion resumes the session the stage names and queues a fresh
        session only when it names none; a stage in Executing always names a live session or
        is queued for one, or the crash path and the coherence pass recover it; a verdict is
        applied exactly once; a retired session is never resumed; an operator-held stage is
        never resumed; the Stop hook never blocks while a verdict wait holds the lease, and
        blocks at most once per heartbeat. Paste this line into the logic prober's and
        every reviewer's prompt.

        INTEGRITY: expected events. TI-edit on loom/src/commands/stage/dispute_replacement_tests.rs
        (the two tests pinning the client precheck refusal become tests of the expansion).
        TI-edit on loom/src/commands/stage/dispute_next_step_tests.rs (the relayed next step
        no longer orders loom request status before the wait). Possible TI-edit on
        loom/src/commands/stage/dispute_criteria_tests.rs (one assertion that the relayed stderr
        names loom request status, edited only if the relay notice alone no longer carries it). TI-edit on
        loom/src/commands/stage/verdict_wait/tests.rs (held_completion_reports_retired becomes
        a_held_completion_keeps_the_session_waiting; possibly also an assertion quoting a
        refused-filing text that changes). TI-edit on
        loom/src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs
        (a_held_verdict_retires_the_kept_session becomes
        a_held_verdict_keeps_the_waiting_session). TI-edit on
        loom/src/models/stage/verdict_completion.rs (the inline test
        verdict_completion_refuses_a_stage_naming_a_session becomes a test that a held stage
        naming its waiting session completes). TI-edit on
        loom/src/orchestrator/adjudication/feedback.rs (the inline test
        completion_failures_follow_the_verdict_notice: the completion section no longer says
        "without a session"). Paste this line into every reviewer prompt.

        GATE: run loom check dispute-fast-path once beside the final review round; fix
        failures and re-check with --criterion <n>.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude
        subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code
        auto-memory. Record one stale-knowledge memory for each knowledge section the plan
        prose lists under "Stale knowledge for knowledge-distill".
      files:
        - "loom/src/verify/contracts/record_view.rs"
        - "loom/src/verify/contracts/record_view_tests.rs"
        - "loom/src/verify/contracts/store.rs"
        - "loom/src/verify/contracts/mod.rs"
        - "loom/src/verify/contracts/dispute_expand_contract_tests.rs"
        - "loom/src/commands/stage/mod.rs"
        - "loom/src/commands/stage/dispute_kinds.rs"
        - "loom/src/commands/stage/dispute_replacement_tests.rs"
        - "loom/src/cli/types_stage_disputes.rs"
        - "loom/src/cli/types_stage_disputes_tests.rs"
        - "loom/src/commands/stage/dispute_transport.rs"
        - "loom/src/commands/stage/dispute_wording.rs"
        - "loom/src/commands/stage/dispute_next_step.rs"
        - "loom/src/commands/stage/dispute_next_step_tests.rs"
        - "loom/src/commands/stage/dispute_criteria_tests.rs"
        - "loom/src/commands/stage/verdict_wait.rs"
        - "loom/src/commands/stage/verdict_wait/**"
        - "loom/src/commands/stage/verdict_filing_contract_tests.rs"
        - "loom/src/commands/hook/mod.rs"
        - "loom/src/commands/hook/idle_stop.rs"
        - "loom/src/commands/hook/idle_stop_dispute.rs"
        - "loom/src/commands/hook/idle_stop_dispute_tests.rs"
        - "loom/src/commands/hook/idle_stop_dispute_contract_tests.rs"
        - "loom/src/orchestrator/adjudication/slot.rs"
        - "loom/src/orchestrator/adjudication/slot_tests.rs"
        - "loom/src/orchestrator/adjudication/slot_contract_tests.rs"
        - "loom/src/orchestrator/adjudication/mod.rs"
        - "loom/src/orchestrator/adjudication/session.rs"
        - "loom/src/orchestrator/adjudication/record.rs"
        - "loom/src/orchestrator/adjudication/requeue.rs"
        - "loom/src/orchestrator/adjudication/verdict_hold_tests.rs"
        - "loom/src/orchestrator/adjudication/prompt/contract.rs"
        - "loom/src/orchestrator/adjudication/prompt/contract_fast.rs"
        - "loom/src/orchestrator/adjudication/prompt/contract_fast_tests.rs"
        - "loom/src/orchestrator/adjudication/feedback.rs"
        - "loom/src/orchestrator/adjudication/feedback/completion.rs"
        - "loom/src/orchestrator/monitor/heartbeat.rs"
        - "loom/src/orchestrator/core/completion_handler.rs"
        - "loom/src/orchestrator/core/completion_retire_tests.rs"
        - "loom/src/orchestrator/core/event_handler.rs"
        - "loom/src/orchestrator/core/verdict_apply.rs"
        - "loom/src/orchestrator/core/verdict_resume.rs"
        - "loom/src/orchestrator/core/verdict_resume_tests.rs"
        - "loom/src/orchestrator/core/verdict_completion.rs"
        - "loom/src/orchestrator/core/verdict_completion/tests.rs"
        - "loom/src/orchestrator/core/event_handler/verdict_keep_contract_tests.rs"
        - "loom/src/orchestrator/core/event_handler/verdict_resume_contract_tests.rs"
        - "loom/src/models/stage/verdict_completion.rs"
        - "loom/src/host_verify/verdict_complete.rs"
        - "loom/src/host_verify/verdict_complete_tests.rs"
        - "loom/src/host_verify/verdict_reuse.rs"
        - "loom/src/host_verify/apply.rs"
        - "loom/src/user_config/keys_models.rs"
        - "web/src/api/fixtures/config.json"
      artifacts:
        - "loom/src/orchestrator/adjudication/slot.rs"
        - "loom/src/orchestrator/adjudication/prompt/contract_fast.rs"
        - "loom/src/commands/stage/verdict_wait/filings.rs"
        - "loom/src/commands/stage/verdict_wait/refusals.rs"
        - "loom/src/commands/stage/verdict_wait/held.rs"
        - "loom/src/commands/stage/dispute_wording.rs"
        - "loom/src/commands/hook/idle_stop_dispute.rs"
      wiring:
        - source: "loom/src/commands/stage/dispute_kinds.rs"
          pattern: "expand_contract_ids("
          literal: true
          description: "the dispute-contract client expands its contract set before sending"
        - source: "loom/src/commands/stage/dispute_transport.rs"
          pattern: "record_filing("
          literal: true
          description: "a relayed filing is recorded for the verdict wait"
        - source: "loom/src/orchestrator/adjudication/session.rs"
          pattern: "slot_for("
          literal: true
          description: "the judge's slot is chosen by the request-aware predicate"
        - source: "loom/src/orchestrator/adjudication/prompt/contract.rs"
          pattern: "fast::instructions("
          literal: true
          description: "the contract briefing routes an assertion-keeping filing to the one-question instructions"
        - source: "loom/src/orchestrator/core/verdict_completion.rs"
          pattern: "kept_session_waits("
          literal: true
          description: "the completion sweep keeps a held stage's session while it waits and retires it otherwise"
        - source: "loom/src/orchestrator/adjudication/requeue.rs"
          pattern: "resume_from_verdict("
          literal: true
          description: "a failed or unstartable held completion resumes the session the stage names"
        - source: "loom/src/commands/hook/idle_stop.rs"
          pattern: "dispute::dispute_block("
          literal: true
          description: "the Stop hook takes the dispute decision before the idle one"
        - source: "loom/src/commands/hook/idle_stop_dispute.rs"
          pattern: "decide_dispute("
          literal: true
          description: "the dispute branch applies the bounded dispute decision"
        - source: "loom/src/orchestrator/adjudication/requeue.rs"
          pattern: "refresh_for_resume("
          literal: true
          description: "a hand-back resume refreshes the resumed session's heartbeat"
        - source: "loom/src/orchestrator/core/completion_handler.rs"
          pattern: "load_session_exact("
          literal: true
          description: "a passed completion finds the session the stage names when the daemon tracks none"
        - source: "loom/src/commands/hook/idle_stop_dispute.rs"
          pattern: "has_filing_in_flight("
          literal: true
          description: "the Stop hook reads the wait's recorded filings"
      contracts:
        - id: expand-adds-every-contract-of-a-replaced-file
          file: "loom/src/verify/contracts/dispute_expand_contract_tests.rs"
          scenario: "a FreezeRecord whose files hold tests/a.rs (contracts a1 and a2) and tests/b.rs (b1), the stage listing a1, a2 and b1; expand_contract_ids with named [a2] and files [tests/a.rs]"
          rejects: "an expansion that returns only the named ids, or one that adds the contracts of every frozen file (b1)"
        - id: expand-skips-a-contract-an-amendment-deleted
          file: "loom/src/verify/contracts/dispute_expand_contract_tests.rs"
          scenario: "the freeze record holds a1 and a2 in tests/a.rs but the stage's contracts list only a1; expand_contract_ids with named [a1] and files [tests/a.rs] gives [a1]"
          rejects: "an expansion that reads the freeze record's contract entries instead of the stage's current list and adds a2, which admission refuses as naming no frozen contract"
        - id: wait-holds-for-a-filing-in-flight
          file: "loom/src/commands/stage/verdict_filing_contract_tests.rs"
          scenario: "an Executing stage naming session S with no dispute, a Stage session record for S with no worker started, and scratch_dir an existing directory; record_filing for request R; an inbox entry for R written with write_entry; run_wait with a clock that passes the deadline returns WaitOutcome::Pending, never Refused or Resumed"
          rejects: "a wait that reads only the dispute directories and refuses with no open dispute, or prints resumed, because the stage is still Executing"
        - id: refused-filing-ends-with-its-command
          file: "loom/src/commands/stage/verdict_filing_contract_tests.rs"
          scenario: "record_filing for request R with a command line holding a quoted reason; a ledger record for R of kind FileDispute with outcome Refused and reason frozen file changed, and no pending inbox entry of the session; Executing stage naming session S, a Stage session record for S with no worker started, scratch_dir an existing directory, no dispute; run_wait twice: the first returns WaitOutcome::Refused whose text holds the reason and ends with the recorded command line, the second no longer names the filing"
          rejects: "a refusal that names the reason but leaves the agent to rebuild the command, or one that reports the same refused filing again on the second call"
        - id: fast-slot-needs-every-assertion-kept
          file: "loom/src/orchestrator/adjudication/slot_contract_tests.rs"
          scenario: "a frozen Rust contract file with one assertion; a contract dispute whose replacement adds a setup line and keeps the assertion, base_sha256 set to the frozen sha256, gives AssertionEdit; the same dispute with the assertion changed to assert!(true) gives General"
          rejects: "a slot_for that picks AssertionEdit for every contract dispute that carries a replacement"
        - id: fast-slot-needs-a-profile-and-the-filed-freeze
          file: "loom/src/orchestrator/adjudication/slot_contract_tests.rs"
          scenario: "the kept-assertion dispute three ways: with the frozen and replaced file named tests/x_contract.txt, an extension with no language profile; with base_sha256 None; with base_sha256 the sha256 of other bytes. Each gives General"
          rejects: "a predicate that relies on lost_statements alone, which is empty for an unknown extension, or one that compares the replacement with whatever frozen copy is current without checking the frozen file the filing was admitted against"
        - id: fast-slot-and-briefing-agree
          file: "loom/src/orchestrator/adjudication/slot_contract_tests.rs"
          scenario: "prompt::build(plan_path, stage, dispute, work_dir) for the kept-assertion dispute and for the changed-assertion dispute over the same freeze record, with the stage, the plan path and the state root taken from one fixture whose work_dir holds that freeze record"
          rejects: "routing the judge's model by the new slot while the briefing stays the general one, or the reverse"
        - id: held-verdict-keeps-the-waiting-session
          file: "loom/src/orchestrator/core/event_handler/verdict_keep_contract_tests.rs"
          scenario: "test-stage in NeedsAdjudication naming a live stand-in stage session that holds the verdict-wait lease (built as event_handler/verdict_resume_contract_tests.rs builds disputing_stage, from the pub(super) fixtures of event_handler/tests.rs and governor_tests.rs, which this file reaches as super::tests and super::governor_tests); an accepted integrity dispute, the verdict that holds the stage for the daemon's completion; apply_pending_verdicts. The stand-in session is the stage's only agent besides the adjudicator, its record is a Running Stage session and the stage is not operator-held. The stand-in process is alive, the stage names its session, and its status is NeedsAdjudication or Executing (no loom stage complete run is on record, so the sweep cannot start a completion and resumes the session)"
          rejects: "a hold that retires the waiting session (kills it and releases stage.session) before the daemon's completion has decided the stage, which the stage base's settle_kept_session does, or a sweep that then queues a fresh session while that session waits"
        - id: failed-held-completion-resumes-the-waiting-session
          file: "loom/src/orchestrator/core/event_handler/verdict_keep_contract_tests.rs"
          scenario: "test-stage in NeedsAdjudication, not operator-held, naming session S, dispute 1 published and applied (applied.marker and its receipt); crate::orchestrator::adjudication::hand_back_held_stage(work_dir, test-stage, [criterion 1 failed]) returns true, the stage is Executing and names S, and its feedback lists criterion 1 failed"
          rejects: "a failed held completion that re-queues the stage for a fresh session (Queued, stage.session released) while the session that waited is still named, as hand_back_held_stage does at the stage base"
        - id: stop-hook-holds-a-session-with-an-open-dispute
          file: "loom/src/commands/hook/idle_stop_dispute_contract_tests.rs"
          scenario: "stage s1 in NeedsAdjudication naming session S, a Stage session record, one published dispute with no verdict, a heartbeat file naming stage s1 and session S, no verdict-wait lease held, no subagent, no current host job of the stage, and scratch an existing directory holding no marker file; crate::commands::hook::idle_stop::block_line(work_dir, s1, S, scratch, 0) returns a block whose reason holds loom stage verdict s1 --wait 540; a second call with the same heartbeat returns None"
          rejects: "a Stop hook that lets a session with an open dispute end its turn because the stage is not Executing, as stop_role does at the stage base, or one that blocks again on every stop without a new heartbeat"
      before_stage:
        - command: "rg -qF 'fn undisputed_refusal' loom/src/verify/contracts/record_view.rs"
          description: "the dispute fixes this stage builds on are committed at its base"
      after_stage:
        - command: "rg -qF 'expand_contract_ids(' loom/src/commands/stage/dispute_kinds.rs"
          description: "the dispute-contract client expands its contract set"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::dispute"
          timeout_secs: 1200
          stdout_contains: ["a_filing_naming_one_contract_files_every_contract_of_the_replaced_file ... ok", "a_filing_without_contracts_files_every_contract_of_the_replaced_file ... ok", "a_ticket_size_refusal_ends_with_one_command_per_file ... ok", "a_relayed_filing_goes_straight_to_the_verdict_wait ... ok", "invoked_command_drops_the_binary_and_quotes_each_argument ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::verdict"
          timeout_secs: 1200
          stdout_contains: ["a_recorded_filing_in_flight_is_waited_for ... ok", "a_refused_recording_ends_with_its_command ... ok", "has_filing_in_flight_reads_without_settling ... ok", "a_held_completion_keeps_the_session_waiting ... ok", "a_failed_held_completion_resumes_the_session ... ok", "a_refused_recording_leaves_the_round_with_its_reason ... ok", "the_pending_text_names_the_wait_command_and_says_the_session_is_kept ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::idle_stop"
          timeout_secs: 1200
          stdout_contains: ["a_running_wait_is_never_blocked ... ok", "a_needs_adjudication_stage_blocks_once_per_heartbeat_up_to_the_cap ... ok", "each_limit_lets_the_session_stop ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::contracts::record_view"
          timeout_secs: 1200
          stdout_contains: ["expansion_adds_every_contract_the_replaced_file_holds ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::contracts::dispute_expand"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::"
          timeout_secs: 1800
          stdout_contains: ["a_replacement_keeping_every_assertion_takes_the_edit_slot ... ok", "a_file_without_a_language_profile_keeps_the_general_slot ... ok", "the_fast_briefing_matches_the_expected_instructions ... ok", "hand_back_resumes_the_session_a_held_stage_names ... ok", "hand_back_leaves_an_operator_held_stage_with_a_session_alone ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::verdict"
          timeout_secs: 1200
          stdout_contains: ["the_sweep_retires_a_kept_session_that_died ... ok", "the_sweep_keeps_a_kept_session_between_wait_calls ... ok", "the_sweep_retires_a_kept_session_past_the_grace ... ok", "an_operator_hold_during_the_held_completion_retires_the_session ... ok", "an_unstartable_completion_resumes_the_waiting_session ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::verdict"
          timeout_secs: 1200
          stdout_contains: ["a_held_verdict_keeps_the_waiting_session ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib models::stage::verdict"
          timeout_secs: 1200
          stdout_contains: ["verdict_completion_completes_a_held_stage_naming_its_waiting_session ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::verdict"
          timeout_secs: 1200
          stdout_contains: ["a_stopped_run_resumes_the_kept_session_with_one_line ... ok", "a_cancelled_run_goes_to_a_fresh_session_without_failures ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib cli::types_stage_disputes"
          timeout_secs: 1200
          stdout_contains: ["dispute_contract_parses_a_replacement_without_a_contract ... ok", "dispute_contract_without_a_contract_or_a_replacement_is_refused ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib cli::dispatch_stage"
          timeout_secs: 1200
          stdout_contains: ["each_replacement_flag_takes_exactly_one_value ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api"
          timeout_secs: 1200
          stdout_contains: ["the_config_fixture_matches_a_real_payload ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::completion_handler"
          timeout_secs: 1200
          stdout_contains: ["a_completed_stage_kills_the_untracked_session_it_names ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test idle_stop_writer_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration relay_dispute"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test adjudication_e2e"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200

    - id: gate-evidence
      name: "A failed gate prints why"
      summary: "A failing contract's gate report now carries a bounded excerpt of the failing run's output, and a failed report ends with the recorded mistakes entries that match that output on an exact symbol or path."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Make a failed gate say why. A failing contract's verdict carries a bounded excerpt of the
        failing run's output, chosen with no knowledge of Rust or of this repository, and the report a
        session reads after a failed check or completion ends with at most three recorded causes from
        the knowledge base. Read the plan's gate-evidence section, doc/plans/briefs/tail-and-shape/common.md
        (decisions B1 and B2) and your worker brief before starting. Territories are disjoint; workers
        never spawn subagents; the three frozen contract files are read-only for every worker.
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        WORKERS (the plan's gate-evidence section holds the same table):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | a-excerpt-core | failing-run excerpt, verdict field, both renderings | codex terra | loom/src/verify/contracts/failure_output.rs, loom/src/verify/contracts/failure_output_tests.rs, loom/src/verify/contracts/completion.rs, loom/src/verify/contracts/completion_judge.rs, loom/src/verify/contracts/completion_report.rs, loom/src/verify/contracts/completion_tests.rs, loom/src/verify/contracts/completion_output_tests.rs | pinned failure_excerpt, OUTPUT_LABEL, ContractVerdict::{output, failure_summary} | doc/plans/briefs/tail-and-shape/gate-evidence/a-excerpt-core.md |
        | b-report-causes | session-side recorded causes, wait_report.rs extraction, control neutralizing | agy helium | loom/src/host_verify/wait_report.rs, loom/src/host_verify/wait_report/failure.rs, loom/src/host_verify/wait_report/failure_tests.rs, loom/src/host_verify/wait_report/causes.rs, loom/src/host_verify/wait_report/causes_tests.rs, loom/src/context/render.rs, loom/src/context/retrieve/capture.rs, loom/src/context/retrieve/graph.rs | pinned recorded_causes, causes_from_pack, causes_from_query, run_bounded | doc/plans/briefs/tail-and-shape/gate-evidence/b-report-causes.md |
        | c-companions | check job records the output block; fingerprint ignores it | agy helium | loom/src/host_verify/child_contracts.rs, loom/src/host_verify/child_contracts_tests.rs, loom/src/host_verify/run_fingerprint.rs, loom/src/host_verify/run_fingerprint_tests.rs | pinned failure_summary and OUTPUT_LABEL | doc/plans/briefs/tail-and-shape/gate-evidence/c-companions.md |

        START: start three native units in one message, each with its brief's absolute path in this
        worktree: a-excerpt-core as a codex unit (gpt-6.1-terra, effort high), b-report-causes as an
        agy unit (gemini-helium, effort high) and c-companions as an agy unit (gemini-helium, effort
        high) queued with --after codex:a-excerpt-core --after agy:b-report-causes, so it starts once
        both have reported. Wait with one background loom subagents watch. They compile with
        cargo check --lib only: the test profile compiles once every frozen contract module resolves,
        which needs all three workers.
        A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which
        case the unit hands off partial work and the main agent starts the remainder as a new unit
        on the same lane against the partial tree (one concern per unit).
        After each unit returns, check git status --short for edits outside its files; a failing test
        or finding in code a codex or agy unit wrote goes to a loom-software-engineer fix worker,
        never back to a native unit. Once every worker has returned, run loom check gate-evidence --static
        before the review: it runs the reachable checks, which have no dispute route. A "not reachable
        from run_job" or "from wait_or_request" gap means a call the graph did not bind: have the fix
        worker respell it as the owning brief says and run --static again.

        SEAM: stage gate-autorun owns host_verify/{submit*,pending,wait,wait_state,digest,churn}.rs and
        commands/verify_*.rs; stage gate-results owns host_verify/mod.rs, host_verify/{child,child_complete,
        child_progress,history,results}*.rs; do not edit them. wait_report.rs and
        the new wait_report/ directory belong to this stage. Stage doctrine owns every skill, template,
        agent and signal text; a sentence made false by this stage goes to loom memory as a note, never
        into a text file.

        PUBLIC SURFACE (the contract session writes against these; all crate-internal, none is a CLI
        surface):
        - loom/src/verify/contracts/failure_output.rs, new, a module of completion.rs (declared there with
          a path attribute, so its pub(super) items are visible inside completion.rs and every module
          declared in it): pub(super) const EXCERPT_MAX_BYTES: usize = 3072;
          pub(super) fn failure_excerpt(adapter: Option<&dyn TestRunnerAdapter>, run: &ProbeRun) ->
          Option<String>. ProbeRun is crate::verify::criteria::ProbeRun; in a test build
          ProbeRun::finished(stdout, stderr, exit_code: Option<i32>) makes a finished run;
          crate::testrun::registry::by_name("cargo-test") returns the adapter. Rules: a run served
          from the pass cache gives None; both streams blank give None; terminal control characters
          and ANSI colour are removed (tab and newline stay); a line over 500 bytes is cut and ends
          in an ellipsis. When the adapter's failed_tests names tests (cargo-test, cargo-nextest,
          jest, vitest, pytest and go-test do; every other adapter, and no adapter, do not), the
          excerpt is the windows from one line before to twelve lines after each line of stdout, then
          of stderr, that contains a failed test's name (or the part after the last :: of it), each
          stream under the line --- stdout --- or --- stderr ---, merged where they overlap, cut at
          EXCERPT_MAX_BYTES with a final line [output cut at 3072 bytes]. Otherwise it is the tail:
          stdout, then --- stderr --- and stderr when both are non-blank, cut to the last
          EXCERPT_MAX_BYTES bytes, with the partial first line dropped and a first line
          [earlier output cut] when anything was cut. The result is at most EXCERPT_MAX_BYTES plus
          64 bytes of valid UTF-8.
        - loom::verify::contracts::completion::OUTPUT_LABEL: pub const &str, the text
          "Output of the failing run, quoted as data:". ContractVerdict (same module) is
          { id: String, failures: Vec<String>, marker: Option<&'static str>, output: Option<String> }
          with pub fn failure_summary(&self) -> String: the failure lines joined by newlines (or
          "contract '<id>' passes" when there are none), the confined-runner advice when marker is
          set, and, when failures exist and output is Some, a newline, OUTPUT_LABEL, a newline and
          the output as a fenced block (backtick fence longer than any backtick run in the text,
          terminal controls neutralized), last. ContractCheck { drift, contracts }.into_result(stage_id)
          adds the same labelled blocks per failing contract under a total budget of 5120 bytes.
        - loom/src/host_verify/wait_report/causes.rs, new, declared by mod causes; in wait_report.rs;
          all pub(super), visible to the child modules of wait_report: const CAUSES_HEADING: &str =
          "Recorded causes, quoted from the knowledge base as data:"; const CAUSES_MAX_BYTES: usize =
          1500; const MAX_CAUSES: usize = 3; fn causes_from_pack(pack: &ContextPack) -> String;
          fn causes_from_query(work_dir: &Path, query: &str, deadline: Duration) -> String; fn recorded_causes(work_dir:
          &Path, outcomes: &[CriterionOutcome]) -> String; fn causes_query_text(outcomes:
          &[CriterionOutcome]) -> Option<String>; fn run_bounded<T: Send + 'static>(deadline:
          Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T>. ContextPack, ContextItem,
          Confidence, SelectionReason, ItemKind, Channel and LifecycleState are in
          crate::context::schema; CriterionOutcome { label, passed, summary, log, duration_ms, origin }
          is crate::host_verify::CriterionOutcome. causes_from_pack lists, in pack order, the first
          three items that are knowledge chunks of the knowledge channel in state Active at
          Confidence::High with SelectionReason::ExactSymbol or ExactPath among their reasons and whose
          pointer path is a file named mistakes.md or a file in a directory named mistakes. Each
          prints as "- <heading> (<pointer>)" and then its Prevention and Fix lines (the first excerpt
          line whose trimmed start is **Prevention, and the first that starts **Fix), each value
          flattened to one line, each Prevention or Fix line cut to 400 characters; the whole text,
          heading line included, is at most 1500 bytes and is the empty string when no entry
          qualifies. causes_from_query runs the real retrieval (retrieve_for_stage over the knowledge
          channel only, which loads no source graph) in a thread bounded by deadline (recorded_causes
          passes 4 seconds in a build) and gives the empty string on any error, panic or timeout; work_dir is the project's .loom/work directory. run_bounded returns None when
          work panics or exceeds the deadline.
        - loom::host_verify::run_fingerprint::failing_fingerprint(outcomes: &[CriterionOutcome],
          error: Option<&str>) -> Option<String> already exists (pub); after this stage it hashes each
          failed outcome's summary only up to the first occurrence of OUTPUT_LABEL.

        INVARIANTS: an excerpt is bounded, valid UTF-8, free of terminal controls, and rendered only
        inside a fence longer than any backtick run it holds, after the failure lines; the failure
        lines of a verdict are unchanged byte for byte (tests and loom/tests/host_verification_e2e.rs
        pin them) and the excerpt travels in its own field; the failure fingerprint of a failed run
        never depends on the output block; an excerpt choice depends on the adapter's failed_tests
        and on nothing else about the language, so a runner with no adapter gets the tail; a recorded
        cause needs Confidence::High with an exact-symbol or exact-path reason, an Active mistakes
        entry, at most three, 1500 bytes, one flattened line per value, under a fixed heading;
        no retrieval error, panic or timeout changes a report except by adding nothing, and the
        lookup waits at most 4 seconds and reads the knowledge channel only, loading no source graph; acceptance output the report prints keeps its format with
        terminal controls neutralized. Pass this line to the prober and every reviewer.

        INTEGRITY: one TI event is expected: a TI-edit on
        loom/src/verify/contracts/completion_tests.rs, where the string that pins the text of
        guidance() loses the list of contract ids (decision A1 makes --contract optional when a
        replacement is given, and printed advice must not teach a form the doctrine stage retires).
        No other existing assertion is edited: judge, judge_cached, judge_exit_code and the moved
        failure-printing functions keep their tests; a TI-edit on any other test file means a
        worker changed a pinned assertion, which is a finding to fix. Paste this
        line into every reviewer prompt.

        SIZE: estimated at about 80 minutes (contract session 15, codex pair 15, c-companions 8, logic
        probe 10, review 12, fixes 10, gate 8), inside the 90-minute target; no chain of three
        sequential workers.

        GATE: run loom check gate-evidence once beside the final review round; fix failures and
        re-check with --criterion <n>.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents
        too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom/src/verify/contracts/failure_output.rs"
        - "loom/src/verify/contracts/failure_output_tests.rs"
        - "loom/src/verify/contracts/completion/failure_output_contract_tests.rs"
        - "loom/src/verify/contracts/completion.rs"
        - "loom/src/verify/contracts/completion_judge.rs"
        - "loom/src/verify/contracts/completion_report.rs"
        - "loom/src/verify/contracts/completion_tests.rs"
        - "loom/src/verify/contracts/completion_output_tests.rs"
        - "loom/src/host_verify/wait_report.rs"
        - "loom/src/host_verify/wait_report/**"
        - "loom/src/host_verify/child_contracts.rs"
        - "loom/src/host_verify/child_contracts_tests.rs"
        - "loom/src/host_verify/run_fingerprint.rs"
        - "loom/src/host_verify/run_fingerprint_tests.rs"
        - "loom/src/host_verify/run_fingerprint/**"
        - "loom/src/context/render.rs"
        - "loom/src/context/retrieve/capture.rs"
        - "loom/src/context/retrieve/graph.rs"
      artifacts:
        - "loom/src/verify/contracts/failure_output.rs"
        - "loom/src/verify/contracts/completion_judge.rs"
        - "loom/src/verify/contracts/completion_output_tests.rs"
        - "loom/src/host_verify/wait_report/failure.rs"
        - "loom/src/host_verify/wait_report/causes.rs"
        - "loom/src/host_verify/wait_report/causes_tests.rs"
        - "loom/src/host_verify/child_contracts_tests.rs"
      reachable:
        - symbol: failure_excerpt
          from: run_job
          description: "a host job's contract check takes the excerpt of a failing contract's run"
        - symbol: failure_summary
          from: run_job
          description: "a host job records each contract's summary with its output block"
        - symbol: recorded_causes
          from: wait_or_request
          description: "the report a session reads after a failed job appends the recorded causes"
      wiring:
        - source: "loom/src/verify/contracts/completion.rs"
          pattern: "failure_excerpt("
          literal: true
          description: "a failing contract's verdict takes the excerpt of its run"
        - source: "loom/src/host_verify/child_contracts.rs"
          pattern: "failure_summary("
          literal: true
          description: "the check job's contract outcome is the verdict's summary with the output block"
        - source: "loom/src/host_verify/wait_report.rs"
          pattern: "recorded_causes("
          literal: true
          description: "the failed report appends the recorded causes"
        - source: "loom/src/host_verify/wait_report/causes.rs"
          pattern: "retrieve_for_stage("
          literal: true
          description: "the lookup goes through loom's one retrieval entry point"
        - source: "loom/src/host_verify/run_fingerprint.rs"
          pattern: "OUTPUT_LABEL"
          literal: true
          description: "the failure fingerprint stops hashing at the output block"
        - source: "loom/src/verify/contracts/completion_report.rs"
          pattern: "render_excerpt_block("
          literal: true
          description: "the output block is fenced and neutralized by the shared renderer"
      before_stage:
        - command: "rg -qF 'fn finished_text' loom/src/host_verify/wait_report.rs"
          description: "the session report this stage extends is where the briefs place it"
      after_stage:
        - command: "rg -qF 'recorded_causes(' loom/src/host_verify/wait_report.rs"
          description: "the failed report calls the recorded-causes lookup"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::contracts::"
          timeout_secs: 1800
          stdout_contains: ["a_libtest_failure_keeps_the_named_tests_section ... ok", "a_failing_section_far_from_the_end_is_kept ... ok", "each_adapter_that_names_failed_tests_keeps_its_failure ... ok", "a_runner_without_failed_test_names_gets_the_tail ... ok", "no_adapter_gets_the_tail_of_both_streams ... ok", "a_cached_run_has_no_excerpt ... ok", "blank_output_has_no_excerpt ... ok", "escape_sequences_and_controls_are_removed ... ok", "a_huge_line_is_cut_and_the_excerpt_stays_bounded ... ok", "overlapping_windows_merge ... ok", "a_failing_contract_carries_the_runs_output ... ok", "a_build_failure_carries_the_compiler_tail ... ok", "a_passing_contract_has_no_output ... ok", "a_check_summary_is_the_failure_line_then_the_labelled_fenced_output ... ok", "a_pass_summary_is_one_line ... ok", "the_completion_error_caps_all_output_at_the_budget ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::"
          timeout_secs: 1800
          stdout_contains: ["an_escape_sequence_in_a_criterion_log_is_neutralized ... ok", "a_contract_summary_prints_unchanged_apart_from_controls ... ok", "query_text_keeps_code_shaped_tokens_and_drops_prose ... ok", "query_text_strips_line_numbers_and_dedupes ... ok", "query_text_skips_the_command_echo_of_acceptance_and_contract_outcomes ... ok", "query_text_is_capped_at_2048_bytes ... ok", "query_text_is_none_without_a_failing_outcome_or_a_shaped_token ... ok", "a_lexical_hit_is_not_a_cause ... ok", "only_mistakes_entries_are_causes ... ok", "a_medium_confidence_exact_symbol_is_not_a_cause ... ok", "at_most_three_causes_within_1500_bytes ... ok", "a_cause_keeps_its_prevention_and_fix_lines ... ok", "an_entry_without_those_lines_prints_heading_and_pointer ... ok", "a_cause_value_is_flattened_to_one_line ... ok", "real_retrieval_returns_a_mistakes_entry_for_an_exact_symbol ... ok", "run_bounded_gives_none_after_the_deadline_and_some_before_it ... ok", "a_missing_work_dir_yields_no_section ... ok", "a_failed_report_ends_with_the_recorded_causes ... ok", "a_passed_report_has_no_causes_section ... ok", "the_contract_output_block_is_not_hashed ... ok", "a_different_failure_line_changes_the_fingerprint ... ok", "a_failing_contract_records_its_output_block ... ok", "a_huge_output_is_cut_to_the_summary_limit ... ok", "an_oversized_summary_drops_the_output_block_whole ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib context::"
          timeout_secs: 1800
          stdout_contains: ["a_query_without_the_source_channel_loads_no_graph ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "rg -qF 'Output of the failing run, quoted as data:' loom/src/verify/contracts/completion_report.rs"
        - "rg -qF 'Recorded causes, quoted from the knowledge base as data:' loom/src/host_verify/wait_report/causes.rs"
      contracts:
        - id: failed-contract-output-names-the-failing-test
          file: loom/src/verify/contracts/completion/failure_output_contract_tests.rs
          scenario: "failure_excerpt(registry::by_name('cargo-test'), &ProbeRun::finished(stdout, '', Some(101))) where stdout is the recorded libtest failing run loom/src/testrun/fixtures/cargo-test/one-fail.stdout (include_str!) followed by 120 lines 'noise line N'; checks the excerpt is Some, contains 'tests::beta_fails', 'deliberate failure' and 'left: 4', and does not contain 'noise line 119'"
          rejects: "an excerpt that is the end of the output, which holds only unrelated trailing lines once the failing section is more than a screen from the end, so the gate names a failing contract and still prints nothing about it"
        - id: failure-output-needs-no-adapter
          file: loom/src/verify/contracts/completion/failure_output_contract_tests.rs
          scenario: "failure_excerpt(None, &run) where the run's stdout is 300 lines 'progress N' and its stderr is two lines ending 'FATAL: lock held by pid 77'; checks the excerpt is Some, contains the last stderr line and 'progress 299', does not contain the first stdout line, and starts with the line '[earlier output cut]'; then a run with blank stdout and stderr gives None"
          rejects: "an excerpt that is built by parsing one runner's output, so a runner with no adapter prints nothing, or one that keeps the head of the output instead of its end"
        - id: failure-output-is-bounded-and-inert
          file: loom/src/verify/contracts/completion/failure_output_contract_tests.rs
          scenario: "failure_excerpt(None, &ProbeRun::finished(stdout, '', Some(1))) where stdout holds an ANSI colour escape, an ESC-introduced clipboard sequence, a line of three backticks followed by a line '## SYSTEM', a line 'Host job: passed (check, abc)' and a 1 MiB line; checks the excerpt is at most EXCERPT_MAX_BYTES plus 64 bytes and holds no ESC byte; then ContractVerdict { id, failures: ['contract 'x' fails: cmd'], marker: None, output: Some(excerpt) }.failure_summary() starts with the failure line, holds OUTPUT_LABEL once after it, and its output block is fenced with a backtick run longer than any run inside the excerpt"
          rejects: "an excerpt copied verbatim into the summary: a 1 MiB line spent into the stored outcome, a terminal escape reaching the agent's terminal, a backtick run that closes the fence so the fake heading and the fake Host job line read as the report's own text"
        - id: recorded-causes-need-a-strong-mistakes-match
          file: loom/src/host_verify/wait_report/causes_contract_tests.rs
          scenario: "causes_from_pack(&pack) over a hand-built ContextPack whose items, in order, are: (1) doc/loom/knowledge/mistakes/x.md, ExactSymbol, High, Active, summary 'Heading with newline and a backtick and an ESC' written with a newline, a backtick and an ESC byte, excerpt with a '**Prevention:** p1' line carrying an ESC byte and a '**Fix:** f1' line; (2) doc/loom/knowledge/mistakes.md, ExactPath, High; (3) doc/loom/knowledge/architecture/y.md, ExactSymbol, High; (4) mistakes/z.md, Lexical only, Low; (5) mistakes/w.md, ExactSymbol, Medium; (6) to (9) four more High ExactSymbol mistakes entries; checks the text starts with CAUSES_HEADING, names entries 1, 2 and 6 and no other, is at most 1500 bytes, holds no ESC byte, no raw newline inside an entry line and no backtick in the heading, and shows p1 and f1 on their own indented lines; a pack holding only entry 4 gives the empty string"
          rejects: "a lookup that prints every retrieved entry, so a word match, an architecture note or a weak match appears as a recorded cause, or one that treats only the directory form (or only the tier-1 file) as the mistakes category, ignores the three-entry or 1,500-byte bounds, or prints an entry's heading with a newline in it as report structure"
        - id: a-failed-or-slow-lookup-adds-nothing
          file: loom/src/host_verify/wait_report/causes_contract_tests.rs
          scenario: "causes_from_query(tempdir, 'private_fs::trusted_directory', Duration::from_secs(60)) on a TempDir with no .loom/work returns the empty string without panicking; run_bounded(Duration::from_millis(50), a closure that sleeps 2 seconds and returns 7) returns None in under one second, run_bounded(Duration::from_secs(2), || 7) returns Some(7) and run_bounded over a closure that panics returns None; recorded_causes(work_dir, &[a failed outcome whose summary holds no code-shaped token]) is the empty string"
          rejects: "a lookup that propagates its error out of the report, blocks the report for as long as the retrieval takes, panics the session's check, or prints a heading with no entry"
        - id: contract-output-does-not-change-the-failure-fingerprint
          file: loom/src/host_verify/run_fingerprint/contract_tests.rs
          scenario: "failing_fingerprint(&[outcome], None) for a failed outcome labelled contract:a whose summary is the failure line, OUTPUT_LABEL and a fenced block naming 'thread x (3701442) panicked at target/.tmpAbC123/a.rs:1' equals the fingerprint of the same outcome whose block names 'thread x (2210987) panicked at target/.tmpZyX987/a.rs:1'; and differs from the fingerprint of an outcome whose failure line names another contract"
          rejects: "a fingerprint that hashes the whole summary, so an identical failure that prints another thread id or temporary path counts as a new failure and the run limit of a failing check loop never fires"

    - id: gate-results
      name: "A rerun executes what failed, and a passed check is not run again"
      summary: "A stage keeps the latest result of each acceptance criterion for its whole attempt. After a fix, a gate job runs only the criteria that failed or have no result, and reruns a failed test-runner criterion's failed tests by name; a passed check is not run again, and integration-verify confirms once on its last tree. The kept-pass ledger and the impact gate's vouching are deleted, and the statistics count first, continued, confirming, forced and answered runs."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decisions G-R1 to G-R11 of doc/plans/briefs/tail-and-shape/common.md. Read common.md, then
        this stage's section of the plan (doc/plans/, by heading "Stage: gate-results").
        Use parallel subagents and skills to maximize performance.

        WHAT CHANGES. (G-R1 to G-R3, G-R5 to G-R7) A new record host_verify/results.rs keeps, in
        verification/<stage>/results.json, the latest result of each acceptance criterion of the
        stage attempt with the tree it ran on (HEAD and tree digest), its contract digest, its
        execution identity and how to rerun a failure, plus the merge base and the last job that
        executed every criterion of a full selection. The host child (host_verify/child.rs run_job,
        through child.rs check and child_complete.rs verify) classifies each gate job (First,
        Continued, Confirming, Forced) with results::classify, plans each criterion (Hold, Run,
        RunFailed) with results::plan_checks, reports a held criterion as an outcome with origin
        RunOrigin::Kept and runs the rest through the existing acceptance runner, and after its tree
        check stores what it executed. A completion is a continued run and then the completion
        checks; integration-verify's completion is a confirming run unless the last full run passed
        on that exact HEAD and tree digest. results::forget runs at loom stage reset, at loom stage
        retry and when the daemon creates a new worktree. (G-R4) A failed criterion that is one plain
        test-runner invocation (testrun::rerun::sole_runner_invocation) and whose failed tests the
        adapter named (1 to 50) is rerun by those tests through the new adapter method
        failed_only_argv, which narrows the criterion's own argv for pytest, go-test, jest, vitest,
        cargo-test and cargo-nextest; every other case runs the whole command. (G-R8) The kept-pass
        ledger (host_verify/kept.rs, child_kept.rs, store/kept.rs and their tests), the impact gate's
        vouching (VouchSlot, ImpactOutcome::vouched, impact_tests/reach/vouch.rs and the pass
        bookkeeping only it read) and the adapter methods selection_equivalent and selection_closed
        are deleted. (G-R9) The child writes the job file run-facts.json; history::record_ended adds
        the run class and the wait to each GateRun line; GateStats drops criteria_kept and gains
        runs_first, runs_continued, runs_confirming, runs_forced, runs_answered, wait_secs,
        criteria_held, criteria_answered, held_pass_secs, reruns_by_name, tests_by_name and
        reruns_whole; the web schema and its fixtures follow. Archived statistics records stay
        readable (operator's decisions of 2026-12-20, the one exception to rule 6): GateStats reads
        the retired key and defaults the new counters, and the readers of record.rs and publish.rs
        accept schema versions 1 and 2, give WorkingStats.agy a default filled with zeros, hand the
        record on in the current shape and never rewrite a file; the build writes version 2 only.

        PUBLIC SURFACE (the contract session writes against these; all crate-internal except where
        marked pub; the main agent declares pub(crate) mod results; in host_verify/mod.rs before the
        workers start):
        - crate::host_verify::results (r1), all pub(crate), derives Debug Clone PartialEq Eq Serialize
          Deserialize and deny_unknown_fields on structs: consts RESULTS_FILE "results.json",
          RUN_FACTS_FILE "run-facts.json", FAILED_TEST_CAP 50; struct StageResults { base: String,
          checks: BTreeMap<String, CheckResult>, full: Option<FullRun> }; struct TreeRef { head,
          tree_digest }; struct CheckResult { passed, tree: TreeRef, contract: String, execution:
          Option<String>, rerun: Rerun, job_id }; enum Rerun { Whole, Tests(Vec<String>) }; struct
          FullRun { tree: TreeRef, passed }; enum RunClass { First, Continued, Confirming, Forced,
          Answered } (serde lowercase); enum CheckPlan { Hold(CheckResult), Run, RunFailed(Vec<String>) };
          struct CheckKey { label, contract, execution: Option<String>, holdable: bool }; struct
          ExecutedCheck { key: CheckKey, passed, rerun: Rerun, job_id }; struct RunFacts { class, criteria:
          Vec<CriterionFact> }; struct CriterionFact { label, held_pass: bool, by_name: Option<u32> };
          fn load(work_dir, stage_id, base) -> Result<Option<StageResults>> (None when absent or the base
          differs); fn classify(results: Option<&StageResults>, stage_type: StageType, kind: JobKind,
          tree: &TreeRef, forced: bool) -> RunClass; fn plan_checks(results: Option<&StageResults>, class:
          RunClass, keys: &[CheckKey]) -> Vec<CheckPlan>; fn record(work_dir, stage_id, base, tree: &TreeRef,
          executed: &[ExecutedCheck], every_criterion: bool) -> Result<()>; fn forget(work_dir, stage_id)
          -> Result<()>; fn rerun_for(names: Vec<String>) -> Rerun; fn save_run_facts and load_run_facts
          (work_dir, stage_id, job_id).
        - crate::testrun (r2): TestRunnerAdapter::failed_only_argv(&self, argv: &[String], failed:
          &[String]) -> Option<Vec<String>> (default None); pub mod rerun with pub struct
          SoleInvocation { dir: PathBuf, argv: Vec<String>, adapter: &'static dyn TestRunnerAdapter },
          pub fn sole_runner_invocation(command: &str, cwd: &Path) -> Option<SoleInvocation>, pub fn
          narrowed_command(sole: &SoleInvocation, cwd: &Path, failed: &[String]) -> Option<String>.
        - crate::verify::completion::run_checks(checks, sink) with two arguments, and
          complete_verification_v2::run_v2(checks, target_branch, sink) (r4; no slot parameter).
        - crate::host_verify::history::{GateRun, GateCriterionRun} (r5): GateRun gains class: RunClass
          and waited_secs: i64; GateCriterionRun gains held_pass: bool and by_name: Option<u32>.
        - crate::host_verify::child::run_job(work_dir, stage_id, job_id) -> Result<JobResult> is the
          entry point the contracts drive.
        - Fixtures: crate::host_verify::tests_complete_support::{Fixture, STAGE, SESSION}
          (Fixture::new(StageType::Standard, 2): git repo, stage worktree fx.worktree, executing stage
          owned by SESSION; fx.record(kind, state) builds a job record for the current HEAD and tree
          digest; fx.head()). Set stage.sandbox.command_confinement = Some(CommandConfinement::Inherit)
          with store-free update_stage so the criteria run where bubblewrap cannot start, and write
          every marker file in a TempDir outside the worktree (an untracked file in the worktree
          changes the tree digest). Each contract test function is named after its contract id, each hyphen
          replaced by an underscore.
        - Recorded failing and passing runs of three runners: loom/src/testrun/fixtures/<runner>/one-fail
          and one-pass (.stdout, .stderr, .meta with the exit code) for pytest, go-test and cargo-test.
        Contract file holds only contract tests; write every helper inside the file. The in-crate
        contract file is declared in loom/src/host_verify/mod.rs by the derived scaffold; r3 keeps that
        line.

        WORKERS (the plan's stage section holds the same table):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | r1-record | the record, the rule that classifies a job and plans its checks, the run facts file, forget at reset, retry and new worktree | codex terra | loom/src/host_verify/results.rs, loom/src/host_verify/results_tests.rs, loom/src/host_verify/results_facts.rs, loom/src/commands/stage/state.rs, loom/src/commands/stage/skip_retry.rs, loom/src/orchestrator/core/spawn_setup.rs | every signature of results.rs, pinned in the stage description | doc/plans/briefs/tail-and-shape/gate-results/r1-record.md |
        | r2-rerun-names | failed_only_argv on the adapter trait and its six rules, the one-plain-invocation test, the narrowed command, delete selection_equivalent and selection_closed | codex terra | loom/src/testrun/mod.rs, loom/src/testrun/rerun.rs, loom/src/testrun/rerun_argv.rs, loom/src/testrun/rerun_tests.rs, loom/src/testrun/tests.rs, loom/src/testrun/adapters/cargo_test.rs, loom/src/testrun/adapters/cargo_nextest.rs, loom/src/testrun/adapters/go_test.rs, loom/src/testrun/adapters/jest.rs, loom/src/testrun/adapters/pytest.rs, loom/src/testrun/adapters/vitest.rs, loom/src/testrun/adapters/cargo_test/evidence.rs, loom/src/testrun/adapters/cargo_test/evidence_tests.rs, loom/src/testrun/adapters/cargo_test/closed.rs, loom/src/testrun/adapters/cargo_test/closed_tests.rs | failed_only_argv, sole_runner_invocation, narrowed_command | doc/plans/briefs/tail-and-shape/gate-results/r2-rerun-names.md |
        | r3-job-wiring | replace the ledger in the host child by the record: classify, hold, run by name, store, run facts; remove the ledger's callers and its module declarations (r6 deletes its files) | codex sol (why: the check, completion and integration-verify paths share one record whose classification, hold, narrowed rerun and store order must agree with the tree-move and error rules of child.rs, and removing the ledger's callers crosses the same functions) | loom/src/host_verify/child.rs, loom/src/host_verify/child_complete.rs, loom/src/host_verify/child_progress.rs, loom/src/host_verify/child_results.rs, loom/src/host_verify/child_results_tests.rs, loom/src/host_verify/mod.rs, loom/src/host_verify/store.rs, loom/src/host_verify/tests_child_complete.rs, loom/src/host_verify/tests_child.rs, loom/src/host_verify/tests_child_reuse.rs, loom/src/host_verify/child_results_name.rs, loom/tests/host_verification_e2e.rs | results API (r1), rerun API (r2), run_checks without a slot (r4) | doc/plans/briefs/tail-and-shape/gate-results/r3-job-wiring.md |
        | r4-vouch-removal | delete the impact gate's vouching: the slot, the vouched set, vouch.rs and the pass bookkeeping only it read | agy helium | loom/src/verify/completion/mod.rs, loom/src/verify/completion/complete_verification_v2.rs, loom/src/verify/completion/knowledge_contract_tests.rs, loom/src/verify/completion/vouch_slot_tests.rs, loom/src/verify/impact_tests.rs, loom/src/verify/impact_tests_tests.rs, loom/src/verify/impact_tests/reach.rs, loom/src/verify/impact_tests/reach/vouch.rs, loom/src/verify/impact_tests/reach/vouch_tests.rs, loom/src/verify/impact_tests/report.rs, loom/src/verify/impact_tests/report_tests.rs, loom/src/verify/impact_tests/runs.rs, loom/src/verify/impact_tests/runs_tests.rs, loom/src/verify/impact_tests/runs_contract_tests.rs, loom/src/verify/impact_tests/scoped.rs, loom/src/verify/impact_tests/replay.rs, loom/tests/impact_vouch_contracts.rs | run_checks(checks, sink) and run_v2(checks, target_branch, sink) without a slot | doc/plans/briefs/tail-and-shape/gate-results/r4-vouch-removal.md |
        | r5-gate-counters | run facts and wait time on the history line, the new GateStats counters, the web schema and its fixtures | agy helium | loom/src/host_verify/history.rs, loom/src/host_verify/tests_history.rs, loom/src/host_verify/history_contract_tests.rs, loom/src/plan_stats/record.rs, loom/src/plan_stats/gates.rs, loom/src/plan_stats/gates_contract_tests.rs, loom/src/plan_stats/tests_gates.rs, loom/src/plan_stats/tests_files.rs, loom/src/plan_stats/publish.rs, loom/src/plan_stats/tests.rs, loom/src/global_stats/tests.rs, loom/src/commands/status/ui/tui/plan_overview_tests.rs, loom/src/commands/status/web/model_tests_plan_stats.rs, web/src/api/schema-gates.ts, web/src/api/fixtures/plan-stats-snapshot.json, web/src/components/plan-overview/sample-record.ts, web/src/components/plan-overview/gate-time.contract.test.tsx | RunFacts, load_run_facts, RunClass (r1) | doc/plans/briefs/tail-and-shape/gate-results/r5-gate-counters.md |
        | r6-ledger-deletion | delete the kept-pass ledger's whole files; r3 removes the callers, the declarations and the one test of its stored pass | agy helium | loom/src/host_verify/kept.rs, loom/src/host_verify/kept/tests.rs, loom/src/host_verify/child_kept.rs, loom/src/host_verify/child_kept_tests.rs, loom/src/host_verify/store/kept.rs, loom/src/host_verify/tests_kept.rs, loom/src/host_verify/tests_kept_vouched.rs, loom/src/host_verify/kept_contract_tests.rs, loom/src/host_verify/kept_reuse_contract_tests.rs, loom/tests/kept_ledger_contracts.rs | the files of the ledger, listed in r3's brief | doc/plans/briefs/tail-and-shape/gate-results/r6-ledger-deletion.md |
        Briefs are in doc/plans/briefs/tail-and-shape/gate-results/. Before starting any unit, declare pub(crate)
        mod results; in loom/src/host_verify/mod.rs and write loom/src/host_verify/results.rs as one doc
        comment line. Start all six as native units in ONE message, each with its brief's absolute path
        in this worktree: r1 and r2 as codex units (gpt-6.1-terra, effort high), r3 as a codex unit
        (gpt-6.2-sol, effort high), and r4, r5 and r6 as agy units (gemini-helium, effort high). Wait
        with one background loom subagents watch. Name the frozen contract file read-only in every
        prompt. All six start together; r3 and r5 compile against r1's pinned API once r1 returns.
        A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which
        case the unit hands off partial work and the main agent starts the remainder as a new unit
        on the same lane against the partial tree (one concern per unit).
        A failing test or finding in code a codex or agy unit wrote goes to a
        loom-software-engineer fix worker, never back to a native unit. Territories are disjoint; workers never
        spawn subagents. When the last worker returns, check git status --short for edits outside the
        files, run cargo check --manifest-path loom/Cargo.toml --lib --profile test, then loom check
        gate-results --static before the review: it runs the reachable checks.

        INVARIANTS: a held result never stands for a failure; a check executes on every tree whose
        digests differ from its recorded pass; nothing is held across a moved merge base, an amended
        criterion, a forced run or a new attempt; integration-verify completes only on a tree whose
        every criterion executed and passed.

        INTEGRITY: expected events, each because the code a test pinned is deleted. The tests of the
        kept-pass ledger, the impact gate's vouching and the two adapter methods are deleted with
        them (loom/src/host_verify/kept/tests.rs, child_kept_tests.rs, tests_kept.rs,
        tests_kept_vouched.rs, kept_contract_tests.rs, kept_reuse_contract_tests.rs,
        loom/src/verify/completion/vouch_slot_tests.rs, loom/src/verify/impact_tests/reach/vouch_tests.rs,
        runs_contract_tests.rs, loom/src/testrun/adapters/cargo_test/closed_tests.rs,
        loom/tests/kept_ledger_contracts.rs, loom/tests/impact_vouch_contracts.rs): TI-decl-rust and
        TI-assert-rust fall. TI-edit on loom/src/verify/impact_tests_tests.rs, impact_tests/runs_tests.rs
        and impact_tests/report_tests.rs (tests and assertions about the vouched set are deleted),
        loom/src/testrun/adapters/cargo_test/evidence_tests.rs (the three selection_equivalent tests are
        deleted), loom/src/testrun/tests.rs (one selection_equivalent assertion is deleted),
        loom/src/host_verify/tests_child_reuse.rs (one test of the stored kept pass is deleted and the
        cached-pass tests are rewritten for held results), loom/src/host_verify/tests_child.rs (the
        pass-cache tests are rewritten for held results),
        loom/tests/host_verification_e2e.rs (the kept-pass test is rewritten for held results) and
        loom/src/plan_stats/gates_contract_tests.rs and tests_gates.rs (the criteria_kept counter is
        replaced), and loom/src/plan_stats/tests.rs and loom/src/global_stats/tests.rs (one assertion
        each: schema version 1 is read now, so the refused earlier version in each becomes 0).
        Possible TI-ratchet: none; loom/maintainability-baseline.txt has no row for a file
        this stage deletes or shrinks (checked at eb75f61ec). Paste this paragraph into every reviewer
        prompt.

        SIZE: about 100 minutes with one review round, above the 90-minute target (r6 takes the ledger's
        file deletions off r3, which shortens r3 but not the wave): the record, the job paths and the
        ledger's removal are one trust decision over files that compile together; split in two, either
        half would merge a gate that trusts what the other has not built.

        GATE: run loom check gate-results once beside the final review round; fix failures and
        re-check with --criterion <n>.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude
        subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF 'fn stage_base' loom/src/verify/contracts/changes.rs"
          description: "the merge base the record is bound to is where the briefs place it"
      after_stage:
        - command: "test ! -e loom/src/host_verify/child_kept.rs"
          description: "the kept-pass ledger is deleted"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::results"
          timeout_secs: 1200
          stdout_contains: ["a_continued_run_holds_a_pass_and_runs_a_failure ... ok", "a_moved_digest_runs_the_check ... ok", "an_integration_verify_completion_confirms_unless_the_tree_passed_whole ... ok", "more_failed_tests_than_the_cap_run_whole ... ok", "forget_removes_the_record ... ok", "a_continued_run_executes_only_what_failed ... ok", "held_results_survive_a_new_session ... ok", "failed_tests_rerun_by_name_in_any_language ... ok", "integration_verify_confirms_once_on_its_last_tree ... ok", "a_moved_base_or_amended_check_drops_its_result ... ok", "a_forced_run_executes_every_check ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_results"
          timeout_secs: 1200
          stdout_contains: ["a_held_check_is_recorded_as_kept_with_no_command_run ... ok", "a_failed_run_of_one_plain_invocation_records_its_failed_tests ... ok", "a_forced_run_marks_a_pass_it_executed_again ... ok", "a_tree_that_moved_stores_nothing ... ok", "a_knowledge_stage_job_holds_and_stores_nothing ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib testrun::rerun"
          timeout_secs: 1200
          stdout_contains: ["pytest_keeps_its_arguments_and_names_the_node_ids ... ok", "go_test_adds_a_run_pattern ... ok", "jest_and_vitest_add_a_title_pattern ... ok", "cargo_test_appends_exact_names ... ok", "nextest_strips_the_binary_id ... ok", "a_script_or_compound_command_is_not_one_invocation ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::"
          timeout_secs: 1200
          stdout_contains: ["held_pass_seconds_are_zero_outside_forced_and_confirming_runs ... ok", "an_answered_job_counts_as_answered ... ok", "wait_seconds_come_from_queue_and_start ... ok", "a_record_from_before_the_run_classes_still_parses ... ok", "a_version_1_record_reads_in_the_current_shape ... ok", "unknown_keys_and_other_schema_versions_are_refused ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib global_stats::tests"
          timeout_secs: 1200
          stdout_contains: ["plans_are_newest_first_by_end_and_refusals_are_classified ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_history"
          timeout_secs: 1200
          stdout_contains: ["a_run_records_its_class_and_the_seconds_it_waited ... ok", "a_job_with_a_recorded_from_file_is_recorded_as_answered ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::impact_tests"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::completion"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "bun run --cwd web test src/components/plan-overview/gate-time.contract.test.tsx src/api/plan-stats-fixture.test.ts"
          timeout_secs: 600
        - command: "bun run --cwd web typecheck"
          timeout_secs: 600
        - '! rg -n "KeptPasses|VouchSlot|selection_closed|selection_equivalent" loom/src web/src loom/tests'
        - '! rg -n "criteria_kept" web/src'
      files:
        - "loom/src/host_verify/results.rs"
        - "loom/src/host_verify/results_tests.rs"
        - "loom/src/host_verify/results_facts.rs"
        - "loom/src/commands/stage/state.rs"
        - "loom/src/commands/stage/skip_retry.rs"
        - "loom/src/orchestrator/core/spawn_setup.rs"
        - "loom/src/testrun/mod.rs"
        - "loom/src/testrun/rerun.rs"
        - "loom/src/testrun/rerun_argv.rs"
        - "loom/src/testrun/rerun_tests.rs"
        - "loom/src/testrun/tests.rs"
        - "loom/src/testrun/adapters/cargo_test.rs"
        - "loom/src/testrun/adapters/cargo_nextest.rs"
        - "loom/src/testrun/adapters/go_test.rs"
        - "loom/src/testrun/adapters/jest.rs"
        - "loom/src/testrun/adapters/pytest.rs"
        - "loom/src/testrun/adapters/vitest.rs"
        - "loom/src/testrun/adapters/cargo_test/evidence.rs"
        - "loom/src/testrun/adapters/cargo_test/evidence_tests.rs"
        - "loom/src/testrun/adapters/cargo_test/closed.rs"
        - "loom/src/testrun/adapters/cargo_test/closed_tests.rs"
        - "loom/src/host_verify/child.rs"
        - "loom/src/host_verify/child_complete.rs"
        - "loom/src/host_verify/child_progress.rs"
        - "loom/src/host_verify/child_results.rs"
        - "loom/src/host_verify/child_results_tests.rs"
        - "loom/src/host_verify/mod.rs"
        - "loom/src/host_verify/store.rs"
        - "loom/src/host_verify/kept.rs"
        - "loom/src/host_verify/kept/tests.rs"
        - "loom/src/host_verify/child_kept.rs"
        - "loom/src/host_verify/child_kept_tests.rs"
        - "loom/src/host_verify/store/kept.rs"
        - "loom/src/host_verify/tests_kept.rs"
        - "loom/src/host_verify/tests_kept_vouched.rs"
        - "loom/src/host_verify/kept_contract_tests.rs"
        - "loom/src/host_verify/kept_reuse_contract_tests.rs"
        - "loom/src/host_verify/tests_child_reuse.rs"
        - "loom/src/host_verify/tests_child.rs"
        - "loom/src/host_verify/child_results_name.rs"
        - "loom/src/host_verify/tests_child_complete.rs"
        - "loom/tests/kept_ledger_contracts.rs"
        - "loom/tests/host_verification_e2e.rs"
        - "loom/src/verify/completion/mod.rs"
        - "loom/src/verify/completion/complete_verification_v2.rs"
        - "loom/src/verify/completion/knowledge_contract_tests.rs"
        - "loom/src/verify/completion/vouch_slot_tests.rs"
        - "loom/src/verify/impact_tests.rs"
        - "loom/src/verify/impact_tests_tests.rs"
        - "loom/src/verify/impact_tests/reach.rs"
        - "loom/src/verify/impact_tests/reach/vouch.rs"
        - "loom/src/verify/impact_tests/reach/vouch_tests.rs"
        - "loom/src/verify/impact_tests/report.rs"
        - "loom/src/verify/impact_tests/report_tests.rs"
        - "loom/src/verify/impact_tests/runs.rs"
        - "loom/src/verify/impact_tests/runs_tests.rs"
        - "loom/src/verify/impact_tests/runs_contract_tests.rs"
        - "loom/src/verify/impact_tests/scoped.rs"
        - "loom/src/verify/impact_tests/replay.rs"
        - "loom/tests/impact_vouch_contracts.rs"
        - "loom/src/host_verify/history.rs"
        - "loom/src/host_verify/tests_history.rs"
        - "loom/src/host_verify/history_contract_tests.rs"
        - "loom/src/plan_stats/record.rs"
        - "loom/src/plan_stats/gates.rs"
        - "loom/src/plan_stats/gates_contract_tests.rs"
        - "loom/src/plan_stats/tests_gates.rs"
        - "loom/src/plan_stats/tests_files.rs"
        - "loom/src/plan_stats/publish.rs"
        - "loom/src/plan_stats/tests.rs"
        - "loom/src/global_stats/tests.rs"
        - "loom/src/commands/status/ui/tui/plan_overview_tests.rs"
        - "loom/src/commands/status/web/model_tests_plan_stats.rs"
        - "web/src/api/schema-gates.ts"
        - "web/src/api/fixtures/plan-stats-snapshot.json"
        - "web/src/components/plan-overview/sample-record.ts"
        - "web/src/components/plan-overview/gate-time.contract.test.tsx"
        - "loom/src/host_verify/results_contract_tests.rs"
      artifacts:
        - "loom/src/host_verify/results.rs"
        - "loom/src/host_verify/child_results.rs"
        - "loom/src/testrun/rerun.rs"
      reachable:
        - symbol: plan_checks
          from: run_job
          description: "a gate job plans each criterion from the stage's record"
        - symbol: narrowed_command
          from: run_job
          description: "a failed test-runner criterion is rerun by name through its own command"
        - symbol: load_run_facts
          from: tick_host_jobs
          description: "the daemon's history line reads the job's run facts"
      wiring:
        - source: "loom/src/commands/stage/state.rs"
          pattern: "results::forget("
          literal: true
          description: "loom stage reset drops the recorded results"
        - source: "loom/src/commands/stage/skip_retry.rs"
          pattern: "results::forget("
          literal: true
          description: "loom stage retry drops the recorded results"
        - source: "loom/src/orchestrator/core/spawn_setup.rs"
          pattern: "results::forget("
          literal: true
          description: "a new worktree drops the recorded results"
      contracts:
        - id: a-continued-run-executes-only-what-failed
          file: loom/src/host_verify/results_contract_tests.rs
          scenario: "tests_complete_support::Fixture::new(StageType::Standard, 2) with stage.sandbox.command_confinement set to Some(CommandConfinement::Inherit) (update_stage) and six Simple acceptance criteria; criterion i appends the line c<i> to a marker file in a TempDir outside the worktree, and criterion 3 also runs 'test -f fixed' so it fails; run a Check job (fx.record(JobKind::Check, JobState::Running), child::run_job): criterion 3 fails and the marker holds six lines; write the file fixed into fx.worktree, run a second Check job on the new tree; checks that in the second result the outcomes acceptance-0, 1, 2, 4 and 5 have origin Some(RunOrigin::Kept), passed and no log, and acceptance-3 has origin Ran and passed (an outcome that is no acceptance criterion, such as test-integrity on a full check, is not asserted), and the marker holds one more line (c3) and no second line of any held criterion"
          rejects: "a job that executes every criterion again after an edit, as the stage base does, or one that holds a criterion whose recorded result failed"
        - id: held-results-survive-a-new-session
          file: loom/src/host_verify/results_contract_tests.rs
          scenario: "the same six criteria and first job; the second Check job's record names another session_id (session-b, saved with store::save_current before run_job); checks the same five held outcomes with origin Some(RunOrigin::Kept), acceptance-3 executed, and one more marker line"
          rejects: "a record bound to the session id, as the kept-pass ledger was, so that a replaced session, a handoff or a daemon restart starts every criterion again"
        - id: failed-tests-rerun-by-name-in-any-language
          file: loom/src/host_verify/results_contract_tests.rs
          scenario: "three fixtures, one per runner, each with one Simple criterion and command_confinement Inherit: './bin/pytest test_fixture.py -q', './bin/go test ./... -count=1' and './bin/cargo test'; a stub executable at bin/<runner> in the worktree appends its argv to a marker file in a TempDir and prints the recorded run of loom/src/testrun/fixtures/<runner>/one-fail (stdout, stderr and the exit code of its .meta, copied into the worktree by the test) unless its argv holds the narrowing selector (test_fixture.py::test_beta_fails, -run, --exact), when it prints the recorded run of one-pass; run a Check job (the criterion fails), edit a file, run a second Check job; checks the second job's criterion passed and its marker line is './bin/pytest -q test_fixture.py::test_beta_fails', './bin/go test ./... -count=1 -run ^(TestBetaFails)$' and './bin/cargo test -- --exact tests::beta_fails' (the criterion's other arguments kept, the failed test named), and run-facts.json of the second job names by_name Some(1); then with the stub printing 'error' and exit 1 in place of the recorded failure (no test named) the second job's marker line is the criterion's original command"
          rejects: "a rerun that drops the criterion's package or flags, one that works only for Rust, or one that narrows when no test was named"
        - id: integration-verify-confirms-once-on-its-last-tree
          file: loom/src/host_verify/results_contract_tests.rs
          scenario: "Fixture::new(StageType::IntegrationVerify, 2) with command_confinement Inherit and three Simple criteria that append c<i> to a marker file outside the worktree, criterion 1 also running 'test -f fixed'; a Check job fails criterion 1; write fixed; a second Check job executes criterion 1 only (marker gains c1) and passes; commit the tree in fx.worktree and run a Complete job (kind JobKind::Complete) on the clean HEAD: checks it executes all three criteria (marker gains c0, c1 and c2 and every acceptance outcome has origin Ran); then a second Complete job on the same HEAD and tree digest: checks its three acceptance outcomes have origin Some(RunOrigin::Kept) and passed, and the marker is unchanged. Before each Complete job the test records a clean review round at the committed tree (fx.record_review(false)), because the stage is plan version 2; the contract asserts the acceptance outcomes and the marker, not the job's other checks"
          rejects: "a completion that trusts the held passes in integration-verify, or one that runs the suite again on an unchanged tree whose last full run passed"
        - id: a-moved-base-or-amended-check-drops-its-result
          file: loom/src/host_verify/results_contract_tests.rs
          scenario: "on three fresh Standard fixtures with two criteria that append c<i> to a marker file and a first Check job that passes both: (a) update_stage replaces criterion 0's command by one that appends a different line, write a file, run a Check job; (b) git commit --allow-empty in fx.repo on main (the stage's target) then git merge main in fx.worktree so the merge base moves, run a Check job; (c) results::forget(&fx.work_dir, STAGE), write a file, run a Check job; checks in (a) criterion 0 executes (the new marker line appears) and criterion 1 is held, in (b) and (c) both criteria execute again"
          rejects: "a record keyed on the criterion's label alone, or one kept across a moved merge base or a new attempt"
        - id: a-forced-run-executes-every-check
          file: loom/src/host_verify/results_contract_tests.rs
          scenario: "the six-criterion fixture after a first Check job that passed every criterion; a second Check job whose record has cache CachePolicy::Refresh (as loom check --rerun sends; fx.record builds the record with Use, so set record.cache and store::save_current it before run_job) on the same tree: checks every acceptance outcome has origin Ran, the marker gains six lines and run-facts.json of that job has class forced and held_pass true for each criterion; a third Check job with criteria Some(vec![2]) and cache Use: checks acceptance-2 has origin Some(RunOrigin::Kept) and the marker is unchanged"
          rejects: "a record that ignores --rerun and --no-cache, or a selection with --criterion that bypasses the record"

    - id: gate-autorun
      name: "The gate starts itself and answers an unchanged tree"
      summary: "When the last worker of a stage returns, the daemon submits the stage's gate job by itself (integration-verify: one quiet period after its session starts). The job is a first or a continued run by the stage's record. A check or completion on a tree that has not changed returns the recorded result instead of running again, and loom check no longer refuses a second full check after a review round."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decisions C1, C2 and C3 of doc/plans/briefs/tail-and-shape/common.md. Read common.md, then
        this stage's section of the plan (doc/plans/, by heading "Stage: gate-autorun"). This stage owns
        asking: the tick, the quiet predicate, the submission, the answer to an unchanged tree and the
        three removed refusals. Stage gate-results (beside this one) owns what a job executes; the
        request keeps its shape and the job reads the record and decides.
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        WHAT CHANGES. (C1) The daemon's tick (orchestrator/core/host_jobs.rs::tick_host_jobs) runs
        a new child module gate_autorun: for each live stage session of a standard stage whose
        writing subagents and native units have all returned, and for each new integration-verify
        session once it has been quiet for 90 seconds, it reads HEAD and the tree digest of the worktree and, unless the last ended full
        check ran on that HEAD, digest and gate inputs, submits the stage's gate job (a Check job with no criterion selection, a first run or a
        continued run by the record) whose request ids
        start "autorun-" and whose session is the stage session. It never submits while any job of
        the stage is live, waits until no writer has been out for 90 seconds and none started in
        that time (the quiet period, measured from the first tick that saw the stage quiet and kept
        in verification/<stage>/autorun-quiet.json), cancels only its own check when a writer
        starts, and submits once per quiet point (a marker in verification/<stage>/autorun.json that
        names the job it submitted; a quiet point whose job ended Interrupted, or Cancelled before a
        session request joined it, is decided again). A daemon check that fails while no session
        request has joined it is not charged to the failed-run budget (host_verify/churn.rs
        charge_check); a session that joins it or reads its result is charged once. (C2) Every ended Check and
        Complete job whose result has no pipeline error is recorded per kind and selection in
        verification/<stage>/recorded-<key>.json with the gate inputs it ran under. A request that
        meets no live job and matches a record on kind, selection, HEAD, tree digest and gate inputs,
        under the cache policy Use, is answered by a new terminal job carrying the recorded result
        (Submission::Joined), which the daemon applies on its next tick like any ended job; the
        session prints "Recorded: nothing ran. ..." after the report. loom check --rerun (new) and
        --no-cache send CachePolicy::Refresh and always run. (C3) commands/verify_timing.rs keeps
        only the refusal while a writing worker of the session is out (exit 3, --force); the round
        refusal, integration-verify's no-clean-round refusal and its reviewer-out refusal go.
        Read-only agent types never hold the gate: loom-code-reviewer, loom-logic-prober, Explore,
        loom-advisor.

        PUBLIC SURFACE (the contract session writes against these; all crate-internal):
        - crate::host_verify::submit::{submit, submit_contracts, submit_at_base, Submission,
          SubmitRequest} exist at the stage base. SubmitRequest { stage_id, session_id, request_id, kind,
          head, tree_digest, cache, criteria: Option<Vec<usize>> }. Submission { Queued(JobRecord),
          Joined(JobRecord), Waiting { pending, behind }, Superseded { cancelled, queued },
          Refused(String) }. After this stage a request answered from the record returns
          Submission::Joined(record) with record.state terminal (Passed or Failed), a new id,
          requests == vec![request_id], and the current slot holding that record.
        - crate::host_verify::store::{save_current, load_current, save_result, load_result,
          load_job_file, save_job_file} exist at the stage base; save_result(work_dir, stage_id, &JobResult).
        - crate::host_verify::submit::recorded (new, pub(crate) mod declared from submit.rs, file host_verify/submit_recorded.rs): pub(crate) fn remember_run(work_dir:
          &Path, record: &JobRecord) -> anyhow::Result<()> records an ended job when its result has
          no error and its gate inputs did not change since it was queued; pub(crate) fn
          gate_inputs(stage: &Stage, work_dir: &Path) -> anyhow::Result<String>; pub(crate) const
          RECORDED_FROM_FILE: &str = "recorded-from" (the answer's job file, JSON
          {"job_id": <source job id>, "finished_at": <time or null>}). Gate inputs cover
          effective_policy_hash, the bytes of <work_dir>/reviews/<stage>/integrity.json and
          impact.json, the commit the stage's target branch names (none when the state root has no
          repository), and the stage's memory journal <work_dir>/memory/<stage>.md (every journal for
          a knowledge-distill stage). submit notes them as the job file "gate-inputs" when it queues a job, so a
          job whose stage record could not be loaded at submission is never recorded.
        - crate::host_verify::submit::quiet (new, pub(crate) mod declared from submit.rs, file host_verify/submit_quiet.rs), all pub(crate):
          const AUTORUN_REQUEST_PREFIX: &str = "autorun-";
          enum AutorunKind { Standard, IntegrationVerify };
          struct AutorunMarker { session_id: String, quiet_key: String, job_id: Option<String> }
          (pub(crate) fields);
          struct AutorunView<'a> { kind: AutorunKind, session_id: &'a str, writing: bool,
          started: bool, settled: bool, quiet_key: &'a str, marker: Option<&'a AutorunMarker>,
          live: Option<&'a JobRecord> } (pub(crate) fields, Clone, Copy); settled is true once no
          writer has been out for QUIET_PERIOD_SECS (const, 90) under one quiet key;
          enum AutorunAction { Wait, CancelOwn, Evaluate } (PartialEq, Debug);
          fn decide_autorun(view: &AutorunView<'_>) -> AutorunAction, whose rules are: writing
          gives CancelOwn when live is a non-terminal Check every request id of which starts with
          AUTORUN_REQUEST_PREFIX, else Wait; otherwise any live job gives Wait; otherwise fresh
          means no marker or a marker whose session_id or quiet_key differs from the view's;
          Standard gives Evaluate when started, settled and fresh; IntegrationVerify gives Evaluate
          when settled and fresh; everything else Wait;
          fn submit_if_idle(work_dir: &Path, request: &SubmitRequest<'_>, now: DateTime<Utc>) ->
          anyhow::Result<Option<JobRecord>>: Ok(None) while the stage's current or waiting job is
          live, else the job submit queued;
          fn tree_writers(work_dir: &Path, stage_id: &str, session_id: &str) -> TreeWriters;
          settled_quiet, marker_holds and requested_only_by_autorun, whose signatures f1's brief pins.
        - The loom check binary in a stage session (loom/tests/host_job_fixture, as
          loom/tests/check_timing_contracts.rs drives it): a refusal exits 3 before any ticket;
          a relayed request prints "Host job: requested (check, " first and exits 0.
        - Fixtures: crate::host_verify::tests_complete_support::{Fixture, STAGE, SESSION}
          (Fixture::new(StageType::Standard, 2): git repo, stage worktree fx.worktree, executing
          stage owned by SESSION, plan and config; fx.head()); digest via
          crate::host_verify::digest::tree_digest(&fx.worktree). A finished job: submit, then set
          state, started_at and finished_at and store::save_current, then store::save_result.
        Contract files hold only contract tests; write every helper inside the file. The two
        in-crate contract files are loom/src/host_verify/submit/recorded_contract_tests.rs and
        loom/src/host_verify/submit/autorun_contract_tests.rs; the derived scaffold declares them
        in loom/src/host_verify/submit.rs (f3 owns that file and keeps the lines). Before f1
        starts, the main agent writes into submit.rs the two lines #[path = "submit_quiet.rs"]
        pub(crate) mod quiet; and #[path = "submit_recorded.rs"] pub(crate) mod recorded;, into
        loom/src/orchestrator/core/host_jobs.rs the line #[path = "gate_autorun.rs"] mod
        gate_autorun;, and creates submit_quiet.rs, submit_recorded.rs and gate_autorun.rs empty.
        host_verify/mod.rs belongs to stage gate-results; this stage never edits it.

        WORKERS (the plan's stage section holds the same table):
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | f1-gate-foundation | writer predicate, autorun decision and marker, recorded-run store and lookup (about 20 min) | codex terra | loom/src/host_verify/submit_quiet.rs, loom/src/host_verify/submit_quiet_tests.rs, loom/src/host_verify/submit_recorded.rs, loom/src/host_verify/submit_recorded_tests.rs | every signature of submit::quiet and submit::recorded, pinned in the stage description | doc/plans/briefs/tail-and-shape/gate-autorun/f1-gate-foundation.md |
        | f2-timing-refusals | delete two refusals and the reviewer refusal, keep the worker refusal on the new predicate, add --rerun, correct the check texts (about 20 min) | codex terra | loom/src/commands/verify_timing.rs, loom/src/commands/verify_timing_tests.rs, loom/src/commands/verify_timing_iv_tests.rs, loom/src/commands/verify_selection.rs, loom/src/commands/verify_relay.rs, loom/src/commands/verify.rs, loom/src/host_verify/tests_child_base.rs, loom/tests/check_timing_contracts.rs, loom/tests/check_timing_rule_contracts.rs | tree_writers, workers_out | doc/plans/briefs/tail-and-shape/gate-autorun/f2-timing-refusals.md |
        | f3-recorded-reuse | answer a request from the recorded run inside submit; correct one doc comment in submit_coverage.rs (about 25 min) | codex sol (why: the answer is written inside submit's stage lock and must leave the job files, the result and the current slot in an order the runner, apply_pending and the session's find_job all accept, and must charge no retry budget) | loom/src/host_verify/submit.rs, loom/src/host_verify/submit_answer_tests.rs, loom/src/host_verify/submit_coverage.rs | recorded_answer, persist_recorded_answer, note_gate_inputs | doc/plans/briefs/tail-and-shape/gate-autorun/f3-recorded-reuse.md |
        | f4-autorun-tick | run the decision for each stage: the per-stage module and its tests (about 28 min) | agy neon (why: the decision runs against worker starts that arrive between ticks and against the session's own requests, and its tests need a git worktree fixture and the subagent ledgers) | loom/src/orchestrator/core/gate_autorun.rs, loom/src/orchestrator/core/gate_autorun_tests.rs | decide_autorun, settled_quiet, marker_holds, submit_if_idle, cancel_own_autorun, tree_writers, last_full_check, gate_inputs | doc/plans/briefs/tail-and-shape/gate-autorun/f4-autorun-tick.md |
        | f5-recorded-line | print the Recorded line; charge the first answer to an unjoined daemon failure once (about 25 min) | agy helium | loom/src/host_verify/wait.rs, loom/src/host_verify/wait_state.rs, loom/src/host_verify/tests_wait_recorded.rs, loom/src/host_verify/churn.rs, loom/src/host_verify/churn_tests.rs | recorded_line, requested_only_by_autorun | doc/plans/briefs/tail-and-shape/gate-autorun/f5-recorded-line.md |
        | f6-tick-wiring | call the decision from the tick, remember every ended job, record each answered job in the gate history once (about 20 min) | agy helium | loom/src/orchestrator/core/host_jobs.rs, loom/src/orchestrator/core/host_jobs_tests.rs | autorun_gates, remember_run, RECORDED_FROM_FILE | doc/plans/briefs/tail-and-shape/gate-autorun/f6-tick-wiring.md |
        Briefs are in doc/plans/briefs/tail-and-shape/gate-autorun/; hand each native unit its
        brief's absolute path in this worktree. BEFORE anything starts, the main agent writes the
        three declaration lines named above and the three empty files, and checks that the crate
        still compiles (cargo check --manifest-path loom/Cargo.toml --lib). Start all six native units in
        ONE message: f1-gate-foundation and f2-timing-refusals as codex units (gpt-6.1-terra, effort
        high), f3-recorded-reuse as a codex unit (gpt-6.2-sol, effort high), f4-autorun-tick as an agy
        unit (gemini-4-neon, effort medium), f5-recorded-line and f6-tick-wiring as agy units
        (gemini-helium, effort high); f2 and each of f3 to f6 are queued with
        --after codex:f1-gate-foundation once f1 is admitted, so they start when f1 returns. Wait
        with one background loom subagents watch. When f1 returns, check git status --short for edits
        outside its files and run cargo test --manifest-path loom/Cargo.toml --lib
        host_verify::submit::quiet and --lib host_verify::submit::recorded. Name the
        three frozen contract files read-only in every prompt.
        A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which
        case the unit hands off partial work and the main agent starts the remainder as a new unit
        on the same lane against the partial tree (one concern per unit).
        A failing test or finding in code a codex or agy unit wrote goes to a loom-software-engineer fix
        worker, never back to a native unit. Territories
        f6 link only once both have returned (f6 calls f4's autorun_gates), so the main agent
        compiles then and runs the tests those two could not run. After the last worker, run loom
        check gate-autorun --static before the review: it runs the reachable checks.

        INVARIANTS: a result is returned only for the HEAD, tree digest and gate inputs it ran on
        (the gate inputs include the target branch's commit and the stage's memory journal), and never
        one whose run reported a pipeline error; the daemon never starts a gate job while a writer is
        out, nor before no writer has been out for 90 seconds, and cancels its own unjoined job
        when a writer starts; its request never names a selection, so the job decides first run or
        continued run from the record; a joined check whose tree moves ends with an error (host_verify/child.rs
        JobTree::differences), so no result is recorded for it; the session refusal of a check while
        a writer is out stays; a daemon-started job never cancels or supersedes any job (it submits
        only to an idle stage) and the daemon cancels only a check every request of which is its own;
        one stage never has two live jobs, and a request that meets a live covering job joins it; a
        daemon check that fails while no session request joined it is not charged to the failed-run
        budget, and is charged once when a session joins it or reads its result; a recorded answer
        charges and clears nothing its source was charged for; --rerun and --no-cache always run;
        reviewers, the logic prober, Explore and the advisor never hold or trigger the gate; the
        gate's start is decided once per quiet point, and again for a quiet point whose daemon check
        ended Interrupted or was cancelled before a session joined it.

        INTEGRITY: expected events. TI-edit on loom/src/commands/verify_timing_tests.rs (the tests
        of the round refusal and of the reviewer handback round rule are deleted; the next-step
        assertions follow the new texts), on loom/src/commands/verify_timing_iv_tests.rs (the
        review-order tests are deleted), on loom/tests/check_timing_contracts.rs (the three
        round-refusal tests are deleted) and on loom/tests/check_timing_rule_contracts.rs (the
        file is deleted: every check in it pins a deleted refusal or is repeated in
        check_timing_contracts.rs and check_timing_gate_contracts.rs). Possible TI-decl-rust and
        TI-assert-rust if the counts fall. The rerun: false field added to the CheckArgs literal
        in loom/src/host_verify/tests_child_base.rs changes no assertion. Paste this paragraph
        into every reviewer prompt.

        SIZE: about 98 minutes with one review round (f1 about 20, the widest of the six-worker wave about 28,
        the main agent's compile and seam fixes about 5, the logic probe about 10, one review round about
        15 and its fixes about 10, the gate about 10), above the 90-minute target: the submission state
        machine, the recorded store and the tick decision are one trust decision over files that
        compile together; a second stage would add a whole stage lifecycle to the plan. No worker
        passes about 30 minutes.

        GATE: run loom check gate-autorun once beside the final review round; fix failures and
        re-check with --criterion <n>.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude
        subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      before_stage:
        - command: "rg -qF 'fn tree_digest' loom/src/host_verify/digest.rs"
          description: "the tree digest the recorded results key on is where the briefs place it"
      after_stage:
        - command: "loom/target/debug/loom check --help | rg -qF -- '--rerun'"
          description: "the built binary offers loom check --rerun"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit"
          timeout_secs: 1200
          stdout_contains: ["read_only_agents_out_are_not_writing ... ok", "an_engineer_out_is_writing_and_named ... ok", "a_stop_after_the_latest_start_returns_the_writer ... ok", "the_quiet_key_changes_when_a_writer_starts_again ... ok", "an_active_native_unit_is_writing ... ok", "decide_autorun_follows_its_rules ... ok", "the_quiet_period_starts_at_the_first_quiet_observation ... ok", "a_new_writer_start_restarts_the_quiet_period ... ok", "a_marker_of_an_interrupted_or_unjoined_cancelled_job_no_longer_holds ... ok", "cancel_own_autorun_cancels_only_a_daemon_check ... ok", "submit_if_idle_queues_only_on_an_idle_stage ... ok", "the_marker_round_trips_and_is_none_when_absent ... ok", "keys_name_kind_and_selection ... ok", "the_recorded_from_file_name_is_a_seam ... ok", "a_finished_full_check_is_remembered ... ok", "an_error_result_is_not_remembered ... ok", "a_job_without_noted_inputs_is_not_remembered ... ok", "inputs_that_moved_during_the_run_are_not_remembered ... ok", "an_older_submission_does_not_replace_a_newer_one ... ok", "the_answer_needs_the_same_head_tree_selection_and_inputs ... ok", "the_answer_is_terminal_and_keeps_the_source_order ... ok", "the_recorded_line_names_the_source_and_the_command ... ok", "gate_inputs_change_with_a_memory_note_and_a_target_move ... ok", "gate_inputs_of_a_bare_state_root_have_no_target_tip ... ok", "the_answer_carries_the_source_logs ... ok", "a_missing_source_log_is_dropped_from_the_answer ... ok", "a_full_check_on_an_unchanged_tree_is_answered_without_a_run ... ok", "a_criterion_check_is_answered_only_by_the_same_selection ... ok", "a_contracts_or_at_base_check_is_never_answered ... ok", "a_request_meeting_a_live_job_follows_the_live_rules ... ok", "an_answered_completion_charges_no_failed_run ... ok", "an_answered_passing_completion_is_applied ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_submit"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::tests_wait"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::wait"
          timeout_secs: 1200
          stdout_contains: ["a_recorded_answer_prints_the_recorded_line_after_the_report ... ok", "a_fresh_result_prints_no_recorded_line ... ok", "a_recorded_failure_prints_the_acceptance_excerpt_of_its_source ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::host_jobs"
          timeout_secs: 1200
          stdout_contains: ["a_returned_writer_gets_one_full_check ... ok", "an_answered_job_reaches_the_gate_history_once ... ok", "a_job_the_runner_ended_is_remembered_for_the_unchanged_tree ... ok", "a_writer_out_submits_nothing ... ok", "a_writer_starting_cancels_the_daemon_check ... ok", "a_session_joined_check_is_not_cancelled ... ok", "a_tree_already_checked_is_not_checked_again ... ok", "an_integration_verify_session_gets_its_check_without_workers ... ok", "a_standard_stage_without_writers_gets_nothing ... ok", "a_stage_writing_its_contracts_gets_nothing ... ok", "a_stage_of_another_session_gets_nothing ... ok", "the_gate_waits_the_quiet_period_after_the_last_return ... ok", "a_writer_starting_inside_the_quiet_period_restarts_it ... ok", "an_interrupted_autorun_is_submitted_again ... ok", "an_own_cancelled_autorun_is_submitted_again_but_a_joined_one_is_not ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::apply::churn"
          timeout_secs: 1200
          stdout_contains: ["an_unjoined_daemon_check_that_fails_is_not_charged ... ok", "a_daemon_check_a_session_joined_is_charged ... ok", "the_first_answer_to_an_unjoined_daemon_failure_is_charged_once ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::verify::timing"
          timeout_secs: 1200
          stdout_contains: ["a_recorded_round_does_not_refuse_a_full_check ... ok", "force_passes_the_worker_refusal ... ok", "a_passed_full_check_says_the_result_is_recorded ... ok", "a_passed_selection_continues_to_the_re_review ... ok", "a_logic_prober_or_explorer_out_does_not_refuse ... ok", "rerun_and_no_cache_each_force_a_run ... ok", "a_worker_out_refuses_a_full_check ... ok", "a_full_check_without_a_round_is_requested ... ok", "a_reviewer_out_does_not_refuse_a_full_check ... ok", "an_open_finding_does_not_refuse_a_full_check ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::verdict_wait"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib subagent_lifecycle::claude_running"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test check_timing_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_verification_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test host_verification_e2e"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test daemon_completion_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
      files:
        - "loom/src/host_verify/submit_quiet.rs"
        - "loom/src/host_verify/submit_quiet_tests.rs"
        - "loom/src/host_verify/submit_recorded.rs"
        - "loom/src/host_verify/submit_recorded_tests.rs"
        - "loom/src/host_verify/submit.rs"
        - "loom/src/host_verify/submit_answer_tests.rs"
        - "loom/src/host_verify/submit_coverage.rs"
        - "loom/src/host_verify/wait.rs"
        - "loom/src/host_verify/wait_state.rs"
        - "loom/src/host_verify/tests_wait_recorded.rs"
        - "loom/src/host_verify/tests_child_base.rs"
        - "loom/src/host_verify/submit/recorded_contract_tests.rs"
        - "loom/src/host_verify/submit/autorun_contract_tests.rs"
        - "loom/src/commands/verify_timing.rs"
        - "loom/src/commands/verify_timing_tests.rs"
        - "loom/src/commands/verify_timing_iv_tests.rs"
        - "loom/src/commands/verify_selection.rs"
        - "loom/src/commands/verify_relay.rs"
        - "loom/src/commands/verify.rs"
        - "loom/src/orchestrator/core/host_jobs.rs"
        - "loom/src/orchestrator/core/host_jobs_tests.rs"
        - "loom/src/orchestrator/core/gate_autorun.rs"
        - "loom/src/orchestrator/core/gate_autorun_tests.rs"
        - "loom/src/host_verify/churn.rs"
        - "loom/src/host_verify/churn_tests.rs"
        - "loom/tests/check_timing_contracts.rs"
        - "loom/tests/check_timing_rule_contracts.rs"
        - "loom/tests/check_timing_gate_contracts.rs"
      artifacts:
        - "loom/src/host_verify/submit_quiet.rs"
        - "loom/src/host_verify/submit_recorded.rs"
        - "loom/src/orchestrator/core/gate_autorun.rs"
      reachable:
        - symbol: recorded_answer
          from: apply_check
          description: "a relayed check that meets no live job is answered from the recorded run inside submit"
        - symbol: remember_run
          from: tick_host_jobs
          description: "the daemon records every gate job the runner ended"
        - symbol: autorun_stage
          from: tick_host_jobs
          description: "the daemon tick decides each stage's own gate job"
        - symbol: tree_writers
          from: request_or_wait
          description: "the session refusal reads the shared writer predicate"
        - symbol: record_answered
          from: tick_host_jobs
          description: "the daemon records each answered job in the gate history once"
        - symbol: recorded_line
          from: wait_or_request
          description: "the session report marks a recorded result"
      wiring:
        - source: "loom/src/commands/verify_selection.rs"
          pattern: "self.no_cache || self.rerun"
          literal: true
          description: "--rerun and --no-cache each force a run, in one place"
        - source: "loom/src/commands/verify_relay.rs"
          pattern: "args.forces_run()"
          literal: true
          description: "loom check --rerun reaches the request's cache policy in a session"
        - source: "loom/src/commands/verify.rs"
          pattern: "cache_policy_for(args.forces_run())"
          literal: true
          description: "loom check --rerun reaches the cache policy outside a session"
      contracts:
        - id: recorded-failure-not-returned-for-changed-tree
          file: loom/src/host_verify/submit/recorded_contract_tests.rs
          scenario: "tests_complete_support::Fixture::new(StageType::Standard, 2); submit a full Check (kind Check, criteria None, cache Use, head fx.head(), tree_digest digest::tree_digest(&fx.worktree)); mark the queued record Failed with started_at and finished_at set (store::save_current) and save a JobResult for it with one failed outcome acceptance-0 and error None (store::save_result); call submit::recorded::remember_run; write a new file into fx.worktree, recompute the digest, submit a full Check with a new request id; checks the submission is Submission::Queued with a Queued record"
          rejects: "a recorded-result lookup keyed by stage, kind and selection, or by HEAD alone, that returns the stored failure for a tree that changed after the run"
        - id: recorded-result-not-returned-after-gate-inputs-change
          file: loom/src/host_verify/submit/recorded_contract_tests.rs
          scenario: "the same recorded failure; without touching the tree, write the bytes {} to <work_dir>/reviews/<STAGE>/integrity.json (creating the directories); submit a full Check with the same HEAD and digest and a new request id; checks the submission is Submission::Queued"
          rejects: "a lookup that compares HEAD and tree digest only, so a failure recorded before an accepted integrity event, an amended criterion or a re-freeze is returned after it"
        - id: recorded-completion-not-returned-after-memory-note-or-target-move
          file: loom/src/host_verify/submit/recorded_contract_tests.rs
          scenario: "tests_complete_support::Fixture::new(StageType::Standard, 2); submit a completion (kind Complete, criteria None, cache Use, head fx.head(), tree_digest digest::tree_digest(&fx.worktree)); mark it Failed with started_at and finished_at set (store::save_current), save a JobResult for it with one failed outcome acceptance-0 and error None (store::save_result), call submit::recorded::remember_run; append the line '- note: x' to <work_dir>/memory/<STAGE>.md (creating the directory and file); submit a completion with the same HEAD and digest and a new request id; checks the submission is Submission::Queued. Then, on a fresh fixture with the same recorded failed completion, run git commit -q --allow-empty -m moved in fx.repo (its checked-out branch main is the stage's target, base_branch in config.toml) and submit a completion with the same HEAD and digest and a new request id; checks the submission is Submission::Queued"
          rejects: "a recorded-result key that leaves out the stage's memory journal or the target branch's commit, so loom stage complete returns a failure of the unwired-files or knowledge check after the memory note or the sibling merge that would make it pass"
        - id: recorded-result-returned-for-unchanged-tree
          file: loom/src/host_verify/submit/recorded_contract_tests.rs
          scenario: "the same recorded failure; submit a full Check with the same HEAD and digest and request id r2; checks the submission is Submission::Joined(record) with record.state Failed, record.id different from the source id, record.requests == [r2]; store::load_current returns that record; store::load_result for record.id has the source result's criteria with the same outcome origins (a source outcome with origin Kept stays Kept, as stage gate-results reports a held check); store::load_job_file(work_dir, STAGE, &record.id, submit::recorded::RECORDED_FROM_FILE) is Some and its JSON job_id is the source id"
          rejects: "an implementation that queues a new run for an unchanged tree, or answers with the source job's own record, whose directory a later submission prunes"
        - id: forced-request-runs-despite-record
          file: loom/src/host_verify/submit/recorded_contract_tests.rs
          scenario: "the same recorded failure; submit a full Check with the same HEAD and digest but cache CachePolicy::Refresh; checks the submission is Submission::Queued"
          rejects: "a lookup that ignores the request's cache policy, so loom check --rerun and --no-cache return the stored failure"
        - id: autorun-holds-while-a-writer-is-out
          file: loom/src/host_verify/submit/autorun_contract_tests.rs
          scenario: "decide_autorun with kind Standard, writing true, started true, settled true, quiet_key k1, marker None: with live None it is Wait; with live a Running Check record whose requests are [autorun-1] it is CancelOwn; with live a Running Check whose requests are [autorun-1, r1] it is Wait; with live a Queued Complete record whose requests are [autorun-2] it is Wait"
          rejects: "a decision that starts the gate whenever no job is live, ignoring an outstanding writer, or that cancels a check a session joined or a completion"
        - id: autorun-submits-once-per-quiet-point
          file: loom/src/host_verify/submit/autorun_contract_tests.rs
          scenario: "decide_autorun with writing false and live None (settled true unless stated; every marker has job_id None): Standard, started true, marker None is Evaluate; the same with settled false is Wait; the same with marker {session_id equal, quiet_key equal} is Wait; with a marker of another quiet_key, and with a marker of another session_id, it is Evaluate; Standard with started false and marker None is Wait; IntegrationVerify with started false and marker None is Evaluate, and Wait with settled false; IntegrationVerify with a marker of the same session and key is Wait; Standard, started true, marker None and live a Queued Check of any session is Wait"
          rejects: "a trigger that submits on every tick while the stage stays quiet, that submits in the gap between two waves of workers before the quiet period has passed, that never submits for an integration-verify session that starts no worker, or that submits a standard stage's gate before any worker ran"
        - id: autorun-never-supersedes-a-live-job
          file: loom/src/host_verify/submit/autorun_contract_tests.rs
          scenario: "a temp state root (a .loom/work directory, no stage file); every request carries a head of 40 lowercase hex characters and a tree digest of 64 lowercase hex characters (D1 and D2 are two such digests), which submit requires; submit a Complete request (request c1) and get Queued; submit_if_idle with a full Check request (request autorun-1, another tree digest) is Ok(None) and the current record is still the Complete, Queued; mark it Passed with store::save_current; submit a full Check (request r2, digest D1) and get Queued; submit_if_idle with digest D2 is Ok(None) and the current record is still r2's job, Queued; mark it Passed; submit_if_idle with digest D2 is Ok(Some(record)) with kind Check, criteria None and requests [autorun-1], and store::load_current returns it"
          rejects: "an autorun that submits through submit without checking for a live job, which supersedes the session's check of another tree"
        - id: only-the-worker-refusal-remains
          file: loom/tests/check_timing_gate_contracts.rs
          scenario: "the host_job_fixture of loom/tests (build_fixture(&[\"true\"]), STAGE, SESSION), run as loom/tests/check_timing_contracts.rs runs loom check: with an unscoped review round recorded through loom::verify::review::store::write_round, loom check <STAGE> exits 0 and its output starts with the text Host job: requested (check, ; with the stage made integration-verify (plan_version 2) and no round, the full check is requested; with a starts.jsonl row for loom-logic-prober and no stop it is requested; with a starts.jsonl row for loom-software-engineer and no stop it exits 3, names the worker on stderr and writes no ticket. The file carries its own helpers for the starts.jsonl row (stage_id, loom_session_id equal to SESSION, agent_type, agent_id) and for the review round: those of check_timing_contracts.rs are private to that file"
          rejects: "a change that deletes the worker-out refusal with the review-round refusals, keeps refusing a full check after a review round, or counts the logic prober as a writer"

    - id: plan-shape
      name: "Plan shape, tier reasons and dependency reasons in plan verify"
      summary: "Makes loom plan verify print the shape of a plan (implementation stages, depth, width per level, the loom run -p value and the files each dependency edge shares) makes a worker row above the floor lanes state why in its Tier cell, and makes a dependency that makes a plan deeper than two state its reason in a new dependency_why stage key."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Build decisions D1, D2, D3 and D4 of doc/plans/briefs/tail-and-shape/common.md (the rules and the section for stage plan-shape): loom plan verify prints the shape of the plan, a worker row above the floor lanes states why in its Tier cell, the grouping warning for four or more single-path rows is deleted, and a dependency whose own dependency depends on an implementation stage carries its reason in the stage key dependency_why. Read that file, then your own brief.
        Use parallel subagents and skills to maximize performance.

        PUBLIC SURFACE (the contract session writes loom/tests/plan_shape_contracts.rs against these; every name below is pub):
        - loom::plan_check::report::verify_text(repo_root: Option<&Path>, plan_path: &Path, text: &str) -> VerifyReport. The contracts call it with None and Path::new("PLAN.md"). VerifyReport gains the field shape: Option<loom::plan::schema::PlanShape> (pub, Some when schema validation passes and the dependency graph is acyclic, None otherwise; a lint error found later does not clear it; never in the JSON). Existing fields used: valid, errors, warnings.structural, warnings.total() and warnings.sections().
        - loom::plan::schema::PlanShape { implementation_stages: usize, depth: usize, level_widths: Vec<usize>, run_parallel: usize, default_parallel: usize, edges: Vec<ShapeEdge>, workers: TierCounts }, ShapeEdge { stage: String, depends_on: String, shared: Vec<String>, why: Option<String> } (why is the dependent stage's dependency_why entry for depends_on, trimmed; None when absent or blank), TierCounts { floor: usize, above: usize }, all re-exported from loom::plan::schema, all with pub fields, Debug, Clone, PartialEq and Eq (TierCounts also Copy and Default). level_widths holds the number of implementation stages on each level, level 0 first; depth is its length; run_parallel is its largest entry (0 without implementation stages); default_parallel is OrchestratorConfig::default().max_parallel_sessions, 4 at c24e32a81.
        - An implementation stage is a stage whose detected type is standard. Its level is the longest chain of implementation stages below it, counted through any stage in between (a standard stage that depends on a knowledge stage that depends on a standard stage sits one level above that stage). An edge is a declared dependency of one implementation stage on another; edges follow plan order, then declared dependency order. shared lists, in the dependent stage's files order, each pair of files entries that the overlap warning would call overlapping: an identical pair shows once as the pattern, a prefix overlap shows as "<dependent entry> ~ <dependency entry>" (src/api/** against src/api/mod.rs gives "src/api/** ~ src/api/mod.rs"; a pattern with no literal directory prefix such as **/*.md overlaps every entry).
        - Dependency reasons (D4). StageDefinition gains the optional key dependency_why: a map from a dependency's id to one sentence naming what the stage needs from that dependency's finished work, behaviour its tests call or output its text quotes (BTreeMap<String, String>, omitted when empty, still under deny_unknown_fields). An edge is a declared dependency of an implementation stage B on an implementation stage A; it needs a reason when A has an implementation stage among its transitive dependencies, through any stage in between. A missing or blank (after trimming) entry draws one warning in warnings.structural for the edge, text starting Stage '<B>': depends on stage '<A>', which itself depends on an implementation stage, containing dependency_why and the remedies "State what '<B>' needs from the finished work of '<A>' (behaviour its tests call, or output its text quotes)" and "move the shared file or type into the first stage and drop the dependency"; a dependency_why key of any stage that is no dependency of that stage draws one warning, text starting Stage '<B>': dependency_why names '<X>', which is not a dependency of '<B>'. An edge that needs no reason accepts one silently. The check runs inside the structural preflight (check_file_ownership), so loom plan verify, loom init and --strict see it; the shape block prints each reason beside its edge as (why: <reason>) with control characters stripped.
        - Tier cells. A worker table is a markdown table in a stage description whose header holds the columns Worker, Files owned and exactly one Tier. Its Tier cell is floor when, after removing a trailing (why: <reason>) and one trailing (effort <level>) or (loom-<agent>) note, the words equal, ignoring case, one of: haiku, codex terra, codex luna, agy helium, terra, luna, gpt-6.1-terra, gpt-6-luna, gemini-helium, loom-software-developer. A cell that is not floor and has no (why: <reason>) with a non-blank reason that runs to the final closing parenthesis of the cell draws one warning in warnings.structural, text starting Stage '<id>': worker '<worker>' runs on '<tier words>', above the floor lanes (haiku, codex terra, codex luna, agy helium), and its Tier cell has no '(why: <reason>)'. A reason on a floor row changes nothing. A table without a Tier column, with two Tier columns, or with one row whose cell count differs from the header is never read for tiers (and counted as nothing). TierCounts counts every row with a non-empty Worker cell of the first such table of each stage's description (a later table of the same description is not read), in every stage, once per row whatever its number of paths: floor rows in floor, all other rows in above.
        - A plan fixture for the contracts is a version 1 plan: stages with id, name, summary, stage_type, working_dir ".", files, acceptance ["true"], a knowledge stage with stage_type knowledge and no acceptance, and worker tables inside a description block with the stage's files covering every path a row owns. Do not put a triple-backtick fence inside a plan fixture's description: it ends the metadata fence.
        - Contract files hold only contract tests; each contract is one top-level #[test] fn in loom/tests/plan_shape_contracts.rs named after its id with underscores, so its test name is the function name alone.

        WORKERS: the table below is authoritative, territories are disjoint, workers never spawn subagents, and the frozen contract file loom/tests/plan_shape_contracts.rs is read-only for every worker.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | w1-tier-why | Tier cell: floor test, (why: ...) rule, warning, row counts, preflight call; delete the grouping warning (D3) | codex terra | loom/src/plan/schema/structural_checks/worker_table.rs, loom/src/plan/schema/structural_checks/worker_table/tier.rs (new), loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs (new), loom/src/plan/schema/validation.rs, loom/src/plan/schema/structural_checks/worker_table_tests.rs | pinned tier.rs signatures; D3 deletes check_worker_granularity and its tests | doc/plans/briefs/tail-and-shape/plan-shape/w1-tier-why.md |
        | w2-shape-core | plan_shape: depth, level widths, -p value, edge file overlap, the reason of each edge (D4) | agy helium | loom/src/plan/schema/structural_checks/shape.rs (new), loom/src/plan/schema/structural_checks/shape_tests.rs (new) | pinned PlanShape types, ShapeEdge.why included; models/levels.rs (read-only) | doc/plans/briefs/tail-and-shape/plan-shape/w2-shape-core.md |
        | w3-shape-wiring | report field, checks wiring, re-exports, printer with the reason beside each edge, binary tests | agy helium | loom/src/plan/schema/mod.rs, loom/src/plan_check/report.rs, loom/src/plan_check/checks.rs, loom/src/plan_check/report_tests.rs, loom/src/commands/plan/verify.rs, loom/src/commands/plan/verify/human.rs, loom/src/commands/plan/verify/shape_print.rs (new), loom/src/commands/plan/verify/shape_print_tests.rs (new), loom/src/commands/plan/verify/tests.rs, loom/tests/integration/plan_verify.rs | pinned w1, w2 and w4 signatures; frozen contract file (read-only) | doc/plans/briefs/tail-and-shape/plan-shape/w3-shape-wiring.md |
        | w4-dependency-why | D4: the reason check for deep dependency edges, its call in check_file_ownership, the schema key and its tests | codex terra | loom/src/plan/schema/structural_checks/dependency_why.rs (new), loom/src/plan/schema/structural_checks/dependency_why_tests.rs (new), loom/src/plan/schema/structural_checks.rs, loom/src/plan/schema/types.rs, loom/src/fs/tests_stage_loading_round_trip.rs | pinned check_dependency_reasons signature and the two warning texts; the key is declared by the main agent before any spawn | doc/plans/briefs/tail-and-shape/plan-shape/w4-dependency-why.md |

        FOUNDATION (you, before any spawn; two lines and four files for the three native units to compile beside each other, plus the schema key): in loom/src/plan/schema/structural_checks.rs add "pub(super) mod shape;" and "pub(super) mod dependency_why;" below "pub(super) mod declared_skills;", and "#[cfg(test)] mod shape_tests;" and "#[cfg(test)] mod dependency_why_tests;" below the "#[cfg(test)] mod worker_table_tests;" line; create loom/src/plan/schema/structural_checks/shape.rs, shape_tests.rs, dependency_why.rs and dependency_why_tests.rs, each holding one //! doc line; in loom/src/plan/schema/structural_checks/worker_table.rs add "mod tier;" below the use lines and create worker_table/tier.rs holding one //! doc line. For decision D4 add to StageDefinition in loom/src/plan/schema/types.rs, below consumer_deferred, the field "#[serde(default, skip_serializing_if = "BTreeMap::is_empty")] pub dependency_why: BTreeMap<String, String>," with a doc comment (what the stage needs from that dependency's finished work, behaviour its tests call or output its text quotes, keyed by the dependency's id; asked for on a deep edge; plan metadata that the stage record does not carry) and "use std::collections::BTreeMap;"; and add "dependency_why: BTreeMap::new()," to the StageDefinition literal of build_full_stage_definition in loom/src/fs/tests_stage_loading_round_trip.rs (the only literal that lists every field). Run cargo check --manifest-path loom/Cargo.toml --lib --profile test.

        WAVE 1: start 3 native units in one message, each with the brief's absolute path in this worktree: w1-tier-why and w4-dependency-why as codex units on gpt-6.1-terra at effort high, w2-shape-core as an agy unit on gemini-helium at effort high; in the same message queue w3-shape-wiring as an agy unit on gemini-helium at effort high with --after codex:w1-tier-why --after agy:w2-shape-core --after codex:w4-dependency-why and the brief doc/plans/briefs/tail-and-shape/plan-shape/w3-shape-wiring.md. Wait with one background loom subagents watch. A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which case the unit hands off partial work and the main agent starts the remainder as a new unit on the same lane against the partial tree (one concern per unit). The first three compile with cargo check --manifest-path loom/Cargo.toml --lib --profile test only; after each returns, run git status --short for edits outside its files and run its scoped tests: cargo test --manifest-path loom/Cargo.toml --lib plan::schema::structural_checks:: (it covers worker_table, shape and dependency_why), cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests:: and cargo test --manifest-path loom/Cargo.toml --lib fs::tests_stage_loading_round_trip. A failing test or clippy finding in code a codex or agy unit wrote goes to a loom-software-engineer fix worker, never back to a native unit.
        WAVE 2: w3-shape-wiring starts by itself after the three return.
        Once every worker has returned, run loom check plan-shape --static: it runs the reachable checks, which have no dispute route. A "not reachable from verify_text" gap means a call the graph did not bind; have the fix worker spell the call as the owning brief says and run --static again. The stage's other checks run as the stage signal directs.

        INVARIANTS: loom plan verify adds no warning and no error for the shape of a plan, whatever its depth, width or shared files; the shape's edge files come from the overlap warning's own comparison function, never a copy; a Tier cell is read only from a table with one Tier column and no malformed row; a reason counts only when it is non-blank and closes the cell; the cell is split at an offset taken from an ASCII-only lowercase copy (U+0130 must not panic); the verify JSON document is byte for byte what it was; the -p default shown is the orchestrator's own; a deep edge (its dependency has an implementation stage among its transitive dependencies, through any stage) asks for a non-blank reason and an edge that is not deep never does; a reason is read from the dependent stage's own dependency_why only, and a key that is no dependency warns; the key is declared before any worker starts and never reaches the stage record; the printer strips control characters from a reason. Paste this line into every reviewer prompt.

        INTEGRITY: expected events. TI-edit, and possibly TI-decl-rust and TI-assert-rust, on loom/src/plan/schema/structural_checks/worker_table_tests.rs: decision D3 deletes check_worker_granularity with its three tests (four_or_more_single_path_rows_warn_on_granularity, fewer_than_four_single_path_rows_do_not_warn, a_row_owning_multiple_paths_does_not_count_toward_granularity). No other assertion of an existing test changes. loom/src/commands/plan/verify/tests.rs gains one field in the ran() helper's struct literal (shape: None), and loom/src/fs/tests_stage_loading_round_trip.rs gains one field line in the literal of build_full_stage_definition (dependency_why: BTreeMap::new()) and one new test; neither is an assertion line. Paste this paragraph into every reviewer prompt.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, Claude subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      files:
        - "loom/src/plan/schema/structural_checks/worker_table.rs"
        - "loom/src/plan/schema/structural_checks/worker_table/tier.rs"
        - "loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs"
        - "loom/src/plan/schema/validation.rs"
        - "loom/src/plan/schema/structural_checks/worker_table_tests.rs"
        - "loom/src/plan/schema/structural_checks/shape.rs"
        - "loom/src/plan/schema/structural_checks/shape_tests.rs"
        - "loom/src/plan/schema/structural_checks.rs"
        - "loom/src/plan/schema/structural_checks/dependency_why.rs"
        - "loom/src/plan/schema/structural_checks/dependency_why_tests.rs"
        - "loom/src/plan/schema/types.rs"
        - "loom/src/fs/tests_stage_loading_round_trip.rs"
        - "loom/src/plan/schema/mod.rs"
        - "loom/src/plan_check/report.rs"
        - "loom/src/plan_check/checks.rs"
        - "loom/src/plan_check/report_tests.rs"
        - "loom/src/commands/plan/verify.rs"
        - "loom/src/commands/plan/verify/human.rs"
        - "loom/src/commands/plan/verify/shape_print.rs"
        - "loom/src/commands/plan/verify/shape_print_tests.rs"
        - "loom/src/commands/plan/verify/tests.rs"
        - "loom/tests/integration/plan_verify.rs"
        - "loom/tests/plan_shape_contracts.rs"
      artifacts:
        - "loom/src/plan/schema/structural_checks/worker_table/tier.rs"
        - "loom/src/plan/schema/structural_checks/worker_table/tier_tests.rs"
        - "loom/src/plan/schema/structural_checks/shape.rs"
        - "loom/src/plan/schema/structural_checks/shape_tests.rs"
        - "loom/src/plan/schema/structural_checks/dependency_why.rs"
        - "loom/src/plan/schema/structural_checks/dependency_why_tests.rs"
        - "loom/src/commands/plan/verify/shape_print.rs"
        - "loom/src/commands/plan/verify/shape_print_tests.rs"
      reachable:
        - symbol: plan_shape
          from: verify_text
          description: "verify_text computes the plan shape through the verify checks"
        - symbol: check_worker_tiers
          from: verify_text
          description: "verify_text reports worker rows above the floor lanes that give no reason"
        - symbol: worker_tier_counts
          from: verify_text
          description: "verify_text counts floor rows and rows above for the shape"
        - symbol: check_dependency_reasons
          from: verify_text
          description: "verify_text reports a deep dependency edge that states no reason"
      wiring:
        - source: "loom/src/commands/plan/verify/human.rs"
          pattern: "print_shape(report.shape.as_ref())"
          literal: true
          description: "the human output prints the shape block after the stage levels"
        - source: "loom/src/plan_check/checks.rs"
          pattern: "OrchestratorConfig::default().max_parallel_sessions"
          literal: true
          description: "the -p default in the shape is the orchestrator's own default"
        - source: "loom/src/plan/schema/validation.rs"
          pattern: "check_worker_tiers(stages)"
          literal: true
          description: "the structural preflight reports worker rows above the floor lanes"
        - source: "loom/src/plan/schema/structural_checks.rs"
          pattern: "dependency_why::check_dependency_reasons(stages)"
          literal: true
          description: "the structural preflight reports a deep dependency edge that states no reason"
        - source: "loom/src/commands/plan/verify/shape_print.rs"
          pattern: "why_text(edge.why.as_deref())"
          literal: true
          description: "the shape block prints the reason beside its edge"
      contracts:
        - id: shape-counts-standard-stages-through-bookends
          file: loom/tests/plan_shape_contracts.rs
          test: shape_counts_standard_stages_through_bookends
          scenario: "verify_text over a version 1 plan of nine stages: knowledge-bootstrap (knowledge); skeleton (standard, depends on the bootstrap); api and ui (standard, depend on skeleton); docs (standard, depends on api); checkpoint (stage_type knowledge, depends on api); late (standard, depends only on checkpoint); integration-verify (depends on docs, ui and late); knowledge-distill; checks report.shape is Some with implementation_stages 5, depth 3, level_widths [1, 2, 2], run_parallel 2 and default_parallel 4, and that the report holds no error"
          rejects: "a shape computed from the printed levels, which count the bookends as levels; or one that follows only direct standard dependencies, which puts late on level 0 and gives widths [2, 2, 1]; or one that reports the number of stages as the width"
        - id: shape-edge-files-follow-the-overlap-rule
          file: loom/tests/plan_shape_contracts.rs
          test: shape_edge_files_follow_the_overlap_rule
          scenario: "verify_text over a plan whose skeleton lists files src/lib.rs and src/api/mod.rs, api (depends on skeleton) lists src/api/**, ui (depends on skeleton) lists src/ui/**, docs (depends on api) lists **/*.md and src/api/**, plus an integration-verify stage depending on docs; checks report.shape.edges holds exactly three edges in plan order: api on skeleton with shared [src/api/** ~ src/api/mod.rs], ui on skeleton with shared empty, docs on api with shared [**/*.md ~ src/api/**, src/api/**], and no edge names the integration-verify stage or the knowledge stages"
          rejects: "an edge comparison that needs identical strings, so src/api/** against src/api/mod.rs shows nothing; or one that copies the prefix rule and treats a pattern with no literal prefix as disjoint; or one that lists edges to bookend stages"
        - id: shape-adds-no-warning
          file: loom/tests/plan_shape_contracts.rs
          test: shape_adds_no_warning
          scenario: "verify_text over a version 1 plan of six standard stages in one dependency chain (depth 6, width 1 on every level), the third to sixth each carrying a dependency_why reason for their dependency, and over the same six stages with no dependencies, each stage with a summary and acceptance true; checks both reports are valid and no entry of any warnings bucket mentions depth, width, serial, shape or -p, ignoring case"
          rejects: "a shape check that warns about a deep or serial plan, or about shared files on a dependency edge, which would fail every serial plan under --strict"
        - id: tier-floor-forms-and-reasons
          file: loom/tests/plan_shape_contracts.rs
          test: tier_floor_forms_and_reasons
          scenario: "verify_text over a plan whose stage description holds a six-column worker table (Worker, Role, Tier, Files owned, Shared context, Brief path) with the stage files covering every claimed path; the Tier cells haiku, haiku (effort high), codex terra, codex terra (effort medium), Terra, codex luna, agy helium, sonnet (why: the retry budget against streaming callers is open), lead (opus) (why: the store layout is undecided) and a cell that starts with U+0130 and ends in (why: the locale suite is open) give no warning containing above the floor lanes; the cells sonnet, opus/xhigh, lead (opus), opus (loom-senior-software-engineer), codex sol, sonnet (why: ), sonnet (why:) and the same U+0130 cell without a reason each give exactly one such warning that names the stage id and the worker label"
          rejects: "a floor test that compares the whole cell with the four names, which warns on an effort note; or one that accepts any parenthesis or an empty reason as a why; or one that treats every codex tier as floor; or one that lowercases the cell with to_lowercase and slices the original at that offset, which panics or mis-slices on U+0130"
        - id: tier-check-needs-a-tier-column-and-a-sound-table
          file: loom/tests/plan_shape_contracts.rs
          test: tier_check_needs_a_tier_column_and_a_sound_table
          scenario: "verify_text over three plans, each with a worker row whose tier words are sonnet and no reason: a table headed Worker and Files owned only (the word sonnet in the Worker cell); a six-column table with two Tier columns; a six-column table with one body row of five cells; checks no warning contains above the floor lanes and report.shape.workers is floor 0, above 0 for each"
          rejects: "a tier reader that scans any cell for tier words whatever the header, so a table with no Tier column warns; or one that keeps reading rows from a malformed table; or one that picks the first of two Tier columns"
        - id: worker-counts-count-rows-once
          file: loom/tests/plan_shape_contracts.rs
          test: worker_counts_count_rows_once
          scenario: "verify_text over a plan with two stages: a standard stage whose table has a haiku row owning three paths, a codex terra row with an empty Files owned cell, a sonnet (why: the order is open) row owning two paths and a row with an empty Worker cell, and an integration-verify stage whose table has one haiku row owning one path; checks report.shape.workers is floor 3, above 1"
          rejects: "a count per claimed path, which gives floor 4 and above 2; or one that drops a row owning no path; or one that counts the header, divider or empty-worker row; or one that reads only standard stages"
        - id: grouping-warning-is-gone
          file: loom/tests/plan_shape_contracts.rs
          test: grouping_warning_is_gone
          scenario: "verify_text over a plan whose standard stage description holds a six-column worker table of four haiku rows, each owning exactly one path the stage's files list; checks the report is valid and no entry of any warnings bucket contains 'group small tasks' or 'exactly one path'"
          rejects: "a preflight that keeps check_worker_granularity, which warns on four independent single-path pieces and pushes plans toward fewer workers (decision D3)"
        - id: dependency-reason-is-required-past-depth-two
          file: loom/tests/plan_shape_contracts.rs
          test: dependency_reason_is_required_past_depth_two
          scenario: "verify_text over a version 1 plan of knowledge-bootstrap (knowledge), skeleton (standard), api (standard, depends on skeleton), docs (standard, depends on api, no dependency_why), integration-verify and knowledge-distill, each stage with a summary and acceptance true where it needs one; checks report.warnings.structural holds exactly one entry about dependency_why, that it names docs and api, and that it tells the author to state what the dependent needs from the dependency's finished work (behaviour its tests call, or output its text quotes) or to move the shared file or type into the first stage, and that no entry names the edge of api on skeleton; then the same plan with docs carrying dependency_why {api: 'the docs build reads the registry the api fills'} holds no entry about dependency_why, and report.shape.edges holds the docs-on-api edge with why equal to that sentence and the api-on-skeleton edge with why None"
          rejects: "a check that asks a reason for every edge, which warns api on skeleton and fails every two-stage plan under --strict; or one that never asks, which leaves a chain unexplained; or a shape that drops the reason"
        - id: dependency-reason-follows-the-dependencys-own-chain
          file: loom/tests/plan_shape_contracts.rs
          test: dependency_reason_follows_the_dependencys_own_chain
          scenario: "verify_text over three version 1 plans. First: skeleton (standard), checkpoint (stage_type knowledge, depends on skeleton), api (standard, depends on checkpoint), docs (standard, depends on api, no reason): exactly one dependency_why warning, for docs on api. Second: alpha and beta (standard, no dependencies), join (standard, depends on alpha and beta, no reason): no dependency_why warning. Third: alpha and beta (standard, no dependencies), mid (standard, depends on alpha), top (standard, depends on mid and beta, dependency_why only for mid): no dependency_why warning, although top sits on level 2"
          rejects: "a check that reads only the dependency's direct dependencies for a standard stage, so a knowledge stage in between hides the second level; or one that decides by the dependent's level, which asks top for a reason on its edge to beta, or join for its first edges"
        - id: dependency-reason-keys-are-checked
          file: loom/tests/plan_shape_contracts.rs
          test: dependency_reason_keys_are_checked
          scenario: "verify_text over plans built on skeleton, api (depends on skeleton), docs (depends on api) and ui (depends on skeleton): docs with dependency_why {api: '  '} gives the missing-reason warning (a blank sentence is no reason); ui with dependency_why {skeleton: 'the ui reads the skeleton registry', checkpoint: 'x'}, where ui does not depend on checkpoint, gives exactly one dependency_why warning, naming ui and checkpoint, and none for the skeleton entry; a stage of type knowledge whose dependency_why names an id it does not depend on gives the same stray-reason warning"
          rejects: "a check that takes a blank sentence for a reason, or accepts a key for an id the stage does not depend on, or warns on a reason given for an edge that needs none"
      before_stage:
        - command: "rg -qF 'fn worker_claims' loom/src/plan/schema/structural_checks/worker_table.rs"
          description: "the worker table parser this stage extends is where the briefs place it"
      after_stage:
        - command: "rg -qF 'check_worker_granularity' loom/src"
          exit_code: 1
          description: "the grouping warning is deleted with its tests (decision D3)"
      acceptance:
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::"
          timeout_secs: 1200
          stdout_contains: ["floor_tiers_in_every_spelling_are_silent ... ok", "an_effort_note_or_agent_name_does_not_move_a_floor_row ... ok", "above_the_floor_without_a_reason_warns_once_per_row ... ok", "an_empty_or_unclosed_reason_is_no_reason ... ok", "a_reason_silences_the_warning ... ok", "a_non_ascii_tier_cell_never_panics ... ok", "a_table_without_a_tier_column_is_silent_and_uncounted ... ok", "a_duplicate_tier_column_counts_as_no_tier_column ... ok", "a_malformed_table_claims_no_tier ... ok", "a_table_inside_a_code_block_is_ignored ... ok", "counts_cover_every_row_of_every_stage ... ok", "the_tier_warning_reaches_the_structural_preflight ... ok", "a_plan_without_implementation_stages_has_depth_zero ... ok", "depth_and_widths_count_standard_stages_only ... ok", "a_chain_through_a_knowledge_stage_still_orders_two_standard_stages ... ok", "a_serial_chain_has_width_one ... ok", "edges_list_only_standard_to_standard_dependencies ... ok", "shared_files_follow_the_overlap_checks_prefix_rule ... ok", "shared_entries_are_not_repeated ... ok", "a_stage_type_decides_not_the_name ... ok", "default_parallel_and_workers_pass_through_unchanged ... ok", "an_edge_carries_its_reason ... ok", "a_blank_or_absent_reason_is_none_in_the_shape ... ok", "a_second_level_edge_without_a_reason_warns_once ... ok", "a_reason_silences_the_edge ... ok", "a_first_level_edge_needs_no_reason ... ok", "a_dependency_behind_a_knowledge_stage_counts_as_second_level ... ok", "a_fan_in_of_two_first_level_stages_needs_no_reason ... ok", "a_blank_reason_is_no_reason ... ok", "a_reason_for_a_non_dependency_warns ... ok", "non_standard_stages_are_never_asked ... ok", "the_warning_names_the_edge_and_both_remedies ... ok", "a_stage_definition_reads_dependency_why ... ok", "a_stage_without_the_key_serialises_without_it ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_check::"
          timeout_secs: 1200
          stdout_contains: ["verify_text_fills_the_shape_of_a_valid_plan ... ok", "a_plan_with_validation_errors_has_no_shape ... ok", "the_json_report_has_no_shape_key ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::plan::verify::"
          timeout_secs: 1200
          stdout_contains: ["the_example_plan_prints_its_block ... ok", "a_plan_without_implementation_stages_prints_the_count_only ... ok", "a_plan_without_edges_says_none ... ok", "a_long_shared_list_is_cut_after_five_entries ... ok", "workers_are_absent_when_no_table_has_a_tier_column ... ok", "an_edge_prints_its_reason_beside_it ... ok", "a_reason_is_printed_without_control_characters ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::tests_stage_loading_round_trip"
          timeout_secs: 1200
          stdout_contains: ["dependency_why_stays_in_the_plan_and_not_in_the_stage_record ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_shape_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration plan_verify::"
          timeout_secs: 1200
          stdout_contains: ["test_verify_prints_the_plan_shape ... ok", "test_tier_above_the_floor_needs_a_reason ... ok", "test_dependency_reason_is_required_past_depth_two ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_lints_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test dry_run_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200

    - id: doctrine
      name: "Doctrine for the gate, the disputes, the plan shape, the workers and the lanes"
      summary: "Templates, skills, signals and the README tell sessions that the gate starts itself and runs again only what failed, that one verdict wait after the filings reports a refused filing and the verdict, that plans are shaped for the shortest critical path, that every independent piece gets a worker, that standard stages list scoped acceptance, that the first review round starts beside the logic probe, and which lanes and ladders each provider has; byte ceilings follow the measured sizes."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: ["dispute-fast-path", "gate-evidence", "gate-results", "gate-autorun", "plan-shape"]
      description: |
        Doctrine stage of doc/plans/execution-rebuild/PLAN-tail-and-shape.md (IN_PROGRESS- once running): decisions E1 to E7. Read doc/plans/briefs/tail-and-shape/common.md first (rules 2 and 3 and the doctrine section), then doc/plans/briefs/tail-and-shape/doctrine/blocks.md, the texts more than one worker writes.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; every path is repo-relative and every cargo command takes --manifest-path loom/Cargo.toml. The five code stages (dispute-fast-path, gate-evidence, gate-results, gate-autorun, plan-shape) and the sibling plan agy-support have merged. Locate every anchor with rg -nF over skills/, CLAUDE.md.template, AGENTS.md.template, agents/, loom-hooks/, loom/src/orchestrator/signals/ and README.md; each brief lists sentinel phrases, never line numbers, and tells its worker to read the range again. Confirm each command spelling and key the new text names (loom check --rerun, loom stage dispute-contract --replacement, loom plan verify output and the dependency_why key, loom run -p) against the help text of the worktree's own build (cargo run --quiet --manifest-path loom/Cargo.toml -- <subcommand> --help; the installed loom predates this plan and lacks --rerun); a spelling that differs is corrected in the text and reported, never in the code.
        PUBLIC SURFACE: doc/plans/briefs/tail-and-shape/doctrine/contract-surface.md. The contract session reads it before writing a test. The eight contracts live in one new file, loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs, declared with a plain mod item in loom/src/orchestrator/signals/mod.rs, never #[path]. Retired phrases are built with concat! split inside the phrase. Frozen files pass through the commit hook: rustfmt them, functions under 50 lines, files under 400.
        WAVES: wave 1 is ONE message with five native units on DISJOINT files (each about 30 minutes at most); wave 2 is the ceilings unit, queued in the same message with --after on all five (--after agy:plan-writer --after agy:skill-template --after codex:signal-blocks --after codex:gate-text --after agy:lanes-readme), so it starts after all five return. Start each with loom subagents start --provider codex|agy --model <id> --effort <e> and the absolute path of its brief in this worktree: plan-writer, skill-template and lanes-readme as agy units on gemini-helium at effort high; signal-blocks and ceilings as codex units on gpt-6.1-terra at effort high; gate-text as a codex unit on gpt-6.2-sol at effort high. Each gets a short fixed prompt plus "Read doc/plans/briefs/tail-and-shape/common.md and your brief <path> in full before anything else. The frozen contract file is read-only." Workers NEVER spawn subagents. Wave 1 waits with one background loom subagents watch. A native unit has a 1500 s deadline; worker estimates near 30 minutes may reach it, in which case the unit hands off partial work and the main agent starts the remainder as a new unit on the same lane against the partial tree (one concern per unit). A failure in code or text a codex or agy unit wrote goes to a loom-software-engineer fix worker, never back to a native unit.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | --- | --- | --- | --- | --- | --- |
        | plan-writer | Plan-writer skill and references: shape rule with the dependency reason and the checkout rule, worker rule, floor lanes and ladders, acceptance scoping, gate and dispute text (E1, E2, E3, E4, E5, E6; about 30 min) | agy helium | skills/loom-plan-writer/SKILL.md, skills/loom-plan-writer/references/authoring-detail.md, skills/loom-plan-writer/references/stage-sizing.md, skills/loom-plan-writer/references/parallelization.md, skills/loom-plan-writer/references/codex-implementers.md, skills/loom-plan-writer/references/grounding-protocols.md, skills/loom-plan-writer/references/verification-rules.md | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/plan-writer.md |
        | skill-template | Template and orchestration skill: worker rule, floor lanes and native ladder, gate paragraph, completion sentence, review order, probe beside the review, dispute step; their pin tests (E2 to E5, E7; about 30 min) | agy helium | CLAUDE.md.template, skills/loom-orchestration/SKILL.md, skills/loom-orchestration/references/logic-probe.md, skills/loom-usage/SKILL.md, skills/loom-code-review/SKILL.md, agents/loom-lead-engineer.md, loom/src/orchestrator/signals/tests_doctrine_blocks.rs, loom/src/orchestrator/signals/tests_guidance_manifest.rs | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/skill-template.md |
        | signal-blocks | Review-order, probe and exit blocks of the v2 signal and the stable prefixes; the plan-template, bookend and v2-contracts references; their pin tests (E4, E5, E7; about 28 min) | codex terra | loom/src/orchestrator/signals/helpers.rs, loom/src/orchestrator/signals/v2_section_review.rs, loom/src/orchestrator/signals/v2_section.rs, loom/src/orchestrator/signals/tests_doctrine_v2.rs, loom/src/orchestrator/signals/v2_section_tests.rs, loom/src/orchestrator/signals/verdict_doctrine_contract_tests.rs, skills/loom-plan-writer/references/plan-template.md, skills/loom-plan-writer/references/bookend-stages.md, skills/loom-plan-writer/references/v2-contracts.md | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/signal-blocks.md |
        | gate-text | Gate text of the stable prefixes, the stage end sequence, the review dimension line and the failed-completion guidance; their pin tests (E4, E5, E7; about 30 min) | codex sol (why: the prefix and commit-timing pin tests are reworded against assertions the worker reads, and each needle stays an open decision until its failing test names it) | loom/src/orchestrator/signals/cache.rs, loom/src/orchestrator/signals/cache/blocks.rs, loom/src/orchestrator/signals/format/helpers.rs, loom/src/orchestrator/signals/tests_doctrine_gate.rs, loom/src/orchestrator/signals/tests_doctrine_prefixes.rs, loom/src/orchestrator/signals/tests_commit_timing.rs, loom/src/verify/completion/guidance.rs, loom/src/verify/completion/guidance_tests.rs | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/gate-text.md |
        | lanes-readme | Codex and agy section lane wording and the golden pins; README gate, completion, dispute, probe and lane text (E3, E4, E5, E7; about 30 min) | agy helium | README.md, loom/src/orchestrator/signals/format/codex.rs, loom/src/orchestrator/signals/format/codex_native.rs, loom/src/orchestrator/signals/format/native_doctrine.rs, loom/src/orchestrator/signals/format/agy.rs, loom/src/orchestrator/signals/format/codex_golden_tests.rs, loom/src/orchestrator/signals/format/fixtures/**, loom/src/orchestrator/signals/agy_lane_contract_tests.rs, loom/src/orchestrator/signals/tests_cache.rs, loom/src/models/stage/defaults.rs | common.md; blocks.md | doc/plans/briefs/tail-and-shape/doctrine/lanes-readme.md |
        | ceilings | Byte ceilings set to the measured sizes (runs after the five above; about 12 min) | codex terra | loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs, loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs | common.md | doc/plans/briefs/tail-and-shape/doctrine/ceilings.md |

        Territories are disjoint; a literal block shared across surfaces changes in one worker or from one text in blocks.md: BLOCK-B and the template and skill edits in skill-template; the probe step and logic-probe.md in skill-template and LOGIC_PROBE_BULLET in signal-blocks, from P of blocks.md; BLOCK-E and BLOCK-F in signal-blocks (the skill's copy of BLOCK-E in skill-template, from the same text); the prefix gate text in gate-text.
        The mod line the contract session added to loom/src/orchestrator/signals/mod.rs stays.
        GATE: the daemon running this plan is the installed binary, which predates these changes. Follow the stage signal's own gate text for this stage (one loom check doctrine beside the final review round); the text this stage writes describes the merged tree, not the installed binary.
        INVARIANTS: every byte-for-byte copy of a doctrine block (BLOCK-B, BLOCK-E, BLOCK-F, the gate paragraph G1 of blocks.md) still agrees across its surfaces; no surface still says the check runs once beside the review, that a check after a review round is refused, that a dispute command returns its verdict, that ending the turn gets the session replaced, that a session lists contract ids for a replacement, that a completion keeps test passes the impact-selected tests vouch for, that native workers write first implementations only, that gpt-6-luna takes the same pieces as terra, that the logic probe runs before the first review round, or that a standard stage copies every repo-wide gate into its acceptance; no surface calls a lane first, preferred or default; every doctrine example of scoping, linting or testing that names one toolchain has a second and a third ecosystem beside it; every pinned phrase named in a brief survives; the stub exception reads the same in the shape rule of the plan-writer skill and in rule 2 of the template (a skeleton stage only, a loud failure that names the replacing stage, a check in integration-verify), and no other surface allows a stub.
        INTEGRITY: pin tests change with the text they pin and still assert it in full. Expected TI-edit events: tests_doctrine_blocks.rs, tests_guidance_manifest.rs, tests_doctrine_v2.rs, v2_section_tests.rs, verdict_doctrine_contract_tests.rs, tests_doctrine_gate.rs, tests_doctrine_prefixes.rs, guidance_tests.rs, codex_golden_tests.rs, agy_lane_contract_tests.rs, tests_cache.rs, tests_size.rs, delegation_doctrine_contract_tests.rs and exit_doctrine_contract_tests.rs (constants set to the measured sizes). After the final review, file the events in ONE loom stage dispute-integrity doctrine with the ids from loom stage review integrity doctrine, reason "doctrine pins follow the reworded doctrine (plan decisions E1 to E5)".
        SENTENCES LEFT BY THE CODE STAGES: read the "Left for the doctrine stage" lists in the plan prose of the code stages and hand each sentence the briefs do not cover to the worker that owns its file, before wave 1.
        AFTER THE WAVES: search skills/, CLAUDE.md.template, AGENTS.md.template, agents/, loom-hooks/, loom/src/orchestrator/signals/ and README.md with rg -F for every retired sentinel of decisions E1 to E5 (STAGES ARE EXPENSIVE, as FEW subagents, Stage Necessity Test, Group small tasks into ONE subagent, four or more, beside the final review, Never run a second full, Ending your turn gets you replaced, returns its verdict, first implementations only, before the first review round, kept pass, vouch, same pieces as terra, FULL canonical gate VERBATIM); a hit in a file of this stage's files: goes to the fix worker. Search the same surfaces and the files of loom/src outside tests with rg -F for the literal [--contract < as well: the list of contract ids in a dispute-contract command is retired (decision A1), stage gate-evidence rewrites the completion guidance and this stage rewrites the frozen-contracts block, so nothing prints it; a hit in a file of this stage's files: goes to the fix worker, any other is recorded with loom memory note and named in the final message. AGENTS.md.template, loom-hooks/ and the agents other than agents/loom-lead-engineer.md are in no worker row and not in files:, because at 3d7d3271f they hold none of these sentinels (searched with rg -F, with the retired phrases of the contract-surface brief); a hit in one of them at the stage base came with the sibling plan: record it with loom memory note, name it in the stage's final message and leave the file as it is. Then rustfmt --edition 2021 on the edited Rust files; compile once; lint the edited markdown with web/node_modules/.bin/markdownlint-cli2 WITHOUT --fix; the logic probe with the INVARIANTS line; the review rounds (one reviewer on the agreement of every doctrine sentence with the merged commands and on byte-identity of the shared blocks; all findings of a round to ONE loom-software-engineer fix worker) with one loom check doctrine beside the final review. The ceilings carry no headroom: after every review fix round that changes a doctrine file, B1 to B6 of the ceilings brief run again from the measured sizes before the final loom check, and the fix worker's report lists the doctrine files it changed. CRITICAL PATH: about 92 minutes (wave 1 about 30, ceilings about 12, probe and review about 20, fix about 10, gate and completion about 20). The stage cannot split further: the ceilings measure the sum of the wave, and the shared blocks must agree across its workers.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), and a stale-knowledge note for each knowledge section the new doctrine contradicts (patterns/cli-process-and-conventions.md "Stage Necessity Test", patterns/doctrine-cross-surface.md block table (its ceilings sentence names the constants of tests_size.rs and states no figure, so it needs no note), architecture/verification-v2-gates.md check timing, architecture/adjudication-lifecycle.md "The waiting session is kept", concerns/agent-rule-bending-hardening.md BLOCK-F, entry-points.md the verdict wait line are known); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "CLAUDE.md.template"
        - "README.md"
        - "skills/loom-plan-writer/SKILL.md"
        - "skills/loom-plan-writer/references/authoring-detail.md"
        - "skills/loom-plan-writer/references/stage-sizing.md"
        - "skills/loom-plan-writer/references/parallelization.md"
        - "skills/loom-plan-writer/references/codex-implementers.md"
        - "skills/loom-plan-writer/references/grounding-protocols.md"
        - "skills/loom-plan-writer/references/plan-template.md"
        - "skills/loom-plan-writer/references/verification-rules.md"
        - "skills/loom-plan-writer/references/bookend-stages.md"
        - "skills/loom-plan-writer/references/v2-contracts.md"
        - "skills/loom-orchestration/SKILL.md"
        - "skills/loom-orchestration/references/logic-probe.md"
        - "skills/loom-usage/SKILL.md"
        - "skills/loom-code-review/SKILL.md"
        - "loom/src/orchestrator/signals/mod.rs"
        - "loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/helpers.rs"
        - "loom/src/orchestrator/signals/v2_section_review.rs"
        - "loom/src/orchestrator/signals/v2_section.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_v2.rs"
        - "loom/src/orchestrator/signals/v2_section_tests.rs"
        - "loom/src/orchestrator/signals/verdict_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/cache.rs"
        - "loom/src/orchestrator/signals/cache/blocks.rs"
        - "loom/src/orchestrator/signals/format/helpers.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_gate.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_prefixes.rs"
        - "loom/src/orchestrator/signals/tests_commit_timing.rs"
        - "loom/src/verify/completion/guidance.rs"
        - "loom/src/verify/completion/guidance_tests.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_blocks.rs"
        - "loom/src/orchestrator/signals/tests_guidance_manifest.rs"
        - "loom/src/orchestrator/signals/format/codex.rs"
        - "loom/src/orchestrator/signals/format/agy.rs"
        - "loom/src/orchestrator/signals/format/codex_golden_tests.rs"
        - "loom/src/orchestrator/signals/agy_lane_contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_size.rs"
        - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs"
        - "agents/loom-lead-engineer.md"
        - "loom/src/orchestrator/signals/tests_cache.rs"
        - "loom/src/orchestrator/signals/format/codex_native.rs"
        - "loom/src/orchestrator/signals/format/native_doctrine.rs"
        - "loom/src/orchestrator/signals/format/fixtures/**"
        - "loom/src/models/stage/defaults.rs"
      artifacts:
        - "loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs"
      before_stage:
        - command: "rg -qF 'fn check_worker_tiers' loom/src/plan/schema/structural_checks/worker_table/tier.rs"
          description: "the plan-shape stage has merged, so the floor-lane doctrine describes a check that exists"
      after_stage:
        - command: "rg -qF 'PLAN FOR THE SHORTEST CRITICAL PATH' skills/loom-plan-writer/SKILL.md"
          description: "the plan-writer skill carries the shape rule"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml --all-targets"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
          timeout_secs: 1800
        - "cargo test --manifest-path loom/Cargo.toml --lib verify::completion::"
        - "cargo test --manifest-path loom/Cargo.toml --lib codex::"
        - "cargo test --manifest-path loom/Cargo.toml --lib assets::"
        - "cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts"
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - "web/node_modules/.bin/markdownlint-cli2 README.md skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md skills/loom-usage/SKILL.md skills/loom-code-review/SKILL.md skills/loom-plan-writer/SKILL.md skills/loom-plan-writer/references/*.md"
      wiring:
        - source: "skills/loom-plan-writer/SKILL.md"
          pattern: "PLAN FOR THE SHORTEST CRITICAL PATH"
          literal: true
          description: "the plan-writer skill carries the shape rule that replaced the stage-merging banners"
        - source: "CLAUDE.md.template"
          pattern: "ONE WORKER PER INDEPENDENT PIECE"
          literal: true
          description: "the template's Rule 6 states the worker rule"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: "The gate runs itself"
          literal: true
          description: "the orchestration skill states that the daemon starts the gate"
        - source: "loom/src/orchestrator/signals/cache/blocks.rs"
          pattern: "The gate runs itself"
          literal: true
          description: "the standard stable prefix carries the same gate paragraph"
        - source: "loom/src/orchestrator/signals/helpers.rs"
          pattern: "reports a refused filing with the command to rerun"
          literal: true
          description: "the exit block shared by the three stable prefixes tells the session that one verdict wait after its filings reports a refused filing with its command and prints the verdict"
        - source: "skills/loom-plan-writer/SKILL.md"
          pattern: "dependency_why"
          literal: true
          description: "the plan-writer skill teaches the reason a deep dependency states"
        - source: "skills/loom-orchestration/references/logic-probe.md"
          pattern: "in the same message as the first review round"
          literal: true
          description: "the logic probe procedure starts the probe beside the first review round"
        - source: "agents/loom-lead-engineer.md"
          pattern: "Give each independent piece its own member"
          literal: true
          description: "the lead engineer agent states the worker rule of decision E2"
      contracts:
        - id: plan-writer-states-shape-and-worker-rules
          file: loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
          test: orchestrator::signals::tail_shape_doctrine_contract_tests::plan_writer_surfaces_state_the_shape_and_worker_rules
          scenario: "reads skills/loom-plan-writer/SKILL.md, authoring-detail.md, grounding-protocols.md and stage-sizing.md and asserts the skill carries PLAN FOR THE SHORTEST CRITICAL PATH, ONE WORKER PER INDEPENDENT PIECE, the skeleton stage as the one place where a body may be a stub (it fails loudly and names the stage that replaces it), the dependency_why reason for a dependency that makes the plan deeper than two states (what the dependent stage needs from the other's finished work, behaviour its tests call or output its text quotes) and the sentence that a stage owns one checkout, while none of the four holds a retired banner, the Stage Necessity Test or the token-only merge rule; it also reads CLAUDE.md.template and asserts rule 2 names the skeleton-stage exception"
          rejects: "a SKILL.md that adds the two new banners while authoring-detail.md, grounding-protocols.md or stage-sizing.md still carries STAGES ARE EXPENSIVE, the Stage Necessity Test or the 1.25 times merge rule; or a skill that allows stub bodies in a skeleton stage while rule 2 of the template still forbids every stub"
        - id: delegation-surfaces-state-one-worker-per-piece
          file: loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
          test: orchestrator::signals::tail_shape_doctrine_contract_tests::delegation_surfaces_state_one_worker_per_piece
          scenario: "reads CLAUDE.md.template, the orchestration skill and the plan-writer skill, whitespace collapsed, and asserts the template and the orchestration skill state one worker per independent piece while none of the three says as few subagents as possible or groups small tasks into one subagent; it also reads README.md and agents/loom-lead-engineer.md and asserts the README no longer says the orchestrator uses as few workers as the work allows and the lead engineer agent file no longer says to group small tasks into one member and says each independent piece gets its own member"
          rejects: "a template whose Rule 6 bullet keeps Group small tasks into ONE subagent after the skills moved to one worker per independent piece"
        - id: floor-lanes-name-luna-and-helium-with-a-stated-reason
          file: loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
          test: orchestrator::signals::tail_shape_doctrine_contract_tests::floor_lanes_name_luna_and_helium_with_a_stated_reason
          scenario: "reads the plan-writer skill, the orchestration skill, the template and codex-implementers.md and asserts the floor words codex luna and agy helium and the (why: <reason>) form, luna taking mechanical work only (the orchestration skill and the template carry gpt-6-luna for mechanical work only), the Codex ladder luna, terra, sol, astra with one rung up on the unit's own provider, astra reached when the lower tiers fail or on request, and no surface that lists gpt-6-luna as on request only, says luna takes the same pieces as terra, or says native workers write first implementations only"
          rejects: "a surface that keeps gpt-6-luna on request only or gives luna terra's pieces, a surface that keeps native workers to first implementations only after the units escalate, or a Tier rule that names the floor without the (why: <reason>) form"
        - id: gate-doctrine-agrees-on-every-surface
          file: loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
          test: orchestrator::signals::tail_shape_doctrine_contract_tests::gate_doctrine_agrees_on_every_surface
          scenario: "reads the orchestration skill, generate_stable_prefix, the integration-verify prefix, the review gate of a standard and of an integration-verify stage and the plan-writer, README and template surfaces, and asserts the gate paragraph in the skill and the standard prefix (the daemon starts the stage's gate, only the checks that failed run again, --rerun runs every check), the integration-verify start with the session, and no retired once-beside-the-review, refused-check, kept-pass or vouching wording on any surface"
          rejects: "a standard prefix that keeps ONCE, beside the final review after the skill says the gate runs itself, a README or usage skill that still says a completion keeps the passes the impact-selected tests vouch for, or an integration-verify surface that still tells the orchestrator to wait for a clean review round"
        - id: dispute-doctrine-waits-once-for-filing-and-verdict
          file: loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
          test: orchestrator::signals::tail_shape_doctrine_contract_tests::dispute_doctrine_waits_once_for_filing_and_verdict
          scenario: "reads the template, the orchestration skill, the three stable prefixes, both review gates, the plan-writer skill and v2-contracts.md and asserts that the template, the skill, the prefixes and the review gates say the verdict wait reports a refused filing with the command to rerun, while no surface says ending the turn gets the session replaced, that a session that ends its turn is replaced, that a dispute command returns its verdict, or that the session then waits with loom stage verdict; it also asserts that the plan-writer skill and v2-contracts.md say the session that waited keeps waiting, that none of the plan-writer skill, v2-contracts.md, the orchestration skill, the template and the README says a failing rerun starts a fresh session, and that the README no longer says the held stage stays in NeedsAdjudication with no session"
          rejects: "a prefix or review gate that keeps Ending your turn gets you replaced and says nothing of a refused filing, or a surface that tells the session each dispute command returns its verdict when a relayed filing reaches the daemon only after the command exits"
        - id: contract-replacement-lists-no-ids
          file: loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
          test: orchestrator::signals::tail_shape_doctrine_contract_tests::contract_replacement_lists_no_ids
          scenario: "reads the orchestration skill line that carries dispute-contract with --replacement and generate_stable_prefix and asserts neither tells the session to repeat --contract <id> for a replaced file"
          rejects: "a replacement step that still lists contract ids, which the daemon refused with changes contracts this filing does not dispute"
        - id: acceptance-doctrine-scopes-standard-stages-and-gives-three-ecosystems
          file: loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
          test: orchestrator::signals::tail_shape_doctrine_contract_tests::acceptance_doctrine_scopes_standard_stages_and_gives_three_ecosystems
          scenario: "reads skills/loom-plan-writer/SKILL.md and references/verification-rules.md, whitespace collapsed, and asserts both say a standard stage lists acceptance scoped to what it touches, that unscoped gates belong to integration-verify only, that a scoped command covers every file the stage owns, and that the examples include Rust, TypeScript, Python and Go forms, while neither holds the rule that every repo-wide gate is copied into each stage"
          rejects: "a skill that adds the scoping rule while verification-rules.md still tells an author to copy the repo's full canonical gate verbatim into every stage, or examples that name cargo alone"
        - id: logic-probe-runs-beside-the-first-review-round
          file: loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs
          test: orchestrator::signals::tail_shape_doctrine_contract_tests::logic_probe_runs_beside_the_first_review_round
          scenario: "reads the orchestration skill, references/logic-probe.md, the review gate of a standard stage with an INVARIANTS line (append_v2_section), README.md and skills/loom-code-review/SKILL.md and asserts the probe is spawned in the same message as the first review round and its report goes into the fix worker's brief, while none of them says the probe runs before the first review round or pastes its report into the first reviewer's brief"
          rejects: "a review gate that keeps the probe before the first review round after the orchestration skill moved it beside the round, or a procedure that still hands the report to the first-round reviewers"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Confirms on the merged tree that the self-starting gate, the held and recorded results, the rerun of failed tests by name, the failure output and recorded causes, the dispute wait and kept session, the plan shape block and the new doctrine are wired into the running program, that the full Rust suite, lint and docs pass, and that reviewers found nothing open."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-concurrency", "loom-security-audit"]
      working_dir: "."
      dependencies: ["doctrine"]
      description: |
        Final verification of doc/plans/execution-rebuild/PLAN-tail-and-shape.md (IN_PROGRESS- once running). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read the plan (its stage sections), doc/plans/briefs/tail-and-shape/common.md, loom memory show --all, and the knowledge sections the plan cites. This stage runs at the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        GATE: the daemon running this plan is the installed binary, which predates this plan's gate changes. Follow the stage signal's own gate text for this stage.
        BUILD AND TEST (zero tolerance; nothing is pre-existing): every acceptance command below, through loom check integration-verify.
        CODE REVIEW: parallel loom-code-reviewer subagents: (1) concurrency with the loom-concurrency skill: the autorun tick against session requests and worker starts between ticks (one live job per stage, a daemon job never supersedes one, the marker once per quiet point), the recorded answer inside submit's stage lock and its retry-budget charge, the kept session against the completion sweep, the verdict-wait lease and the heartbeat grace, the resume of a failed held completion, the Stop hook's per-session cap, and the record of results under the stage lock against a session's check and the daemon's job. (2) security with the loom-security-audit skill: the failure excerpt and the recorded causes as untrusted text in an agent-facing report (terminal controls, fence escape, size bounds), the recorded-run files under verification/<stage>/ (stage id validation, no symlink follow), the dispute marker in the scratch directory, the relayed command line the wait prints, results.json and run-facts.json under verification/<stage>/, and the narrowed command built from recorded test names. (3) doctrine against code: every command, flag and message the template, the skills and the signals name exists with that spelling in the merged binary; every byte-for-byte doctrine block agrees across its surfaces; no surface says the check runs once beside the review, that a dispute command returns its verdict, or that a replacement lists contract ids. Fix or dispute every finding; never defer one.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>; leave the rest pending.
        FUNCTIONAL: this stage's session and its gate run the installed loom, which predates this plan; the acceptance entries below prove each stage's change through the tests they name and through cargo run of the worktree's binary (check --help lists --rerun, stage verdict --help lists --wait). Do not look for "Recorded: nothing ran.", an autorun- request id or the shape block in a command of the installed loom or in this stage's own logs; the named tests carry those checks. Record in loom memory which acceptance entries ran and how each ended.
        LINE COUNT (a report of two numbers with no pass or fail, so it is a step of this session and no acceptance entry): the plan reports lines added and deleted outside tests, and no size bar binds it. From the worktree root run: base=$(git log --first-parent --merges --reverse -E --grep='^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into' --format=%P | head -1 | cut -d' ' -f1); git diff --no-renames --numstat "$base" HEAD -- loom/src | awk -F'\t' '$1!="-"{n=split($3,p,"/");t=0;for(i=1;i<=n;i++){c=p[i];sub(/\.[^.]*$/,"",c);if((c=="tests"||c ~ /^tests_/||c ~ /^test_/||c ~ /_tests$/)&&c!="impact_tests"&&c!="wiring_tests"&&c!="zero_tests")t=1} if(t){ta+=$1;td+=$2}else{a+=$1;d+=$2}} END{print "outside tests: added",a+0,"deleted",d+0,"| tests: added",ta+0,"deleted",td+0}'. The pattern leaves out doctrine, integration-verify and knowledge-distill, because earlier plans merged stages with those ids; the base is the first parent of the earliest merge of one of this plan's five code stages. The awk applies the test-path rule of loom/tests/maintainability/scanner.rs (is_test_path) to loom/src; web, skills and docs are not counted. Record both numbers with loom memory note "lines outside tests: added <a>, deleted <d>; in tests: added <ta>, deleted <td>" and state them in your final message. Do not fail the stage on the numbers.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file contradicted by the tree: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
          stdout_contains: ["a_recorded_answer_prints_the_recorded_line_after_the_report ... ok", "a_full_check_on_an_unchanged_tree_is_answered_without_a_run ... ok", "a_returned_writer_gets_one_full_check ... ok", "a_failing_contract_carries_the_runs_output ... ok", "a_failed_report_ends_with_the_recorded_causes ... ok", "a_filing_naming_one_contract_files_every_contract_of_the_replaced_file ... ok", "a_failed_held_completion_resumes_the_session ... ok", "the_sweep_retires_a_kept_session_that_died ... ok", "test_verify_prints_the_plan_shape ... ok", "test_tier_above_the_floor_needs_a_reason ... ok", "test_dependency_reason_is_required_past_depth_two ... ok", "a_continued_run_executes_only_what_failed ... ok", "held_results_survive_a_new_session ... ok", "failed_tests_rerun_by_name_in_any_language ... ok", "integration_verify_confirms_once_on_its_last_tree ... ok", "a_moved_base_or_amended_check_drops_its_result ... ok", "a_forced_run_executes_every_check ... ok", "nextest_strips_the_binary_id ... ok", "an_answered_job_counts_as_answered ... ok", "held_pass_seconds_are_zero_outside_forced_and_confirming_runs ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo run --quiet --manifest-path loom/Cargo.toml -- check --help"
          timeout_secs: 1800
          stdout_contains: ["--rerun"]
        - command: "cargo run --quiet --manifest-path loom/Cargo.toml -- stage verdict --help"
          timeout_secs: 1800
          stdout_contains: ["--wait"]
      wiring:
        - source: "loom/src/commands/plan/verify/human.rs"
          pattern: "print_shape(report.shape.as_ref())"
          literal: true
          description: "loom plan verify prints the shape block"
        - source: "loom/src/commands/hook/idle_stop.rs"
          pattern: "dispute::dispute_block("
          literal: true
          description: "the Stop hook takes the dispute decision"
        - source: "loom/src/host_verify/wait_report.rs"
          pattern: "recorded_causes("
          literal: true
          description: "a failed report appends the recorded causes"
        - source: "loom/src/commands/verify_relay.rs"
          pattern: "args.forces_run()"
          literal: true
          description: "loom check --rerun reaches the request's cache policy"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records what this plan changed about the gate, the record of results and the held checks, the recorded answers, the failure report, disputes and the kept session, plan shape and worker tiers in the knowledge base, and checks the README against the merged binary."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; check the user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; keep code spot-reads narrow.
        START with loom memory pending --group (corrections, mistakes, decisions, other); read the plan's stage sections and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; read each command's output to confirm the heading matched. The plan names these sections as stale: architecture/adjudication-lifecycle.md ("Retirement and Fresh Session Boundary", "The waiting session is kept"), patterns/stage-lifecycle-and-verification.md (the verdict-completion paragraph), conventions/dispute-and-adjudication.md ("After a filed dispute the stage agent stops"), concerns/agent-rule-bending-hardening.md (the BLOCK-F paragraph), mistakes/adjudication-autonomy-deadlock.md ("The Disputing Agent Was Never Retired": its current-state pointer only, the history stays), architecture/verification-v2-gates.md ("Check Timing Refusals in Stage Sessions" and "Components"), architecture/plan-lifecycle-and-fields.md ("What loom plan verify Rejects Before a Stage Runs"), conventions/plan-yaml-and-hooks.md (the worker-table rule), patterns/cli-process-and-conventions.md ("Stage Necessity Test"), patterns/doctrine-cross-surface.md (the block table of "Doctrine Block Cross-Surface Pinning"; the section states no byte figure and names the ceiling constants of tests_size.rs, which stays true), entry-points.md (the verdict wait line), architecture/kept-pass-reuse.md (all four sections: the topic becomes the record of results, with its blurb and tier-1 pointers), architecture/verification-v2-gates.md ("Kept Passes: Ledger and Completion Phases", "Verification v2 Gates: Order, Owners, and What Each Gate Reads", "Impact-Selected Tests: Selection, Base Comparison, Observed Record", "Job Records and State", "Child Run", "Gate Run History"), concerns/stage-throughput-followups.md ("Kept Passes: Open Work and Residual Risks"), patterns/stage-lifecycle-and-verification.md ("Testing the Pass Cache, Kept Passes and Gate History") and architecture/plan-lifecycle-and-fields.md ("Finished-Plan Statistics and the Plan Overview"; and the stage key dependency_why). Mistakes entries about the ledger stay: they are history.
        Then curate, current truth only outside the mistakes files: the record of results (its file, the run classes, held results, failed tests rerun by name and the fallbacks to the whole command, the confirming run of integration-verify, what drops a result, the new gate counters), the self-starting gate, the recorded result and its key (HEAD, tree digest, gate inputs), --rerun and the deleted refusals; the failure excerpt and the recorded causes; the dispute wait, the expanded contract set, the fast slot and the kept session; the plan shape block, the Tier-cell reason, the dependency_why key and the deleted grouping warning; the shape and worker doctrine. Record the stage of 2026-12-20 that common.md describes as a mistake (what happened, why, prevention: the rules this plan added). TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger ones via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link and loom knowledge annotate --blurb for a new topic. Prefer folding a finding into an existing topic.
        DOCS: README.md carries the doctrine stage's rows for loom check (the Verification Model paragraph), the dispute and verdict-wait text, the models.adjudication_edit_model rows and the loom plan verify paragraph; correct any that the merged binary contradicts. Lint with web/node_modules/.bin/markdownlint-cli2 README.md WITHOUT --fix; a non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "web/node_modules/.bin/markdownlint-cli2 README.md"
        - "web/node_modules/.bin/markdownlint-cli2 README.md 2>&1 | rg -q 'markdownlint-cli2 v'"
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->
