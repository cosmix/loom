# Plan: Native Units and Admission

Implements: none

## Overview

Fourth plan of the execution rebuild. The daemon becomes the scheduler of every worker of a standard stage. It keeps one unit queue per stage, built from the plan's typed units, and decides when each unit starts and on which lane. Codex and agy units are started by the daemon itself; Claude units stay subagents of the stage session, which spawns exactly the units the daemon admitted, and the spawn guard refuses any other writing spawn. Every ready unit starts: no provider has a count bound by default. The daemon holds a provider back only after a rate-limit, quota or overload response on one of its workers, and grows back; a quota window that is nearly used shifts new units to another licensed provider and stalls nothing. A unit whose own attempt fails its check is queued again one rung up on its own provider, with what the attempt left; a review is queued per unit when its check passes; a top-rung failure, an open design question and a conflict between units go to a lead. The native lane's own waiting queue, its limit of queued workers and the routing sentences of the stage signal are deleted.

A Codex or agy worker may have subagents of its own where a probe shows that the provider reports what they did and what they cost. The daemon runs that probe by itself, once per provider and program version, in the background beside the provider's first unit, and a unit never waits for it. The bar is strict, an addition of the author: each child needs token figures of its own, and a record the provider wrote that no reported child accounts for fails the gate. Codex passes only if its child threads write rollouts with their own token counts (rollouts of 0.164 to 0.179 do). agy 1.6.2 does not pass: it reports one combined token figure and holds no subagent reporting, and loom's handshake cannot switch its subagents off (operator point 7c below). Revisit when a probe of a newer program version passes, or when the provider's protocol reports a child's usage per call.

Statements about the tree, here and in the briefs, were read at 62beb743c. A statement read at another commit names it: the measured starting point of the seam sheet, its rows for what `PLAN-agy-support` left, and the eight file sizes of stage `native-lane` were read at 3d7d3271f; the one merge between the two commits changed none of those eight files. The twelve files this plan names that changed between 62beb743c and 30ecfcef1 were read again at 30ecfcef1, and the briefs that anchor on a changed line say so. Every worker reads its code map again at the stage base.

Depth 3, width 7: `queue-skeleton` and `native-skeleton` side by side, then seven stages side by side, then `doctrine`. `loom run -p 7` runs the widest level at once. Without `-p` the bound is the project's `ceilings.max_parallel` (3 in this checkout on 2026-12-23), else the user's, else 6.

## Goals

- Every ready unit starts when it is ready. Nothing holds work back by default except the avoidance of a throttle. This holds for any project: the queue reads a plan's units, a provider's own signals and the user's keys, and knows nothing of a language, a toolchain or a machine.
- The daemon, and no model, decides when a unit starts, on which provider and rung, and what follows a failed attempt.
- A failed check is charged to a unit only after one rerun that no other writer of the stage overlapped: the failed tests by name where a test-runner adapter names them, the command whole where none does. A flaky test and another unit's work in progress are charged to nobody, and no writer is held back for the rerun.
- The user sees what each bound cost: how long ready stages and ready workers waited and why, and how many units were shifted to another provider.
- Native workers' own subagents are known to the stage session, reviewed by a Claude reviewer and counted in loom's accounting, and stay off for a provider that cannot report them.
- The plan deletes the mechanisms it replaces: the limit of queued native workers per stage, the native lane's own waiting queue with its chained starts, the stage session's start of native units, the session-side native admission, the routing sentences of the stage signal, the spawn arm an earlier plan of the program adds for held units (the queue check takes its place), the launch constant that always disables a native worker's subagents, and the worker-table and wave doctrine the queue makes false. It reports lines added and deleted outside tests, per stage, and no size bar binds it (operator's decision of 2026-12-20). Estimated from the briefs: about 7,145 lines added against about 1,713 deleted; `integration-verify` measures the real numbers.
- Not in this plan: a session per Claude unit; a worktree per worker; a budget shared by every plan on one machine or any model of the machine; the unit schema and its plan-time checks, the test command, the check ceiling and per-file review tracking, which earlier plans of the program build; the deletion of watch leases and of the orchestration doctrine this plan leaves unread, which is the last plan's.

## Before this plan runs

1. `PLAN-agy-support` and plans 1 to 3 of the program are merged, the operator has installed the result, run `loom init` and restarted the daemon. A stage session and the gate run the installed loom, hooks and skills.
2. The installed binary knows the `units` field plan 3 adds: `loom plan verify` on this file reports no unknown field. 2.0.4-dev.179 (commit 39d8f92d8) knows it; an older binary refuses the file with "unknown field `units`".
3. Run `loom plan verify --strict` on this file with the installed binary. For every unit claim it reports unresolved, read the code map of that unit's brief again against the tree and correct the unit.
4. Every brief names the commit its code map was read at (3d7d3271f, 62beb743c or 92a48901c). Plans 1 to 3 and commit da084f7d1 (hooks, heartbeats, lifecycle readers) changed the tree since: each stage's main agent and each worker read the code map again at the stage base before editing, and anchor by symbol or sentinel.
5. Commit this file and `doc/plans/briefs/native-units-and-admission/`. `loom run` refuses a plan that is not committed.
6. The plan passes `loom plan verify --strict` with 2.0.4-dev.179 at 39d8f92d8. It was not dry-run. Verify again after every edit.
7. The operator confirms these points, which the plan settles in the operator's place:
   - a. The number of stages that run at once is `loom run -p`, else `ceilings.max_parallel` (decision DP11 of `common.md`; built-in default 6, `index.md` recorded 4, this checkout sets 3).
   - b. The byte ceiling of the orchestration skill rises from 29,793 to about 32,180 (stage `doctrine`; the comments in `signals/tests_size.rs` make a raise the operator's).
   - c. agy 1.6.2 may use subagents whatever loom's handshake says, and reports their tokens only inside the unit's combined figure. The rule "a provider that cannot report this keeps subagents off" cannot be enforced at launch for that version. The plan counts the combined figure in the unit's total and shows the state as not reported separately. The alternative is a deny rule in the worker's private run home, which nobody has verified; or no agy lane.
   - d. A probe that could not run (a quota, network or login failure) is tried again after six hours; a probe that ran and failed stays final for that program version.
   - e. A unit whose attempt ended by a throttle waits 60 seconds before its retry on the same rung, and 120 seconds before the second one. It is the one wait beside the working limit that the daemon adds by itself.
8. Install the changed binary with no plan in flight: a native record that a `--after` chain wrote holds events the new binary cannot read, and such a record blocks its stage.
9. Run with `loom run -p 7`, or seven side-by-side stages run three at a time in this checkout. Each stage keeps its own build cache and one for its contract freeze (the main checkout's `loom/target` holds 115 GB): check the free disk first. Gate jobs share `ceilings.check_commands` slots (4 by default); raise it if the machine has room.
10. The seven side-by-side stages first compile together in the worktree of `doctrine`. When its `before_stage` build fails, two merged stages disagree: fix the compile error on the main branch and commit it, run `loom worktree remove doctrine --force`, then `loom stage reset doctrine`, so that the stage and its contract freeze start from the fixed commit. A reset alone keeps the old worktree.
11. After the plan merges, the operator installs the changed binary, hooks and skills, and makes the checks under "Operator checks after the run".

## Decisions

The settled decisions of every stage are in `doc/plans/briefs/native-units-and-admission/common.md`; the declarations the stages share are in `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md`, and what the two skeleton stages merge, by target file, is in `doc/plans/briefs/native-units-and-admission/queue-skeleton/merge-list.md`. Every brief starts from the first two. YAML is authoritative where the prose and the YAML differ.

Decided by the operator on 2026-12-20, beyond the program's hand-over:

- No provider has a count bound by default, Codex and agy included. A ceiling per provider is a user setting, and 0 means none.
- Allowance shifts work and never stalls it.
- Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents.
- A native worker's own subagents may write; the stage session must know what they did, a Claude reviewer reviews it, their tokens are counted; a provider that cannot report this keeps subagents off.
- Units exist in the plan before a stage starts (the program's second open decision, option A).
- No size bar binds the plan; it reports its lines.

Ruled by the program's lead on 2026-12-20, from the operator's rules, after the review of this plan:

- A working limit recovers by time as well as by clean ends: it doubles for each hold period with no signal, so one overload costs minutes whatever the length of a unit.
- Only a first attempt moves to another provider for headroom or for room. An entry that has had an attempt stays on its own provider; the fallback for a lane that cannot start is the one move left to it.
- A failed check is charged only after a rerun that no other writer overlapped, also when a test runner reported the failure.
- An undecided entry holds the gate until the stage session has taken it over.
- One child proves nothing: the probe asks for two subagents at the same time. A record of a real unit that no reported subagent accounts for turns that provider's subagents off until a new probe passes.
- A subagent that is no lead engineer cannot spawn inside a daemon-run stage: the guard refuses it by the caller's agent type, and a pin test fails when a worker agent type gains a spawn tool.
- Every operator decision has a contract that a wrong implementation fails: twelve ready units of each provider start with no setting; a unit on a lane that cannot start runs on Claude at the equivalent rung with the move counted; the review of a native unit holds what its subagents did, and a file a child changed is in a review's scope or among the stray paths.
- A contract builds in a checkout of its stage's base: the two skeleton stages declare every contract file and every function a contract calls.
- `loom check` in a stage whose only writers are queued units names each unit and says that the gate runs when the queue has drained.

Where this plan departs from the program's hand-over or adds to it. Each row is an addition of the author that the operator may strike:

| Addition or departure | Ground | Item |
| --- | --- | --- |
| The throttle class sits on the unit's end in the queue; the session failure table is not changed | the table classifies stage-session close reasons, and its one orchestrator caller passes a constant (`loom/src/orchestrator/core/crash_classification.rs`, read at 62beb743c) | TH6 |
| The daemon ties a started worker to its unit from the first user row of the worker's transcript; the start ledger keeps its row shape | the start hook's payload carries no description and no prompt (`loom-hooks/subagent-start.sh`, read at 62beb743c) | CU3 |
| A stage `native-lane`; the native lane's own queue deleted | the cap and the queue are referenced from files of two proposed stages | NL1 to NL4 |
| `loom subagents start` becomes the session's request for a fix unit | the session no longer starts native units | NL4, DP12 |
| A failed unit check is never charged on its first showing: it gets one rerun when no other writer is started (the failed tests by name, or the command whole); a rerun another writer overlapped is void and repeated at most three times, then the entry is undecided, holds the gate and goes to the stage session with both outputs, charged to no unit | workers of one stage share one checkout; a writer is never held back for a rerun | DP4 |
| A conflict between units is a confirmed failing output that names a path another unit owns | nothing else in the tree detects one | DP9 |
| After a throttle a provider's working limit is half its count, is cut again no sooner than 60 seconds later, rises by one per clean end with a waiter and doubles for each hold period with no signal; one response is applied once; a throttled attempt is retried 60 seconds after its end, a second time after 120 | no throttle was ever observed on the measured installation, so the numbers are a first setting: after its last signal a provider cut from twelve workers to one has no limit again within four minutes | AD1 |
| The shift threshold: a fresh quota window at 75 percent with more than 1,800 seconds to its reset (`ceilings.shift_percent`) | the quota readers of the tree give a used percent and a reset time per window | AD3 |
| A unit whose lane cannot start (the provider's program is missing) and that no licensed provider can take runs on Claude at the equivalent rung | the scheduling report already says that stages listing an unavailable lane run on Claude | AD4 |
| Two skeleton stages | about 330 worker-minutes; the halves share no file and no symbol | SK1 to SK8 |
| Stages `native-subagents` and `native-subagent-tokens`; the gate by probe record; the probe asks for two children at the same time; each child needs token figures of its own; a record no reported child accounts for fails the probe, and on a real unit voids the provider's passing record | the operator's rule that a provider which cannot report keeps subagents off | NS1 to NS9 |
| The daemon runs the probe by itself, once per provider and program version, beside the provider's first unit; cost one short worker run, and none for an agy version whose program lacks the name of the subagent update; a probe that could not run is tried again after six hours; `native.codex_subagents` or `native.agy_subagents` set to false stops it | no actor of a stage can launch a provider from the worktree's build, and a manual step would be forgotten | NS3 |
| After a stage's queue has drained, the stage session spawns its own re-reviews; before that the daemon queues every review | the review gate can ask for further rounds (an open finding, a malformed round, a file changed after the drain) and the daemon queues one unscoped round only | DP6, CU2 |
| A session that waits on unit checks or on room is not treated as hung | the hung-session handling of the tree counts gate jobs and foreground commands, and neither a unit's check job nor a unit waiting for room | DP10 |
| A stage without units has no native lane; its signal says so | the session no longer starts native units, and no queue exists to ask | NL4 |
| The stage `capacity-settings` is folded into `admission` | an earlier plan builds the setting surfaces | CS1, CS2 |

Bounds the operator has not reviewed, each a constant with a test: a lead engineer leads at most three subagents (doctrine at 62beb743c, unchanged); an attempt that ended by throttle, loss or daemon stop is queued again on the same rung at most twice; three void reruns of a failed check; three lost runs of a check job; a Claude worker with no stop, no handback and no transcript growth for the larger of 30 minutes and the stage's own stall bound counts as failed; the hold of 60 seconds, the doubling per quiet hold period and the retry hold of 60 and 120 seconds; a provider whose quota is used up for hours: each unit already on it spends three attempts per rung on its own ladder before Claude takes it over; twelve check jobs of one stage at once (the earlier plan's limit); the stop rule for a session that leaves admitted units unspawned applies at most three times.

## Execution Diagram

```mermaid
graph LR
    QS[queue-skeleton] --> AD[admission]
    QS --> TH[throttle-signals]
    QS --> CU[claude-units]
    QS --> NL[native-lane]
    QS --> DP[dispatch]
    QS --> NS[native-subagents]
    QS --> NT[native-subagent-tokens]
    NK[native-skeleton] --> AD
    NK --> TH
    NK --> CU
    NK --> NL
    NK --> DP
    NK --> NS
    NK --> NT
    AD --> DOC[doctrine]
    TH --> DOC
    CU --> DOC
    NL --> DOC
    DP --> DOC
    NS --> DOC
    NT --> DOC
    DOC --> IV[integration-verify]
    IV --> KD[knowledge-distill]
```

`queue-skeleton` & `native-skeleton` run concurrently; then `admission` & `throttle-signals` & `claude-units` & `native-lane` & `dispatch` & `native-subagents` & `native-subagent-tokens` run concurrently; then `doctrine`, `integration-verify` and `knowledge-distill` in turn.

## Size per stage

Lines outside tests, estimated from the briefs at 62beb743c. `integration-verify` measures the real numbers per stage (its LINE COUNT step).

| Stage | Depth | Added | Deleted |
| --- | --- | --- | --- |
| `queue-skeleton` | 1 | 600 | 0 |
| `native-skeleton` | 1 | 450 | 0 |
| `admission` | 2 | 470 | 110 |
| `throttle-signals` | 2 | 270 | 16 |
| `claude-units` | 2 | 1,030 | 15 |
| `native-lane` | 2 | 245 | 1,040 |
| `dispatch` | 2 | 2,380 | 4 |
| `native-subagents` | 2 | 1,225 | 2 |
| `native-subagent-tokens` | 2 | 285 | 6 |
| `doctrine` | 3 | 190 | 520 |
| Total | | 7,145 | 1,713 |

Stage `native-lane` also deletes 996 lines of whole test files.

## Names of earlier plans bound at the stage base

Every need from an earlier plan is listed in the seam sheet under "Needs from earlier plans", with the stage that builds it. The names below are merged; the worker that meets one reads it at the stage base, binds it in the one function that names it, and reports a difference instead of bending it.

- The lane type, the unit schema and the stage record's units (`crate::models::stage::units::{Lane, UnitSpec, UnitFacts, RiskClass}`, `stage.unit_record.units`); the unit-claims record (`crate::unit_claims::load`, `UnitClaims::is_held`); the units section of the stage signal; the contract writer as a companion session.
- The test jobs of the host-job lane: `host_verify::test_jobs::{submit, load_result, read_log_tail}`, to which unit `w10-check-streams` of stage `dispatch` adds `submit_as` and `load_streams`; that plan is complete, so its files are edited here and its plan is not amended. A refused submit carries a kind: `Capacity` and `NotLive` are submitted again on a later tick, and `Permanent` is a refusal that is no failure of the unit.
- The files due for review: `verify::review::coverage::due_files` with the review rounds, the current fingerprint (`fingerprint::compute_local` in the daemon, never `compute`, which asks the daemon over its own socket) and the exempt set.
- The configuration section `[ceilings]` with `ceilings.max_parallel` and `ceilings.check_commands`, a minimum and a maximum per key (`number_min`, `number_max`), and the figure line beside a setting.
- The statistics export with its closed field types and its frozen contract file; unit `s1-wait-record` adds this plan's numbers there as a planned edit of a frozen test.
- The quiet predicate `tree_writers` with `TreeWriters` and `writing()` in `loom/src/host_verify/submit_quiet_writers.rs`, to which stage `dispatch` adds its own field for queued units.

## Environment inventory

| Need | Stages | State |
| --- | --- | --- |
| crates.io for `cargo` builds | every code stage, `integration-verify` | allowed (`sandbox.network.allowed_domains`) |
| `web/node_modules` for the web tests | `native-skeleton`, `admission`, `integration-verify` | provisioned (`loom.provision`, `bun install --frozen-lockfile --ignore-scripts`) |
| The repository's commit hook (the format check, the maintainability test, the documentation build with warnings denied) | every code stage | each stage's acceptance runs all three, so a failure shows at the gate |
| A running provider (Codex, agy) with credentials | none during the run | not needed: every reader and reducer is built on constructed fixtures; the daemon probes each provider after the install |
| Git history for the line count | `integration-verify` | read by the stage session itself; no acceptance criterion needs it |
| Unix sockets, credentials, host daemons | none | not needed |

## Operator checks after the run

No throttle was ever observed on the measured installation and no capture of a native worker with subagents exists, so three things are proven on constructed input only. After the install:

1. At the first Codex unit and the first agy unit the daemon probes that provider by itself. Read the result: `loom status` shows each provider's subagents as on or off with the reason, and the record under loom's home directory holds the verdict and its reasons. A provider whose probe fails keeps subagents off; the scrubbed capture it stored is the input of the fix. `loom subagents probe --provider codex` (or `agy`) runs a probe by hand. If a later unit's provider wrote a record that no reported subagent accounts for, loom turns that provider's subagents off by itself and shows the unit and the reason; run the probe by hand after reading it. When the first agy version passes, compare one unit's total in `loom usage` with agy's own figure: a version that sent per-call rows for a child and also a combined figure on the parent's turn would count that child twice, which the protocol's draft rules out and the probe does not test.
2. On the first run of a plan with Claude units of each agent type, read `loom status` for an alert that a worker could not be tied to its unit.
3. At the first real throttle of a provider, read the worker's failure text. A text the marker table lacks becomes a row.

## Stages

### Stage: queue-skeleton (the units module, the tick entry and the shared types)

Purpose. The first half of the skeleton (SK1 to SK6, SK8). It merges every type, file schema, registration line and signature of `crate::units` and of the daemon tick that two later stages share: the queue file with its lock and its unit id rule, the ladder table, the wait record, the admission state, the claim tokens, the check of a fix request, the scheduling report fields and the `unit-claim` entry are real; every scheduling decision is a stub that names the stage that fills it. `Orchestrator::tick_units` does nothing yet, so the daemon behaves as at the stage base.

Why a stage of its own. Q1: the seven stages that follow each need these declarations merged before they start, and they write disjoint files only because the shared lines (module roots, the tick call, the report fields, the hook table) are written once here.

Note. The stage's contracts hold after the later stages fill the stubs: none pins a stub. An earlier draft of the stage had two that did (a placement stub that panics, a tick that is inert); they are replaced by `a-written-token-is-admitted-and-its-prompt-head-is-exact` and `the-tick-runs-on-an-idle-daemon`. That a stub names its stage is checked by an `after_stage` search and, at the end of the plan, by the search for the words "replaced by stage" in `integration-verify`.

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- `loom/src/orchestrator/core/run.rs::run_tick` calls `tick_native_workers`; the unit tick is called after it.
- The verification store's no-follow file helpers (`loom/src/host_verify/store_fs.rs`) are private to their module; the queue, the tokens and the admission file reuse them, so their visibility is raised.
- `OrchestratorConfig` carries `max_parallel_sessions`, resolved once at the daemon's start from `loom run -p` or the key `ceilings.max_parallel` (default 6), with no record of which of the two set it; the stage adds that record so that the daemon can read the key again on every tick when the flag is absent.
- The lane type, the unit schema and the test job types were built by earlier plans of the program after 62beb743c; `before_stage` checks them.

Units (the brief of each is named in the YAML):

- `k1-queue`, opus: the queue file with its lock, the unit id rule, the discard, the visibility of the verification store's file helpers, the bind types, the sessions' read grant for the `units` state directory and the visibility `commands::verify`'s contract needs (about 30 min).
- `k2-lane-waits-admission`, codex terra: the ladder table, the wait record, the admission state, the throttle types and the pressure stubs (about 30 min).
- `k3-place-claude-paths`, agy helium: the placement types and stubs, the split of the transcript proof and two visibility changes (about 15 min). After `k1-queue`, `k2-lane-waits-admission`.
- `k4-token-request-attempt-decide`, codex sol: the claim tokens, the request surface, the attempt files and the decision stubs (about 30 min). After `k1-queue`.
- `k5-tick`, agy neon: the tick module with its inert entry, its call in the daemon loop, the flag that records where the stage bound came from, and the queue's discard on reset, retry and a new worktree (about 30 min). After `k1-queue`, `k2-lane-waits-admission`, `k3-place-claude-paths`, `k6-report-cli`.
- `k6-report-cli`, agy helium: the scheduling report's three fields and two alert lines, and the `unit-claim` hook entry (about 25 min).

Order. The main agent writes the module root and the empty files first; the stage's own contract files and their `mod` lines are the contract writer's. `k1-queue`, `k2-lane-waits-admission` and `k6-report-cli` start together; `k4-token-request-attempt-decide` follows `k1-queue`; `k3-place-claude-paths` follows `k1-queue` and `k2-lane-waits-admission`; `k5-tick` follows those three and `k6-report-cli`, beside `k4`.

Risk-checklist walk:

- Filesystem paths and symlinks (queue, token and admission files under the work directory): `queue-file-round-trips-and-refuses-unsafe-input`, `a-unit-id-that-is-no-id-never-enters-a-path`.
- Untrusted input (a queue file any process may read and a stage session could try to write): the same contract: unknown fields, an oversized file and a wrong version are refused, and an unreadable queue holds the gate.
- External data correctness (model ids and efforts of three providers): `the-lane-table-has-a-row-for-every-lane`; the ids are the constants of the provider modules.
- Lifecycle and concurrency (a stub on the daemon loop): `the-tick-runs-on-an-idle-daemon`; `a-written-token-is-admitted-and-its-prompt-head-is-exact` for the token files.
- Reachability from the entry point: `unit-claim-resolves`; the wiring checks on the daemon loop and the hook dispatcher.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| `loom/src/orchestrator/scheduling_report_tests.rs` | `k6-report-cli` | report literals gain three empty fields; no assertion changes |
| `loom/src/sandbox/settings/tests.rs` | `k1-queue` | the pinned list of state read rules gains `units/**` and the two pinned counts go from 10 to 11 |
| `loom/src/orchestrator/core/mod.rs` (`create_test_config`) | `k5-tick` | the test configuration gains the flag field |
| `loom/src/daemon/server/orchestrator_tests.rs` | `k5-tick` | the configuration builder's tests assert the flag field |
| `loom/src/orchestrator/core/spawn_setup/tests.rs`, `loom/src/commands/stage/state_host_job_tests.rs`, `loom/src/commands/stage/skip_retry_tests.rs` | `k5-tick` | one test added in each: the queue goes with a new worktree, a reset and a retry, and stays with a reused worktree |

Critical path. `k1-queue` or `k2-lane-waits-admission` (about 30 minutes), `k3-place-claude-paths` (15), `k5-tick` (30), then review and fixes (20): about 95 minutes, a little above the 90-minute target. The chain is a compile order: the tick's ports name the types of the three units before it. The bind types sit with `k1-queue` so that the tick does not wait for `k4-token-request-attempt-decide`. It cannot be cut further: the native half is already a stage of its own, and `crate::units` is one module tree.

Size outside tests (estimate). About 600 lines added and none deleted.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F`):

- None: the stage changes no behaviour a doctrine sentence describes.

### Stage: native-skeleton (journal events, launch switch, gate and probe stubs, configuration keys)

Purpose. The second half of the skeleton (SK7, SK8 and the native items of NS1 to NS7, NL1, TH1). It merges the native lane's shared declarations: two journal events and their fold, the manifest's launch decision, the launch arguments as a function of one flag that stays off, the reducers' calls into inert children modules, the gate, probe, admission and child token stubs, the `probe` and `watch --queue` entries, and the six configuration keys. Native workers start and run as at the stage base.

Why a stage of its own. Q1, as for `queue-skeleton`; and Q4 against merging the two: about 330 worker-minutes in one stage would pass the 90-minute target twice over, while the two halves share no file and no symbol.

Note. The stage's contracts hold after the later stages fill the stubs. An earlier draft of `the-journal-folds-the-new-events` also pinned the inert gate answer ("no probe yet"); that clause is gone, and the gate's closed default is pinned by `gate-fails-closed` in stage `native-subagents`.

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- `loom/src/native_worker/boundary/mod.rs` builds the Codex launch arguments as a constant that disables the provider's multi-agent feature; the agy handshake announces protocol version 1 with empty capabilities.
- The Codex reducer drops a notification of a thread other than the worker's own (`machine/turns.rs`), and the agy reducer reads only the worker's own session.
- The native records are built as literals in about forty test and test support files; a new field without a default breaks each, which is why two units do nothing else.
- The configuration section this stage adds keys to, and the web fixture rows it copies, are built by an earlier plan of the program.

Units (the brief of each is named in the YAML):

- `n1-journal`, codex sol: the two journal events with their fold, the manifest fields, the two production literals that keep the library compiling and the inert family projections (about 25 min).
- `n2-native-literals`, agy helium: every literal of the native records in the native lane's own tests gains the new fields (about 30 min). After `n1-journal`.
- `n3-other-literals`, agy helium: the same literals in every other test and test support file (about 25 min). After `n1-journal`.
- `n4-launch-reducers`, codex terra: the launch argument as a function of one flag, and the two reducers' call sites into inert children modules (about 30 min). After `n1-journal`.
- `n5-gate-probe-cli`, codex terra: the gate and probe surfaces, the `admit_unit` stub, the child token stubs, and the `probe` and `watch --queue` entries (about 30 min). After `n1-journal`.
- `n6-config-keys`, codex terra: the six configuration keys with their bounds, their tests and the regenerated web fixture (about 30 min).

Order. `n1-journal` and `n6-config-keys` start together; the other four follow `n1-journal`. The contract files and their module lines are the contract writer's. The main agent runs each unit's check after all six units have returned.

Risk-checklist walk:

- Persistence and migrations (journal, manifest and usage records on disk): `the-journal-folds-the-new-events`: a record written before this stage reads unchanged.
- Configuration (six keys with bounds): `each-key-parses-defaults-and-refuses-its-range`.
- External interfaces (the launch arguments and the handshake frame): the boundary and handshake tests of the stage base pass unchanged with the flag off; stage `native-subagents` carries the contracts for the on form.
- Reachability from the entry point: `watch-queue-and-probe-resolve`.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| the native lane's test files listed in `n2-native-literals` | `n2-native-literals` | record literals gain empty fields; no assertion changes |
| the token, usage, status and integration test files listed in `n3-other-literals` | `n3-other-literals` | the same |
| `loom/src/native_worker/boundary/*_tests.rs`, `probe_mac_fixture.rs` | `n4-launch-reducers` | callers pass the flag off |
| `loom/src/user_config/tests.rs`, `config_api/tests.rs`, `config_api/tests/typed_values.rs`, `web/src/components/settings-model.test.ts` | `n6-config-keys` | the key lists and section assertions gain six keys |
| `loom/src/user_config/ceilings_tests.rs` | `n6-config-keys` | the expected text of `to_toml_string_renders_ceilings` gains the four new `ceilings.*` lines |

Critical path. `n1-journal` (about 25 minutes), then the widest of the four that follow (30), then review and fixes (20): about 75 minutes.

Size outside tests (estimate). About 450 lines added and none deleted.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F`):

- `README.md`: the configuration table lacks the six keys and says of `ceilings.max_parallel` that a change applies on the next run (sentinel `update.check_interval_hours`), and the sentence with the sentinel `forty-nine base configuration keys` becomes false.

### Stage: admission (signals hold work back, nothing else does)

Purpose. Every ready unit starts. This stage builds the two things that may change where or when: a working limit that a provider gets only from a rate-limit, quota or overload response on one of its workers and that grows back by clean ends and by quiet time (AD1), and placement, which starts a unit on its own provider and shifts it to another licensed provider when the own one has no room, shows a nearly used quota window or is unavailable (AD3, AD4). A quota reading never stalls a unit and never holds a limit down. The stage also deletes the routing sentences of the stage signal (AD5), stores per run how long ready stages and ready workers waited, why, and how many units were shifted (DP8), and shows those figures beside the five ceiling settings on the three surfaces plan 2 built (CS1, CS2). The rule holds for any project: it reads provider signals and user keys and nothing of a language or a machine. Walked through a single-package Python service whose stage has twelve units on one provider: with no key set and no signal, all twelve start on the first tick; with that provider's weekly window at 80% and a second provider licensed, the next units start on the second; with no second provider they start on the first.

Why a stage of its own. Its files (`loom/src/units/{admission,place}.rs`, `loom/src/quota/pressure.rs`, the budget section, `loom/src/plan_stats/**` and the web statistics schema) are shared with no other stage, and the code stages together pass one session's context and time, so the change is cut by territory behind the skeleton. The wait record and its figure sit here as two units: plan 2 builds the setting surfaces, and what is left would otherwise cost a whole stage lifecycle.

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- `signals/format/budget.rs` holds `QUOTA_PRESSURE_PERCENT = 75.0`, `PRESSURE_MIN_SECS_TO_RESET = 1800`, the private functions `fresh` and `under_pressure`, seven routing constants, `routing_line` and `format_model_budget_section`; only the budget section reads the pressure test, so pressure changes one sentence in a prompt.
- Quota readings come from one poller per provider every 180 s, back off to 900 s on failure and are stale after 600 s (`quota/poller.rs`, `quota/model.rs`); each holds a five-hour and a seven-day window and nothing per minute.
- The statistics record is assembled at run end by `plan_stats::build` and refuses unknown fields on both sides; its literal construction sites outside `build.rs` are in eight test files, all given to `s1-wait-record`.
- Plan 2 builds `plan_stats::waits::figure_line`, the `figure` field of a configuration entry and the inspector line before this stage runs; both setting surfaces list every registered key.

Units (the brief of each is named in the YAML):

- `p1-pressure`, codex terra: moves the freshness and pressure tests into `quota::pressure`, gives the pressure test its threshold as an argument, adds the used percent (about 12 min).
- `a1-admission-limit`, codex terra: the working limit: its transitions and the function that applies one tick's facts (about 28 min).
- `pl1-placement`, codex terra: placement with its view helpers, shift and wait reasons (about 25 min). After `p1-pressure`.
- `b1-budget-routing`, agy helium: deletes the routing constants and their branch from the budget section and edits the tests that pin them (about 20 min). After `p1-pressure`.
- `s1-wait-record`, agy neon: the wait and shift totals on the statistics record, its web mirror and fixtures, and their entries in the export's field list (about 30 min).
- `s2-wait-figure`, agy neon: the five arms of the waiting figure and the contract of each setting surface (about 30 min). After `s1-wait-record`.

Order. `p1-pressure`, `a1-admission-limit` and `s1-wait-record` start together. `pl1-placement` and `b1-budget-routing` start when `p1-pressure` returns; `s2-wait-figure` starts when `s1-wait-record` returns.

Risk-checklist walk:

- Lifecycle and concurrency (a daemon restart, a burst of errors, a limit that never lifts): `a-restart-applies-no-signal-twice`, `limit-recovers-to-no-bound`, `wait-totals-reach-the-archive-and-the-figure` (totals of another plan's run stay out).
- Check-then-use and rule scope (a rule for one provider applied to another; a rule for implement entries applied to review entries): `throttle-lowers-only-its-provider`, `only-a-first-implement-attempt-leaves-its-provider`, `entering-codex-never-at-astra-luna-only-mechanical`.
- Configuration propagation (a key that is registered and never read): `ceiling-caps-the-limit` sets a ceiling other than the default and asserts its effect; `a-leading-signal-shifts-and-never-stalls` builds its views at a stated threshold; `ceilings-keys-on-the-cli`, `ceilings-keys-on-the-screen`, `ceilings-keys-on-the-web`.
- External data correctness (quota readings loom does not own): `stale-quota-reading-is-no-reading`.
- The behaviour the stage exists to add: `no-bound-admits-every-ready-entry`, `a-leading-signal-shifts-and-never-stalls`, `no-room-shifts-to-lowest-used-percent-or-waits`.
- Reachability from the entry point: the pressure functions are reached from the budget section in this stage; placement and the tick function are called by stage `dispatch`, which runs beside this one, so `integration-verify` carries those reachable checks.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| `loom/src/orchestrator/signals/format/budget_tests.rs` | `b1-budget-routing` | seven routing tests and one helper deleted, one assertion edited, one test added |
| `loom/src/orchestrator/signals/format/budget/contract_tests.rs` (a contract file of an earlier plan) | `b1-budget-routing` | seven constants and two tests deleted, two tests renamed and rewritten, one added |
| `loom/src/orchestrator/signals/budget_contract_tests.rs` | `b1-budget-routing` | one test replaced |
| the eight test files that build a statistics record literal (`plan_stats/{contract_tests,agy_contract_tests}.rs`, `plan_stats/export/{tests,convert_tests,contract_tests}.rs`, `plan_overview_tests.rs`, `wire_plan_stats_tests.rs`, `model_tests_plan_stats.rs`) | `s1-wait-record` | two field lines per literal; `export/tests.rs` also extends its closed list `FIELDS`; the snapshot fixture gains the block |

Critical path. `s1-wait-record` (about 30 minutes) then `s2-wait-figure` (30) sets it; the other four units fit beside them. With compile 5, logic probe 10, one review round 15, its fixes 10 and the gate 10: about 110 minutes, above the 90-minute target. What forbids a split is the record field `PlanStatsRecord.waits` in `loom/src/plan_stats/record.rs`: `s2-wait-figure` reads what `s1-wait-record` adds, so a stage for the figure alone would wait for this stage's merge, a level more for 20 minutes less. Moving the pair to a stage beside this one moves the same chain with it.

Size outside tests (estimate). About 470 lines added and 110 deleted.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F`):

- "A signal's `Routing:` line directs the choice": `CLAUDE.md.template`, Rule 7.
- "A signal's `## Model Budget` `Routing:` line directs lane choice": `skills/loom-orchestration/SKILL.md`.
- "when Claude is at 75% or more, straightforward pieces go to Codex" and "at most one routing line": `README.md`.
- "With Claude under pressure, recommend": `skills/loom-plan-writer/references/codex-implementers.md`.

### Stage: throttle-signals (what each provider lane reports)

Purpose. A lagging signal is a rate-limit, quota or overload response of the provider and nothing else. This stage makes each provider lane recognise one from what that lane reports: the Codex error notification the reducer drops at the stage base and a failed turn's message (TH1), the code and message of an agy prompt error (TH2), and the API-error rows of a Claude worker's transcript (TH3), all through one marker table (TH4). An error that matches no row, such as a dropped connection or an expired login, marks nothing and changes no limit; a provider error the table does not know is an ordinary failed attempt (TH5). An attempt that ended with a mark ended by throttle and is queued again on the same rung by stage `dispatch` (TH6). The stage only emits signals; what a signal does is stage `admission`'s. No real throttle of any provider was ever observed, so every row but the 529 row is constructed from the providers' documentation, and every test uses constructed or recorded output.

Why a stage of its own. It owns the reducers of both native lanes and the new marker table and Claude reader, files no other stage edits; the reducer lines stage `native-subagents` needs are merged by the skeleton.

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- `protocol/wire.rs` parses the Codex error notification with its message and `willRetry`; `machine/turns.rs::on_notification` has no arm for it, so it falls to the catch-all and is dropped; a failed turn ends the unit with the provider's message as free text.
- The agy reducer ends a failed prompt as "session/prompt failed: <message>" and reads the error's message only; the error also carries a numeric code.
- API-error rows of a Claude transcript carry `isApiErrorMessage` and an `error` code; the tree reads them for plan sessions only; no hook payload loom registers carries an API error.
- `orchestrator/retry.rs::FAILURE_RULES` is read through `classify_failure`, whose one orchestrator caller passes a constant; no native unit failure reaches it.

Units (the brief of each is named in the YAML):

- `t1-marker-table`, codex terra: the marker table and `classify_text`, a test per row (about 15 min).
- `t2-codex-arm`, codex sol: the Codex reducer's arm for the error notification and the mark before a failed turn's teardown (about 20 min). After `t1-marker-table`.
- `t3-agy-arm`, agy neon: the agy reducer's mark before the end decision of a failed prompt (about 20 min). After `t1-marker-table`.
- `t4-claude-reader`, codex sol: the bounded, offset-based reader of API-error rows in a proven worker transcript (about 25 min). After `t1-marker-table`.

Order. The main agent writes the test module lines first. `t1-marker-table` runs first; `t2-codex-arm`, `t3-agy-arm` and `t4-claude-reader` start together when it returns.

Risk-checklist walk:

- Untrusted input (provider error text, transcript rows): `claude-reader-bounds-each-read`, `claude-auth-network-and-ordinary-rows-are-no-signal`; the table reads at most 4096 bytes of each input.
- Filesystem paths and symlinks (a transcript path from a ledger row): `claude-reader-never-follows-an-unproven-or-linked-path`.
- Lifecycle and concurrency (a retried error, a row read twice, a mark after the end): `codex-retried-throttle-keeps-the-unit-running`, `codex-throttled-failed-turn-marks-before-teardown`, `agy-throttled-prompt-error-marks-before-teardown`, `claude-reader-reads-appended-rows-once`.
- External data correctness (provider messages loom does not own): the 529 row is the one observed form; every other row says in its doc comment that it is constructed; `codex-retried-network-error-marks-nothing` pins that a retried error which names no throttle changes nothing.
- Reachability from the entry point: `classify_text` is reached from both reducers; the Claude reader is called by stage `dispatch`, so `integration-verify` carries that check.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| `loom/src/native_worker/machine/tests_cancel.rs` | `t2-codex-arm` | one test renamed and its error-notification assertion deleted: it pinned the dropped notification |
| `loom/src/native_worker/acp/test_support.rs` | `t3-agy-arm` | the helper `err` calls a new helper that takes a code; behaviour unchanged |

Critical path. `t1-marker-table` about 15 minutes, then the widest of the other three about 25; with compile 5, logic probe 10, review 15, fixes 10 and the gate 10: about 90 minutes.

Size outside tests (estimate). About 270 lines added and 16 deleted.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F`):

- None: no doctrine sentence names the dropped notification or a throttle class.

### Stage: claude-units (the session spawns what the queue names)

Purpose. Claude units stay subagents of the stage session (operator). This stage makes the queue binding on that session: inside a daemon-run stage the spawn guard refuses any writing spawn of the main agent that is not an admitted unit with its exact agent type, model and effort, and says in the refusal what to spawn and that only the stage's main agent or a lead it spawned creates Claude subagents (CU1, CU2). A rename claims a unit, so two spawns never take one. The daemon ties each started worker to its unit from the prompt in the worker's own transcript, and an unreadable transcript neither stalls the stage nor lets a unit be spawned twice (CU3, CU4). The session learns of admitted units from `loom subagents watch --queue` (CU5), and the Stop hook blocks a stop, at most three times, while admitted units are unspawned (CU6). Outside a daemon-run stage the guard behaves as at the stage base. Nothing here caps how many units a session spawns: the queue names as many as are ready.

Why a stage of its own. It owns the spawn guard, the hook command, the token and binding files and the watch's queue files; the claim, the guard and the binding meet in one hook call and are one trust decision, and no other stage edits those files.

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- The start hook's payload carries the agent id, the agent type, the session id, the prompt id and the transcript path, and no description or prompt; the brief handoff delivers nothing when two spawns of one agent type share a prompt (`loom-hooks/subagent-start.sh`, `loom-hooks/_spawn_policy.sh`).
- The first row of type `user` in a worker's transcript is the Agent call's prompt, verbatim. It is the first row of the file up to Claude Code 2.1.351, as in the two captured fixtures the tree holds (`loom/tests/fixtures/plan_session/transcripts/`). From 2.1.352 on, one to nine `attachment` rows that forward the parent session's instructions stand before it in about three of four transcripts of stage sessions (measured on 2026-12-23 over 322 transcripts; at most 40 KiB up to and including the prompt row). The contract `each-agent-type-binds-by-prompt-head` writes that shape, and one operator check covers a later change.
- The lifecycle journal gives a Claude worker no failed end: every recorded stop has the state `completed`, and nothing builds `Failed` or `Cancelled` for a Claude worker (`subagent_lifecycle/validation.rs`, `loom-hooks/subagent-stop.sh`). An end on an API error is read from the transcript (CU4).
- The guard denies by exit 2 with text on stderr and never rewrites a call; a source test forbids the two rewriting fields in the guard's files. `_spawn_policy.sh` holds 399 lines, so new guard logic is a new sourced file.
- The watch rejects an empty worker set and nothing lets the daemon wake a waiting session; the Stop hook's decision blocks only while children are quiet, with a cap of three kept in a marker file.
- A hook script is embedded through `loom/src/fs/permissions/constants.rs`; a removed script stays on disk after an install unless its name is in `RETIRED_HOOK_ASSETS`.

Units (the brief of each is named in the YAML):

- `a-token-claim`, opus: the claim by no-follow rename, the give-back, the claim time and the one spawn-line format (about 22 min).
- `b-guard-shell`, opus (why: a guard that must fail closed inside a daemon-run stage and change nothing outside one, sourced under set -euo pipefail into a hook whose exit code decides a spawn): the new sourced hook file with its four conditions, three exempt agent types and the refusal of a worker's spawn, the guard call that fails closed, the registration, the four hand-installed hook subsets, the hook test, and the removal of the earlier plan's held-unit arm (about 30 min).
- `g-worker-ends`, codex sol: the two readers of a worker's transcript: the prompt's first line, and whether and how the worker ended (about 20 min).
- `c-bind`, opus: ties start rows to tokens by the prompt's first line; the give-back, a start later than the give-back, the unbound case and the lost end (about 27 min). After `a-token-claim` and `g-worker-ends`.
- `d-unit-claim`, opus: `loom hook unit-claim`: compare, claim, the pass for a review after the drain, the verdict envelope and the denial text (about 27 min). After `a-token-claim`.
- `e-watch-queue`, agy neon: `loom subagents watch --queue`: the wait, its exits and the stray paths (about 23 min). After `a-token-claim`.
- `f-stop-rule`, agy neon: the queue's answer (`units::watch::answer`), and the Stop rule with its own cap and the one call from the Stop hook's decision (about 27 min). After `a-token-claim`.

Order. `a-token-claim`, `b-guard-shell` and `g-worker-ends` start together; `d-unit-claim`, `e-watch-queue` and `f-stop-rule` start in one message when `a-token-claim` returns, with `c-bind` when `g-worker-ends` has returned too. Seven workers, one more than the usual six: the transcript readers are a unit of their own because the binding with them would take about 40 minutes.

Risk-checklist walk:

- Untrusted input (a description and a prompt a model wrote into a tool call; unit ids that enter a path): `a-spawn-the-queue-does-not-name-is-denied`; unit ids are validated before they enter a path.
- Filesystem paths and symlinks (the queue file, the tokens, a transcript): `a-symlinked-queue-denies`, `a-symlinked-transcript-binds-nothing`.
- Lifecycle and concurrency (two spawns of one unit, a replaced session, a row that cannot be read, a Stop block that re-arms): `concurrent-claims-admit-one-spawn`, `two-guard-processes-claim-one-unit`, `a-replaced-session-loses-its-workers`, `an-unreadable-first-row-neither-stalls-nor-spawns-twice`, `admitted-units-block-a-stop-three-times`, `the-watch-command-reports-a-blocked-chain`.
- Check-then-use and rule scope (a rule for daemon-run stages applied elsewhere; binding by order where content decides): `a-stage-without-a-queue-passes`, the test `a_reviewer_the_queue_does_not_name_is_denied_before_the_drain`, `same-type-units-bind-by-prompt-head`, `each-agent-type-binds-by-prompt-head`.
- External data correctness (the shape of a worker transcript): the binding fixtures put a forwarded `queued_command` row before the prompt row, as Claude Code writes it since 2.1.352; the unbound case covers a shape that changes again.
- Reachability from the entry point: `the-installed-guard-denies-an-unnamed-spawn` drives the installed hook with the built binary; `the-watch-command-reports-a-blocked-chain` drives the queue watch with it, and `no-drain-before-the-unscoped-review` covers the watch's answer.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| `loom/tests/integration/hooks_spawn_guard.rs`, `loom/tests/spawn_guard_model_contracts.rs`, `loom/tests/reviewer_brief_guard_contracts.rs`, `loom/tests/spawn_compaction_contracts.rs` | `b-guard-shell` | the hand-installed hook lists gain the files the guard now sources |
| `loom/tests/integration/hooks_spawn_guard_gate.rs` | `b-guard-shell` | the source test that forbids a rewritten call covers the new file |
| `loom/src/fs/permissions/tests/hooks_tests.rs` | `b-guard-shell` | the sourced-only list gains one entry |
| the tests of the earlier plan's held-unit guard arm, where they exist at the stage base | `b-guard-shell` | deleted with the arm and named in the unit's report |

Critical path. `a-token-claim` (about 22 minutes) then the widest of `c-bind`, `d-unit-claim` and `f-stop-rule` (27) sets it, with `b-guard-shell` (30) and `g-worker-ends` (20) beside `a-token-claim`; with compile 5, logic probe 10, review 15, fixes 10 and the gate 10: about 100 minutes, above the 90-minute target. What forbids a split is `loom/src/units/token.rs` and the guard that calls it: the claim, the hook command and the shell guard are one trust decision, and a guard that merges without the claim it calls fails closed and refuses every spawn of every running stage until the other half merges.

Size outside tests (estimate). About 1,030 lines added and 15 deleted, beside the 43 lines of `_unit_claims.sh`.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F`):

- "Then run ONE `loom subagents watch --worker claude:<agent-id>`": `skills/loom-orchestration/SKILL.md`, with its byte-for-byte copy in `loom/src/orchestrator/signals/tests_doctrine_waiting.rs`.
- "`--worker claude:<agent-id>` per Claude subagent in the wave": `loom/src/orchestrator/signals/format/native_doctrine.rs` and its golden fixtures.
- New surface the doctrine may quote: the spawn-line format, the three exempt agent types, `loom subagents watch --queue` with exits 0, 7 and 8.

### Stage: native-lane (the daemon admits, the lane's own queue goes)

Purpose. Codex and agy units keep their launch path: the native lane admits and supervises them. What changes is who asks. The daemon admits a unit itself through `admit_unit`, with the brief as bytes (NL1); a unit id may move to another provider once its earlier invocations are ended and released (NL2); and the lane's own waiting disappears, because the unit queue is the only place a unit waits: the queued limit, the `--after` chains and every reader of them are deleted (NL3; the fixed cap of six per stage is already gone from the tree). The stage session no longer starts native units, so `loom subagents start` becomes its request for a fix unit, which the daemon queues on Claude (NL4). A stage without units has no native lane: its work goes to Claude workers. The earlier plan's refusal for held units goes with the session-side admission (NL2a). The boundary, the proxy, the record store and the supervisor are not touched.

Why a stage of its own. The native queue is referenced from the admission files, the runner, the journal model, the watch and the command line. Cut across two stages, a constant one stage deletes would still be named in the other's files; one stage owns them all, and the hand-over's shape is changed by this one stage (an addition of the author).

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- `admit_start` checks ids, models, the stage's licence, the brief (a path under the canonical worktree, opened without following links, bounded, digest compared), unverified records, the unit's provider and a running unit, then predecessors; the owner check, the executing check and the stage admission lock live in `inbox_drain/worker_control.rs`.
- The fixed cap (`MAX_ACTIVE_PER_STAGE`, `check_capacity`) is already gone from the tree (read at 39d8f92d8). `MAX_QUEUED_PER_STAGE` and `MAX_PREDECESSORS` are read in the chain admission, the start command and the relay guard's grammar.
- Whole files that go, measured with `wc -l` at 3d7d3271f: `admission_chain.rs` 156, `runner_chain.rs` 222, `fix_lane.rs` 37, and the test files `runner_chain_tests.rs` 320, `chain_contract_tests.rs` 351, `fix_lane_tests.rs` 115, `native_cli_fix_lane_contract_tests.rs` 129, `loom/tests/queued_native_wait_contracts.rs` 81.
- No test checks doctrine commands against the command line, so the doctrine text that names the removed flags stays green and stale until the `doctrine` stage.

Units (the brief of each is named in the YAML):

- `u1-admit-unit`, opus: `admit_unit` on a brief given as bytes, and the narrowed provider check (about 25 min).
- `c1-cli-request`, codex sol: the new flags and payload of `loom subagents start`, the fix-lane deletion, the status lines (about 30 min).
- `g2-guard-and-arm`, opus: the relay guard's grammar for the new flags and the Start arm that calls the fix request (about 30 min).
- `r1-queue-readers`, agy helium: deletes every reader and test of the native queue outside its definitions (about 25 min).
- `d1-admission-delete`, codex terra: deletes the session-side admission, the chain admission and the held-unit refusal; ports the admission and contract tests (about 25 min). After `u1-admit-unit`, `c1-cli-request`, `g2-guard-and-arm`, `r1-queue-readers`.
- `m1-queue-delete`, agy helium: deletes the definitions: the two constants, the queued phase and events, the chain runner, the chained claim branch (about 15 min). After `d1-admission-delete`.

Order. The skeleton declares the two contract modules and creates their files. Wave one, one message: `u1-admit-unit`, `c1-cli-request`, `g2-guard-and-arm`, `r1-queue-readers`; the main agent compiles when `c1-cli-request` and `g2-guard-and-arm` have both returned. Then `d1-admission-delete`, then `m1-queue-delete`.

Risk-checklist walk:

- Untrusted input (unit ids, models, check commands of a fix request): `admit-unit-refuses-ids-models-licence-and-unverified`, `guard-pins-a-fix-request-and-refuses-native-flags`.
- Filesystem paths and symlinks (the brief): `admit-unit-takes-a-brief-from-outside-the-worktree`: admission reads no path; the worktree reader keeps its containment for the fix request.
- Lifecycle and concurrency (a unit admitted twice, a unit that moves provider while held): `a-unit-failed-and-released-on-codex-is-admitted-on-agy`, `a-unit-held-on-another-provider-is-refused`.
- Check-then-use and rule scope (a count of workers left in the lane): `seven-units-of-one-stage-are-admitted`.
- Reachability from the entry point: the fix request is reached from the worker-control arm (`reachable`); `admit_unit` is called by stage `dispatch`, so `integration-verify` carries that check.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| `runner_chain_tests.rs`, `chain_contract_tests.rs`, `fix_lane_tests.rs`, `native_cli_fix_lane_contract_tests.rs`, `loom/tests/queued_native_wait_contracts.rs` | `m1-queue-delete`, `d1-admission-delete`, `c1-cli-request`, `r1-queue-readers` | deleted whole |
| `ingress_contract_tests.rs`, `provider_contract_tests.rs` (native lane) | `d1-admission-delete` | the chained half removed; the seventh-worker, start and brief tests ported to `admit_unit` and `read_worktree_brief` |
| `loom/src/unit_claims/contract_tests.rs` (a contract file of an earlier plan) | `d1-admission-delete` | the test of `refuse_held_unit` deleted with its helper and import; stage `dispatch`'s `a_held_entry_is_not_placed` replaces it |
| `control_subagents/provider_contract_tests.rs`, `control_subagents/tests.rs`, `loom-hooks/tests/loom-control-subagents.sh` | `g2-guard-and-arm` | rewritten to the new spelling |
| `admission_tests.rs`, `runner_repair_tests.rs`, `runner_tests.rs`, `index_tests.rs`, `claim_tests.rs`, `store_tests.rs`, `model_tests.rs`, `tokens_jobs_tests.rs`, `wait/native_tests.rs`, `worker_control_tests.rs`, `native_cli_*tests.rs`, `payload_tests.rs`, `subagents_dispatch_e2e.rs` | the unit that owns each | the tests of the chain and the removed flags deleted; each brief lists them by name |
| `native_start.rs` (its inline `mod tests`) | `c1-cli-request` | deleted with `resolve_model` |

Critical path. The chain `c1-cli-request` (about 30 minutes), `d1-admission-delete` (25), `m1-queue-delete` (15) sets it. With compile 5, logic probe 10, review 15, fixes 10 and the gate 10: about 120 minutes, above the 90-minute target. What forbids a split are the two constants in `loom/src/native_worker/ids.rs` and the queued phase in `loom/src/native_worker/model.rs`: the chain is one deletion in three steps (the new request path, then the session-side admission the old path called, then the definitions), and a definition goes only after its last reader is gone so that the tree compiles after every unit. Cut into two stages, a constant one stage deletes would still be read by a file of the other.

Size outside tests (estimate). About 245 lines added and 1,040 deleted, plus 996 lines of whole test files.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F`):

- "loom subagents start --provider": `README.md`, `CLAUDE.md.template` (the native row of Rule 7), `skills/loom-orchestration/SKILL.md`, `skills/loom-plan-writer/SKILL.md` and three of its references, `signals/format/native_doctrine.rs`, `signals/format/agy.rs`, the three golden fixtures, and the pin tests that assert it.
- "--after" and its chain text; "at most 6 running workers"; "up to 6 workers at once"; "32 queued"; "is refused (exit 3). Fixes go to a Claude worker"; "admitted as <invocation id>"; "start it only after `loom request status`".
- The refusal text of `loom_native_lane_refusal` in `loom-hooks/_spawn_policy.sh`, which prints a start command with a removed flag (stage `claude-units` owns that file's guard; the text is listed for the doctrine stage).

### Stage: dispatch (the daemon tick that schedules every unit)

Purpose. This stage is the scheduler. It fills a stage's queue from the plan's units before the stage session is launched (DP1) and runs one tick per daemon tick (DP2): it ties started workers to their units, settles the ones that returned, runs each unit's check as a test job and judges it (DP4), queues a failed unit one rung up on its own provider with what the attempt left (DP5, DP7), queues a review per passed unit until it queues the stage's one unscoped review (DP6; later re-reviews are the stage session's own), turns a top-rung failure, an open design question and a conflict between units into a lead entry (DP9), places every waiting entry with stage `admission`'s rules and starts it, and records waits and shifts (DP8). A unit that is queued and not yet spawned keeps the gate from starting (DP10); stages at once becomes a setting (DP11); and the stage session's fix request becomes a queue entry on Claude (DP12). While the queue moves by itself the silent stage session is not taken for a hung one (DP10). Walked through a project whose check is a script no test-runner adapter reads, a stage of four units: all four start on the first tick; the first unit's script fails while two others are still writing, so the result is unconfirmed; when no other writer of the stage is out the script runs again with nothing overlapping it, and that result decides. For a project whose runner an adapter reads, the rerun is of the failed tests by name; no failure is charged on its first showing.

Why a stage of its own. Its files (the tick under `loom/src/orchestrator/core/unit_dispatch/`, the pure decisions under `loom/src/units/decide/`, the stage executor, the quiet predicate and the monitor's hold on a silent session) are edited by no other stage, and it is the consumer of the other six: it compiles against their stubs and its tests fake them through one ports trait.

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- The main loop calls `tick_native_workers` after `tick_host_jobs` and before `start_ready_stages` (`orchestrator/core/run.rs`); the skeleton adds the unit tick after it.
- Every stage start, a handoff or crash relaunch included, passes through `start_worktree_stage` from the queued state, so the fill is idempotent.
- Reset, retry and the creation of a new worktree drop a stage's unit claims (`loop_recovery/mod.rs`, `skip_retry.rs`, `spawn_setup.rs`, read at 39d8f92d8). The skeleton adds the queue's discard at all three, under the stage admission lock.
- A unit's `owns` entries are paths or globs relative to the stage's `working_dir`, and a unit's check runs from there (`models/stage/units.rs`, `unit_claims_check.rs::map_units`, the plan writer's verification rules, read at 39d8f92d8); due files and changed paths are from the repository root.
- The monitor replaces a stage session after three silent response budgets unless a gate job, a foreground command, a running Claude subagent or an active native worker holds it; a test job holds nothing, and the takedown cancels the stage's test jobs (`monitor/hung_latch.rs`, `recover_hung_forward.rs`, `takedown_jobs.rs`, read at 39d8f92d8).
- A test job's log holds stdout and stderr in one text under headings, and `test_jobs::submit` mints the job id itself; only the drain of the workers' requests queues under a claimed id (`host_verify/child_test.rs::full_log`, `test_jobs/queue.rs::queue_test_job`, read at 39d8f92d8).
- A native outcome of `Succeeded` can stand beside `Ownership::Unverified`, which only an operator's release changes (`native_worker/supervisor/teardown.rs::settle`, `index_fold.rs`, read at 39d8f92d8).
- `test_jobs::load_result` answers `Cancelled` also for a job that failed before its command ran (`test_jobs/outcome.rs`, read at 39d8f92d8).
- `start_ready_stages` compares `active_sessions.len()` with `max_parallel_sessions` and keeps `queued_since` in memory; nothing records how long a ready stage waited.
- `testrun::classify` gives passed, failed, build failed, not selected or unparsed for one recognised invocation; a command no adapter recognises has no classification.

Units (the brief of each is named in the YAML):

- `w1-decide-lifecycle`, codex terra: the pure fill with its paths mapped to the repository root, readiness, holds and the retry hold after a throttle, how an attempt ended, the same-rung requeue, escalation and exceptions (about 30 min).
- `w2-decide-checks`, codex terra: the pure check judgement, the attributable rule, the run verdict, the conflict path match, review entries and stray paths (about 30 min).
- `w3-attempt-files`, codex sol: the attempt brief with its byte bounds, evidence and check-run records, fix and review briefs, the stray file, and the test double of the ports (about 30 min).
- `w4-tick-stage`, opus (why: the order inside one pass decides whether a start, a throttle mark and an end are each seen once, and one entry's file error must not discard the stage's pass): one stage's pass: holds, binding, throttle marks of every provider, settling, escalation, reviews, stray paths (about 30 min). After `w1-decide-lifecycle`, `w2-decide-checks`, `w3-attempt-files`.
- `w5-tick-place`, opus (why: the lock order between the stage admission lock and the queue lock, and the crash windows between a queue write and a token or an invocation, are invariants no unit test exercises): the tick's entry and the keys read again, the admission state before placement, placement over every stage, tokens and native admissions, refusals, waits and shifts (about 30 min). After `w1-decide-lifecycle`, `w2-decide-checks`, `w3-attempt-files`.
- `w6-executor-request-quiet`, codex sol: the stages-at-once bound and the stage wait, the fill call, the report lists, the fix request, and queued units as writers for the gate (about 30 min). After `w1-decide-lifecycle`, `w3-attempt-files`.
- `w7-session-hold`, opus (why: a hold that is too wide keeps a dead session and one that is too narrow kills a waiting one, with the stage's test jobs): the monitor's hold on a stage session whose queue moves without it (about 20 min).
- `w8-check-jobs`, opus (why: a unit is charged or passed on what this file believes about who else wrote the tree, and its job ids cross a daemon restart): a unit's check: submission, the one quiet rerun, void and lost runs, the verdict (about 30 min). After `w1-decide-lifecycle`, `w2-decide-checks`, `w3-attempt-files`.
- `w9-live-ports`, codex sol (why: every method binds code of another stage or plan, and no other worker's test runs one): the live ports and the fill (about 28 min). After `w1-decide-lifecycle`, `w3-attempt-files`, `w10-check-streams`.
- `w10-check-streams`, codex terra: the test-job lane keeps the two output streams of a job apart and whole, and takes a job id the caller stored first (about 15 min).

Order. The main agent first writes the test module lines and moves the live ports into a file of their own. `w1-decide-lifecycle`, `w2-decide-checks`, `w3-attempt-files`, `w7-session-hold` and `w10-check-streams` start together; `w4-tick-stage`, `w5-tick-place`, `w6-executor-request-quiet`, `w8-check-jobs` and `w9-live-ports` start together when the first three and `w10-check-streams` have returned.

Risk-checklist walk:

- Lifecycle and concurrency (a daemon restart mid-check or between a start's record and the start, a relaunched stage, two ticks and a session request on one queue): `check-job-ids-survive-a-daemon-restart` (a start cut short included), `an-amended-units-owns-reach-its-queued-entry`, `throttled-attempt-is-queued-on-the-same-rung`, and the workers' tests that one entry's unreadable brief stops neither the pass nor the placement; the lock order is an invariant the opus unit `w5-tick-place` owns.
- Check-then-use and rule scope (a failure charged to the wrong unit; a ladder rule applied across providers): `a-failure-is-charged-only-after-a-quiet-rerun`, `own-failure-climbs-one-rung-on-each-ladder` (the top rung included), `codex-luna-only-for-a-mechanical-unit-and-astra-never-an-entry-lane`.
- Configuration propagation (a ceiling that is set and never read; a stage with another working directory): `codex-ceiling-six-admits-six-and-the-seventh-waits` sets a ceiling other than the default and asserts its effect; `an-amended-units-owns-reach-its-queued-entry` and `check-job-ids-survive-a-daemon-restart` run a stage whose working directory is `web`.
- A signal with no reader: `a-running-native-units-throttle-sets-a-working-limit` drives a native throttle mark to the admission state.
- Filesystem paths and symlinks (briefs and evidence the daemon writes): `a-fix-brief-is-never-written-through-a-symlink`.
- Untrusted input (a fix request from a session): `fix-request-queues-a-fix-entry-on-claude`.
- The behaviour the stage exists to add, and reachability: `twelve-independent-units-start-on-the-first-tick`, `pending-and-undecided-units-hold-the-gate`; `reachable` from the main loop, the stage start and the quiet predicate.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| `loom/src/host_verify/submit_quiet_tests.rs`, `loom/src/commands/verify_timing_tests.rs` | `w6-executor-request-quiet` | tests added; the one literal of the writers value is in `submit_quiet_writers.rs`, in no test |
| `loom/src/host_verify/child_test_tests.rs`, `loom/src/host_verify/test_jobs/queue_tests.rs` | `w10-check-streams` | tests added; one literal of `Claim` gains `Some(..)` |
| `loom/src/orchestrator/monitor/hung_latch_hold_tests.rs`, `loom/src/orchestrator/core/event_handler/recover_hung_forward_tests.rs` | `w7-session-hold` | tests added |

Critical path. Two waves: `w2-decide-checks` (about 30 minutes) then `w4-tick-stage` or `w8-check-jobs` (30) is the longest chain, and `w1-decide-lifecycle` then `w5-tick-place` equals it. Ten units are more than the six rule 8 of `common.md` names: they run in two waves of five, no file has two owners, and fewer units would each pass 30 minutes. With compile and seams 5, logic probe 10, review 15, fixes 10 and the gate 10: about 110 minutes, above the 90-minute target. What forbids a split are the decision functions under `loom/src/units/decide/` (`run_verdict`, `settle`, `escalate`): the tick's tests drive their real bodies, since a stub panics, and a second stage for the tick would wait for the whole stage of the decisions and for its merge, which costs more than the 20 minutes over.

Size outside tests (estimate). About 2,380 lines added and 4 deleted.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F`):

- The README row of `ceilings.max_parallel` says a change applies on the next `loom run`: it becomes false, since the daemon reads the key again on every tick (unit `w5-readme-agents-orphans` corrects it). New surface the doctrine may name: the attempt brief; the review entries; the stray paths the watch prints.

### Stage: native-subagents (on only where a probe shows they are reported)

Purpose. A Codex or agy worker may have subagents of its own (operator). They are part of their unit: one brief, one set of owned paths, one check, one place in the queue (NS1). This stage builds the switch on both launches, the gate that decides it per provider from evidence, and the probe that produces the evidence on the user's machine (NS2, NS3); the reducers' handling of a child's start, end and errors (NS5, NS8); the cancel of live children at the deadline (NS9); and the record of a unit's children for the stage session and for the review brief (NS5, NS6). Nothing here depends on a language or a toolchain: the gate reads what a provider reports about its own children.

Why a stage of its own. Its files are new modules beside the reducers, the launch arguments, the handshake, the gate and the probe; no other stage edits them, and the lines it needs inside other stages' files are merged by the skeleton.

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- loom starts Codex with `--disable multi_agent`, with the comment that token accounting follows one thread per worker (`native_worker/boundary/mod.rs`, `APP_SERVER_ARGS`); a test pins the arguments. In Codex 0.179.0 that switch governs only the first version of the feature: every model loom offers selects the second, so the worker still has the tools to spawn subagents. `-c agents.enabled=false` removes them (checked on 2026-12-23 with `codex debug prompt-input`, no model run).
- The Codex reducer holds one thread id and drops a notification of any other thread; server requests are answered by method, whatever the thread.
- loom opens the agy session at protocol version 1 with empty client capabilities and reads only message chunks and tool calls of the worker's own session.
- The emptiness proof is per process: an empty process namespace on Linux; session, group and environment marker on macOS. A child thread or process stays inside it.
- The supervisor's provider log keeps the frames a provider sends, re-serialised, up to 4 MiB; the frames loom sends are not logged.
- Codex 0.163 to 0.179 (read on 2026-12-23 in rollouts it wrote): a spawned child has a rollout of its own whose first row names the root thread as `session_id`; its token figures start at zero, also when it inherits the parent's history.
- agy 1.6.2 (read on 2026-12-23, no prompt sent): its program holds the name of the message update and not that of the subagent update, which is the free test the daemon makes before a paid probe (the protocol lets no agent announce subagent reporting, and the `initialize` answer is the same with and without loom's opt-in); its workers can start subagents all the same, and the prompt's answer states one combined usage (NS4a).
- Not known, and decided by the probe: whether a Codex child's notifications reach the worker's own connection, and what a later agy version reports.

Units (the brief of each is named in the YAML):

- `s1-launch-switch`, agy helium: the Codex launch arguments and the agy handshake, on and off (about 20 min).
- `s2-codex-children`, codex sol (why: reducer state over child-thread notifications that no capture shows, beside the parent's interrupt and hand-off state): Codex child threads: the journal events, the throttle mark, the deadline's interrupt (about 30 min).
- `s3-agy-children`, agy neon (why: protocol drafts with no capture, and the rule that keeps per-call usage from counting a call twice): agy children: the subagent announcements, the failure mark, per-call usage, the child cancel (about 30 min).
- `s4-gate`, opus (why: it decides when the boundary launch changes; a verdict that passes on an error turns unproven provider behaviour on for every worker): the probe record, the version test, the verdict, the launch decision and the state lines (about 30 min).
- `s5-probe`, opus (why: it starts a real provider through the real boundary and supervisor outside a stage, and its scrub decides what provider traffic is written to disk): `loom subagents probe`: the run through the boundary, the scrub, the record, the background start with the free look at the agy program, the audit of a real unit (about 40 min).
- `s6-family-status`, agy helium: the children line, the family record for the review brief, the scheduling alerts (about 20 min).

Order. The contract module lines and the empty contract files are the skeleton's. All six units start together.

Risk-checklist walk:

- Untrusted input and external data correctness (provider frames no capture shows): every fixture is marked constructed and carries present, null and absent forms; `foreign-thread-noise-changes-nothing`, `agy-child-journaled-unknown-kinds-ignored`, `scrub-drops-paths-keeps-forms`; the gate fails closed where a real capture differs.
- Configuration propagation (a key or a verdict that is never read): `launch-off-disables-subagents`, `agy-handshake-off-is-todays`, `gate-fails-closed`, `a-probe-needs-its-key-and-its-lock`.
- Lifecycle and concurrency (a child's turn against the parent's, the deadline): `child-thread-start-end-journaled`, `child-throttle-marks-without-ending`, `deadline-interrupts-live-children-first`, `agy-own-per-call-usage-counted-once`, `children-that-did-not-run-together-fail-the-gate`.
- Filesystem paths (the record and the capture under loom's home directory): covered by the gate unit's tests of a symlinked and an unreadable record; the scrub contract covers what is written.
- Reachability from the entry point: the probe from the command (`reachable`); the launch decision, the family record and the state lines are called by stages beside this one, so `integration-verify` carries those checks.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| `loom/src/native_worker/machine/tests.rs` | `s2-codex-children` | one test renamed; two assertions change from no action to one child event |
| `loom/src/native_worker/boundary/codex_home_tests.rs` | `s1-launch-switch` | `argv_disables_multi_agent` expects the new off list |

Critical path. Six units side by side, the longest about 40 minutes; with compile 5, logic probe 10, review 15, fixes 10 and the gate 10: about 90 minutes.

Size outside tests (estimate). About 1,225 lines added and 2 deleted.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F`):

- None becomes false. Additions the doctrine stage writes: `loom subagents probe`, the keys `native.codex_subagents` and `native.agy_subagents`, that a Codex worker has subagents only where the probe passed, and that agy 1.6.2 may use subagents whatever loom asks, counted in the unit's total (NS4a).

### Stage: native-subagent-tokens (their tokens are counted)

Purpose. The operator requires that a native worker's subagents enter loom's accounting. This stage makes the token readers count a child wherever a native worker is counted (NS7): the live flow, scoped `loom usage` and the job views, attributed to the unit and its provider. The join is the unit's own journal: a rollout counts for a unit only when the journal names its thread, because on one platform every worker's rollouts land in one shared directory. A child that reported no figures is shown as not reported, and the statistics record counts such units.

Why a stage of its own. The accounting readers under `loom/src/tokens/` and `loom/src/commands/usage/` are edited by no other stage, and with them stage `native-subagents` would pass six units.

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- Discovery matches one rollout file per Codex worker by the thread id in its file name (`tokens/discover.rs`); scoped usage drops every rollout row whose thread is not selected and counts it as foreign (`commands/usage/codex_scope.rs`).
- On Linux the boundary binds the host's Codex sessions directory into the worker; on macOS rollouts are moved into the same tree after the run. No directory is a worker's own.
- A child's rollout names the root thread of its tree as `session_id` in its first row (Codex 0.163 to 0.179, read on 2026-12-23). The completeness check uses that field; the join that counts a child uses the unit's journal alone.
- The rollout of a child that inherits its parent's history has the parent's `session_meta` as its second row. `codex_provider.rs` reads two thread ids in one file as a conflict, and scoped usage then drops the file.
- agy usage is one journal event per answered prompt; the job views read those events for agy only.

Units (the brief of each is named in the YAML):

- `b1-child-tokens`, opus (why: an accounting reader over the shared Codex sessions tree: a wrong join counts another worker's or the user's rollouts, and a fork counts twice): child threads join the live flow; the fork baseline; a unit's child figures and the count of units whose children reported none (about 30 min).
- `b2-usage-scope`, opus (why: the scope join decides which rows of the shared store belong to a stage): scoped `loom usage`: a child's rows kept, also when its rollout starts with the parent's history; its replay dropped; the notes of the printed report (about 30 min). After `b1-child-tokens`.

Order. The contract module lines and the empty contract files are the skeleton's. `b1-child-tokens`, then `b2-usage-scope`.

Risk-checklist walk:

- External data correctness (rollout rows and usage events of a child that no capture shows): fixtures marked constructed with present, null and absent forms; `forked-child-replay-not-counted`.
- Check-then-use and rule scope (a join that is right for one worker and wrong for its neighbour): `second-workers-rollout-never-counted`, `scoped-usage-keeps-child-rows-drops-replay`.
- Reachability from the entry point: `reachable` from discovery; the job view line is printed by stage `native-lane` from the field the skeleton adds.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| `loom/src/tokens/{checkpoint_tests,tracker_tests,pass_memo_tests}.rs` | `b1-child-tokens` | `not_before: None` in each of the four `Source` literals |
| `loom/src/tokens/codex_line_tests.rs` | `b1-child-tokens` | three expected timestamps become full times of the same instants |
| `loom/src/commands/usage/{codex_scope_tests,codex_provider_tests}.rs` | `b2-usage-scope` | the new fields, with their empty value, in each literal of `StageThread`, `CodexScope::Threads` and `ScopeOutcome`; two new tests |

Critical path. `b1-child-tokens` (about 30 minutes) then `b2-usage-scope` (30) sets it; with compile 5, logic probe 10, review 15, fixes 10 and the gate 10: about 110 minutes, above the 90-minute target. What forbids a split is `tokens::children::child_threads_in` in `loom/src/tokens/children.rs`: the scope join of `b2-usage-scope` calls the body `b1-child-tokens` writes, and its tests fail on the stub. A stage for the join alone would wait for this stage's merge.

Size outside tests (estimate). About 285 lines added and 6 deleted.

Left for the doctrine stage (sentences this stage makes false, each with a sentinel for `rg -F`):

- None becomes false at the stage base. For knowledge-distill: the knowledge concern that says Codex child threads are uncounted and that fork rollouts would count twice.

### Stage: doctrine (spawn what the queue names)

Purpose. This stage owns every doctrine text of the plan (rule 2 of the decisions file). It makes the stage session's instruction "spawn what the queue names, as named" (DOC1), deletes the wave, staffing, native sizing, routing and native start text a daemon-run stage no longer reads (DOC2), states the ladder, the ceilings, the shift rule and native subagents as the daemon applies them (DOC3), and writes the list of what the plan leaves unread for the cleanup plan (DOC4). It is also the first stage whose worktree holds the seven side-by-side stages together, so one unit that touches no text runs the real tick over the real ports there and proves what no stage could prove alone. Every example on a generic surface is given for at least three ecosystems, and no text promises a bound for a machine.

Why a stage of its own. One owner for doctrine text keeps a literal block that several surfaces share in one unit's hands, and the text quotes the output of all seven code stages, so it runs after them.

Grounded facts the design rests on (read in the tree at 62beb743c unless a line says otherwise):

- At 92a48901c the orchestration skill holds 29,585 bytes against a ceiling of 29,793 and the template 21,725 against 21,745 (`signals/tests_size.rs`). The edits of `w1-orchestration-skill` and `w2-template`, applied to copies, give 32,180 and 21,542 bytes: the first ceiling is raised by 2,387 and the second lowered by 203. `w6-contracts-and-ceilings` measures again and writes the measured sizes, with no headroom.
- Rule 7 points 1 to 5 of the orchestration skill are pinned byte for byte as one literal block, and the waiting paragraph as another (`tests_doctrine_blocks.rs`, `tests_doctrine_waiting.rs`).
- The native signal text lives in `signals/format/native_doctrine.rs`, with three golden fixtures and section digests; forty template lines are frozen in `tests_guidance_manifest.rs`.
- Three earlier plans rewrite the same surfaces before this stage runs: the ladders and the gate text, the worker test command, and units in place of worker tables with a units section in the signal.

Units (the brief of each is named in the YAML):

- `w1-orchestration-skill`, codex sol (why: two literal blocks change byte for byte in the skill and in their pin tests, against text three plans edited): the orchestration skill, its two pinned blocks and the sentence of the units section (about 28 min).
- `w2-template`, agy helium: the template's rows and its frozen line, the deadline pin, the refusal text of the native-lane guard (about 20 min).
- `w3-signal-text`, agy neon (why: a shared text template collapses, a module is deleted, and fixtures and digests are recomputed against a base other plans edited): the native signal text, its golden fixtures and section digests, the one-line section of a stage without units, the wait sentence and two pins of the deleted text (about 30 min).
- `w4-plan-writer`, agy neon (why: six prose files rewritten sentence by sentence against wording two earlier plans changed, with pinned phrases that must survive): the plan-writer skill and five of its references (about 30 min).
- `w5-readme-agents-orphans`, agy helium: the README sections, the lead engineer's agent text and the orphan list (about 28 min). After `w1-orchestration-skill`, `w2-template`, `w3-signal-text`, `w4-plan-writer`.
- `w6-contracts-and-ceilings`, codex sol (why: the pin edits across surfaces and the two ceilings can only be written against the final wording of the other units): the cross-surface pin edits, the byte ceilings and the run of the frozen doctrine contracts (about 30 min). After `w1-orchestration-skill`, `w2-template`, `w3-signal-text`, `w4-plan-writer`.
- `w7-live-tick`, opus (why: a failure of the first merged run has to be traced to the seam that holds the defect): three tests of the real tick over the real ports, records and archive: the lane fallback with its shift in the archive and the figure, a running Codex retry that cuts admission once across a restart, and a child that reaches the review brief and the statistics (about 30 min).

Order. The main agent removes two module lines first. `w1-orchestration-skill`, `w2-template`, `w3-signal-text`, `w4-plan-writer` and `w7-live-tick` start together; `w5-readme-agents-orphans` and `w6-contracts-and-ceilings` start when the four text units have returned.

Risk-checklist walk:

- The behaviour the stage exists to add: `queue-sentence-on-every-staffing-surface`, `ladder-paragraph-states-what-the-code-applies`, `plan-writer-says-lane-start-and-after-order`, `template-carries-the-queue-needles`.
- Check-then-use and rule scope (a phrase retired on one surface and left on another): `retired-start-commands-are-absent-from-every-surface`, `native-sections-say-the-daemon-starts-every-unit`, `unavailable-lane-leaves-the-placement-to-the-daemon`, `lead-engineer-leaves-native-start-to-the-daemon`.
- Lifecycle and reachability across stages (a signal, a count or a family record that one stage writes and another reads, before and after a daemon restart): the three tests of `w7-live-tick`, named in the acceptance. They are tests and no contracts: they pass where the merged stages agree, so they are not red at the stage base.
- External correctness of generic text (a promise loom does not keep): `no-surface-promises-a-machine-bound`, `readme-documents-ceiling-keys-and-queue-watch`.

Planned edits of existing tests:

| File | Unit | Edit |
| --- | --- | --- |
| `tests_doctrine.rs`, `tests_doctrine_blocks.rs`, `tests_doctrine_waiting.rs`, `units_section_tests.rs` | `w1-orchestration-skill` | the two pinned literals; three tests deleted and one edited; one assertion added for the units section |
| `tests_guidance_manifest.rs`, `loom/src/codex/limits_contract_tests.rs`, `loom/tests/integration/hooks_spawn_guard_codex.rs` | `w2-template` | one frozen line; a finder that used a removed flag; the refusal text |
| the golden fixtures, `codex_golden_tests.rs`, `agy_tests.rs`, `agy_lane_contract_tests.rs`, `native_doctrine_contract_tests.rs`, `allocation_contract_tests.rs`, `tests_cache.rs`, `tests_doctrine_gate.rs` | `w3-signal-text` | regenerated or re-needled for the new text; one gate test deleted; `routing_signal_contract_tests.rs`, `effort_doctrine_contract_tests.rs` and `format/codex_native.rs` deleted |
| `exploration_doctrine_contract_tests.rs`, `agy_doctrine_contract_tests.rs`, `tests_size.rs`, `delegation_doctrine_contract_tests.rs`, `exit_doctrine_contract_tests.rs` | `w6-contracts-and-ceilings` | surfaces and needles; ceilings set to the measured sizes |

Critical path. Two waves: the widest of the first wave's text units (about 30 minutes) then `w6-contracts-and-ceilings` (30) sets it; with compile 5, one review round 15, its fixes 10 and the gate 10: about 105 minutes, above the 90-minute target. What forbids a split are the pins: the cross-surface pin edits and the two byte ceilings are written against the final wording of the first wave's files, and a stage of their own would add a level to the plan. `w7-live-tick` runs beside the first wave and adds no time; a defect it finds adds its fix. It touches one production file, `unit_dispatch.rs`, for the seam through which a test gives the tick its ports.

Size outside tests (estimate). About 190 lines added and 520 deleted.

### Stage: integration-verify

Runs the whole suite once, with zero tolerance; proves the consumer-side calls the side-by-side stages could not prove (the tick calls the placement, the admission state, the binding, the Claude throttle reader and the native admission; the native admission asks the subagent gate; the stage executor prints the subagent states); searches for a stub left behind (the words "replaced by stage" followed by a stage id); runs again the three live tick tests of stage `doctrine` and adds one, a Claude unit from the fill to the drain; rebuilds the web bundle; reviews the diff on five dimensions, among them the operator's rule that no default holds work back; counts the lines added and deleted outside tests, per stage; and records the operator checks that remain. It is run by the installed loom, which predates this plan, so the queue and the guard are proven through tests and the worktree's own binary.

### Stage: knowledge-distill

Applies every stale-knowledge correction first, then records what the plan changed: the unit queue and its files, admission and the two signals, the spawn guard's queue check and the binding, the native lane after the deletions, the gate and probe of native subagents and their accounting, and the bounds listed above with their revisit conditions.

---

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
    - id: queue-skeleton
      name: "Queue skeleton: the units module, the tick entry and the shared types"
      summary: "Adds the new units module with the queue file, the lane ladders, the wait record and the admission state, an empty scheduler entry in the daemon's loop, the scheduling report's new fields and the hook entry that claims a unit. Nothing behaves differently yet: every scheduling decision is a stub that the next seven stages fill side by side."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decisions SK1 to SK6 and SK8 of common.md, for the half of the skeleton that holds crate::units and the daemon tick. Read doc/plans/briefs/native-units-and-admission/common.md, doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/merge-list.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze. Create loom/src/units/mod.rs (never units.rs) with your one mod line if it is absent; the main agent adds its lines to the file it finds, keeping exactly one mod skeleton_contract_tests; and one pub mod units;. The contract files of this stage are yours alone: no main agent or worker creates, empties or edits one.

        WHAT THIS STAGE MERGES. Every type, file schema, registration line and signature of crate::units and of the daemon tick that two later stages share, in a tree that compiles and whose tests pass, so that seven stages can then run side by side over disjoint files. Real bodies: the queue file (load, update under a per-stage lock, pending_writers, discard, the unit id rule), the ladder table over the lane type of an earlier plan, the wait record, the admission state file, the claim token files and the prompt head, the check of a fix request's fields, the stray-path reader, the scheduling report's fields and alert lines, the discard of a queue at reset, retry and a new worktree, and the sessions' read grant for the units state directory. Everything else is a stub that panics with the words "replaced by stage <id>" naming the stage that fills it, except the stubs a side-by-side stage's tests reach, which are inert and carry the same words in a doc comment: Orchestrator::tick_units does nothing, so the daemon loop is unchanged. The merge list names every target file with its worker and the surface brief the declarations are copied from; where it and a surface differ the merge list wins, and where it and shared-types.md differ shared-types.md wins except for the merge list's settlements.

        THIS STAGE AND native-skeleton share no file and name no symbol of each other: nothing here imports the native lane's new items, and the tick's port that admits a native unit takes a start value of the tick's own module (NativeStart), which the live port of stage dispatch turns into the native lane's type.

        CONDITIONS ON EARLIER PLANS, checked by before_stage and by each worker at the stage base: the lane type with ten variants and the unit schema on the stage record; the test job types of the host-job lane. A worker that finds one false stops and reports; nothing is bent to compile.

        ORDER. Before any worker starts the main agent declares pub mod units; in loom/src/lib.rs, writes the module list of loom/src/units/mod.rs as the merge list gives it, creates the twelve files it names empty, and creates the four contract files of later stages under loom/src/units/ (bind, request, throttle, watch), each with its one doc line. The contract writer runs in the same worktree at the same time: keep every line it added to mod.rs, lib.rs or loom/src/orchestrator/core/mod.rs, leave exactly one of each mod line, and never create, empty or edit a contract file of this stage. Then k1-queue, k2-lane-waits-admission and k6-report-cli start together; k4-token-request-attempt-decide follows k1; k3-place-claude-paths follows k1 and k2; k5-tick follows k1, k2, k3 and k6 and names no type of k4, so it runs beside k4.
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        CONTRACT FILES OF THE LATER STAGES: each unit also declares, with its module line and one doc line, the contract files the merge list's table gives it, because a contract must be compiled at its stage's base. None of those module lines carries #[path], which the freeze refuses. INVARIANTS: only the daemon writes the queue, waits.json and admission.json; each write holds an exclusive lock, goes through no-follow opens beneath the work directory and is atomic by rename; an unreadable queue holds the gate; a unit id or stage id is validated before it enters a path; no default bounds any provider, so a fresh admission state holds no limit and no ceiling; every stub either panics naming its stage or is inert and says replaced by stage <id>; an inert stub changes no byte loom sends or prints at the stage base; a new field that is empty is absent from its file, so existing records read and write unchanged.

        INTEGRITY: expected events. No test is deleted. One pinned value changes, in loom/src/sandbox/settings/tests.rs (k1-queue): the list of state read rules gains units/** and the two counts of allow rules go from 10 to 11. No other assertion changes. Literals gain fields: the scheduling report's tests (k6-report-cli) and the orchestrator test configuration (k5-tick). Paste this paragraph into every reviewer prompt.

        SIZE: about 95 minutes with one review round, a little above the 90-minute target: the chain k1-queue or k2-lane-waits-admission (30), k3-place-claude-paths (15), k5-tick (30) is a compile order, since the tick's ports name the types of the three before it and a worker that cannot compile cannot run its check; then review and fixes 20. The bind types sit with k1 so that k5 does not wait for k4. The stage cannot be cut further: the native half is already a stage of its own, and crate::units is one module tree whose files name each other. About 600 lines added outside tests, none deleted.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: k1-queue
          owns: ["loom/src/units/mod.rs", "loom/src/units/queue.rs", "loom/src/units/queue_tests.rs", "loom/src/host_verify/mod.rs", "loom/src/host_verify/store_fs.rs", "loom/src/units/bind.rs", "loom/src/units/bind_contract_tests.rs", "loom/src/host_verify/submit_quiet_units_contract_tests.rs", "loom/src/commands/verify_timing.rs", "loom/src/units/queue_fs.rs", "loom/src/units/request_contract_tests.rs", "loom/src/units/throttle_contract_tests.rs", "loom/src/units/watch_contract_tests.rs", "loom/src/commands/verify.rs", "loom/src/commands/verify/units_contract_tests.rs", "loom/src/sandbox/settings.rs", "loom/src/sandbox/settings/tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/queue-skeleton/k1-queue.md"
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "concurrency"}
          why: "queue reads and writes hold a lock across the whole update so two daemon ticks never interleave"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::queue"
            - "cargo test --manifest-path loom/Cargo.toml --lib sandbox::settings"
        - id: k2-lane-waits-admission
          owns: ["loom/src/units/lane.rs", "loom/src/units/lane_tests.rs", "loom/src/units/waits.rs", "loom/src/units/waits_tests.rs", "loom/src/units/admission.rs", "loom/src/units/admission_state_tests.rs", "loom/src/units/throttle.rs", "loom/src/units/throttle_claude.rs", "loom/src/quota/mod.rs", "loom/src/quota/pressure.rs", "loom/src/units/admission/contract_tests.rs", "loom/src/quota/pressure/contract_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/queue-skeleton/k2-lane-waits-admission.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::lane"
            - "cargo test --manifest-path loom/Cargo.toml --lib units::waits"
            - "cargo test --manifest-path loom/Cargo.toml --lib units::admission"
        - id: k3-place-claude-paths
          owns: ["loom/src/units/place.rs", "loom/src/subagent_lifecycle/claude_running.rs", "loom/src/commands/hook/reviewer_model.rs", "loom/src/units/place/contract_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/queue-skeleton/k3-place-claude-paths.md"
          after: ["k1-queue", "k2-lane-waits-admission"]
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib subagent_lifecycle::claude_running"
        - id: k4-token-request-attempt-decide
          owns: ["loom/src/units/token.rs", "loom/src/units/token_tests.rs", "loom/src/units/request.rs", "loom/src/units/request_check_tests.rs", "loom/src/units/attempt.rs", "loom/src/units/attempt_stray_tests.rs", "loom/src/units/decide.rs", "loom/src/units/decide/fill.rs", "loom/src/units/decide/ready.rs", "loom/src/units/decide/ends.rs", "loom/src/units/decide/checks.rs", "loom/src/units/decide/reviews.rs", "loom/src/units/watch.rs", "loom/src/units/decide/ladder_contract_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/queue-skeleton/k4-token-request-attempt-decide.md"
          after: ["k1-queue"]
          lane: "codex sol"
          facts: {settled: true, mechanical: false, risk: "security"}
          why: "token and stray readers must refuse a bad unit id and a symlinked directory or file"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::token"
            - "cargo test --manifest-path loom/Cargo.toml --lib units::request"
            - "cargo test --manifest-path loom/Cargo.toml --lib units::attempt"
        - id: k5-tick
          owns: ["loom/src/orchestrator/core/unit_dispatch.rs", "loom/src/orchestrator/core/unit_dispatch/check_jobs.rs", "loom/src/orchestrator/core/unit_dispatch/fill.rs", "loom/src/orchestrator/core/unit_dispatch/place_pass.rs", "loom/src/orchestrator/core/unit_dispatch/ports.rs", "loom/src/orchestrator/core/unit_dispatch/stage_pass.rs", "loom/src/orchestrator/core/unit_dispatch/stages.rs", "loom/src/orchestrator/core/unit_dispatch/fake_ports.rs", "loom/src/orchestrator/core/mod.rs", "loom/src/orchestrator/core/run.rs", "loom/src/orchestrator/core/orchestrator.rs", "loom/src/daemon/server/orchestrator.rs", "loom/src/daemon/server/orchestrator_tests.rs", "loom/src/commands/run/foreground.rs", "loom/src/commands/stage/state/loop_recovery/mod.rs", "loom/src/commands/stage/skip_retry.rs", "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs", "loom/src/orchestrator/core/spawn_setup.rs", "loom/src/orchestrator/core/spawn_setup/tests.rs", "loom/src/commands/stage/state_host_job_tests.rs", "loom/src/commands/stage/skip_retry_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/queue-skeleton/k5-tick.md"
          after: ["k1-queue", "k2-lane-waits-admission", "k3-place-claude-paths", "k6-report-cli"]
          lane: "agy neon"
          facts: {settled: true, mechanical: false, risk: "concurrency"}
          why: "reset and retry must discard the queue while the admission lock is held"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core"
            - "cargo test --manifest-path loom/Cargo.toml --lib daemon::server"
            - "cargo test --manifest-path loom/Cargo.toml --lib commands::stage"
        - id: k6-report-cli
          owns: ["loom/src/orchestrator/scheduling_report.rs", "loom/src/orchestrator/scheduling_report_units.rs", "loom/src/orchestrator/scheduling_report_units_tests.rs", "loom/src/orchestrator/scheduling_report_subagents.rs", "loom/src/orchestrator/scheduling_report_tests.rs", "loom/src/orchestrator/core/stage_executor.rs", "loom/src/cli/types_ops.rs", "loom/src/cli/dispatch.rs", "loom/src/commands/hook/mod.rs", "loom/src/commands/hook/unit_claim.rs", "loom/src/commands/hook/idle_stop_units.rs", "loom/src/plan_stats/wait_contract_tests.rs", "loom/src/plan_stats/mod.rs", "loom/src/commands/hook/unit_claim_contract_tests.rs", "loom/src/commands/hook/idle_stop_units_contract_tests.rs", "loom/tests/integration/hooks_spawn_guard_units_contract_tests.rs", "loom/tests/integration/mod.rs", "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs", "loom/src/orchestrator/signals/mod.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/queue-skeleton/k6-report-cli.md"
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::scheduling_report"
      before_stage:
        - command: "rg -qF 'pub enum Lane' loom/src/models/stage/units.rs"
          description: "an earlier plan merged the lane type this stage builds its ladders over"
        - command: "rg -qF 'pub struct TestRequest' loom/src/host_verify"
          description: "an earlier plan merged the test job types the tick ports name"
      after_stage:
        - command: "rg -qF 'self.tick_units();' loom/src/orchestrator/core/run.rs"
          description: "the daemon loop calls the unit tick"
        - command: "rg -qF 'replaced by stage admission' loom/src/units/place.rs"
          description: "a stub names the stage that fills it"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::"
          timeout_secs: 1200
          stdout_contains: ["queue_file_round_trips_and_refuses_unsafe_input ... ok", "a_unit_id_that_is_no_id_never_enters_a_path ... ok", "the_lane_table_has_a_row_for_every_lane ... ok", "a_written_token_is_admitted_and_its_prompt_head_is_exact ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core"
          timeout_secs: 1200
          stdout_contains: ["the_tick_runs_on_an_idle_daemon ... ok", "only_a_new_worktree_drops_the_unit_queue ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage"
          timeout_secs: 1200
          stdout_contains: ["reset_drops_the_unit_queue ... ok", "retry_drops_the_unit_queue ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::scheduling_report"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib subagent_lifecycle"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib daemon::server"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test units_skeleton_cli_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib sandbox::settings"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "loom/src/units/queue.rs"
        - "loom/src/units/queue_tests.rs"
        - "loom/src/host_verify/mod.rs"
        - "loom/src/host_verify/store_fs.rs"
        - "loom/src/units/lane.rs"
        - "loom/src/units/lane_tests.rs"
        - "loom/src/units/waits.rs"
        - "loom/src/units/waits_tests.rs"
        - "loom/src/units/admission.rs"
        - "loom/src/units/admission_state_tests.rs"
        - "loom/src/units/throttle.rs"
        - "loom/src/units/throttle_claude.rs"
        - "loom/src/quota/mod.rs"
        - "loom/src/quota/pressure.rs"
        - "loom/src/units/place.rs"
        - "loom/src/subagent_lifecycle/claude_running.rs"
        - "loom/src/commands/hook/reviewer_model.rs"
        - "loom/src/units/token.rs"
        - "loom/src/units/token_tests.rs"
        - "loom/src/units/bind.rs"
        - "loom/src/units/request.rs"
        - "loom/src/units/request_check_tests.rs"
        - "loom/src/units/attempt.rs"
        - "loom/src/units/attempt_stray_tests.rs"
        - "loom/src/units/decide.rs"
        - "loom/src/units/decide/fill.rs"
        - "loom/src/units/decide/ready.rs"
        - "loom/src/units/decide/ends.rs"
        - "loom/src/units/decide/checks.rs"
        - "loom/src/units/decide/reviews.rs"
        - "loom/src/orchestrator/core/unit_dispatch.rs"
        - "loom/src/orchestrator/core/unit_dispatch/check_jobs.rs"
        - "loom/src/orchestrator/core/unit_dispatch/fill.rs"
        - "loom/src/orchestrator/core/unit_dispatch/place_pass.rs"
        - "loom/src/orchestrator/core/unit_dispatch/ports.rs"
        - "loom/src/orchestrator/core/unit_dispatch/stage_pass.rs"
        - "loom/src/orchestrator/core/unit_dispatch/stages.rs"
        - "loom/src/orchestrator/core/unit_dispatch/fake_ports.rs"
        - "loom/src/orchestrator/core/mod.rs"
        - "loom/src/orchestrator/core/run.rs"
        - "loom/src/orchestrator/core/orchestrator.rs"
        - "loom/src/daemon/server/orchestrator.rs"
        - "loom/src/daemon/server/orchestrator_tests.rs"
        - "loom/src/commands/run/foreground.rs"
        - "loom/src/commands/stage/state/loop_recovery/mod.rs"
        - "loom/src/commands/stage/skip_retry.rs"
        - "loom/src/orchestrator/scheduling_report.rs"
        - "loom/src/orchestrator/scheduling_report_units.rs"
        - "loom/src/orchestrator/scheduling_report_units_tests.rs"
        - "loom/src/orchestrator/scheduling_report_subagents.rs"
        - "loom/src/orchestrator/scheduling_report_tests.rs"
        - "loom/src/orchestrator/core/stage_executor.rs"
        - "loom/src/cli/types_ops.rs"
        - "loom/src/cli/dispatch.rs"
        - "loom/src/commands/hook/mod.rs"
        - "loom/src/commands/hook/unit_claim.rs"
        - "loom/src/lib.rs"
        - "loom/src/units/mod.rs"
        - "loom/src/units/skeleton_contract_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch_contract_tests.rs"
        - "loom/tests/units_skeleton_cli_contracts.rs"
        - "loom/src/units/watch.rs"
        - "loom/src/commands/hook/idle_stop_units.rs"
        - "loom/src/units/admission/contract_tests.rs"
        - "loom/src/units/place/contract_tests.rs"
        - "loom/src/quota/pressure/contract_tests.rs"
        - "loom/src/plan_stats/wait_contract_tests.rs"
        - "loom/src/plan_stats/mod.rs"
        - "loom/src/units/throttle_contract_tests.rs"
        - "loom/src/commands/hook/unit_claim_contract_tests.rs"
        - "loom/src/commands/hook/idle_stop_units_contract_tests.rs"
        - "loom/src/units/bind_contract_tests.rs"
        - "loom/src/units/watch_contract_tests.rs"
        - "loom/tests/integration/hooks_spawn_guard_units_contract_tests.rs"
        - "loom/tests/integration/mod.rs"
        - "loom/src/units/decide/ladder_contract_tests.rs"
        - "loom/src/units/request_contract_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
        - "loom/src/host_verify/submit_quiet_units_contract_tests.rs"
        - "loom/src/commands/verify/units_contract_tests.rs"
        - "loom/src/commands/verify.rs"
        - "loom/src/commands/verify_timing.rs"
        - "loom/src/units/queue_fs.rs"
        - "loom/src/sandbox/settings.rs"
        - "loom/src/sandbox/settings/tests.rs"
        - "loom/src/orchestrator/core/spawn_setup.rs"
        - "loom/src/orchestrator/core/spawn_setup/tests.rs"
        - "loom/src/commands/stage/state_host_job_tests.rs"
        - "loom/src/commands/stage/skip_retry_tests.rs"
        - "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/mod.rs"
      artifacts:
        - "loom/src/units/queue.rs"
        - "loom/src/units/lane.rs"
        - "loom/src/units/waits.rs"
        - "loom/src/orchestrator/scheduling_report_units.rs"
      consumer_deferred: "The stubs are filled and called by the seven stages that follow; this stage proves the tick entry and the hook entry are reached."
      wiring:
        - source: "loom/src/orchestrator/core/run.rs"
          pattern: "self.tick_units();"
          literal: true
          description: "the daemon loop calls the unit tick after the native worker tick"
        - source: "loom/src/cli/dispatch.rs"
          pattern: "HookCommands::UnitClaim"
          literal: true
          description: "the hook dispatcher routes the unit-claim entry"
      contracts:
        - id: queue-file-round-trips-and-refuses-unsafe-input
          file: "loom/src/units/skeleton_contract_tests.rs"
          test: "units::skeleton_contract_tests::queue_file_round_trips_and_refuses_unsafe_input"
          scenario: "precondition: a valid stage id. update writes two entries and load returns them equal. load refuses a file with an extra field, a queue.json that is a symlink, a units directory that is a symlink, a file of 1 MiB plus one byte, and v 2; for each of those pending_writers returns one entry that names the unreadable queue"
          rejects: "a reader without deny_unknown_fields, a reader that follows links, or an unreadable queue that opens the gate"
        - id: a-unit-id-that-is-no-id-never-enters-a-path
          file: "loom/src/units/skeleton_contract_tests.rs"
          test: "units::skeleton_contract_tests::a_unit_id_that_is_no_id_never_enters_a_path"
          scenario: "token::write with the unit ids ../x, A and a_b, and queue::load with the stage id ../x, each return an error and create nothing under the work directory; is_unit_id accepts w1 and an id of 64 bytes and refuses one of 65"
          rejects: "an id joined into a path unchecked"
        - id: the-lane-table-has-a-row-for-every-lane
          file: "loom/src/units/skeleton_contract_tests.rs"
          test: "units::skeleton_contract_tests::the_lane_table_has_a_row_for_every_lane"
          scenario: "for each of the ten lane variants: spec exists, ladder of its provider holds the lane exactly once, entry_lane never gives the top Codex rung, and effort is never xhigh"
          rejects: "a missing row, a lane on the wrong ladder, or an entry at the top Codex rung"
        - id: a-written-token-is-admitted-and-its-prompt-head-is-exact
          file: "loom/src/units/skeleton_contract_tests.rs"
          test: "units::skeleton_contract_tests::a_written_token_is_admitted_and_its_prompt_head_is_exact"
          scenario: "token::write for unit w1, attempt 2, of a valid stage: admitted returns that token and claimed returns none; prompt_head for it is exactly the line Unit w1, attempt 2, stage <stage-id>. Your brief: <brief path>. Read it in full before anything else."
          rejects: "a token written where the reader does not look, or a prompt head that differs by a byte from the line the spawn guard compares"
        - id: the-tick-runs-on-an-idle-daemon
          file: "loom/src/orchestrator/core/unit_dispatch_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch_contract_tests::the_tick_runs_on_an_idle_daemon"
          scenario: "an orchestrator built from the test configuration, with no executing stage, calls tick_units twice: nothing panics and no queue file of any stage is created"
          rejects: "an entry on the daemon loop that panics or writes a queue when no stage runs, which would fail every daemon test of the side-by-side stages"
        - id: unit-claim-resolves
          file: "loom/tests/units_skeleton_cli_contracts.rs"
          test: "unit_claim_resolves"
          scenario: "the built binary runs hook unit-claim --help and exits 0"
          rejects: "a hook entry that is declared and not registered with the command line"

    - id: native-skeleton
      name: "Native skeleton: journal events, launch switch, gate and probe stubs, configuration keys"
      summary: "Adds the native lane's shared declarations: journal events for a throttle and for a worker's own subagent, a launch that can switch subagents on and stays off, the gate and probe entries, and six configuration keys (three worker ceilings, the shift threshold and two subagent switches). Native workers start and run exactly as before; the stages that follow fill the stubs."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: []
      description: |
        Decisions SK7 and SK8 of common.md and the native items of NS1 to NS7, NL1 and TH1, for the half of the skeleton that holds the native lane. Read doc/plans/briefs/native-units-and-admission/common.md, doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/merge-list.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze. The parents loom/src/native_worker/mod.rs and loom/src/user_config/mod.rs exist and workers edit them beside you: add your one mod line to each (journal_contract_tests, units_keys_contract_tests) and keep exactly one of each.

        WHAT THIS STAGE MERGES. The native journal gains two events, Throttled { will_retry } and Child { id, title, parent, live }, with their fold into the unit state (the latest throttle and the children), usage rows gain an optional child id, and the manifest gains the launch decision (subagents, subagents_off); every literal of those records in the tree gains the new fields with empty values. The Codex launch arguments and the agy handshake become functions of one flag whose off form is byte for byte the stage base's. The two reducers call new children modules that are inert, passing a private inert classifier (no_throttle_marker) that stage throttle-signals replaces. New files with real types and stub bodies: the subagent gate (launch_decision is inert and answers off with "no probe yet"; state_lines is inert and empty), the probe (ensure_probed is inert), the native unit admission (admit_unit, UnitStart, the moved brief reader with its body unchanged), the child token readers (unreported_units is inert and returns 0; foreign_rollouts is inert and returns None). The subagents command gains the probe entry and the watch gains --queue, which refuses a selector. Six keys are registered, each with its default, its bound, its tiers and its rows in the web fixture: in the section [ceilings] of an earlier plan, with a user and a project tier, ceilings.claude_workers, ceilings.codex_workers, ceilings.agy_workers (0 is none) and ceilings.shift_percent (75, 1 to 100); in a new section [native], user tier only, native.codex_subagents and native.agy_subagents (true). No key for stages at once is added: ceilings.max_parallel (default 6) exists and stays the one key for it. ceilings.check_commands stays the last key of the registry, as a frozen contract of an earlier plan requires.

        THIS STAGE AND queue-skeleton share no file and name no symbol of each other: nothing here imports crate::units.

        CONDITIONS ON EARLIER PLANS, checked by before_stage and by each worker at the stage base: the configuration section with its first key, its project tier and its rows in the web fixture and the settings model test. If the registry of that plan has no upper bound for a number, n6-config-keys adds one for shift_percent and reports it.

        ORDER. The files journal_contract_tests.rs, units_keys_contract_tests.rs and units_native_cli_contracts.rs belong to the contract writer, who works in this worktree beside you: neither you nor a worker creates, empties or edits one, and you write no module line for them. n1-journal and n6-config-keys start together; n2-native-literals, n3-other-literals, n4-launch-reducers and n5-gate-probe-cli follow n1. A test target compiles only when every unit's edits are in: run each unit's check after all six have returned.
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        CONTRACT FILES OF THE LATER STAGES: each unit also declares, with its module line and one doc line, the contract files the merge list's table gives it, because a contract must be compiled at its stage's base. INVARIANTS: with every new field empty, each journal, manifest and usage record serialises to the bytes of the stage base; the launch with the flag off sends exactly the stage base's arguments and handshake frame; no provider's subagents are on after this stage, whatever the keys say; an inert stub changes no byte loom sends or prints and holds the words replaced by stage <id> in its doc comment; every other stub panics with those words; a worker ceiling of 0 means none and no default bounds any provider.

        INTEGRITY: expected events. No test is deleted and no assertion changes its meaning. Literals of the native records gain fields in the files n1 to n4 own; the boundary tests call the launch arguments with the flag off; the configuration tests and the settings model test list the six new keys (ceilings_tests.rs gains four lines in one expected text; user_config/ceilings_contract_tests.rs, a contract file of an earlier plan, is not edited), and web/src/api/fixtures/config.json is regenerated by the documented command. Paste this paragraph into every reviewer prompt.

        SIZE: about 75 minutes with one review round: n1-journal (25), then the widest of n2 to n5 (30), review and fixes 20. About 450 lines added outside tests, none deleted (one impl block moves to a new file).

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: n1-journal
          owns: ["loom/src/native_worker/model.rs", "loom/src/native_worker/model_event.rs", "loom/src/native_worker/model_event_tests.rs", "loom/src/native_worker/model_tests.rs", "loom/src/native_worker/index_fold.rs", "loom/src/native_worker/index_tests.rs", "loom/src/native_worker/index_jobs.rs", "loom/src/native_worker/index.rs", "loom/src/native_worker/index_children.rs", "loom/src/native_worker/acp/answers.rs", "loom/src/native_worker/admission.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-skeleton/n1-journal.md"
          lane: "codex sol"
          facts: {settled: true, mechanical: false, risk: "cross-module"}
          why: "new mid-run journal events must hold against every existing reader of the journal"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::model"
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::index"
        - id: n2-native-literals
          owns: ["loom/src/native_worker/gate_tests.rs", "loom/src/native_worker/runner_recover_contract_tests.rs", "loom/src/native_worker/runner_recover_tests.rs", "loom/src/native_worker/runner_repair_tests.rs", "loom/src/native_worker/runner_tests.rs", "loom/src/native_worker/runner_chain_tests.rs", "loom/src/native_worker/chain_contract_tests.rs", "loom/src/native_worker/handoff_contract_tests.rs", "loom/src/native_worker/ingress_contract_tests.rs", "loom/src/native_worker/provider_contract_tests.rs", "loom/src/native_worker/store_tests.rs", "loom/src/native_worker/store_contract_tests.rs", "loom/src/native_worker/core_contract_tests.rs", "loom/src/native_worker/index_tests_jobs.rs", "loom/src/native_worker/testkit/mod.rs", "loom/src/native_worker/testkit/seed.rs", "loom/src/native_worker/supervisor/control_tests.rs", "loom/src/native_worker/supervisor/claim_tests.rs", "loom/src/native_worker/supervisor/lifecycle_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-skeleton/n2-native-literals.md"
          after: ["n1-journal"]
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "cargo check --manifest-path loom/Cargo.toml --tests"
        - id: n3-other-literals
          owns: ["loom/src/tokens/discover_agy/contract_tests.rs", "loom/src/tokens/tests_fixture.rs", "loom/src/tokens/agy_line/contract_tests.rs", "loom/src/tokens/agy_line_tests.rs", "loom/src/tokens/discover_agy_tests.rs", "loom/src/tokens/accumulate_tests_models.rs", "loom/src/status/data/codex_jobs_tests.rs", "loom/src/host_verify/submit_native_hold_tests.rs", "loom/src/orchestrator/core/inbox_drain/test_support.rs", "loom/src/commands/usage/agy_provider_tests.rs", "loom/src/commands/usage/native_threads_tests.rs", "loom/src/commands/usage/agy_contract_tests.rs", "loom/src/commands/subagents/wait/native_tests.rs", "loom/src/commands/subagents/wait/native_contract_tests.rs", "loom/src/commands/subagents/native_cli_tests.rs", "loom/src/commands/subagents/render_native_tests.rs", "loom/src/commands/stage/human_review_tests.rs", "loom/src/commands/stage/native_gate_contract_tests.rs", "loom/tests/queued_native_wait_contracts.rs", "loom/tests/test_support/native_thread.rs", "loom/tests/integration/subagents_dispatch_e2e.rs", "loom/tests/subagent_owned_wait/native_progress.rs", "loom/tests/usage_accounting_contracts/support.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-skeleton/n3-other-literals.md"
          after: ["n1-journal"]
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "cargo check --manifest-path loom/Cargo.toml --tests"
        - id: n4-launch-reducers
          owns: ["loom/src/native_worker/boundary/mod.rs", "loom/src/native_worker/boundary/launch_spec.rs", "loom/src/native_worker/boundary/codex_home_tests.rs", "loom/src/native_worker/boundary/read_roots_contract_tests.rs", "loom/src/native_worker/boundary/seatbelt_profile_kernel_tests.rs", "loom/src/native_worker/boundary/seatbelt_profile_kernel_cargo_tests.rs", "loom/src/native_worker/boundary/probe_mac_fixture.rs", "loom/src/native_worker/supervisor/mod.rs", "loom/src/native_worker/supervisor/session.rs", "loom/src/native_worker/supervisor/io.rs", "loom/src/native_worker/acp/mod.rs", "loom/src/native_worker/acp/wire.rs", "loom/src/native_worker/acp/answers.rs", "loom/src/native_worker/acp/prompts.rs", "loom/src/native_worker/acp/close.rs", "loom/src/native_worker/acp/children.rs", "loom/src/native_worker/acp/test_support.rs", "loom/src/native_worker/machine/mod.rs", "loom/src/native_worker/machine/turns.rs", "loom/src/native_worker/machine/children.rs", "loom/tests/agy_acp_contracts.rs", "loom/src/native_worker/machine/throttle_contract_tests.rs", "loom/src/native_worker/acp/throttle_contract_tests.rs", "loom/src/native_worker/boundary/launch_switch_contract_tests.rs", "loom/src/native_worker/acp/wire_contract_tests.rs", "loom/src/native_worker/acp/children_contract_tests.rs", "loom/src/native_worker/machine/children_contract_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-skeleton/n4-launch-reducers.md"
          after: ["n1-journal"]
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp"
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::machine"
            - "cargo test --manifest-path loom/Cargo.toml --test agy_acp_contracts"
        - id: n5-gate-probe-cli
          owns: ["loom/src/native_worker/mod.rs", "loom/src/native_worker/subagent_gate.rs", "loom/src/native_worker/subagent_probe.rs", "loom/src/native_worker/admission.rs", "loom/src/native_worker/admission_brief.rs", "loom/src/native_worker/admission_unit.rs", "loom/src/native_worker/admission_unit_tests.rs", "loom/src/tokens/mod.rs", "loom/src/tokens/children.rs", "loom/src/commands/subagents/mod.rs", "loom/src/commands/subagents/probe.rs", "loom/src/commands/subagents/wait/mod.rs", "loom/src/commands/subagents/native_view.rs", "loom/src/native_worker/unit_admission_contract_tests.rs", "loom/src/hooks/guard/relay/control_subagents/fix_request_contract_tests.rs", "loom/src/hooks/guard/relay/control_subagents/mod.rs", "loom/src/native_worker/subagent_gate_contract_tests.rs", "loom/src/native_worker/subagent_probe_contract_tests.rs", "loom/src/tokens/discover_children_contract_tests.rs", "loom/src/commands/usage/codex_scope_children_contract_tests.rs", "loom/src/commands/usage/mod.rs", "loom/src/native_worker/index_children_contract_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-skeleton/n5-gate-probe-cli.md"
          after: ["n1-journal"]
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::admission"
            - "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents"
        - id: n6-config-keys
          owns: ["loom/src/user_config/keys.rs", "loom/src/user_config/keys_ceilings.rs", "loom/src/user_config/native.rs", "loom/src/user_config/mod.rs", "loom/src/user_config/loaded.rs", "loom/src/user_config/render.rs", "loom/src/user_config/parse.rs", "loom/src/user_config/value.rs", "loom/src/user_config/workspace.rs", "loom/src/user_config/ceilings.rs", "loom/src/user_config/ceilings_tests.rs", "loom/src/user_config/tests.rs", "loom/src/user_config/units_keys_tests.rs", "loom/src/commands/status/web/config_api/tests.rs", "loom/src/commands/status/web/config_api/tests/typed_values.rs", "web/src/api/fixtures/config.json", "web/src/components/settings-model.test.ts", "loom/src/commands/config/ceilings_contract_tests.rs", "loom/src/commands/config/mod.rs", "loom/src/commands/config/tui/tests/ceilings.rs", "loom/src/commands/config/tui/tests.rs", "loom/src/commands/status/web/config_api/ceilings_contract_tests.rs", "loom/src/commands/status/web/config_api.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-skeleton/n6-config-keys.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib user_config"
            - "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api"
      before_stage:
        - command: "rg -qF 'check_commands' loom/src/user_config/ceilings.rs"
          description: "an earlier plan merged the configuration section this stage adds keys to"
      after_stage:
        - command: "rg -qF 'Throttled {' loom/src/native_worker/model.rs"
          description: "the journal carries the throttle event"
        - command: "rg -qF 'NativeEvent::Throttled {' loom/src/native_worker/index_fold.rs"
          description: "the fold reads the throttle event into the unit's state"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::"
          timeout_secs: 1200
          stdout_contains: ["the_journal_folds_the_new_events ... ok", "a_throttled_event_round_trips ... ok", "the_newest_throttle_event_is_folded ... ok", "a_child_is_folded_and_ends_with_the_invocation ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config"
          timeout_secs: 1200
          stdout_contains: ["each_key_parses_defaults_and_refuses_its_range ... ok", "the_native_keys_round_trip ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::config"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib tokens::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test agy_acp_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test units_native_cli_contracts"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/vitest run src/components/settings-model.test.ts"
          timeout_secs: 600
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "loom/src/native_worker/model.rs"
        - "loom/src/native_worker/model_event.rs"
        - "loom/src/native_worker/model_event_tests.rs"
        - "loom/src/native_worker/model_tests.rs"
        - "loom/src/native_worker/index_fold.rs"
        - "loom/src/native_worker/index_tests.rs"
        - "loom/src/native_worker/index_jobs.rs"
        - "loom/src/native_worker/index.rs"
        - "loom/src/native_worker/index_children.rs"
        - "loom/src/native_worker/gate_tests.rs"
        - "loom/src/native_worker/runner_recover_contract_tests.rs"
        - "loom/src/native_worker/runner_recover_tests.rs"
        - "loom/src/native_worker/runner_repair_tests.rs"
        - "loom/src/native_worker/runner_tests.rs"
        - "loom/src/native_worker/runner_chain_tests.rs"
        - "loom/src/native_worker/chain_contract_tests.rs"
        - "loom/src/native_worker/handoff_contract_tests.rs"
        - "loom/src/native_worker/ingress_contract_tests.rs"
        - "loom/src/native_worker/provider_contract_tests.rs"
        - "loom/src/native_worker/store_tests.rs"
        - "loom/src/native_worker/store_contract_tests.rs"
        - "loom/src/native_worker/core_contract_tests.rs"
        - "loom/src/native_worker/index_tests_jobs.rs"
        - "loom/src/native_worker/testkit/mod.rs"
        - "loom/src/native_worker/testkit/seed.rs"
        - "loom/src/native_worker/supervisor/control_tests.rs"
        - "loom/src/native_worker/supervisor/claim_tests.rs"
        - "loom/src/native_worker/supervisor/lifecycle_tests.rs"
        - "loom/src/tokens/discover_agy/contract_tests.rs"
        - "loom/src/tokens/tests_fixture.rs"
        - "loom/src/tokens/agy_line/contract_tests.rs"
        - "loom/src/tokens/agy_line_tests.rs"
        - "loom/src/tokens/discover_agy_tests.rs"
        - "loom/src/tokens/accumulate_tests_models.rs"
        - "loom/src/status/data/codex_jobs_tests.rs"
        - "loom/src/host_verify/submit_native_hold_tests.rs"
        - "loom/src/orchestrator/core/inbox_drain/test_support.rs"
        - "loom/src/commands/usage/agy_provider_tests.rs"
        - "loom/src/commands/usage/native_threads_tests.rs"
        - "loom/src/commands/usage/agy_contract_tests.rs"
        - "loom/src/commands/subagents/wait/native_tests.rs"
        - "loom/src/commands/subagents/wait/native_contract_tests.rs"
        - "loom/src/commands/subagents/native_cli_tests.rs"
        - "loom/src/commands/subagents/render_native_tests.rs"
        - "loom/src/commands/stage/human_review_tests.rs"
        - "loom/src/commands/stage/native_gate_contract_tests.rs"
        - "loom/tests/queued_native_wait_contracts.rs"
        - "loom/tests/test_support/native_thread.rs"
        - "loom/tests/integration/subagents_dispatch_e2e.rs"
        - "loom/tests/subagent_owned_wait/native_progress.rs"
        - "loom/tests/usage_accounting_contracts/support.rs"
        - "loom/src/native_worker/boundary/mod.rs"
        - "loom/src/native_worker/boundary/launch_spec.rs"
        - "loom/src/native_worker/boundary/codex_home_tests.rs"
        - "loom/src/native_worker/boundary/read_roots_contract_tests.rs"
        - "loom/src/native_worker/boundary/seatbelt_profile_kernel_tests.rs"
        - "loom/src/native_worker/boundary/seatbelt_profile_kernel_cargo_tests.rs"
        - "loom/src/native_worker/boundary/probe_mac_fixture.rs"
        - "loom/src/native_worker/supervisor/mod.rs"
        - "loom/src/native_worker/supervisor/session.rs"
        - "loom/src/native_worker/supervisor/io.rs"
        - "loom/src/native_worker/acp/mod.rs"
        - "loom/src/native_worker/acp/wire.rs"
        - "loom/src/native_worker/acp/answers.rs"
        - "loom/src/native_worker/acp/prompts.rs"
        - "loom/src/native_worker/acp/close.rs"
        - "loom/src/native_worker/acp/children.rs"
        - "loom/src/native_worker/acp/test_support.rs"
        - "loom/src/native_worker/machine/mod.rs"
        - "loom/src/native_worker/machine/turns.rs"
        - "loom/src/native_worker/machine/children.rs"
        - "loom/tests/agy_acp_contracts.rs"
        - "loom/src/native_worker/mod.rs"
        - "loom/src/native_worker/subagent_gate.rs"
        - "loom/src/native_worker/subagent_probe.rs"
        - "loom/src/native_worker/admission.rs"
        - "loom/src/native_worker/admission_brief.rs"
        - "loom/src/native_worker/admission_unit.rs"
        - "loom/src/native_worker/admission_unit_tests.rs"
        - "loom/src/tokens/mod.rs"
        - "loom/src/tokens/children.rs"
        - "loom/src/commands/subagents/mod.rs"
        - "loom/src/commands/subagents/probe.rs"
        - "loom/src/commands/subagents/wait/mod.rs"
        - "loom/src/commands/subagents/native_view.rs"
        - "loom/src/user_config/keys.rs"
        - "loom/src/user_config/keys_ceilings.rs"
        - "loom/src/user_config/native.rs"
        - "loom/src/user_config/mod.rs"
        - "loom/src/user_config/loaded.rs"
        - "loom/src/user_config/render.rs"
        - "loom/src/user_config/parse.rs"
        - "loom/src/user_config/value.rs"
        - "loom/src/user_config/workspace.rs"
        - "loom/src/user_config/ceilings.rs"
        - "loom/src/user_config/ceilings_tests.rs"
        - "loom/src/user_config/tests.rs"
        - "loom/src/user_config/units_keys_tests.rs"
        - "loom/src/commands/status/web/config_api/tests.rs"
        - "loom/src/commands/status/web/config_api/tests/typed_values.rs"
        - "web/src/api/fixtures/config.json"
        - "web/src/components/settings-model.test.ts"
        - "loom/src/native_worker/journal_contract_tests.rs"
        - "loom/src/user_config/units_keys_contract_tests.rs"
        - "loom/tests/units_native_cli_contracts.rs"
        - "loom/src/commands/config/ceilings_contract_tests.rs"
        - "loom/src/commands/config/mod.rs"
        - "loom/src/commands/config/tui/tests/ceilings.rs"
        - "loom/src/commands/config/tui/tests.rs"
        - "loom/src/commands/status/web/config_api/ceilings_contract_tests.rs"
        - "loom/src/commands/status/web/config_api.rs"
        - "loom/src/native_worker/machine/throttle_contract_tests.rs"
        - "loom/src/native_worker/acp/throttle_contract_tests.rs"
        - "loom/src/native_worker/unit_admission_contract_tests.rs"
        - "loom/src/hooks/guard/relay/control_subagents/fix_request_contract_tests.rs"
        - "loom/src/hooks/guard/relay/control_subagents/mod.rs"
        - "loom/src/native_worker/boundary/launch_switch_contract_tests.rs"
        - "loom/src/native_worker/acp/wire_contract_tests.rs"
        - "loom/src/native_worker/acp/children_contract_tests.rs"
        - "loom/src/native_worker/machine/children_contract_tests.rs"
        - "loom/src/native_worker/subagent_gate_contract_tests.rs"
        - "loom/src/native_worker/subagent_probe_contract_tests.rs"
        - "loom/src/native_worker/index_children_contract_tests.rs"
        - "loom/src/tokens/discover_children_contract_tests.rs"
        - "loom/src/commands/usage/codex_scope_children_contract_tests.rs"
        - "loom/src/commands/usage/mod.rs"
      artifacts:
        - "loom/src/native_worker/model.rs"
        - "loom/src/native_worker/model_event.rs"
        - "loom/src/native_worker/index_fold.rs"
        - "loom/src/user_config/keys_ceilings.rs"
        - "loom/src/user_config/native.rs"
      consumer_deferred: "The stubs are filled and called by the seven stages that follow; this stage proves the probe entry and the watch flag resolve."
      wiring:
        - source: "loom/src/commands/subagents/mod.rs"
          pattern: "SubagentsCommand::Probe"
          literal: true
          description: "the subagents command routes the probe entry"
      contracts:
        - id: the-journal-folds-the-new-events
          file: "loom/src/native_worker/journal_contract_tests.rs"
          test: "native_worker::journal_contract_tests::the_journal_folds_the_new_events"
          scenario: "a journal of Throttled with will_retry false, Throttled with will_retry true, Child c1 live, not live, live again and not live, Child c2 live with parent c1, and a terminal event: the fold gives the throttle of the second event with will_retry true the child c1 not live and ended, and c2 with its parent, not live and not ended; a manifest written without the subagent fields reads with subagents false and writes back to the same bytes"
          rejects: "a fold that drops the new events, or a manifest that fails to read or changes on disk without the new fields"
        - id: each-key-parses-defaults-and-refuses-its-range
          file: "loom/src/user_config/units_keys_contract_tests.rs"
          test: "user_config::units_keys_contract_tests::each_key_parses_defaults_and_refuses_its_range"
          scenario: "all six keys parse and have their defaults (no worker ceiling, shift at 75, both subagent switches true); shift_percent 0 and 101, and a negative worker count are each refused with a message that names the key"
          rejects: "a key without its row or its bound, or a default that bounds a provider"
        - id: watch-queue-and-probe-resolve
          file: "loom/tests/units_native_cli_contracts.rs"
          test: "watch_queue_and_probe_resolve"
          scenario: "the built binary: subagents probe --help exits 0 and lists --provider; subagents watch --help lists --queue; subagents watch --queue --worker x exits 2 with the argument conflict error"
          rejects: "a flag or an entry that is declared and not registered"

    - id: admission
      name: "Admission: signals hold work back, nothing else does"
      summary: "Builds the rules by which the daemon places and holds work: every ready unit starts, a provider is held back only after a rate-limit, quota or overload response and grows back, and a quota window that is nearly used shifts new units to another licensed provider without stalling anything. Deletes the routing sentences from the stage signal, records how long ready stages and workers waited and how many units were shifted, and shows those figures beside each ceiling setting."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["queue-skeleton", "native-skeleton"]
      description: |
        Decisions AD1 to AD5, CS1, CS2 and DP8 of common.md. Read doc/plans/briefs/native-units-and-admission/common.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        THE RULE THIS STAGE BUILDS (operator, 2026-12-20). Every ready unit starts. No provider has a count bound by default; a ceiling per provider is the user's to set (0 or unset: none). A lagging signal (a rate-limit, quota or overload response on a running worker) sets a working limit of half the provider's count, floor 1; the limit rises by one per clean end while a unit waits, whatever the quota reading says, and is dropped when it is back at the count it was cut from or reaches the ceiling. An entry a throttle queued again is not placed for 60 s, then 120 s, after that attempt ended (stage dispatch applies this hold). A leading signal (a fresh quota reading with a window at ceilings.shift_percent or more and more than 1800 s to its reset) shifts a new unit to another licensed provider that has room and shows none; it stops nothing, and a unit no other provider can take starts where it was planned. Unknown headroom counts as room.

        CONTRACTS BUILD AT THE BASE (rule 12 of common.md): every contract compiles in a checkout of this stage's base and fails there by assertion or by a stub's panic; it names nothing this stage adds and reads a new record field from the stored file.

        WHAT CHANGES. (1) loom/src/quota/pressure.rs takes fresh and under_pressure from signals/format/budget.rs, gives under_pressure the threshold as an argument, and adds used_percent. (2) loom/src/units/admission.rs: the pure transitions over ProviderAdmission and one function that applies a tick's facts to an AdmissionState; a signal at or before last_throttle_at is dropped; signals inside BACKOFF_HOLD_SECS (60) of a cut move last_throttle_at only. (3) loom/src/units/place.rs: place over a narrow input and a view (own provider first; another licensed provider only when the own has no room, shows a leading signal or its lane is unavailable; review, fix and lead entries on Claude only; entering Codex never at astra, at luna only for a mechanical unit). An admission says whether it was a shift and why, and a wait says whether a working limit or a ceiling caused it. (4) signals/format/budget.rs loses its seven routing constants, routing_line and the routing branch; the section keeps one usage line per provider. (5) The run's wait totals and shift counts (units/waits.json, read under the [plan] plan_id of config.toml, the id the daemon writes with) enter the statistics record as one optional field with its web mirror and its entries in the closed field list of the statistics export; plan_stats::waits::figure_line gains one arm per ceiling key, with the texts the s2 brief pins: a worker waited behind a limit after a throttle or behind the ceiling, a run in which nothing waited reads "did not wait", and the shift key's line gives the units shifted with their reasons.

        RULED ON 2026-12-20, and binding on the text above. (1) Recovery by time: besides one per clean end, a working limit doubles for each full hold period (60 s) that passes with no lagging signal of its provider, whether a unit ended or not, and is dropped on reaching the count it was cut from or the ceiling; a provider cut from twelve to one has no limit again four hold periods after its last signal. on_quiet_time(state, now) does it, and apply_tick calls it last with the tick's clock (TickFacts.now); ProviderAdmission.grown_at records the end of the last period applied. The figures stay unmeasured. (2) Only a first attempt shifts: the move to another licensed provider on a leading signal or for want of room applies to an entry no attempt of which has ended (PlaceInput.first_attempt). An entry queued again on the same rung or one rung up stays on its own provider and waits for room there with the reason named; the one move left to it is the fallback to Claude for a lane that cannot start. A unit that failed at the top of its ladder is a lead entry and is no input of this rule.

        PUBLIC SURFACE (merged as stubs by the skeleton stages; exact text in the stage's skeleton-surface briefs): quota::pressure::{QUOTA_PRESSURE_PERCENT, PRESSURE_MIN_SECS_TO_RESET, fresh, under_pressure, used_percent}; units::admission::{BACKOFF_HOLD_SECS, Ceilings, ProviderTick, TickFacts, AdmissionState::with_ceilings, apply_ceiling, apply_ceilings, on_throttle, on_clean_end, apply_tick}; units::place::{PlaceInput, ProviderView (ceiling, limit, blocked_by, has_room), PlaceView, Placement::Admit { lane, shift: Option<ShiftReason> } and Placement::Wait(Option<WaitReason>), reading_of, provider_view, place}; PlanStatsRecord.waits: Option<WaitStats> with WaitStats { stages, claude, codex, agy } and ProviderWaitStats { behind_limit, behind_ceiling, shifted_leading, shifted_no_room, shifted_unavailable }. Every function is pure: no file, clock or environment read. Fixtures: a fake clock t(secs) from a fixed base, quota readings built by hand, lanes named by variant.

        ORDER. p1-pressure, a1-admission-limit and s1-wait-record start together; pl1-placement and b1-budget-routing start when p1 returns (their tests call quota::pressure); s2-wait-figure starts when s1 returns (it reads the record field). The contract module lines and the empty contract files are the skeleton's; the main agent writes none.
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        INVARIANTS: a limit that stands rises by time as well as by clean ends and never waits on a quota reading; an entry with an ended attempt is never placed on another provider except Claude for an unavailable lane; with no ceiling and no lagging signal every ready entry is admitted on its own provider in one pass; a working limit appears only on a lagging signal of its own provider and changes no other provider; a signal is applied once (a daemon restart applies nothing twice); one overload episode is one cut; the limit rises only for an attempt started after the last signal while a unit waits, whatever the quota reading says, and is dropped at cut_from or at the ceiling; apply_tick runs before placement; a throttled entry waits out its retry hold; a leading signal shifts and never stalls, and a reading that resets soon, is stale or failed is no signal; a set ceiling caps the limit and applies on the tick it is read, 0 is no ceiling; no running worker is cancelled; a stale or failed quota reading is no signal; the order of implementers never decides a placement; review, fix and lead entries never leave Claude; waits.json totals never carry from one plan's run into the next; a run that never waited is recorded as such and reads differently from a run with no record.

        INTEGRITY: expected events. budget_tests.rs loses seven routing tests and one helper and gains a_pressed_provider_adds_no_routing_line; format/budget/contract_tests.rs (a contract file of an earlier plan) loses the seven constants and two tests, has two tests renamed and rewritten and gains no_pressure_combination_prints_a_routing_line; signals/budget_contract_tests.rs replaces one test. Eight test files gain the two new fields per literal of the statistics record (plan_stats/contract_tests.rs, plan_stats/agy_contract_tests.rs, plan_stats/export/tests.rs with its closed list FIELDS, plan_stats/export/convert_tests.rs, plan_stats/export/contract_tests.rs, the plan overview tests of the status screen, the daemon wire tests of the record, the web model tests of the record), and the record's snapshot fixture gains the block. loom/src/plan_stats/export/contract_tests.rs is a contract file an earlier plan froze: it gains one case for the wait numbers and the count of units whose children reported no tokens, and the pinned field lists it holds are extended by those fields, with no existing assertion weakened. Paste this paragraph into every reviewer prompt.

        SIZE: about 110 minutes with one review round, above the 90-minute target: the longest chain is s1 about 30 then s2 about 30 (p1 about 12 then pl1 about 25 and b1 about 20, and a1 about 28, run beside it), then compile and seams 5, logic probe 10, review 15, fixes 10, gate 10. The wait record and its figure are two workers that a stage of their own would hold for a whole stage lifecycle; s2 reads the field s1 adds. No worker passes about 30 minutes.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: p1-pressure
          owns: ["loom/src/quota/pressure.rs", "loom/src/quota/pressure_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/admission/p1-pressure.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib quota::pressure"
        - id: a1-admission-limit
          owns: ["loom/src/units/admission.rs", "loom/src/units/admission_limit_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/admission/a1-admission-limit.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::admission"
        - id: pl1-placement
          owns: ["loom/src/units/place.rs", "loom/src/units/place_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/admission/pl1-placement.md"
          after: ["p1-pressure"]
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::place"
        - id: b1-budget-routing
          owns: ["loom/src/orchestrator/signals/format/budget.rs", "loom/src/orchestrator/signals/format/budget_tests.rs", "loom/src/orchestrator/signals/format/budget/contract_tests.rs", "loom/src/orchestrator/signals/budget_contract_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/admission/b1-budget-routing.md"
          after: ["p1-pressure"]
          lane: "agy helium"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::budget"
        - id: s1-wait-record
          owns: ["loom/src/plan_stats/record.rs", "loom/src/plan_stats/build.rs", "loom/src/plan_stats/build/waits.rs", "loom/src/plan_stats/sanitize.rs", "loom/src/plan_stats/mod.rs", "loom/src/plan_stats/tests_waits.rs", "loom/src/plan_stats/contract_tests.rs", "loom/src/plan_stats/agy_contract_tests.rs", "loom/src/plan_stats/export/**", "loom/src/commands/status/ui/tui/plan_overview_tests.rs", "loom/src/daemon/wire_plan_stats_tests.rs", "loom/src/commands/status/web/model_tests_plan_stats.rs", "web/src/api/schema-waits.ts", "web/src/api/schema.ts", "web/src/api/fixtures/plan-stats-snapshot.json", "web/src/components/plan-overview/sample-record.ts", "web/src/components/plan-overview/plan-stats-schema.test.ts"]
          brief: "doc/plans/briefs/native-units-and-admission/admission/s1-wait-record.md"
          lane: "agy neon"
          facts: {settled: true, mechanical: true, risk: "security"}
          why: "clamps counts read from files an agent could edit and keeps strings out of the statistics export"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::tests_waits"
            - "cd web && node_modules/.bin/vitest run src/api src/components/plan-overview"
        - id: s2-wait-figure
          owns: ["loom/src/plan_stats/waits.rs", "loom/src/plan_stats/waits/figure_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/admission/s2-wait-figure.md"
          after: ["s1-wait-record"]
          lane: "agy neon"
          facts: {settled: false, mechanical: false, risk: "none"}
          why: "the wording of the wait figure is left open by the brief"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::waits"
      before_stage:
        - command: "rg -qF 'pub fn place' loom/src/units/place.rs"
          description: "the skeleton merged the placement stub this stage fills"
        - command: "rg -qF 'pub mod pressure' loom/src/quota/mod.rs"
          description: "the skeleton declared the pressure module"
      after_stage:
        - command: "rg -q '(^|[^a-z_])routing_line\\(' loom/src/orchestrator/signals"
          exit_code: 1
          description: "routing_line and its call are deleted from the signal code; the pattern skips test names that end in it"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::admission"
          timeout_secs: 1200
          stdout_contains: ["a_throttle_lowers_only_its_provider_within_one_tick ... ok", "the_limit_never_passes_the_ceiling ... ok", "without_a_ceiling_the_limit_recovers_to_no_bound ... ok", "no_limit_stands_before_a_lagging_signal ... ok", "signals_inside_the_hold_cut_nothing ... ok", "the_limit_is_dropped_when_it_reaches_cut_from ... ok", "a_restart_applies_no_signal_twice ... ok", "throttle_lowers_only_its_provider ... ok", "limit_recovers_to_no_bound ... ok", "ceiling_caps_the_limit ... ok", "twelve_cut_to_one_recovers_in_four_hold_periods_with_no_end ... ok", "a_quiet_provider_recovers_by_time ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::place"
          timeout_secs: 1200
          stdout_contains: ["twelve_entries_of_one_provider_are_admitted_in_one_pass ... ok", "a_leading_signal_shifts_to_a_provider_with_headroom ... ok", "a_pressed_provider_alone_still_admits ... ok", "provider_view_reads_the_leading_signal_at_the_users_threshold ... ok", "a_ceiling_wait_names_the_ceiling ... ok", "a_full_provider_moves_the_entry_to_the_lowest_used_percent ... ok", "a_provider_without_a_fresh_reading_sorts_after_every_reading ... ok", "a_mechanical_floor_entry_enters_codex_at_luna ... ok", "a_floor_entry_enters_codex_at_terra ... ok", "a_top_entry_enters_codex_at_sol ... ok", "review_fix_and_lead_entries_stay_on_claude ... ok", "no_bound_admits_every_ready_entry ... ok", "a_leading_signal_shifts_and_never_stalls ... ok", "no_room_shifts_to_lowest_used_percent_or_waits ... ok", "entering_codex_never_at_astra_luna_only_mechanical ... ok", "a_later_attempt_never_leaves_its_provider ... ok", "only_a_first_implement_attempt_leaves_its_provider ... ok", "an_unavailable_lane_runs_on_claude_at_its_place_class ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib quota::pressure"
          timeout_secs: 1200
          stdout_contains: ["pressure_depends_on_percent_and_reset_boundaries ... ok", "the_threshold_is_the_argument ... ok", "a_stale_or_failed_reading_is_never_under_pressure ... ok", "stale_quota_reading_is_no_reading ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::budget"
          timeout_secs: 1200
          stdout_contains: ["a_pressed_provider_adds_no_routing_line ... ok", "no_pressure_combination_prints_a_routing_line ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::budget_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["a_pressed_window_prints_its_usage_and_no_routing ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_model_budget"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::"
          timeout_secs: 1200
          stdout_contains: ["the_record_carries_the_run_wait_and_shift_totals ... ok", "totals_of_another_plan_are_not_recorded ... ok", "the_export_keeps_the_wait_numbers_and_refuses_a_planted_string ... ok", "wait_totals_reach_the_archive_and_the_figure ... ok", "each_key_reads_its_own_entry ... ok", "a_quiet_run_reads_differently_from_no_record ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::config"
          timeout_secs: 1200
          stdout_contains: ["ceilings_keys_on_the_cli ... ok", "ceilings_keys_on_the_screen ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api"
          timeout_secs: 1200
          stdout_contains: ["ceilings_keys_on_the_web ... ok", "the_config_fixture_matches_a_real_payload ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::model::tests::plan_stats"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib daemon::wire::plan_stats_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::plan_overview"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/vitest run src/api src/components/plan-overview"
          timeout_secs: 900
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "! rg -n 'CLAUDE_ROUTING|CODEX_ROUTING|BOTH_ROUTING|AGY_ROUTING|(^|[^a-z_])routing_line\\(' loom/src/orchestrator/signals"
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "loom/src/quota/pressure.rs"
        - "loom/src/quota/pressure_tests.rs"
        - "loom/src/quota/pressure/contract_tests.rs"
        - "loom/src/units/admission.rs"
        - "loom/src/units/admission_limit_tests.rs"
        - "loom/src/units/admission/contract_tests.rs"
        - "loom/src/units/place.rs"
        - "loom/src/units/place_tests.rs"
        - "loom/src/units/place/contract_tests.rs"
        - "loom/src/orchestrator/signals/format/budget.rs"
        - "loom/src/orchestrator/signals/format/budget_tests.rs"
        - "loom/src/orchestrator/signals/format/budget/contract_tests.rs"
        - "loom/src/orchestrator/signals/budget_contract_tests.rs"
        - "loom/src/plan_stats/record.rs"
        - "loom/src/plan_stats/build.rs"
        - "loom/src/plan_stats/build/waits.rs"
        - "loom/src/plan_stats/sanitize.rs"
        - "loom/src/plan_stats/mod.rs"
        - "loom/src/plan_stats/tests_waits.rs"
        - "loom/src/plan_stats/contract_tests.rs"
        - "loom/src/plan_stats/agy_contract_tests.rs"
        - "loom/src/plan_stats/export/**"
        - "loom/src/commands/status/ui/tui/plan_overview_tests.rs"
        - "loom/src/daemon/wire_plan_stats_tests.rs"
        - "loom/src/commands/status/web/model_tests_plan_stats.rs"
        - "web/src/api/schema-waits.ts"
        - "web/src/api/schema.ts"
        - "web/src/api/fixtures/plan-stats-snapshot.json"
        - "web/src/components/plan-overview/sample-record.ts"
        - "web/src/components/plan-overview/plan-stats-schema.test.ts"
        - "loom/src/plan_stats/waits.rs"
        - "loom/src/plan_stats/waits/figure_tests.rs"
        - "loom/src/plan_stats/wait_contract_tests.rs"
        - "loom/src/commands/config/ceilings_contract_tests.rs"
        - "loom/src/commands/config/tui/tests/ceilings.rs"
        - "loom/src/commands/status/web/config_api/ceilings_contract_tests.rs"
      artifacts:
        - "loom/src/quota/pressure.rs"
        - "loom/src/units/admission.rs"
        - "loom/src/units/place.rs"
        - "loom/src/plan_stats/record.rs"
        - "loom/src/plan_stats/build/waits.rs"
        - "loom/src/plan_stats/export/convert.rs"
        - "loom/src/plan_stats/waits.rs"
        - "web/src/api/schema-waits.ts"
      reachable:
        - symbol: "fresh"
          from: "current_model_budget"
          description: "the stage signal and loom usage --quota read freshness through quota::pressure"
      consumer_deferred: "place, provider_view, apply_ceilings and apply_tick are called by the daemon tick of stage dispatch, which runs beside this stage; integration-verify proves the calls."
      wiring:
        - source: "loom/src/orchestrator/signals/format/budget.rs"
          pattern: "pressure::fresh("
          literal: true
          description: "the budget section reads freshness from quota::pressure"
      contracts:
        - id: a-restart-applies-no-signal-twice
          file: "loom/src/units/admission/contract_tests.rs"
          test: "units::admission::contract_tests::a_restart_applies_no_signal_twice"
          scenario: "AdmissionState with no ceilings; apply_tick with one Claude signal at t10 and a Claude count of 8 gives limit Some(4) and cut_from Some(8); apply_tick again with the same facts returns the same state; a tick whose only signal is at t5 changes nothing"
          rejects: "a fold that ignores last_throttle_at, so a daemon restart that reads a worker's rows again cuts the limit a second time"
        - id: throttle-lowers-only-its-provider
          file: "loom/src/units/admission/contract_tests.rs"
          test: "units::admission::contract_tests::throttle_lowers_only_its_provider"
          scenario: "no ceilings, a count of 8 for every provider; one signal of each provider in turn on a fresh state: that provider's limit is Some(4) and the other two ProviderAdmission values are equal, field for field, to the state before the tick"
          rejects: "a limit shared between providers, or a signal applied to every provider"
        - id: limit-recovers-to-no-bound
          file: "loom/src/units/admission/contract_tests.rs"
          test: "units::admission::contract_tests::limit_recovers_to_no_bound"
          scenario: "Claude cut once from a count of 4 (limit Some(2), cut_from Some(4)) while its quota reading is past 75% with more than 1800 s to its reset; two clean ends with a waiter give Some(3) and then no limit, cut_from None and bound() None; the same run with a reading under the threshold ends the same; a signal inside 60 s of the last one, while the limit stands, moves last_throttle_at only; every tick of this scenario has its clock inside the hold period of the cut, so no recovery by time enters"
          rejects: "a limit held down by a quota reading, a limit that stands for the rest of the run, or one cut per error line of a single overload episode"
        - id: ceiling-caps-the-limit
          file: "loom/src/units/admission/contract_tests.rs"
          test: "units::admission::contract_tests::ceiling_caps_the_limit"
          scenario: "ceiling Some(3), limit Some(1), cut_from Some(12); twenty ticks of clean ends with a waiter never give a bound above 3 and leave limit and cut_from None; with no limit, apply_ceilings with Some(2) gives bound() Some(2) on that call; a ceiling of Some(0) is no ceiling"
          rejects: "an unclamped rise, a ceiling that applies a tick late, or 0 read as a cap of zero"
        - id: no-bound-admits-every-ready-entry
          file: "loom/src/units/place/contract_tests.rs"
          test: "units::place::contract_tests::no_bound_admits_every_ready_entry"
          scenario: "a stage that licenses Claude only, a Claude view with no ceiling, no limit and no leading signal; twelve Lane::Sonnet implement entries placed in one pass with the view's count raised after each: every one is Placement::Admit { lane: Lane::Sonnet, shift: None }; a stage that licenses all three providers, with no ceiling, no limit and no reading for Codex and agy: twelve Lane::CodexTerra entries and twelve Lane::AgyHelium entries placed the same way are every one admitted on its own lane"
          rejects: "a default count bound on any provider, Codex and agy included"
        - id: a-leading-signal-shifts-and-never-stalls
          file: "loom/src/units/place/contract_tests.rs"
          test: "units::place::contract_tests::a_leading_signal_shifts_and_never_stalls"
          scenario: "three providers licensed and available, views built by provider_view at a threshold of 75 from readings: Claude at 80% with more than 1800 s to its reset and Codex with headroom: an implement entry on Lane::Sonnet gets Admit { lane: Lane::CodexSol, shift: Some(ShiftReason::LeadingSignal) }; the same reading with a reset inside 1800 s, a stale reading and a failed reading each leave it on Lane::Sonnet with shift None; with Claude the only licensed provider it is admitted on Claude; a review entry stays on Claude in every case"
          rejects: "a leading signal that holds a unit back, a shift on a reading that resets soon, is stale or failed, or a shift of a review entry"
        - id: no-room-shifts-to-lowest-used-percent-or-waits
          file: "loom/src/units/place/contract_tests.rs"
          test: "units::place::contract_tests::no_room_shifts_to_lowest_used_percent_or_waits"
          scenario: "Claude at its bound, Codex with room at 30% used, agy with room at 10%: Lane::Sonnet gets Admit { lane: Lane::AgyNeon, shift: Some(ShiftReason::NoRoom) }; Codex with no reading against agy at 95% with its reset inside 1800 s, so agy shows no leading signal: agy; a Claude-only stage with Claude at its working limit: Wait(Some(WaitReason::WorkingLimit))"
          rejects: "moving a unit by used percent alone, using the order of implementers, reading a missing reading as 0%, or entering a provider the stage does not license"
        - id: entering-codex-never-at-astra-luna-only-mechanical
          file: "loom/src/units/place/contract_tests.rs"
          test: "units::place::contract_tests::entering_codex_never_at_astra_luna_only_mechanical"
          scenario: "Claude at its bound, only Codex with room: Lane::Haiku gives Admit(Lane::CodexTerra); Lane::Haiku with mechanical true gives Admit(Lane::CodexLuna); Lane::Opus gives Admit(Lane::CodexSol), mechanical or not"
          rejects: "a rung mapped by index across ladders, or luna for a unit not marked mechanical"
        - id: stale-quota-reading-is-no-reading
          file: "loom/src/quota/pressure/contract_tests.rs"
          test: "quota::pressure::contract_tests::stale_quota_reading_is_no_reading"
          scenario: "at a threshold of 75: a ProviderQuota at 95% observed 900 s before now, one that carries an error and one whose window resets within 1800 s: under_pressure is false for all three; used_percent is None for the stale and the failed one; and orchestrator::signals::current_model_budget over a work directory holding a stale and a failed reading (written with quota::cache::write_provider, stamped against the current clock) returns None"
          rejects: "an under_pressure that skips the freshness test, so a stale reading moves work off a provider"
        - id: wait-totals-reach-the-archive-and-the-figure
          file: "loom/src/plan_stats/wait_contract_tests.rs"
          test: "plan_stats::wait_contract_tests::wait_totals_reach_the_archive_and_the_figure"
          scenario: "a work directory fixture whose config.toml holds a [plan] plan_id that differs from its statistics run id, every total written under that plan_id; units::waits::note_worker_wait for Codex behind a working limit twice (20 s each), note_stage_wait(7) and note_shift from Claude for a leading signal; plan_stats::finish_plan archives the record; the archived record, read from its file as JSON because the record type gains the field in this stage, shows Codex behind_limit {40, 2}, stages {7, 1} and Claude shifted_leading 1; plan_stats::waits::figure_line for ceilings.codex_workers under the redirected loom home returns the pinned line with runs: 1; a second run with no waits file archives zeros and reads \"did not wait\"; totals written under another plan id are not in the record; preconditions: finish_plan reuses an existing archive, and figure_line returns None for an unknown key and for a project with no record that carries waits"
          rejects: "a record built before the daemon wrote its totals, totals that carry from one run into the next, or a quiet run that cannot be told from a run with no record"
        - id: ceilings-keys-on-the-cli
          file: "loom/src/commands/config/ceilings_contract_tests.rs"
          test: "commands::config::ceilings_contract_tests::ceilings_keys_on_the_cli"
          scenario: "a redirected user config and a project workspace; the list of loom config has a row for each of ceilings.claude_workers, ceilings.codex_workers, ceilings.agy_workers, ceilings.max_parallel and ceilings.shift_percent with defaults 0, 0, 0, 6 and 75; each key is set and read back, and --project writes the project file only; after a statistics record with Codex waits and a shift is published for the scratch project, the Codex row and the shift row carry their figure lines"
          rejects: "a registered key missing from the list, a setter wired to a neighbouring key, or no figure on the command line"
        - id: ceilings-keys-on-the-screen
          file: "loom/src/commands/config/tui/tests/ceilings.rs"
          test: "commands::config::tui::tests::ceilings::ceilings_keys_on_the_screen"
          scenario: "the loom config screen state over a scratch workspace: for each of the five keys focus the row by name, retype it, commit the edit and save, then reload and read the value back; the inspector text of the focused Codex row carries the figure line after a record is published"
          rejects: "a key without a row on the screen, an edit saved to another key, or no figure in the inspector"
        - id: ceilings-keys-on-the-web
          file: "loom/src/commands/status/web/config_api/ceilings_contract_tests.rs"
          test: "commands::status::web::config_api::ceilings_contract_tests::ceilings_keys_on_the_web"
          scenario: "the configuration payload holds the five entries, none operator-only, with user and project scopes; an update at each scope answers 200 for each key; ceilings.shift_percent 0 and 101 and ceilings.max_parallel 0 are refused; the figure field of the Codex entry and of the shift entry equals the pinned lines after a record is published"
          rejects: "a key filtered out as operator-only, user-only scopes, a range that is not enforced, or no figure on the wire"
        - id: a-quiet-provider-recovers-by-time
          file: "loom/src/units/admission/contract_tests.rs"
          test: "units::admission::contract_tests::a_quiet_provider_recovers_by_time"
          scenario: "Claude with a count of 12 and signals at t0, t0+60 s and t0+120 s gives limit Some(1) and cut_from Some(12); ticks every 5 s from then on with no signal, no ended attempt and no waiter: the limit is 2, 4 and 8 after one, two and three hold periods and bound() is None from t0+360 s; a signal at t0+150 s instead moves the start of the quiet time, so the limit is still 1 at t0+200 s"
          rejects: "a limit that grows only when a unit ends, which holds a provider low for hours after one overload; and a doubling per tick or measured from the tick time"
        - id: only-a-first-implement-attempt-leaves-its-provider
          file: "loom/src/units/place/contract_tests.rs"
          test: "units::place::contract_tests::only_a_first_implement_attempt_leaves_its_provider"
          scenario: "review, fix and lead inputs with Claude at its bound and Codex and agy with room: each is Wait; each with Claude pressed and with room stays on Claude. Inputs with first_attempt false in a stage that licenses all three providers. A Lane::Sonnet entry with Claude pressed and with room, Codex and agy with headroom: Admit on Lane::Sonnet with shift None; with Claude at its working limit: Wait(Some(WaitReason::WorkingLimit)), for every combination of Codex and agy readings. A Lane::CodexSol entry with Codex at its bound and Claude with room: Wait; with Codex pressed and with room: Admit on Lane::CodexSol. The same Lane::CodexSol entry with the Codex lane unavailable: Admit on Lane::Sonnet with ShiftReason::LaneUnavailable; from_entry gives first_attempt false for an entry with one ended attempt of any kind"
          rejects: "a placement that moves a review, fix or lead entry off Claude, hands a failed attempt and its partial work to another provider for headroom or for room, or sends a failed Claude attempt to Codex"
        - id: an-unavailable-lane-runs-on-claude-at-its-place-class
          file: "loom/src/units/place/contract_tests.rs"
          test: "units::place::contract_tests::an_unavailable_lane_runs_on_claude_at_its_place_class"
          scenario: "a stage that licenses Codex only, the Codex lane unavailable and Claude with room: a first-attempt Lane::CodexTerra entry gives Admit { lane: Lane::Haiku, shift: Some(ShiftReason::LaneUnavailable) }, Lane::CodexSol gives Lane::Sonnet and Lane::CodexAstra gives Lane::Opus; an agy-only stage with the agy lane unavailable: Lane::AgyHelium gives Lane::Haiku; with Claude at its bound each is Wait with the reason of that bound; with agy licensed, available and with room beside the unavailable Codex lane, a first attempt goes to agy at its place class and not to Claude"
          rejects: "a unit left waiting on a provider program that cannot start, a rung mapped by position in the list, or a fallback that passes over a licensed provider that could take the unit"

    - id: throttle-signals
      name: "Throttle signals: what each provider lane reports"
      summary: "Makes loom recognise a rate-limit, quota or overload response on a running worker of each provider: Codex error notifications and failed turns, agy prompt errors, and API-error rows in a Claude worker's transcript. An error that names none of them, such as a dropped connection or an expired login, changes nothing."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["queue-skeleton", "native-skeleton"]
      description: |
        Decisions TH1 to TH6 of common.md. Read doc/plans/briefs/native-units-and-admission/common.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        CONTRACTS BUILD AT THE BASE (rule 12 of common.md): every contract compiles in a checkout of this stage's base and fails there by assertion or by a stub's panic; it names nothing this stage adds and reads a new record field from the stored file.

        WHAT CHANGES. A lagging signal is a rate-limit, quota or overload response of the provider and nothing else. (TH4) loom/src/units/throttle.rs holds one marker table and classify_text(code: Option<&str>, text: &str) -> bool, a test per row; it is applied only to the error fields named below, never to a worker's ordinary output; the 529 row was observed, every other row is constructed from the providers' documentation and says so in its doc comment. (TH1) The Codex reducer reads the error notification it drops at the stage base: a message that matches the table persists NativeEvent::Throttled { will_retry } with the notification's own willRetry and the unit keeps running; an error that matches no row, retried or not, persists nothing; a failed turn whose message matches persists Throttled { will_retry: false } before the Teardown. (TH2) The agy reducer passes the error answer's code and message to the table and persists the mark before the end decision. (TH3) units::throttle::claude_rows reads the rows appended to a proven worker transcript since a byte offset, at most 512 KiB a call, and returns a signal for a row with isApiErrorMessage true whose error code or text matches; a row without that flag is never a signal; authentication and network rows are no signal; each signal carries its row's own time. This stage only emits signals: what a signal does is stage admission's.

        PUBLIC SURFACE (stubs merged by the skeleton stages): units::throttle::classify_text; units::throttle::claude_rows(transcript: &Path, parent_session_id: &str, agent_id: &str, offset: u64) -> anyhow::Result<ClaudeRead> with ClaudeRead { signals: Vec<ThrottleSignal>, offset: u64 } and MAX_CLAUDE_READ_BYTES; subagent_lifecycle::claude_running::proven_path; NativeEvent::Throttled { will_retry: bool }. Fixtures: machine test_support (active, started, notify, turn_completed, persisted, teardown); acp test_support (running, err, err_code, steer, TASK_PROMPT). Every test uses constructed or recorded provider output; none needs a live throttle.

        ORDER. Before any worker starts, the main agent writes the test module lines the stage's skeleton-surface brief lists (the contract module lines and the empty contract files are the skeleton's); in acp/mod.rs it also puts crate::units::throttle::classify_text in the place of the skeleton's private inert classifier no_throttle_marker and deletes that function (t2-codex-arm does the same in machine/turns.rs, which it owns). t1-marker-table runs first; t2, t3 and t4 start together when it returns (their tests call classify_text).
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        INVARIANTS: a Codex error with willRetry true never ends, fails or arms a timer for a unit; every Throttled persist precedes the Teardown of the same step; failure reasons stay byte for byte; an error that matches no row marks nothing, so a retried network error leaves admission unchanged; authentication_failed and network errors never classify; only error fields are classified, never message chunks, agent messages or a report; classify_text reads at most 4096 bytes of each input and never panics on a character boundary; claude_rows touches no path before proven_path accepts it, follows no symlink, never moves its offset past an unfinished last line except to skip a full window with no newline, and keeps no state.

        INTEGRITY: expected events. machine/tests_cancel.rs: unknown_turn_status_and_error_notifications_are_ignored is renamed unknown_turn_status_is_ignored and loses its error-notification assertion (it pinned the dropped notification). acp/test_support.rs: err is rewritten to call err_code with no change of behaviour. Paste this paragraph into every reviewer prompt.

        SIZE: about 90 minutes with one review round (t1 about 15, then the widest of t2, t3, t4 about 25; compile 5, logic probe 10, review 15, fixes 10, gate 10).

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: t1-marker-table
          owns: ["loom/src/units/throttle.rs", "loom/src/units/throttle_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/throttle-signals/t1-marker-table.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::throttle::tests"
        - id: t2-codex-arm
          owns: ["loom/src/native_worker/machine/turns.rs", "loom/src/native_worker/machine/tests_throttle.rs", "loom/src/native_worker/machine/tests_cancel.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/throttle-signals/t2-codex-arm.md"
          after: ["t1-marker-table"]
          lane: "codex sol"
          facts: {settled: true, mechanical: false, risk: "cross-module"}
          why: "the throttle mark must be persisted before teardown, an order the supervisor and journal fold depend on"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::machine"
        - id: t3-agy-arm
          owns: ["loom/src/native_worker/acp/answers.rs", "loom/src/native_worker/acp/tests_throttle.rs", "loom/src/native_worker/acp/test_support.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/throttle-signals/t3-agy-arm.md"
          after: ["t1-marker-table"]
          lane: "agy neon"
          facts: {settled: true, mechanical: false, risk: "cross-module"}
          why: "the throttle mark must be in the journal before the end, an order the supervisor and fold depend on"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp"
        - id: t4-claude-reader
          owns: ["loom/src/units/throttle_claude.rs", "loom/src/units/throttle_claude_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/throttle-signals/t4-claude-reader.md"
          after: ["t1-marker-table"]
          lane: "codex sol"
          facts: {settled: true, mechanical: false, risk: "security"}
          why: "opens a transcript outside the work directory and must never open a path the start row did not prove"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::throttle"
      before_stage:
        - command: "rg -qF 'Throttled' loom/src/native_worker/model.rs"
          description: "the skeleton merged the journal event this stage persists"
        - command: "rg -qF 'pub fn classify_text' loom/src/units/throttle.rs"
          description: "the skeleton merged the marker-table stub"
      after_stage:
        - command: "rg -qF 'Throttled' loom/src/native_worker/machine/turns.rs"
          description: "the Codex reducer persists the throttle mark"
        - command: "rg -F 'no_throttle_marker' loom/src/native_worker"
          exit_code: 1
          description: "the skeleton's inert classifier is gone from both reducers"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::throttle"
          timeout_secs: 1200
          stdout_contains: ["the_observed_529_row_matches ... ok", "quota_exceeded_matches ... ok", "a_429_inside_a_number_or_id_is_no_throttle ... ok", "a_model_at_capacity_matches ... ok", "high_demand_matches ... ok", "an_exhausted_resource_sentence_matches ... ok", "authentication_failed_is_never_a_throttle ... ok", "a_torn_last_line_is_left_for_the_next_read ... ok", "a_window_without_a_newline_is_skipped ... ok", "claude_reader_reads_appended_rows_once ... ok", "claude_reader_never_follows_an_unproven_or_linked_path ... ok", "claude_auth_network_and_ordinary_rows_are_no_signal ... ok", "claude_reader_bounds_each_read ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::machine"
          timeout_secs: 1200
          stdout_contains: ["a_retried_throttle_persists_a_mark_and_keeps_running ... ok", "a_retried_network_error_marks_nothing ... ok", "a_throttled_failed_turn_persists_the_mark_before_teardown ... ok", "unknown_turn_status_is_ignored ... ok", "codex_retried_throttle_keeps_the_unit_running ... ok", "codex_retried_network_error_marks_nothing ... ok", "codex_throttled_failed_turn_marks_before_teardown ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp"
          timeout_secs: 1200
          stdout_contains: ["a_throttled_task_prompt_error_marks_before_the_end ... ok", "a_refused_steer_that_ends_the_run_marks_a_throttle ... ok", "agy_throttled_prompt_error_marks_before_teardown ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib subagent_lifecycle::claude_running"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "loom/src/units/throttle.rs"
        - "loom/src/units/throttle_tests.rs"
        - "loom/src/units/throttle_contract_tests.rs"
        - "loom/src/units/throttle_claude.rs"
        - "loom/src/units/throttle_claude_tests.rs"
        - "loom/src/native_worker/machine/mod.rs"
        - "loom/src/native_worker/machine/turns.rs"
        - "loom/src/native_worker/machine/tests_throttle.rs"
        - "loom/src/native_worker/machine/tests_cancel.rs"
        - "loom/src/native_worker/machine/throttle_contract_tests.rs"
        - "loom/src/native_worker/acp/mod.rs"
        - "loom/src/native_worker/acp/answers.rs"
        - "loom/src/native_worker/acp/tests_throttle.rs"
        - "loom/src/native_worker/acp/test_support.rs"
        - "loom/src/native_worker/acp/throttle_contract_tests.rs"
      artifacts:
        - "loom/src/units/throttle.rs"
        - "loom/src/units/throttle_claude.rs"
      reachable:
        - symbol: "classify_text"
          from: "on_prompt_answer"
          description: "the agy reducer classifies a prompt error answer"
      consumer_deferred: "claude_rows is called by the daemon tick of stage dispatch, which runs beside this stage; integration-verify proves the call."
      wiring:
        - source: "loom/src/native_worker/machine/turns.rs"
          pattern: "classify_text("
          literal: true
          description: "the Codex reducer classifies an error notification and a failed turn"
      contracts:
        - id: codex-retried-throttle-keeps-the-unit-running
          file: "loom/src/native_worker/machine/throttle_contract_tests.rs"
          test: "native_worker::machine::throttle_contract_tests::codex_retried_throttle_keeps_the_unit_running"
          scenario: "test_support::active(); an error notification with threadId th-1, willRetry true and message \"Rate limit reached; retrying in 2s\": the actions are exactly one Persist(NativeEvent::Throttled { will_retry: true }) and the unit is not finished; a following completed turn tears down Succeeded"
          rejects: "a reducer that fails the unit on a retried throttle, or one that still drops the notification"
        - id: codex-retried-network-error-marks-nothing
          file: "loom/src/native_worker/machine/throttle_contract_tests.rs"
          test: "native_worker::machine::throttle_contract_tests::codex_retried_network_error_marks_nothing"
          scenario: "test_support::active(); an error notification with willRetry true and message \"stream disconnected; reconnecting 1/5\": no action and the unit keeps running; an error with willRetry false and message \"bad request\": no action; and, in the same test, the first notification again with the message \"Rate limit reached; retrying in 2s\" gives one Throttled mark, so the test fails on a reducer that drops every error notification"
          rejects: "a mark for every retried error, which would cut a provider's limit on a network reconnect"
        - id: codex-throttled-failed-turn-marks-before-teardown
          file: "loom/src/native_worker/machine/throttle_contract_tests.rs"
          test: "native_worker::machine::throttle_contract_tests::codex_throttled_failed_turn_marks_before_teardown"
          scenario: "a turn/completed with status failed and message \"You've hit your usage limit.\": Persist(Throttled { will_retry: false }) comes before Teardown and the teardown is (Failed, that message); with message \"provider failed\" there is no mark"
          rejects: "a mark after the teardown, no mark, or a changed failure reason"
        - id: agy-throttled-prompt-error-marks-before-teardown
          file: "loom/src/native_worker/acp/throttle_contract_tests.rs"
          test: "native_worker::acp::throttle_contract_tests::agy_throttled_prompt_error_marks_before_teardown"
          scenario: "test_support::running(); an error answer to TASK_PROMPT with code -32000 and message \"Resource has been exhausted: RESOURCE_EXHAUSTED\" gives Persist(Throttled { will_retry: false }) before the Teardown whose reason starts \"session/prompt failed: \"; code 429 with message \"boom\" gives a mark; code -32000 with \"boom\" gives none"
          rejects: "a reducer that ignores the code or the message, or marks after the end"
        - id: claude-reader-reads-appended-rows-once
          file: "loom/src/units/throttle_contract_tests.rs"
          test: "units::throttle_contract_tests::claude_reader_reads_appended_rows_once"
          scenario: "a transcript at a path proven_path accepts, holding one isApiErrorMessage row with error server_error and text \"API Error: 529 Overloaded\" and then half a row with no newline; claude_rows from offset 0 returns one signal whose time is the row's timestamp and an offset at the end of the complete row; after the half row is completed, a read from that offset returns one new signal and a further read none"
          rejects: "a reader that rereads from 0, consumes a torn line, or stamps a signal with the time of the read"
        - id: claude-reader-never-follows-an-unproven-or-linked-path
          file: "loom/src/units/throttle_contract_tests.rs"
          test: "units::throttle_contract_tests::claude_reader_never_follows_an_unproven_or_linked_path"
          scenario: "an agent id that does not match the path, a relative path, and a symlink at the proven name pointing to a file that holds a 529 row: each call returns Ok with no signal and the offset it was given"
          rejects: "opening a path the start row did not prove, or following a symlink"
        - id: claude-auth-network-and-ordinary-rows-are-no-signal
          file: "loom/src/units/throttle_contract_tests.rs"
          test: "units::throttle_contract_tests::claude_auth_network_and_ordinary_rows_are_no_signal"
          scenario: "rows with error authentication_failed, with text \"Can't reach the API server\", with text \"Connection lost mid-response\", and an assistant row without isApiErrorMessage whose text discusses \"rate limit\" and \"429\": no signal, offset at the end of the file"
          rejects: "classifying a login expiry, a network error or ordinary output as a throttle"
        - id: claude-reader-bounds-each-read
          file: "loom/src/units/throttle_contract_tests.rs"
          test: "units::throttle_contract_tests::claude_reader_bounds_each_read"
          scenario: "a 600 KiB line that is not JSON, then a 529 row: the first read returns no signal and offset MAX_CLAUDE_READ_BYTES; the second returns one signal"
          rejects: "an unbounded read, or a reader that stalls on a long line"

    - id: claude-units
      name: "Claude units: the session spawns what the queue names"
      summary: "Makes the spawn guard refuse, inside a daemon-run stage, any worker spawn that is not a unit the daemon admitted, with the exact values to spawn it with in the refusal. Adds the wait that tells the stage session which units are admitted, ties each started worker to its unit, and stops a session from ending its turn while admitted units are unspawned."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["queue-skeleton", "native-skeleton"]
      description: |
        Decisions CU1 to CU6 of common.md. Read doc/plans/briefs/native-units-and-admission/common.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        CONTRACTS BUILD AT THE BASE (rule 12 of common.md): every contract compiles in a checkout of this stage's base and fails there by assertion or by a stub's panic; it names nothing this stage adds and reads a new record field from the stored file. The guard contracts install the hooks by writing every row of loom::fs::permissions::constants::LOOM_HOOKS into a temporary directory with mode 0755 and name no HOOK_ constant: this stage deletes HOOK_UNIT_CLAIMS, and a frozen file that names it would stop the integration test target from compiling.

        WHAT CHANGES. (CU1) An admitted Claude entry is spawned with its agent type, model and effort, a description that starts with the unit id and a colon, and a prompt whose first line is the entry's prompt head, byte for byte. (CU2) loom-hooks/spawn-guard.sh sources a new file, loom-hooks/_unit_queue.sh, and calls it after the reviewer pin and before the brief handoff. The queue check applies only when the live-ancestor gate passed, the session type is stage, the stage file binds the stage to this session, and something exists at the stage's queue path. Explore, loom-logic-prober and loom-advisor pass, whoever spawns them; a lead engineer's spawns pass; the spawn of any other subagent is denied. Every spawn of the main agent beyond those three types is piped to loom hook unit-claim, which compares the call with the token the description names and claims it by a no-follow rename of admitted/<unit>.json to claimed/<unit>.json. On a mismatch, a missing token, an unreadable queue, a failure or a timeout the guard denies with exit 2 and names each admitted unit with the values to spawn it with (or names loom subagents watch --queue when the command itself failed). A refusal is always exit 2: exit 1 of a PreToolUse hook lets the call go ahead. Once the queue has drained (drained_at is set) and no review token is admitted, loom hook unit-claim passes a loom-code-reviewer spawn: re-reviews after the drain are the session's own, on the model and effort of the reviewer pin; before the drain the daemon queues every review. Every denial states the rule: only the stage's main agent, or a lead engineer it spawned, creates Claude subagents, and every writing worker is a unit of the queue; nothing in this stage gives a Claude worker a spawn. It never rewrites a call. Outside a daemon-run stage the guard behaves as at the stage base. The guard arm an earlier plan of the program leaves for held units (a sourced file _unit_claims.sh with the function loom_held_unit_spawn, called from spawn-guard.sh) is deleted with its registration and its tests, and its file name joins the list of retired hook assets: a held entry has no token, so the queue check refuses it by construction. (CU3) units::bind::bind_starts ties each start row of the stage's current session to the token whose prompt head is the first line of the prompt in the worker's transcript: the first row of type user, which up to nine attachment rows may precede (at most 256 KiB read through the proven path and a no-follow open); a claimed token with no start row of its agent type after 120 seconds goes back to admitted, and a start that arrives after that claims its token again and is bound. When a start cannot be bound (a prompt row that names no token, or none within the head limit) the token is never given back: after the 120 seconds the entry is started with an unbound worker; one token and one unbound start of an agent type are bound to each other; otherwise the entry ends when every unbound start row of its agent type has returned. The bind report lists unbound entries and the rows that could not be read, for the daemon's alert line and log. (CU4) A started entry whose start row belongs to a session that no longer holds the stage ended lost. A worker has returned on a handback or a validated stop record; it failed when that record's transcript ends on an API error, or when it left neither and its transcript has been silent past the bound. (CU5) loom subagents watch --queue takes no selector and exits 0 with admitted units to spawn, 7 when the queue is drained and 8 when an entry needs the session's decision (exhausted, undecided, held, refused a start for longer than the grace, or started with an ended worker whose processes are not proven stopped for longer than the grace) and nothing moves; an entry that waits behind such an entry does not move. It prints the lines the guard prints, from one formatter, and on every terminal event a line stray: <path> per changed path no unit owns. (CU6) The Stop hook gains one rule in a new module, placed after the dispute rule an earlier plan adds and before the children-quiet gate: while an admitted Claude entry is unclaimed the stop is blocked with those lines, at most three times per session, counted in the rule's own marker file whatever the heartbeat does; the fourth stop goes through.

        PUBLIC SURFACE (stubs merged by the skeleton stages; exact text in the stage's skeleton-surface brief): units::token::{claim, give_back, claimed_at, spawn_line, admitted_lines}; units::bind::{CLAIM_GRACE_SECS, MAX_HEAD_BYTES, Binding, ClaudeEnd, BindReport { bindings, give_backs, ended, unbound, unread_rows }, bind_starts, apply_report}; units::watch::{QueueAnswer, answer(queue, admitted, now)}; commands::hook::unit_claim::{ClaimVerdict, decide, envelope} with the envelope literals {"verdict":"allow","unit":"<id>"}, {"verdict":"pass"} and {"verdict":"deny","reason":"..."}; the watch outcomes Admitted, Drained and Decide with exits 0, 7 and 8; idle_stop's unit rule with MAX_UNIT_STOP_BLOCKS = 3; the shell function loom_unit_queue_check and the list LOOM_UNIT_QUEUE_EXEMPT_TYPES. Fixtures: a queue built with units::queue::update, tokens written with units::token::write, start rows with agent_id as the first key, and a worker transcript that opens with one row {"type":"attachment","attachment":{"type":"queued_command",...}} followed by a user row holding the prompt as a plain string. The contract file loom/tests/queue_watch_contracts.rs is a test target of its own, with no module line and no skeleton file; its fixture follows loom/tests/subagent_owned_wait/support.rs (the stage and session files, the LOOM_ variables cleared and set again, HOME and TMPDIR in the temporary root, the current directory the stage's worktree) and copies what it needs, since that file is another target's.

        ORDER. a-token-claim, b-guard-shell and g-worker-ends start together. d-unit-claim, e-watch-queue and f-stop-rule start in one message when a returns (they call claim and admitted_lines), with c-bind once g has returned too (it calls claim, claimed_at and g's two transcript readers). g writes one line of units/bind.rs, mod ends;, before c starts. b edits spawn-guard.sh and the four hand-installed hook subsets in one piece: between its two edits those four Rust tests fail, and b's brief says so.
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        INVARIANTS: inside a daemon-run stage a spawn by a subagent that is no lead engineer is refused, and no worker agent type lists a spawn tool; the unit rule of the Stop hook answers after the dispute rule of an earlier plan and before the children-quiet gate; a unit is claimed by exactly one spawn, decided by the rename; inside a daemon-run stage the guard denies every main-agent spawn that is not an admitted unit with its exact values, and denies on every failure; it passes a main-agent spawn unclaimed only when one of the four conditions fails, for the three read-only agent types, and for a loom-code-reviewer once the queue has drained; the check never ends the hook with exit 1, which would let the spawn go ahead; the guard never rewrites a call; unit ids are validated before they enter a path and no symlink is followed at the queue, a token or a transcript; a start binds only by the prompt head, the agent type and a start no earlier than the admission, never by order; a claimed token goes back after 120 seconds only when no start row of its type exists in the claim's window, and a start later than that claims the token again before a second spawn can; an entry that cannot be bound never stalls: it ends when every unbound start of its type has returned; a worker has returned only on a validated lifecycle record or a transcript handback, never on a stop row alone, and an end on an API error is a failure; a started entry always ends, by evidence or by silence past the bound; an entry behind an exhausted, undecided, held or refused one never counts as moving, so the watch reports the decision; the watch reports drained only after the unscoped review was queued and every review ended; the Stop rule blocks at most three times per session and never touches the idle-stop marker; nothing under loom/src/units imports crate::commands.

        INTEGRITY: the held-unit arm an earlier plan added is deleted here and its files are owned by b-guard-shell: loom-hooks/_unit_claims.sh and loom-hooks/tests/spawn-guard-held-unit.sh are deleted. Further expected events. Worker b deletes the tests that cover only the held-unit guard arm of the earlier plan and names them in its report; no other test is deleted. The hook lists of loom/tests/integration/hooks_spawn_guard.rs, loom/tests/spawn_guard_model_contracts.rs, loom/tests/reviewer_brief_guard_contracts.rs and loom/tests/spawn_compaction_contracts.rs gain two rows each because the guard sources one more file; spawn_guard_source_never_rewrites_a_call gains one row to cover it; the sourced-only list of fs/permissions/tests/hooks_tests.rs gains one entry. No assertion changes. Paste this paragraph into every reviewer prompt.

        SIZE: about 100 minutes with one review round (a about 22, then the widest of c, d, e, f about 27; b about 30 and g about 20 beside them; compile and seams 5, logic probe 10, review 15, fixes 10, gate 10). The claim, the guard and the binding are one trust decision over files that meet in one hook call; a second stage for any of them would add a stage lifecycle.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: a-token-claim
          owns: ["loom/src/units/token.rs", "loom/src/units/token_claim_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/claude-units/a-token-claim.md"
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "concurrency"}
          why: "of any number of concurrent callers for one unit exactly one may win the claim"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::token"
        - id: b-guard-shell
          owns: ["loom-hooks/_unit_queue.sh", "loom-hooks/spawn-guard.sh", "loom-hooks/tests/spawn-guard-unit-queue.sh", "loom-hooks/tests/run-all.sh", "loom/src/fs/permissions/constants.rs", "loom/src/fs/permissions/tests/hooks_tests.rs", "loom/tests/integration/hooks_spawn_guard.rs", "loom/tests/integration/hooks_spawn_guard_gate.rs", "loom/tests/spawn_guard_model_contracts.rs", "loom/tests/reviewer_brief_guard_contracts.rs", "loom/tests/spawn_compaction_contracts.rs", "loom-hooks/_unit_claims.sh", "loom-hooks/tests/spawn-guard-held-unit.sh", "loom/tests/agent_definitions_pins.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/claude-units/b-guard-shell.md"
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "security"}
          check:
            - "bash loom-hooks/tests/spawn-guard-unit-queue.sh"
            - "bash loom-hooks/tests/spawn-guard-reviewer-model.sh"
          why: "a guard that must fail closed inside a daemon-run stage and change nothing outside one, sourced under set -euo pipefail into a hook whose exit code decides a spawn"
        - id: g-worker-ends
          owns: ["loom/src/units/bind.rs", "loom/src/units/bind/ends.rs", "loom/src/units/bind/ends_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/claude-units/g-worker-ends.md"
          lane: "codex sol"
          facts: {settled: true, mechanical: false, risk: "cross-module"}
          why: "reads a file another program writes and whose shape changed once; a wrong end passes a failed unit or stalls the stage"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::bind::ends"
        - id: c-bind
          owns: ["loom/src/units/bind.rs", "loom/src/units/bind_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/claude-units/c-bind.md"
          after: ["a-token-claim", "g-worker-ends"]
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "concurrency"}
          why: "binds start rows to claimed tokens across daemon ticks; a wrong give-back spawns a unit twice"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::bind"
        - id: d-unit-claim
          owns: ["loom/src/commands/hook/unit_claim.rs", "loom/src/commands/hook/unit_claim_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/claude-units/d-unit-claim.md"
          after: ["a-token-claim"]
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "security"}
          why: "compares a model-written spawn call with the token and must fail closed inside a daemon-run stage"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::unit_claim"
        - id: e-watch-queue
          owns: ["loom/src/commands/subagents/wait/mod.rs", "loom/src/commands/subagents/wait/model.rs", "loom/src/commands/subagents/wait/output.rs", "loom/src/commands/subagents/wait/identity.rs", "loom/src/commands/subagents/wait/queue.rs", "loom/src/commands/subagents/wait/queue_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/claude-units/e-watch-queue.md"
          after: ["a-token-claim"]
          lane: "agy neon"
          facts: {settled: true, mechanical: false, risk: "cross-module"}
          why: "a third kind of wait beside two existing ones, over one lease file whose schema must not change"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::wait"
        - id: f-stop-rule
          owns: ["loom/src/commands/hook/idle_stop_units.rs", "loom/src/commands/hook/idle_stop_units_tests.rs", "loom/src/commands/hook/idle_stop.rs", "loom/src/units/watch.rs", "loom/src/units/watch_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/claude-units/f-stop-rule.md"
          after: ["a-token-claim"]
          lane: "agy neon"
          facts: {settled: true, mechanical: false, risk: "cross-module"}
          why: "the drain answer must match the review queuing of the daemon, and the unit branch must sit between two existing stop-rule branches"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::watch"
            - "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::idle_stop"
      before_stage:
        - command: "rg -qF 'pub struct ClaimToken' loom/src/units/token.rs"
          description: "the skeleton merged the claim token"
        - command: "rg -qF 'unit_claim' loom/src/commands/hook/mod.rs"
          description: "the skeleton registered the hook command"
      after_stage:
        - command: "rg -qF 'loom_unit_queue_check' loom-hooks/spawn-guard.sh"
          description: "the spawn guard calls the queue check"
        - command: "rg -qF \"_unit_claims.sh\" loom-hooks/spawn-guard.sh"
          exit_code: 1
          description: "the held-unit guard arm of the earlier plan is deleted"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::token"
          timeout_secs: 1200
          stdout_contains: ["two_concurrent_claims_take_one_token ... ok", "the_spawn_line_names_every_value ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::bind"
          timeout_secs: 1200
          stdout_contains: ["two_units_of_one_type_bind_by_prompt_head ... ok", "same_type_units_bind_by_prompt_head ... ok", "each_agent_type_binds_by_prompt_head ... ok", "an_unreadable_first_row_neither_stalls_nor_spawns_twice ... ok", "a_symlinked_transcript_binds_nothing ... ok", "a_replaced_session_loses_its_workers ... ok", "a_prompt_behind_forwarded_rows_is_found ... ok", "a_worker_that_ended_on_an_api_error_has_failed ... ok", "a_silent_worker_with_no_evidence_has_failed ... ok", "a_late_start_claims_the_token_given_back ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::unit_claim"
          timeout_secs: 1200
          stdout_contains: ["a_spawn_the_queue_does_not_name_is_denied ... ok", "concurrent_claims_admit_one_spawn ... ok", "a_symlinked_queue_denies ... ok", "a_stage_without_a_queue_passes ... ok", "a_reviewer_passes_once_the_queue_has_drained ... ok", "a_reviewer_the_queue_does_not_name_is_denied_before_the_drain ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::idle_stop"
          timeout_secs: 1200
          stdout_contains: ["admitted_units_block_a_stop_three_times ... ok", "the_block_ends_when_the_units_are_spawned ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::watch"
          timeout_secs: 1200
          stdout_contains: ["no_drain_before_the_unscoped_review ... ok", "an_admitted_token_is_offered_to_a_replacing_session ... ok", "a_dependent_does_not_hide_the_decision ... ok", "a_unit_that_cannot_start_asks_for_a_decision ... ok", "a_worker_whose_processes_are_not_proven_stopped_asks_for_a_decision ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::wait"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test queue_watch_contracts"
          timeout_secs: 1200
          stdout_contains: ["the_watch_command_reports_a_blocked_chain ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test subagent_owned_wait"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::permissions"
          timeout_secs: 1200
          stdout_contains: ["the_held_unit_arm_is_retired ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard"
          timeout_secs: 1800
          stdout_contains: ["spawn_guard_source_never_rewrites_a_call ... ok", "the_installed_guard_denies_an_unnamed_spawn ... ok", "two_guard_processes_claim_one_unit ... ok", "a_workers_spawn_is_refused_and_a_leads_passes ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --test spawn_guard_model_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test reviewer_brief_guard_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test spawn_compaction_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - "bash loom-hooks/tests/spawn-guard-unit-queue.sh"
        - "bash loom-hooks/tests/spawn-guard-reviewer-model.sh"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib assets::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test agent_definitions_pins"
          timeout_secs: 1200
          stdout_contains: ["worker_agent_types_have_no_spawn_tool ... ok"]
        - "test ! -e loom-hooks/_unit_claims.sh"
        - "test ! -e loom-hooks/tests/spawn-guard-held-unit.sh"
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "loom/src/units/token.rs"
        - "loom/src/units/token_claim_tests.rs"
        - "loom-hooks/_unit_queue.sh"
        - "loom-hooks/spawn-guard.sh"
        - "loom-hooks/tests/spawn-guard-unit-queue.sh"
        - "loom-hooks/tests/run-all.sh"
        - "loom/src/fs/permissions/constants.rs"
        - "loom/src/fs/permissions/tests/hooks_tests.rs"
        - "loom/tests/integration/hooks_spawn_guard.rs"
        - "loom/tests/integration/hooks_spawn_guard_gate.rs"
        - "loom/tests/spawn_guard_model_contracts.rs"
        - "loom/tests/reviewer_brief_guard_contracts.rs"
        - "loom/tests/spawn_compaction_contracts.rs"
        - "loom/src/units/bind.rs"
        - "loom/src/units/bind_tests.rs"
        - "loom/src/commands/hook/unit_claim.rs"
        - "loom/src/commands/hook/unit_claim_tests.rs"
        - "loom/src/commands/subagents/wait/mod.rs"
        - "loom/src/commands/subagents/wait/model.rs"
        - "loom/src/commands/subagents/wait/output.rs"
        - "loom/src/commands/subagents/wait/identity.rs"
        - "loom/src/commands/subagents/wait/queue.rs"
        - "loom/src/commands/subagents/wait/queue_tests.rs"
        - "loom/src/commands/hook/idle_stop_units.rs"
        - "loom/src/commands/hook/idle_stop_units_tests.rs"
        - "loom/src/commands/hook/idle_stop.rs"
        - "loom/src/commands/hook/unit_claim_contract_tests.rs"
        - "loom/src/units/bind_contract_tests.rs"
        - "loom/src/units/watch_contract_tests.rs"
        - "loom/src/commands/hook/idle_stop_units_contract_tests.rs"
        - "loom/tests/integration/hooks_spawn_guard_units_contract_tests.rs"
        - "loom/tests/queue_watch_contracts.rs"
        - "loom-hooks/_unit_claims.sh"
        - "loom-hooks/tests/spawn-guard-held-unit.sh"
        - "loom/src/units/watch.rs"
        - "loom/src/units/watch_tests.rs"
        - "loom/src/units/bind/ends.rs"
        - "loom/src/units/bind/ends_tests.rs"
        - "loom/tests/agent_definitions_pins.rs"
      artifacts:
        - "loom-hooks/_unit_queue.sh"
        - "loom-hooks/tests/spawn-guard-unit-queue.sh"
        - "loom/src/units/bind.rs"
        - "loom/src/units/bind/ends.rs"
        - "loom/src/units/token.rs"
        - "loom/src/units/watch.rs"
        - "loom/src/commands/hook/unit_claim.rs"
        - "loom/src/commands/hook/idle_stop_units.rs"
        - "loom/src/commands/subagents/wait/queue.rs"
      reachable:
        - symbol: "unit_claim"
          from: "dispatch_hook"
          description: "loom hook unit-claim reaches its entry function"
        - symbol: "claim"
          from: "unit_claim"
          description: "the hook command claims a token by rename"
        - symbol: "unit_stop_reason"
          from: "block_line"
          description: "the Stop hook takes the unit rule"
      wiring:
        - source: "loom-hooks/spawn-guard.sh"
          pattern: "loom_unit_queue_check \"$INPUT_JSON\""
          literal: true
          description: "the spawn guard calls the queue check"
        - source: "loom-hooks/_unit_queue.sh"
          pattern: "hook unit-claim"
          literal: true
          description: "the queue check asks the Rust command for the verdict"
        - source: "loom/src/fs/permissions/constants.rs"
          pattern: "(\"_unit_queue.sh\", HOOK_UNIT_QUEUE)"
          literal: true
          description: "the new hook file is embedded and installed"
      contracts:
        - id: a-spawn-the-queue-does-not-name-is-denied
          file: "loom/src/commands/hook/unit_claim_contract_tests.rs"
          test: "commands::hook::unit_claim_contract_tests::a_spawn_the_queue_does_not_name_is_denied"
          scenario: "a queue file for the stage and a token for unit w1 written with units::token::write; decide(work_dir, stage_id, payload) with a main-agent Agent payload whose description is \"w9: x\": the verdict is Deny, its text holds the spawn line of w1 and the sentence \"Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents\", and w1 is still under admitted/"
          rejects: "a guard that lets an unnamed spawn through, or a denial that names neither the units to spawn nor the rule"
        - id: concurrent-claims-admit-one-spawn
          file: "loom/src/commands/hook/unit_claim_contract_tests.rs"
          test: "commands::hook::unit_claim_contract_tests::concurrent_claims_admit_one_spawn"
          scenario: "one admitted token for w1; eight threads behind a barrier call decide with the matching call for w1: exactly one verdict is Allow and seven are Deny"
          rejects: "a claim that compares first and renames after, so two spawns take one unit"
        - id: a-symlinked-queue-denies
          file: "loom/src/commands/hook/unit_claim_contract_tests.rs"
          test: "commands::hook::unit_claim_contract_tests::a_symlinked_queue_denies"
          scenario: "the stage's queue.json is a symlink to a valid queue file elsewhere; decide with any writer spawn returns Deny, never Pass"
          rejects: "a read that fails open when the queue path is not a regular file"
        - id: a-stage-without-a-queue-passes
          file: "loom/src/commands/hook/unit_claim_contract_tests.rs"
          test: "commands::hook::unit_claim_contract_tests::a_stage_without_a_queue_passes"
          scenario: "no file and no directory at the stage's queue path; decide returns Pass for a typed writer spawn"
          rejects: "a guard that changes a stage the daemon does not schedule"
        - id: same-type-units-bind-by-prompt-head
          file: "loom/src/units/bind_contract_tests.rs"
          test: "units::bind_contract_tests::same_type_units_bind_by_prompt_head"
          scenario: "two claimed tokens u1 and u2 of agent type loom-software-developer; start rows a1 and a2 of the current session whose transcripts each open with one attachment row of type queued_command, followed by a user row whose prompt begins with the prompt head of u2 and of u1; bind_starts returns the bindings u2 to a1 and u1 to a2"
          rejects: "binding in start order or by agent type"
        - id: each-agent-type-binds-by-prompt-head
          file: "loom/src/units/bind_contract_tests.rs"
          test: "units::bind_contract_tests::each_agent_type_binds_by_prompt_head"
          scenario: "for each agent type the queue can name (loom-software-developer, loom-software-engineer, loom-senior-software-engineer, loom-lead-engineer, and loom-code-reviewer with a review token): one claimed token of that type and one start row of that type in the current session whose transcript opens with one attachment row of type queued_command, followed by a user row holding a prompt that begins with the token's prompt head; bind_starts returns the binding of that unit to that agent id"
          rejects: "a reader of the transcript's first row, which is often no prompt, or a match that works for one agent type and fails for another"
        - id: an-unreadable-first-row-neither-stalls-nor-spawns-twice
          file: "loom/src/units/bind_contract_tests.rs"
          test: "units::bind_contract_tests::an_unreadable_first_row_neither_stalls_nor_spawns_twice"
          scenario: "two claimed tokens of one agent type and two start rows of that type in the claim's window whose first user rows name no token; a bind_starts call 121 seconds after the claims: neither token is back under admitted/, both entries are reported unbound and unread_rows lists both rows; after apply_report and both workers handing back, a further call reports both entries ended Returned"
          rejects: "a give-back that lets the session spawn the unit a second time, or an entry that never ends and stalls the stage"
        - id: a-symlinked-transcript-binds-nothing
          file: "loom/src/units/bind_contract_tests.rs"
          test: "units::bind_contract_tests::a_symlinked_transcript_binds_nothing"
          scenario: "a claimed token u1 and a start row whose proven transcript path is a symlink to a transcript whose user row begins with u1's prompt head: no binding, and after the grace the entry is unbound and its token is not back under admitted/"
          rejects: "a head reader that follows a symlink"
        - id: a-replaced-session-loses-its-workers
          file: "loom/src/units/bind_contract_tests.rs"
          test: "units::bind_contract_tests::a_replaced_session_loses_its_workers"
          scenario: "an entry in state started with worker a1 whose start row carries another loom session id than the one passed to bind_starts: ended holds (u1, Lost)"
          rejects: "waiting without end on the worker of a session that no longer holds the stage"
        - id: no-drain-before-the-unscoped-review
          file: "loom/src/units/watch_contract_tests.rs"
          test: "units::watch_contract_tests::no_drain_before_the_unscoped_review"
          scenario: "a queue in which every writer entry is passed and unscoped_review_queued is false, with no admitted token: units::watch::answer returns None; with the flag set it returns Drained, so the test fails on a stub"
          rejects: "a drain reported before the review the gate needs was queued"
        - id: the-watch-command-reports-a-blocked-chain
          file: "loom/tests/queue_watch_contracts.rs"
          test: "the_watch_command_reports_a_blocked_chain"
          scenario: "the built binary runs subagents watch --queue --timeout 20 --json from a temporary git repository that the stage file and the session file name, over a queue file with writers w1, w2 after w1 and w3 after w2 and no admitted token: with w1 exhausted, with w1 undecided and with w1 held it exits 8 and the units of its last event are one line that names w1; with w1 exhausted beside an independent w4 in state started and --timeout 1 it exits 2 with the outcome timed_out, and once w4 is ended and passed it exits 8 naming w1"
          rejects: "a watch command that never asks the queue's answer, prints it and exits 0, or waits to its timeout behind a unit that can never start"
        - id: admitted-units-block-a-stop-three-times
          file: "loom/src/commands/hook/idle_stop_units_contract_tests.rs"
          test: "commands::hook::idle_stop_units_contract_tests::admitted_units_block_a_stop_three_times"
          scenario: "one admitted, unclaimed token and a stage owned by the session; the unit rule is asked four times with the heartbeat timestamp moved between the calls: calls one to three return the block text holding the unit's spawn line, the fourth returns None"
          rejects: "a block that re-arms on every heartbeat with no bound, or no block at all"
        - id: the-installed-guard-denies-an-unnamed-spawn
          file: "loom/tests/integration/hooks_spawn_guard_units_contract_tests.rs"
          test: "hooks_spawn_guard_units_contract_tests::the_installed_guard_denies_an_unnamed_spawn"
          scenario: "spawn-guard.sh installed with its sourced files and run with the built loom binary, a passed gate, session type stage, a stage file bound to the session, a queue and a token for w1, and a main-agent payload whose description names w9: exit code 2 and stderr holds w1's spawn line; the test skips when the process tree is not visible"
          rejects: "a broken envelope seam between the shell and the Rust command"
        - id: two-guard-processes-claim-one-unit
          file: "loom/tests/integration/hooks_spawn_guard_units_contract_tests.rs"
          test: "hooks_spawn_guard_units_contract_tests::two_guard_processes_claim_one_unit"
          scenario: "the same fixture; two hook processes started at once with the matching call for w1: exactly one exits 0"
          rejects: "a double spawn through the installed hook"
        - id: an-admitted-token-is-offered-to-a-replacing-session
          file: "loom/src/units/watch_contract_tests.rs"
          test: "units::watch_contract_tests::an_admitted_token_is_offered_to_a_replacing_session"
          scenario: "a token written with units::token::write for unit w1 of a stage, and the admitted lines read back with token::admitted_lines: units::watch::answer over the stage's queue and those lines is Admitted with w1's spawn line, whatever session asks, since neither the token nor the answer holds a session id; token::claim of w1 then succeeds exactly once"
          rejects: "a token or a watch tied to the session that was current at admission, which would strand admitted units when a silent session is replaced"
        - id: a-workers-spawn-is-refused-and-a-leads-passes
          file: "loom/tests/integration/hooks_spawn_guard_units_contract_tests.rs"
          test: "hooks_spawn_guard_units_contract_tests::a_workers_spawn_is_refused_and_a_leads_passes"
          scenario: "spawn-guard.sh installed with its sourced files and run with the built loom binary in a stage that has a queue file: a payload that carries the agent type of a developer, engineer, senior engineer or reviewer subagent as its caller exits 2 and stderr holds the sentence that only the stage's main agent, or a lead engineer it spawned, creates Claude subagents; a payload with no agent type whose transcript path is a subagent's exits 2 with the same sentence; the same worker payload that asks for Explore exits 0; the payload with the lead engineer as its caller exits 0 with no claim asked for; with no queue file the worker's payload exits as at the stage base"
          rejects: "a guard that lets any subagent spawn inside a daemon-run stage, or one that refuses a lead engineer its own team"

    - id: native-lane
      name: "Native lane: the daemon admits, the lane's own queue goes"
      summary: "Lets the daemon admit a Codex or agy unit itself, deletes the native lane's own waiting queue, and turns loom subagents start into the stage session's request for a fix worker."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["queue-skeleton", "native-skeleton"]
      description: |
        Decisions NL1 to NL4 of common.md. Read doc/plans/briefs/native-units-and-admission/common.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        CONTRACTS BUILD AT THE BASE (rule 12 of common.md): every contract compiles in a checkout of this stage's base and fails there by assertion or by a stub's panic; it names nothing this stage adds and reads a new record field from the stored file. A fixture that admits a unit holds crate::user_config::redirect_user_config over a temp directory.

        WHAT CHANGES. (NL1) native_worker::admission::admit_unit(work_dir, stage, &UnitStart) -> Result<AdmissionOutcome, String> in a new file, loom/src/native_worker/admission_unit.rs: the checks of admit_start that do not assume a session asked (ids, model and effort against the provider's lists, the stage's licence, no unverified record, no other request running under the unit id); it takes the brief as bytes, computes the digest and creates the invocation through store::create_invocation; the caller holds the stage admission lock and has reloaded the stage as executing. (NL2) check_unit_provider is narrowed: a unit id may be admitted on another provider once every earlier invocation under it is Terminal and not Held. (NL3; the fixed cap of six is already gone from the tree) Deleted: MAX_QUEUED_PER_STAGE, MAX_PREDECESSORS, admit_start and StartRequest, admission_chain.rs, runner_chain.rs with the queued settlement at daemon stop, Phase::Queued, NativeEvent::{Queued, Dequeued}, Predecessor, NativeUnitState.after, create_queued_invocation, the chained-journal branch of supervisor/claim.rs, every reader of those outside their definitions, the refusal an earlier plan of the program adds for held units (native_worker::admission::refuse_held_unit, called from admit_start; a held entry is never placed, so nothing admits it), and the tests that pin them. The worker-control arm that earlier plan adds for loom stage units amend stays untouched. No count of native workers per stage remains in the lane; whether a unit starts is the unit queue's decision. (NL4) loom subagents start becomes the stage session's request for a fix unit: --unit-id <id> --brief <path>, optional --mechanical and repeatable --check <command> (at most 8, each at most 1024 bytes); --provider, --model, --effort and --after go with their payload fields and the relay guard's grammar for them. The Start arm of inbox_drain/worker_control.rs keeps its owner check, its executing check and the stage admission lock and calls units::request::request_unit, whose body is stage dispatch's. fix_lane.rs is deleted: a fix unit runs on Claude by construction. A stage without units has no native lane: no session starts a native unit and no queue exists; its work goes to Claude workers. loom subagents status and result print a unit's children and each native provider's subagent state; the two lines' exact text is pinned in the skeleton-surface brief of stage native-subagents, and the skeleton writes them; c1 adds only their tests.

        PUBLIC SURFACE (stubs merged by the skeleton stages; exact text in the stage's skeleton-surface brief): UnitStart { unit_id, provider, model, effort, brief: Vec<u8>, shown_brief_path: PathBuf, owner_session_id: String }; admit_unit; read_worktree_brief(work_dir, stage, brief_path, brief_sha256) -> Result<(PathBuf, Vec<u8>), String> (real in the skeleton: the existing body, moved); units::request::{FixRequest { unit_id, brief_path, brief_sha256, mechanical, check }, MAX_FIX_CHECKS, MAX_FIX_CHECK_BYTES, check_refusal, request_unit}; units::queue::is_unit_id; the relay payload Start { unit_id, brief_path, brief_sha256, mechanical, check } with unknown fields refused. The manifest keeps owner_session_id: admission writes the stage session in force.

        ORDER. The contract module lines and the empty contract files are the skeleton's. Wave 1, one message: u1-admit-unit, c1-cli-request, g2-guard-and-arm, r1-queue-readers. c1 and g2 compile only together (c1 reshapes the payload, g2 rewrites its one consumer), so neither carries a check of its own and the main agent compiles when both have returned; u1 and r1 compile alone. Wave 2: d1-admission-delete, when wave 1 has returned. Wave 3: m1-queue-delete, when d1 has returned. d1 and m1 cannot be cut into halves that each compile with the other untouched: the admission files name Phase::Queued and Predecessor, which m1 deletes.
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        INVARIANTS: admission writes nothing on a refusal; a unit id has at most one invocation that is not released, across providers; a repeated identical admit_unit returns the existing invocation; admit_unit never reads a path for the brief, and read_worktree_brief keeps its containment under the canonical worktree, its no-follow open, its byte bound and its digest comparison; the Start arm refuses before request_unit on a foreign session, a stage that is not executing or a lock it cannot take; the relay guard pins the exact spelling of the new flags and rewrites nothing; no reader for a journal that holds a queued event is added.

        INTEGRITY: loom/src/native_worker/admission_held_tests.rs, the test file of the held-unit refusal an earlier plan added, is deleted with the function by d1-admission-delete. loom-hooks/tests/loom-relay-kinds.sh builds its start command with the new flags (g2-guard-and-arm); the kinds it expects do not change. Further expected events. Deleted whole: runner_chain_tests.rs, chain_contract_tests.rs (a contract file), fix_lane_tests.rs, native_cli_fix_lane_contract_tests.rs (a contract file), loom/tests/queued_native_wait_contracts.rs (a contract file). Contract files edited: loom/src/unit_claims/contract_tests.rs (a contract file of an earlier plan: d1-admission-delete deletes the one test of the deleted refusal, held_native_unit_refused_released_admitted, with its helper and import, and changes no other test; a_held_entry_is_not_placed of stage dispatch replaces it), ingress_contract_tests.rs (the seventh-worker, start and brief tests ported to admit_unit and read_worktree_brief), provider_contract_tests.rs (the chained half and the Queued event removed), control_subagents/provider_contract_tests.rs (rewritten to the new spelling), wait/native_contract_tests.rs (one field line). Named tests are lost in admission_tests.rs, runner_repair_tests.rs, runner_tests.rs, native_cli_view_tests.rs, index_tests.rs, claim_tests.rs, store_tests.rs, model_tests.rs, tokens_jobs_tests.rs, wait/native_tests.rs, worker_control_tests.rs, native_cli_tests.rs, native_cli_parse_tests.rs, payload_tests.rs, subagents_dispatch_e2e.rs, native_start.rs (its inline model-resolution tests), control_subagents/tests.rs and loom-hooks/tests/loom-control-subagents.sh; each brief lists them. Paste this paragraph into every reviewer prompt.

        SIZE: about 120 minutes with one review round, above the 90-minute target: three waves (30, 25 and 15 minutes), compile 5, logic probe 10, review 15, fixes 10, gate 10. The waves are one deletion whose definitions can only go after their last reader; a second stage for the definitions would wait for this one's whole life. No worker passes about 30 minutes. Lines outside tests: about 245 added and about 1040 deleted.

        LEFT FOR THE DOCTRINE STAGE: every sentence, signal constant, golden fixture and README line that names loom subagents start --provider, --model, --effort or --after, "at most 6 running workers", "up to 6 workers at once", "32 queued", the fix-lane refusal text and "admitted as <invocation id>". The pin tests that assert that text stay green and stale until the doctrine stage; none checks doctrine commands against the CLI.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: u1-admit-unit
          owns: ["loom/src/native_worker/admission_unit.rs", "loom/src/native_worker/admission_unit_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-lane/u1-admit-unit.md"
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "security"}
          why: "writes the daemon admission refusals that keep a bad or unlicensed unit from being written"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::admission"
        - id: c1-cli-request
          owns: ["loom/src/commands/subagents/native_start.rs", "loom/src/commands/subagents/native_args.rs", "loom/src/commands/subagents/mod.rs", "loom/src/commands/subagents/fix_lane.rs", "loom/src/commands/subagents/fix_lane_tests.rs", "loom/src/commands/subagents/native_cli_fix_lane_contract_tests.rs", "loom/src/commands/subagents/native_cli_tests.rs", "loom/src/commands/subagents/native_cli_parse_tests.rs", "loom/src/commands/subagents/native_cli_view_tests.rs", "loom/src/commands/subagents/native_view.rs", "loom/src/relay/payload.rs", "loom/src/relay/payload_tests.rs", "loom/tests/integration/subagents_dispatch_e2e.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-lane/c1-cli-request.md"
          lane: "codex sol"
          facts: {settled: true, mechanical: false, risk: "security"}
          why: "the relay payload of a session must be refused on a bad unit id or check"
        - id: g2-guard-and-arm
          owns: ["loom/src/hooks/guard/relay/control_subagents/grammar.rs", "loom/src/hooks/guard/relay/control_subagents/mod.rs", "loom/src/hooks/guard/relay/control_subagents/tests.rs", "loom/src/hooks/guard/relay/control_subagents/provider_contract_tests.rs", "loom-hooks/tests/loom-control-subagents.sh", "loom/src/orchestrator/core/inbox_drain/worker_control.rs", "loom/src/orchestrator/core/inbox_drain/worker_control_tests.rs", "loom-hooks/tests/loom-relay-kinds.sh"]
          brief: "doc/plans/briefs/native-units-and-admission/native-lane/g2-guard-and-arm.md"
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "security"}
          why: "rewrites the guard grammar that decides which start spelling is pinned to the trusted binary"
        - id: r1-queue-readers
          owns: ["loom/src/native_worker/runner_recover.rs", "loom/src/native_worker/runner_repair.rs", "loom/src/native_worker/runner_repair_tests.rs", "loom/src/native_worker/runner_tests.rs", "loom/src/native_worker/store_tests.rs", "loom/src/native_worker/model_tests.rs", "loom/src/native_worker/index_tests.rs", "loom/src/native_worker/supervisor/claim_tests.rs", "loom/src/orchestrator/signals/format/codex_native.rs", "loom/src/commands/status/ui/tui/ledger/tokens_jobs.rs", "loom/src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs", "loom/src/commands/subagents/wait/native.rs", "loom/src/commands/subagents/wait/native_tests.rs", "loom/tests/queued_native_wait_contracts.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-lane/r1-queue-readers.md"
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::runner"
        - id: d1-admission-delete
          owns: ["loom/src/native_worker/admission.rs", "loom/src/native_worker/admission_chain.rs", "loom/src/native_worker/admission_control.rs", "loom/src/native_worker/admission_tests.rs", "loom/src/native_worker/ingress_contract_tests.rs", "loom/src/native_worker/provider_contract_tests.rs", "loom/src/native_worker/chain_contract_tests.rs", "loom/src/native_worker/mod.rs", "loom/src/native_worker/admission_held_tests.rs", "loom/src/unit_claims/contract_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-lane/d1-admission-delete.md"
          after: ["u1-admit-unit", "c1-cli-request", "g2-guard-and-arm", "r1-queue-readers"]
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::unit_admission_contract_tests"
            - "cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay::control_subagents"
        - id: m1-queue-delete
          owns: ["loom/src/native_worker/ids.rs", "loom/src/native_worker/model.rs", "loom/src/native_worker/store.rs", "loom/src/native_worker/index_fold.rs", "loom/src/native_worker/runner.rs", "loom/src/native_worker/runner_chain.rs", "loom/src/native_worker/runner_chain_tests.rs", "loom/src/native_worker/supervisor/claim.rs", "loom/src/commands/subagents/wait/native_contract_tests.rs", "loom/src/native_worker/index_jobs.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-lane/m1-queue-delete.md"
          after: ["d1-admission-delete"]
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::store"
            - "! rg -n \"MAX_QUEUED_PER_STAGE|MAX_PREDECESSORS\" loom/src"
      before_stage:
        - command: "rg -qF 'pub fn admit_unit' loom/src/native_worker/admission_unit.rs"
          description: "the skeleton merged the admission stub this stage fills"
        - command: "rg -qF 'pub fn request_unit' loom/src/units/request.rs"
          description: "the skeleton merged the fix-request stub the Start arm calls"
      after_stage:
        - command: "test ! -e loom/src/native_worker/runner_chain.rs"
          description: "the native lane's own queue is deleted"
        - command: "rg -qF 'refuse_held_unit' loom/src"
          exit_code: 1
          description: "the held-unit refusal of the native lane is deleted"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::admission"
          timeout_secs: 1200
          stdout_contains: ["a_unit_failed_and_released_on_codex_is_admitted_on_agy ... ok", "a_brief_from_outside_the_worktree_is_admitted ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::unit_admission_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["admit_unit_takes_a_brief_from_outside_the_worktree ... ok", "a_unit_failed_and_released_on_codex_is_admitted_on_agy ... ok", "a_unit_held_on_another_provider_is_refused ... ok", "admit_unit_refuses_ids_models_licence_and_unverified ... ok", "seven_units_of_one_stage_are_admitted ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::relay::control_subagents"
          timeout_secs: 1200
          stdout_contains: ["guard_pins_a_fix_request_and_refuses_native_flags ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain::worker_control"
          timeout_secs: 1200
          stdout_contains: ["a_start_for_a_stage_that_left_execution_is_refused ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents"
          timeout_secs: 1200
          stdout_contains: ["start_payload_carries_mechanical_and_checks ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib relay::payload"
          timeout_secs: 1200
          stdout_contains: ["a_fix_request_with_a_provider_is_refused ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::runner"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::store"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::index"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::supervisor::claim"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::ledger"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format::codex_native"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration subagents_dispatch_e2e"
          timeout_secs: 1800
          stdout_contains: ["start_emits_a_fix_request ... ok"]
        - "bash loom-hooks/tests/loom-control-subagents.sh"
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - "! rg -n \"MAX_ACTIVE_PER_STAGE|MAX_QUEUED_PER_STAGE|MAX_PREDECESSORS\" loom/src"
        - "test ! -e loom/src/native_worker/admission_held_tests.rs"
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "loom/src/native_worker/admission_unit.rs"
        - "loom/src/native_worker/admission_unit_tests.rs"
        - "loom/src/commands/subagents/native_start.rs"
        - "loom/src/commands/subagents/native_args.rs"
        - "loom/src/commands/subagents/mod.rs"
        - "loom/src/commands/subagents/fix_lane.rs"
        - "loom/src/commands/subagents/fix_lane_tests.rs"
        - "loom/src/commands/subagents/native_cli_fix_lane_contract_tests.rs"
        - "loom/src/commands/subagents/native_cli_tests.rs"
        - "loom/src/commands/subagents/native_cli_parse_tests.rs"
        - "loom/src/commands/subagents/native_cli_view_tests.rs"
        - "loom/src/commands/subagents/native_view.rs"
        - "loom/src/relay/payload.rs"
        - "loom/src/relay/payload_tests.rs"
        - "loom/tests/integration/subagents_dispatch_e2e.rs"
        - "loom/src/hooks/guard/relay/control_subagents/grammar.rs"
        - "loom/src/hooks/guard/relay/control_subagents/mod.rs"
        - "loom/src/hooks/guard/relay/control_subagents/tests.rs"
        - "loom/src/hooks/guard/relay/control_subagents/provider_contract_tests.rs"
        - "loom-hooks/tests/loom-control-subagents.sh"
        - "loom/src/orchestrator/core/inbox_drain/worker_control.rs"
        - "loom/src/orchestrator/core/inbox_drain/worker_control_tests.rs"
        - "loom/src/native_worker/runner_recover.rs"
        - "loom/src/native_worker/runner_repair.rs"
        - "loom/src/native_worker/runner_repair_tests.rs"
        - "loom/src/native_worker/runner_tests.rs"
        - "loom/src/native_worker/store_tests.rs"
        - "loom/src/native_worker/model_tests.rs"
        - "loom/src/native_worker/index_tests.rs"
        - "loom/src/native_worker/supervisor/claim_tests.rs"
        - "loom/src/orchestrator/signals/format/codex_native.rs"
        - "loom/src/commands/status/ui/tui/ledger/tokens_jobs.rs"
        - "loom/src/commands/status/ui/tui/ledger/tokens_jobs_tests.rs"
        - "loom/src/commands/subagents/wait/native.rs"
        - "loom/src/commands/subagents/wait/native_tests.rs"
        - "loom/tests/queued_native_wait_contracts.rs"
        - "loom/src/native_worker/admission.rs"
        - "loom/src/native_worker/admission_chain.rs"
        - "loom/src/native_worker/admission_control.rs"
        - "loom/src/native_worker/admission_tests.rs"
        - "loom/src/native_worker/ingress_contract_tests.rs"
        - "loom/src/native_worker/provider_contract_tests.rs"
        - "loom/src/native_worker/chain_contract_tests.rs"
        - "loom/src/native_worker/mod.rs"
        - "loom/src/native_worker/ids.rs"
        - "loom/src/native_worker/model.rs"
        - "loom/src/native_worker/store.rs"
        - "loom/src/native_worker/index_fold.rs"
        - "loom/src/native_worker/runner.rs"
        - "loom/src/native_worker/runner_chain.rs"
        - "loom/src/native_worker/runner_chain_tests.rs"
        - "loom/src/native_worker/supervisor/claim.rs"
        - "loom/src/commands/subagents/wait/native_contract_tests.rs"
        - "loom/src/native_worker/index_jobs.rs"
        - "loom/src/native_worker/unit_admission_contract_tests.rs"
        - "loom/src/hooks/guard/relay/control_subagents/fix_request_contract_tests.rs"
        - "loom/src/native_worker/admission_held_tests.rs"
        - "loom/src/unit_claims/contract_tests.rs"
        - "loom-hooks/tests/loom-relay-kinds.sh"
      artifacts:
        - "loom/src/native_worker/admission_unit.rs"
      reachable:
        - symbol: "request_unit"
          from: "apply_worker_control"
          description: "a relayed loom subagents start reaches the fix request"
      consumer_deferred: "admit_unit is called by the daemon tick of stage dispatch, which runs beside this stage; integration-verify proves the call."
      wiring:
        - source: "loom/src/orchestrator/core/inbox_drain/worker_control.rs"
          pattern: "request_unit("
          literal: true
          description: "the Start arm calls the fix request"
      contracts:
        - id: admit-unit-takes-a-brief-from-outside-the-worktree
          file: "loom/src/native_worker/unit_admission_contract_tests.rs"
          test: "native_worker::unit_admission_contract_tests::admit_unit_takes_a_brief_from_outside_the_worktree"
          scenario: "an executing stage that licenses codex, a worktree fixture, and a UnitStart whose brief bytes exist in no file of the worktree and whose shown_brief_path is a path under it: admit_unit returns Admitted, the record's brief.md holds the bytes and the manifest's brief_path is the shown path"
          rejects: "an admission that still reads the brief from a path or requires it inside the worktree"
        - id: a-unit-failed-and-released-on-codex-is-admitted-on-agy
          file: "loom/src/native_worker/unit_admission_contract_tests.rs"
          test: "native_worker::unit_admission_contract_tests::a_unit_failed_and_released_on_codex_is_admitted_on_agy"
          scenario: "a stage that licenses codex and agy; admit unit u1 on Codex, append Terminal Failed and OwnershipReleased to its journal, then admit_unit for u1 on agy with model gemini-helium and effort high: Admitted with a new invocation id"
          rejects: "the unnarrowed check_unit_provider, which ties a unit id to its first provider for good"
        - id: a-unit-held-on-another-provider-is-refused
          file: "loom/src/native_worker/unit_admission_contract_tests.rs"
          test: "native_worker::unit_admission_contract_tests::a_unit_held_on_another_provider_is_refused"
          scenario: "a Codex record for u1 that is Terminal with ownership Held; admit_unit for u1 on agy is refused and no record is added"
          rejects: "a narrowing that tests the phase only and admits a second invocation while the first still holds the worktree"
        - id: admit-unit-refuses-ids-models-licence-and-unverified
          file: "loom/src/native_worker/unit_admission_contract_tests.rs"
          test: "native_worker::unit_admission_contract_tests::admit_unit_refuses_ids_models_licence_and_unverified"
          scenario: "four requests on an executing stage: unit id \"a/b\"; a Codex model on provider agy; provider codex on a stage that licenses claude only; any unit on a stage that holds an unverified record: each is refused and nothing is written under the stage's native-workers directory"
          rejects: "a port that dropped one of the checks admit_start made"
        - id: seven-units-of-one-stage-are-admitted
          file: "loom/src/native_worker/unit_admission_contract_tests.rs"
          test: "native_worker::unit_admission_contract_tests::seven_units_of_one_stage_are_admitted"
          scenario: "seven distinct unit ids admitted on Codex in one executing stage, none ended: every call returns Admitted"
          rejects: "a count of native workers per stage in the lane"
        - id: guard-pins-a-fix-request-and-refuses-native-flags
          file: "loom/src/hooks/guard/relay/control_subagents/fix_request_contract_tests.rs"
          test: "hooks::guard::relay::control_subagents::fix_request_contract_tests::guard_pins_a_fix_request_and_refuses_native_flags"
          scenario: "the relay guard grammar given \"loom subagents start --unit-id u1 --brief /w/b.md --mechanical --check 'make test'\" pins the call; the same call with each of --provider codex, --model x, --effort high, --after codex:u0, and a call with nine --check flags, is refused"
          rejects: "a grammar that still accepts the removed flags, or a bare-flag parse that swallows the next value"

    - id: dispatch
      name: "Dispatch: the daemon tick that schedules every unit"
      summary: "Builds the daemon tick that fills a stage's unit queue before its session starts and then runs it: every ready unit is placed and started, a unit's check runs when its worker returns, a failed attempt climbs one rung on its own provider, a review is queued per unit, and a unit that is queued and not yet started keeps the gate from starting. Stages at once becomes a setting, and waits and shifts are recorded."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["queue-skeleton", "native-skeleton"]
      description: |
        Decisions DP1 to DP12 of common.md, read with AD1 to AD4, TH3, TH6, CU2, CU3, CU6, NL1, NL4 and NS5. Read doc/plans/briefs/native-units-and-admission/common.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        THE RULE THAT BINDS THIS STAGE (operator, 2026-12-20). Every ready unit starts. With no ceiling set and no signal, a stage of twelve units with no after has twelve entries admitted on its first tick. An entry waits only behind after, a hold, a working limit after a throttle, the retry hold of an attempt a throttle ended (60 seconds before its first retry, 120 before the second), a ceiling the user set, an unavailable lane, a native start that is refused, or the confirmation of an unconfirmed check. Nothing else in this stage batches, caps or delays.

        CONTRACTS BUILD AT THE BASE (rule 12 of common.md): every contract compiles in a checkout of this stage's base and fails there by assertion or by a stub's panic; it names nothing this stage adds and reads a new record field from the stored file. The test double FakePorts is worker w3's and does not exist at the base: tick_contract_tests.rs holds its own private implementation of super::ports::UnitPorts and names nothing of fake_ports.rs. No contract writes a NativeUnitState literal: it builds one with native_worker::index::fold.

        WHAT CHANGES. (DP1) Before a stage's session is launched, after the claim check an earlier plan runs in the pre-spawn gates, fill_queue writes the stage's queue from the stage's effective units (unit_claims::effective_units: the units of the stage record with every loom stage units amend applied, their owns mapped from the stage's working directory to the repository root): one implement entry per unit at its lane, a lead entry for a unit whose risk is open-design; a second fill of the same stage attempt changes nothing; reset, retry and a new worktree drop the queue (units::queue::discard, merged by the skeleton); loom run --manual fills none. (DP2) Orchestrator::tick_units runs once per daemon tick. For each executing daemon-run stage, stage_pass: read the held flags and the effective owns of the units from the unit-claims record into the queue's entries (an amend writes that record and never the queue), bind starts, read the throttle marks of every running Claude, Codex and agy worker through the ports, settle ended workers, drive checks, escalate, queue reviews, list stray paths; no error of one entry discards the pass. Then place_pass: apply the ceilings and the tick's signals and clean ends to the admission state (apply_tick), and place the waiting entries of every stage in one pass: place each entry, raise the view's count after each admission, write a token for a Claude admission and call admit_unit for a native one under the stage admission lock with the stage reloaded as executing; a native start that is refused stays on its entry with its reason, which the queue watch shows and a fix request may answer; then save admission.json, with the waits and shifts. The decisions are pure functions under loom/src/units/decide/; the tick performs their actions through a narrow ports trait that tests fake. When a native entry's worker has ended, the tick calls the subagent audit of stage native-subagents once (inert in this worktree). A start is saved in the queue before its token is written or its native worker started, and one cut short is finished on the next tick, never made twice. A stage whose pass failed or whose unit-claims record cannot be read gets nothing placed. (DP3) A native worker has ended when its processes are released; one whose processes are not proven stopped stays started and is reported. An attempt that ended by throttle, lost, with its supervisor lost or by a daemon stop is queued again on the same rung, at most twice on one rung; the third such end is an own failure. A review that ends without success is queued again twice and then counts as done: the review gate says what is still due. (DP4) A unit's check commands run from the stage's working directory as test jobs of the earlier plan's host-job lane, as its limit of twelve per stage allows, each job id stored in the attempt's check-run file before the job is submitted under it (test_jobs::submit_as) so a daemon restart submits nothing twice; a criterion's assertions are judged on the job's stdout and stderr apart and whole (test_jobs::load_streams); a refusal that can never pass is no failure of the unit; a run that selects no test is a failure; a job that cannot run its command three times leaves the entry undecided; a failure is never charged on its first showing: the first failing run is unconfirmed and gets one rerun at the first tick with no other writer of the stage out, its contract writer included, of the failed tests by name where an adapter names them and can narrow the command (rerun_command, over the adapters' failed_tests and failed_only_argv), else of the failed command whole; a rerun by name passes only when as many tests ran as it names; the rerun is final only when no writer overlapped it: a failure then is the unit's own and a pass charges nobody. A rerun a writer overlapped is void and repeated, at most three times; then the entry is undecided: charged to no unit, still pending so that it holds the gate, reported to the session by the queue watch with the file that holds the first failure and the last one, and taken over by a fix request. No writer is ever held back for a rerun. (DP5, DP7) An own failure queues the entry one rung up on its own provider with an attempt brief (the unit's brief, then per earlier attempt its lane, how it ended, the tail of its report and of the failing output; at most 256 KiB, excerpts cut first at 16 KiB). (DP9) A top-rung failure, an open design question and a conflict (the confirmed failing output names a path another unit owns and the failing unit does not) queue a lead; a lead that fails is exhausted. (DP6) A passed writer entry gets one scoped review entry over its due files, none when nothing is due; one unscoped review entry per stage attempt when every writer passed, and none after it: once the queue has drained the session spawns its own re-reviews; the daemon writes each review's brief with the stage's purpose, its acceptance commands and the open findings, and with the unit's family record, which the tick reads through its own port so that a Claude reviewer knows what a native unit's subagents did, and the stray paths; a file a child changed is either in its unit's scope or a stray path of the unscoped review. (DP8) Waits carry a reason and shifts a count, in units/waits.json. (DP10) tree_writers gains its own field for pending queue entries, read by writing(), never the list of workers that are out; the worker-out refusal prints each queued unit by its own line and says that the gate runs when the queue has drained and what --force means then; a silent stage session is held while its queue moves without it. (DP11) Stages at once is the loom run -p value when given, else the existing key ceilings.max_parallel, which the daemon now reads again on every tick with the four keys of this plan. (DP12) request_unit queues a fix entry on Claude for the stage's own session, takes over an exhausted or undecided entry, or one whose native start keeps being refused, whose id the request names, and refuses any other existing id, a review's included.

        PUBLIC SURFACE (stubs merged by the skeleton stages; exact text in the stage's skeleton-surface brief): units::decide::fill::{fill_entries, entry_for, rooted, set_lane}; units::decide::ready::{apply_held, apply_owns, ready_waiting, retry_not_before, is_drained, note_drained, exhausted_writer}; units::decide::ends::{WorkerEnd, native_end, claude_end, Settled, settle, Escalation, escalation, escalate}; units::decide::checks::{MAX_STAGE_TEST_JOBS, JobOutcome, AdapterRead, RerunRead, passes, adapter_read, rerun_command, rerun_read, attributable, to_submit, RunVerdict, run_verdict, conflicting_unit, names_path}; units::decide::reviews::{scoped_review, unscoped_review, owned, stray_paths}; units::attempt::{Evidence, CheckRun, Rerun, write_attempt_brief, save_check_run, load_check_run, save_evidence, save_stray, load_stray, write_fix_brief, write_review_brief, tail}; units::request::request_unit; unit_dispatch::{UnitTickState, TickLimits, fill_queue, provider_limits, unbound_units}, the ports trait UnitPorts with LivePorts and the test double FakePorts, stage_pass, drive_checks, place_pass; Orchestrator::{stages_at_once, note_stage_started}; TreeWriters::queued. Names of earlier plans that a worker binds at the stage base, each one function in the ports: the unit-claims reader (unit_claims::load, UnitClaims::is_held, unit_claims::effective_units); the test-job submit, whose refusal carries a kind (Capacity and NotLive are submitted again on a later tick, Permanent is a refusal that is no failure of the unit), and load_result; test_jobs::read_log_tail for a job's output; coverage::file_coverage with the review rounds, the fingerprint this process computes and the exempt set. Fixtures: FakePorts for the workers' tests, never for a contract; a temporary work directory with an executing stage built as the stage executor's tests build one; unit values of the plan schema.

        ORDER. Before anything starts the main agent does the three steps of section 6 of the skeleton-surface brief: the live ports moved into live_ports.rs, the test module lines with their empty files, and review_pass.rs (the contract module lines and files are the skeleton's; nobody but the contract writer edits a contract file). When wave two has returned it deletes the allow(dead_code) line at the top of unit_dispatch.rs. Wave one, one message: w1-decide-lifecycle, w2-decide-checks, w3-attempt-files, w7-session-hold, w10-check-streams. Wave two, one message, when all but w7-session-hold have returned: w4-tick-stage, w5-tick-place, w6-executor-request-quiet, w8-check-jobs, w9-live-ports. w4 and w8 each name one function of the other: when both have returned, compile and run the tests each reports as not run.
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        INVARIANTS: the queue file records a start before a token or a worker exists; a native attempt runs once whatever tick the daemon dies on; no check, review, retry or dependent of a unit starts while its native worker's processes are not released; a void rerun is counted once; a failed check is charged only after a rerun that no other writer overlapped, the stage's contract writer included, where a writer's span ends when its worker ends and not when its own check does; no error of one entry leaves a queue::update closure; the queue, the due files and the changed paths are all named from the repository root; an undecided entry is pending and holds the gate until a fix request takes it over; the queue file is the scheduler's only state across a daemon restart, and the tick's in-memory state holds only what a tick can read again; every daemon write of a stage's queue happens under that stage's admission lock, taken before the queue's own lock, and request_unit, reset and retry use the same order; with no ceiling and no signal every ready entry is admitted on the tick it becomes ready; the admission state takes the tick's signals before anything is placed; the view's count rises after each admission; a Claude token is never written while a claimed token of the same unit and attempt exists; admit_unit is called only under the lock with the stage reloaded as executing; a unit climbs only its own ladder, and fix, lead and review entries run on Claude only; a throttle, lost or daemon-stop end requeues on the same rung at most twice; a void confirmation is charged to no unit and is repeated at most three times, and a check that cannot run is submitted at most three times; a review entry is never exhausted and never taken over; no scoped review is queued after the unscoped one; a session is held as waiting only while no Claude unit is admitted and unclaimed; the attempt brief never passes 256 KiB; a pending writer entry keeps writing() true and never enters the list of workers the refusal prints; the fill never rewrites an existing queue; a unit's owned paths come from its effective owns alone, never from its symbol lists, and an amend reaches its queued entry on the next tick.

        INTEGRITY: expected events. No test is deleted. The worker-out refusal of an earlier plan (loom/src/commands/verify_timing.rs) gains one line per queued unit and a closing sentence for a stage whose only writers are queued; its tests in loom/src/commands/verify_timing_tests.rs and submit_quiet_tests.rs gain cases, with no assertion changed. The one literal of TreeWriters is in tree_writers in submit_quiet_writers.rs and gains the field queued; a test that builds the value at the stage base gains it too (w6). hung_latch_hold_tests.rs and recover_hung_forward_tests.rs gain cases, with no assertion changed (w7). child_test_tests.rs and test_jobs/queue_tests.rs gain cases, and the one literal of Claim in queue_tests.rs gains Some(..) (w10). Paste this paragraph into every reviewer prompt.

        SIZE: about 110 minutes with one review round, above the 90-minute target: ten units in two waves of about 30 minutes, compile and seams 5, logic probe 10, review 15, fixes 10, gate 10. The pure decisions and the tick that performs them are one scheduler; a second stage for the tick would wait for the decisions' whole stage. No worker passes about 30 minutes. About 2,380 lines added outside tests.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: w1-decide-lifecycle
          owns: ["loom/src/units/decide/fill.rs", "loom/src/units/decide/fill_tests.rs", "loom/src/units/decide/ready.rs", "loom/src/units/decide/ready_tests.rs", "loom/src/units/decide/ends.rs", "loom/src/units/decide/ends_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w1-decide-lifecycle.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::decide::fill"
            - "cargo test --manifest-path loom/Cargo.toml --lib units::decide::ready"
            - "cargo test --manifest-path loom/Cargo.toml --lib units::decide::ends"
        - id: w2-decide-checks
          owns: ["loom/src/units/decide/checks.rs", "loom/src/units/decide/checks_tests.rs", "loom/src/units/decide/reviews.rs", "loom/src/units/decide/reviews_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w2-decide-checks.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::decide::checks"
        - id: w3-attempt-files
          owns: ["loom/src/units/attempt.rs", "loom/src/units/attempt/brief.rs", "loom/src/units/attempt_tests.rs", "loom/src/orchestrator/core/unit_dispatch/fake_ports.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w3-attempt-files.md"
          lane: "codex sol"
          facts: {settled: true, mechanical: false, risk: "security"}
          why: "writes the path safety of attempt files: no symlink followed, no brief read from outside the allowed roots"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib units::attempt"
        - id: w4-tick-stage
          owns: ["loom/src/orchestrator/core/unit_dispatch/stage_pass.rs", "loom/src/orchestrator/core/unit_dispatch/stage_pass_tests.rs", "loom/src/orchestrator/core/unit_dispatch/review_pass.rs", "loom/src/orchestrator/core/unit_dispatch/review_pass_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w4-tick-stage.md"
          after: ["w1-decide-lifecycle", "w2-decide-checks", "w3-attempt-files"]
          lane: "opus"
          facts: {settled: false, mechanical: false, risk: "concurrency"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::stage_pass"
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::review_pass"
          why: "the order inside one pass decides whether a start, a throttle mark and an end are each seen once, and one entry's file error must not discard the stage's pass"
        - id: w5-tick-place
          owns: ["loom/src/orchestrator/core/unit_dispatch.rs", "loom/src/orchestrator/core/unit_dispatch/place_pass.rs", "loom/src/orchestrator/core/unit_dispatch/place_pass_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w5-tick-place.md"
          after: ["w1-decide-lifecycle", "w2-decide-checks", "w3-attempt-files"]
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "concurrency"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::place_pass"
          why: "the lock order between the stage admission lock and the queue lock, and the crash windows between a queue write and a token or an invocation, are invariants no unit test exercises"
        - id: w6-executor-request-quiet
          owns: ["loom/src/orchestrator/core/stage_executor.rs", "loom/src/orchestrator/core/unit_dispatch/stages.rs", "loom/src/orchestrator/core/unit_dispatch/stages_tests.rs", "loom/src/units/request.rs", "loom/src/units/request_tests.rs", "loom/src/host_verify/submit_quiet.rs", "loom/src/host_verify/submit_quiet_writers.rs", "loom/src/host_verify/submit_quiet_tests.rs", "loom/src/commands/verify_timing.rs", "loom/src/commands/verify_timing_tests.rs", "loom/src/orchestrator/core/gate_autorun_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w6-executor-request-quiet.md"
          after: ["w1-decide-lifecycle", "w3-attempt-files"]
          lane: "codex sol"
          facts: {settled: true, mechanical: false, risk: "cross-module"}
          why: "queued units must keep the gate from starting, an invariant with gate and refusal code it does not own"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::stages"
            - "cargo test --manifest-path loom/Cargo.toml --lib units::request"
            - "cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit::quiet"
            - "cargo test --manifest-path loom/Cargo.toml --lib commands::verify::"
        - id: w7-session-hold
          owns: ["loom/src/orchestrator/monitor/hung_latch.rs", "loom/src/orchestrator/monitor/hung_latch_hold_tests.rs", "loom/src/orchestrator/monitor/hung_latch/queue_hold.rs", "loom/src/orchestrator/monitor/hung_latch/queue_hold_tests.rs", "loom/src/orchestrator/core/event_handler/recover_hung_forward.rs", "loom/src/orchestrator/core/event_handler/recover_hung_forward_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w7-session-hold.md"
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "concurrency"}
          why: "a hold that is too wide keeps a dead session, and one that is too narrow kills a waiting session with the stage's test jobs"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::monitor::hung_latch"
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::recover_hung"
        - id: w8-check-jobs
          owns: ["loom/src/orchestrator/core/unit_dispatch/check_jobs.rs", "loom/src/orchestrator/core/unit_dispatch/check_jobs_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w8-check-jobs.md"
          after: ["w1-decide-lifecycle", "w2-decide-checks", "w3-attempt-files"]
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "concurrency"}
          why: "a unit is charged or passed on what this file believes about who else wrote the tree, and its job ids cross a daemon restart"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::check_jobs"
        - id: w9-live-ports
          owns: ["loom/src/orchestrator/core/unit_dispatch/ports.rs", "loom/src/orchestrator/core/unit_dispatch/live_ports.rs", "loom/src/orchestrator/core/unit_dispatch/live_ports_tests.rs", "loom/src/orchestrator/core/unit_dispatch/fill.rs", "loom/src/orchestrator/core/unit_dispatch/fill_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w9-live-ports.md"
          after: ["w1-decide-lifecycle", "w3-attempt-files", "w10-check-streams"]
          lane: "codex sol"
          facts: {settled: true, mechanical: false, risk: "cross-module"}
          why: "every method binds code of another stage or an earlier plan, and no other worker's test runs one"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::fill"
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::live_ports"
        - id: w10-check-streams
          owns: ["loom/src/host_verify/child_test.rs", "loom/src/host_verify/child_test_tests.rs", "loom/src/host_verify/test_jobs.rs", "loom/src/host_verify/test_jobs/streams.rs", "loom/src/host_verify/test_jobs/queue.rs", "loom/src/host_verify/test_jobs/queue_tests.rs", "loom/src/host_verify/test_jobs/drain/request.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/dispatch/w10-check-streams.md"
          lane: "codex terra"
          facts: {settled: true, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_test"
            - "cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs::queue_tests"
      before_stage:
        - command: "rg -qF 'fn tick_units' loom/src/orchestrator/core/unit_dispatch.rs"
          description: "the skeleton merged the tick this stage fills"
        - command: "rg -qF 'pub(crate) fn tree_writers' loom/src/host_verify/submit_quiet_writers.rs"
          description: "the quiet predicate of an earlier plan is where the briefs place it"
      after_stage:
        - command: "rg -qF 'pending_writers(' loom/src/host_verify/submit_quiet_writers.rs"
          description: "the gate's quiet predicate reads the unit queue"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::decide::ladder_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["own_failure_climbs_one_rung_on_each_ladder ... ok", "throttled_attempt_is_queued_on_the_same_rung ... ok", "codex_luna_only_for_a_mechanical_unit_and_astra_never_an_entry_lane ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::decide::ends"
          timeout_secs: 1200
          stdout_contains: ["an_own_failure_climbs_one_rung_on_each_ladder ... ok", "a_throttled_attempt_is_queued_on_the_same_rung_twice ... ok", "a_top_rung_failure_becomes_the_exception ... ok", "a_conflict_becomes_a_lead_entry_naming_both_units ... ok", "a_review_that_fails_is_requeued_twice_and_then_passes ... ok", "an_end_with_unproven_processes_is_no_end ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::decide::fill"
          timeout_secs: 1200
          stdout_contains: ["codex_luna_only_for_a_mechanical_unit ... ok", "an_open_design_unit_becomes_a_lead_entry ... ok", "rooted_maps_owns_from_the_working_directory ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::decide::ready"
          timeout_secs: 1200
          stdout_contains: ["a_throttled_retry_waits_60_then_120_seconds ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::decide::reviews"
          timeout_secs: 1200
          stdout_contains: ["no_scoped_review_after_the_unscoped_one ... ok", "an_owned_glob_covers_its_files ... ok", "the_unscoped_review_never_takes_a_units_id ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::decide::checks"
          timeout_secs: 1200
          stdout_contains: ["the_run_verdict_follows_its_five_rules ... ok", "rerun_command_narrows_a_recognised_runner_to_its_failed_tests ... ok", "the_conflicting_unit_is_the_other_owner ... ok", "an_assertion_reads_its_own_stream ... ok", "a_rerun_that_ran_too_few_tests_is_unproven ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::attempt"
          timeout_secs: 1200
          stdout_contains: ["the_attempt_brief_never_passes_256_kib ... ok", "a_fix_entrys_brief_starts_from_its_fix_brief ... ok", "the_review_brief_carries_purpose_acceptance_and_open_findings ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib units::request"
          timeout_secs: 1200
          stdout_contains: ["a_fix_request_queues_a_fix_entry_on_claude ... ok", "fix_request_queues_a_fix_entry_on_claude ... ok", "a_fix_brief_is_never_written_through_a_symlink ... ok", "a_unit_whose_start_keeps_being_refused_is_taken_over ... ok", "a_request_naming_a_review_is_refused ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch"
          timeout_secs: 1200
          stdout_contains: ["twelve_independent_units_start_on_the_first_tick ... ok", "codex_ceiling_six_admits_six_and_the_seventh_waits ... ok", "check_job_ids_survive_a_daemon_restart ... ok", "an_attempt_ended_by_a_throttle_is_queued_on_the_same_rung ... ok", "a_top_rung_failure_queues_the_exception ... ok", "three_void_confirmations_leave_the_entry_undecided ... ok", "a_failure_is_charged_only_after_a_quiet_rerun ... ok", "a_unit_on_a_lane_that_cannot_start_runs_on_claude ... ok", "a_native_units_review_knows_what_its_subagents_did ... ok", "an_amended_units_owns_reach_its_queued_entry ... ok", "a_running_native_units_throttle_sets_a_working_limit ... ok", "one_entrys_unreadable_brief_does_not_stop_the_pass ... ok", "one_unreadable_brief_does_not_stop_the_others ... ok", "a_check_runs_from_the_stages_working_directory ... ok", "a_running_native_units_throttle_reaches_the_report ... ok", "the_admission_state_is_updated_before_placement ... ok", "a_refused_native_admission_is_kept_on_the_entry ... ok", "a_throttled_retry_waits_its_hold ... ok", "a_contract_writer_holds_the_rerun_and_voids_it ... ok", "another_units_check_does_not_void_a_rerun ... ok", "a_check_that_cannot_run_ends_undecided_with_its_reason ... ok", "a_run_that_selects_no_test_does_not_pass ... ok", "a_lost_reviewer_is_queued_again_with_its_brief ... ok", "changed_paths_leave_out_the_contract_scaffold ... ok", "due_files_leave_out_a_file_the_stage_no_longer_changes ... ok", "the_key_binds_without_the_flag ... ok", "a_stage_held_by_the_bound_records_its_wait ... ok", "a_manual_run_fills_no_queue ... ok", "a_start_cut_short_is_finished_once ... ok", "the_queue_is_saved_before_a_start ... ok", "a_stage_whose_holds_are_unread_places_nothing ... ok", "an_unreadable_claims_record_places_nothing ... ok", "a_worker_with_unproven_processes_settles_after_the_release ... ok", "a_family_survives_an_escalation_to_claude ... ok", "a_void_rerun_is_counted_once ... ok", "an_id_is_stored_before_its_job_is_submitted ... ok", "an_output_assertion_reads_the_streams ... ok", "a_rerun_by_name_that_cannot_be_judged_falls_back_to_the_whole_command ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::submit"
          timeout_secs: 1200
          stdout_contains: ["a_unit_queued_and_not_spawned_keeps_the_gate_from_starting ... ok", "pending_and_undecided_units_hold_the_gate ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::child_test"
          timeout_secs: 1200
          stdout_contains: ["the_streams_of_a_host_job_are_kept_apart ... ok", "an_early_line_is_kept ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::test_jobs"
          timeout_secs: 1200
          stdout_contains: ["a_chosen_job_id_is_queued_once_for_a_host_caller ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::verify::"
          timeout_secs: 1200
          stdout_contains: ["a_queued_unit_is_named_by_the_check_refusal ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::monitor::hung_latch"
          timeout_secs: 1200
          stdout_contains: ["a_running_check_holds_the_session ... ok", "a_unit_waiting_for_room_holds_the_session ... ok", "an_admitted_unclaimed_unit_does_not_hold_it ... ok", "a_moving_queue_keeps_the_line_out_of_reach ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::recover_hung"
          timeout_secs: 1200
          stdout_contains: ["a_moving_queue_holds_the_kill ... ok", "an_admitted_unspawned_unit_does_not ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::stage_executor"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test layering_contracts"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "loom/src/units/decide/fill.rs"
        - "loom/src/units/decide/fill_tests.rs"
        - "loom/src/units/decide/ready.rs"
        - "loom/src/units/decide/ready_tests.rs"
        - "loom/src/units/decide/ends.rs"
        - "loom/src/units/decide/ends_tests.rs"
        - "loom/src/units/decide/checks.rs"
        - "loom/src/units/decide/checks_tests.rs"
        - "loom/src/units/decide/reviews.rs"
        - "loom/src/units/decide/reviews_tests.rs"
        - "loom/src/units/attempt.rs"
        - "loom/src/units/attempt/brief.rs"
        - "loom/src/units/attempt_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch/fake_ports.rs"
        - "loom/src/orchestrator/core/unit_dispatch/stage_pass.rs"
        - "loom/src/orchestrator/core/unit_dispatch/stage_pass_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch/review_pass.rs"
        - "loom/src/orchestrator/core/unit_dispatch/review_pass_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch/check_jobs.rs"
        - "loom/src/orchestrator/core/unit_dispatch/check_jobs_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch.rs"
        - "loom/src/orchestrator/core/unit_dispatch/ports.rs"
        - "loom/src/orchestrator/core/unit_dispatch/live_ports.rs"
        - "loom/src/orchestrator/core/unit_dispatch/live_ports_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch/place_pass.rs"
        - "loom/src/orchestrator/core/unit_dispatch/place_pass_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch/fill.rs"
        - "loom/src/orchestrator/core/unit_dispatch/fill_tests.rs"
        - "loom/src/orchestrator/core/stage_executor.rs"
        - "loom/src/orchestrator/core/unit_dispatch/stages.rs"
        - "loom/src/orchestrator/core/unit_dispatch/stages_tests.rs"
        - "loom/src/units/request.rs"
        - "loom/src/units/request_tests.rs"
        - "loom/src/host_verify/submit_quiet.rs"
        - "loom/src/host_verify/submit_quiet_writers.rs"
        - "loom/src/host_verify/submit_quiet_tests.rs"
        - "loom/src/host_verify/child_test.rs"
        - "loom/src/host_verify/child_test_tests.rs"
        - "loom/src/host_verify/test_jobs.rs"
        - "loom/src/host_verify/test_jobs/streams.rs"
        - "loom/src/host_verify/test_jobs/queue.rs"
        - "loom/src/host_verify/test_jobs/queue_tests.rs"
        - "loom/src/host_verify/test_jobs/drain/request.rs"
        - "loom/src/units/decide/ladder_contract_tests.rs"
        - "loom/src/units/request_contract_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
        - "loom/src/host_verify/submit_quiet_units_contract_tests.rs"
        - "loom/src/commands/verify/units_contract_tests.rs"
        - "loom/src/commands/verify_timing.rs"
        - "loom/src/commands/verify_timing_tests.rs"
        - "loom/src/orchestrator/core/gate_autorun_tests.rs"
        - "loom/src/orchestrator/monitor/hung_latch.rs"
        - "loom/src/orchestrator/monitor/hung_latch_hold_tests.rs"
        - "loom/src/orchestrator/monitor/hung_latch/queue_hold.rs"
        - "loom/src/orchestrator/monitor/hung_latch/queue_hold_tests.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung_forward.rs"
        - "loom/src/orchestrator/core/event_handler/recover_hung_forward_tests.rs"
      artifacts:
        - "loom/src/units/decide/fill.rs"
        - "loom/src/units/decide/ends.rs"
        - "loom/src/units/decide/checks.rs"
        - "loom/src/units/decide/reviews.rs"
        - "loom/src/units/request.rs"
        - "loom/src/units/attempt.rs"
        - "loom/src/host_verify/test_jobs/streams.rs"
        - "loom/src/orchestrator/core/unit_dispatch.rs"
        - "loom/src/orchestrator/core/unit_dispatch/review_pass.rs"
        - "loom/src/orchestrator/core/unit_dispatch/stages.rs"
        - "loom/src/orchestrator/core/unit_dispatch/stage_pass.rs"
        - "loom/src/orchestrator/core/unit_dispatch/check_jobs.rs"
        - "loom/src/orchestrator/core/unit_dispatch/place_pass.rs"
        - "loom/src/orchestrator/core/unit_dispatch/live_ports.rs"
        - "loom/src/orchestrator/monitor/hung_latch/queue_hold.rs"
      reachable:
        - symbol: "tick_units"
          from: "run_tick"
          description: "the daemon's main loop runs the unit tick"
        - symbol: "place_pass"
          from: "tick_units"
          description: "the tick places waiting entries"
        - symbol: "fill_queue"
          from: "start_worktree_stage"
          description: "a stage's queue is filled before its session is launched"
        - symbol: "pending_writers"
          from: "tree_writers"
          description: "the gate's quiet predicate reads the queue"
        - symbol: "queue_holds_session"
          from: "silence_completion_line"
          description: "the monitor reads the queue before it calls a session hung"
        - symbol: "queue_holds_session"
          from: "foreground_stall_facts"
          description: "the takedown asks the queue once more"
      wiring:
        - source: "loom/src/orchestrator/core/stage_executor.rs"
          pattern: "unit_dispatch::fill_queue("
          literal: true
          description: "the stage executor fills the queue at stage start"
        - source: "loom/src/host_verify/submit_quiet_writers.rs"
          pattern: "pending_writers("
          literal: true
          description: "the quiet predicate counts pending queue entries"
        - source: "loom/src/orchestrator/core/unit_dispatch/live_ports.rs"
          pattern: "test_jobs::submit_as("
          literal: true
          description: "a check job is submitted under the id its record holds"
        - source: "loom/src/orchestrator/core/unit_dispatch/live_ports.rs"
          pattern: "test_jobs::load_streams("
          literal: true
          description: "a check's assertions read the job's own streams"
        - source: "loom/src/host_verify/child_test.rs"
          pattern: "save_streams("
          literal: true
          description: "the job child keeps the two streams"
      contracts:
        - id: own-failure-climbs-one-rung-on-each-ladder
          file: "loom/src/units/decide/ladder_contract_tests.rs"
          test: "units::decide::ladder_contract_tests::own_failure_climbs_one_rung_on_each_ladder"
          scenario: "for each of the seven lanes that have a rung above, an entry from entry_for; escalate with an own failure and an evidence path: the entry is waiting, attempt 2, on rung_up of its lane, same provider, with one own-failure record that carries the evidence path; and entries on Lane::Opus, Lane::CodexAstra and Lane::AgyCarbon, which have no rung above, each become a lead entry for loom-senior-software-engineer at effort high on Claude, never on another native provider"
          rejects: "an escalation that changes provider, skips a rung, or queues nothing at the top of a ladder"
        - id: throttled-attempt-is-queued-on-the-same-rung
          file: "loom/src/units/decide/ladder_contract_tests.rs"
          test: "units::decide::ladder_contract_tests::throttled_attempt_is_queued_on_the_same_rung"
          scenario: "native_end of a state that is Terminal, released and Failed with a throttle mark set after the attempt started (precondition: native_end returns None unless the state is Terminal and its ownership Released); settle three times in a row: two requeues on the same lane with the requeue count 1 then 2, the third an own failure"
          rejects: "escalating a unit a throttle ended, or requeuing it without end"
        - id: codex-luna-only-for-a-mechanical-unit-and-astra-never-an-entry-lane
          file: "loom/src/units/decide/ladder_contract_tests.rs"
          test: "units::decide::ladder_contract_tests::codex_luna_only_for_a_mechanical_unit_and_astra_never_an_entry_lane"
          scenario: "entry_for of a unit on codex luna with mechanical false gives Lane::CodexTerra and with mechanical true gives Lane::CodexLuna; units::lane::entry_lane(from, Implementer::Codex, m) is never Lane::CodexAstra for any from and m"
          rejects: "a fill that copies the lane without its facts, or an entry on astra that no unit asked for"
        - id: twelve-independent-units-start-on-the-first-tick
          file: "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch::tick_contract_tests::twelve_independent_units_start_on_the_first_tick"
          scenario: "the test double of the ports, one executing stage, a queue of twelve waiting haiku entries that are not held and have no after, no ceiling, a free stage admission lock; one place_pass: twelve tokens under admitted/ and twelve entries in state admitted; the same queue with twelve agy helium entries and with twelve codex terra entries in a stage that licenses them: twelve native admissions in the one pass"
          rejects: "a cap, a batch or a delay on a provider that gave no signal"
        - id: an-amended-units-owns-reach-its-queued-entry
          file: "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch::tick_contract_tests::an_amended_units_owns_reach_its_queued_entry"
          scenario: "a stage with one unit that owns src/a in its record: with a unit-claims record that amends its owns to src/b, fill_queue gives the entry owns src/b; and over a queue filled before the amend, whose entry owns src/a, one stage_pass with ports that answer the effective unit with owns src/b leaves the entry with owns src/b alone; and with the stage's working_dir set to web and the glob src/cart/** as the amended owns, both give the entry owns web/src/cart/**"
          rejects: "a queue that keeps the paths of the plan or of the fill after loom stage units amend, so the amended file is in no review scope and shows as a stray path, or one that keeps paths relative to the working directory while due files and changed paths are from the repository root"
        - id: codex-ceiling-six-admits-six-and-the-seventh-waits
          file: "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch::tick_contract_tests::codex_ceiling_six_admits_six_and_the_seventh_waits"
          scenario: "the Codex ceiling set to six and seven waiting codex terra entries; one place_pass: six admit_unit calls, the seventh waiting with ready_since set and the tick facts saying a Codex entry waits for room; on a later pass with room, the waits file gains one Codex wait behind a ceiling"
          rejects: "a count that does not rise per admission, or a wait that is not recorded with its reason"
        - id: check-job-ids-survive-a-daemon-restart
          file: "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch::tick_contract_tests::check_job_ids_survive_a_daemon_restart"
          scenario: "a stage whose working_dir is web: drive_checks submits a unit's check, and the request's dir is web, and the check-run file on disk already holds the job id at the moment the double's submit_test is called; every in-memory value of the tick is rebuilt; drive_checks runs again: no second submission, and the verdict comes from the stored job id; and fill_queue on a stage with units returns true, one entry is moved to started, and fill_queue again returns false and leaves the queue file unchanged; and a queue whose codex entry is admitted with a started_at and no worker, as a daemon that died between the save and the start leaves it: with the double's native_since answering an invocation, one place_pass leaves the entry started with that invocation and never calls admit_unit; with native_since answering none, it calls admit_unit once"
          rejects: "job ids kept in memory, so a restart runs a check twice, a check that runs at the worktree root and so fails every unit of a stage that works in a subdirectory, a second fill that rewrites a queue in use, or a restart that starts one attempt a second time after its worker has ended"
        - id: fix-request-queues-a-fix-entry-on-claude
          file: "loom/src/units/request_contract_tests.rs"
          test: "units::request_contract_tests::fix_request_queues_a_fix_entry_on_claude"
          scenario: "an executing stage with a queue; request_unit from the stage's own session with a valid unit id, at most eight single-line checks and a brief whose digest matches: a new id gives a fix entry on Lane::Sonnet, or Lane::Haiku with the mechanical mark; an id that names an exhausted entry takes that entry over; an id that names an ended entry with verdict undecided, which another entry waits for, takes it over too: it is a waiting fix entry on Claude with its attempt raised, its owns kept and no verdict; an id that names a waiting native entry whose start was first refused two minutes ago is taken over the same way; an id that names any other entry, a waiting one with no refusal, a started one, a passed one and a review entry each in turn, is refused and nothing is written"
          rejects: "a fix queued on Codex or agy, a request that takes over a live or a passed entry, or a request path that refuses an undecided id, which would leave the entry and every entry that waits for it waiting for good"
        - id: a-fix-brief-is-never-written-through-a-symlink
          file: "loom/src/units/request_contract_tests.rs"
          test: "units::request_contract_tests::a_fix_brief_is_never_written_through_a_symlink"
          scenario: "the attempts directory of the stage is replaced by a symlink to another directory before the request: request_unit returns an error and nothing is written at the symlink's target"
          rejects: "a write that follows a link out of the work directory"
        - id: pending-and-undecided-units-hold-the-gate
          file: "loom/src/host_verify/submit_quiet_units_contract_tests.rs"
          test: "host_verify::submit_quiet_units_contract_tests::pending_and_undecided_units_hold_the_gate"
          scenario: "over a stage whose subagent ledgers are empty, each queue in turn: one waiting writer entry; one entry ended and passed beside one waiting at attempt 2 (queued again one rung up); one entry ended with verdict checking; one ended with verdict unconfirmed; one ended with verdict undecided: tree_writers(..).writing() is true for each and its list of workers that are out is empty. A queue whose every writer entry is ended and passed, and one whose only unsettled entry is exhausted: writing() is false, so the quiet period runs. After the undecided entry is taken over and passes, writing() is false"
          rejects: "a predicate that counts waiting entries alone, a gate that starts while a unit has no verdict and the session has not dealt with it, or a drained queue that still holds the gate"
        - id: three-void-confirmations-leave-the-entry-undecided
          file: "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch::tick_contract_tests::three_void_confirmations_leave_the_entry_undecided"
          scenario: "an entry whose check failed while another writer was started, then three confirmation runs with a writer entry started and ended inside the span of each: after the third the verdict is undecided, the entry holds no own-failure attempt and keeps its lane and attempt number, the check-run file holds the first failure and the last one, no fourth job is submitted, and at no tick of the scenario was a ready writer entry kept from being admitted"
          rejects: "an unbounded repeat, a scheduler that holds writers back for a confirmation, or a void confirmation charged to the unit"
        - id: a-failure-is-charged-only-after-a-quiet-rerun
          file: "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch::tick_contract_tests::a_failure_is_charged_only_after_a_quiet_rerun"
          scenario: "an ended entry whose check job fails with the recorded output of a recognised test runner while another writer entry is started: the verdict is unconfirmed and no attempt record is written; when no writer is started the tick submits one rerun, and its command is the rerun text stored for the command; that rerun fails with no writer started during it: the entry is charged one own failure and climbs one rung. The same entry with no other writer at any time and a rerun that passes: verdict passed, one passed record and no own failure; a failing job of a command no adapter recognises while another writer is started is unconfirmed too, its rerun is the command whole, and a rerun during which a further writer starts, ends and goes to verdict checking, with no attempt record yet, is void and submitted once more at the next quiet tick, while a rerun during which only another unit's check ran is final"
          rejects: "a unit charged because a runner reported failed tests while another unit was writing, a unit charged on a first failure with no rerun, or a flaky test that climbs a rung"
        - id: a-queued-unit-is-named-by-the-check-refusal
          file: "loom/src/commands/verify/units_contract_tests.rs"
          test: "commands::verify::units_contract_tests::a_queued_unit_is_named_by_the_check_refusal"
          scenario: "a stage whose only writer is one queued entry w2 and whose subagent ledgers are empty: worker_refusal for the stage's session is Some, its text holds the line for queued unit w2 and the sentence that the gate runs when the queue has drained, and it names no worker that is out; with the queue drained it is None"
          rejects: "a refusal that prints an empty list and a closing line about a worker that does not exist, or no refusal at all while a unit is queued"
        - id: a-unit-on-a-lane-that-cannot-start-runs-on-claude
          file: "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch::tick_contract_tests::a_unit_on_a_lane_that_cannot_start_runs_on_claude"
          scenario: "the test double of the ports reporting the Codex lane unavailable and answering the placement of the entry with Admit on Lane::Haiku and the shift reason unavailable lane (the placement rule itself is under contract in stage admission), an executing stage that licenses Codex only and a queue with one waiting codex terra entry: after one place_pass a claim token for the unit exists with the agent type and model of the haiku rung, the entry is admitted with its lane set to Lane::Haiku, no native admission was asked for, and the waits file counts one shift from Codex with the reason unavailable lane"
          rejects: "a tick that leaves the unit waiting for a program that is missing, starts it natively anyway, or moves it without counting and showing the move"
        - id: a-native-units-review-knows-what-its-subagents-did
          file: "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch::tick_contract_tests::a_native_units_review_knows_what_its_subagents_did"
          scenario: "a passed native entry that owns src/a and src/b, the ports giving a family record text for it, src/a and src/b as due files (src/b written by a child) and src/c as a changed path no unit owns: the scoped review entry's brief holds the family record text under the heading for the unit's subagents and its scope lists src/a and src/b; when every writer has passed, the unscoped review's brief lists src/c as a stray path. The same entry with no family record from the ports gets a brief with no such heading"
          rejects: "a review brief of a unit with children that lacks the family record, or a file a child changed that is in no review's scope"
        - id: a-running-native-units-throttle-sets-a-working-limit
          file: "loom/src/orchestrator/core/unit_dispatch/tick_contract_tests.rs"
          test: "orchestrator::core::unit_dispatch::tick_contract_tests::a_running_native_units_throttle_sets_a_working_limit"
          scenario: "a stage with one started codex entry whose native state still runs and carries a throttle mark with will_retry true, and one waiting codex entry; the test double's apply_tick gives Codex a working limit of one when the facts hold a Codex signal, and its place answers Wait with the reason working limit at that bound: after one stage_pass and one place_pass the facts hold one Codex signal at the mark's time with a Codex count of one, the waiting entry is not admitted, and admission.json holds the limit; the same with an agy entry and an agy signal"
          rejects: "a tick that reads throttle marks of Claude workers or of ended units only, so that no native provider is ever backed off, or one that places entries before it applies the signals it has read"

    - id: native-subagents
      name: "Native subagents: on only where a probe shows they are reported"
      summary: "Lets a Codex or agy worker have subagents of its own, for a provider whose probe on this installation shows that it reports each child's activity and tokens. Adds the probe command, the gate that keeps subagents off otherwise with the reason shown, the record of a unit's children for the stage session and the reviewer, and the handling of a child's errors and of the deadline."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["queue-skeleton", "native-skeleton"]
      description: |
        Decisions NS1 to NS9 of common.md (the token readers of NS7 are stage native-subagent-tokens). Read doc/plans/briefs/native-units-and-admission/common.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        THE RULE THIS STAGE BUILDS (operator, 2026-12-20). A native worker's own subagents may write. The stage's main agent must know what they did, a Claude reviewer reviews what they wrote, their tokens are counted, and a provider that cannot report this keeps subagents off. Children are therefore off for each provider until a passing probe record of that provider exists on the installation for the installed version of its program; the user's key can turn a passing provider off and never a failing one on.

        CONTRACTS BUILD AT THE BASE (rule 12 of common.md): every contract compiles in a checkout of this stage's base and fails there by assertion or by a stub's panic; it names nothing this stage adds and reads a new record field from the stored file.

        WHAT IS KNOWN (read on 2026-12-23, no model run): with Codex 0.179.0, --disable multi_agent leaves the subagent tools on for every model loom offers and -c agents.enabled=false removes them; a Codex child's rollout names the root thread as session_id; agy 1.6.2 holds no subagent reporting in its program, may use subagents all the same, and states one combined usage per prompt.
        WHAT IS NOT KNOWN. No capture of a worker with children exists in the tree. What each provider sends on the worker's stream for a child is known from its documentation and its schema only: every brief states such a fact as a claim, builds on a fixture marked constructed that carries the present, explicit-null and absent forms of a field, and names the operator check that confirms it. No actor of this stage can run a provider: the stage's session holds no provider credentials and its commands run with no network. Where the first real capture differs from the constructed forms, the gate fails closed.

        WHAT CHANGES. (NS1, NS2) The Codex launch arguments and the agy handshake become a function of one flag per invocation: off starts Codex without any subagent tool (agents.enabled=false and both multi-agent features disabled) and sends agy the frame of the stage base; on enables Codex's subagents (both argument lists are settled in the brief) and announces the subagent and per-call usage capabilities at protocol version 1. native_worker::subagent_gate holds the probe record (verdict, reasons, provider version, date, the path of the scrubbed capture, under loom's home directory), its evaluation and the launch decision: a capture passes when every child has an identity with a start and an end on the worker's stream and its own token figures tied to the unit; one figure for parent and children with no split fails, and so does a record of the worker's own session tree that is neither the worker nor a journalled child, or a run for which the probe cannot tell (completeness: a provider that hides a child never passes with a silent zero). (NS3) loom subagents probe --provider <codex|agy> starts one worker through the real boundary and supervisor with children on for that run and a fixed brief that asks for two subagents at the same time and a nested one where the provider allows it (two children the worker itself started must be seen running at the same time: one child, children one after the other, and a child with only a child of its own fail; a run whose worker did not succeed, or whose processes are not proven gone, is no verdict), scrubs the provider's frames of paths and ids while keeping each field's form, evaluates the gate with the daemon's own readers, writes the record and prints it. The daemon starts that probe by itself: launch_decision, which runs where the daemon admits a native unit, calls subagent_probe::ensure_probed when the key is on and the answer is off, and returns that answer at once, so the unit never waits. ensure_probed decides on its own thread: an installation gets one verdict (Pass or Fail) per provider and program version, one probe of a provider runs at a time under a file lock, and a run that got no answer (network, quota, login, deadline) is recorded as NotRun with its reason and tried again after 6 hours. For agy a free look at the installed program comes first: when it holds the update name agent_message_chunk and lacks subagent_update, the record fails with the reason "this agy version has no subagent reporting" and no paid run starts; a later version that holds the name is probed. The command stays as the manual way to run the whole probe again; it takes the same key check and the same file lock as the daemon's start, and it is refused inside a stage session. On a real unit that ran with children, when its worker has ended, subagent_probe::audit_unit makes the same comparison over that unit's own session tree and no other unit's: a record of it that is neither the worker nor a journalled child voids the provider's passing record through subagent_gate::void_record, so its subagents are off for every later unit until a new probe passes, with the reason shown on every status surface. That is the operator's rule at run time: no accounting, no subagents. (NS5, NS8) The two reducers hand notifications of another thread or session to new children modules, which persist a journal event when a child starts and ends and a throttle mark when a child's error matches the marker table, and never change the parent's turn, report, deadline or outcome. (NS9) At the deadline each live child the protocol lets loom cancel is cancelled before the parent. (NS5, NS6) native_worker::index gives a unit's children line and its family record for the review brief; the scheduling report shows each native provider's subagent state, and for agy that its workers may still use subagents, counted in the unit's total.

        PUBLIC SURFACE (stubs and fields merged by the skeleton stages; exact text in the stage's skeleton-surface brief): NativeManifest.{subagents, subagents_off}; NativeEvent::Child { id, title, parent, live }; NativeChild and NativeUnitState.children; subagent_gate::{ProbeRecord, ProbeVerdict (Pass, Fail, NotRun), GateState, SubagentLaunch, record_path, load_record, save_record, installed_version, evaluate, decide, state, state_lines, launch_decision}; subagent_gate::void_record; subagent_probe::{run_probe, scrub_capture, ensure_probed, audit_unit}; ProbeFacts.{lives, unattributed}; machine::children and acp::children with their Children types; boundary::app_server_args(bool); native_worker::index::{children_line, family_record}; UserConfig::{native_codex_subagents, native_agy_subagents}; SchedulingReport.native_subagents. Fixtures: the reducers' test supports and constructed frames marked constructed, not observed.

        ORDER. The contract module lines and the empty contract files are the skeleton's. All six units start together.
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        INVARIANTS: one child, or children that never ran together, never pass the probe; a record of a real unit that no reported subagent accounts for turns its provider's subagents off and is never only a note; the audit never fails or delays a unit; without a passing record for its installed version, or with its key off, a Codex worker has no subagent tool and an agy worker gets the handshake frame of the stage base; the gate fails closed on every read error and never lets the key turn a failing provider on; a notification of another thread or session never changes the parent's turn, report, deadline or outcome and never produces a teardown; an error of a thread nobody announced changes nothing; live cancellable children are cancelled before the parent, and the emptiness proof still decides the release of ownership; a probe is started only by the daemon at a native unit's admission or by the user's command, never by a stage session and never by a status surface; no unit is delayed or failed by a probe; a run that got no answer is never a verdict and never replaces one; no paid run starts for an agy version whose program lacks the subagent update, except by the user's command; with the provider's key off neither the daemon nor the command starts a probe; what an earlier probe left is removed only when its processes are proven gone; the counts of one agy usage event are disjoint and sum to the call's total; loom writes a probe's files only under its home directory (the provider's own session files go where every worker's go) and keeps no unscrubbed path or id; no unit test runs a provider program or reads the operator's record; the scrub keeps an explicit null apart from an absent key.

        INTEGRITY: expected events. machine/tests.rs: notification_for_another_thread_is_ignored is renamed notification_for_another_thread_changes_no_parent_state and two of its assertions change from no action to one child event. boundary/codex_home_tests.rs: argv_disables_multi_agent expects the new off list. Paste this paragraph into every reviewer prompt.

        SIZE: about 90 minutes with one review round (six units side by side, the longest about 40; compile and seams 5, logic probe 10, review 15, fixes 10, gate 10). About 1,225 lines added outside tests.

        OPERATOR CHECKS AFTER THE INSTALL are in the skeleton-surface brief, under that heading; integration-verify records that they remain to do.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: s1-launch-switch
          owns: ["loom/src/native_worker/boundary/mod.rs", "loom/src/native_worker/boundary/app_server_args_tests.rs", "loom/src/native_worker/boundary/codex_home_tests.rs", "loom/src/native_worker/acp/wire.rs", "loom/src/native_worker/acp/wire_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-subagents/s1-launch-switch.md"
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::app_server_args_tests"
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::codex_home_tests::argv_disables_multi_agent"
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp::wire"
        - id: s2-codex-children
          owns: ["loom/src/native_worker/machine/children.rs", "loom/src/native_worker/machine/children_tests.rs", "loom/src/native_worker/machine/tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-subagents/s2-codex-children.md"
          lane: "codex sol"
          facts: {settled: false, mechanical: false, risk: "cross-module"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::machine"
          why: "reducer state over child-thread notifications that no capture shows, beside the parent's interrupt and hand-off state"
        - id: s3-agy-children
          owns: ["loom/src/native_worker/acp/children.rs", "loom/src/native_worker/acp/children_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-subagents/s3-agy-children.md"
          lane: "agy neon"
          facts: {settled: false, mechanical: false, risk: "cross-module"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp"
          why: "protocol drafts with no capture, and the rule that keeps per-call usage from counting a call twice"
        - id: s4-gate
          owns: ["loom/src/native_worker/subagent_gate.rs", "loom/src/native_worker/subagent_gate_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-subagents/s4-gate.md"
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "security"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::subagent_gate"
          why: "it decides when the boundary launch changes; a verdict that passes on an error turns unproven provider behaviour on for every worker"
        - id: s5-probe
          owns: ["loom/src/native_worker/subagent_probe.rs", "loom/src/native_worker/subagent_probe/scrub.rs", "loom/src/native_worker/subagent_probe/background.rs", "loom/src/native_worker/subagent_probe_tests.rs", "loom/src/commands/subagents/probe.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-subagents/s5-probe.md"
          lane: "opus"
          facts: {settled: false, mechanical: false, risk: "security"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::subagent_probe"
            - "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::probe"
          why: "it starts a real provider through the real boundary and supervisor outside a stage, and its scrub decides what provider traffic is written to disk"
        - id: s6-family-status
          owns: ["loom/src/native_worker/index_children.rs", "loom/src/native_worker/index_children_tests.rs", "loom/src/orchestrator/scheduling_report_subagents.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-subagents/s6-family-status.md"
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib native_worker::index"
      before_stage:
        - command: "rg -qF 'mod children' loom/src/native_worker/machine/mod.rs"
          description: "the skeleton declared the children module of the Codex reducer"
        - command: "rg -qF 'Child {' loom/src/native_worker/model.rs"
          description: "the skeleton merged the journal event of a child"
      after_stage:
        - command: "rg -qF 'fn app_server_args' loom/src/native_worker/boundary/mod.rs"
          description: "the Codex launch arguments depend on the gate"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::launch_switch_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["launch_off_disables_subagents ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::boundary::codex_home_tests::argv_disables_multi_agent"
          timeout_secs: 1200
          stdout_contains: ["argv_disables_multi_agent ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp::wire"
          timeout_secs: 1200
          stdout_contains: ["agy_handshake_off_is_todays ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::machine"
          timeout_secs: 1200
          stdout_contains: ["foreign_thread_noise_changes_nothing ... ok", "child_thread_start_end_journaled ... ok", "child_throttle_marks_without_ending ... ok", "deadline_interrupts_live_children_first ... ok", "notification_for_another_thread_changes_no_parent_state ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::acp"
          timeout_secs: 1200
          stdout_contains: ["agy_child_journaled_unknown_kinds_ignored ... ok", "agy_own_per_call_usage_counted_once ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::subagent_gate"
          timeout_secs: 1200
          stdout_contains: ["gate_fails_closed ... ok", "a_hidden_child_record_fails_the_gate ... ok", "children_that_did_not_run_together_fail_the_gate ... ok", "a_voided_record_keeps_subagents_off ... ok", "no_record_runs_no_program ... ok", "the_agy_line_states_the_limit ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::subagent_probe"
          timeout_secs: 1200
          stdout_contains: ["scrub_drops_paths_keeps_forms ... ok", "an_unattributed_record_of_a_real_unit_voids_the_record ... ok", "a_probe_is_due_once_per_version ... ok", "a_run_that_did_not_succeed_is_not_evaluated ... ok", "a_program_without_the_update_name_has_no_reporting ... ok", "a_probe_needs_its_key_and_its_lock ... ok", "one_launch_per_version_and_a_retry_after_six_hours ... ok", "only_a_released_run_is_swept ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::probe"
          timeout_secs: 1200
          stdout_contains: ["a_stage_session_is_refused ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib native_worker::index"
          timeout_secs: 1200
          stdout_contains: ["the_family_record_names_every_child ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::scheduling_report"
          timeout_secs: 1200
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "loom/src/native_worker/boundary/mod.rs"
        - "loom/src/native_worker/boundary/app_server_args_tests.rs"
        - "loom/src/native_worker/boundary/codex_home_tests.rs"
        - "loom/src/native_worker/acp/wire.rs"
        - "loom/src/native_worker/acp/wire_tests.rs"
        - "loom/src/native_worker/machine/children.rs"
        - "loom/src/native_worker/machine/children_tests.rs"
        - "loom/src/native_worker/machine/tests.rs"
        - "loom/src/native_worker/acp/children.rs"
        - "loom/src/native_worker/acp/children_tests.rs"
        - "loom/src/native_worker/subagent_gate.rs"
        - "loom/src/native_worker/subagent_gate_tests.rs"
        - "loom/src/native_worker/subagent_probe.rs"
        - "loom/src/native_worker/subagent_probe/scrub.rs"
        - "loom/src/native_worker/subagent_probe/background.rs"
        - "loom/src/native_worker/subagent_probe_tests.rs"
        - "loom/src/commands/subagents/probe.rs"
        - "loom/src/native_worker/index_children.rs"
        - "loom/src/native_worker/index_children_tests.rs"
        - "loom/src/orchestrator/scheduling_report_subagents.rs"
        - "loom/src/native_worker/boundary/launch_switch_contract_tests.rs"
        - "loom/src/native_worker/acp/wire_contract_tests.rs"
        - "loom/src/native_worker/machine/children_contract_tests.rs"
        - "loom/src/native_worker/acp/children_contract_tests.rs"
        - "loom/src/native_worker/subagent_gate_contract_tests.rs"
        - "loom/src/native_worker/subagent_probe_contract_tests.rs"
        - "loom/src/native_worker/index_children_contract_tests.rs"
      artifacts:
        - "loom/src/native_worker/subagent_gate.rs"
        - "loom/src/native_worker/subagent_probe.rs"
        - "loom/src/native_worker/subagent_probe/background.rs"
        - "loom/src/native_worker/subagent_probe/scrub.rs"
        - "loom/src/commands/subagents/probe.rs"
        - "loom/src/native_worker/boundary/mod.rs"
        - "loom/src/native_worker/acp/wire.rs"
        - "loom/src/native_worker/machine/children.rs"
        - "loom/src/native_worker/acp/children.rs"
        - "loom/src/native_worker/index_children.rs"
        - "loom/src/orchestrator/scheduling_report_subagents.rs"
      reachable:
        - symbol: "scrub_capture"
          from: "run_probe"
          description: "the probe scrubs the capture it stores"
      consumer_deferred: "launch_decision is called from the native admission of stage native-lane, and family_record and state_lines from stage dispatch; both run beside this stage and integration-verify proves the calls."
      wiring:
        - source: "loom/src/commands/subagents/probe.rs"
          pattern: "run_probe("
          literal: true
          description: "the probe command runs the probe"
        - source: "loom/src/native_worker/subagent_gate.rs"
          pattern: "subagent_probe::ensure_probed("
          literal: true
          description: "the launch decision starts the background probe"
        - source: "loom/src/native_worker/subagent_probe.rs"
          pattern: "void_record("
          literal: true
          description: "the audit of a real unit voids the provider's record"
        - source: "loom/src/native_worker/subagent_probe/background.rs"
          pattern: "holds_subagent_reporting("
          literal: true
          description: "the background start looks at the agy program before a paid run"
      contracts:
        - id: launch-off-disables-subagents
          file: "loom/src/native_worker/boundary/launch_switch_contract_tests.rs"
          test: "native_worker::boundary::launch_switch_contract_tests::launch_off_disables_subagents"
          scenario: "app_server_args(false) holds -c followed by agents.enabled=false, --disable multi_agent and --disable multi_agent_v2, and no --enable; app_server_args(true) holds -c followed by agents.enabled=true and no --disable; both start with app-server and end with --listen stdio://; the Codex launch built with the flag off carries the off list"
          rejects: "a launch that ignores the flag, or an off form that disables only the feature multi_agent, so a worker whose provider's probe did not pass still has the subagent tools"
        - id: agy-handshake-off-is-todays
          file: "loom/src/native_worker/acp/wire_contract_tests.rs"
          test: "native_worker::acp::wire_contract_tests::agy_handshake_off_is_todays"
          scenario: "initialize with the flag off equals the frame of the stage base exactly (protocol version 1, empty client capabilities); with the flag on only the client capabilities differ and the version is still 1; an agy machine built with subagents off sends the off frame at start"
          rejects: "a capability sent regardless of the gate, or a move to protocol version 2"
        - id: foreign-thread-noise-changes-nothing
          file: "loom/src/native_worker/machine/children_contract_tests.rs"
          test: "native_worker::machine::children_contract_tests::foreign_thread_noise_changes_nothing"
          scenario: "the machine in a turn on thread th-1 (precondition: on_notification returns early unless a turn is running); item/completed, item/started and an unknown method naming thread th-c each give no action; a parent message followed by the parent's completed turn gives the report of the parent's text only and a teardown Succeeded; and, in the same test, turn/started for th-c gives exactly one Child event, so the test fails on a children module that does nothing"
          rejects: "a child's text in the unit's report, or a child recorded on a notification that is no child event"
        - id: child-thread-start-end-journaled
          file: "loom/src/native_worker/machine/children_contract_tests.rs"
          test: "native_worker::machine::children_contract_tests::child_thread_start_end_journaled"
          scenario: "in a turn on th-1: turn/started for th-c gives one Child event with live true, a repeat gives none, turn/completed for th-c gives one with live false; the machine is not finished, and the parent's completed turn tears down Succeeded"
          rejects: "the unit ending on a child's turn, or the parent taking the child's turn for its own"
        - id: child-throttle-marks-without-ending
          file: "loom/src/native_worker/machine/children_contract_tests.rs"
          test: "native_worker::machine::children_contract_tests::child_throttle_marks_without_ending"
          scenario: "the children module driven with a classifier that matches \"429\": a known child's failed turn with that text gives a throttle mark and the child's end and no teardown; an error notification of a known child with willRetry true, null and absent gives a mark with will_retry true, false and false; an error of a thread nobody announced gives no action"
          rejects: "a mark for an unknown thread, a dropped will_retry, or a teardown on a child's error"
        - id: deadline-interrupts-live-children-first
          file: "loom/src/native_worker/machine/children_contract_tests.rs"
          test: "native_worker::machine::children_contract_tests::deadline_interrupts_live_children_first"
          scenario: "in a turn on th-1 with a live child turn on th-c (precondition: the deadline acts only in a turn that is not closing): the deadline sends turn/interrupt for the child before the one for the parent, then arms the grace"
          rejects: "an interrupt of the parent only, or the reverse order"
        - id: agy-child-journaled-unknown-kinds-ignored
          file: "loom/src/native_worker/acp/children_contract_tests.rs"
          test: "native_worker::acp::children_contract_tests::agy_child_journaled_unknown_kinds_ignored"
          scenario: "the agy machine running with its session set; updates of kinds plan and an unknown kind, and a usage_update that carries no usage of the turn, give no action; a subagent_update with a title, with a null title and with no title each give a Child event; text of a child session never reaches the report; a subagent_update on that child's own stream for a second id gives a Child event whose parent is the first child, and one on the stream of an unknown session gives no action"
          rejects: "a child's text in the report, a record on an unknown kind, or a subagent of a subagent that is dropped"
        - id: agy-own-per-call-usage-counted-once
          file: "loom/src/native_worker/acp/children_contract_tests.rs"
          test: "native_worker::acp::children_contract_tests::agy_own_per_call_usage_counted_once"
          scenario: "a per-call usage row of the worker's own session during a prompt, then the prompt's answer with its end-of-turn usage: exactly one Usage event for that prompt, with no child; a per-call row of a child session gives a Usage event that names the child, and with a total of 21000, an input of 18000 that includes 12000 cached reads and an output of 3000 that event holds input 6000, cache read 12000 and output 3000; with no per-call row the answer's usage still gives one event; the turn's cumulative usage_update snapshots and a per-call row of the same calls, in both orders, followed by the answer: the Usage events of that prompt that name no child sum to the turn's figure once"
          rejects: "a call counted twice, cached input counted once in the input and once beside it, or the end-of-turn figure lost when the per-call form is absent"
        - id: gate-fails-closed
          file: "loom/src/native_worker/subagent_gate_contract_tests.rs"
          test: "native_worker::subagent_gate_contract_tests::gate_fails_closed"
          scenario: "evaluate and decide over constructed facts, each a family of two children that ran together with one thing changed: a capture with no child fails; a capture with one child fails; a child with a start and no end fails; one token figure for the family with no per-child split fails; a passing record with the user's key off gives off; no record gives off with a reason that starts with \"no probe yet\"; a record of another provider version gives off; a failing record with the key on stays off; a record that reads NotRun gives off"
          rejects: "a key that turns a failing provider on, or a pass without per-child tokens"
        - id: scrub-drops-paths-keeps-forms
          file: "loom/src/native_worker/subagent_probe_contract_tests.rs"
          test: "native_worker::subagent_probe_contract_tests::scrub_drops_paths_keeps_forms"
          scenario: "a constructed provider log with absolute paths, ids, a thread id, a session id, a title that is an explicit null and a record with the title key absent: after scrub_capture no path and no id remains, one id maps to one placeholder throughout, the null is still a null and the absent key is still absent"
          rejects: "a capture that leaks a path or an id, or a scrub that turns a null into an absent field"
        - id: a-hidden-child-record-fails-the-gate
          file: "loom/src/native_worker/subagent_gate_contract_tests.rs"
          test: "native_worker::subagent_gate_contract_tests::a_hidden_child_record_fails_the_gate"
          scenario: "evaluate over a family of two children of the worker that ran at the same time and ended, with their own token figures: with no unattributed record it returns no reason; with one record that belongs to neither the worker nor a journalled child it returns a reason that names the count; with the unattributed set unknown it returns the reason that the probe cannot tell"
          rejects: "a verdict that passes a provider whose children are partly hidden, or one that treats cannot tell as complete"
        - id: children-that-did-not-run-together-fail-the-gate
          file: "loom/src/native_worker/subagent_gate_contract_tests.rs"
          test: "native_worker::subagent_gate_contract_tests::children_that_did_not_run_together_fail_the_gate"
          scenario: "evaluate over two children, each with its own token figures and nothing unattributed, told apart only by the order of their events: started and ended with an overlap, it returns no reason; the second started after the first ended, it returns a reason that says none ran at the same time; both running together but the second started by the first, the same reason; the second with an end and no start, a reason that names its start; the first ended, running again and never ended, a reason that names its end"
          rejects: "a verdict that counts children and never looks at when they ran, or one that takes a first end as final"
        - id: a-probe-needs-its-key-and-its-lock
          file: "loom/src/native_worker/subagent_probe_contract_tests.rs"
          test: "native_worker::subagent_probe_contract_tests::a_probe_needs_its_key_and_its_lock"
          scenario: "a redirected user directory: with native.codex_subagents false in its configuration, run_probe for codex returns an error that names the key and creates no native-probes directory; with the key on, an exclusive lock held through another open file on native-probes/codex.lock and a run directory of an earlier probe with a file in it, run_probe returns an error that says a probe is already running, and the directory and its file are still there"
          rejects: "a manual probe that ignores the key the user set, runs beside the daemon's, or erases the evidence of a run that still goes on"
        - id: a-voided-record-keeps-subagents-off
          file: "loom/src/native_worker/subagent_gate_contract_tests.rs"
          test: "native_worker::subagent_gate_contract_tests::a_voided_record_keeps_subagents_off"
          scenario: "a passing record for the installed version with the key on: decide gives on; after void_record with a reason that names a unit and a stage, decide gives off with that reason and state reads off; void_record with no record writes nothing and returns Ok"
          rejects: "a void that leaves the provider on, or one that the key or an old passing record can undo"
        - id: an-unattributed-record-of-a-real-unit-voids-the-record
          file: "loom/src/native_worker/subagent_probe_contract_tests.rs"
          test: "native_worker::subagent_probe_contract_tests::an_unattributed_record_of_a_real_unit_voids_the_record"
          scenario: "a redirected user directory with a passing agy record; a work root with one agy unit whose manifest has subagents on, whose journal names child c1, and whose provider log holds frames of the parent's session, of c1 and of a third session: after audit_unit the record's verdict is fail and its reason names the unit and the stage; the same unit with subagents off, one whose log holds only the family, and one beside a sibling unit whose own log names other sessions leave the record unchanged"
          rejects: "an audit that notes a hidden child and leaves the provider on, or one that reads a sibling or an unrelated record as hidden"
        - id: the-family-record-names-every-child
          file: "loom/src/native_worker/index_children_contract_tests.rs"
          test: "native_worker::index_children_contract_tests::the_family_record_names_every_child"
          scenario: "a unit state with two children, one ended with a title and one still live without one, and a list of changed paths the unit owns: family_record returns a text under the heading for the unit's subagents that names both children with their states, the title where there is one, and the changed paths; a state with no child returns None"
          rejects: "a record that leaves a child out or says nothing of what the unit changed, so that a reviewer cannot know a subagent wrote it"

    - id: native-subagent-tokens
      name: "Native subagents: their tokens are counted"
      summary: "Counts the tokens of a native worker's subagents wherever a native worker's tokens are counted: the live flow, loom usage and the job views. A child is counted for a unit only when the unit's own journal names it, a fork that replays its parent's history is not counted twice, and a child with no figures is shown as not reported."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["queue-skeleton", "native-skeleton"]
      description: |
        Decision NS7 of common.md, with NS2 for what the gate requires of a provider's token figures. Read doc/plans/briefs/native-units-and-admission/common.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.
        Contract session: write the contracts as an agent team, one teammate per contract file; you write the shared harness first, settle conflicts between teammates, and run the single freeze.

        CONTRACTS BUILD AT THE BASE (rule 12 of common.md): every contract compiles in a checkout of this stage's base and fails there by assertion or by a stub's panic; it names nothing this stage adds and reads a new record field from the stored file.

        WHAT CHANGES. At the stage base one rollout file per Codex worker is counted, matched by the thread id in its file name, in the live flow (loom/src/tokens/discover.rs) and in scoped loom usage (loom/src/commands/usage/codex_scope.rs), which drops every other rollout as foreign. On Linux the Codex sessions directory is the host's, shared by every worker, so no directory tells whose a rollout is. After this stage a rollout also counts for a unit when its thread id is a child the unit's own journal names (NativeUnitState.children), and only its rows from the child's journalled start on: a child rollout that replays the parent's history is not counted twice. One rule, tokens::children::replayed, compares the two times at full precision for the live flow, the probe and loom usage (CodexLine::TokenCount keeps the row's full time for it), and the cutoff is set again from the source on every pass, so a resumed checkpoint keeps it. tokens::children::child_tokens gives a unit's children with their figures or with reported false, never a zero that stands for missing; tokens::children::unreported_units counts the units of a run whose children reported none, for the statistics record. Scoped loom usage keeps a child's rows, drops its replay, and prints a note with the count of children that reported no token figures, in the report of their own provider, which then reads partial (at the stage base the printed report holds reason codes only, so commands/usage/provider_report.rs gains the note rows). Figures loom cannot attribute are shown, never dropped: tokens::children::foreign_rollouts gives the probe and the audit of a real unit the rollouts of the worker's own session tree (the session_id of their first row is the worker's thread) that are neither the worker nor a journalled child (unknown when it cannot tell), and scoped loom usage prints the rows and tokens of rollouts written in a stage worktree that belong to no unit or reported subagent. The agy usage events of a child (written by stage native-subagents) carry the child's id and join the same flow. The form of a Codex child's rollout was read on 2026-12-23 in files Codex 0.163 to 0.179 wrote (b1's brief states it): the replayed history of a child that inherits it holds no token figures, and the parent's session_meta is its second row, which commands/usage/codex_provider.rs must not read as a conflict. The form of a child's agy usage event is known from documentation only: its fixtures are marked constructed and carry present, explicit-null and absent forms.

        PUBLIC SURFACE (stubs merged by the skeleton stages; exact text in the skeleton-surface brief of stage native-subagents): tokens::children::{ChildTokens, child_threads_in, child_tokens, unreported_units, foreign_rollouts}; NativeUsage.child; NativeUnitState.children with each child's first_seen.

        ORDER. The contract module lines and the empty contract files are the skeleton's. b1-child-tokens runs first; b2-usage-scope starts when it returns.
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        INVARIANTS: a rollout counts for a unit only when its file name's thread id is the unit's thread or a child its own journal names; another worker's rollout and the user's own are never counted for a unit; a child's rows stamped before its journalled start never count; no call is counted twice; a child with no figures is reported false and shown as not reported; the totals of a unit with no children are what they were at the stage base.

        INTEGRITY: expected events. No test is deleted; the tests of discovery and of scoped usage keep their assertions for workers without children. loom/src/tokens/checkpoint_tests.rs, tracker_tests.rs and pass_memo_tests.rs gain the field not_before with the value None in each Source literal and no other change. loom/src/tokens/codex_line_tests.rs: three expected timestamps become full times of the same instants. loom/src/commands/usage/codex_scope_tests.rs and codex_provider_tests.rs gain the new fields, with their empty value, in each literal of StageThread, CodexScope::Threads and ScopeOutcome, and codex_provider_tests.rs two new tests; no assertion changes.

        SIZE: about 110 minutes with one review round, above the 90-minute target: b1 about 30 then b2 about 30, compile 5, logic probe 10, review 15, fixes 10, gate 10. The scope join reads what the discovery adds. About 285 lines added outside tests.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: b1-child-tokens
          owns: ["loom/src/tokens/children.rs", "loom/src/tokens/children_tests.rs", "loom/src/tokens/discover.rs", "loom/src/tokens/discover_children_tests.rs", "loom/src/tokens/discover_agy.rs", "loom/src/tokens/accumulate.rs", "loom/src/tokens/codex_line.rs", "loom/src/tokens/codex_line_tests.rs", "loom/src/tokens/source_read.rs", "loom/src/tokens/accumulate_children_tests.rs", "loom/src/tokens/checkpoint_tests.rs", "loom/src/tokens/tracker_tests.rs", "loom/src/tokens/pass_memo_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-subagents/tokens/b1-child-tokens.md"
          lane: "opus"
          facts: {settled: false, mechanical: false, risk: "cross-module"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib tokens::children"
            - "cargo test --manifest-path loom/Cargo.toml --lib tokens::discover"
            - "cargo test --manifest-path loom/Cargo.toml --lib tokens::accumulate"
            - "cargo test --manifest-path loom/Cargo.toml --lib tokens::codex_line"
          why: "an accounting reader over the shared Codex sessions tree: a wrong join counts another worker's or the user's rollouts, and a fork counts twice"
        - id: b2-usage-scope
          owns: ["loom/src/commands/usage/native_threads.rs", "loom/src/commands/usage/native_threads_children_tests.rs", "loom/src/commands/usage/codex_scope.rs", "loom/src/commands/usage/codex_scope_children_tests.rs", "loom/src/commands/usage/codex_scope_tests.rs", "loom/src/commands/usage/codex_provider.rs", "loom/src/commands/usage/codex_provider_tests.rs", "loom/src/commands/usage/provider.rs", "loom/src/commands/usage/provider_types.rs", "loom/src/commands/usage/completeness.rs", "loom/src/commands/usage/provider_report.rs", "loom/src/commands/usage/agy_provider.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/native-subagents/tokens/b2-usage-scope.md"
          after: ["b1-child-tokens"]
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "cross-module"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib commands::usage"
          why: "the scope join decides which rows of the shared store belong to a stage"
      before_stage:
        - command: "rg -qF 'pub fn child_tokens' loom/src/tokens/children.rs"
          description: "the skeleton merged the stub this stage fills"
      after_stage:
        - command: "rg -qF 'child_threads_in(' loom/src/tokens/discover.rs"
          description: "the live flow discovers a unit's child threads"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib tokens::"
          timeout_secs: 1200
          stdout_contains: ["second_workers_rollout_never_counted ... ok", "forked_child_replay_not_counted ... ok", "a_rollout_no_child_names_is_foreign_and_unknown_is_none ... ok", "a_restart_keeps_the_baseline ... ok", "a_resumed_checkpoint_keeps_the_cutoff ... ok", "a_replay_in_the_same_second_is_not_counted ... ok", "agy_child_usage_is_the_childs ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::usage"
          timeout_secs: 1200
          stdout_contains: ["scoped_usage_keeps_child_rows_drops_replay ... ok", "a_forked_childs_rows_keep_its_thread ... ok", "a_childs_replayed_rows_are_dropped_and_counted ... ok", "the_report_names_unreported_children_and_replay ... ok", "an_agy_child_without_figures_is_in_the_agy_report ... ok"]
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "loom/src/tokens/children.rs"
        - "loom/src/tokens/children_tests.rs"
        - "loom/src/tokens/discover.rs"
        - "loom/src/tokens/discover_children_tests.rs"
        - "loom/src/tokens/discover_agy.rs"
        - "loom/src/tokens/accumulate.rs"
        - "loom/src/tokens/codex_line.rs"
        - "loom/src/tokens/codex_line_tests.rs"
        - "loom/src/tokens/source_read.rs"
        - "loom/src/tokens/accumulate_children_tests.rs"
        - "loom/src/tokens/checkpoint_tests.rs"
        - "loom/src/tokens/tracker_tests.rs"
        - "loom/src/tokens/pass_memo_tests.rs"
        - "loom/src/commands/usage/native_threads.rs"
        - "loom/src/commands/usage/native_threads_children_tests.rs"
        - "loom/src/commands/usage/codex_scope.rs"
        - "loom/src/commands/usage/codex_scope_children_tests.rs"
        - "loom/src/commands/usage/codex_scope_tests.rs"
        - "loom/src/commands/usage/codex_provider.rs"
        - "loom/src/commands/usage/codex_provider_tests.rs"
        - "loom/src/commands/usage/provider.rs"
        - "loom/src/commands/usage/provider_types.rs"
        - "loom/src/commands/usage/completeness.rs"
        - "loom/src/commands/usage/provider_report.rs"
        - "loom/src/commands/usage/agy_provider.rs"
        - "loom/src/tokens/discover_children_contract_tests.rs"
        - "loom/src/commands/usage/codex_scope_children_contract_tests.rs"
      artifacts:
        - "loom/src/tokens/children.rs"
        - "loom/src/tokens/discover.rs"
        - "loom/src/tokens/accumulate.rs"
        - "loom/src/commands/usage/native_threads.rs"
        - "loom/src/commands/usage/codex_scope.rs"
        - "loom/src/commands/usage/codex_provider.rs"
        - "loom/src/commands/usage/completeness.rs"
        - "loom/src/commands/usage/provider_report.rs"
      wiring:
        - source: "loom/src/tokens/discover.rs"
          pattern: "child_threads_in("
          literal: true
          description: "the live token flow reads a unit's child threads"
        - source: "loom/src/commands/usage/native_threads.rs"
          pattern: "child_threads_in("
          literal: true
          description: "scoped usage reads a unit's child threads"
        - source: "loom/src/tokens/accumulate.rs"
          pattern: "replayed("
          literal: true
          description: "the live flow drops a child's replay by the shared cutoff"
        - source: "loom/src/commands/usage/codex_scope.rs"
          pattern: "replayed("
          literal: true
          description: "scoped usage drops a child's replay by the shared cutoff"
        - source: "loom/src/commands/usage/provider_report.rs"
          pattern: "notes("
          literal: true
          description: "the printed report names unreported children, replay and unattributed rows"
      contracts:
        - id: second-workers-rollout-never-counted
          file: "loom/src/tokens/discover_children_contract_tests.rs"
          test: "tokens::discover_children_contract_tests::second_workers_rollout_never_counted"
          scenario: "two stages, each with a session record (the precondition of discovery's stage set) and a seeded Codex invocation; stage a's journal holds thread-a and a child thread-a-c, stage b's holds thread-b; rollout files exist for thread-a, thread-a-c, thread-b and a thread-x no journal names: discovery gives three sources, the child's source carries stage a's unit, and thread-x is absent"
          rejects: "taking every rollout of the shared sessions tree, or attributing a child to another unit"
        - id: forked-child-replay-not-counted
          file: "loom/src/tokens/discover_children_contract_tests.rs"
          test: "tokens::discover_children_contract_tests::forked_child_replay_not_counted"
          scenario: "a child rollout whose rows stamped before the child's journalled start carry the parent's cumulative totals, the last of them one millisecond before that start: with the replay alone child_tokens gives the child as not reported with a total of 0 and the live flow counts nothing; after a real row five seconds past the start both give exactly its growth over the replay, also when the second pass of the live flow starts from the saved checkpoint, and child_tokens gives the number of replayed rows"
          rejects: "a fork that counts the parent's history a second time, a cutoff in whole seconds that lets a replay in the child's first second pass for a figure of its own, or a resume that forgets the cutoff"
        - id: scoped-usage-keeps-child-rows-drops-replay
          file: "loom/src/commands/usage/codex_scope_children_contract_tests.rs"
          test: "commands::usage::codex_scope_children_contract_tests::scoped_usage_keeps_child_rows_drops_replay"
          scenario: "the native threads of a stage with one child loaded, and the rollouts of the parent, of the child (its first row names the parent as forked_from_id, its second row is the parent's session_meta) and of a thread no journal names read by normalize_unclassified; the scope applied for that stage: the rows left are exactly the parent's rows and the child's rows after its start (its replay rows are gone, one of them stamped one millisecond before that start), and a row of a thread no journal names is counted foreign; the scope is built through the loader and the scope's own constructor, never by a literal of a type this stage widens"
          rejects: "a scope with no join for children, or replay rows counted as usage"
        - id: a-rollout-no-child-names-is-foreign-and-unknown-is-none
          file: "loom/src/tokens/discover_children_contract_tests.rs"
          test: "tokens::discover_children_contract_tests::a_rollout_no_child_names_is_foreign_and_unknown_is_none"
          scenario: "rollouts of the worker's thread, of a journalled child and of a third thread, each with the worker's thread as session_id in its first row and with a file name stamped 11 hours before since: foreign_rollouts for the worker's thread and that child returns exactly the third; without the worker's own rollout, or when its first row has no session_id, it returns None; a rollout of another session in the same working directory is ignored"
          rejects: "a completeness check that passes when a child is hidden, or one that reads cannot tell as nothing foreign"

    - id: doctrine
      name: "Doctrine: spawn what the queue names"
      summary: "Rewrites the instructions a stage session and a plan author read: the session spawns what the queue names and never picks a tier, a provider or a number of workers; the wave, staffing, native sizing, routing and native start text goes; the ladder, the ceilings and native subagents are stated as the daemon now applies them. Writes the list of what this plan leaves unread for the cleanup plan. Also adds the first tests that run the merged scheduler tick over everything the seven stages before it built."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      working_dir: "."
      dependencies: ["admission", "throttle-signals", "claude-units", "native-lane", "dispatch", "native-subagents", "native-subagent-tokens"]
      dependency_why:
        admission: "Its text quotes the shift threshold and its default, the three worker ceilings with 0 as none, and the back-off and grow-back after a throttle as that stage builds them."
        throttle-signals: "Its text says that a rate-limit, quota or overload response backs a provider off, which is the meaning that stage gives a lagging signal."
        claude-units: "Its text and its contract quote the queue watch with its exits, the one-line spawn format and the guard's rule, all output of that stage."
        native-lane: "Its text quotes the flags loom subagents start has after that stage, and its contract renders the signal against a command line without the removed flags."
        dispatch: "Its text quotes what the tick does with a failed attempt, a fix request and an exhausted unit, and its contract renders the units section on the queue file that stage writes."
        native-subagents: "Its text and the README quote loom subagents probe, the two native keys and the subagent states that stage prints."
        native-subagent-tokens: "Its text and the README quote that a child's tokens are counted with its unit and the line loom usage prints for a unit whose children reported no token figures."
      description: |
        Decisions DOC1 to DOC4 of common.md, with rule 2 for the stage's territory. Read doc/plans/briefs/native-units-and-admission/common.md and doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md in full first, then this stage's section of the plan (doc/plans/, by its heading).
        Use parallel subagents and skills to maximize performance.

        HOW THIS STAGE WORKS. It rewrites by sentinel. Each brief lists the phrases to find with rg -F across the surfaces and gives the replacement text in full; three earlier plans of the program rewrote the same surfaces, so every unit reads its surfaces at the stage base and anchors by sentinel, never by line number. Byte ceilings in the pin tests are set to the measured size after the edits. A literal block shared across surfaces changes in every surface in one unit. A unit reads help text and command output from the worktree's own build (cargo run --quiet --manifest-path loom/Cargo.toml -- <subcommand> --help), never from the installed loom. Generic surfaces name no tool, path or configuration only some projects have, and an example is given for at least three ecosystems.

        CONTRACTS BUILD AT THE BASE (rule 12 of common.md): every contract compiles in a checkout of this stage's base and fails there by assertion or by a stub's panic; it names nothing this stage adds and reads a new record field from the stored file.

        WHAT THE TEXT SAYS AFTER THIS STAGE. (DOC1) In a daemon-run stage the session runs loom subagents watch --queue; exit 0 lists the admitted units, each with the exact subagent_type, model, effort, description prefix and first prompt line; the session spawns each as named, in the background, in one message, and runs the watch again; exit 7 means the queue is drained; exit 8 means an entry needs a decision. The phrase "spawn what the queue names, as named" stands in the orchestration skill and in the stage signal. The session never picks a tier, a provider or a number of workers and never starts a native unit. For a review finding or a gate failure it writes a brief and runs loom subagents start --unit-id <id> --brief <path>; the daemon queues it on Claude; naming an exhausted unit's id takes that unit over. Explore, loom-logic-prober and loom-advisor spawns need no queue entry. Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents. (DOC3) No provider has a count bound by default; the daemon starts every ready unit; a rate-limit, quota or overload response backs a provider off and it grows back; a quota window past the shift threshold moves new eligible units to another licensed provider and stalls nothing; a ceiling per provider is the user's to set and 0 is none; no text promises a bound for the machine; a unit whose attempt a provider throttle ended is started again after 60 s, then 120 s. After the watch exits 7 the session spawns each re-review itself, briefed from loom stage review status; exit 8 also covers a unit the daemon cannot start. A stage without units has no native lane, and its signal says so. A program that cannot switch a worker's subagents off may still use them, counted in the unit's total. A unit starts on its lane; an own failure queues it one rung up on its own provider; it moves to another licensed provider only when its own has no room, shows the shift signal or is unavailable, at the equivalent rung and never at codex astra; a unit whose lane is unavailable and that no licensed provider can take runs on Claude; a top-rung failure is an exception; fixes go to Claude. A native worker's own subagents are on only for a provider whose probe passed (loom subagents probe --provider <codex|agy>); what they wrote is reviewed with the unit and their tokens are counted. For plan authors: a unit's lane is where it starts, the daemon decides when, after is the only order; no waves, no sizing of native jobs by a cap, no start commands in stage descriptions. (DOC2) Deleted or rewritten: every sentence, signal constant, golden fixture and README line on native start commands and their removed flags, the fixed caps, the fix-lane refusal, the Model Budget routing, the session-side fallback for an unavailable lane, the wave, staffing and native sizing text, and the watch text a standard stage no longer follows. Text an integration-verify or a knowledge stage still reads stays. (DOC4) One unit writes doc/evidence/execution-rebuild/cleanup/plan4-orphans.md from the merged tree: one row per item this plan leaves unread, with where it lives and the search that proves it.

        ORDER. Before anything starts the main agent removes the module lines of the two test files w3 deletes (routing_signal_contract_tests and effort_doctrine_contract_tests).
        CONTRACT WRITER: the module line and the file of this stage's contract file are the skeleton's. Write its ten contracts exactly as doctrine/w6-contracts-and-ceilings.md, section The contract file, specifies them. No main agent or worker creates, empties or edits that file. Wave one, one message: w1-orchestration-skill, w2-template, w3-signal-text, w4-plan-writer, w7-live-tick. w7 writes no doctrine text and shares no file with the others.
        LIVE TICK (w7-live-tick). The seven stages before this one tested their halves against stubs and a fake, and this is the first worktree that holds all of them. w7 writes loom/src/orchestrator/core/unit_dispatch/live_tick_tests.rs: the real tick over the real ports, with the queue, the admission file, the native journal, the review store and the statistics archive on disk; only the installed provider programs, the provider's stream and the stage session are scripted. Three tests: an unavailable lane falls back to Claude and the shift is counted once in waits.json, the archived record and the figure; a running Codex unit's retried throttle cuts that provider's limit once, also after a daemon restart; an agy unit's subagent reaches the review brief, and its missing token figures reach the statistics record. They are no contracts: they pass where the merged stages agree. A failure is a defect of the merge: have a loom-software-engineer fix worker (a senior engineer when the cause is unclear) correct the file that holds it, whichever earlier stage wrote it, run that file's own tests, and name file and defect in your final report; never weaken the test. Wave two, when wave one has returned: w5-readme-agents-orphans, w6-contracts-and-ceilings.
        STAFFING: start codex and agy units with loom subagents start at --effort high (codex sol gpt-6.2-sol, codex terra gpt-6.1-terra, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path; spawn opus units by agent type loom-senior-software-engineer. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a native unit's code goes to a loom-software-engineer fix worker.

        INVARIANTS: no surface tells a session to start a native unit, to pick a tier, a provider or a number of workers, or to name a model or an effort; the one start form is the fix request; no text promises a bound on running workers or on a machine; the ladder text agrees on every surface that carries it; the two pinned literal blocks of the orchestration skill stay byte copies of their pin tests; the signal prefixes keep their byte ceilings; the text an integration-verify or a knowledge stage session follows for its own workers survives; the phrases an earlier plan's doctrine contract requires (the floor lanes with luna for mechanical work only, the four Codex rungs in order, one rung up) are kept.

        INTEGRITY: expected events. Pin tests change with the text they pin: tests_doctrine.rs (three tests deleted and one edited: the pinned block no longer names model ids), tests_doctrine_blocks.rs and tests_doctrine_waiting.rs (the two literals), effort_doctrine_contract_tests.rs (deleted: a contract of an earlier plan on text that is gone), tests_doctrine_gate.rs (one test deleted), tests_guidance_manifest.rs (one frozen line), units_section_tests.rs (one assertion added), exit_doctrine_contract_tests.rs (its prefix ceiling, only when the measured prefix moved), loom/src/codex/limits_contract_tests.rs (its finder no longer uses a removed flag), the golden fixtures and codex_golden_tests.rs, agy_tests.rs, agy_lane_contract_tests.rs (two tests rewritten, two deleted, five digest pairs recomputed), native_doctrine_contract_tests.rs, allocation_contract_tests.rs and tests_cache.rs (needles), exploration_doctrine_contract_tests.rs and agy_doctrine_contract_tests.rs (surfaces and needles), tests_size.rs and delegation_doctrine_contract_tests.rs (ceilings to the measured sizes), hooks_spawn_guard_codex.rs (the refusal text). Deleted: routing_signal_contract_tests.rs and format/codex_native.rs with its tests. Paste this paragraph into every reviewer prompt.

        SIZE: about 105 minutes with one review round, above the 90-minute target: two waves of about 30 minutes (the contracts and the ceilings can only be written against the final wording of wave one), review 15, fixes 10, gate 10, compile 5. w7 (30) runs beside wave one. Seven units, one more than the usual six: w7 is the merged run and shares no file or subject with the text units. About 190 lines added and 520 deleted outside tests.

        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
      units:
        - id: w1-orchestration-skill
          owns: ["skills/loom-orchestration/SKILL.md", "loom/src/orchestrator/signals/tests_doctrine_blocks.rs", "loom/src/orchestrator/signals/tests_doctrine.rs", "loom/src/orchestrator/signals/tests_doctrine_waiting.rs", "loom/src/orchestrator/signals/units_section.rs", "loom/src/orchestrator/signals/units_section_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/doctrine/w1-orchestration-skill.md"
          lane: "codex sol"
          facts: {settled: false, mechanical: false, risk: "cross-module"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine"
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_doctrine_waiting"
          why: "two literal blocks change byte for byte in the skill and in their pin tests, against text three plans edited"
        - id: w2-template
          owns: ["CLAUDE.md.template", "loom/src/orchestrator/signals/tests_guidance_manifest.rs", "loom/src/codex/limits_contract_tests.rs", "loom-hooks/_spawn_policy.sh", "loom/tests/integration/hooks_spawn_guard_codex.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/doctrine/w2-template.md"
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_guidance_manifest"
            - "cargo test --manifest-path loom/Cargo.toml --lib codex::limits_contract_tests"
        - id: w3-signal-text
          owns: ["loom/src/orchestrator/signals/format/native_doctrine.rs", "loom/src/orchestrator/signals/format/codex.rs", "loom/src/orchestrator/signals/format/codex_native.rs", "loom/src/orchestrator/signals/format/agy.rs", "loom/src/orchestrator/signals/format/sections/semi_stable.rs", "loom/src/orchestrator/signals/format/fixtures/codex_native_only.txt", "loom/src/orchestrator/signals/format/fixtures/codex_native_codex_first.txt", "loom/src/orchestrator/signals/format/fixtures/codex_native_claude_first.txt", "loom/src/orchestrator/signals/format/fixtures/codex_unavailable.txt", "loom/src/orchestrator/signals/format/codex_golden_tests.rs", "loom/src/orchestrator/signals/format/agy_tests.rs", "loom/src/orchestrator/signals/native_doctrine_contract_tests.rs", "loom/src/orchestrator/signals/agy_lane_contract_tests.rs", "loom/src/orchestrator/signals/allocation_contract_tests.rs", "loom/src/orchestrator/signals/tests_cache.rs", "loom/src/orchestrator/signals/routing_signal_contract_tests.rs", "loom/src/models/stage/implementers.rs", "loom/src/orchestrator/signals/effort_doctrine_contract_tests.rs", "loom/src/orchestrator/signals/tests_doctrine_gate.rs", "loom/src/orchestrator/signals/format/helpers.rs", "loom/src/orchestrator/signals/types.rs", "loom/src/orchestrator/signals/generate.rs", "loom/src/orchestrator/signals/recovery_sections.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/doctrine/w3-signal-text.md"
          lane: "agy neon"
          facts: {settled: false, mechanical: false, risk: "cross-module"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format"
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::agy_lane_contract_tests"
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::native_doctrine_contract_tests"
          why: "a shared text template collapses, a module is deleted, and fixtures and digests are recomputed against a base other plans edited"
        - id: w4-plan-writer
          owns: ["skills/loom-plan-writer/SKILL.md", "skills/loom-plan-writer/references/codex-implementers.md", "skills/loom-plan-writer/references/agy-implementers.md", "skills/loom-plan-writer/references/parallelization.md", "skills/loom-plan-writer/references/stage-sizing.md", "skills/loom-plan-writer/references/authoring-detail.md", "loom/tests/routing_guidance_contracts.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/doctrine/w4-plan-writer.md"
          lane: "agy neon"
          facts: {settled: false, mechanical: false, risk: "none"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts"
          why: "six prose files rewritten sentence by sentence against wording two earlier plans changed, with pinned phrases that must survive"
        - id: w5-readme-agents-orphans
          owns: ["README.md", "agents/loom-lead-engineer.md", "doc/evidence/execution-rebuild/cleanup/plan4-orphans.md"]
          brief: "doc/plans/briefs/native-units-and-admission/doctrine/w5-readme-agents-orphans.md"
          after: ["w1-orchestration-skill", "w2-template", "w3-signal-text", "w4-plan-writer"]
          lane: "agy helium"
          facts: {settled: true, mechanical: true, risk: "none"}
          check:
            - "web/node_modules/.bin/markdownlint-cli2 README.md"
        - id: w6-contracts-and-ceilings
          owns: ["loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs", "loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs", "loom/src/orchestrator/signals/tests_size.rs", "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs", "loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/doctrine/w6-contracts-and-ceilings.md"
          after: ["w1-orchestration-skill", "w2-template", "w3-signal-text", "w4-plan-writer"]
          lane: "codex sol"
          facts: {settled: false, mechanical: false, risk: "cross-module"}
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size"
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::delegation_doctrine_contract_tests"
          why: "the pin edits across surfaces and the two ceilings can only be made against the final wording of the other units"
        - id: w7-live-tick
          owns: ["loom/src/orchestrator/core/unit_dispatch.rs", "loom/src/orchestrator/core/unit_dispatch/live_tick_tests.rs"]
          brief: "doc/plans/briefs/native-units-and-admission/doctrine/w7-live-tick.md"
          lane: "opus"
          facts: {settled: true, mechanical: false, risk: "concurrency"}
          why: "the first run of the merged tick over the code of six stages, across a daemon restart; a failure has to be traced to the seam that holds the defect"
          check:
            - "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch"
      before_stage:
        - command: "rg -qF 'fn run_queue' loom/src/commands/subagents/wait"
          description: "the queue watch the text quotes is merged"
        - command: "rg -qF 'loom subagents start --provider' skills/loom-orchestration/SKILL.md README.md"
          description: "the retired start form is still on the surfaces this stage rewrites"
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-run"
          timeout_secs: 1800
          description: "the seven merged stages compile together"
      after_stage:
        - command: "rg -qF 'spawn what the queue names, as named' skills/loom-orchestration/SKILL.md"
          description: "the orchestration skill carries the queue sentence"
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::native_units_doctrine_contract_tests"
          timeout_secs: 1200
          stdout_contains: ["queue_sentence_on_every_staffing_surface ... ok", "retired_start_commands_are_absent_from_every_surface ... ok", "native_sections_say_the_daemon_starts_every_unit ... ok", "unavailable_lane_leaves_the_placement_to_the_daemon ... ok", "ladder_paragraph_states_what_the_code_applies ... ok", "plan_writer_says_lane_start_and_after_order ... ok", "readme_documents_ceiling_keys_and_queue_watch ... ok", "template_carries_the_queue_needles ... ok", "lead_engineer_leaves_native_start_to_the_daemon ... ok", "no_surface_promises_a_machine_bound ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch"
          timeout_secs: 1200
          stdout_contains: ["an_unavailable_lane_shifts_once_into_the_archive_and_the_figure ... ok", "a_running_codex_retry_cuts_admission_once_across_a_restart ... ok", "a_childs_work_reaches_the_review_brief_and_the_statistics ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib codex::limits_contract_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard_codex"
          timeout_secs: 1800
        - "! rg -n -F -e 'start --provider' -e '32 queued' -e 'six workers' README.md"
        - "! rg -n -F -e 'start --provider' -e 'cap of 6' -e 'Up to 6' -e 'xhigh' -e '--after codex' skills/loom-plan-writer -g '!converting-worker-tables.md'"
        - "web/node_modules/.bin/markdownlint-cli2 README.md"
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
      files:
        - "skills/loom-orchestration/SKILL.md"
        - "loom/src/orchestrator/signals/tests_doctrine_blocks.rs"
        - "loom/src/orchestrator/signals/tests_doctrine.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_waiting.rs"
        - "loom/src/orchestrator/signals/units_section.rs"
        - "loom/src/orchestrator/signals/units_section_tests.rs"
        - "CLAUDE.md.template"
        - "loom/src/orchestrator/signals/tests_guidance_manifest.rs"
        - "loom/src/codex/limits_contract_tests.rs"
        - "loom-hooks/_spawn_policy.sh"
        - "loom/tests/integration/hooks_spawn_guard_codex.rs"
        - "loom/src/orchestrator/signals/format/native_doctrine.rs"
        - "loom/src/orchestrator/signals/format/codex.rs"
        - "loom/src/orchestrator/signals/format/codex_native.rs"
        - "loom/src/orchestrator/signals/format/agy.rs"
        - "loom/src/orchestrator/signals/format/sections/semi_stable.rs"
        - "loom/src/orchestrator/signals/format/fixtures/codex_native_only.txt"
        - "loom/src/orchestrator/signals/format/fixtures/codex_native_codex_first.txt"
        - "loom/src/orchestrator/signals/format/fixtures/codex_native_claude_first.txt"
        - "loom/src/orchestrator/signals/format/fixtures/codex_unavailable.txt"
        - "loom/src/orchestrator/signals/format/codex_golden_tests.rs"
        - "loom/src/orchestrator/signals/format/agy_tests.rs"
        - "loom/src/orchestrator/signals/native_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/agy_lane_contract_tests.rs"
        - "loom/src/orchestrator/signals/allocation_contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_cache.rs"
        - "loom/src/orchestrator/signals/routing_signal_contract_tests.rs"
        - "loom/src/orchestrator/signals/effort_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_doctrine_gate.rs"
        - "loom/src/orchestrator/signals/format/helpers.rs"
        - "loom/src/orchestrator/signals/types.rs"
        - "loom/src/orchestrator/signals/generate.rs"
        - "loom/src/orchestrator/signals/recovery_sections.rs"
        - "loom/src/models/stage/implementers.rs"
        - "skills/loom-plan-writer/SKILL.md"
        - "skills/loom-plan-writer/references/codex-implementers.md"
        - "skills/loom-plan-writer/references/agy-implementers.md"
        - "skills/loom-plan-writer/references/parallelization.md"
        - "skills/loom-plan-writer/references/stage-sizing.md"
        - "skills/loom-plan-writer/references/authoring-detail.md"
        - "loom/tests/routing_guidance_contracts.rs"
        - "README.md"
        - "agents/loom-lead-engineer.md"
        - "doc/evidence/execution-rebuild/cleanup/plan4-orphans.md"
        - "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/tests_size.rs"
        - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs"
        - "loom/src/orchestrator/signals/mod.rs"
        - "loom/src/orchestrator/core/unit_dispatch.rs"
        - "loom/src/orchestrator/core/unit_dispatch/live_tick_tests.rs"
      artifacts:
        - "loom/src/orchestrator/core/unit_dispatch/live_tick_tests.rs"
        - "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
        - "CLAUDE.md.template"
        - "skills/loom-orchestration/SKILL.md"
        - "skills/loom-plan-writer/SKILL.md"
        - "loom/src/orchestrator/signals/units_section.rs"
        - "loom/src/orchestrator/signals/format/native_doctrine.rs"
        - "doc/evidence/execution-rebuild/cleanup/plan4-orphans.md"
      wiring:
        - source: "loom/src/orchestrator/signals/units_section.rs"
          pattern: "spawn what the queue names, as named"
          literal: true
          description: "the stage signal carries the queue sentence"
        - source: "CLAUDE.md.template"
          pattern: "spawn what the queue names, as named"
          literal: true
          description: "the shipped template carries the queue sentence"
      contracts:
        - id: queue-sentence-on-every-staffing-surface
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::queue_sentence_on_every_staffing_surface"
          scenario: "the template, the orchestration skill and the rendered units section of a stage with two units (preconditions: the early returns of the render function) each hold \"spawn what the queue names, as named\"; the skill also holds the queue watch, its exits 7 and 8 and the fix request form"
          rejects: "a surface that kept the wave text"
        - id: retired-start-commands-are-absent-from-every-surface
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::retired_start_commands_are_absent_from_every_surface"
          scenario: "each retired phrase (built from parts so no phrase stands in the test file as one literal) is absent from the twelve doctrine files and from the six rendered native sections"
          rejects: "a partial deletion that leaves one surface telling a session to start a native unit"
        - id: native-sections-say-the-daemon-starts-every-unit
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::native_sections_say_the_daemon_starts_every_unit"
          scenario: "each rendering of the Codex and agy sections names the daemon as the starter, the fix request form and the probe, and holds none of the removed flags"
          rejects: "a section that gives the session a start command with a model"
        - id: unavailable-lane-leaves-the-placement-to-the-daemon
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::unavailable_lane_leaves_the_placement_to_the_daemon"
          scenario: "the renderings for an unavailable lane hold the reason and say the daemon moves the unit to another licensed provider or to Claude; they name no agent type for the session to spawn"
          rejects: "the session-side fallback that told the session which tier to spawn"
        - id: ladder-paragraph-states-what-the-code-applies
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::ladder_paragraph_states_what_the_code_applies"
          scenario: "the orchestration skill and the README hold the ladder, \"never at codex astra\", \"no provider has a count bound by default\", the ceiling keys and \"0 is none\""
          rejects: "ladder prose that still asks the session to apply it, or a text that names a default count"
        - id: plan-writer-says-lane-start-and-after-order
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::plan_writer_says_lane_start_and_after_order"
          scenario: "the plan-writer skill holds the sentences that a unit's lane is where it starts and that after is the only order, and the phrase of the earlier plan on luna; its references hold no effort above high"
          rejects: "a plan-writer that still teaches waves or a cap"
        - id: readme-documents-ceiling-keys-and-queue-watch
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::readme_documents_ceiling_keys_and_queue_watch"
          scenario: "the README holds each of the six keys this plan registers and ceilings.max_parallel, the queue watch, the probe line and its heading on admission and ceilings"
          rejects: "a settings list that omits a key"
        - id: template-carries-the-queue-needles
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::template_carries_the_queue_needles"
          scenario: "the template holds the queue sentence, the queue watch, the fix request form, \"the daemon starts each native unit\", \"1500 s deadline\", \"one rung up\" and the luna phrase of the earlier plan, and no longer holds the model flag of the removed start form"
          rejects: "a template row that tells the main agent to start workers"
        - id: lead-engineer-leaves-native-start-to-the-daemon
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::lead_engineer_leaves_native_start_to_the_daemon"
          scenario: "the lead engineer's agent text holds the new sentence on native units and lacks the old one"
          rejects: "an agent text that still tells a lead to ask for a native start"
        - id: no-surface-promises-a-machine-bound
          file: "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
          test: "orchestrator::signals::native_units_doctrine_contract_tests::no_surface_promises_a_machine_bound"
          scenario: "a scan of the doctrine files finds no \"at most <digits>\" with worker, unit or job among the next three words, none of \"per machine\" and \"on this machine at once\", and no \"machine-wide\" within 40 characters of worker, unit, job or ceiling"
          rejects: "a text that promises a bound loom does not hold"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Confirms on the merged tree that the unit queue, the admission rules, the throttle signals, the spawn guard's queue check, the daemon-side native admission, the dispatch tick, native subagents with their gate and accounting, and the new doctrine are wired into the running program, that no skeleton stub remains, that the full suite, lint and docs pass, and that reviewers found nothing open."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-concurrency", "loom-security-audit"]
      implementers: ["claude"]
      working_dir: "."
      dependencies: ["doctrine"]
      description: |
        Final verification of the plan (doc/plans/, the file named PLAN-native-units-and-admission, with IN_PROGRESS- in front once running). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        CONTEXT: read the plan (its stage sections), doc/plans/briefs/native-units-and-admission/common.md, loom memory show --all, and the knowledge sections the plan cites. This stage runs at the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        WHAT RUNS THIS STAGE: the installed loom, which predates this plan. This stage's own session is staffed and gated as the installed loom does it; the queue, the guard's queue check and the tick this plan builds are proven through the tests the acceptance names and through the worktree's own binary, never through this stage's own run.
        BUILD AND TEST (zero tolerance; nothing is pre-existing): every acceptance command below. Follow the stage signal's own gate text.
        STUBS: the search for "replaced by stage [a-z]" over loom/src and loom-hooks must find nothing; a hit names the stage whose body is missing. A test that quotes the bare phrase is no stub.
        LIVE TICK TESTS: stage doctrine wrote loom/src/orchestrator/core/unit_dispatch/live_tick_tests.rs (the real tick over the real ports, only the installed lanes and the provider scripted); its three tests run again here by name. Add one test to that file, on its fixture: a_claude_unit_runs_from_fill_to_drain (fill, place, the real token, commands::hook::unit_claim::decide on an Agent payload, a start row, a transcript and a handback for the unit and for each review entry, then ticks until the queue drains). It starts no provider process and no host job. A visibility that blocks one of these is widened; a test that cannot pass names a wiring defect to fix.
        WEB BUNDLE: the merged web sources are newer than the committed bundle, which loom/tests/web_bundle_fresh.rs checks. Before the suite run cd web && bun run build and commit web/dist.
        WIRED IN: the consumer-side calls the code stages could not prove while they ran side by side are this stage's: the tick calls the placement, the tick function of the admission state, the binding, the Claude throttle reader and the native admission; the native admission calls the subagent gate; the review brief reads the family record; the stage executor prints the subagent state lines; the statistics builder reads the count of units whose children reported no tokens. The reachable and wiring entries below carry them.
        CODE REVIEW: parallel loom-code-reviewer subagents, one per dimension. (1) Concurrency, with the loom-concurrency skill: the tick against session requests and hook claims on one queue (the stage admission lock taken before the queue lock everywhere), the claim by rename against two spawns, the binding and the give-back against a start that arrives late, check job ids across a daemon restart, a signal applied once across a restart, the native admission under the lock. (2) Security, with the loom-security-audit skill: the guard fails closed inside a daemon-run stage and changes nothing outside one; unit ids before they enter a path; no symlink followed at the queue, a token, a transcript, a brief or a probe record; provider text and transcript rows as untrusted input; the probe's scrub. (3) The operator's rule: search the diff for any default that holds work back (a count cap, a delay, a batch, a wait that the decisions file does not name) and for any place a quota reading stalls a unit or holds a limit down. (4) Any language: no decision, example or text depends on a toolchain, a repository layout or a machine; every doctrine example names at least three ecosystems. (5) Doctrine against code: every command and flag the rewritten text names resolves in the worktree's binary. Fix or dispute every finding; never defer one.
        LINE COUNT: report the lines this plan added and deleted outside tests, per stage and in total; no size bar binds the plan. The base is the first parent of the earliest merge commit of one of this plan's own code stages (queue-skeleton, native-skeleton, admission, throttle-signals, claude-units, native-lane, dispatch, native-subagents, native-subagent-tokens; the stage doctrine is left out of that list because an earlier plan of the program merged a stage of the same id, and its lines are in the diff from the base to HEAD all the same; find the merges with git log --merges --first-parent and the branch names loom/<stage-id>). Run git diff --no-renames --numstat <base>..HEAD -- loom/src loom/tests loom-hooks skills agents web/src CLAUDE.md.template README.md, and per stage the same over that stage's merge. Split each path into test and production by the rule of loom/tests/maintainability/scanner.rs (is_test_path, with its three production exceptions): read the function and apply it as written, never by a path pattern of your own. Record the per-stage and total numbers with loom memory note and state them in your final message. This stage runs the count itself because it reads git history; no acceptance criterion carries it.
        OPERATOR CHECKS: record in loom memory that four checks remain for the operator after the install: whether a Workflow agent's spawn reaches the spawn guard in a daemon-run stage (one ultracode stage with units, read the guard's answer); reading the result of the probe of native subagents that the daemon starts at each native provider's first unit (loom status and the record under loom's home directory), the first run with Claude units of each agent type (an alert that a worker could not be tied to its unit), and the first real throttle of a provider.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>; leave the rest pending.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file contradicted by the tree: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
          stdout_contains: ["twelve_independent_units_start_on_the_first_tick ... ok", "a_leading_signal_shifts_and_never_stalls ... ok", "a_restart_applies_no_signal_twice ... ok", "codex_retried_network_error_marks_nothing ... ok", "a_spawn_the_queue_does_not_name_is_denied ... ok", "concurrent_claims_admit_one_spawn ... ok", "each_agent_type_binds_by_prompt_head ... ok", "seven_units_of_one_stage_are_admitted ... ok", "own_failure_climbs_one_rung_on_each_ladder ... ok", "gate_fails_closed ... ok", "second_workers_rollout_never_counted ... ok", "wait_totals_reach_the_archive_and_the_figure ... ok", "queue_sentence_on_every_staffing_surface ... ok", "a_quiet_provider_recovers_by_time ... ok", "a_later_attempt_never_leaves_its_provider ... ok", "a_failure_is_charged_only_after_a_quiet_rerun ... ok", "a_voided_record_keeps_subagents_off ... ok", "pending_and_undecided_units_hold_the_gate ... ok", "a_unit_on_a_lane_that_cannot_start_runs_on_claude ... ok", "a_native_units_review_knows_what_its_subagents_did ... ok", "a_workers_spawn_is_refused_and_a_leads_passes ... ok", "worker_agent_types_have_no_spawn_tool ... ok", "a_claude_unit_runs_from_fill_to_drain ... ok", "an_unavailable_lane_shifts_once_into_the_archive_and_the_figure ... ok", "a_running_codex_retry_cuts_admission_once_across_a_restart ... ok", "a_childs_work_reaches_the_review_brief_and_the_statistics ... ok", "the_watch_command_reports_a_blocked_chain ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "LOOM_HOOK_TEST_REQUIRE_BINARY=1 bash loom-hooks/tests/run-all.sh"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/vitest run"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - command: "cd web && node_modules/.bin/oxlint --deny-warnings"
          timeout_secs: 900
        - command: "cd web && node_modules/.bin/oxfmt --check"
          timeout_secs: 900
        - "! rg -n \"replaced by stage [a-z]\" loom/src loom-hooks"
        - "! rg -n \"MAX_ACTIVE_PER_STAGE|MAX_QUEUED_PER_STAGE|CLAUDE_ROUTING|CODEX_ROUTING|BOTH_ROUTING\" loom/src"
        - command: "cargo run --quiet --manifest-path loom/Cargo.toml -- subagents watch --help"
          timeout_secs: 1800
          stdout_contains: ["--queue"]
        - command: "cargo run --quiet --manifest-path loom/Cargo.toml -- subagents probe --help"
          timeout_secs: 1800
          stdout_contains: ["--provider"]
        - command: "cargo run --quiet --manifest-path loom/Cargo.toml -- subagents start --help"
          timeout_secs: 1800
          stdout_contains: ["--unit-id", "--mechanical"]
      reachable:
        - symbol: "tick_units"
          from: "run_tick"
          description: "the daemon's main loop runs the unit tick"
        - symbol: "place_pass"
          from: "tick_units"
          description: "the tick places waiting entries"
        - symbol: "apply_tick"
          from: "tick_units"
          description: "the tick applies its signals and clean ends to the admission state"
        - symbol: "launch_decision"
          from: "admit_unit"
          description: "a native admission asks the subagent gate"
        - symbol: "request_unit"
          from: "apply_worker_control"
          description: "a relayed fix request reaches the queue"
      wiring:
        - source: "loom/src/orchestrator/core/run.rs"
          pattern: "self.tick_units();"
          literal: true
          description: "the main loop calls the unit tick"
        - source: "loom/src/orchestrator/core/unit_dispatch/live_ports.rs"
          pattern: "bind::bind_starts("
          literal: true
          description: "the tick binds started workers to their units"
        - source: "loom/src/orchestrator/core/unit_dispatch/live_ports.rs"
          pattern: "throttle::claude_rows("
          literal: true
          description: "the tick reads throttle rows of Claude workers"
        - source: "loom/src/orchestrator/core/unit_dispatch/live_ports.rs"
          pattern: "admission::admit_unit("
          literal: true
          description: "the tick admits native units itself"
        - source: "loom/src/orchestrator/core/stage_executor.rs"
          pattern: "subagent_gate::state_lines"
          literal: true
          description: "the scheduling report shows each native provider's subagent state"
        - source: "loom-hooks/spawn-guard.sh"
          pattern: "loom_unit_queue_check \"$INPUT_JSON\""
          literal: true
          description: "the spawn guard calls the queue check"
        - source: "loom/src/orchestrator/core/unit_dispatch/live_ports.rs"
          pattern: "index::family_record("
          literal: true
          description: "the tick reads a native unit's family record for its review brief"
        - source: "loom/src/native_worker/subagent_gate.rs"
          pattern: "subagent_probe::ensure_probed("
          literal: true
          description: "the gate starts the probe a provider still needs"
        - source: "loom/src/orchestrator/core/unit_dispatch/stage_pass.rs"
          pattern: "subagent_probe::audit_unit("
          literal: true
          description: "the tick audits an ended native unit's subagents"
        - source: "loom/src/plan_stats/build/waits.rs"
          pattern: "children::unreported_units("
          literal: true
          description: "the statistics record counts units whose children reported no tokens"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records in the knowledge base what this plan changed about how workers are scheduled, admitted and held back, how the spawn guard and the native lane work now, and how native subagents are gated and counted, and checks the README against the merged binary."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; check the user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; keep code spot-reads narrow.
        START with loom memory pending --group (corrections, mistakes, decisions, other); read the plan's stage sections and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; read each command's output to confirm the heading matched. The plan's authors named these sections as stale or made stale by the plan; confirm each against the merged tree before rewriting it: architecture/codex-concurrency.md (the fixed cap of six, the queued limit, the --after chains, "Admission and Ingress", "Consumer Gates", "Codex Lane Availability" where it says the multi-agent feature is always disabled, and every place it calls the native runner the Codex lane); architecture/orchestrator-loop.md ("Orchestrator Main-Loop Tick Sequence (Exact Call Order)", "Owned Subagent Waits", and every statement that ceilings.max_parallel is resolved at launch or applies on the next run); conventions/model-and-effort-config.md (the routing sentence, the fix lane, "Codex Implementers Run at Effort High and Never Fix"); architecture/signal-generation.md ("Model Budget Section"); architecture/usage-evidence.md ("Model Budget consumers"); architecture/hook-system.md ("Spawn Guard", "Brief Handoff"); patterns/subagent-hierarchy.md (the bullets that have the stage's main agent start native Codex and agy workers with loom subagents start --provider, and the page's search for that start command; the page holds no --after text); patterns/stage-daemon-channels.md (the rows and paragraphs on loom subagents start as a worker-control request, which becomes the fix request); architecture/agy-worker-lane.md (where it has the stage session start agy workers or chain them with --after); entry-points.md and entry-points/hooks.md (the entries on loom subagents start and the fix lane); architecture/plan-lifecycle-and-fields.md (the statistics record's fields and its schema version); concerns/token-accounting-and-proof-defects.md (child threads uncounted, fork rollouts, the multi-agent launch); mistakes/subagent-liveness-and-watch.md (the watch's exit codes and output). Cite a section by its heading, never by a line number.
        Then curate, current truth only outside the mistakes files: the unit queue (its file, the entry kinds and states, the tokens and the claim, the binding from the worker's transcript and the unbound case); admission (no count bound by default, the working limit after a lagging signal and how it grows back and is dropped, the leading signal that shifts and never stalls, the ceiling keys, placement and the Claude fallback for an unavailable lane); the throttle signals per provider and the marker table with which rows were observed; the daemon-side native admission and what replaced the native lane's own queue; the dispatch tick (its order, the check judgement with the attributable rule and the confirmation run, escalation, reviews, exceptions, the fix request); the queue watch and the Stop rule; native subagents (the gate, the probe, the family record, the token readers); the wait and shift figures; the doctrine as rewritten. Record as mistakes, with What happened, Why, Prevention and Fix, what the stage memories report.
        OPERATOR CHECKS: record under concerns the four checks integration-verify left for the operator, with the command of each, and the limit that loom cannot switch off the subagents of agy.
        DOCS: README.md carries the doctrine stage's sections on admission and ceilings, the queue watch, the fix request, the probe, the six new keys and ceilings.max_parallel (a change applies within one tick); correct any that the merged binary contradicts. Lint with web/node_modules/.bin/markdownlint-cli2 README.md WITHOUT --fix; a non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "web/node_modules/.bin/markdownlint-cli2 README.md"
        - "web/node_modules/.bin/markdownlint-cli2 README.md 2>&1 | rg -q 'markdownlint-cli2 v'"
      files:
        - "doc/loom/knowledge/**"
        - "README.md"
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-23: Claude opus, Codex gpt-6.3-astra, Agy gemini-4-carbon-high; 1 round, Agy review missing in round 1
