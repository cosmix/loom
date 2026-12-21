# Native Units and Admission: Settled Decisions

Every brief of `doc/plans/execution-rebuild/PLAN-native-units-and-admission.md` rests on this file. Read it in full before your own brief. A decision here is settled: a worker that finds the tree contradicts one stops and reports, and changes nothing on its own. "The stage base" is the commit the stage's worktree starts from. A statement labelled `at 3d7d3271f` was read at that commit, before plans 1 to 3 of the program merged: read the file again at the stage base before relying on it.

Read again at 30ecfcef1. Two commits lie between 62beb743c and 30ecfcef1 and changed twelve files this plan names: `CLAUDE.md.template`, `README.md`, `loom/src/native_worker/acp/answers.rs` and `tests_steer.rs`, `loom/src/tokens/{discover,discover_agy,mod}.rs`, `loom/src/orchestrator/signals/format/agy.rs`, `loom/src/commands/usage/mod.rs`, `loom/src/status/data/codex_jobs.rs`, `loom/src/commands/status/ui/tui/ledger/tokens_jobs.rs` and `loom/src/agy/contract_tests.rs`. Every statement of the plan and its briefs about those files was checked against the diff, and the briefs that anchor on changed lines name 30ecfcef1 (the agy arm of stage `throttle-signals`, the child token reader, the gate and probe skeleton unit, the signal text unit). Every other statement labelled 62beb743c or 3d7d3271f is about a file those two commits did not touch.

