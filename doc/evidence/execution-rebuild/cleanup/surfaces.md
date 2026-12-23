# Cleanup doctrine surfaces

Source citations beginning with `units/`, `orchestrator/`, `commands/`, `models/`, or `verify/` are under `loom/src/`.

The source graph and `loom test` consult `.loom` state. Source searches substitute for graph
lookups here. The K1 resolver builds directly with Git absent from its tool path. K3 historical
path and environment lists are stage acceptance checks.

| Class | File and anchor | Proof | Action |
| --- | --- | --- | --- |
| K5 | `agents/loom-advisor.md`, Capabilities, Delegate exploration to `Explore` subagents | Read one anchor with `loom-hooks/_unit_queue.sh::loom_unit_queue_check` says a worker reports the need to its orchestrator.  | Replace with the caller's sweep request: question, search scope, and behaviour versus paths. |
| K5 | `agents/loom-advisor.md`, Delegating Exploration, Spawn only `Explore`, by agent type | Read one anchor with Common decision Who spawns. | Delete the spawn instruction. |
| K5 | `agents/loom-advisor.md`, Delegating Exploration, Never spawn an implementer type | Read one anchor with Common decision Who spawns. | Delete the restriction on the kinds the advisor may spawn. |
| K5 | `agents/loom-advisor.md`, Delegating Exploration, Brief each one narrowly | Read one anchor with Common decision Who spawns. | Delete the spawn brief and the one-message instruction. Request scope goes in Capabilities. |
| K5 | `agents/loom-advisor.md`, Constraints, and Agent only for read-only `Explore` subagents | Read one anchor with Common decision Who spawns. | Delete the permission. Move the cited-evidence rule here. |
| K5 | `skills/loom-plan-writer/SKILL.md`, Model Selection Per Stage, A plan states a subagent effort only in a stage description that pins worker tiers | Read one anchor with `units/decide/fill.rs::set_lane` sets unit effort from `lane::effort`. | Delete the prose override. Keep the plan's lane and the separate stage effort. |
| K5 | `skills/loom-plan-writer/SKILL.md`, Model Selection Per Stage, brief and respawn at haiku | Read one anchor with `units/decide/fill.rs::entry_for` fills the queue entry from `UnitSpec`. | Ask plan authors to settle the brief before assigning the haiku lane. |
| K5 | `skills/loom-plan-writer/SKILL.md`, Model Selection Per Stage, tier its hardest finding needs | Read one anchor with `units/request.rs::request_unit` handles fix requests. | Scope manual fix allocation to stages without a unit queue. Keep one fix worker per round and state the fix-request lane. |
| K5 | `skills/loom-plan-writer/SKILL.md`, Model Selection Per Stage, and the waiting protocol: | Read one anchor with Common K5 queue ownership. | Drop the pointer to the manual waiting instructions removed from the reference. |
| K5 | `skills/loom-plan-writer/SKILL.md`, Parallelization Strategy, the stage agent still runs the gate, the review loop and the commit | Read one anchor with `orchestrator/core/gate_autorun.rs::autorun_stage` submits the gate. | Keep the stage session's fix and commit responsibilities. |
| K5 | `skills/loom-plan-writer/references/authoring-detail.md`, Lead engineer units, Direct the stage agent to a `loom-lead-engineer` | Read one anchor with `units/decide/fill.rs::entry_for` queues the lead. | Direct the plan author to specify an open-design unit. |
| K5 | `skills/loom-plan-writer/references/authoring-detail.md`, Lead engineer units, keeps the gate, the review loop and the commit | Read one anchor with `orchestrator/core/gate_autorun.rs::autorun_stage`. | Delete the stage assignments from the lead brief explanation. |
| K5 | `skills/loom-plan-writer/references/stage-sizing.md`, Subagent response budget, that stays long (3600) so one background watch covers | Read one anchor with `orchestrator/monitor/heartbeat.rs` tracks stage heartbeat expiry. | Separate the idle budget from a watch deadline without instructing the stage session to choose one. |
| K5 | `skills/loom-plan-writer/references/stage-sizing.md`, Subagent response budget, spawn a Claude-only wave as foreground parallel | Read one anchor with `orchestrator/signals/units_section.rs::INTRO` assigns provider, rung and timing to the daemon. | Replace the manual protocol and exit list with a pointer for sessions outside a daemon-run stage. Keep the queue fact. |
| K5 | `skills/loom-plan-writer/references/stage-sizing.md`, Subagent response budget, ESCALATION RULE: a failure against clear acceptance moves the task up one tier | Read one anchor with `units/decide/ends.rs::settle` handles failed attempts. | Keep the native attempt and fix facts. Point sessions assigning their own workers to Rule 7. |
| K5 | `skills/loom-plan-writer/references/stage-sizing.md`, Subagent response budget, it now feeds the orchestrator's decomposition | Read one anchor with `models/stage/units.rs::UnitSpec` carries the owns and brief fields. | Put file paths, signatures, patterns, wiring, and error handling in unit briefs. |
| K5 | `skills/loom-plan-writer/references/stage-sizing.md`, Subagent response budget, Spawn ONE loom-software-developer (haiku) subagent | Read one anchor with `units/decide/fill.rs::entry_for` fills the queue from units and `orchestrator/core/gate_autorun.rs::autorun_stage` submits the gate. | Show a settled haiku unit and an anchored brief. Remove the instruction to spawn it and the gate-and-commit sequence. |
| K5 | `skills/loom-plan-writer/references/codex-implementers.md`, Lane comparison, Foreground parallel `Agent` calls in one message | Read one anchor with `orchestrator/signals/units_section.rs::INTRO`. | Describe the Claude queue and point sessions outside a daemon-run stage to Rule 6. |
| K5 | `skills/loom-plan-writer/references/parallelization.md`, Hierarchies, Teams, Ultracode, Spawn workers BY AGENT TYPE: inside a stage | Read one anchor with `orchestrator/signals/units_section.rs::INTRO` and `loom-hooks/_unit_queue.sh::loom_unit_queue_check`. | Remove the generic spawn directions. Keep lead-specific waves and the Rule 6 reference. |
| K5 | `skills/loom-plan-writer/references/bookend-stages.md`, integration-verify, it is read once review is clean | Read one anchor with `orchestrator/core/gate_autorun.rs::autorun_stage` starts the gate independently. | Remove a prescribed order between reading the gate and handling review. |
| K5 | `skills/loom-plan-writer/references/v2-contracts.md`, Token discipline, then read the gate (`loom check <stage-id>` and `--static`), commit and complete | Read one anchor with `verify/review/coverage.rs::due_files` and `orchestrator/core/gate_autorun.rs::autorun_stage`. | Keep the rule that changed files are due for review. Remove the stage gate sequence. |
| K5 | `README.md`, Cost control by construction, A Claude-only wave runs as foreground parallel | Read one anchor with `orchestrator/signals/units_section.rs::INTRO` and `commands/subagents/wait`. | Scope worker-selector waiting to stages outside the unit queue and state the queue mechanics as product behaviour. |
| K5 | `README.md`, Model Allocation, The orchestrator decomposes the work, hands each subagent full context | Read one anchor with `units/decide/fill.rs::fill_entries` maps each typed unit to the queue. | Credit the plan's units with the division of work and the daemon with the schedule. |
| K5 | `README.md`, Cost control by construction, Everything larger goes to the cheapest subagent that can do it | One fixed hit. `units/decide/fill.rs::entry_for` uses each plan unit's lane. | Scope manual allocation to sessions that assign their own workers. |
| K5 | `README.md`, Cost control by construction, Respawn a failed Opus attempt at `effort: high` | One fixed hit. `units/decide/ends.rs::escalate` handles escalation. | Scope the manual respawn instruction to work outside the queue. |
| K5 | `README.md`, Cost control by construction, Review fixes return to the Sonnet or Haiku tier that wrote the code | One fixed hit. `units/request.rs::fix_entry` chooses the queued fix lane. | Scope manual fix allocation to work outside the queue. |
| K5 | `README.md`, Model Allocation, It is also the coordinator of a 2-level hierarchy | One fixed hit. `units/decide/fill.rs::entry_for` sets a queued lead to opus. | Scope the model override to a manually delegated lead outside a daemon-run stage. |
| K4 | `agents/loom-advisor.md:6`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `skills/loom-code-review/SKILL.md:112`, `ONCE, beside` | Fixed case-insensitive search, 39 lines. | Kept. The logic probe, which the review signal still requests. |
| K4 | `README.md:194`, `vouch` | Fixed case-insensitive search, 39 lines. | Kept. The sign-in provider attests to identity. |
| K4 | `README.md:678`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:763`, `[--contract <`, `--contract <id>` | Fixed case-insensitive search, 39 lines. | Kept. Live option on the contract commands. |
| K4 | `README.md:770`, `[--contract <`, `--contract <id>` | Fixed case-insensitive search, 39 lines. | Kept. Live option on the contract commands. |
| K4 | `README.md:932`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:934`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:936`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:938`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:942`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:944`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:947`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:949`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:951`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:958`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:960`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:962`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:964`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:967`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:969`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:971`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:973`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:975`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:1189`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `README.md:1332`, `--contract <id>` | Fixed case-insensitive search, 39 lines. | Kept. Live option on the contract commands. |
| K4 | `README.md:1485`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Live configured effort value. |
| K4 | `skills/loom-usage/SKILL.md:149`, `Up to 6` | Fixed case-insensitive search, 39 lines. | Kept. Concurrent stage sessions. The default comes from `types_runtime.rs::RunArgs`. |
| K4 | `skills/loom-background-jobs/SKILL.md:218`, `jobs at once` | Fixed case-insensitive search, 39 lines. | Kept. Application scheduler catch-up. |
| K4 | `skills/loom-plan-writer/references/converting-worker-tables.md:27`, `xhigh` | Fixed case-insensitive search, 39 lines. | Kept. Migration skill text preserves old notation. |
| K4 | `skills/loom-plan-writer/references/stage-sizing.md:77`, `six workers` | Fixed case-insensitive search, 39 lines. | Kept. Plan-author sizing guidance. |
| K4 | `skills/loom-plan-writer/references/parallelization.md:3`, `six workers` | Fixed case-insensitive search, 39 lines. | Kept. Plan-author sizing guidance. |
| K4 | `skills/loom-plan-writer/references/v2-contracts.md:70`, `The implementation session` | Fixed case-insensitive search, 39 lines. | Kept. Frozen harness ownership while the two sessions run concurrently. |
| K4 | `skills/loom-plan-writer/references/v2-contracts.md:80`, `[--contract <`, `--contract <id>` | Fixed case-insensitive search, 39 lines. | Kept. Live option on the contract commands. |
| K4 | `skills/loom-plan-writer/references/v2-contracts.md:148`, `[--contract <`, `--contract <id>` | Fixed case-insensitive search, 39 lines. | Kept. Live option on the contract commands. |
| K4 | `skills/loom-plan-writer/SKILL.md:50`, `six workers` | Fixed case-insensitive search, 39 lines. | Kept. Plan-author sizing guidance. |
| K4 | `skills/loom-plan-writer/SKILL.md:209`, `Integration-verify lists` | Fixed case-insensitive search, 39 lines. | Kept. The multi-stage skeleton's stub proof. |
| K4 | `skills/loom-plan-writer/SKILL.md:219`, `six workers` | Fixed case-insensitive search, 39 lines. | Kept. Plan-author sizing guidance. |
| K4 | `skills/loom-plan-writer/SKILL.md:379`, `Integration-verify lists` | Fixed case-insensitive search, 39 lines. | Kept. The multi-stage skeleton's stub proof. |
| K5 | `skills/loom-plan-writer/references/converting-worker-tables.md:3`, `Files owned` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| K5 | `skills/loom-plan-writer/references/converting-worker-tables.md:22`, `Files owned` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| K5 | `skills/loom-plan-writer/references/converting-worker-tables.md:24`, `Tier cell` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| K5 | `skills/loom-plan-writer/references/converting-worker-tables.md:25`, `Tier cell` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| K5 | `skills/loom-plan-writer/references/converting-worker-tables.md:27`, `Tier cell` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| K5 | `skills/loom-plan-writer/references/converting-worker-tables.md:29`, `Tier cell` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| K5 | `skills/loom-plan-writer/references/converting-worker-tables.md:67`, `Files owned` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| K5 | `skills/loom-plan-writer/references/converting-worker-tables.md:68`, `Files owned` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| K5 | `skills/loom-plan-writer/references/converting-worker-tables.md:69`, `Files owned` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| K5 | `skills/loom-plan-writer/SKILL.md:56`, `worker table` | Retired-construct search, 10 lines. | Kept: migration skill text. |
| Handoff | `commands/distill.md` and its command skill, Tier-1 files are summaries and pointers | `template.md`, Receiving worker surfaces. | Received from template. Expanded the hierarchical layout paragraph to name the tier-1 files. |
| Handoff | `commands/distill.md` and its command skill, A topic past ~40 lines moves to tier-2 | `template.md`, Receiving worker surfaces. | Received from template. Kept the size rule with the topic path, summary and link. |
| Handoff | `commands/distill.md` and its command skill, Every knowledge file except mistakes files states the current tree | `template.md`, Receiving worker surfaces. | Received from template. Expanded Current truth to include every excluded historical form. |
| Handoff | `commands/distill.md` and its command skill, Replace the stale section in place | `template.md`, Receiving worker surfaces. | Received from template. Expanded Current truth with the replacement rule. |
| Handoff | `commands/distill.md` and its command skill, History belongs only there | `template.md`, Receiving worker surfaces. | Received from template. Named the mistakes files in the preceding sentence and kept the link rule. |
| Handoff | `commands/distill.md` and its command skill, Outside a stage | `template.md`, Receiving worker surfaces. | Received from template. Placed the direct-writing introduction after the hierarchical layout. |
| Handoff | `commands/distill.md` and its command skill, Find the home in INDEX.md | `template.md`, Receiving worker surfaces. | Received from template. Placed outside-stage step 1. |
| Handoff | `commands/distill.md` and its command skill, Write through the CLI | `template.md`, Receiving worker surfaces. | Received from template. Placed step 2's CLI write and index rule. |
| Handoff | `commands/distill.md` and its command skill, `loom knowledge update` appends | `template.md`, outside-stage step 2. | Received from template. Kept the new-topic scaffolding instruction. |
| Handoff | `commands/distill.md` and its command skill, `loom knowledge replace-section` | `template.md`, outside-stage step 2. | Received from template. Kept the heading syntax and append fallback. |
| Handoff | `commands/distill.md` and its command skill, name the wrong claim | `template.md`, outside-stage step 2. | Received from template. Kept the replacement content rule. |
| Handoff | `commands/distill.md` and its command skill, A new topic also gets annotate | `template.md`, Receiving worker surfaces. | Received from template. Placed step 3 with the annotation and tier-1 summary link. |
| Handoff | `commands/distill.md` and its command skill, A direct edit leaves INDEX.md stale | `template.md`, Receiving worker surfaces. | Received from template. Placed step 4's direct-edit synchronization command. |
| Handoff | `commands/distill.md` and its command skill, end a batch | `template.md`, outside-stage step 4. | Received from template. Kept the final knowledge check. |
| Handoff | `commands/distill.md` and its command skill, Knowledge-distill stale-knowledge row | `template.md`, Receiving worker surfaces. | Received from template. Extended Corrections first with the deadline and duplicate-heading check. |
| Handoff | `commands/distill.md` and its command skill, In a knowledge-distill stage every memory ends with a receipt | `template.md`, Receiving worker surfaces. | Received from template. Extended the existing receipt paragraph to name the pending queue. |
| Citation | `commands/pressure.md`, orchestration Rule 6 | Heading-sentinel search. | Cite the demoted heading under Outside a daemon-run stage. |
| Citation | `skills/loom-plan-writer/SKILL.md`, orchestration Rules 6 and 7 | Heading-sentinel search. | Cite both demoted headings. |
| Citation | `skills/loom-plan-writer/references/parallelization.md`, three Rule 6 citations | Heading-sentinel search. | Cite the demoted heading. The Rule 7 anchor link still resolves. |
| Citation | `skills/loom-plan-writer/references/stage-sizing.md`, Rule 6 | Heading-sentinel search. | Cite the demoted heading in the manual waiting pointer. |

## Class counts

| Class | Listing | Before | After |
| --- | --- | --- | --- |
| K1 | `skill_commands_resolve`, `slash_command_commands_resolve`; common command scan `word:` for unscanned surfaces | 0 in both tests (496 skill and 10 slash invocations). The scan's 218 word diagnostics contain 0 retired commands. | 0 in both tests (491 skill and 19 slash invocations). The same 218 word diagnostics contain 0 retired commands. |
| K2 | Common command scan over README, skills except orchestration, agents, commands and command skills; count `loom-checked.txt` | 554 flags checked, 0 flag diagnostics, 0 help failures | 554 flags checked, 0 flag diagnostics, 0 help failures |
| K3 | `rg -n -wF -f "$S/surfaces-k3-symbols.txt"` with 110 names from the four plans' deletion lists, plus `rg -n -F loom/src/codex/limits.rs` | 0 symbol hits, 0 path hits | 0 symbol hits, 0 path hits |
| K4 | `rg -n -F -i -f "$S/k4-sentinels-surfaces.txt"`, 158 sentinels, orchestration skill excluded | 0 members, 39 kept lines | 0 members, the same 39 kept lines |
| K5 | Read against common.md's decision table, then `rg -n -F` for the anchors; retired-construct search from the brief | 27 decision members, 10 migration lines kept | 0 retired-string hits, the same 10 migration lines |

The command scan used the worktree build's `Cli` parser with normal startup bypassed
to avoid reading workspace state. The remaining `word:` lines are prose, placeholders,
or grouped command notation. Manual checks cover:

- README's `loom plan hook` is internal. Its help reads
  `Usage: loom plan hook --session-dir <SESSION_DIR> <EVENT>`.
- README's stage hold/release/skip/retry/human-review and review status/integrity
  shorthand expands to live subcommands. The lead's `loom stage dispute-*` is
  shorthand for the live dispute commands. The quoted `loom map` in the
  retrieval example is also a live command.
- README's split `loom status --web --terminals` appears in `status --help`.
  The stage-sizing reference's split `loom subagents watch` describes
  `--timeout <TIMEOUT>`, which appears in the watch help.
- `loom new-command --help` in `skills/loom-dead-code-check/SKILL.md:135`
  is a made-up feature in its plan example. The usage skill's `--force` is
  on `loom stage retry`.
- Help confirms `loom run -p` and `loom config -k`. The two new
  `loom knowledge annotate --blurb` examples replace two removed watch-option
  mentions in the flag count.

## Outside my files

- `loom/src/commands/usage/sections/lifecycle_orientation.rs:10` says the advisor spawns only
  Explore. Owner is the integration verification fix worker.
- `loom-hooks/_unit_queue.sh:11` says the advisor sends Explore. Owner is the integration
  verification fix worker. Common rule 6 keeps the exemption itself.

- Signal-text updated the old Rule 6 heading citation in `loom/src/orchestrator/signals/format/helpers.rs` during the stage.
- Template handoffs to the orchestration skill, stage signals, and subagent
  preamble belong to the recipients named in `template.md`.

## Kept

The usage skill's Debug & Recover and Force Complete sections serve operators. The
Codex implementers reference leaves the stage gate and commit to the orchestrator.

The table gives the reason for each K4 and migration hit. The lead's three-worker limit, waves,
foreground waiting and wait lease apply to its own team inside the lead unit. The K5 queue guard
expressly allows that team. The operator owns the decision on the three-worker limit.

Authoring guidance on unit sizing, floor lanes, and the Implementation lanes paragraph still
serves plan authors. The advisor's front matter stays. Stage sizing retains the one-shot handback guidance under Outside a daemon-run stage. The three loader tables have 66 catalog rows. README hook names and counts stay.

An advisor verifies a finding it relies on by reading its cited line. Its own constraints retain
that rule after deleting its delegation section.

## Pins to follow

- `delegation_doctrine_contract_tests.rs` reads the advisor line starting `` - Spawn only `Explore` ``
  and requires `effort: medium` on that line. Assert the caller-facing sweep request.
- `routing_guidance_contracts.rs` reads the stage-sizing GOOD example for a line starting
  `Spawn ONE` containing `loom-software-developer`. Assert the example's `lane: haiku`.

## Agent sizes

Before:

```text
 4145 agents/loom-advisor.md
 9277 agents/loom-code-reviewer.md
 8353 agents/loom-lead-engineer.md
 4944 agents/loom-logic-prober.md
 5969 agents/loom-senior-software-engineer.md
 1859 agents/loom-software-developer.md
 5876 agents/loom-software-engineer.md
40423 total
```

After:

```text
 3505 agents/loom-advisor.md
 9277 agents/loom-code-reviewer.md
 8353 agents/loom-lead-engineer.md
 4944 agents/loom-logic-prober.md
 5969 agents/loom-senior-software-engineer.md
 1859 agents/loom-software-developer.md
 5876 agents/loom-software-engineer.md
39783 total
```

The plan-writer skill is 64,443 B and 387 lines, down from 64,896 B and 388 lines.

## Verification

- Both K1 tests passed. Their compiled resolver reads the surfaces at run time, so
  the post-edit run used the same binary and the worktree's edited files.
- Markdownlint CLI2 passed all 13 edited Markdown files.
- The asset mirror and routing lines were checked directly. The `assets::` and
  `planning::guidance::` module runs through `loom test` remain for the stage gate.
  Loom startup and the result wait consult `.loom/work`, outside this worker's access.
- The retired strings match no surface in this sweep. The pins worker owns the
  retired-phrase ledger.

## Retired strings

```text
Delegate exploration to `Explore` subagents
Spawn only `Explore`, by agent type
Never spawn an implementer type
Brief each one narrowly
and Agent only for read-only `Explore` subagents
A plan states a subagent effort only in a stage description that pins worker tiers
brief and respawn at haiku
and the waiting protocol:
tier its hardest finding needs
the stage agent still runs the gate, the review loop and the commit
Direct the stage agent to a `loom-lead-engineer`
keeps the gate, the review loop and the commit
that stays long (3600) so one background watch covers
spawn a Claude-only wave as foreground parallel
ESCALATION RULE: a failure against clear acceptance moves the task up one tier
it now feeds the orchestrator's decomposition
Spawn ONE loom-software-developer (haiku) subagent
Foreground parallel `Agent` calls in one message
Spawn workers BY AGENT TYPE: inside a stage
it is read once review is clean
then read the gate (`loom check <stage-id>` and `--static`), commit and complete
A Claude-only wave runs as foreground parallel
The orchestrator decomposes the work, hands each subagent full context
Everything larger goes to the cheapest subagent that can do it, spawned by agent type
Route visual or CSS fixes and mainstream feature code to a cheaper tier. Review fixes return to the Sonnet or Haiku tier that wrote the code
Respawn a failed Opus attempt at `effort: high` with every attempt in the brief
It is also the coordinator of a 2-level hierarchy (spawned with `model: sonnet`
```