This plan is the fourth of the execution-rebuild program (the section "4. Native units and admission" of the program's hand-over document). The daemon becomes the scheduler of every worker of a standard stage. It holds one unit queue per stage, decides when each unit starts, on which lane and rung, and how many units each provider runs at once, and it records when each unit starts and ends. The labels D4.1 to D4.10 are that section's decisions; the items below state how each is built.

## Measured starting point

Every figure comes from one installation (26 completed runs, most of them loom building loom, 30 days of transcripts, measured on 2026-12-20). The figures show where the cost lies; no bar of this plan is a number of minutes.

| Fact | Value | Source |
| --- | --- | --- |
| Admission at 3d7d3271f | three fixed numbers: 4 stage sessions per run, 6 native units per stage, 2 host jobs per daemon | `doc/evidence/execution-rebuild/measure-stage-overhead-and-limits.md`, section 1 |
| Claude subagents | no count cap in code | same |
| Reaction to quota pressure | one sentence in a prompt | `doc/evidence/execution-rebuild/measure-throttling.md`, section 1 |
| Throttle signals | parsed and dropped (Codex), free text (agy), read for plan sessions only (Claude) | same, section 2 |
| Throttles observed in 30 days | no 429, no usage-limit event, six 529 responses | same, section 3 |
| Weekly quota on the day | Claude 49% used, Codex 0% | same, section 1 |
| Implementers in 20 stages | Claude: 54 sonnet, 6 opus, 4 haiku. Codex: 37 sol, 10 terra, 7 astra, 0 luna | `doc/evidence/execution-rebuild/measure-stage-time.md` |

No throttle was ever observed on the measured installation. Every admission test of this plan is synthetic, and the first real throttle is an operator check after the run.

## Rules for every stage of this plan

1. **Earlier plans.** This plan runs on the tree that `PLAN-agy-support` and plans 1 to 3 of the program leave. Every name taken from them is listed under "Needs from earlier plans" with the plan and stage that builds it. A brief anchors an edit by symbol name or by a sentinel phrase for `rg -F`, never by line number, and tells the worker to read the range again before editing.
2. **Doctrine text has one owner.** Only the `doctrine` stage edits `skills/**`, `CLAUDE.md.template`, `AGENTS.md.template`, `agents/**`, `loom-hooks/_subagent-preamble.txt`, `README.md`, the text constants under `loom/src/orchestrator/signals/**` and the tests that pin them. Two exceptions are named where they occur: stage `admission` deletes the routing constants of `signals/format/budget.rs` with their tests, and stage `native-lane` edits the two test lines of `signals/format/codex_native.rs` that name the constant it deletes. A code stage that makes a sentence false lists the sentence in its report.
3. **CLI surface.** Stage `native-lane` changes the flags of `loom subagents start` (item NL4). No other code stage removes or renames a command, a flag or a string that a skill, a template, a hook or a signal names. The pin tests that are red between that stage's merge and the `doctrine` stage's are named in the plan, and no standard stage's acceptance lists them before `doctrine`.
4. **Size limits.** Production files stay at or under 400 lines and functions at or under 50 (`loom/tests/maintainability.rs`). Files near the limit at 3d7d3271f that this plan touches: `loom/src/native_worker/store.rs` (396), `native_worker/runner_recover.rs` (396), `native_worker/model.rs` (385), `native_worker/supervisor/mod.rs` (370), `orchestrator/core/orchestrator.rs` (366), `orchestrator/core/stage_executor.rs` (332), `loom-hooks/_spawn_policy.sh` (399), `loom-hooks/spawn-guard.sh` (299). New code goes into a new module; new guard logic goes into a new sourced file.
5. **Every language, no machine.** loom drives projects in many languages. No decision here depends on a toolchain, on this repository's layout, on a count of cores or on what a project's tools share inside a checkout. A ceiling, a backoff and a waiting figure are stated per provider, over the stages one daemon runs, and never per machine. Where a behaviour needs a test-runner adapter, the brief names the trait method and says what happens for a command no adapter recognises.
6. **No compatibility code.** No migration routine, no reader for an older record shape, no alias for a removed name.
7. **Lanes.** Implementation units run at effort high. Units whose main job is security or concurrency, and the two token-accounting units, run on `opus`. Units with a recorded risk or an open decision run on `codex sol` or `agy neon`; settled units with no risk run on the floor lanes `codex terra` and `agy helium` (operator's decision of 2026-12-21). A unit above the floor carries a non-empty `why`. Claude keeps the contract session, the fix workers, the logic probe, the review and the two bookend stages. When a lane is unavailable its units go to `loom-software-engineer`.
8. **Worker size.** No worker is estimated above about 30 minutes, and a stage has at most about six workers.
9. **Acceptance.** A standard stage of a plan that changes loom's own code lists in its acceptance what the repository's commit hook will demand of that stage's commit (at 62beb743c: the format check, the maintainability test and the documentation build with warnings denied, `loom/.githooks/pre-commit`), so a failure shows at the gate, where a continued run executes only what failed, instead of at the commit that ends the stage. It lists the build and the lint for the stage's package, which in a single-package repository is the whole package; that is the smallest scope those tools offer and is what the program's acceptance rule means by "the stage's package". It lists its own tests by filter, target or file. It never lists the unfiltered suite, which runs in `integration-verify`.
10. **Stubs.** The skeleton stage is the one place where a body may be a stub. A stub fails loudly when called and names the stage that replaces it (`todo!("replaced by stage <id>")`). Three kinds of stub sit on a path that every daemon or reducer test of the side-by-side stages runs through (the tick the main loop calls, the calls from the two reducers into the children modules, the gate's launch decision), and failing loudly there would fail those stages' tests: these are inert (they do nothing, or answer "off") and carry the words `replaced by stage <id>` in a doc comment. `integration-verify` lists one check that no stub of either kind remains: a search of `loom/src` and `loom-hooks` for `replaced by stage` that finds nothing.
11. **One daemon, one plan.** At 3d7d3271f one daemon runs one plan (`loom/src/orchestrator/core/orchestrator.rs`, field `plan_id`). A count, a ceiling and a working limit cover the stages that one daemon runs. Two plans on one machine each keep their own; nothing coordinates them, and each backs off on the signals its own workers see.
12. **A contract builds at the stage's base.** After the earlier plan of the program that proves contracts red in a checkout of the stage's base, a contract of a stage that follows the skeleton must compile there and fail by assertion; one that does not build is refused and the stage stalls at its freeze. So a contract reaches the code only through functions, types and fields the skeleton merged (a stub that panics counts: the test fails), through a built binary, or through an entry point that exists at the base. It names no function, field, variant, constant or test helper that its own stage adds, builds no literal of a struct its own stage widens, and reads a record field its own stage adds from the stored file. A contract whose every assertion already holds on the skeleton's inert stubs is not red: it carries one positive case that the stub fails. A foundation step of the stage's main agent does not count: it happens in the worktree, after the red proof. For the same reason the two skeleton stages declare every contract file of the stages that follow, its module line and the file itself; the table is in the merge list, and no stage's main agent writes a contract module line.
13. **Native units.** Every implementation worker on a native lane (rule 7: codex or agy) is a codex or agy unit. A unit:
    - runs no git command itself (test code it writes may, in a temporary repository); where a brief says to check `git status` or `git diff`, skip it and list the files you changed (the orchestrator checks);
    - writes nothing under `.loom/`, `.claude/` or `.git/` and runs no `loom memory`, `loom check` or `loom stage` command in the stage worktree; findings go in the report;
    - loads no skill, spawns nothing, and fetches and installs nothing;
    - formats only the files it owns (`rustfmt --edition 2021 <files>`; in `web/`, `node_modules/.bin/oxfmt <files>`), never the whole crate;
    - runs the tests its brief names where the sandbox can, and names in its report each one it could not run;
    - never waits or retries for another worker's file: when the build fails only in files it does not own, it finishes its own edits and reports the first error and the commands still to run;
    - has 1500 s: when time runs short it leaves the tree compiling where possible and reports what is done and what remains, in order.

    A failing test, failed criterion or review finding in code a unit wrote goes to a Claude fix worker (`loom-software-engineer`), never back to a native unit.

## Terms

- **Unit.** A worker described as data in the plan's YAML (plan 3): id, owned paths, brief, `after`, lane, facts, optional `check`.
- **Queue entry.** One unit as the daemon schedules it, in the stage's queue file.
- **Kind.** `implement` (a plan unit), `review` (a `loom-code-reviewer` the daemon queued), `fix` (a Claude worker the stage session asked for), `lead` (an exception, D4.9). Implement, fix and lead entries write; review entries do not.
- **Provider.** Claude, Codex or agy: `crate::models::stage::Implementer` at 3d7d3271f.
- **Ladder, rung.** A provider's tiers, lowest first; a rung is a place on one ladder.
- **Count.** A provider's queue entries in state `admitted` or `started`, over every stage this daemon runs.
- **Ceiling.** A bound on one provider's count that the user may set. No provider has one by default.
- **Leading signal.** A fresh quota reading of a provider whose used share of a window is past the shift threshold (AD3). It shifts new eligible units to a provider with headroom and stops nothing.
- **Lagging signal.** A rate-limit, quota or overload response seen on a running worker of a provider (stage `throttle-signals`).
- **Working limit.** A bound on one provider's count that the daemon sets after a lagging signal and raises again. No provider has one until a lagging signal arrives.
- **Room.** A provider has room when it has neither a ceiling nor a working limit, or when its count is under each one it has.
- **Own failure.** An attempt that ended without success for a reason charged to the unit: a failed `check` (item DP4), a native outcome `Failed` or `TimedOut` with no throttle mark, a cancelled attempt.
- **Daemon-run stage.** A standard stage whose queue file exists.

## Stages `queue-skeleton` and `native-skeleton`

The skeleton is two stages that run first, side by side, share no file and do not depend on each other; every later stage depends on both. Together they merge every type, file schema, registration line and signature that two later stages share, in a tree that compiles and whose tests pass. Bodies beyond types, serialization and the ladder table are stubs (rule 10). `queue-skeleton` holds the `crate::units` module, `quota::pressure`, the daemon tick module and its wiring, the scheduling report fields and the `unit-claim` hook entry. `native-skeleton` holds the native journal and every literal site of the native records, the native launch and the two reducers' call sites, the subagent gate and probe, the native unit admission stub, the child token stub, the `subagents` command entries and the seven configuration keys. They are two because the work is about 330 worker-minutes, which one stage cannot finish in 90 minutes; they are independent because neither names a symbol of the other (the list of what each merges, by target file, and the two seams that keep them apart are in `doc/plans/briefs/native-units-and-admission/queue-skeleton/merge-list.md`). "The skeleton" below means both.

**SK1. The module.** A new top-level module `loom/src/units/` (`crate::units`), declared in `loom/src/lib.rs`. It imports no `crate::commands` (`loom/tests/layering_contracts.rs`). Files: `mod.rs`, `lane.rs`, `queue.rs`, `token.rs`, `admission.rs`, `place.rs`, `throttle.rs`, `waits.rs`, `request.rs`, `decide.rs`, `bind.rs`, `attempt.rs`. The skeleton writes each with its public types and signatures; the stage named in "Stage map" fills the stubs.

**SK2. Lanes and ladders (D4.6).** `units::lane` holds the three ladders as one table in code, with a test per rung, over plan 3's lane type (`crate::models::stage::units::Lane`, ten variants; item N3.2). This plan declares no lane type and no parser of its own.

| Provider | Rung | Lane | Starts | Effort |
| --- | --- | --- | --- | --- |
| Claude | 0 | `haiku` | agent `loom-software-developer` | high |
| Claude | 1 | `sonnet` | agent `loom-software-engineer` | medium |
| Claude | 2 | `opus` | agent `loom-senior-software-engineer` | medium |
| Codex | 0 | `codex luna` | model `gpt-6-luna` | medium |
| Codex | 1 | `codex terra` | model `gpt-6.1-terra` | high |
| Codex | 2 | `codex sol` | model `gpt-6.2-sol` | high |
| Codex | 3 | `codex astra` | model `gpt-6.3-astra` | high |
| agy | 0 | `agy helium` | model `gemini-helium` | high |
| agy | 1 | `agy neon` | model `gemini-4-neon` | medium |
| agy | 2 | `agy carbon` | model `gemini-4-carbon` | high |

The model ids are the constants of `loom/src/codex.rs` and `loom/src/agy/mod.rs`; the agent types and their efforts are the frontmatter of `agents/*.md` (all read at 3d7d3271f). The table gives three functions: the rung above on the same ladder (`None` at the top); the starting rung on entering another provider, by place class (floor, middle, top), never `codex astra` (a top unit enters Codex at `codex sol`) and `codex luna` only for a unit marked mechanical. The floor test is plan 3's `Lane::is_floor`. **Effort (D4.10):** the table's value, lowered to medium for a unit whose facts say `mechanical: true` on `haiku`, `codex terra` or `agy helium`. The daemon never picks `xhigh`: plan 3's facts carry no mark for it. Revisit when a unit fact marks an algorithmically hard unit.

**SK3. The queue file (D4.1).** `units::queue`: one file per stage, `<work_dir>/units/<stage-id>/queue.json`, written by the daemon only, under a per-stage lock, through no-follow opens beneath the work directory, at most 1 MiB. Any process may read it. The Rust declarations are pinned in `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md`; that file wins where this one differs. Shape (the example writes an empty field as `null` so that every field shows; the file leaves an empty optional field out):

```json
{
  "v": 1,
  "stage_id": "orders-api",
  "unscoped_review_queued": false,
  "drained_at": null,
  "units": [
    {
      "id": "w2-store",
      "kind": "implement",
      "lane": "haiku",
      "agent_type": "loom-software-developer",
      "model": "haiku",
      "effort": "high",
      "brief": "docs/briefs/w2-store.md",
      "plan_brief": "docs/briefs/w2-store.md",
      "after": [
        "w1-types"
      ],
      "owns": [
        "src/store/load.py",
        "tests/store/test_load.py"
      ],
      "check": [
        "pytest tests/store/test_load.py"
      ],
      "scope": null,
      "mechanical": false,
      "open_design": false,
      "attempt": 1,
      "same_rung_requeues": 0,
      "state": "waiting",
      "held": false,
      "ready_since": null,
      "started_at": null,
      "worker": null,
      "verdict": null,
      "attempts": []
    }
  ]
}
```

- `state` is one of `waiting`, `admitted`, `started`, `ended` (D4.1).
- `worker` names who runs the attempt: a Claude agent id once bound, or a native invocation id.
- `held` is true while plan 3's stage-start check holds the unit (option A); a held entry is never placed.
- `verdict` is set on `ended`: `checking`, `unconfirmed`, `passed`, `exhausted`, `undecided`. An entry that is queued again goes back to `waiting` with `attempt` raised, and its finished attempt is appended to `attempts` (attempt number, lane, start and end times, how it ended: passed, own failure, throttled or lost, and the evidence path).
- `ready_since` is the time the entry first had everything but room; the wait figure is measured from it (item DP8).
- A writer entry is **pending** when its state is `waiting`, `admitted` or `started`, or `ended` with verdict `checking` or `unconfirmed`.

**SK4. Claim tokens (D4.2).** `units::token`: for each Claude entry in state `admitted` the daemon writes `<work_dir>/units/<stage-id>/admitted/<unit-id>.json` with the unit id, attempt, agent type, model, effort and the prompt head (item CU1). The spawn guard claims a token by renaming it to `claimed/<unit-id>.json`. Unit ids match `^[a-z0-9][a-z0-9-]*$` (plan 3), so a token name is never a path.

**SK5. Admission state (D4.5).** `units::admission`: `ProviderAdmission { ceiling, limit, cut_from, last_throttle_at }` for each provider, kept in `<work_dir>/units/admission.json`, written by the daemon, read by the status surfaces. `ceiling` is absent when the user set none, `limit` is absent while no working limit stands, and `cut_from` is the count the limit was cut from.

**SK6. Throttle signal (D4.3).** `units::throttle::ThrottleSignal { provider, at, source }` and the marker table. For native providers the signal crosses from the supervisor process to the daemon as a new journal event, `NativeEvent::Throttled { will_retry: bool }` (`loom/src/native_worker/model.rs`), folded into a new field `NativeUnitState.throttle` (`index_fold.rs`), the time and `will_retry` of the newest such event. The skeleton adds the variant and the fold and moves the `impl NativeEvent` block into a sibling file if `model.rs` would pass the size limit (rule 4).

**SK7. Configuration keys.** Beside plan 2's `ceilings.check_commands` in the section `[ceilings]` (`loom/src/user_config/ceilings.rs`; item N2.3), each with a project tier: `ceilings.claude_workers`, `ceilings.codex_workers` and `ceilings.agy_workers` (each default 0, and 0 means no ceiling), `ceilings.stages_at_once` (default 4, minimum 1, the default `loom run -p` has at 62beb743c) and `ceilings.shift_percent` (default 75, 1 to 100: the used share of a quota window past which new eligible units shift, AD3; 75 is the figure `QUOTA_PRESSURE_PERCENT` holds at 62beb743c). Two more keys in a section `[native]`: `native.codex_subagents` and `native.agy_subagents` (boolean, default true, NS2). The skeleton registers the `KeySpec` rows, the fields and getters, the lenient parse, the render arms and the registry tests, and regenerates the web configuration fixture in the same merge, because the test that compares the fixture with a real payload fails on a registered key the fixture lacks. Both settings surfaces list every registered key, so the rows exist from this merge.

**SK8. Signatures the later stages call.** Pinned in each later stage's `skeleton-surface.md` and reconciled in the merge list, with stub bodies:

- `units::queue::{load, update, stages}` (real), `units::queue::pending_writers(work_dir, stage_id) -> Vec<String>` (real).
- `units::place::place` with its input and view types, and the transition functions of `units::admission` over `ProviderAdmission` and a tick's facts, as the skeleton surface of stage `admission` gives them (stage `admission`).
- `units::throttle::{classify_text, claude_rows}` (stage `throttle-signals`).
- `units::token::{write, admitted, claimed}` (real), `units::token::{claim, give_back}` and `units::bind::bind_starts` (stage `claude-units`).
- `native_worker::admission::admit_unit(work_dir, stage, &UnitStart) -> Result<AdmissionOutcome, String>`, where `UnitStart` carries the unit id, provider, model, effort, the brief's bytes and the path the brief is shown under (stage `native-lane`).
- `units::decide::*`, `units::attempt::*`, `units::request::request_unit` and the tick `Orchestrator::tick_units` in a new child module `loom/src/orchestrator/core/unit_dispatch.rs`, called from the main loop after `tick_native_workers` (stage `dispatch`).
- `units::waits::{note_stage_wait, note_worker_wait, load}` (real; the file `<work_dir>/units/waits.json`).
- `loom hook unit-claim`: the clap entry and an entry function in `loom/src/commands/hook/unit_claim.rs`, and the `--queue` flag of `loom subagents watch` (stage `claude-units`).
- The call sites into `native_worker::machine::children` and `native_worker::acp::children` from the two reducers, with stub bodies, the journal event and fold field of NS5, and the clap entry of `loom subagents probe` (stage `native-subagents`).
- `SchedulingReport.provider_limits` (`loom/src/orchestrator/scheduling_report.rs`): an optional list the publisher fills from `admission.json`, rendered as one alert line per provider on which a working limit stands, with the limit, the count it was cut from and the time of the signal.

## Stage `admission`

Territory: `loom/src/units/{admission,place}.rs` with their tests, `loom/src/quota/pressure.rs`, `loom/src/orchestrator/signals/format/budget.rs` with `budget_tests.rs`, `budget/contract_tests.rs` and `signals/budget_contract_tests.rs`.

The operator's rule of 2026-12-20 governs this stage: the program holds back no work that loom would start at 3d7d3271f, and by default only the avoidance of a throttle holds work back. At 3d7d3271f Claude subagents have no count cap and native units have six per stage. The operator decided on 2026-12-20 that no provider has a count bound by default, Codex and agy included, and that allowance shifts work and never stalls it. So the whole admission rule is: every ready unit starts; a lagging signal makes the daemon back off on that provider and grow back; a leading signal shifts new eligible units to a provider with headroom; what cannot shift stays put. A provider that gives no signal at all (no fresh quota reading, no response that marks a throttle) is admitted without bound: the daemon invents no cap, and unknown headroom counts as room.

What an unbounded number of native workers costs a machine, in terms any project has: each native worker is a process inside its own boundary that runs the project's tools in the stage's one checkout. loom models no machine. The user's key for that provider is the bound for it, and the commands a project's checks run stay bounded by the check ceiling of plan 2.

**AD1. The working limit (D4.5).** For each provider:

- none stands until a lagging signal of that provider arrives;
- on a lagging signal it is set to half the provider's count at that tick, rounded down, with a floor of 1, and `cut_from` records the count; a limit that already stands is halved the same way from its own value;
- a signal is applied once: one whose time is at or before `last_throttle_at` is dropped, so a daemon restart that reads a worker's rows again applies nothing twice;
- after a cut, further signals of that provider inside `BACKOFF_HOLD_SECS` (60) move `last_throttle_at` and cut nothing: one overload episode that prints many errors is one cut. The figure is unmeasured (no throttle was ever observed); revisit it on the first real one;
- it rises in two ways. By one, when an entry of that provider ends with no lagging signal of that provider since the entry started, while an entry waits for room on that provider; a lost attempt and one a daemon stop cancelled are no clean end. And by time: each full hold period (`BACKOFF_HOLD_SECS`) that passes with no lagging signal of that provider doubles it, whether a unit ended or not. A throttle is a condition of minutes, so recovery must not depend on how long a unit runs: a provider cut from a count of n has no limit again within the next whole number of hold periods at or above log2 n after its last signal (four minutes for twelve workers cut to one), with no unit ending at all. Inside one overload the cuts stay one per hold period, so an overload of three minutes takes twelve workers to one (6, 3, 1) and costs at most four hold periods after its last signal. Neither rise reads a quota window: a leading signal never holds a limit down, because a window can stay past the threshold for days. The figures (half, one per clean end, the hold of 60 s, doubling per quiet hold period) are unmeasured; revisit them on the first real throttle;
- it is dropped when it has risen back to `cut_from`: the provider is without a bound again. A second cut while a limit stands keeps the first `cut_from`;
- a first cut at a count of 0 stores a `cut_from` of 1; the signals of one tick are folded in time order; the hold of the item above applies only while a limit stands;
- with a ceiling set, the limit never passes the ceiling, a lowered ceiling applies at once, and a ceiling of 0 or absent is no ceiling;
- running workers above a limit or a lowered ceiling are never cancelled.

The functions are pure over `ProviderAdmission`, a clock value and the tick's facts; the tests use a fake clock and all three providers. A lagging signal of one provider leaves the other two unchanged.

**AD2. The count (D4.5).** A provider's count is its queue entries in state `admitted` or `started`, over the queue files of the stages this daemon runs, plus the live children of its native units (NS8). After stage `native-lane` the queue is the only starter of a native unit, so the native entries in state `started` are the native units that run. Every entry counts as one, a review entry included. The count binds nothing by default: it is read only against a working limit or a ceiling, and to break a tie in AD4.

**AD3. The leading signal: shift, never stall (operator, 2026-12-20).** `quota::pressure` takes the two private functions of `signals/format/budget.rs` at 3d7d3271f, `fresh` and `under_pressure`, and adds `used_percent`: the highest used percent over a provider's fresh windows. A provider shows a leading signal when a fresh window is at `ceilings.shift_percent` or more with more than 1,800 s to its reset. Where each provider's headroom comes from at 62beb743c: Claude's five-hour and seven-day windows from its quota poller, Codex's primary and secondary rate-limit windows read from a host `codex app-server`, agy's five-hour and weekly buckets from `agy usage --json`; each is polled every 180 s, backs off to 900 s on failure, and is no reading once older than `quota::STALE_AFTER_SECS` (600). A stale, failed or missing reading is unknown headroom, and unknown headroom counts as room: it shifts nothing, holds nothing and sorts after every provider that has a reading. What a leading signal does:

- a unit on its first attempt that another licensed provider can take goes to the provider with headroom (AD4), at the equivalent rung and never at `codex astra`. An entry that has had an attempt never moves on a leading signal (AD4);
- a unit no other provider can take starts where it was planned;
- it stops nothing, cuts nothing and holds no limit down.

No reading loom has says anything of requests or tokens per minute; a limit of that kind shows only as a lagging signal. Each shift is counted per run with its reason (the provider it left and why: a leading signal, no room, a lane that is unavailable), beside the waiting figures (DP8).

**AD4. Placement (D4.6, D4.7).** `place` decides for one waiting entry whose `after` are all passed:

1. Its own provider, at its rung, when that provider's lane is available, has room and shows no leading signal.
2. Otherwise, for an entry on its first attempt only (no attempt of it has ended), another provider the stage licenses (`implementers`) whose lane is available (`codex::codex_lane`, `agy::agy_lane`), that has room and shows no leading signal: the one with the lowest `used_percent`, a tie to the lower count, then the fixed order Claude, Codex, agy. List order in `implementers` means nothing. The entry enters at the rung SK2 gives for its place class.
3. Otherwise its own provider when its lane is available and it has room, leading signal or none.
4. Otherwise, when its own lane is unavailable and no licensed provider can take it, Claude at the rung SK2 gives for its place class, whether the stage licenses Claude or not: at 62beb743c a stage that lists an unavailable native lane runs on Claude, and a unit must not stall on a provider program that is not installed or not signed in.
5. Otherwise it waits for room on its own provider, and `ready_since` is set.

Step 2 is for a first attempt only (operator's rules, ruled on 2026-12-20). An entry that was queued again on the same rung or one rung up carries partial work and failing output: handing it to another provider is handing one provider's failed work to another, a failed piece climbs its own provider's ladder, and debugging never goes to Codex. Such an entry stays on its own provider and waits for room there, with the reason named; step 4 is the one move left to it. Step 4 admits only while Claude has room; with Claude at a bound the wait names that bound. Its ground at 62beb743c is the scheduling report's alert for an unavailable native lane, which says that stages listing that lane run on Claude. The move is counted among the shifts with the reason "unavailable lane" and shown.

With no ceiling set and no signal, step 1 admits every ready entry on the tick it becomes ready: twelve independent units of one provider start together. An entry of kind `review`, `fix` or `lead` is placed on Claude only. A unit that failed at the top of its ladder is no implement entry any more and enters no other provider's ladder (D4.7): DP9 queues one exception entry for it on Claude, the one case in which work of a native unit continues on Claude, and placement has nothing to say of it. Cost is the rung; no price across providers is modelled.

**AD5. Routing prose goes (D4.5).** `CLAUDE_ROUTING`, `CODEX_ROUTING`, `BOTH_ROUTING`, `AGY_ROUTING`, their three `_AGY` forms, `routing_line` and the routing branch of `format_model_budget_section` are deleted with the tests that pin them. The section keeps its one line per provider with a fresh reading.

## Stage `throttle-signals`

Territory: `loom/src/native_worker/machine/**`, `native_worker/protocol/**`, `native_worker/acp/**`, `loom/src/units/throttle.rs` with its tests, and a new Claude reader `loom/src/units/throttle_claude.rs`.

A lagging signal is a rate-limit, quota or overload response of the provider, and nothing else. An error that names none of them (a dropped connection, a reconnect, an expired login, a failed tool) cuts no limit, because cutting on it would hold work back for something that is no throttle. Each provider lane is recognised from what that lane reports:

**TH1. Codex (D4.3).** The reducer reads the `error` notification (`protocol::wire::Notification::Error`) it drops at 3d7d3271f. An error whose message matches the marker table persists `NativeEvent::Throttled { will_retry }` with the notification's own `willRetry`; with `willRetry: true` the unit keeps running, because Codex retries by itself and failing the unit there is a defect. An error that matches no marker, retried or not, persists nothing and changes nothing. A `turn/completed` with status `failed` whose message matches the table persists `Throttled { will_retry: false }` before the unit ends `Failed`.

**TH2. agy (D4.3).** A `session/prompt` error answer whose message or code matches the marker table persists `Throttled { will_retry: false }` before the unit ends. The Agent Client Protocol has no stable error code for a rate limit, a quota or an overload (read on 2026-12-20; to be checked against what the provider sends), so agy is recognised by the table's text markers and, as a leading signal, by its quota reading.

**TH3. Claude (D4.3).** On its tick the daemon reads, for each Claude entry in state `started`, the rows appended to the worker's transcript since the last read, and takes a row with `isApiErrorMessage: true` as a lagging signal when its `error` code or its text matches the marker table. A row without that flag is never a signal, whatever its text says. `authentication_failed` rows and network rows are no signal. Claude's own retries leave no row, so a Claude throttle shows only when its retries are exhausted or its quota moves. No hook payload loom registers carries an API error (read at 3d7d3271f), so the transcript is the one source. A signal carries its row's own time, which is what lets AD1 apply it once.

**TH4. The marker table.** One table in `units::throttle`, a test per row: the code `server_error` with a text naming 529 or "overloaded", and the lower-cased substrings "rate limit", "429", "too many requests", "usage limit", "quota exceeded", "overloaded", "resource_exhausted". It is applied only to the error fields named in TH1 to TH3, never to a worker's ordinary output. The 529 row was observed on the measured installation; every other row is constructed from the providers' documentation and is marked so in its doc comment. Every test and contract of this stage uses recorded or constructed provider output; none needs a live throttle.

**TH5. A lane that reports nothing recognisable.** A provider error that matches no row is an ordinary failure of the attempt: it cuts no limit, and stage `dispatch` treats the attempt as it treats any failed attempt. The cost of a marker the table lacks is one escalation that a throttle caused; the first real throttle is an operator check after the run, and its text becomes a row.

**TH6. The throttle class (D4.4).** An attempt whose worker ended without success and that carries a throttle mark set during the attempt (a native `throttle` with `will_retry: false`, or a Claude lagging signal after which the worker returned) ended **by throttle**. It is no own failure: stage `dispatch` queues it again on the same rung (item DP3). This departs from the metaplan's D4.4, which names `orchestrator/retry.rs::FAILURE_RULES`: that table classifies stage-session close reasons only, and its one production caller passes the constant `"Session crashed"` (`orchestrator/core/crash_classification.rs`, read at 3d7d3271f), so a row there would be read by nothing. It is not changed. An addition of the author, accepted pending the operator.

## Stage `claude-units`

Territory: `loom-hooks/_unit_queue.sh`, `loom-hooks/spawn-guard.sh` and their tests under `loom-hooks/tests/`, `loom/src/commands/hook/{unit_claim,idle_stop_units}.rs` with the one call from `idle_stop.rs`, `loom/src/units/{token,bind}.rs`, `loom/src/commands/subagents/wait/{mod,model,output,identity,queue}.rs`, the hook registration in `loom/src/fs/permissions/constants.rs` with its tests, and the four Rust test files that install `spawn-guard.sh` by hand. The watch's native files (`wait/native*.rs`) and `loom-hooks/tests/loom-control-subagents.sh` belong to stage `native-lane`.

**CU1. What the session spawns (D4.2).** The stage session spawns an admitted Claude entry with the Agent tool: the entry's agent type, `model` and `effort`, a description that starts with the unit id and a colon, and a prompt whose first line is the entry's **prompt head**, byte for byte:

```text
Unit <unit-id>, attempt <n>, stage <stage-id>. Your brief: <brief path>. Read it in full before anything else.
```

For a review entry the queue names the agent type and the scope; its model and effort stay with the guard's reviewer pin (`loom hook reviewer-model`), which reads the review store at spawn time.

**CU2. The guard (D4.2).** `spawn-guard.sh` sources a new file, `loom-hooks/_unit_queue.sh`, and calls it after its typed-agent check. The queue check applies only when all of these hold: the live-ancestor gate passed (`GATE_PASSED`), `LOOM_SESSION_TYPE` is `stage`, the payload's caller is the main agent (`loom_payload_agent_verdict`), the stage file binds the stage to this session (`loom_lifecycle_stage_binding`), and the stage's queue file exists as a regular file. Otherwise the guard behaves as at the stage base. Under the check:

- a spawn of `Explore`, `loom-logic-prober` or `loom-advisor` passes: they read and never write, and they are no units. Plan 3's contract writer needs no entry in that list: it is a companion session of type `SessionType::Contract` (item N3.4), so the stage-session condition above never applies to it, and it is no queue entry;
- every other spawn is piped to `loom hook unit-claim`, which finds the token the description names, compares agent type, model and effort (agent type only for a review entry), compares the prompt's first line with the prompt head, and claims the token by rename;
- on any mismatch, on a missing token, and when the command fails or times out, the guard denies with exit 2 and prints each admitted unit with the exact values to spawn it with. It never rewrites a call: the source test that forbids `updatedInput` and `permissionDecision` covers the new file. The denial also states the rule: only the stage's main agent, or a lead engineer it spawned, creates Claude subagents, and every writing worker is a unit of the queue. Developer, engineer and senior engineer workers stay leaves with no spawn tool, as at 62beb743c; nothing in this plan gives a Claude worker a spawn. Two things hold the rule. A pin test reads the agent definitions the repository ships and fails when a worker type gains the Agent tool. And the guard refuses, inside a daemon-run stage, a spawn whose payload carries the `agent_type` of a subagent that is no lead engineer: the payload's `agent_type` is what tells a lead's spawn from another subagent's, and a payload without one is the main agent's. The lead's own limit of three subagents at once is doctrine at 62beb743c and is not changed (a bound the operator has not reviewed).

What this means for a team or a fan-out in a daemon-run stage: a teammate or a coordinator that the main agent starts through the Agent tool is a spawn like any other and is refused unless the queue names it, because every writing worker is a unit. The denial says what the session may still spawn (the three read-only agent types) and how it asks for a writer (the fix request of NL4). The rule for a plan author follows: in a stage whose plan entry carries units, a team or a Workflow fan-out may read and review, and every writer is a unit; a team or a fan-out of writers belongs to a stage with no units, where no queue file exists and the guard behaves as at 62beb743c. The doctrine stage writes that sentence under the plan writer's parallelization table. The contract writer of plan 3 is a companion session, so its own team is outside the stage-session condition.

Plan 3 leaves a guard arm for held units (a sourced file `_unit_claims.sh` and its call in `spawn-guard.sh`). After this stage a held entry has no token, so the queue check refuses it by construction: this stage deletes that arm and the file, with the file's name added to the list of retired hook assets so an install removes it.

Two spawns never take one unit: the rename succeeds once.

**CU3. Binding a start to its unit (D4.2).** The SubagentStart payload carries no description and no prompt, and the brief handoff delivers nothing when two spawns of one agent type share a prompt (`loom-hooks/subagent-start.sh`, `_spawn_policy.sh`, read at 3d7d3271f). So the hook cannot name the unit, and `starts.jsonl` keeps its row shape. The daemon binds on its tick: for each start row of the stage's current session that no entry holds, it opens the worker's transcript through the proven path and a no-follow open, reads its first row (at most 64 KiB), and binds the row's agent id to the claimed token whose prompt head is that row's first line. The first row of a worker's transcript is the Agent call's prompt, verbatim (fixtures under `loom/tests/fixtures/plan_session/transcripts/`). The bound entry moves to `started`. A claimed token with no start row of its agent type after 120 seconds goes back to `admitted/`. This replaces D4.2's unit id in the starts row, an addition of the author accepted by `main` pending the operator, with a contract per agent type the queue can name and one operator check after the first run.

When a start cannot be bound (the first row is not what the fixtures show, or it is longer than the head limit): the token is never given back, so the unit cannot be spawned twice. After the 120 seconds the entry moves to `started` with an unbound worker; when exactly one claimed token and one unbound start row of that agent type remain, they are bound to each other; otherwise the entry ends when every unbound start row of its agent type in the session has returned, and its check runs then. The stage carries on, later than it would have. The scheduling report carries one alert line per unbound entry, which `loom status` and the dashboard show, and the daemon logs the row it could not read.

**CU4. The end of a Claude attempt (D4.2).** The classifier that exists (`subagent_lifecycle::claude_running`: the lifecycle row, else the handback, else the transcript) says when a bound worker has returned. A stop row alone is never the evidence: it can be missing or doubled. A started Claude entry whose start row belongs to a session that no longer holds the stage ended **lost**.

**CU5. How the session learns of admitted units.** `loom subagents watch --queue` takes no selector. It returns when a Claude entry of the stage is admitted and unclaimed (it prints each with the values of CU1), when the queue is drained (every writer entry passed and no review entry out), when an entry is `exhausted` or held (plan 3), or at its timeout. It prints the same lines the guard's denial prints, from one formatter. It exits 0 with admitted units to spawn, 7 when the queue is drained and 8 when an entry needs the session's decision. The lease of one watch per parent session stays.

**CU6. A session that stops spawning.** The Stop hook's decision (`commands/hook/idle_stop.rs`) gains one rule in a new module, checked before its children-quiet gate and with its own per-session cap: while the stage's queue holds an admitted, unclaimed Claude entry, the stop is blocked and the session reads the lines of CU5. The block is bounded: at most three per session, counted in the rule's own marker file, whatever the heartbeat does between them (an earlier Stop rule re-armed on every heartbeat with no bound; the knowledge records it under the stage-throughput mistakes). The block ends when the session spawns the units, or at the fourth stop, which goes through. After the fourth stop the session is idle with units admitted and unclaimed, and the gate is held by them (DP10). Nothing new detects that: the session's heartbeat stops with its turn, and the hung-session handling of the tree at 62beb743c (`orchestrator/monitor/`, `orchestrator/core/event_handler/recover_hung.rs`) replaces a session whose heartbeat is stale, so the stage sits through that handling's own threshold and no longer. A token names a unit and an attempt, never a session: the admitted tokens are offered by the watch to whichever session is the stage's current one, and the session that replaces a silent one claims the same tokens. Unit `f-stop-rule` reads that threshold at the stage base and reports it.

## Stage `native-lane`

Territory: `loom/src/native_worker/{admission,admission_unit,admission_chain,admission_control,ids,runner,runner_chain,runner_recover,runner_repair,model,store,index_fold,index_jobs,mod}.rs` and `native_worker/supervisor/claim.rs` with their tests and the native contract test files, `loom/src/commands/subagents/{mod,native_start,native_args,native_view,fix_lane}.rs` with their tests, `loom/src/commands/subagents/wait/native*.rs`, `loom/src/relay/payload.rs` with its tests, `loom/src/orchestrator/core/inbox_drain/worker_control.rs` with its tests, `loom/src/hooks/guard/relay/control_subagents/**`, `loom-hooks/tests/loom-control-subagents.sh`, the status ledger's `tokens_jobs.rs` with its tests, two integration test files that drive the removed flags and the native queue, and two test lines of `signals/format/codex_native.rs`. The exact list is the stage's `files:`.

**NL1. The daemon admits a native unit (D4.1).** `admit_unit` (a new file, `native_worker/admission_unit.rs`) runs the checks of `admit_start` that do not assume a session asked: ids, model and effort against the provider's lists, the stage's licence, no unverified record, no other request running under the unit id. It takes the brief as bytes, computes the digest and creates the invocation through `store::create_invocation`. The record store, the boundary, the proxy and the supervisor are not changed.

**NL2a. Plan 3's refusal for held units goes.** Plan 3 leaves `native_worker::admission::refuse_held_unit`, called from `admit_start`. It is deleted with `admit_start`: a held entry is never placed (DP1), so nothing admits it. The worker-control arm plan 3 adds for `loom stage units amend` stays untouched.

**NL2. One unit id, more than one provider (D4.7).** `check_unit_provider` refuses a unit id that another provider's record holds. It is narrowed: a unit id may be admitted on another provider once every earlier invocation under it is `Terminal` and not `Held`.

**NL3. The fixed cap and the native queue go (D4.1).** The unit queue is the only place a unit waits, so the lane's own queue is deleted: `MAX_ACTIVE_PER_STAGE`, `check_capacity`, `MAX_QUEUED_PER_STAGE`, `MAX_PREDECESSORS`, `admission_chain.rs`, `runner_chain.rs` (with the queued settlement at daemon stop), `Phase::Queued`, `NativeEvent::{Queued, Dequeued}`, `Predecessor`, `NativeUnitState.after`, `create_queued_invocation`, the chained-journal branch of `supervisor/claim.rs`, and the tests that pin them (`runner_chain_tests.rs`, `chain_contract_tests.rs`, the chain and cap tests of `admission_tests.rs`). Measure the lines at the stage base and record them.

**NL4. `loom subagents start` asks for a fix unit.** The session no longer starts native units. The command keeps its name and becomes the stage session's request for a `fix` entry: `--unit-id <id> --brief <path>`, optional `--mechanical` and repeatable `--check <command>`. `--provider`, `--model`, `--effort` and `--after` go, with their payload fields and the relay guard's grammar for them. The relayed request reaches `units::request::request_unit` (stage `dispatch`). `fix_lane.rs` is deleted: a fix entry runs on Claude by construction (D4.7), so the refusal it printed has nothing left to refuse. `message`, `cancel`, `release`, `status`, `result`, `list`, `harvest` and `watch` stay.

## Stage `dispatch`

Territory: `loom/src/orchestrator/core/unit_dispatch.rs` and the child modules under `orchestrator/core/unit_dispatch/`, `loom/src/units/{decide,attempt,request}.rs` with their tests, `loom/src/orchestrator/core/stage_executor.rs` (stages at once, the stage wait), the stage-start call that fills a queue, and `loom/src/host_verify/submit_quiet.rs` (one read of the queue).

**DP1. Filling a queue (D4.1).** One function fills a stage's queue from the stage's units before the stage session is launched, so a daemon-run stage has its queue file before its first spawn. Each unit becomes an `implement` entry at the rung of its `lane`. A unit whose facts say `risk: open-design` becomes a `lead` entry (`loom-lead-engineer`) from its first attempt (D4.9). Who calls the fill is the one place this plan depends on the operator's second open decision: the operator chose option A, so units exist before a stage starts. The fill takes every unit of the stage record and runs after plan 3's claim check in the pre-spawn gates of stage start, before the first agent is launched. On each tick an entry's `held` flag is read from plan 3's unit-claims record (`unit_claims::load`, `UnitClaims::is_held`; item N3.3), so a unit released with `loom stage units amend` is placed on the next tick and a held unit is never placed. Plan 3's verify refuses a unit whose lane's provider the stage does not license, so the fill meets none.

**DP2. The tick (D4.1).** `tick_units` runs once per daemon tick for each executing daemon-run stage: bind starts (CU3), settle ended workers (DP3), drive checks (DP4), queue reviews (DP6), place waiting entries (AD4) and write tokens or call `admit_unit`, then update the admission state from the tick's throttle signals and clean ends (AD1). The decisions are pure functions in `units::decide` over the queue and a view; the tick performs their actions. The queue file is the scheduler's state across a daemon restart: the tick never trusts memory for a unit's state.

**DP3. How an attempt ends.**

| The worker ended | The entry |
| --- | --- |
| with success | goes to its check (DP4), or to `passed` when it has none |
| by throttle (TH6), lost (CU4), with its supervisor lost, or cancelled by a daemon stop | is queued again on the same rung, at most twice on one rung; the third such end counts as an own failure |
| native `Failed` or `TimedOut` with no throttle mark, or cancelled by a session or the operator | own failure (DP5) |

**DP4. A unit's check (D4.7).** When a writer entry's worker ended with success and the unit has `check` commands, the daemon runs them as host test jobs through `host_verify::test_jobs::submit` and reads each result with `load_result` (item N2.1), in the stage worktree, under the check ceiling. Plan 2 admits at most 12 test jobs of one stage at a time, so the tick submits a unit's commands as that limit allows and keeps the verdict `checking` meanwhile. A submit that is refused for good (`RefusalKind::Permanent`: the stage's confinement resolves to `inherit`, or an adapter reads the command as a full run) and a result in state `Refused` are no failure of the unit: the entry passes on its worker's success, as a unit with no check does, and the reason is kept as the attempt's evidence. Every command passing gives `passed`. A check the unit's schema marks exclusive is submitted with the request's `exclusive` mark, so it takes every check slot while it runs, as plan 2 builds it.

A failure is never charged on its first showing (ruled on 2026-12-20). Workers of one stage share one checkout: a half-written file of another unit fails a build, a script, and in a language with no separate build step a test that a runner then reports as failed; and a flaky test fails for nobody's reason. So the first failing run sets the verdict `unconfirmed`, and the daemon runs the failure once more, at the first tick on which no other writer entry of the stage is `started`:

- where the failing command is one test-runner invocation an adapter recognises, the adapter names the failed tests, and the command expects exit code 0 with no assertion on its output, the rerun is those tests by name, built by the functions the gate's own rerun by name uses (`testrun::rerun::sole_runner_invocation` and `narrowed_command` of plan 1, over `failed_tests` of plan 2); it costs seconds. A rerun by name that cannot be judged (a build failure, nothing selected, unparsed output, a timeout) falls back to the whole command, as the gate's does;
- otherwise the rerun is the failed command whole. For a project whose check is a script no adapter recognises, that is the unit's check, once, when quiet.

The rerun is final when no other writer entry was `started` at any time during it: a failure then is the unit's own, and a pass passes the unit and charges nobody. A rerun another writer overlapped is void and is repeated the same way, at most three times. No writer is held back for a rerun: that would hold work back for a reason other than a throttle. After the third void rerun the entry takes the verdict `undecided`: it is charged to no unit and climbs no rung; the watch reports it with exit 8 and the file that holds the first failure and the last one, and the stage session decides (a fix request that names its id takes it over, DP12). The first rerun starts at the first tick with no other writer started, which comes at the latest when the stage's other writers have ended. An unconfirmed entry is pending, and so is an undecided one: the gate waits until the session has dealt with it (DP10). The rule needs no knowledge of a language: it reads an adapter's own names where one exists and reruns the command where none does. A passed check is not run again (the gate rule holds its pass).

**DP5. Escalation (D4.7).** An own failure queues the entry again one rung up on the same provider, with an attempt brief (DP7). At the top rung it becomes an exception (DP9). A fix entry starts on Claude `sonnet`, or `haiku` when the session marked it mechanical, and climbs the Claude ladder. Debugging and fixes for review findings or later gate failures never reach Codex or agy, because a fix entry is placed on Claude only (AD4).

**DP6. Review per unit (D4.8).** When a writer entry reaches `passed`, the daemon queues a `review` entry whose scope is the files of the unit's `owns` that plan 2's per-file store lists as due. With none due, no entry is queued. The round reaches the store through the harvest that exists. When every writer entry of the stage has passed and no review entry is out, the daemon queues one unscoped review entry, once per stage attempt: plan 2's gate needs one well-formed unscoped round. A review entry has no check and no ladder; it ends when its worker returns. Its scope is the unit's due files whoever wrote them, a native unit's children included. The daemon writes the review entry's brief: the unit, its files, and, for a native unit whose children ran, how many, what each was asked where the provider reported it, and a line saying so when the provider reported them incompletely (NS5). A changed path that no unit of the stage owns is a stray path: the daemon lists stray paths when a writer entry ends, the watch prints them, and the brief of the unscoped review names them, so they are reviewed and reported and never accepted in silence.

**DP7. The attempt brief (D4.7).** For attempt two and later the daemon writes `<work_dir>/units/<stage-id>/attempts/<unit-id>-<n>.md`: the unit's brief, then a section per earlier attempt with its lane, how it ended, the tail of its report and the tail of the failing output. The file holds at most 256 KiB (the brief limit of the native lane, `MAX_BRIEF_BYTES`); the excerpts are cut first, at 16 KiB each. The next attempt starts from the tree the earlier one left: nothing is reset.

**DP8. Waiting is recorded (D4.5).** A stage's wait runs from the tick it was first ready to the tick it started, when the reason was the stages-at-once ceiling. A worker's wait runs from `ready_since` to its admission. Both are added to `<work_dir>/units/waits.json`: seconds and count for stages, seconds and count per provider for workers, and for workers the reason (behind a working limit after a throttle, or behind a ceiling the user set). The same file counts the units shifted to another provider, per provider left and per reason (AD3). The file names the plan it belongs to, and the first tick of a run on another plan starts it from zero, so totals never carry from one run into the next.

**DP9. Exceptions (D4.9).** The daemon queues a `lead` entry in three cases only:

- an own failure at the top rung of the unit's ladder: one entry for `loom-senior-software-engineer` at effort high, with the attempt brief;
- a unit whose facts mark an open design question (DP1);
- a conflict between units: the confirmed failing output of a unit's check names a path that another unit of the stage owns and that the failing unit does not own itself (two units of one stage may own one path when one waits for the other through `after`; the later unit is then its owner, for review scope and for the stray-path list). The next attempt is then a `loom-lead-engineer` entry whose brief names both units, in place of a rung up.

A lead entry that fails its check gets the verdict `exhausted`; the watch reports it (exit 8), and the stage session decides. The entries that wait for an exhausted or an undecided entry never start, and the unscoped review is not queued while one stands. The session clears either with a fix request that names its id (DP12). No lead entry is queued for any other reason.

**DP10. The gate waits for the queue.** `submit_quiet::tree_writers` (plan 1, stage `gate-autorun`) counts a stage as having a writer out while `units::queue::pending_writers` is not empty. A unit queued and not yet spawned, a unit queued again one rung up, a unit whose check is unconfirmed and a unit whose check ended undecided each keep the gate from starting; the last until the stage session has taken it over with a fix request. `loom check` in such a stage is refused by the refusal an earlier plan built for a worker that is out; stage `dispatch` makes that refusal name each queued unit and say that the gate runs when the queue has drained, and that `--force` checks the tree as it stands while a queued unit may still write it. An exhausted entry is not pending: the session has the watch's report and decides with the gate free to run.

**DP11. Stages at once (D4.5).** The bound is the `loom run -p` value when the flag was given, else the `ceilings.stages_at_once` key (project tier, then user tier, then 4). The daemon reads its four keys again on every tick through `user_config::load_strict`, so a value changed in a settings surface applies to the running plan within one tick. Plan 2's check ceiling needs no such read: the host job's own process reads it at each slot attempt (agreed with the author of plan 2), so this plan builds the tick's re-read for its own four keys only.

**DP12. A fix request.** `request_unit` adds a `fix` entry for a relayed `loom subagents start` from the stage's own session while the stage is executing, and reads the brief through the bounded no-follow reader the native lane uses (`read_worktree_brief`). A request whose unit id names an `exhausted` or an `undecided` entry takes that entry over: it becomes a `fix` entry with the request's brief, waiting on Claude, and passes or climbs like any fix entry. A request whose unit id names any other entry is refused.

## The wait record and the waiting figure (stage `admission`)

Two workers of stage `admission`. The metaplan proposed a stage `capacity-settings` for the setting surfaces; plan 2 builds those surfaces and lists every registered key on them, so what is left is two small pieces, and a stage of their own would cost a whole stage lifecycle for them. Territory: `loom/src/plan_stats/waits.rs` (four match arms), the statistics record and its builder under `loom/src/plan_stats/`, and the web statistics schema and fixtures that mirror the record. The keys themselves are registered by the skeleton (SK7).

**CS1. Four settings, three surfaces (D4.5).** `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` and `ceilings.stages_at_once` are set in loom's configuration, in the `loom config` screen and in the web settings dialog. Both surfaces list every registered key (plan 2, D2.4), so the rows exist once the skeleton registers the keys; the skeleton regenerates the web configuration fixture with the keys, and worker s2 proves each key on each surface with a contract test.

**CS2. The waiting figure (D4.5).** A run's totals from `waits.json` enter the run's statistics record when the run ends. Beside each of the four settings the three surfaces show the seconds ready stages, or ready workers per provider, waited in recent runs: one match arm per key in `plan_stats::waits::figure_line` (item N2.3), which `loom config --list`, the screen's inspector and `ConfigEntry.figure` all print. A worker waits only behind a back-off after a throttle or behind a ceiling the user set, so the line says which, and a run in which nothing waited reads differently from a run with no record. Beside `ceilings.shift_percent` the line gives the units shifted to another provider in recent runs, with the reasons. This stage also adds its fields (the waits, the shifts, and the children's tokens of NS7) to the closed field list of plan 2's statistics export and to its scrubber test: plan 2's export is built before these fields exist and refuses whatever its list lacks.

## Stage `native-subagents`

Source: the operator's decisions of 2026-12-20 (O). A Codex or agy worker's own subagents may write code. The stage's main agent must know what they did, a Claude reviewer reviews what they wrote, and their tokens enter loom's accounting. A provider that cannot report what its children did and what they cost keeps its subagents off.

What the tree does at 62beb743c: loom starts Codex with its multi-agent feature disabled, with the comment that token accounting follows one thread per worker (`native_worker/boundary/mod.rs`, `APP_SERVER_ARGS`); the Codex reducer holds one thread id and drops every notification of another thread (`machine/turns.rs`); a Codex worker's tokens are read from the one rollout file whose name carries that thread id (`tokens/discover.rs`, `commands/usage/codex_scope.rs`); loom opens the agy session at protocol version 1 with no client capability (`acp/wire.rs`), ignores every update kind and session it does not know (`acp/prompts.rs`) and reads tokens from the `usage` of each prompt answer. The tree holds no capture of either provider with children. Four things are not known: whether Codex enables its multi-agent feature by default, what a child thread's rollout holds and whether it names its parent, whether `agy acp` starts subagents at all, and what either provider reports of a child's tokens.

**NS1. One unit, one family.** A native unit and its children are one unit: one brief, one `owns`, one `check`, one place in the queue. The daemon admits units; it neither admits nor refuses a child. Nothing in either protocol lets loom bound a child's writes, so ownership, the check and the review stay at the unit.

**NS2. The gate, per provider.** Children are enabled for a provider only while a passing probe record of that provider exists on this installation (NS3). Without one, the worker is started as at 62beb743c, and the reason is recorded and shown. A capture passes when it shows, for every child the worker started:

- an identity, a start and an end on the worker's own stream;
- its tokens, as figures of that child in a form a reader of loom counts, attributable to the unit. A single figure for parent and children with no split does not pass: nothing in a capture can show that such a figure is complete. For Codex that means a child rollout that is tied to the worker (it lies in the worker's own directory or names its parent thread) and that does not replay the parent's history into the count;
- what it was asked (a title or a description) is recorded where the provider gives it and is not required;
- more than one child: the probe asks its worker for two subagents at the same time, and a nested one where the provider allows it; a capture with fewer than two children fails, because one sequential child proves nothing of children that run together;
- completeness: the probe runs one worker in one known run, so it compares every record the provider wrote for that run (each rollout or session record that the capture ties to the run: by the parent thread, by the run's own directory or by the worker's private root, whichever the capture shows) with the children the journal holds. A record that is neither the parent nor a journalled child fails the gate, and so does a run for which the probe cannot tell. A provider that hides a child would otherwise pass with a silent zero. The same comparison runs on every real unit that ran with children, when its worker has ended: a record the provider wrote that belongs to no worker and no journalled child of the stage voids the provider's passing record. Its subagents are then off for every later unit until a new probe passes, and every status surface shows the reason (the unit, the stage and the count). That is the operator's rule at run time: no accounting, no subagents. A unit for which the comparison cannot tell changes nothing and is logged. `loom usage` also shows the rows and tokens of such records, in no unit's total.

The keys `native.codex_subagents` and `native.agy_subagents` (default true) let the user turn a passing provider off. They never turn a failing provider on. A provider that starts reporting later is enabled by a new probe, with no code change as long as its forms are ones the readers know.

**NS3. The probe.** `loom subagents probe --provider <codex|agy>` starts one native worker through the boundary loom has, with children enabled for that run and a fixed brief that asks the worker to start two subagents at the same time on small read-only pieces in a scratch directory, the second with a subagent of its own where the provider allows one. It keeps the provider's frames (the supervisor's provider log), scrubbed of paths and ids, evaluates NS2 with the same readers the daemon uses, writes the record (verdict, the reasons, the provider's version, the date, the path of the scrubbed capture) under loom's home directory, and prints it. No actor of this plan's own stages can run it: the changed launch exists only in the worktree's build, a stage session holds no provider credentials, and a host job has no network. After the install the daemon runs it by itself, so enabling does not rest on a step the user must remember: the first time the daemon admits a unit of a native provider for which no record exists for the installed version of its program, and again when that version changes, the daemon starts the probe once, in the background, beside that unit. A probe that could not run leaves a failing record with that reason, so the daemon does not repeat it for the same version. It never delays a unit for the probe: units of that provider start without children until a passing record exists. The command stays as the manual way to run it or to run it again. A probe costs one short worker run of that provider's quota (a brief of a few lines and two or three delegated read-only pieces) and runs once per provider and program version on an installation. Setting the provider's key (`native.codex_subagents`, `native.agy_subagents`) to false stops loom from probing that provider at all. An addition of the author; the operator may prefer the manual step alone. A record made with another version of the provider's program than the one installed is no record. `loom status`, `loom subagents status` and the scheduling report show each native provider's state: on, off by the user's key, or off with the reason (no probe yet, the version changed, or what the capture lacked).

**NS4. Built on constructed fixtures, promised only where observed.** No capture exists when this stage runs, so every reader is built against fixtures constructed from what the provider's documentation states, each marked constructed, with the real forms of a field carried: present, explicit null and absent. The first probe on the operator's machine is the first real capture. Where its forms differ from the constructed ones the gate fails closed (subagents stay off for that provider, with the reason shown), and the scrubbed capture is the input of the fix. The plan promises the operator's three conditions for a provider only where its probe passed.

**NS4a. What the protocol pages say, as claims.** Read on 2026-12-20 and not verified against a running provider: at protocol version 1 an agy client opts into subagents with a client capability, and into per-call token usage with a second one; the parent's stream then carries a `subagent_update` per child with its state, and a child that failed is `idle` with a stop reason of `error` inside that state; the per-call usage draft removes the `usage` field of the prompt answer, which loom reads at 62beb743c, so the reader takes both forms. For Codex nothing is documented in the tree: the unit that owns the launch reads the provider's own help and feature list at stage time.

**NS5. Know.** Each reducer persists a journal event when a child starts and when it ends (`NativeEvent::Child { id, title, live }`, added by the skeleton), folded into `NativeUnitState.children`. The source is the provider's own stream, recorded by the supervisor, never the worker's summary alone. `loom subagents status` and `result` print a unit's children. When the unit ends, the daemon puts the family into the brief of the unit's review entry (DP6): how many children ran, what each was asked where reported, the unit's files that changed, and a line that says so when the stream reported a child incompletely (a start with no end, or a provider log that reached its cap).

**NS6. Review.** Everything a native unit's family wrote is reviewed by a Claude reviewer, through the review entry of DP6: its scope is the unit's due files whoever wrote them, and its brief says that children wrote parts of the unit. A file a child changed outside the unit's `owns` is a stray path (DP6): listed, named in the unscoped review's brief, reviewed and reported.

**NS7. Accounting.** Children's tokens are counted in every place a native worker's tokens are counted at 62beb743c (the live flow, the statistics record that reads it, and `loom usage`; the job views of the status screens carry no token figure), attributed to the unit and its provider, and they reach plan 2's export through the same record. Exact per-call figures are used where the provider gives them and the child's session figure otherwise. The agy reader takes both forms the protocol has for a prompt's usage: the end-of-turn field loom reads at 62beb743c and the per-call field of the protocol's draft. A unit whose children's tokens the provider did not report says so: `loom usage` prints a line for it, and the statistics record counts such units (`native_children_unreported`); no figure is a silent zero. The protocol draft that adds per-call usage removes the end-of-turn field loom reads at 62beb743c, for every agy worker, with or without children: the agy reducer of stage `native-subagents` takes both forms, and its contract `agy-own-per-call-usage-counted-once` is the guard that agy accounting keeps working when a provider version drops the old field. A Codex child's rollout counts for a unit only when the unit's own journal names the child's thread, and its rows from before the child's journalled start never count, so a fork that replays the parent's history is not counted twice.

**NS8. Signals and count.** A child's rate-limit, quota or overload error is classified as the parent's is (TH1, TH2): every thread or session on the worker's stream belongs to the worker. A unit's live children are added to its provider's count (AD2).

**NS9. Proof and deadline.** The boundary's emptiness proof holds at 62beb743c for anything that runs inside the boundary (an empty process namespace on Linux; session, group and environment marker on macOS), so a child thread, a child process or background work that a cancel did not stop is killed at teardown and proven gone before ownership is released. At the unit's deadline loom cancels each live child the protocol lets it cancel, then the parent, as at 62beb743c; what remains is killed at teardown.

## Stage `doctrine`

Depends on the seven stages beside the skeleton (`admission`, `throttle-signals`, `claude-units`, `native-lane`, `dispatch`, `native-subagents`, `native-subagent-tokens`). Territory: rule 2. It rewrites by sentinel: each brief lists the phrases to find with `rg -F` and what replaces every hit. Byte ceilings are set to the measured sizes after the edits.

**DOC1. What the stage session does.** In a daemon-run stage the session's instruction is: run `loom subagents watch --queue`; spawn each unit it names, as named, in the background, in one message; run the watch again; when it reports the queue drained, go on to the stage's tail. To have a review finding or a gate failure fixed, write a brief and run `loom subagents start --unit-id <id> --brief <path>`; the daemon queues it on Claude. The session never picks a tier, a provider or a number of workers.

**DOC2. What is deleted.** The wave, staffing, Codex and agy sizing, routing and native start text a daemon-run stage no longer reads: in `skills/loom-orchestration/SKILL.md`, `CLAUDE.md.template`, the native text of `loom/src/orchestrator/signals/format/{native_doctrine,codex,agy,codex_native}.rs` with its golden fixtures, and the plan-writer skill with `references/{codex-implementers,agy-implementers,parallelization,stage-sizing}.md`. Text an integration-verify or a knowledge stage still reads stays.

**DOC3. The ladder as code applies it.** One paragraph replaces the ladder prose of plan 1: the daemon starts every unit on its lane, queues a unit whose own attempt fails one rung up on its own provider, moves a unit to another licensed provider only when its own has no room, and queues an exception at the top rung. The text says that no provider has a count bound by default, that the daemon holds work back only on a leading or a lagging signal of the provider, and that a ceiling is the user's to set per provider; no text promises a bound for the machine.

**DOC4. Left for plan 5.** The stage writes, into the plan's report for the cleanup plan, the list under "Leaves for later plans" as the merged tree shows it.

**DOC5. Needles of the verification plan that this stage's text keeps.** The contract file of that plan (`loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs`) is a frozen test when this plan runs, and it reads surfaces this stage edits. A unit that rewords a sentence holding one of these keeps the needle: on the orchestration skill `loom test -- <command>`, `due for review`, `every changed file is covered by`, `exclusive: true`, `ceilings.check_commands`, and the sentences that say setup prefixes each criterion, that integration-verify checks run one at a time, and that a wait for a slot counts against no timeout; on `README.md` the key `ceilings.check_commands` in the configuration table, in the `loom config` paragraph and in the dashboard sentence, whose list of sections names `ceilings`, `loom stats export --out <file>` with `loom sends nothing`, and `.loom-test/`, `.claude/` and the exception for `.loom/cache/`; on `CLAUDE.md.template` `loom test -- <command>` in rule 5; on `AGENTS.md.template` and the native prompt the same needle, with the preamble block at most 765 bytes. It forbids `two host jobs`, `jobs at once` and `forty-four base configuration keys`; the README's count of base configuration keys is recounted by unit `w5-readme-agents-orphans` and pinned by no test. A unit that must reword a required sentence stops and reports: the edit of that frozen contract is then a planned edit, named by the contract's id in the stage's integrity paragraph.

## Stage map

Depth three among implementation stages: the two skeleton stages, then seven side-by-side stages, then `doctrine`; then `integration-verify` and `knowledge-distill`. `loom run -p 7` runs the widest level at once; the default of 4 runs four and queues three.

| Stage | Depends on | Owns |
| --- | --- | --- |
| `queue-skeleton` | nothing | `loom/src/units/**` (types and stubs), `loom/src/lib.rs` (one line), `quota/pressure.rs` (stubs), `orchestrator/core/unit_dispatch.rs` and its directory with the module line and the call, the scheduling report fields, the `unit-claim` entry, the visibility of the verification store's file helpers |
| `native-skeleton` | nothing | the native journal events and their fold, every literal site of the native records, the launch argument and the reducers' call sites, the gate, probe, `admit_unit` and child token stubs, the `probe` and `watch --queue` entries, the seven keys in `loom/src/user_config/**` with the web fixture |
| `admission` | both skeleton stages | `units/{admission,place}.rs`, `quota/pressure.rs`, `signals/format/budget.rs` and its tests, `plan_stats/waits.rs` (four arms), the statistics record and its builder, the web statistics schema and fixtures |
| `throttle-signals` | both skeleton stages | `native_worker/{machine,protocol,acp}/**` (the throttle arms), `units/{throttle,throttle_claude}.rs` |
| `claude-units` | both skeleton stages | `loom-hooks/**`, `commands/hook/{unit_claim,idle_stop_units}.rs`, `units/{token,bind}.rs`, `commands/subagents/wait/**`, the hook registration |
| `native-lane` | both skeleton stages | the native lane's admission, queue and store files, `commands/subagents/{native_start,native_args,fix_lane}.rs`, `relay/payload.rs`, `inbox_drain/worker_control.rs`, the relay guard grammar |
| `dispatch` | both skeleton stages | `orchestrator/core/unit_dispatch/**`, `units/{decide,attempt,request}.rs`, `orchestrator/core/stage_executor.rs`, the fill call, `host_verify/submit_quiet.rs` |
| `native-subagents` | both skeleton stages | `native_worker/boundary/mod.rs` (the launch arguments), `native_worker/machine/children.rs`, `native_worker/acp/{children,wire}.rs`, the gate (`native_worker/subagent_gate.rs`), the probe (`native_worker/subagent_probe.rs`, `commands/subagents/probe.rs`), the family record (`native_worker/index_children.rs`) |
| `native-subagent-tokens` | both skeleton stages | the token readers for a child: `loom/src/tokens/{children,discover,discover_agy,accumulate}.rs`, `loom/src/commands/usage/{native_threads,codex_scope,provider,provider_types,completeness}.rs` |
| `doctrine` | the seven above | rule 2 |
| `integration-verify` | `doctrine` | the plan's whole-codebase checks |
| `knowledge-distill` | `integration-verify` | `doc/loom/knowledge/**` |

The file sets of the two skeleton stages are disjoint, and so are those of the seven side-by-side stages. Against the program's proposed shape: the skeleton is two stages; `native-lane` is new and takes the native lane's files from `admission` and `dispatch`, so that the constant and the queue it deletes are referenced from one stage's files only; `native-subagents` and `native-subagent-tokens` are new, from the operator's decision of 2026-12-20 that native workers have subagents of their own (the accounting readers are a stage of their own because the work does not fit six workers); `capacity-settings` is folded into `admission`. All are additions of the author.

## Needs from earlier plans

Nothing below exists at 3d7d3271f unless it says so. An item marked **asked** waits for its owner's sheet; the plan file states the confirmed name.

### From `PLAN-agy-support`

| Id | What | Where |
| --- | --- | --- |
| N0.1 | `Implementer::{Claude, Codex, Agy}` and `Implementers::{includes_codex, includes_agy, includes_claude}` | `loom/src/models/stage/implementers.rs`; in the tree at 3d7d3271f |
| N0.2 | `native_worker::model::Provider::{Codex, Agy}`, the agy driver, `agy::lane::agy_lane`, `codex_backend::codex_lane` | in the tree at 3d7d3271f |
| N0.3 | `quota::read_snapshot` with the agy reading | stage `agy-quota`; in the tree at 3d7d3271f |
| N0.4 | Stage `agy-accounting` adds `NativeUsage` and `usage_in` to `native_worker/index_jobs.rs` | not merged at 3d7d3271f; no file of this plan depends on it |

### From plan 1 (`PLAN-tail-and-shape.md`)

| Id | What | Built by |
| --- | --- | --- |
| N1.1 | `crate::host_verify::submit::quiet::tree_writers(work_dir: &Path, stage_id: &str, session_id: &str) -> TreeWriters` in `loom/src/host_verify/submit_quiet.rs`; `QUIET_PERIOD_SECS` | stage `gate-autorun`, worker f1 |
| N1.2 | The daemon's gate decision reads that predicate on its tick (`loom/src/orchestrator/core/gate_autorun.rs`) | stage `gate-autorun`, worker f4 |
| N1.3 | `(why: <reason>)` on a worker row above the floor; the stage key `dependency_why` | stage `plan-shape` |
| N1.4 | Doctrine: "Lanes and ladders" (decision E3), the gate text (E4), one worker per independent piece (E2) | stage `doctrine` |
| N1.5 | The Stop hook's dispute rule in a module beside `commands/hook/idle_stop.rs` | stage `dispute-fast-path` |
| N1.6 | `GateStats.wait_secs`, the seconds a gate job waited for a slot | stage `gate-results` |

### From plan 2 (verification core)

| Id | What | State |
| --- | --- | --- |
| N2.1 | `JobKind::Test`; `host_verify::test_jobs::{TestRequest, TestResult, TestSubmission, submit, load_result, read_log_tail}`, with `TestRequest { stage_id, command, dir, timeout_secs, tag, exclusive }`, `TestSubmission { Queued { job_id }, Refused(TestRefusal { kind, reason }) }`, `RefusalKind { Capacity, NotLive, Permanent }`, `TestState { Queued, Running, Exited, TimedOut, Refused, Cancelled }`, `TestResult { state, exit_code, started_at, finished_at, duration_ms, waited_ms, output, log, reason }` (a timeout is the state `TimedOut` and the text of a refusal is `reason`; there is no `timed_out` and no `refusal` field) and `read_log_tail(work_dir, stage_id, job_id, max_bytes) -> Result<String>`; records under `verification/<stage>/tests/<job>/`. No adapter classification is stored: the tick classifies a job's output itself | types by `verification-skeleton`, behaviour by `worker-tests` |
| N2.2 | A test job's command holds one check slot (`verify::criteria::slots`) and never joins, supersedes or waits behind a gate job; at most 12 test jobs of one stage are queued or running | `check-concurrency`, `worker-tests` |
| N2.3 | `ceilings.check_commands` in section `[ceilings]` (`loom/src/user_config/ceilings.rs`); `plan_stats::waits::figure_line(key, home, project) -> Option<String>`; `ConfigEntry.figure`; the inspector line of the `loom config` screen | key by `verification-skeleton`, figure by `check-settings` |
| N2.4 | `verify::review::coverage::due_files(&rounds, &current, &exempt) -> Vec<String>`, with `rounds = verify::review::store::load_rounds(work_dir, stage_id)`, `current` from `verify::review::fingerprint::compute` and `exempt = coverage::Exempt::for_stage(stage, work_dir, &rounds, &current)`; a well-formed scoped round covers the files of its `scope` at their recorded hash; `ReviewRound::is_full()` | `review-coverage` |
| N2.5 | The worker preamble's `loom test` text | plan 2's `doctrine` stage |

### From plan 3 (compiled plans)

| Id | What | State |
| --- | --- | --- |
| N3.1 | `UnitSpec`, `UnitFacts`, `RiskClass` in `loom/src/models/stage/units.rs`; the stage record carries the units through one flattened field (`Stage.unit_record`, a `UnitRecord { units, waive, contract_session }`), so the daemon reads `stage.unit_record.units` | plan 3, stage `compiled-skeleton` |
| N3.2 | `Lane`, an enum of ten variants with `as_str`, `provider` and `is_floor`, in `loom/src/models/stage/units.rs` | plan 3, stage `compiled-skeleton` |
| N3.3 | The unit-claims record: `crate::unit_claims::load(work_dir, stage_id) -> anyhow::Result<Option<UnitClaims>>` and `UnitClaims::is_held(unit_id)`; a unit absent from the record is not held. The check runs in the pre-spawn gates of stage start (`orchestrator/core/provision_gate.rs`), before the first agent is launched. `loom stage units amend` releases a unit. Plan 3 also leaves a guard arm (`loom-hooks/_unit_claims.sh`, `loom_held_unit_spawn`) and `native_worker::admission::refuse_held_unit`; this plan deletes both | plan 3, stage `stage-start-claims`; names final at plan 3's second checkpoint |
| N3.4 | The contract writer is a companion session (`SessionType::Contract`, `stage.unit_record.contract_session`), never a subagent; the quiet predicate counts it as a writer | plan 3, stage `contract-beside` |
| N3.5 | `check: Vec<AcceptanceCriterion>` (string or map form); `after`: unit ids of the same stage. Verify refuses a path owned by two units of the plan and a lane whose provider is not in the stage's `implementers` | plan 3, stages `compiled-skeleton` and `units-verify` |
| N3.6 | Every unit is a worker, one-unit stages included | plan 3 |
| N3.7 | `append_units_section` in `loom/src/orchestrator/signals/units_section.rs`, called from `append_v2_section`, renders a stage's units into its signal; plan 3 adds `contract_writer` to plan 1's `TreeWriters`, read by `writing()` | plan 3, stages `stage-start-claims` and `contract-beside` |

## Leaves for later plans

### Surfaces plan 5 may read as built

| What | Where |
| --- | --- |
| The queue file, the tokens, the attempt briefs, `admission.json`, `waits.json` | `<work_dir>/units/**` |
| `crate::units` | `loom/src/units/**` |
| `loom subagents watch --queue`; `loom subagents start --unit-id --brief [--mechanical] [--check]`; `loom hook unit-claim` | CLI |
| `loom-hooks/_unit_queue.sh` | hook |
| The keys `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` and `ceilings.stages_at_once` | configuration |
| `NativeEvent::Throttled`, `NativeUnitState.throttle` | native journal |

### Deleted by this plan

`MAX_ACTIVE_PER_STAGE`, `MAX_QUEUED_PER_STAGE`, `MAX_PREDECESSORS`, `check_capacity`, `admission_chain.rs`, `runner_chain.rs`, `Phase::Queued`, `NativeEvent::{Queued, Dequeued}`, `Predecessor`, `create_queued_invocation`, `fix_lane.rs`, the flags `--provider`, `--model`, `--effort`, `--after` of `loom subagents start`, the seven routing constants and `routing_line` of `budget.rs`, and the doctrine of DOC2.

### Orphaned, for plan 5's inventory

| Becomes unread | Where it lives | Check after the merge |
| --- | --- | --- |
| The rest of the `## Model Budget` section (one usage line per provider) | `signals/format/budget.rs` | does any session act on it |
| The session-side lane fallback text ("route terra-tier work to ...") | `signals/format/native_doctrine.rs`, if DOC2 left any | `rg -F` |
| `loom_native_lane_refusal` and `loom_native_lane_spawn` | `loom-hooks/_spawn_policy.sh` | the refusal's text names a start command that no longer takes `--provider` |
| The watch with selectors, its leases and exit codes, for a standard stage | `commands/subagents/wait/**`, orchestration skill | integration-verify and knowledge stages still use them; a standard stage does not |
| The brief handoff for a same-type wave | `loom-hooks/_spawn_policy.sh` | still delivers for a single spawn |
| `spawns.jsonl` | `loom-hooks/spawn-guard.sh` | this plan removes none of its readers (`commands/status/data/execution_models.rs`, `provider_data/ledger.rs`, `commands/usage/spawn_join.rs` at 3d7d3271f), so it stays read |
| Knowledge pages that state the fixed cap, the native queue, `--after` chains or the routing sentence | `doc/loom/knowledge/architecture/codex-concurrency.md`, `orchestrator-loop.md`, `conventions/model-and-effort-config.md` | this plan's `knowledge-distill` rewrites them; plan 5 confirms |
| `agents/loom-lead-engineer.md` | `agents/` | stays: DP9 queues it |

## Not in this plan

| Left out | Where it goes |
| --- | --- |
| A session per Claude unit through the session launcher | rejected by the operator; revisit if the stage session's context from handbacks becomes the limit on width |
| A worktree per worker, a worktree pool | ruled out by the operator |
| A budget shared by every plan on one machine, any model of the machine | not built |
| The unit schema and its plan-time checks | plan 3 |
| `loom test`, the check ceiling, per-file review tracking | plan 2 |
| Deleting watch leases, unused guard arms and the remaining orchestration code | plan 5 |
| Per-model quota, live requests or tokens per minute, provider response headers | loom reads none of them |
