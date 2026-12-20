# Execution Rebuild Metaplan

This file is the hand-over for a program of five plans that changes how loom verifies and executes plans. It is not a loom plan. A team of agents with no other context writes plans 2 to 5 from it, each when its turn comes, and reads in it what plan 1 is now. The operator asked for maximum detail here, so every plan section carries its evidence, its settled decisions with their reasons, the questions still open, the code it changes, a proposed shape and its acceptance.

How the plans are specified and written:

- Plan 1 is written: [PLAN-tail-and-shape.md](PLAN-tail-and-shape.md), with its briefs under `doc/plans/briefs/tail-and-shape/`. It was revised on 2026-12-20 to the operator's decisions of that day. The section "1. Tail and shape" below states what it now carries.
- Plans 2 to 5 are sections of this file. Each is authored with `/loom-plan-writer` just before it runs, against the tree the earlier plans leave, and only after the operator has answered the decisions its section lists as open.
- The operator's decisions of 2026-12-20 are folded into every section. Each settled item carries its source: (O) the operator's own words, (R) a recommendation the operator accepted, (M) a consequence drawn from those, which stands unless the tree contradicts it. A team that finds the tree contradicting an item reports it to the operator and changes nothing on its own.

The evidence behind every figure and decision is in [doc/evidence/execution-rebuild/](../../evidence/execution-rebuild/README.md).

## Status

| Plan | State | Waits on |
| --- | --- | --- |
| 1. Tail and shape | Written. Revised on 2026-12-20; it passes `loom plan verify --strict`. Not dry-run and not pressure-tested since the revision: both remain to do before it runs. (The first pressure round, before the revision, found 67 findings, folded in.) | Commit of the plan and its briefs; a dry run from a host shell on the revised plan; a second pressure round on the revised plan; a re-read of its briefs against the tree once `PLAN-agy-support` has merged. It runs after `PLAN-agy-support`. |
| 2. Verification core | Section below, reduced on 2026-12-20. | The operator's choice of the fields of the statistics export (open decision 1). Plan 1 merged and installed. |
| 3. Compiled plans | Section below. | The operator's choice between a unit list in the plan checked again at stage start, and a unit list written by each stage's agent when the stage starts (open decision 2). Plans 1 and 2 merged and installed. |
| 4. Native units and admission | Section below. Nothing open. | Ready to write when its turn comes: plans 1 to 3 merged and installed. |
| 5. Cleanup | Section below. Nothing open. | Ready to write when its turn comes: plans 1 to 4 merged and installed. Written last. |

Whoever writes, runs or merges a plan updates this table and corrects any section the merge made untrue.

## How to use this file

1. Take context from `loom knowledge` first. Read `doc/loom/knowledge/INDEX.md`, then pull specific questions with `loom knowledge context --query "<question>"`. Each plan section names the knowledge topics its traps rest on.
2. Read "Objective", "Principles", "Glossary", "Evidence and its limits", "Why loom is slow", "Target" and "The gate rule". They hold the reasoning every plan shares. The principles bind every plan: a design that breaks one is rejected before it is written.
3. Read the section of the plan you are about to write, then the evidence files it cites. The evidence is dated 2026-12-20 and comes from one installation. File and line references in it drift.
4. Check the section's "Depends on": the earlier plans are merged and the operator has installed the result. A stage session and the gate run the installed loom, hooks and skills, never the worktree's.
5. Put every question under "Decisions the operator must still make" to the operator before you write. Do not pick a branch yourself. The list of open decisions is also in "Open decisions" near the end of this file.
6. Explore by subagent, with specific questions: haiku first, then sonnet, then opus when an answer does not satisfy. The main agent thinks about the system and delegates the features; design goes to opus.
7. Run the investigations under "Ground first" against the tree as it stands. Every code map names the commit it was read at: read the files again.
8. Write the plan the way plan 1 was written:
   - map the territory into stages whose file sets are disjoint;
   - write the settled decisions of every stage in one file, `doc/plans/briefs/<plan>/common.md`, and start every brief from it;
   - give each stage to an author that grounds it in the code and writes its briefs: sonnet for mechanical stages, opus for state machines, concurrency and security;
   - load the `loom-plan-writer` skill before writing any stage YAML;
   - assemble one plan file, run `loom plan verify --strict`, then `--dry-run` from a host shell, then `/pressure`, and fold the validated findings in.
9. Shape every plan as plan 1's doctrine teaches: a skeleton stage that merges every shared signature, type and registration line, then stages side by side that depend on it alone, then one doctrine stage that owns every doctrine text, then integration-verify and knowledge-distill. A dependency that makes the plan deeper than two states what it needs from the other stage's finished work (plan 1, decision D4). Every worker row or unit starts on a floor lane and states why when it is above it.
10. Rules every plan of this program keeps, from the revision of plan 1:
    - every owned path is in exactly one worker row and in its stage's `files:`;
    - no path is in two stages that run side by side;
    - at most about six workers in a stage; past that, add a stage beside it;
    - no worker is estimated above about 30 minutes;
    - every statement about the repository names the commit it was read at, or is written as a condition;
    - toolchain names appear only in acceptance commands, code maps, deletion lists and ground-first pointers (principle P6; the last three places are an (M) addition).

## The operator's standing instructions

- Scope of use (O). loom is written in Rust and is often used to build itself. It is also used by dozens of people on hundreds of projects in many languages and environments. The first draft of this file argued in the terms of one toolchain and read as written by someone who did not know that. The fault was repeated once during the review of 2026-12-20, when a question about the machine budget argued from the size of loom's own build. Both are recorded in `doc/loom/knowledge/mistakes/redesign-briefs.md`, entry "A Rebuild for Every loom Project Was Argued in Rust Tooling Terms". Principle P6 is the rule that follows.
- The first requirement (O). Stages must stop running all tests all the time, repeatedly, for minor defects that are fixed in seconds. This has cost hundreds of hours. loom has to get faster and better.
- Order of work (O). After `PLAN-agy-support`, the five plans of this program run next and nothing else does. Sibling plans are ignored: no order against them is set, and no plan of this program lists them.
- Method (O, 2026-12-20). Context comes from `loom knowledge` first. Exploration goes to subagents with specific questions: haiku first, then sonnet, then opus when an answer does not satisfy.
- Design (O, an earlier standing instruction, not one of 2026-12-20). Design goes to opus.
- Plan time against stage time (O). More work used to be done at the planning stage and the result was worse. At stage time the agent has more information. Principle P5 is the rule that follows.
- Where the full suite runs (O). Ideally only in integration-verify. A full run in every stage is waste when a stage touches a small part of a large codebase.
- Detail (O). Plans 2 to 5 are written by a team of agents from this file, so it carries maximum detail.
- Scope of the program. The operator asked for one plan and accepted this five-plan program as the hand-over. Nothing is split, merged or re-scoped further without asking. The re-scope of 2026-12-20 (the reduction of plan 2, the revision of plan 1) was asked and approved.
- Cost. Every proposed change states the measured cost it removes. Drop a change that has none.
- Platform features. Before building on a platform feature, name the loom mechanism that already does the job. Headless Claude Code and the Agent SDK were proposed as a worker backend and rejected on that ground.
- One sample. Figures from one installation are one sample. Acceptance bars are structural.
- Current text. A plan's text is never out of date: a statement about the repository names the commit it was read at, or is written as a condition.
- Installs. The operator runs `loom init`, `loom run` and the install. No agent runs `dev-install.sh`.

## Objective

The first goal, in the operator's terms: stages stop running all tests all the time, repeatedly, for minor defects that are fixed in seconds. A one-line fix is followed by a run of what failed, and the full suite runs in integration-verify. loom gets faster and better.

The other goals:

- The cost of verifying a change is proportional to the change. A standard stage's checks scale with what the stage touches.
- A check that passed is not run again in the same stage attempt, and a failure is repaired once.
- Dozens of workers write code at the same time, wherever the work allows it.
- Every piece runs on the cheapest lane that can do it, and a failed piece climbs its own provider's ladder one rung at a time.
- Work is spread over Anthropic, OpenAI and Google within ceilings the user sets, and concurrency backs off before a provider throttles.
- Fewer defects reach review, and those that do are fixed by the worker that still holds the context.
- The system is smaller at the end of the program than at its start. Plans 1, 2, 4 and 5 each delete more lines than they add outside tests; plan 3 reports both numbers (section "Size bars" under "Plans").

## Principles

Every plan of this program rests on these. Each names its reason.

- **P1. The cost of verifying a change is proportional to the change (O, R).** A stage's checks scale with what the stage touches, never with the size of the codebase. Reason: a stage that edits three files of a large codebase today pays for the whole codebase on every gate run, and the operator measures that cost in hundreds of hours.
- **P2. A check that passed is not run again in the same stage attempt (R).** A rerun continues from what failed. Reason: on 2026-12-20, 28% of the gate time of the running plan executed checks that had already passed in an earlier job of the same stage (section "Evidence and its limits").
- **P3. No reuse by proof (R).** Three designs asked loom to prove that an edit cannot affect a check before skipping it: the pass cache (keyed on every file of the checkout), the kept-pass ledger (the impact gate vouches for each changed file) and this file's former plan 2 (results keyed on the files a check reads). Such a proof needs each language's dependency rules. It works for one runner today, Rust's `cargo test --lib` of a single package, and for none of the other 22 adapters. No design of this program may depend on such a proof. Reason: inside one package every check reads the whole package, so a proof saves nothing where the operator's cost lies, and loom cannot hold the dependency rules of every ecosystem.
- **P4. Whole-codebase checks run in integration-verify only (O).** These are the full test suite and the repository's lint, typecheck and build gates in their unscoped form. Reason: integration-verify runs once per plan on the merged tree and already gives the guarantee a full run gives.
- **P5. Stage time over plan time (O).** A decision that needs the real tree is taken at stage time by the agent that has it. Plan-time work is kept to what must be reviewed before a run: stages, their territory, their acceptance, their workers and lanes. Reason: more work at plan time was tried and was worse; at stage time the agent sees the code its decision depends on.
- **P6. Any language (O).** Every problem, decision and example is stated in terms that hold for any language and runner: a check, a test selection, a full run, a checkout, its dependencies and build output, its test data, a machine, an account's quota. A toolchain name appears in the acceptance commands of a plan that changes loom's own code, or beside a second example from another ecosystem. (M) loom's own file paths and symbols may also stand in code maps, deletion lists and ground-first pointers, because those describe loom's own tree; this sentence is the authors' addition to the operator's rule. Before a verification design is settled, walk it through a single-package project in another language and state what a one-line fix reruns there. Reason: loom drives hundreds of projects in many languages; a design argued from loom's own build was wrong twice.
- **P7. Capacity is set by the user (O, R).** loom keeps no model of a machine (cores, memory) and no knowledge of what a project's tools share inside a checkout. It offers ceilings with fixed defaults, changeable in loom's configuration, the TUI and the web UI, and it shows what each ceiling cost in waiting. Reason: cores are only part of what bounds a machine, and loom cannot know which locks, ports or databases a project's tools share.
- **P8. A smaller system at the end of the program than at its start (operator's goal).** Each plan states lines added and deleted; the bars per plan are in "Size bars". Reason: mechanism built to compensate for a missing rule (the kept-pass ledger, the vouching, the check-timing refusals) is what made loom slow and hard to change.

## Glossary

For a reader new to loom. Each term is used in this sense throughout.

- **Plan.** A markdown file under `doc/plans/` whose YAML block lists stages, their dependencies, their files and their acceptance. `loom run` executes it.
- **Stage.** One unit of a plan: a git worktree on its own branch (`.worktrees/<stage-id>/`, `loom/<stage-id>`), one main agent session, its workers, a gate and a merge into the target branch. A dependent stage starts only after its dependency has merged.
- **Standard stage.** A stage that implements part of the plan. Its acceptance checks its own work.
- **Integration-verify.** The stage that runs after every standard stage has merged. It checks the merged tree as a whole: the full suite and the repository's unscoped lint, typecheck and build.
- **Knowledge-distill.** The last stage of a plan. It curates what the plan's sessions recorded with `loom memory` into `doc/loom/knowledge/`.
- **Skeleton stage.** The first implementation stage of a plan shaped by plan 1's doctrine. It merges every shared signature, type and registration line, so the stages after it can run side by side. (M) A skeleton stage is the one place where a body may be a stub. The stub fails loudly when called and names the stage that replaces it, and the plan's integration-verify lists a check that none remains. The no-placeholder rule of the user-level template needs this exception in its text, which plan 1's doctrine stage owns.
- **Worker.** A subagent or native job the stage's main agent starts to write part of the stage's code. A worker row in a plan names its files, brief and lane.
- **Unit.** A worker described as data in the plan's YAML (plan 3): id, owned paths, brief, what it waits for, lane facts. Plan 4's daemon schedules units.
- **Lane.** Where a worker runs: a provider and a model tier, such as `haiku`, `codex terra` or `agy helium`. The floor lanes are the cheapest: `haiku`, `codex luna`, `codex terra`, `agy helium`.
- **Rung.** One step of a provider's ladder of tiers. A failed piece moves up one rung on its own provider.
- **Ceiling.** A user-set upper bound with a fixed default: stages at once, workers per provider per plan, check commands at once.
- **Contract.** A test written for a stage before its implementation, by a separate contract writer, to pin the behaviour the stage must deliver.
- **Freeze.** The step that records a stage's contracts by content hash once they are proved red, so the implementers cannot change them unseen.
- **Dispute.** A filing by a stage session that asks a judge session to rule on a check, a contract or a finding the session believes wrong. A verdict ends it.
- **Host job.** Work the daemon runs on the host, outside any agent's sandbox, in a stage's worktree under the gate's confinement: a gate job, a freeze, and after plan 2 a worker's test command.
- **Check command.** One command a gate job executes for a check, such as one acceptance criterion's shell command.
- **Check.** One thing a gate verifies: an acceptance criterion (a shell command with an expected result), a contract test, or one of loom's own completion checks (goal-backward checks, the tests selected for the stage's changed files, `after_stage`, the static tree scans, test integrity, the review gate).
- **Gate.** All checks of one stage.
- **Gate job.** One run of a gate by the daemon as a host job, asked for by `loom check`, by `loom stage complete` or by the daemon itself.
- **Stage attempt.** The life of one stage worktree from its creation to its merge or its reset. Sessions come and go inside one attempt.
- **First run.** The first gate job of a stage attempt. It executes every check once.
- **Continued run.** A later gate job of the attempt on a changed tree. It executes what failed and what has no result.
- **Confirming run.** In integration-verify, a gate job on the final tree that executes every check.
- **Held result.** The recorded result of a check that a job does not execute again. A held pass is reported with the tree it passed on.
- **Record.** The per-attempt store of each check's latest result, introduced by plan 1 (rule G1), built as one results file per stage ("How plan 1 builds the rule", under "The gate rule").
- **Adapter.** loom's knowledge of one test runner (`TestRunnerAdapter` in `loom/src/testrun/`): how to recognise its command, select tests, parse counts and name failed tests. There are 23 at 561e89f03.
- **Pass cache.** loom's store of passes keyed on the whole checkout. It answers an identical tree only.
- **Kept-pass ledger.** A store of passes bound to a session id and to the impact gate's vouching. It kept nothing in 25 stages and is deleted by plan 1.

## Evidence and its limits

The reports are under `doc/evidence/execution-rebuild/`; its `README.md` lists each file with the question it answers. Four reports were added on 2026-12-20 for the gate rule: `map-gate-reruns.md` (what a gate runs again after a fix, with path and line), `map-runner-adapters.md` (the 23 adapters and what each can select and name), `map-stage-acceptance.md` (what doctrine tells an author to list as acceptance, and what two plans listed) and `measure-gate-reruns.md` (time spent running again checks that had already passed).

Every figure in this file comes from one installation: 26 completed runs with statistics, most of them loom building loom, and the session transcripts of the last 30 days. loom has many users and no analytics. On larger codebases every per-run cost below is higher: a cold setup per checkout, a full-suite run, an exploration pass. The figures show where time goes. They are not targets, and no plan in this program is accepted on a number of minutes. Acceptance bars are structural: dependency depth, checks executed again on a tree where they passed, sessions replaced, work that waits on work it does not need.

| Fact (this installation, 26 completed runs, most of them loom building loom) | Value |
| --- | --- |
| Plans on disk | Two counts. `measure-plan-shape.md`, raw output: 110 plans, which includes the plan written on the day of measurement; 39 have one implementation stage; 34 of the other 71 are one chain; 13 have a level of three or more stages (`design-execution-model.md` counts 12). `design-verification.md` and `design-planning.md`: 109 plans, 39 of them with one stage. Each figure below that comes from one of them names it |
| Summed stage time over plan wall time, 26 runs | median 1.00, max 2.23 |
| Six real plans redrawn at worker level | 3 to 7 workers deep, 10 to 36 wide; as planned, 4 to 9 stages deep |
| Dependency edges between stages, six plans | 37: 8 forced only by a registry, generated or documentation file; 9 by a symbol alone; 20 by an implementation file both stages edit |
| Standard stage, 20 most recent | median 57 min: contract session 8, implementation 18, logic probe 8, review 5, fixes 6, gate waits 3 |
| Time after the last implementer returns | median 45% of a stage |
| Failed gate run followed by another full run | 18 of 20 standard stages |
| Passes kept by the kept-pass ledger | 0 in all 25 stages that record it |
| Integration-verify, 6 runs | median 99 min; 51% waiting on gate runs; median 6 gate runs, 3.5 of them failed, about 14 min each |
| Integration-verify stages with a gate record, statistics | 8 of 26; they ran 51 gate jobs, 23 failed, in 6 h 57 min of gate time |
| Gate jobs of the plan running on 2026-12-20 | 13 jobs over 4 standard stages, 51.9 min; 14.4 min (28%) executed criteria that had already passed in an earlier job of the same stage |
| Size of a fix between two gate jobs | one case on record: 3 test files, 54 lines changed, followed by a 470 s job that executed all 16 criteria |
| Repeated failures | three consecutive jobs of one stage failed on the same four criteria |
| Stage acceptance in practice, two plans sampled | no standard stage of 7 ran a whole-suite command; both integration-verify stages did; standard stages listed 12 to 34 commands each |
| Adapters that name failed tests | 6 of 23 at 561e89f03 |
| Review findings, 501 sampled | 63% in round 1; later rounds nearly as severe; brief silent on the defect in 83% of 35 cases read; 7% catchable by an existing tool |
| Implementers in 20 stages | Claude: 54 sonnet, 6 opus, 4 haiku. Codex: 37 sol, 10 terra, 7 astra, 0 luna |
| One spawn | about 28,000 tokens of boot; a median stage reads 44.5M cached tokens |
| Throttling in 30 days | no 429 and no usage-limit event; six 529 responses; up to 23 agents in one minute without an error |
| Weekly quota on the day | Claude 49% used, Codex 0% |

What is still not measured:

- Anything from another installation, another language or a larger codebase. The statistics export of plan 2 is the only route to such evidence.
- How small the fixes between gate runs are in general. One fix has its size on record; the verification records of the other jobs carry no head, or an empty tree digest.
- Which gate runs were full and which were partial: the statistics before plan 1 cannot say. 18 of 26 integration-verify stages carry no gate record at all.
- How long ready stages, ready workers and check commands wait for a slot. Plan 1 starts counting the check wait; plan 4 adds stages and workers.
- How a real provider throttle looks to loom. None was observed.
- The wall-clock effect of any plan of this program.

## Why loom is slow

The causes, stated for any project loom drives. The first is the one the operator named.

1. **Checks run again after every fix, and every attempt to stop it tried to prove the fix harmless.**
   - A gate job executes every check of the stage. After a failure, the agent fixes one line and asks again, and the next job executes every check again: the linter that passed, the tests that passed, the build that passed. In 18 of 20 standard stages a failed gate run was followed by another full one. Integration-verify runs the whole suite a median six times. In the plan running on 2026-12-20, 28% of gate time executed checks that had already passed in the same stage.
   - No code path reruns only the failed tests of a check, though six adapters already name them.
   - Three designs tried to skip a check by proving that the edit could not affect it (principle P3). The pass cache keys on every file of the checkout, so any edit voids every pass and a failure is never stored. The kept-pass ledger asked the impact gate to vouch for each changed file and bound its record to a session id; it kept nothing in 25 stages, because sessions change at the tail and the vouching works for one of the 23 runner adapters only. This file's former plan 2 keyed results on the files a check reads; inside one package every check reads the whole package, so a one-line fix would still rerun everything. Each of them needs each language's dependency rules, which loom does not have.
   - Doctrine tells plan authors to copy every repository-wide gate into each stage's acceptance (`skills/loom-plan-writer/references/verification-rules.md:15`, read at 561e89f03), so a stage that touches three files pays for the whole repository's lint and build on every run.
2. **A model session schedules the tail from prose.** After the code is written, the stage's main agent runs probe, review, gate, fixes and disputes one after another, following about 47 KB of doctrine. In the stage studied in detail the workers finished at minute 95 and the first gate run started at minute 167; the gate named four failing contracts and printed none of their output; the cause was already recorded in the knowledge base; a stalled wait and then a verdict each replaced the session. By plan 1's own estimates each of its stages carries 40 to 55 minutes that write no code.
3. **The stage is the only unit.** One stage is the unit of isolation, contract writing, review, gate and merge at once. A dependent stage is ready only when its dependency is completed and merged, so one shared file or one imported type costs the dependency's whole life. The planning doctrine then splits work by a size cap and chains the pieces by file overlap. The work itself is wide; the plan makes the chains. 34 of 71 multi-stage plans on this installation (`measure-plan-shape.md`, its 110-plan count) are one chain.
4. **Contracts are written blind, frozen on a build failure and repaired in court.** The contract writer works from the stage description before any code exists, in a session that runs before the implementers. A build failure counts as red, so a frozen test's setup first runs against real code at the gate. Replacing a frozen file takes scratch copies, a trial, a filing, a judge session, a verdict wait and a re-freeze.
5. **Staffing follows habit.** Worker tiers are chosen by the plan author and the stage's main agent. Nothing checks the doctrine's own rule that a row starts on the cheapest lane, and the cheapest Codex tier was never used. The doctrine treats a spawn's cost as the reason to keep workers few, while a spawn is a small fraction of a stage's tokens.
6. **Nothing adapts to the providers or the machine.** Admission is three fixed numbers: 4 stage sessions per run, 6 native units per stage, 2 host jobs for the whole daemon. Quota pressure changes one sentence in a prompt. The binding limit observed is one provider's weekly quota while another sits idle, and no figure tells the user what a limit cost in waiting.

## Target

| Decision | What changes | What it removes | Plan |
| --- | --- | --- | --- |
| **Verification proportional to the change** | Each check's latest result is recorded for the stage attempt. After a fix, a gate job executes what failed and what has no result; a passed check is held. A failed test-runner check reruns its failed tests by name where the adapter names them. A standard stage lists checks scoped to what it touches; the full suite and unscoped gates run in integration-verify, which confirms once on its last tree. | The kept-pass ledger; the impact gate's vouching; full runs after a one-line fix; copying every repository gate into every stage | 1; plan 2 adds failed-test names to 17 adapters |
| **The daemon runs the choreography** | The gate starts when a stage's last worker returns. One wait covers a dispute's filing and its verdict, and the session that waits is kept. The first review round starts beside the logic probe. Later the daemon decides when every unit starts and on which lane and tier; the stage session spawns exactly the Claude units the daemon queued. | Check-timing rules and refusals; session replacement on a verdict; the scheduling, waiting and routing doctrine a model follows today | 1, 4 |
| **Plans are wide by construction** | A plan with more than one stage starts with a skeleton stage; every other stage depends on it alone unless it states what it needs from another's finished work. `loom plan verify` prints depth and width. Later the plan carries typed units whose claims code checks. | Chains; the Stage Necessity Test; the two "few" banners; most compile-order failures between workers | 1, 3 |
| **Tests are owned and repairable** | A setup repair that keeps every assertion is judged in seconds on the fast slot and the session keeps working. Later the contract writer starts beside the implementers, and a build failure is red only where the stage's contracts could have built. | The contract court for fixture faults; the serial contract session; frozen files that cannot run | 1, 3 |
| **Cheapest eligible lane, its own ladder** | `loom plan verify` fails a worker row above the floor that states no reason. A failed piece moves up one rung on its own provider; native units escalate themselves. Later the daemon assigns the lane from the unit's facts. | Tier chosen by habit; routing prose; the idle second provider | 1, 3, 4 |
| **Ceilings the user sets** | Three ceilings with fixed defaults, each changeable in configuration, TUI and web UI: stages at once 4, workers per provider per plan 6, check commands at once 4. Under its ceiling a provider's working limit halves on a throttle and grows back. loom shows what each ceiling cost in waiting. | `--max-parallel 4` as the only knob; the fixed native cap; `DEFAULT_SLOTS = 2`; the pressure sentence | 2, 4 |

## The gate rule

Plan 1 builds this rule; plans 2 and 3 extend it. It answers the first requirement: after a one-line fix, a gate job executes what failed and nothing else. Source: (R), the operator's decisions of 2026-12-20.

### Terms

Check, gate, gate job, stage attempt, first run, continued run, confirming run and held result are defined in the glossary: a gate job runs some or all of a stage's checks; a stage attempt lasts from the worktree's creation to its merge or reset; a first run executes every check; a continued run executes what failed and what has no result; a confirming run executes every check on integration-verify's final tree; a held result is a recorded result a job does not execute again.

### The rule

- **G1 Record.** Each check's latest result, pass or fail, is recorded for the stage attempt with the tree it ran on (HEAD and tree digest), the check's contract digest and the execution identity. The record lives with the stage's verification records under the work directory. It is bound to the attempt and never to a session: a replaced session, a handoff and a daemon restart keep it. Reason: the kept-pass ledger kept nothing because it was bound to a session id and to a proof only one runner can give.
- **G2 First run.** It executes every check once. The daemon starts it when the last writing worker has returned and the quiet period has passed (plan 1, decision C1).
- **G3 Continued run.** A check job on a changed tree executes every check whose recorded result is a failure and every check with no result. It executes nothing else. A check with a recorded pass is reported as held, with the tree it passed on. The daemon's own job after a fix worker returns is a continued run, never a first run.
- **G4 Failed tests by name.** When a failed check is one test-runner command that an adapter recognises, and the adapter named the failed tests of the recorded run (`TestRunnerAdapter::failed_tests`), the continued run executes those tests only, through the adapter's own selection (`select_command`, else one `single_test_command` per test). The check passes when they pass; the other tests of the command keep the pass of the recorded run. The whole command runs instead when:
  - the adapter named no test;
  - the selection finds no test;
  - more tests failed than a fixed cap (proposed: 50);
  - the recorded failure was a build failure or unreadable output;
  - the criterion is more than one plain runner invocation.

  At 561e89f03 six adapters name failed tests: cargo-test, cargo-nextest, go-test, jest, pytest, vitest (checked again at eb75f61ec: the six files that define `fn failed_tests` under `loom/src/testrun/adapters/`). Every adapter can build a command for one test. Plan 2 adds failed-test names to the other 17.
- **G5 Completion.** `loom stage complete` is a continued run on the committed tree, followed by the completion checks. Those always execute on that tree, because they are scoped to the stage by construction: the stage's contract tests, the goal-backward checks, the tests loom selects for the stage's changed files, `after_stage`, the static tree scans, test integrity and the review gate. A stage completes when every check holds a pass and the completion checks pass. A standard stage has no confirming run. Intent for the selected tests: once that selection has passed, a later completion selects from the files that changed since the tree it passed on and executes again the selected tests that failed. If the selection code cannot take that change set at reasonable cost, the gate author says so and the selection keeps running as at the stage base.
- **G6 Unchanged tree.** A request on the tree of the last gate job returns the recorded results, pass or fail, and executes nothing (plan 1, decision C2, with the pressure-test ruling that the target branch tip and the stage's memory journal are part of the comparison).
- **G7 Integration-verify.** Its gate holds the whole-codebase checks (principle P4). The daemon starts the first run when the stage's session starts. Continued runs follow G3 and G4. When the session completes the stage and any file changed since the last run that executed every check, one confirming run executes every check on the final tree. When nothing changed since such a run passed, none is needed. A failing confirming run is followed by continued runs and another confirming run. (M) A plan with one implementation stage and no integration-verify stage (plan 3, D3.6) is the exception to the second sentence of this item: that stage's first run starts as G2 says, when its last writing worker has returned. From G7 it takes the confirming run at completion, for its full-suite command.
- **G8 What drops recorded results.** The check's contract digest changed (its definition was amended). The execution identity changed (environment, containment policy, executables). The stage attempt ended (retry or reset of the worktree). The stage branch took in the target branch (its merge base moved). `loom check --rerun`, which executes every check. Nothing else drops them: no session id and no size of edit.
- **G9 Forcing and selecting.** `--criterion <n>`, `--contracts` and `--static` keep selecting as at the stage base. A selected check with a recorded pass is returned as held unless `--rerun` is given. `--criterion <n> --rerun` is how a flaky failure recorded on an unchanged tree is retried.
- **G10 What stays.** The pass cache (`loom/src/verify/criteria/cache*.rs`) stays in plan 1: it answers an identical tree for jobs outside a stage attempt. The record is consulted first. Whether the cache can then be deleted is a ground question of plan 2. `MAX_FAILED_RUNS` and the review-round limits keep their meaning. The four pressure-test rulings on plan 1 stand (section "1. Tail and shape").

The labels G1 to G10 name the items of this rule only. The program questions this file once called G1, G2 and G3 (the role of `codex luna`, the statistics export, the machine budget) are answered and appear under their subjects in "Decisions taken on 2026-12-20".

### How plan 1 builds the rule

Read at eb75f61ec, from `PLAN-tail-and-shape.md` (stage `gate-results`) and its `common.md` (G-R1 to G-R11). Each item departs from the rule as first written above, or settles a point it left open. All are (M): consequences the authors drew when the plan met the code, not operator decisions. The operator may strike any of them (see "Added by the authors").

- **The results file.** One file per stage, under the stage's verification records, read and written under the stage lock. It holds the merge base it was made against and, for each acceptance criterion, passed or failed, the tree it ran on, its definition digest, its execution identity and how to run it again: whole, or up to 50 failed test names. It also notes the last job that executed every criterion and whether that job passed.
- **How a job is classified.** A forced run (`--rerun` or `--no-cache`) executes everything. A job with no results yet executes everything. In integration-verify a completion executes everything once on the final tree, unless the last full run passed on that same tree. Every other job is a continued run.
- **What a continued run does.** A passed criterion whose definition and execution identity are unchanged is held and reported with the existing outcome origin `RunOrigin::Kept`, so the report code prints it unchanged. A failed criterion with test names runs only those tests. Anything else runs whole: a build failure, unreadable output, a selection that finds no test, a command no adapter recognises.
- **What drops results.** A changed definition or execution identity, a moved merge base, a forced run, and `loom stage reset`, `loom stage retry` or a new worktree. A new session or a daemon restart does not.
- **G1 (M): no attempt marker.** The code has no marker of a stage attempt. Results are dropped at reset, retry, a new worktree and a moved merge base instead. The effect is the one G1 and G8 describe.
- **G4 (M): `failed_only_argv`.** Failed tests are run again through a new adapter method, `failed_only_argv`, that narrows the criterion's own command. `select_command` and `single_test_command` build a fresh command and lose the criterion's package, flags and configuration, and the failed-test names of two adapters (go-test and jest) carry no file. The six adapters that name failed tests implement it; the other 17 take it in plan 2.
- **G3 and G5 (M): what the results cover.** In plan 1 the results cover acceptance criteria. Goal-backward checks, the static checks, test integrity and contract tests still execute in every job that runs the gate. Holding contract tests that passed, in a continued check job, is a settled item of plan 2 (D2.8), because in plan 1 the code that runs contracts is owned by `gate-evidence`.
- **G5 (M): selected tests keep the stage base.** The tests selected for the stage's changed files are still selected from the stage base, because the selection code takes no other base. The record of this file allowed that fallback ("If the selection code cannot take that change set at reasonable cost...").

### Deleted with the rule, all in plan 1

- The kept-pass ledger and its phases: `loom/src/host_verify/kept.rs`, `kept/tests.rs`, `child_kept.rs`, `store/kept.rs`; the keeping phases of `child_complete.rs` (`run_completion_acceptance`, the last phase in `run_after_acceptance`, `forget_unless_eligible`); the tests that pin them (`tests_kept*.rs`, `kept_*contract_tests.rs`, `child_kept_tests.rs`, `loom/tests/kept_ledger_contracts.rs`). At eb75f61ec these test files exist: `host_verify/tests_kept.rs`, `tests_kept_vouched.rs`, `kept_contract_tests.rs`, `kept_reuse_contract_tests.rs`, `child_kept_tests.rs`.
- The impact gate's vouching: `VouchSlot` (a struct, used from `host_verify/child_complete.rs:37,162,265` at eb75f61ec), `ImpactOutcome::vouched`, `loom/src/verify/impact_tests/reach/vouch.rs`, the `VouchSlot` code in `verify/completion/`, the adapter methods `selection_equivalent` and `selection_closed` with `testrun/adapters/cargo_test/closed.rs` and their tests (`vouch_tests.rs`, `vouch_slot_tests.rs`, `closed_tests.rs`, `loom/tests/impact_vouch_contracts.rs`).
- `passed_tests` stays: the zero-test check (`verify/criteria/zero_tests.rs:23` at eb75f61ec) still calls it, though the impact gate's pass record (`verify/impact_tests/runs.rs:125`), its other caller, goes with the vouching.
- `RunOrigin::Kept` (`host_verify/mod.rs:263` at eb75f61ec) is renamed or replaced only within the rules of plan 1's seam (a held result reaches the report as an outcome origin its code already prints).
- `GateStats::criteria_kept` and its web field, replaced by the counters of "Statistics". At eb75f61ec it is read in `plan_stats/{gates,record}.rs`, `plan_stats/{tests_gates,tests_files,gates_contract_tests}.rs`, `commands/status/ui/tui/plan_overview_tests.rs`, `commands/status/web/model_tests_plan_stats.rs`, and in `web/src/api/schema-gates.ts`, `web/src/api/fixtures/plan-stats-snapshot.json`, `web/src/components/plan-overview/sample-record.ts` and `gate-time.contract.test.tsx`, which change together.
- Size: measured with `wc -l` at eb75f61ec, the whole files of the ledger and the vouching hold 1,222 production lines and 3,503 test lines, plus their call sites (an earlier measure at e15c51f46 gave about 1,340 and 3,500). Measure again at the stage base.

### What the code does today

Read at 561e89f03 (`map-gate-reruns.md`, `map-runner-adapters.md`); paths under `loom/src/`.

- **Pass cache.** The key is the criterion's contract digest plus a fingerprint that includes a manifest of every tracked and untracked file of the checkout (`verify/criteria/cache_fingerprint.rs:82-111`, `cache_manifest.rs:73-88`), the absolute acceptance and repository paths, and the text of HEAD. Any edit voids every pass. A failed result is never stored (`cache_contract.rs:222-233`). Commands with `$`, `mktemp`, a URL, any word naming git, or an ignored path are never cached (`cache.rs:57-91`).
- **Kept passes.** Only standard stages are eligible (`host_verify/kept.rs:110-119`). A completion skips a command only for a test-runner criterion whose adapter answers `selection_equivalent` and `selection_closed` (`host_verify/child_kept.rs:302-341`), and only cargo-test does (`testrun/adapters/cargo_test.rs:212,216`). Every other kept criterion runs again in phase two (`child_kept.rs:184-191`). The ledger is bound to session id, policy hash and base (`kept.rs:124-140`).
- **Integration-verify** has no ledger: after any edit all criteria execute (`host_verify/child_complete.rs:193-195`).
- **Failed tests.** No code path reruns only the failed tests of a criterion. `failed_tests` is read only by the impact gate's failure display (`verify/impact_tests/runs.rs:155-193`, `models/impact.rs:84-144`).
- **A complete job runs**, in order: snapshot and HEAD check; the static phase (`verify/completion/static_gates.rs::run_gates`: knowledge, goal-backward, unwired, duplicates, frozen files, test integrity), where a gap stops the job before any criterion runs; acceptance (`child_complete.rs::run_completion_acceptance`); the completion checks when no criterion failed (`run_completion_checks`, `verify/completion/mod.rs::run_checks_with`, `complete_verification_v2.rs::run_v2_with`: contracts and impact-selected tests in standard stages); the last kept phase; the store.
- **Recognition.** `testrun::recognize::located_invocations` lexes a criterion's command, follows `cd`, and expands package-manager scripts (`npm`, `npm run`, `bun run`, `pnpm`, `yarn`, to depth 3). A Makefile target or a shell script is not recognised, so no adapter applies to it.
- **Flags.** `loom check --criterion <n>` (repeatable, 0-based) runs only those criteria and skips goal-backward; `--contracts` runs only the frozen contracts; `--static` runs only the tree-reading gates; `--no-cache` bypasses the pass cache (`commands/verify_selection.rs`).

### The rule walked through four projects

- **A single-package Python service with pytest.** A stage's gate: a linter over the stage's files, `pytest tests/test_orders.py`, `pytest tests/test_billing.py`. First run: the linter passes, two tests of `test_orders.py` fail, billing passes. The fix is one line. Continued run: pytest runs the two failed tests by name. The linter and the billing tests are held. Completion: nothing failed is left, the stage's contract tests run on the committed tree, the stage merges. Today every command runs again after the fix.
- **A Go module.** The gate: `go vet ./orders/...`, `go test ./orders/...`. The first run fails one test. The continued run executes `go test` for that test by name; `go vet` is held.
- **A project whose gate is `make check`**, which no adapter recognises. The first run fails. The continued run executes `make check` whole, because it is the failed check; every other check is held. No project is worse off than today.
- **Integration-verify on a suite of 5,000 tests.** First run: 3 fail. The fix worker returns; the continued run executes the 3 tests. On completion one confirming run executes the suite once more. Two full runs and one run of 3 tests, where this installation's median was 6 gate runs.

### Structural acceptance of the rule, on any installation

- A contract over a stage fixture with six criteria whose commands each append to a marker file: the first run fails criterion 3; one file is edited; the second job executes criterion 3 only and reports five held results; the marker file shows one line for each held criterion.
- The same contract with a new session id for the second job: the result is the same.
- A contract with a test-runner criterion whose adapter names failed tests, over a fixture that is not Rust as well as one that is: the continued run executes the failed tests by name; with no names, or a selection that finds no test, it executes the whole command.
- An integration-verify fixture: first run, an edit, a continued run that executes failures only, then a completion that triggers one confirming run; a second completion on the unchanged tree executes nothing.
- `rg -n 'KeptPasses|VouchSlot|selection_closed|selection_equivalent|criteria_kept' loom/src web/src` prints nothing.
- The statistics of a run carry the counters of "Statistics"; outside confirming and forced runs, the seconds spent executing a check that held a pass are zero.

## What a stage lists as acceptance

Source: (R), the operator's decisions of 2026-12-20. Plan 1's doctrine stage writes it.

- A standard stage's acceptance lists checks scoped to what the stage touches: its own tests, selected by file, name, target or package as the project's runner allows, and the project's lint, typecheck and build in a scoped form where the tool can scope (to the changed files or to the stage's package).
- Unscoped gates are listed in integration-verify only: the full suite and the repository's lint, typecheck and build over the whole repository. A tool that cannot scope is listed in integration-verify only.
- This reverses `skills/loom-plan-writer/references/verification-rules.md:15` (read at 561e89f03, checked again at eb75f61ec), which tells an author to "Copy the repo's FULL canonical gate VERBATIM" into each stage and warns that scoped subsets under-cover. The rewritten rule keeps that warning as a trap: a scoped command must cover every file the stage owns.
- `loom plan verify` already warns on a whole-suite test command outside integration-verify for the 23 runner adapters (`loom/src/plan/schema/validation_suite.rs::warn_full_suite_outside_integration_verify`, reached from `validation/preflight_stage.rs`). No code check is added for lint or build commands: loom cannot know every tool's scope. Doctrine and the language skills carry the examples.
- Examples in doctrine are given for at least three ecosystems wherever one is given (P6). For instance, a stage's own tests: a test file of a JavaScript project with its runner, a Python test module with pytest, one Go package, one Rust module filter. A scoped lint: the linter given the stage's files or package. At 561e89f03 the scoping examples at `skills/loom-plan-writer/SKILL.md:303` and `references/verification-rules.md:56-61` name cargo only, and lint guidance exists only in the Rust language skill.
- Plan 1's own stages keep the acceptance lists they were authored with: the gate that runs plan 1 is the installed loom, which predates the rule. Plans 2 to 5 are written under the rule.

## The stage pipeline

Source: (R), the operator's decisions of 2026-12-20.

- **No worker above about 30 minutes.** This is the rule plan 1's doctrine introduces (decision E2); plan 1's own stages obey it. In plan 1, worker `w5` (about 60 minutes) and `w2` (about 45) of `dispute-fast-path` are split.
- **Review beside the probe.** The first review round starts beside the logic probe when the last writing worker returns; it no longer waits for the probe's report. The report goes to the fix worker with the review's findings and to the follow-up reviewer. This is doctrine only: `skills/loom-orchestration/SKILL.md` (the review loop, steps 0 and 1; step 0 at line 263 at eb75f61ec), `skills/loom-orchestration/references/logic-probe.md`, and the integration-verify sentence in `loom/src/orchestrator/signals/cache/blocks.rs` that already tells every dimension to start in parallel. Cost: the first reviewer does not read the probe report. Trap: the probe is snapshotted and restored (`references/logic-probe.md`), so a stray write by the prober can change the tree under a running review or gate.
- **The contract writer starts beside the implementers.** Built first in plan 3.
- **Why.** By plan 1's own estimates each of its stages carries 40 to 55 minutes that write no code (contract session, logic probe, one review round, its fixes, the gate). Its `gate-evidence` stage has 23 minutes of workers in an 80-minute stage. On this installation's 20 most recent standard stages, implementation was 18 minutes of a 57-minute median.

## Lanes and ladders

Source: (O) for the role of `codex luna` and for `gpt-6.3-astra`; (R) for the rest.

- **Floor lanes:** `haiku`, `codex luna`, `codex terra`, `agy helium`.
- **`codex luna` (O)** takes mechanical work only: scaffolding, very small and easy unit tests, boilerplate, minor UI layout fixes.
- **Ladders.** A failed piece moves up one rung on its own provider.

  | Provider | Rungs, lowest first |
  | --- | --- |
  | Claude | haiku, sonnet, opus |
  | Codex | luna, terra, sol, astra |
  | agy | helium, neon, carbon |

- **`gpt-6.3-astra` (O)** is reached when the lower GPT tiers fail, or on explicit request. It is never a starting tier otherwise.
- **Native lanes escalate themselves (O, R).** A Codex or agy unit whose own attempt fails its checks is queued again one rung up on the same provider, with its partial work, its report and the failing output. Plan 4 makes the daemon do this without asking the stage session. Until then the stage session applies the ladder. This replaces "codex writes first implementations only" for a unit's own attempt.
- **Limit of native escalation (O).** A fix for a review finding or for a later gate failure still goes to Claude. Debugging never goes to Codex. This is recorded in `doc/loom/knowledge/conventions/model-and-effort-config.md`, section "Codex Implementers Run at Effort High and Never Fix".
- **Leaving a provider (M).** A unit leaves its provider only when that provider has no room (ceiling, throttle, quota); it enters the other licensed provider at the equivalent rung and never at `codex astra`. A unit whose own ladder is exhausted is an exception (plan 4, D4.9) and enters no other provider.
- **Reasons above the floor.** A row or unit above the floor states why (plan 1, decision D2).

## Ceilings, concurrent checks and the machine budget

Source: (O, R), the operator's decisions of 2026-12-20.

- **Three ceilings**, each with a fixed default, each changeable by the user in loom's configuration, the TUI and the web UI:

  | Ceiling | Default | Today | Built in |
  | --- | --- | --- | --- |
  | Stages at once | 4 | `loom run -p`, default 4 (`max_parallel_sessions: 4` in `orchestrator/core/orchestrator.rs:71` at eb75f61ec) | plan 4 adds the setting surfaces |
  | Workers per provider per plan | 6 | 6 native units per stage (`native_worker/ids.rs::MAX_ACTIVE_PER_STAGE`); Claude subagents uncapped | plan 4 |
  | Check commands at once, across the daemon | 4 | 2 host jobs (`host_verify/runner.rs::DEFAULT_SLOTS = 2`) | plan 2 |

- **The worker number is a ceiling.** The daemon's working limit starts at it, halves on a throttle signal with a floor of 1, rises by one when a unit of that provider settles cleanly while others wait, and never exceeds the ceiling. A provider under quota pressure does not grow, and its eligible units go to another provider first. What bounds the right level, in the operator's words: throttling and rate limits, the weekly allowance, the machine.
- **Per plan.** Ceilings are per plan. Throttle backoff shares one account between plans without coordination. A budget shared by every plan on one machine is not built.
- **Waiting is shown.** loom records, per run, how long ready stages, ready workers and check commands waited for a slot, and shows the figure beside each setting. That is how the right level is found per machine and project.
- **Concurrent checks (O).** Unit checks may run at the same time. Integration checks may not. loom tells them apart by stage type: a standard stage's checks are unit checks; integration-verify's checks are integration checks and run one at a time. (M) An integration check takes every slot of the daemon while it runs, so no other check command runs beside it. A standard-stage check that needs a shared service (a database, a port, a device) is marked in the plan and then runs alone: it takes every slot.
- **No grouping by build lock.** Two commands that share a lock wait on it by themselves. loom does not know which locks a project's tools take, and does not try to.
- **For plan authors**, in terms every project has: a stage owns one checkout and everything a project keeps in it (installed dependencies, build output, caches, test data), and its workers share that. Add a worker when pieces can share a checkout. Add a stage when they would fight over it (a port, a test database, a generated file), or past about six workers.
- **A worktree per worker stays ruled out** by the operator's constraints recorded in `doc/loom/knowledge/concerns/worktree-build-cold-start.md` ("Constraints set by the operator": parallel stages, all languages, macOS and Linux, no copies, no worktree pool). Every ecosystem pays a cold setup per checkout: a dependency install for JavaScript, a virtual environment for Python, a compile for Go, Rust and C++.

## Statistics

Source: (R), the operator's decisions of 2026-12-20.

- **Counters recorded from plan 1**, per stage:
  - runs by kind: first, continued, confirming, forced and answered from the record;
  - checks held, and checks answered from the record;
  - reruns by name against reruns whole, with the number of tests rerun by name;
  - seconds spent running again checks that held a pass (zero outside confirming and forced runs);
  - seconds a job waited for a slot.

  `criteria_kept` goes; the web schema changes with it.
- **Why.** On 2026-12-20 the statistics could not say which runs were full, 18 of 26 integration-verify stages carried no gate record, and no report had measured how small the fixes between runs were.
- **A statistics export, in plan 2.** One command writes a numbers-only file from the statistics loom already keeps. loom has no upload code; the user sends the file if they choose. It is the only route to evidence beyond one installation. Names of plans and stages, paths, commands and prompts never leave the machine. The list of fields is open for the operator before plan 2 is written.
- **Waiting figures, in plan 4**, for ready stages and ready workers, beside the settings of their ceilings.

## Plans

### 1. Tail and shape

#### What this plan changes

[PLAN-tail-and-shape.md](PLAN-tail-and-shape.md), with its briefs under `doc/plans/briefs/tail-and-shape/`. It changes how a stage ends, how a gate decides what to execute, and how plans are shaped, without a new execution model. After the revision of 2026-12-20 it carries:

- the dispute fast path (decisions A1 to A4);
- gate evidence (B1, B2);
- gate results: the gate rule (G1 to G10 of "The gate rule", built as "How plan 1 builds the rule" says), the deletions of the kept-pass ledger and the vouching, the counters of "Statistics";
- gate autorun (C1 to C3), with the daemon starting a first run or a continued run as the record says;
- plan shape (D1 to D3, and the new D4);
- doctrine (E1 to E5 revised, plus "What a stage lists as acceptance", review beside the probe, "Lanes and ladders" and the checkout rule for plan authors);
- integration-verify and knowledge-distill.

The plan file holds the worker rows, their lanes and the contract counts. This section does not repeat them.

#### What it leaves alone

The stage as the unit of worktree, gate and merge; who launches workers and how many run at once (plan 4); the contract writer's place in the stage and the freeze (plan 3); the pass cache, which stays and is consulted after the record (G10); the review gate's rule for which rounds count (plan 2); the adapters that do not name failed tests, which keep the default of `failed_only_argv` until plan 2; the confinement profile.

#### Depends on

- `PLAN-agy-support` merged and installed by the operator (O). The sibling plan changes the same doctrine files, signal text, plan schema and daemon core, so plan 1's briefs anchor by symbol and sentinel, and are read again against the tree after it merges.
- Nothing else. Sibling plans are ignored: the plan's former "Sibling plans" section and the sibling sentences of rule 1 in `common.md` are removed; the paragraph about `PLAN-agy-support` stays.

#### Problem and evidence

- Checks run again after every fix ("Why loom is slow", item 1): 18 of 20 standard stages had a failed gate run followed by another full one; 28% of the running plan's gate time executed checks that had already passed; integration-verify ran a median 6 gate jobs, 3.5 of them failing, about 14 minutes each; the kept-pass ledger kept nothing in 25 stages (`kept-pass-diagnosis.md`, `map-gate-reruns.md`, `measure-gate-reruns.md`).
- The tail waits on prose (item 2): in `agy-boundary` the workers finished at minute 95 and the first gate run started at minute 167; the gate named four failing contracts and printed none of their output; a verdict replaced the waiting session (`timeline-agy-boundary.md`).
- Disputes over setup cost a court: replacing a frozen file takes scratch copies, a trial, a filing, a judge session, a verdict wait and a re-freeze; every recorded faulty contract was wrong outside its assertions (`design-contracts-repair.md`).
- Plans are chains (item 3): 34 of 71 multi-stage plans on this installation were one chain, and 17 of 37 edges studied were forced by a shared file or symbol alone (`measure-plan-shape.md`, `measure-counterfactual-schedules.md`).
- Staffing follows habit (item 5): implementers in 20 stages were 54 sonnet, 6 opus, 4 haiku, 37 sol, 10 terra, 7 astra and 0 luna (`measure-stage-time.md`).

#### Stages

Source: the operator's decisions of 2026-12-20 (R).

| Stage | Runs | Owns |
| --- | --- | --- |
| `dispute-fast-path` | first level, side by side with the four below | A1 to A4 |
| `gate-evidence` | first level | B1, B2; how a report prints |
| `gate-results` (new on 2026-12-20) | first level | the gate rule, its deletions, its counters |
| `gate-autorun` | first level | C1 to C3; asking for gate jobs |
| `plan-shape` | first level | D1 to D4 |
| `doctrine` | after the five above | E1 to E5 and the new doctrine decisions |
| `integration-verify` | after `doctrine` | the plan's whole-codebase checks |
| `knowledge-distill` | last | the knowledge the plan's sessions recorded |

Depth 2, width 5: `loom run -p 5` runs the five code stages at once, and the default of 4 queues one. This cut needs no stage in front. If grounding shows that `gate-results` and `gate-autorun` must share a type merged first, the plan adds one first stage that pins that type and nothing else, and says so.

The seam between the gate stages:

- `gate-autorun` owns asking: the daemon's tick, the quiet predicate, the submission, the comparison that answers an unchanged tree, the three removed refusals.
- `gate-results` owns what a job executes: the record, the selection of a continued run, failed tests by name, the completion phases, the confirming run, the deletions, the counters.
- A job request keeps its shape: the job reads the record and decides.
- `gate-evidence` owns how a report prints. A held result reaches it as an outcome origin its code already prints (`RunOrigin::Kept` at the stage base). A rename of that variant is allowed only if every use is in one stage's files.

#### Settled decisions

- **A1. A contract dispute names its contracts itself.** `loom stage dispute-contract` expands its `--contract` set to every current contract held by each `--replacement` file, so `--contract` is optional when `--replacement` is given (pressure-test ruling, O). Reason: filings were refused for a missing contract id. Deletes: the refusal.
- **A2. One wait covers the filing and the verdict.** A dispute command inside a stage session is relayed after it exits, so it cannot wait for its own verdict. The session files, then runs `loom stage verdict <stage> --wait`; that one wait confirms the filing and returns the verdict. Reason: in the stage studied a stalled wait replaced the session; the separate `loom request status` step adds a wait the relay cannot satisfy. Deletes: the confirm-then-wait sequence in doctrine.
- **A3. A verdict never replaces a live session.** A verdict that re-queues the stage resumes the waiting session for every dispute kind, including when the verdict lets the daemon complete the stage itself; completing a stage retires the session it names even when the daemon does not track that session (pressure-test ruling, O). Reason: in the stage studied a verdict replaced the session that waited for it.
- **A4. An assertion-preserving replacement is judged on the fast slot.** A `dispute-contract` filing in which no replacement loses an assertion statement is judged in seconds on the fast slot, and the session keeps working. Reason: every recorded faulty contract was wrong outside its assertions. Deletes: the full court for setup faults.
- **B1. A failing contract prints why.** Its verdict carries a bounded excerpt of the failing run's output; where the adapter names failed tests, the excerpt is the output around them. Reason: the gate in the stage studied named four failing contracts and printed none of their output.
- **B2. A failed gate report lists recorded causes.** When a check or completion ends with failures, the report appends the knowledge entries from the mistakes category that match the failure excerpts, at most three. Reason: the cause of the failure studied was already recorded.
- **The gate rule (G1 to G10).** As written in "The gate rule" and built as "How plan 1 builds the rule" says, with its deletions and the counters of "Statistics". Reason: the first requirement. Deletes: the kept-pass ledger and its phases, the impact gate's vouching, `criteria_kept`.
- **C1. The gate starts when the tree goes quiet.** When the last writing worker of a standard stage has returned and no writer has been out for 90 seconds, the daemon submits the stage's gate job; the job is a first run or a continued run by the record. In integration-verify the daemon starts the first run when the stage's session starts (G7). A check the daemon started is not charged to the stage's failed-run budget until a session joins it or reads it (pressure-test ruling, O). Reason: the 72 minutes between the last worker and the first gate run in the stage studied.
- **C2. An unchanged tree is never checked twice.** `loom check` and `loom stage complete` first compare HEAD, the tree digest and a digest of the gate's inputs outside the tree; the target branch tip and the stage's memory journal are part of that comparison (pressure-test ruling, O). A match returns the recorded results and executes nothing (G6).
- **C3. Three refusals go.** The refusal of a second full check after a review round, the integration-verify refusal of a full check before a clean review round, and the integration-verify refusal while a reviewer is out. Reason: they only sequenced a model's checks, and the record now makes a second request cheap.
- **D1. `loom plan verify` prints the plan's shape.** One block: the number of implementation stages, the depth, the width of each level, the `loom run -p` value that runs the widest level at once, and for each dependency edge the files it shares. No check refuses a deeper plan.
- **D2. A worker row above the floor states why**, written `(why: <reason>)` after the tier. A Tier cell other than `haiku`, `codex terra`, `codex luna` or `agy helium` without a reason is a structural warning, so `--strict` fails it. After plan 1 merges, any plan with such a row needs the reason to pass `--strict`.
- **D3. The grouping warning goes.** `check_worker_granularity` (`plan/schema/structural_checks/worker_table.rs:41` at eb75f61ec), which warns when four or more worker rows each own one path, is deleted with its tests. Reason: it pushes plans toward fewer workers.
- **D4. A dependency that makes a plan deeper than two states its reason (new on 2026-12-20).** For every dependency of standard stage B on standard stage A, where A itself depends on a standard stage, B carries a reason for that edge. The reason sits in the stage's YAML under a new optional key, a map from the dependency's id to one sentence naming what B needs from A's finished work: behaviour its tests call, or output its text quotes (proposed key: `dependency_why`). A missing reason is a structural warning, so `--strict` fails it; the text names the edge and tells the author to state what B needs or to move the shared file or type into the first stage. The shape block prints the reason beside the edge. Measured cost: 34 of 71 multi-stage plans on this installation were one chain, and 17 of 37 edges studied were forced by a shared file or symbol alone.
- **E1. Plan shape.** Replaces the two banners of plan-writer Section 5 ("STAGES ARE EXPENSIVE", "AS FEW SUBAGENTS AS POSSIBLE") and the Stage Necessity Test: a skeleton stage, then stages side by side, depth two unless the prose names what a stage needs from another's finished work. It gains the D4 sentence, the checkout rule of "Ceilings, concurrent checks and the machine budget" (one checkout per stage; add a worker when pieces can share it, a stage when they would fight over it or past about six workers) and, (M), the skeleton stage's exception to the no-placeholder rule of the user-level template ("Glossary", "Skeleton stage").
- **E2. Workers.** One worker per independent piece, wherever "AS FEW SUBAGENTS AS POSSIBLE" stands today; no worker estimated above about 30 minutes.
- **E3. Lanes.** Becomes "Lanes and ladders": the four floor lanes, `codex luna` for mechanical work, the three ladders, `gpt-6.3-astra` reached when the lower GPT tiers fail or on request, native escalation on the own provider and its limit (fixes for review findings and later gate failures go to Claude; debugging never goes to Codex).
- **E4. The gate.** Every sentence that schedules `loom check` for the agent is replaced by the gate rule as an agent meets it: the daemon starts the gate; after a fix only what failed runs; a passed check is not run again in the stage; `--rerun` forces; integration-verify confirms once on its last tree.
- **E5. Disputes.** File the dispute, then run `loom stage verdict <stage-id> --wait 540`; it reports a refused filing with the command to rerun.
- **What a stage lists as acceptance (new doctrine decision).** The section of that name, with examples in several ecosystems; the cargo-only scoping examples are rewritten in terms that hold for any runner.
- **Review beside the probe (new doctrine decision).** The first review round starts beside the logic probe ("The stage pipeline").
- Wording that quotes the binary is taken from the worktree's own build, as the plan already rules.

#### What changed on 2026-12-20

- New stage `gate-results`, carrying the gate rule. The deletion of the kept-pass ledger and the vouching moved here from plan 2.
- `gate-autorun`: C1 submits the stage's gate job in place of "the full check"; C2 and C3 are unchanged; its workers are re-cut where a file moved to `gate-results`.
- `dispute-fast-path`: decisions unchanged; workers re-cut so that none is above about 30 minutes (`w5`, about 60, and `w2`, about 45, are split); the stage is not split.
- `plan-shape`: new decision D4.
- `doctrine`: E1 gains D4 and the checkout rule; E3 becomes "Lanes and ladders"; E4 is rewritten for the gate rule; two new decisions (stage acceptance, review beside the probe).
- The "Sibling plans" section and the sibling sentences of rule 1 in `common.md` are removed.
- The four pressure-test rulings stand (O): `--contract` is optional when `--replacement` is given; the daemon waits 90 seconds of quiet before it starts the gate and its own failed check is not charged to the stage's failed-run budget until a session joins or reads it; a recorded gate result also keys on the target branch tip and on the stage's memory journal; completing a stage retires the session it names even when the daemon does not track that session.

#### Decisions the operator must still make

None.

#### Ground first

Done for the written plan. Before it runs, re-read its briefs against the tree once `PLAN-agy-support` has merged: anchors by symbol and sentinel, the files each worker row owns, and the near-cap list.

#### Code map

The plan's briefs hold the authoritative file lists. Areas, read at 561e89f03 and checked again at eb75f61ec where noted; paths under `loom/src/` unless noted.

| Area | Files | Key symbols | Stage |
| --- | --- | --- | --- |
| Disputes and verdicts | `orchestrator/adjudication/`, `commands/stage/` dispute and verdict commands, `verify/integrity/lost.rs` | `lost_statements`, `apply_persist.rs` | `dispute-fast-path` |
| Report printing | `host_verify/{wait,wait_report}.rs` (394, 392 lines at eb75f61ec) | `RunOrigin` (`host_verify/mod.rs:256`) | `gate-evidence` |
| Gate job phases | `host_verify/{child_complete,child,kept,child_kept,store/kept}.rs`, `verify/completion/{mod,static_gates,complete_verification_v2}.rs` | `run_completion_acceptance`, `run_checks_with`, `run_v2_with`, `KeptPasses`, `VouchSlot` | `gate-results` |
| Vouching | `verify/impact_tests/reach/vouch.rs`, `testrun/adapters/cargo_test/{closed,evidence}.rs`, `testrun/mod.rs` | `selection_equivalent`, `selection_closed`, `passed_tests` | `gate-results` |
| Failed tests by name | `testrun/mod.rs` (`failed_tests` line 230, `select_command` 191, `single_test_command` 152 at eb75f61ec), `testrun/recognize.rs`, the six adapters that name failed tests | `located_invocations`, the new `failed_only_argv` | `gate-results` |
| Results file | `host_verify/` (a new module for the file; `mod.rs`, `child*.rs`, `store.rs` change) | the results type, the job classifier, the plan of checks | `gate-results` |
| Counters | `plan_stats/{gates,record}.rs`, `web/src/api/schema-gates.ts` and the three web files that change with it | `GateStats`, `criteria_kept` | `gate-results` |
| Submission and timing | `host_verify/{submit,digest}.rs`, `commands/verify_timing.rs` (372 lines), `orchestrator/core/` tick | `tree_digest`, the three refusals | `gate-autorun` |
| Plan shape | `plan_check/{checks,report}.rs`, `plan/schema/structural_checks/worker_table.rs` (261 lines), `plan/schema/types*.rs` | `dag_levels`, `check_worker_granularity`, `check_worker_table_ownership` | `plan-shape` |
| Doctrine | `skills/loom-plan-writer/**`, `skills/loom-orchestration/**`, `CLAUDE.md.template`, `orchestrator/signals/`, `loom-hooks/_subagent-preamble.txt` | sentinels and pinned literals | `doctrine` |

#### Files near the 400-line cap

At eb75f61ec: `verify/criteria/confine.rs` 400, `host_verify/child_kept.rs` 400 (deleted), `host_verify/wait.rs` 394, `host_verify/wait_report.rs` 392, `verify/completion/mod.rs` 392, `host_verify/freeze.rs` 398, `stage_service/contracts.rs` 398, `host_verify/runner.rs` 372, `commands/verify_timing.rs` 372. `skills/loom-plan-writer/SKILL.md` is near 400 lines of prose under the doctrine pins.

#### Proposed shape

As in "Stages": five code stages side by side at the first level, then `doctrine`, then `integration-verify`, then `knowledge-distill`. Depth two among implementation stages. Rules of the revision: every owned path is in exactly one worker row and in its stage's `files:`; no path is in two stages that run side by side; at most about six workers in a stage, else a stage beside it; no worker above about 30 minutes; every statement about the repository names the commit it was read at or is a condition; P6 outside acceptance commands; stage YAML is written only with the `loom-plan-writer` skill loaded. Plan 1's own stages keep the acceptance lists they were authored with, because the installed loom that runs them predates the gate rule.

#### Traps

- The sibling plan `PLAN-agy-support` touches the same doctrine files, signal text, plan schema and daemon core: briefs anchor by symbol and sentinel, never by line.
- The probe is snapshotted and restored; a stray write by the prober can change the tree under a running review or gate.
- `criteria_kept` is read by the web UI and two Rust test files outside `plan_stats/`; all change in one worker.
- `passed_tests` stays: the zero-test check still calls it.
- The integration-verify of plan 1 runs on the installed loom, which still has the old gate.
- Knowledge to read: `architecture/kept-pass-reuse.md` (rewritten to the new truth by plan 1's knowledge-distill with `replace-section`), `architecture/verification-v2-gates.md`, `mistakes/gate-pass-reuse-delivery.md`, `mistakes/completion-runtime.md`, `concerns/gate-pass-reuse-followups.md`, `mistakes/doctrine-and-acceptance.md`, `patterns/doctrine-cross-surface.md`.

#### Acceptance

Structural, on any installation:

- Every item of "Structural acceptance of the rule".
- The plan-writer doctrine teaches depth two unless the prose names what a stage needs from another's finished work (behaviour its tests call, or output its text quotes), and `loom plan verify` prints the depth; a fixture plan with an edge that makes it deeper than two and no `dependency_why` entry fails `--strict`, and passes with one.
- A fixture worker row above the floor with no `(why: ...)` fails `--strict`.
- No check job runs twice on one tree.
- No dispute filing is refused for a missing contract id.
- No verdict starts a fresh session while one waits.
- Integration-verify has its first full result before its first review round returns.
- Doctrine: `rg` finds no sentence that schedules `loom check` for the agent, no "Copy the repo's FULL canonical gate VERBATIM", and every test-scoping example in the plan-writer skill sits beside examples from at least two other ecosystems.
- Outside tests, the plan deletes more lines than it adds.

#### What remains before it runs

Plan 1 has not been dry-run or pressure-tested since the revision; both remain to do before it runs.

1. Commit the plan and its briefs: `loom run` refuses an uncommitted plan.
2. A dry run from a host shell on the revised plan: `loom plan verify --strict --dry-run`.
3. A second pressure round (`/pressure`) on the revised plan, with the validated findings folded in. The first round ran before the revision.
4. Once `PLAN-agy-support` has merged: re-read the briefs against the tree, and run step 2 again before `loom run`.

#### Not in this plan

`failed_tests` and `failed_only_argv` for the 17 adapters without them, holding contract tests that passed in a continued check job, the check ceiling and its settings, concurrent checks, `loom test`, per-file review coverage, the statistics export (plan 2). The contract writer beside the implementers and typed units (plan 3). Daemon-scheduled units, the worker ceiling and native escalation in code (plan 4). Deletion of doctrine and hooks orphaned by plans 1 to 4 (plan 5).

### 2. Verification core

#### What this plan changes

Plan 2 finishes what the gate rule of plan 1 starts, in six pieces:

- **Failed-test names in every adapter.** Each of the 17 adapters that lack them gains `failed_tests` (naming a run's failed tests) and `failed_only_argv` (narrowing the criterion's own command to those tests), so rule G4 reruns failed tests by name in every ecosystem loom recognises, not only in six.
- **Passed contract tests held in a continued check job.** Plan 1 holds acceptance criteria only; this plan extends the hold to the stage's contract tests (D2.8).
- **Concurrent unit checks under one ceiling.** A standard stage's check commands run at the same time, up to a ceiling of 4 check commands across the daemon, which the user can change; integration-verify's checks run one at a time.
- **`loom test -- <command>`.** A worker runs the tests it acts on through the daemon, in the stage worktree under the gate's confinement, and reads the same failure the gate would. The shell-token test guard is deleted.
- **Review coverage per file.** A review round over the files due counts toward the gate; one unscoped round stays.
- **A statistics export.** One command writes a numbers-only file the user may choose to send.

#### What it leaves alone

The gate rule and its record (plan 1); contracts, the freeze and disputes (plan 3), except the hold of contract tests that passed (D2.8); the plan schema, except the mark for a check that needs a shared service; who launches workers and the worker ceiling (plan 4); the confinement profile, umask included (see "Directions rejected"); the impact-selected tests as a completion check of their own.

#### Depends on

Merged and installed by the operator:

- `PLAN-agy-support`: native units run on Codex and agy; `loom test` must serve both (ground question 5).
- Plan 1: the record and the continued run (`gate-results`), the daemon's submission (`gate-autorun`), the counters, including the seconds a job waited for a slot, and the failure excerpt in `CriterionOutcome.summary` (`gate-evidence`). Plan 1's `doctrine` stage removes the check-timing prose this plan's doctrine builds on.

#### Problem and evidence

Evidence files are under `doc/evidence/execution-rebuild/`.

1. **Rule G4 helps six ecosystems in 23.** At 561e89f03, cargo-test, cargo-nextest, go-test, jest, pytest and vitest name failed tests; bun-test, ctest, dart-test, dotnet-test, flutter-test, gradle, maven, minitest, mix-test, mocha, node-test, pest, phpunit, rspec, sbt, swift-test and unittest do not (`map-runner-adapters.md`, section 2). For a project on any of the 17, a failed test-runner check reruns whole under plan 1, because the adapter has neither `failed_tests` nor `failed_only_argv`. Plan 1 does not narrow through `select_command` or `single_test_command`: those build a fresh command and lose the criterion's package, flags and configuration.
2. **Eight of the 17 have fixtures written from documented formats**, not captured runs: gradle, maven, sbt, rspec, phpunit, pest, swift-test, mix-test (`doc/loom/knowledge/concerns/verification-v2-followups.md`, "Nine Adapters Have Fixtures From Documented Formats, Not Captured Runs", which counts cargo-nextest as the ninth). Their parsers are unproven against real output.
3. **Criteria run one after another.** `verify/criteria/runner.rs::run_acceptance_with_config` is a plain loop. In `agy-boundary` per-criterion durations summed to 301 of 323 s (`design-verification.md` section 0). A standard stage lists 12 to 34 commands (`map-stage-acceptance.md`).
4. **Two host jobs for the whole daemon.** `host_verify/runner.rs::DEFAULT_SLOTS = 2` (line 29 at eb75f61ec); each stage has one current and one pending job, and a new request cancels the current one (`host_verify/submit.rs`; `map-gate-cache-contracts.md` Area 1). Integration-verify spends a median 51% of its 99 minutes waiting on gate runs. Nothing lets the user change the number.
5. **Only an unscoped review round counts**, and any code edit since the latest one forces another (`verify/review/store_scope.rs::counts_for_gate`, `gate.rs::covers_review`; `map-disputes-review-merge-plan.md` Area 5). `agy-boundary` ran rounds 3 and 4 with nothing to find (`timeline-agy-boundary.md` section 1). Each `ReviewRound` already records `files`, path to content hash, and a scoped round records `scope` (`verify/review/store.rs`).
6. **Later review rounds are nearly as severe as the first.** Sample: 312 findings from 87 stage-review sessions on one installation, rounds inferred from the order of reviewer files; integration-verify reviews are not in it. The 115 findings of rounds 2 to 7 were 37% non-minor, against 42% of the 197 of round 1; 19 of 106 findings of rounds 2 and later, about 18%, sit in a file that already had a round-1 finding (`measure-review-findings.md` (c), (d)). Narrower re-review must keep seams covered.
7. **Workers test in the session sandbox, which reads failures differently.** In `agy-boundary` a worker saw the six failing contracts at minute 57 as "/ is owned by another user"; the gate reported them at minute 172 as directory-mode refusals (`timeline-agy-boundary.md` section 2). Six workers made about 55 shell calls of 60 s or more waiting on one build-output lock (section 3). Two recorded mistakes say a session-sandbox failure is no evidence about the host job (`mistakes/test-sweep-and-fixture-discipline.md`, `mistakes/review-integration-verification.md`).
8. **Worker test runs are policed by program name.** `hooks/guard/verify/matchers/mod.rs::VERIFY_PROGRAMS` lists 35 runners, `hooks/guard/registry/interest.rs` prefilters on it, and the guard is registered as `hook run subagent-verify-guard` in `fs/permissions/hooks/config.rs` and `fs/permissions/codex_hooks.rs`. `hooks/guard/verify/**` holds 1,346 lines at eb75f61ec, tests included (571 production lines at e15c51f46).
9. **No evidence beyond one installation.** Every figure in this file comes from one machine, most of it loom building loom. 18 of 26 integration-verify stages carry no gate record.

#### Settled decisions

Source: the operator's decisions of 2026-12-20 (R unless marked). Renumbered on 2026-12-20; the former D2.1 (results keyed on a check's input set) and D2.2 (a cache key that moves with the content) are dropped, see "Directions rejected".

- **D2.1 Review coverage per file.**
  - A changed file is covered at its current hash when a well-formed round recorded that hash for it and was unscoped or listed the file in `scope`. A file is due when it is changed and not covered.
  - The gate needs every due file covered and at least one well-formed unscoped round on the stage. Unprotected prose (`prose.rs`) and an intact frozen replacement (`frozen_cover.rs`) are never due.
  - Reason: problem 5; the hashes are already recorded, so this adds no store. The unscoped round stays for problem 6.
  - Deletes: `counts_for_gate`, the fingerprint-equality rule of `covers_review` and the "scoped rounds do not count" text of `gate.rs::no_gate_round`.
- **D2.2 `loom test -- <command>`.**
  - A new top-level command relays one command to the daemon under a new relay kind beside `RequestKind::Check` (`relay/kind.rs:12`). The daemon runs it as a host job of a new `JobKind` in the caller's stage worktree, with the gate's confinement, stage cache and environment, and the command prints its output and exit code.
  - It takes a check-command slot like any check command, and never supersedes, joins or waits behind a gate job. Its result is no gate record.
  - Reason: problem 7; the worker and the gate then read the same failure.
  - Deletes: `hooks/guard/verify/**`, its `interest.rs` entry and both hook registrations.
- **D2.3 Concurrent unit checks (O for the split, R for the rest).**
  - A standard stage's check commands are unit checks: the criteria of one job run at the same time, and jobs of different stages run at the same time, up to the check ceiling.
  - Integration-verify's check commands are integration checks: they run one at a time. (M) An integration check takes every slot of the daemon while it runs, so no other check command runs beside it.
  - A standard-stage check that needs a shared service (a database, a port, a device) is marked in the plan ((M), proposed: `exclusive: true` on the criterion) and runs alone: it waits for every slot and holds them.
  - No grouping by build lock: two commands that share a lock wait on it by themselves.
  - Reason: problems 3 and 4. Deletes: `DEFAULT_SLOTS`. The rule of one current job per stage is not changed by this plan; what a new request does to a running job is what plan 1's `gate-autorun` leaves (ground question 1).
- **D2.4 The check ceiling (O).** 4 check commands at once across the daemon, a fixed default the user changes in loom's configuration, the TUI and the web UI. Each setting shows the seconds jobs waited for a slot in recent runs, from plan 1's counter. Reason: principle P7; cores are only part of what bounds a machine.
- **D2.5 Failed-test names in the 17 adapters (R).** Each of bun-test, ctest, dart-test, dotnet-test, flutter-test, gradle, maven, minitest, mix-test, mocha, node-test, pest, phpunit, rspec, sbt, swift-test and unittest implements `failed_tests` and `failed_only_argv`, with G4's fallbacks: a run whose output names no test returns `None` from `failed_tests`, an adapter with no narrowing rule returns `None` from `failed_only_argv`, and the gate reruns the whole command in either case. `failed_only_argv` narrows the criterion's own argv and keeps its package, flags and configuration; a test name filter is anchored and escaped for its runner (see Traps). Each adapter is an independent unit for a floor lane. Where the runner is installed, its fixture is a captured run; gradle, maven, sbt, rspec, phpunit, pest, swift-test and mix-test keep fixtures from documented formats and stay marked unproven until a real run is recorded. Reason: problem 1.
- **D2.6 The statistics export (R).** One command writes a numbers-only file from the statistics loom already keeps. loom has no upload code; the user sends the file if they choose. Names of plans and stages, paths, commands and prompts never leave the machine. The field list is the operator's open decision below. Reason: problem 9; it is the only route to evidence beyond one installation.
- **D2.7 The pass cache, if it no longer answers anything (M).** Ground question 2 decides. If, after plan 1, the record answers every request the pass cache answers inside a stage attempt, and no job outside one needs the cache, this plan deletes `verify/criteria/cache*.rs` with `--no-cache` and its tests. If not, the cache stays and the plan states what it still answers.
- **D2.8 Contract tests that passed are held in a continued check job (M, settled by the authors; it is no operator decision).** Plan 1 holds acceptance criteria only, and the stage's contract tests execute in every job that runs the gate, because in plan 1 the code that runs contracts (`verify/contracts`) is owned by `gate-evidence`. A continued check job holds a contract test that passed on the recorded tree, with its contract digest and execution identity unchanged, and executes the contract tests that failed or have no result. Completion and `--contracts` still execute every contract test on the committed tree, as the freeze requires. The result goes where plan 1's results file keeps acceptance results, or in a sibling record under the same lock; ground question 1 decides which. Reason: a contract test is a check like any other, and a one-line fix should not run the passed ones again. Deletes: nothing.

#### Decisions the operator must still make

- **The field list of the statistics export.** Before the plan is written. A draft for the operator to edit ((M)), drawn only from what `plan_stats` keeps: loom version; per plan, the number of stages by type and the wall time; per stage, the phase durations, gate jobs by kind, checks executed, held and returned from the record, seconds executing checks that held a pass, failed tests rerun by name against criteria rerun whole, seconds waited for a slot, review rounds, workers by lane and tier; per run, the three ceilings in force. Questions inside the decision: whether the operating system family and the languages detected may be included (they are not numbers), and whether stage types alone may stand for stage names.

#### Ground first

1. **What did plan 1 merge?**
   - Look: the record's module and its store under the work directory, `host_verify/submit_quiet.rs`, the gate-autorun tick under `orchestrator/core/`, the counters in `plan_stats/`, and the gate sections of `PLAN-tail-and-shape.md`.
   - Also look: what a new request does to a running job of the same stage once `gate-autorun` has merged; the results file's type and how `verify/contracts` runs a stage's contract tests after `gate-evidence` has merged.
   - Decides: where concurrent checks plug into the job, which plan-1 contracts this plan touches, what a new request does to a running job, and where D2.8 keeps the result of a held contract test.
2. **Does the pass cache still answer anything the record does not?**
   - Look: the callers of the cache lookup and store (`verify/criteria/runner.rs:202-226` at 561e89f03), jobs that run outside a stage attempt (`loom check` outside a stage, the dry run's checkout under `commands/plan/verify/dry_run*`), `verify/contracts/completion.rs::judge_cached`, and the cached passed-test names.
   - Decides: D2.7, deletion of `verify/criteria/cache*.rs` or a statement of what it still answers.
3. **What holds concurrent criteria back?**
   - Look: `verify/criteria/runner.rs` and `confine.rs` (400 lines at eb75f61ec) for per-criterion log paths, temporary directories and confinement set-up that two criteria of one job would share; `host_verify/runner.rs::start_queued` (line 198) and `host_verify/submit.rs` for how a job holds a slot.
   - Decides: the concurrency stage's file list and the extraction from `confine.rs` that must come first.
4. **What is a check command's slot?**
   - Look: how a gate job, a freeze and a `loom test` job each occupy `HostJobRunner` today, and whether a gate job's concurrency can be counted per command.
   - Decides: whether the ceiling counts commands (the operator's decision) by a semaphore shared across jobs, and how an exclusive check takes every slot without starving.
5. **Can a native unit run `loom test`?**
   - Look: `native_worker/boundary/**` and `relay/emit*`, for the inbox path and the `LOOM_*` variables a Codex or agy unit sees.
   - Decides: whether the relay is direct or goes through the supervisor.
6. **What replaces the review park rule**, now that `verify/review/churn.rs::MAX_COUNTED_REVIEW_ROUNDS` (4 at eb75f61ec) counts only unscoped rounds?
   - Look: its callers `orchestrator/core/loop_recovery/no_progress.rs`, `monitor/review_churn_watch.rs`, `monitor/completion_blockers.rs`.
   - Decides: a round count that scoped rounds cannot evade.
7. **How does each of the 17 runners print a failure?**
   - Look: each adapter file and its fixtures under `loom/src/testrun/fixtures/<adapter>/` with `PROVENANCE.md`; the parsers of the six that name failed tests (for example `pytest.rs:157`, `go_test.rs:158` at 561e89f03); `testrun/failed_tests.rs`, whose fixture list (lines 6-16 at 561e89f03) names the adapters under test.
   - Decides: per adapter, whether names come from the console output or need a report-format option the selection command does not pass (then it stays `None`); who owns the shared fixture list in `failed_tests.rs`.
8. **Where do settings live?**
   - Look: `loom/src/user_config/keys.rs` (`KeySpec`) and its siblings, the TUI's settings surface under `commands/status/ui/tui/`, the web UI's settings under `web/src/`.
   - Decides: the settings unit's files; plan 4 reuses the same surfaces for the worker ceiling.
9. **What do the statistics hold, and where does a name hide?**
   - Look: `plan_stats/record.rs` (`GateStats` line 110 at eb75f61ec), the per-plan files under the user's loom statistics directory, and every string field.
   - Decides: the export's reader and the scrubber that refuses any string field.
10. **What did the earlier plans move?**
    - Look: `wc -l` and `loom map --outline` on every file of the code map; `rg -n 'DEFAULT_SLOTS|counts_for_gate|VERIFY_PROGRAMS|fn failed_tests' loom/src`.
    - Decides: the territories, the near-cap list and the extractions that come first.

#### Code map

Read at e15c51f46 and 561e89f03; rows marked * checked again at eb75f61ec. Plan 1 changes the host-job rows. Paths under `loom/src/` unless noted.

| Area | Files | Key symbols | Tests that pin it |
| --- | --- | --- | --- |
| Runner adapters * | `testrun/mod.rs`, `testrun/adapters/<adapter>.rs` (one file each; `cargo_test/` and others have submodules), `testrun/failed_tests.rs`, `testrun/registry.rs`, `testrun/recognize.rs`, `testrun/fixtures/<adapter>/` | `TestRunnerAdapter`, `failed_tests`, `failed_only_argv` (plan 1), `select_command`, `single_test_command`, `SelectionNames`, `registry::recognize`, `located_invocations` | `testrun/failed_tests.rs` (unit tests over fixtures), the tests beside each adapter |
| Contract run (D2.8) | `verify/contracts/{completion,store}.rs` and the job path that calls them | `judge_cached`, the contract digest | `verify/contracts` tests, `loom/tests/` contract files |
| Criteria loop * | `verify/criteria/{runner,confine}.rs` | `run_acceptance_with_config` (`runner.rs:27`), `run_with_cache` | `verify/criteria/tests/*`, `loom/tests/criteria_authoring_contracts.rs` |
| Pass cache * | `verify/criteria/{cache,cache_fingerprint,cache_manifest,cache_git_state,cache_contract,runner_digests}.rs` | `ExecutionIdentity` (`cache_fingerprint.rs:30`), `hash_git_state`, lookup and store | `verify/criteria/tests/cache_*`, `loom/tests/gate_dedup_contracts.rs` |
| Host jobs * | `host_verify/{mod,submit,pending,runner,store/slots,child}.rs`, `orchestrator/core/{host_jobs,inbox_drain/check}.rs` | `JobKind`, `Submission`, `HostJobRunner::start_queued`, `DEFAULT_SLOTS` | `host_verify/tests_submit*`, `tests_runner*`, `loom/tests/host_verification_contracts.rs` |
| Relay and CLI * | `relay/kind.rs`, `cli/types.rs`, `commands/verify_relay.rs` | `RequestKind` (`kind.rs:12`), `Commands::Check` | `relay/kind_hook_parity_tests.rs`, `relay/tests_matrix.rs` |
| Test guard * | `hooks/guard/verify/**`, `hooks/guard/registry/interest.rs`, `fs/permissions/{codex_hooks.rs,hooks/config.rs}` | `VERIFY_PROGRAMS`, `subagent_verify::check` | `matchers/tests.rs`, `subagent_verify/tests.rs` |
| Review gate * | `verify/review/{gate,store,store_scope,fingerprint,churn,prose,frozen_cover,base_move}.rs`, `commands/hook/review_{start,harvest}.rs`, `commands/stage/review_status.rs` | `ReviewRound`, `covers_review` (`gate.rs:228`), `counts_for_gate` (`store_scope.rs:16`), `ReviewChurn`, `MAX_COUNTED_REVIEW_ROUNDS` | `gate_tests.rs`, `gate_scoped_contract_tests.rs`, `gate_freshness_tests.rs`, `review_harvest_*_tests.rs` |
| Statistics * | `plan_stats/{gates,record}.rs`, `web/src/api/schema-gates.ts` (repository root) | `GateStats`, plan 1's counters | `plan_stats/gates_contract_tests.rs`, `web/src/components/plan-overview/gate-time.contract.test.tsx` |
| Settings * | `user_config/{keys,mod,write,render}.rs`, TUI and web settings surfaces (ground question 8) | `KeySpec`, `UserConfig` | `user_config/contract_tests.rs`, `docs_contract_tests.rs` |
| Plan schema (the exclusive mark) | `plan/schema/types*.rs`, `plan/schema/validation/`, `validation_suite.rs` | `StageDefinition`, the criterion type | `plan/schema/tests/*` |

#### Files near the 400-line cap

Production files this plan touches, at eb75f61ec:

- 400: `verify/criteria/confine.rs`
- 394: `host_verify/wait.rs`, `testrun/adapters/go_test.rs`
- 392: `host_verify/wait_report.rs`, `verify/completion/mod.rs`
- 389: `cli/types_stage.rs`
- 383: `commands/hook/review_harvest.rs`
- 380: `verify/review/store.rs`
- 375: `testrun/adapters/{vitest,cargo_test}.rs`
- 374: `host_verify/child.rs`
- 372: `host_verify/runner.rs`, `commands/verify_timing.rs`
- 355 to 328, where an added parser can cross the cap: `testrun/adapters/bun_test.rs` 355, `rspec.rs` 328. A new parser goes in a submodule beside the adapter, as `cargo_test/evidence.rs` does.

#### Proposed shape

Depth three among implementation stages, then integration-verify and knowledge-distill.

1. `verification-skeleton`, alone at the first level with the adapter stages beside it. It pins and merges: the `JobKind` and `RequestKind` variants for `loom test` with the clap entry and the inbox-drain match arm; the per-file coverage function in `verify/review` (proposed: `fn due_files(rounds: &[ReviewRound], current: &ChangeFingerprint) -> Vec<String>`); the check-ceiling configuration key and the slot type the runner and host jobs share; the criterion's exclusive mark in the plan schema; the export command's entry; module lines. No behaviour beyond types, registrations and stubs that compile; each stub fails loudly when called and names the stage that replaces it, and the plan's integration-verify lists a check that none remains ("Glossary", "Skeleton stage").
2. Three adapter stages at the first level, depending on nothing, one unit per adapter on a floor lane:
   - `adapters-scripted`: bun-test, mocha, node-test, minitest, rspec, unittest;
   - `adapters-jvm-php-dotnet`: gradle, maven, sbt, phpunit, pest, dotnet-test;
   - `adapters-native-mobile`: ctest, dart-test, flutter-test, swift-test, mix-test.

   Each unit owns its adapter file, a new parser submodule where the file is near the cap, and its fixture directory. The shared fixture list in `testrun/failed_tests.rs` is owned by one unit of one stage, which ground question 7 names; the other units add their tests beside their adapter.
3. After the skeleton, side by side:
   - `review-coverage`: `verify/review/**`, `commands/hook/review_*`, `commands/stage/review_status.rs`; D2.1.
   - `worker-tests`: `commands/test.rs` (new), `relay/`, `orchestrator/core/inbox_drain/test.rs` (new), `host_verify/{submit,pending,store/slots}*` and a new child module for the test job, `hooks/guard/verify/**`, `hooks/guard/registry/interest.rs`, the two hook registrations; D2.2.
   - `check-concurrency`: `verify/criteria/runner.rs` with any module extracted from `confine.rs`, `host_verify/runner.rs`, and `verify/criteria/cache*.rs` if D2.7 deletes them; D2.3. It also owns the contract-run code under `verify/contracts` for D2.8, because it already changes what a check job executes.
   - `check-settings`: the configuration key, the TUI and web settings for the check ceiling with the waiting figure; D2.4.
   - `stats-export`: the export command and its reader over `plan_stats/`; D2.6.
4. `doctrine` after all of them, owning every text surface: the preamble's "Run the tests for the code YOU wrote" block becomes `loom test`; the review-round sentences; the plan-writer's guidance on marking a check that needs a shared service; any text naming two host jobs.

The `doctrine` stage comes after every stage above, so the plan is three levels deep: `doctrine` carries a reason for each of its edges (plan 1, decision D4): what it needs from that stage's finished work, behaviour its tests call or output its text quotes.

Width: five after the skeleton, plus three adapter stages at the first level. Stages beyond the stages-at-once ceiling wait their turn; the plan states the `loom run -p` it expects.

Lanes:

- Adapter parsers: `codex terra` or `haiku`.
- Deletions with their tests: `haiku` or `codex terra`.
- CLI, relay and drain wiring: `codex terra`.
- Settings surfaces: `codex terra`; a layout-only change in the web settings: `codex luna`.
- Review coverage: `sonnet (why: the rule decides what unreviewed code can merge)`.
- Concurrency and slots: `opus (why: concurrent criteria share a checkout, logs and slots across jobs of several stages)`.
- Export and its scrubber: `sonnet (why: a leak sends private names off the machine)`.
- Doctrine: `haiku` with sentinels.

#### Traps

- Read `architecture/verification-v2-gates.md` (impact tests, host jobs, review gate), `architecture/execution-containment.md`, `architecture/stage-build-cache.md`, `mistakes/completion-runtime.md`, `mistakes/test-sweep-and-fixture-discipline.md`, `mistakes/review-final-wave.md`, `mistakes/review-integration-verification.md`, `concerns/verification-v2-followups.md` (the adapter fixture provenance and parser gaps), `concerns/gate-pass-reuse-followups.md` and `mistakes/briefs-and-bug-reports.md`.
- A test name filter means different things per runner: a substring matched as OR in Rust's libtest, a regular expression in Go's `-run` and Node's `--test-name-pattern`, an exact node id in pytest. Each adapter's selection must anchor and escape the names it is given; a name holding regular-expression characters must select only itself.
- Commands that share a build-output lock serialise on it whatever the runner does: Rust's target directory, Gradle's caches. Six workers calling `loom test` are six check commands on that lock. Compare the wait with the in-session run (`design-verification.md` section 4).
- Concurrent criteria raise flakiness: two criteria that write the same temporary path, log or port. Per-criterion directories, and the exclusive mark for the rest.
- An exclusive check waits for every slot: it must not starve behind a stream of unit checks.
- A per-file round can miss a defect on a seam between files (problem 6); D2.1 keeps one unscoped round.
- A fixture written from documentation is no proof: keep each such adapter marked unproven until a captured run replaces it.
- An export field that is a string can carry a name; the scrubber refuses string fields outright, and a test seeds plan, stage, path and command sentinels and asserts none appears.

#### Acceptance

Structural, on any installation:

- `rg -n 'VERIFY_PROGRAMS|DEFAULT_SLOTS|counts_for_gate' loom/src` prints nothing; if D2.7 deletes the cache, `rg -n 'hash_git_state|cache_manifest' loom/src` prints nothing.
- Each of the 17 adapters has a test that reads a fixture of a failing run and returns the failed test names, one that returns `None` for output that names no test, and one that narrows a fixture command to named tests with `failed_only_argv`, keeping its other arguments; the eight from documented formats are marked unproven in their `PROVENANCE.md`.
- A contract over a stage fixture whose runner is one of the 17 (not Rust, not one of the six): a failed test-runner criterion is followed by a continued run that executes the failed tests by name.
- A contract over a stage fixture with a contract test: the first check job passes it; after an edit the continued job reports it held and a marker file the test appends to shows one line; a changed contract definition executes it; completion on the committed tree executes it.
- A runner test shows two standard-stage criteria overlapping in time, two integration-verify criteria never overlapping and no other check command running beside either, an exclusive criterion running alone, and never more check commands at once than the configured ceiling.
- The check ceiling is set in configuration, the TUI and the web UI, each with a contract test, and each shows the waiting figure.
- A contract runs `loom test -- <failing command>` in a stage fixture and gets the output and exit code the gate job records for a criterion with that command.
- A contract records an unscoped round, edits one file and records a round scoped to it: no file is due and the review gate passes. With no edit, nothing is due.
- The export of a fixture run contains numbers only, and none of the seeded sentinel strings.
- No stub of the skeleton stage remains: a search for the marker its stubs share prints nothing.
- `cargo test --manifest-path loom/Cargo.toml --test maintainability` passes: no production file over 400 lines.
- Outside tests, the plan deletes more lines than it adds.

#### Not in this plan

Results keyed on a check's input set, and a cache key that moves between worktrees: dropped on 2026-12-20 (see "Directions rejected"). The ledger and vouching deletion (plan 1). The contract writer beside the implementers (plan 3). Failure attribution labels and the assertion-level freeze are in no plan of this program: they belonged to the plan-time branch that was dropped on 2026-12-20. Running checks as units finish, review dispatched per unit, and the worker ceiling (plan 4). Pinning the runner's umask (not pursued; see "Directions rejected"). Recorded mistakes as checks (plan 5).

### 3. Compiled plans

#### What this plan changes

The plan becomes data that code checks, and the contract writer stops making the implementers wait.

- **The contract writer starts with the stage (built first).** It runs beside the implementers, in the same worktree. A commit guard refuses implementer writes to contract and harness paths until the freeze. The serial handover before the stage session goes. A build failure stays an accepted red outcome only for a stage whose contracts had a base to build in.
- **Typed units.** Each standard stage carries typed units in YAML: id, owned paths, brief, what the unit waits for, lane facts, a mark for mechanical work and an optional `check`. The prose worker table goes.
- **Claims resolve.** `loom plan verify` resolves every path and symbol the plan and its briefs name; a changed symbol used in a file no unit owns is a warning, which `--strict` fails.
- **Claims are checked again at stage start (recommended; open decision).** When a stage starts, code checks every unit's claims against the tree that stage sees, and holds a unit whose claims do not resolve for the stage session to repair.
- **Regenerated paths.** A plan declares regenerated paths with their command. Stages do not own them; a merge that conflicts only on them regenerates them.
- **One implementation stage, no integration-verify.** Such a plan's single stage carries the full-suite command; its first run starts as rule G2 says, and it takes from G7 the confirming run at completion.

The skeleton and the contract tests stay in the run (O). The branch this file once offered, writing them at plan time, is dropped whole: no `skeleton:` key, no plan-time contract entries, no stage that deletes the contract phase or pins contract files, no plan-time skeleton build, and no new integrity event for pinned contracts. The freeze, its hashes and contract disputes stay, with plan 1's fast repair path. The deletion of about 11,400 lines that branch promised does not happen.

#### What it leaves alone

Who launches workers and picks their lane at run time (plan 4); the gate rule (plan 1); concurrent checks, `loom test` and per-file review (plan 2); the gate's timing and the dispute waits (plan 1); the stage as the unit of worktree, gate and merge; the freeze and disputes, except where the contract writer's start moves.

#### Depends on

Each merged and installed before authoring, because `loom plan verify` on this plan's text runs the installed binary.

- `PLAN-agy-support`: the lane vocabulary includes `agy helium` and `Implementer::Agy` exists.
- Plan 1: its `plan-shape` stage prints depth, width and each edge's shared files, enforces `(why: ...)` on worker rows and reasons on deep edges (D4). This plan replaces those rows with units and reuses that printer. Its `dispute-fast-path` stage provides the fast slot for assertion-preserving replacements. Its `gate-autorun` stage starts a stage's first run when the last writing worker has returned (G2); the single stage of a one-stage plan takes that, and from G7 the confirming run at completion (D3.6).
- Plan 2: the gate's concurrency and the check ceiling, which a single-stage plan's full suite runs under, and `loom test`, which a unit's `check` runs through.

#### Problem and evidence

1. **The contract session makes the implementers wait.** It runs before the implementer, is `opus`/`high` by default, and took a median 8 of a standard stage's 57 minutes on this installation; in `agy-boundary` the contract phase took 32 minutes (`measure-stage-time.md`, `design-contracts-repair.md` section 1). The handover is `ContractPhaseFinished` (`orchestrator/core/event_handler/contract_phase.rs`): the writer freezes, idles, is taken down, and only then is the implementer spawned.
2. **Contracts freeze on a build failure.** `RED_OUTCOMES` (`verify/contracts/mod.rs:60` at eb75f61ec) accepts `build_failed`, and 16 of 19 `agy-boundary` contracts froze that way (`contracts-freeze-diagnosis.md` sections 1-2). A frozen test's setup first runs against real code at the gate; every recorded faulty contract was wrong outside its assertions.
3. **Plan defects are mostly checkable facts.** Sample: the planning omissions log of one installation, 4,429 lines read, counts approximate because entries are mostly flat bullets. Of roughly 665 entries classified (the total stated in `design-planning.md` section 3), about 150 are wrong claims about code, 120 unowned callers, tests or literals, 110 gates that cannot fail and 70 promises with no proof (`omissions-log-classes.md` section C). Fixes to them moved ownership about 45 times and never merged a stage (section B).
4. **The worker table is prose.** `check_worker_table_ownership` and `worker_claims` (`plan/schema/structural_checks/worker_table.rs`) parse it only for warnings; 91 of the 301 standard stages in the plan files on disk carry no worker rows (`measure-plan-shape.md`, its 110-plan raw output).
5. **`loom plan verify` checks paths only for criteria and brief inputs.** `warn_repo_paths` (`plan/schema/validation/preflight_commands.rs:95`) checks criterion tool configs and prefixes; `extract_brief_paths` (`structural_checks.rs:43`) feeds plan-input discovery (`plan/inputs.rs::collect_inputs`). No symbol is resolved.
6. **The source graph cannot carry an ownership gate.** `loom map --impact` on a real file returned nothing; 322,048 of 523,923 edges were unresolved and 43% of bytes had symbol coverage (`design-planning.md`, verdict A); typed receivers, Kotlin and Swift are outside it (`concerns/source-graph-known-gaps.md`).
7. **Shared generated and registry files force order.** Of 37 edges in six plans, 8 are forced only by a registry, ledger, generated or documentation path (`measure-counterfactual-schedules.md`, Aggregate). The hottest overlap paths on this installation are a size-ledger file (22 edges), the CLI dispatch file, a web schema file (7 each) and the built web bundle (5) (`measure-plan-shape.md`). `check_overlapping_files_without_dependency` (`structural_checks.rs:102`) compares literal glob prefixes and knows no generated path.
8. **Only the knowledge index is regenerated at merge**: `merge_tree_resolving_index` (`git/merge/index_conflict.rs:35`), called from `merge_stage` and `resolver_spawn.rs`. It runs in process over blobs, with no checkout and no command.
9. **Every standard stage must reach an integration-verify stage**: `check_verify` (`plan/schema/validation/v2_lints/bookends.rs:81`) is an error in version 2. 39 of the 110 plans in the raw output of `measure-plan-shape.md` have one implementation stage (`design-verification.md` counts 39 of 109; two counts, see "Evidence and its limits"); integration-verify runs a median 99 minutes over six runs.
10. **A wave of workers that changed signatures whose callers others owned is a recorded mistake** (`mistakes/plan-authoring.md`, "A parallel wave changed signatures whose callers other workers owned"); about 25 same-wave compile-order entries exist (`omissions-log-classes.md` section A).
11. **Plan-time work was tried and was worse (O).** The operator's account: more work used to be done at the planning stage, the result was worse, and at stage time the agent has more information. Claims written at plan time drift by the time a later stage starts, because earlier stages change the tree it starts from.

#### Settled decisions

Source: the operator's decisions of 2026-12-20; (O) and (R) as marked, (M) for consequences.

- **D3.1 Units are YAML.** Each standard stage lists `units`. A standard stage has at least one unit; a stage with one unit runs as one session.
  - `check` is optional ((M)): the command or commands that prove the unit, run through `loom test` once plan 2 has merged. Plan 4's escalation reads it. A unit without it is judged by its report and the stage's gate.
  - Reason: code can read and check a field (problem 4), and plan 4 launches from it.
  - Deletes: the worker table, `worker_table.rs` (261 lines at eb75f61ec) and `worker_table_tests.rs` (234), and plan 1's Tier-cell parsing, which becomes a field check.

  ```yaml
  units:
    - id: w2-store                        # ^[a-z0-9][a-z0-9-]*$, unique in the plan
      owns: [src/store/load.py, tests/store/test_load.py]   # globs, relative to working_dir
      creates: [StoreLoad]                # symbols the unit adds; resolve against its owns
      changes: [load_store]               # existing symbols whose signature or meaning changes
      brief: doc/plans/briefs/<slug>/w2-store.md
      after: [w1-types]                   # unit ids in this stage; cross-stage order stays dependencies
      lane: haiku                         # haiku | sonnet | opus | codex luna | codex terra | codex sol | codex astra | agy helium | agy neon | agy carbon
      facts:
        settled: true                     # the brief fixes files, signatures, check command
        mechanical: false                 # scaffolding, very small tests, boilerplate, minor UI layout
        risk: none                        # none | cross-module | concurrency | security | open-design
      check: ["pytest tests/store/test_load.py"]   # optional: commands that prove the unit, run through loom test
      why: ""                             # required, non-empty, when lane is above the floor
  ```

- **D3.2 Lane facts bind the lane.** A floor lane needs nothing. A lane above the floor needs `why` and either `settled: false` or a risk other than `none`; otherwise verify warns, so `--strict` fails. `codex luna` needs `mechanical: true` (O: luna takes mechanical work only). `codex astra` as a starting lane needs a `why` that names the explicit request (O: astra is never a starting tier otherwise); verify checks that `why` is present, and the review of the plan before a run reads what it says. Reason: plans default to sonnet and opus despite guidance; the facts are what plan 4's ladder reads.
- **D3.3 Claims resolve.** Verify fails a plan when:
  - a path named in the plan or a brief neither exists at the base nor matches a unit's `owns`;
  - a `changes` symbol has no whole-word hit at the base;
  - a `creates` symbol already exists outside the unit's `owns`.

  Reason: problem 3, its largest class. Paths reuse `extract_brief_paths`; a unit's `brief` must exist and be a plan input (`plan/inputs.rs`).
- **D3.4 Consumers are owned, checked lexically, as a warning (R).** For each `changes` symbol, every tracked file holding its last name segment as a whole word is owned by some unit or listed in the stage's `waive: [{path, reason}]`. A miss is a warning, which `--strict` fails.
  - Reason: lexical, never the graph (problem 6). It over-matches but misses fewer consumers, in any language; tests and other packages count. The scan matches a common name in a comment, so an error would block a plain verify on that.
  - Deletes: the doctrine's foundation-worker and seams-worker rules, whose only job was this check.
- **D3.5 Regenerated paths.** Shape of the plan-level entry, with an example from a web bundle; a generated client from an API schema or a lockfile regenerated by its package manager are the same case:

  ```yaml
  loom:
    regenerated:
      - paths: [web/dist/**]        # globs from the repository root; no stage lists them in files: or owns:
        command: bun run build      # idempotent; writes only inside paths
        working_dir: web
  ```

  - Stages do not own these paths. The overlap check and plan 1's shape block ignore them, so they force no edge.
  - A merge whose conflicts all fall under regenerated paths runs each matching command in a checkout of the merged tree, under the stage's confinement and timeout, checks that only declared paths changed, and merges with no resolver. Any failure returns the original conflict and the resolver starts as today.
  - Precedent for the decision point: `merge_tree_resolving_index`. It is no precedent for running a command (problem 8): the checkout, confinement and lock order are new. The knowledge index stays the in-process case.
  - Deletes: per-stage rebuild-and-commit criteria for generated output, and the edges they force (problem 7).
- **D3.6 One implementation stage, no integration-verify.**
  - `check_verify` accepts a plan whose single standard stage lists a full-suite acceptance command (the rule `v2_lints/contracts.rs` applies to integration-verify today) and carries the plan's `code_review.dimensions`.
  - `validation_suite.rs` stops warning on that stage's full-suite command.
  - (M) The stage's first run starts as rule G2 says, when its last writing worker has returned; continued runs follow G3 and G4. From rule G7 it takes the confirming run at completion, one run of every check on the final tree, for the full-suite command.
  - Deletes one stage session and its review rounds per such plan. Knowledge-distill stays.
- **D3.7 No compatibility.** A version 2 plan without `units` fails verify; no reader for worker tables, no alias.
- **D3.8 The contract writer starts beside the implementers (O, R; built first).**
  - The contract writer starts with the stage, beside the implementers, in the same worktree.
  - A commit guard refuses implementer writes to contract and harness paths until the freeze.
  - The serial handover before the stage session goes: no implementer waits for `ContractPhaseFinished`.
  - A build failure leaves the accepted red outcomes only for a stage that has an implementation-stage dependency: its skeleton merged first, so its contracts could build at the base. A first or single stage has no base in which its contracts could build, and keeps `build_failed` as red (ground question 1 confirms). How the freeze proves red for a stage with a base is also ground question 1.
  - Reason: problem 1 and 2; principle P5.
  - Deletes: the serial handover in `core/event_handler/contract_phase.rs`, and `build_failed` from the red outcomes for stages with a base.
- **D3.9 The stage-start check (M, recommended; in force only if the operator chooses option A below).**
  - When a stage starts, code checks every unit's claims (D3.3, D3.4) against the tree that stage sees, and holds a unit whose claims do not resolve for the stage session to repair; the other units start.
  - Reason: principle P5; it adds no model step to every stage.
  - Adds: a held state per unit and a repair command or signal for the session.

#### Decisions the operator must still make

**Who writes a stage's unit list, and when.** Before the plan is written.

- **Option A (recommended, M): the unit list stays in the plan, and code checks every unit's claims again when its stage starts.** At stage start, against the tree that stage sees, the daemon runs the claim checks of D3.3 and D3.4 over the stage's units (D3.9). A unit whose claims do not resolve is held, and the stage session gets the failures to repair (amend the unit's paths or symbols, then release it); the other units start.
  - Keeps: the review of workers and lanes before a run, which the operator reads today; plan 4's daemon reads units that exist before the stage starts.
  - Costs: a few seconds of code per stage start; no model step. Adds the hold-and-repair path (a held state per unit, a repair command or signal for the session).
  - Applies principle P5 without adding a model step to every stage.
- **Option B: each stage's agent writes its unit list when the stage starts.** The plan keeps stages, territory, acceptance and a lane budget; the stage's main agent writes the units against the real tree, and the checks run on that list.
  - Keeps: the decision with the agent that has the most information.
  - Costs: the minutes of that writing in every stage; the review of workers and lanes before a run goes; plan 4's daemon has nothing to queue until the stage session has written its list.

The plan's stage-start territory (the daemon's stage start under `orchestrator/core/`, a held unit state) and the doctrine text differ between the options.

#### Ground first

1. **Which stages have a base their contracts could build in?**
   - Look: the freeze's red judgement (`stage_service/contracts.rs:285` at eb75f61ec, `RED_OUTCOMES`), `BaseCheckout` in `commands/plan/verify/dry_run.rs`, and how a stage's dependencies are read from the plan graph (`plan/graph/`).
   - Question: can red be proven in the stage's own worktree at its base commit, without a second checkout? A second checkout, such as `BaseCheckout` makes, costs one cold build per stage run beside the implementers.
   - Decides: D3.8's rule for `build_failed`, how the freeze proves red for a stage with a base, and whether a stage whose only dependency is a skeleton that did not touch the contract's imports still counts.
2. **How do the contract writer and the implementers share one stage?**
   - Look: `SessionType` (`models/session/types.rs`, which has a contract kind beside `Stage`), `active_sessions` (`orchestrator/core/orchestrator.rs:95`, a map keyed by stage id), `session_adoption.rs::tracked_incumbent_cleared` and `escalate_adoption_conflict`, which block a stage with two live agents, `contract_budget`, and the contract signal under `orchestrator/signals/`.
   - Decides: whether the writer stays a separate session (and the one-session-per-stage invariant gains an exception) or becomes a subagent of the stage session, and what the commit guard reads to know the freeze has happened.
3. **Where can a commit guard refuse writes to contract paths?**
   - Look: the stage's commit path (`loom stage commit`) and the hooks under `loom-hooks/` that already refuse writes, and the freeze record's file map.
   - Decides: whether the guard is a hook, a check at `loom stage commit`, or both; and how harness paths are named before any contract exists.
4. **Does the merge have a checkout to run a regeneration command in?**
   - Look: `merge_handler/resolver_spawn.rs` and `landing.rs` for whether the stage worktree still exists at landing.
   - Decides: whether D3.5 reuses the stage worktree or needs a temporary checkout and its cold setup.
5. **How are symbols named in briefs?**
   - Look: sample ten briefs under `doc/plans/briefs/` for backticked qualified names and call forms.
   - Decides: whether D3.3 extracts brief symbols or checks only `creates` and `changes`.
6. **How noisy is the D3.4 scan?**
   - Look: run `rg -w -l <name>` for the changed symbols of two merged plans.
   - Decides: a minimum-specificity rule (qualified names, a per-symbol file cap) so the warning stays readable.
7. **What did plans 1 and 2 merge?**
   - Look: the shape printer (anchor `depth` in `plan_check/`), the floor-lane spelling function D2 added, the `dependency_why` key, what is left of `worker_table.rs`; after plan 2, the exclusive mark on criteria and the check ceiling; after the agy plan, the lane names in `Implementers`.
   - Decides: the skeleton's file list and what the units schema reuses.
8. **Does any other surface read the worker table?**
   - Look: `rg -n "Worker table|worker table" skills loom/src loom-hooks`.
   - Decides: the doctrine stage's sentinel list.
9. **For option A (D3.9): where does a stage start?**
   - Look: `orchestrator/core/stage_executor.rs::start_ready_stages` (line 109 at eb75f61ec) and the signal written for a stage session.
   - Decides: where the stage-start claim check runs and how a held unit reaches the session.
10. **What shape does the unit's `check` take?**
    - Look: how an acceptance criterion carries its command, expected result and timeout (`plan/schema/`), and how plan 2's `loom test` takes a command.
    - Decides: whether `check` is a list of command strings or the criterion type, and whether a timeout or an expected exit belongs to it.

#### Code map

Read at `cda059095` (the merge of `e15c51f46` with the agy worker lane); rows marked * checked again at eb75f61ec. Paths under `loom/src/`.

| Area | Files | Key symbols | Tests that pin it |
| --- | --- | --- | --- |
| Contract phase * | `orchestrator/core/event_handler/contract_phase.rs` (350 lines), `orchestrator/core/contract_budget.rs`, `orchestrator/signals/contract*` | `ContractPhaseFinished`, `MAX_CONTRACT_RESPAWNS`, `hand_off_frozen_contract_phases` | `signals/contract_tests.rs`, contract-phase tests beside the handler |
| Freeze and red * | `verify/contracts/{mod,freeze}.rs`, `host_verify/freeze.rs` (398), `stage_service/contracts.rs` (398) | `RED_OUTCOMES`, `FreezeRecord`, `judge_run` | `freeze_red_contract_tests.rs`, `completion_tests.rs` |
| Sessions per stage * | `models/session/types.rs`, `orchestrator/core/{orchestrator,session_adoption}.rs` | `SessionType`, `active_sessions`, `tracked_incumbent_cleared`, `escalate_adoption_conflict` | `spawn_publication_tests.rs`, adoption tests |
| Plan schema | `plan/schema/{types,types_v2}.rs`, `validation/v2_fields.rs` | `StageDefinition`, `ContractSpec`, `LoomConfig`, `PlanIdentity` | `types_v2_tests.rs`, `tests/v2_tests.rs`, `tests/validation_tests.rs` |
| Worker table, overlap * | `plan/schema/structural_checks.rs`, `structural_checks/worker_table.rs` | `check_worker_table_ownership`, `check_overlapping_files_without_dependency`, `extract_brief_paths` | `worker_table_tests.rs`, `brief_paths_tests.rs` |
| Verify command * | `commands/plan/verify.rs`, `verify/dry_run*.rs`, `plan_check/{checks,report}.rs` | `verify_text`, `soft_checks`, `dag_levels`, `run_dry_run` | `commands/plan/verify/tests.rs`, `dry_run_tests.rs`, `loom/tests/integration/plan_verify.rs` |
| Bookends, suite * | `validation/v2_lints/{bookends,contracts}.rs`, `validation_suite.rs` | `check_verify`, `check_distill`, `warn_full_suite_outside_integration_verify` | `tests/v2_lint_bookend_tests.rs`, `tests/validation_suite_tests.rs` |
| Merge * | `git/merge/{mod,index_conflict,tree}.rs`, `merge_handler/{resolver_spawn,landing}.rs` | `merge_stage`, `merge_tree_resolving_index` | `index_conflict_contract_tests.rs`, `index_conflict/tests.rs`, `landing_contract_tests.rs` |
| Integrity | `verify/integrity/{mod,count,edits,gate}.rs` | `scan_changes`, `base_test_files`, `shortfall` | `integrity/tests.rs`, `tests_statements.rs`, `lost_contract_tests.rs` |
| Stage start | `orchestrator/core/stage_executor.rs` | `start_ready_stages` | `stage_executor_tests.rs` |

#### Files near the 400-line cap

`host_verify/freeze.rs` 398 and `stage_service/contracts.rs` 398 (at eb75f61ec); `adjudication/verdict_freeze_refusal.rs` 399, `adjudication/prompt/freeze_refusal_evidence.rs` 393, `signals/contract.rs` 385, `verify/contracts/{store,completion,choices_validate,freeze}.rs` 385, 383, 377, 371, `adjudication/prompt/contract.rs` 372, `collection/rust/{chain,targets}.rs` 388, 374, `merge_handler/resolver_spawn.rs` 393, `orchestrator/merge_lifecycle.rs` 385, `verify/completion/mod.rs` 392, `commands/verify_timing.rs` 372 (at `cda059095`). `skills/loom-plan-writer/SKILL.md` is near 400 lines of prose under the doctrine pins.

#### Proposed shape

- **`contract-beside`, first.** It starts with the run, depends on nothing, and no other code stage waits for it: its files (`core/event_handler/contract_phase.rs`, `verify/contracts/{mod,freeze}.rs`, `host_verify/freeze.rs`, `stage_service/contracts.rs`, the commit guard, the contract signal) are disjoint from the rest. D3.8. Split past about six units.
- **`units-skeleton`**, beside it at the first level. Pins `UnitSpec`, `UnitFacts` (with `mechanical`), `RiskClass`, `StageDefinition.units`, `StageDefinition.waive`, `RegeneratedPath` and `LoomConfig.regenerated` (copied onto `Stage` through `PlanIdentity`, as `ratchet_files` is); one shared `is_regenerated(path, &[RegeneratedPath])`; the `VerifyReport` buckets for unresolved claims and unowned consumers; module lines for `plan/schema/units.rs`, `plan_check/claims.rs`, `plan_check/consumers.rs`, `git/merge/regenerated.rs`; the merge call site switched to a resolver that tries the index, then regenerated paths, with a stub body for the second (it fails loudly when called and names `regenerated-merge`, which replaces it; the plan's integration-verify lists a check that none remains: "Glossary", "Skeleton stage"); for option A, the held unit state and the stage-start hook point.
- **Side by side, each depending on the skeleton alone:**
  - `plan-claims`: `plan_check/**`, `structural_checks*`, deletion of `worker_table.rs`; D3.1 to D3.4.
  - `regenerated-merge`: `git/merge/**`, `merge_handler/resolver_spawn.rs`; D3.5.
  - `single-stage`: `v2_lints/{bookends,contracts}.rs`, `validation_suite.rs`, `verify/completion/complete_verification_v2.rs`; D3.6.
  - Option A only: `stage-start-claims`: the stage-start check and the hold-and-repair path under `orchestrator/core/`; D3.9.
- **Doctrine stage**, after all of them, owns every text surface (plan 1 rule 2): the plan-writer skill rewritten around units, the mechanical mark, regenerated paths and single-stage plans (`SKILL.md` sections 3-6, `references/{plan-template,v2-contracts,bookend-stages,stage-sizing,parallelization}.md`); the contract text for a writer that starts beside the implementers; the orchestration skill's worker-table reading; `CLAUDE.md.template`; the stage signal's rendering of units; the pin tests and byte ceilings.
- **Depth and width.** Depth three among implementation stages (skeleton, then four or three side by side, then doctrine), then `integration-verify` and `knowledge-distill`; `contract-beside` adds no depth. Width four or five at the second level. The `doctrine` stage comes after the stages beside the skeleton, so the plan is three levels deep: `doctrine` carries a reason for each of its edges (plan 1, decision D4): what it needs from that stage's finished work, behaviour its tests call or output its text quotes.
- **Lanes.**
  - Schema types, registrations, deletions with listed files, pin-test ceilings, sentinel rewrites: `haiku` or `codex terra`.
  - The lexical scan and claim resolution: `codex terra`, the brief fixing the matching rule.
  - Regeneration at merge: `opus (why: runs plan-supplied commands under the merge lock; confinement and lock order)`.
  - The contract writer beside the implementers: `opus (why: two agents in one worktree against the one-session-per-stage invariant, and a guard on concurrent writes)`.
  - The stage-start check (option A): `sonnet (why: a held unit must not stall the stage or the gate's quiet predicate)`.

#### Traps

- Read `architecture/contract-phase.md`, `architecture/contract-collection.md`, `architecture/merge-flow.md`, `architecture/verification-v2-gates.md` (impact base comparison), `architecture/plan-lifecycle-and-fields.md` ("Plan Version 2", "`--dry-run`"), `concerns/worktree-build-cold-start.md` (no build-directory copies, no worktree pool), `conventions/plan-yaml-and-hooks.md` (ledger), `mistakes/{plan-authoring,briefs-and-bug-reports,contract-autonomy-delivery,tests-that-cannot-fail}.md`.
- Two agents in one worktree: the daemon keys live sessions by stage id and treats two live agents on one stage as a fault (ground question 2). The writer's start must not trip adoption, liveness or the relay matrix.
- The writer and the implementers write at the same time: the commit guard covers the stage branch, and a stray write to a contract path before the freeze is refused, never merged silently.
- Plan 1's quiet predicate reads the writers that are out; a contract writer still out must keep the gate from starting.
- `plan verify` has no side effects and no builds; anything that builds belongs to `--dry-run` and its checkout only.
- Adding a field to `Stage` grows the ledgered `Stage::default` literal; pay it with a flattened sub-struct (`plan-lifecycle-and-fields.md`).
- `v2_fields.rs` requires a contract on every standard stage; D3.6's single stage keeps that rule.
- A merge that runs a command can hang or write outside its paths: bound it with the stage's timeout and verify only declared paths changed before landing.
- A test name filter is runner-specific (`briefs-and-bug-reports.md`, "Cargo test name filters are OR-ed substrings"; other runners use regular expressions or exact ids).
- The doctrine pins quote worker-table text across surfaces (`map-disputes-review-merge-plan.md`, Area 7).

#### Acceptance

Structural, on any installation:

1. A stage fixture with contracts: the stage session starts with the contract writer, not after it; an implementer's commit touching a contract path before the freeze is refused; after the freeze it is a dispute as today.
2. A fixture stage with an implementation-stage dependency rejects a contract that froze as `build_failed`; a fixture first stage accepts it.
3. A fixture plan whose brief names a missing path or a missing `changes` symbol fails `loom plan verify --strict <fixture>`.
4. A fixture plan changing a symbol whose name appears in an unowned, unwaived file warns under `loom plan verify` and fails under `--strict`; owning or waiving that file passes both.
5. A `codex luna` unit without `mechanical: true` fails `--strict`, and so does a `codex astra` unit with an empty `why`.
6. `rg -n "fn worker_claims|check_worker_table_ownership" loom/src` returns nothing.
7. Two fixture stages sharing only a regenerated path print no forcing file in the shape block and raise no overlap warning.
8. A merge test in `git/merge` merges a conflict confined to a regenerated path with no resolver session, and returns the conflict when the command fails.
9. A fixture plan with one standard stage and no integration-verify stage passes `loom plan verify --strict`; `loom plan verify` prints depth 1 for it.
10. Option A: a fixture stage whose unit claims a symbol an earlier stage removed is held at stage start with the failure named, and its other units start.
11. `git diff --shortstat <plan base>..HEAD -- loom/src skills` is reported in the plan's overview: lines added and deleted. The plan is not required to delete more than it adds (M).
12. `loom plan verify --strict` passes on this plan's own text after it merges, with every worker given as a unit.
13. No stub of the skeleton stage remains: a search for the marker its stubs share prints nothing.

#### Not in this plan

Daemon-launched units, admission and the ladder in code (plan 4). Concurrent checks and per-file review (plan 2). Writing the skeleton or the contract tests at plan time, and deleting the contract phase: dropped on 2026-12-20. Starting a dependent before its dependency merges: rejected for now. A worktree per unit: rejected. Recorded mistakes turned into checks (plan 5).

### 4. Native units and admission

#### What this plan changes

The daemon becomes the scheduler of every worker. It holds one unit queue per stage built from the plan's typed units (plan 3), decides when each unit starts, on which lane and rung, and how many units each provider runs at once, and records when each unit starts and ends.

- Codex and agy units keep the launch path they have today: the daemon admits them and `native_worker` supervises them.
- Claude units stay subagents of the stage session (O): the session spawns exactly the units the daemon queued, the spawn guard refuses any other spawn, and the subagent lifecycle hooks are the daemon's record of starts and ends.
- Admission is a ceiling of 6 workers per provider per plan (O), changeable by the user in configuration, the TUI and the web UI. Under the ceiling, each provider's working limit halves on a throttle signal and grows back while the provider answers cleanly, within the quota windows the pollers read.
- A unit whose own attempt fails moves up one rung of its own provider's ladder in code (O). Fix work for review findings and later gate failures goes to Claude.
- Review is queued per unit when its checks pass.
- `loom run -p` stays the bound on stages at once (O), default 4, and gains the same setting surfaces. loom shows, beside each setting, how long ready stages and ready workers waited for a slot.

#### What it leaves alone

The stage as the unit of worktree, gate and merge; the native boundary, proxy and record store; the session launcher; how the quota pollers poll; plan 3's unit schema; plan 1's gate rule; plan 2's check ceiling and concurrent checks.

#### Depends on

Merged and installed, in this order:

- `PLAN-agy-support`: the agy lane (`native_worker::acp`, `supervisor::driver::Driver::Agy`) and agy quota (stage `agy-quota`), so admission covers three providers.
- Plan 1: the gate starts when a stage's last worker returns, through the worker-out predicate it moves to `host_verify/submit_quiet.rs` over `starts.jsonl`, `lifecycle.jsonl` and `native_worker::index::stage_disposition`. This plan feeds that predicate; it does not rebuild it. The tick that calls it runs for a stage whose named session is active, and the writer list reads that session's subagent ledgers and the native-unit records: units a daemon launches must reach the predicate through those records. Plan 1's doctrine already states the ladders and native escalation that this plan moves into code.
- Plan 2: `loom test` relays a worker's test command to the host-job runner, checks of standard stages run concurrently under the check ceiling, and review is tracked per file at a content hash. Per-unit checks and per-unit review stand on these. Plan 2's settings surfaces are where the two new ceilings go.
- Plan 3: typed units with id, owned paths, brief, `after`, lane facts (settled, mechanical, risk class) and the optional `check`. Without them the daemon has nothing to schedule. If the operator chose option B in plan 3, units exist only once the stage session has written them; the queue fills then.

#### Problem and evidence

1. **The daemon cannot admit, pace or reroute Claude work.** A Claude worker exists only when the stage's model session spawns one; the spawn guard checks only type, model and effort against the agent definition (`loom-hooks/spawn-guard.sh`, sections 2 to 4b), and no code caps or orders Claude subagents (`measure-stage-overhead-and-limits.md`, section 1).
2. **Admission is three fixed numbers**: `max_parallel_sessions: 4` checked in `Orchestrator::start_ready_stages` (`orchestrator/core/stage_executor.rs:109,124` at eb75f61ec), `ids::MAX_ACTIVE_PER_STAGE = 6` refused in `admission::check_capacity` (`native_worker/admission.rs:213-222`) and in `runner_chain.rs:89`, and `host_verify/runner.rs::DEFAULT_SLOTS = 2` (plan 2 replaces the last).
3. **Quota changes one sentence in a prompt.** `signals/format/budget.rs::under_pressure` (`QUOTA_PRESSURE_PERCENT = 75.0` and more than 1,800 s to reset) selects `CLAUDE_ROUTING`, `CODEX_ROUTING` or `BOTH_ROUTING`; nothing in `orchestrator`, `native_worker` or `agent_state` reads quota (`measure-throttling.md`, section 1).
4. **Throttle signals are dropped.** Codex `error` notifications with `will_retry` are parsed (`protocol::wire::Notification::Error`) and fall through `Machine::on_notification` in `machine/turns.rs`; a failed turn ends the unit with free text. agy prompt errors end the unit as `session/prompt failed: <message>` (`acp/answers.rs::on_prompt_err`, line 98 at eb75f61ec). `orchestrator/retry.rs::FAILURE_RULES` has no throttle class. Claude API-error rows (`isApiErrorMessage`) are parsed only for plan sessions (`plan_session/transcript/records.rs:139`) (`measure-throttling.md`, sections 2 and 5).
5. **No throttle has been observed to calibrate against**: in 30 days no 429 and no usage-limit event, six 529 responses, up to 23 agents in one minute without an error, and no error events in Codex rollouts (`measure-throttling.md`, section 3).
6. **Staffing follows habit**: in 20 stages Claude implementers were 54 sonnet, 6 opus, 4 haiku; Codex units 37 sol, 10 terra, 7 astra, 0 luna; peak concurrent implementers median 4.5 (`measure-stage-time.md`).
7. **The binding limit is one provider's weekly quota while another is idle**: Claude 49% used, Codex 0% on the day measured (`measure-throttling.md`, section 1).
8. **Workers of one stage share one checkout and everything the project's tools keep in it**: installed dependencies, build output, caches, test data. In any project, several agents that run those tools at once wait on one another or collide on those files. One sample, from loom's own repository: four concurrent agents in one package spent 60 to 85% of their time waiting on its build (`mistakes/completion-runtime.md`), and parallel fix workers collided through build output and formatting (`mistakes/dispute-guards-delivery.md`). A worktree per worker is ruled out (`concerns/worktree-build-cold-start.md`, "Constraints set by the operator").
9. **Native units do not climb.** Doctrine says Codex writes first implementations only; a failed native attempt goes to Claude, so a cheaper provider's higher rungs go unused for its own work (`conventions/model-and-effort-config.md`, "Codex Implementers Run at Effort High and Never Fix").

#### How Claude units start: the two options, and the operator's choice

The operator confirmed option 2 on 2026-12-20 (O). The comparison is kept as the record of why.

| | Option 1: a session per Claude unit, through the session launcher | Option 2: the stage session spawns what the daemon queued |
| --- | --- | --- |
| Needs | A new `SessionType`; several tracked sessions per stage, while `active_sessions` is a `HashMap<String, Session>` keyed by stage id (`orchestrator/core/orchestrator.rs:95`), `session_adoption.rs::tracked_incumbent_cleared` defers any spawn beside a live incumbent and `escalate_adoption_conflict` blocks a stage with two live agents; relay-matrix rows per kind (`relay/matrix.rs`); a unit-scoped signal; a completion relay, because interactive Claude never exits by itself (`mistakes/subagent-orchestration.md`, "Interactive Claude cannot be captured") | A daemon-written queue file per stage that the spawn guard reads; a guard check that the spawn names a queued unit with the queued type, model and effort, claimed by rename as `_spawn_policy.sh::_loom_handoff_claim` already does; a unit id in the `starts.jsonl` row; a way to tell a waiting session that units were queued (ground question 2) |
| Costs | One `claude` process and one tmux server per unit (`architecture/terminal-backends.md`, "One tmux Server Per Session"); a signal per unit (one sample: about 18,400 tokens) plus boot (`measure-subagent-context.md`, section 5); every unit classified as a main agent by every guard, since the wrapper exports `LOOM_MAIN_AGENT_PID=$$` per session (`terminal/launch/wrapper.rs::build_wrapper_script`), so `loom-control-complete` would let any unit complete the stage; `max_parallel_sessions` would count units | No new process: a Task subagent runs in the main agent's process (`architecture/hook-system.md`, "Subagent Isolation"); about 28,000 tokens of boot per spawn, as today; each handback enters the stage session's context; the daemon can refuse or ask, never start, so a session that stops spawning stalls the queue; `SubagentStop` delivery is intermittent (`mistakes/subagent-liveness-and-watch.md`); a same-type wave whose guards all run before the first start gets no worker briefs (`hook-system.md`, "Brief Handoff") |
| Lets the plan delete | The stage agent's orchestration doctrine, the brief handoff, watch leases for Claude work | The wave and staffing doctrine (the daemon decides), the Model Budget routing sentences, the fixed per-stage native cap |

Option 1 breaks the one-session-per-stage invariant that adoption, liveness, identity and the relay matrix rest on, adds a process and a tmux server per worker, and adds more mechanism than it removes. Option 2 adds one file, one guard check and one ledger field. Its gap is the host's cooperation: a session that stops spawning stalls its Claude units, which the existing hung-session handling (`orchestrator/monitor/`, `event_handler/recover_hung.rs`) covers. Revisit option 1 if the stage session's context from handbacks becomes the limit on width.

#### Settled decisions

Source: the operator's decisions of 2026-12-20; (O) and (R) as marked.

- **D4.1 One unit queue per stage, owned by the daemon.** The daemon writes `<work_dir>/units/<stage-id>/queue.json`, readable and not writable from the worktree as all of `.loom/work` is, from the plan's typed units: unit id, lane, rung, model, effort, brief path, attempt, state (`waiting`, `admitted`, `started`, `ended`). A unit is admitted when everything in its `after` ended with success and its provider has room (D4.5). Codex and agy units are started by the daemon through `native_worker::admission` and `runner_chain::advance_queues`; their `--after` chains become the queue's waits. Deletes: `MAX_ACTIVE_PER_STAGE` as a fixed cap, the wave planning doctrine, the "up to 6 workers at once" text in `signals/format/codex_native.rs`.
- **D4.2 The Claude unit contract (O: option 2).** The stage session spawns a queued Claude unit with the queued agent type, `model` and `effort`, and the unit id in the description. `spawn-guard.sh`, through a new sourced file, denies with exit 2 and names the admitted units when a spawn names no admitted unit or differs in type, model or effort; it never rewrites a call (auto mode refuses a rewritten Agent call; `hooks_spawn_guard_gate.rs::spawn_guard_source_never_rewrites_a_call`). The claim is a rename, so two spawns never take one unit. `subagent-start.sh` writes the unit id into its `starts.jsonl` row; the end is the `SubagentStop` lifecycle row or the handback, reconciled by the existing classifier (`commands/subagents/classify.rs`). Outside a daemon-run stage the guard behaves as today.
- **D4.3 Throttle signals, per provider,** from what loom reads already:

  | Provider | Signal | Read today | Change |
  | --- | --- | --- | --- |
  | Claude | quota windows from the poller (`quota/claude.rs`); seven-day only on this installation | `budget.rs` prompt text | caps growth (D4.5) |
  | Claude | `isApiErrorMessage` rows with `error` (`server_error` for a 529) in a started unit's transcript | plan sessions only (`records.rs`) | read by the daemon on its tick; `authentication_failed` and network rows are not throttles |
  | Codex | `error` notification with `will_retry`; `turn/completed` status `failed` | parsed, then dropped (`machine/turns.rs`) | the reducer emits a throttle action |
  | agy | `session/prompt` error answer; `agy usage --json` buckets | unit fails with free text (`acp/answers.rs`); quota from stage `agy-quota` | classified once the rate-limit marker is known (ground question 6) |

  Claude's internal retries leave no transcript row, so a Claude throttle shows only when its retries are exhausted or the quota moves (`measure-throttling.md`, section 2). Whether any hook payload carries an API error is not verified.
- **D4.4 Throttle failure class.** `FAILURE_RULES` gains a throttle class, so a unit that ended because of a throttle is queued again on the same rung instead of escalated.
- **D4.5 Admission under a ceiling (O, R).**
  - The ceiling: 6 workers per provider per plan, a fixed default the user changes in loom's configuration, the TUI and the web UI.
  - The working limit starts at the ceiling, halves on a throttle signal with a floor of 1 (at most once per daemon tick), rises by one when a unit of that provider settles with no throttle signal since it started while units of that provider wait, and never exceeds the ceiling.
  - A provider whose fresh window is under pressure (`budget.rs::under_pressure` today) does not grow, and its eligible units go to another provider first (D4.6). A stale or missing reading (`quota::STALE_AFTER_SECS`, 600 s at eb75f61ec) neither raises nor lowers the limit.
  - The count is Claude units started and not ended plus native units neither `Terminal` nor `Queued`, across every stage of the plan.
  - Ceilings are per plan. Throttle backoff shares one account between plans without coordination. A budget shared by every plan on one machine is not built.
  - Stages at once stay bounded by `loom run -p` (default 4), now also settable in the TUI and web UI.
  - loom records, per run, how long ready stages and ready workers waited for a slot, and shows the figure beside each setting.
  - Reason: problems 2, 3 and 7; principle P7. What bounds the right level, in the operator's words: throttling and rate limits, the weekly allowance, the machine.
  - Deletes: `CLAUDE_ROUTING`, `CODEX_ROUTING`, `BOTH_ROUTING` and the routing branch of `format_model_budget_section`; `MAX_ACTIVE_PER_STAGE`.
- **D4.6 Lanes and rungs (O for luna and astra, R for the rest).**
  - Ladders, lowest rung first: Claude haiku, sonnet, opus; Codex luna, terra, sol, astra; agy helium, neon, carbon. The ladder is a table in code with a test per rung.
  - The starting rung is the lowest the unit's facts allow: a floor rung (`haiku`, `codex terra`, `agy helium`, and `codex luna` only for a unit marked mechanical) unless the unit states why it starts higher.
  - `codex astra` is never a starting rung unless the unit names it as an explicit request.
  - Among providers the stage licenses (`implementers`) whose lane is available (`codex::codex_lane`, `agy::agy_lane`) and that have room under D4.5, the daemon takes the one with the lowest used percent on its fresh windows; a tie goes to fewer running units. List order means nothing (agy plan, Decision 9). Cost is the rung; no price across providers is modelled.
- **D4.7 Escalation on the own ladder, and its limit (O).**
  - A unit whose own attempt fails its `check` commands (the optional unit field of plan 3, run through `loom test`) is queued again one rung up on the same provider, with its partial work, its report and the failing output added to its brief. A unit with no `check` is judged by its report and the stage's gate. This holds for Claude, Codex and agy units alike, and replaces "codex writes first implementations only" for a unit's own attempt.
  - A unit leaves its provider only when that provider has no room (ceiling, throttle, quota). (M, settled by the authors; it is no operator decision.) It enters the other licensed provider at the equivalent rung (floor, middle or top, by its place in its own ladder), and never at `codex astra`, which is reached only when `codex sol` fails or on explicit request (D4.6). A unit whose own ladder is exhausted is an exception (D4.9) and does not enter another provider.
  - The limit: a fix for a review finding or for a later gate failure goes to Claude, and debugging never goes to Codex (`conventions/model-and-effort-config.md`, "Codex Implementers Run at Effort High and Never Fix").
  - A failure at the top rung of the unit's own ladder is an exception (D4.9).
- **D4.8 Review per unit.** When a unit's checks pass, the daemon queues a `loom-code-reviewer` unit over the unit's files; the round reaches plan 2's per-file store through the existing harvest (`commands/hook/review_harvest.rs`). The final unscoped round stays plan 2's rule.
- **D4.9 Exceptions.** The daemon queues a lead (`loom-lead-engineer` or `loom-senior-software-engineer`) only for a unit that failed at the top rung, a unit whose facts mark an open design question, or a conflict between units. Every other choice the orchestration doctrine leaves to the stage session goes.

- **D4.10 Review units and effort (M, the authors' choice, to be grounded).** A review unit counts against the Claude ceiling of D4.5. A unit's effort comes from the lane table unless a fact of the unit says otherwise. Ground question 9 confirms both against the tree.

#### Decisions the operator must still make

None. The five questions this section once asked were answered on 2026-12-20: the starting concurrency is a ceiling of 6 per provider per plan; the machine budget is the three ceilings of "Ceilings, concurrent checks and the machine budget", with `loom run -p` staying the bound on stages; the Codex ladder includes luna at the bottom and astra at the top, reached on failure or request; native units escalate on their own ladder, with fixes and debugging kept to Claude; Claude units stay subagents of the stage session.

#### Ground first

1. **What does the tree look like after agy-support and plans 1 to 3 merge?** Map `loom/src/native_worker` (provider dispatch in `supervisor/driver.rs` and `supervisor/session.rs::driver_for`, `admission*.rs`, `runner_chain.rs`) and `orchestrator/core` (`stage_executor.rs`, `native_workers.rs`, plan 1's gate-autorun module) with `loom map --outline` and `rg`. Decides the skeleton's file list.
2. **How does a waiting stage session learn that units were queued?** Read the owned wait (`commands/subagents/wait/engine.rs`; `orchestrator-loop.md`, "Owned Subagent Waits") and the PostToolUse `additionalContext` path (`post-tool-use.sh`). No daemon-to-session push was found by `rg`. Decides whether the watch returns on a queue change or the guard's denial carries the queue.
3. **Do the hooks built for an interactive stage session hold for daemon-queued units?** Check the `LOOM_STAGE_ID`, `LOOM_SESSION_ID` and `LOOM_MAIN_AGENT_PID` gating (`_common.sh`, `hooks/guard/identity.rs`), the brief handoff for same-type waves, `subagent-stop.sh` and the reviewer harvest, and `spawns.jsonl` and `starts.jsonl` (`_lifecycle.sh`). Decides D4.2's ledger field and whether units of one type need distinct descriptions.
4. **How does a unit in the shared checkout get build and test results without fighting other units?** Read plan 2's `loom test` relay and check ceiling, the host-job runner (`host_verify/runner.rs`), `architecture/stage-build-cache.md` and the two mistakes in problem 8. Decides whether units run checks only through the relay.
5. **Which rows mark a Claude throttle in a subagent transcript, and does any hook event loom registers carry an API error** (`fs/permissions/hooks/config.rs`, `hooks/config.rs`)? Not verified. Decides D4.3's Claude reader.
6. **What does agy return on a rate limit?** Not measured (the agy plan's measured table has no such row). Decides D4.3's agy marker; with no answer, agy throttles count only through its quota.
7. **How does a native unit's partial work reach its next rung?** Read how a Codex or agy unit's worktree changes, report and failing output are recorded (`native_worker/store.rs`, `runner_recover.rs`) and how a brief is built (`MAX_BRIEF_BYTES` in `native_worker/model.rs`). Decides D4.7's brief extension and its byte bound.
8. **Where are plan 2's settings surfaces?** Read the configuration key registry (`user_config/keys.rs`) and the TUI and web settings plan 2 added. Decides the settings unit's files for the worker ceiling and stages at once.
9. **Does a review unit count against the Claude ceiling, and where does a unit's effort come from?** Read how a `loom-code-reviewer` run is started and counted (the spawn guard, `starts.jsonl`, the harvest in `commands/hook/review_harvest.rs`) and where an effort is set today (`conventions/model-and-effort-config.md`, the agent definitions). Decides D4.10.

#### Code map

Read at e15c51f46; rows marked * checked again at eb75f61ec; † marks rows the agy plan changes.

| Area | Files | Key symbols | Tests that pin it |
| --- | --- | --- | --- |
| Native admission † * | `native_worker/{admission,admission_chain,admission_control,ids}.rs` | `check_capacity` (`admission.rs:213`), `MAX_ACTIVE_PER_STAGE` (`ids.rs:8`) | `admission_tests.rs`, `provider_contract_tests.rs`, `chain_contract_tests.rs` |
| Native queue and supervisor † * | `native_worker/{runner,runner_chain}.rs`, `supervisor/{mod,driver,session}.rs` | `NativeRunner::tick`, `advance_queues` (`runner_chain.rs:43`), `Driver` | `runner_chain_tests.rs`, `chain_contract_tests.rs`, `supervisor/agy_contract_tests.rs` |
| Codex reducer | `native_worker/machine/turns.rs`, `protocol/wire.rs` | `on_notification`, `Notification::Error` | `machine/tests_turns.rs`, `protocol/wire_tests.rs` |
| agy reducer † * | `native_worker/acp/{answers,wire,mod}.rs` | `on_prompt_err`, `stop_reason` | `acp/tests.rs`, `acp/tests_steer.rs` |
| Quota † * | `loom/src/quota/{mod,model,poller,claude,codex}.rs` | `read_snapshot`, `STALE_AFTER_SECS` (`model.rs:59`) | `poller_tests.rs`, `freshness_contract_tests.rs` |
| Model Budget † * | `orchestrator/signals/format/budget.rs` | `under_pressure`, `QUOTA_PRESSURE_PERCENT`, `*_ROUTING`, `format_model_budget_section` | `budget_tests.rs` |
| Scheduler † * | `orchestrator/core/{stage_executor,orchestrator,native_workers,session_adoption}.rs` | `start_ready_stages`, `max_parallel_sessions` | `stage_executor_tests.rs`, `spawn_publication_tests.rs`, `orchestrator/core/mod.rs` tests |
| Failure classes * | `orchestrator/retry.rs` | `FAILURE_RULES` (line 84) | tests in `retry.rs` |
| Spawn guard * | `loom-hooks/{spawn-guard.sh,_spawn_policy.sh}` | `_loom_handoff_claim` (`_spawn_policy.sh:215`), `tier_rank` | `loom-hooks/tests/spawn-guard-*.sh`, `hooks_spawn_guard_gate.rs` |
| Lifecycle ledgers | `loom-hooks/{subagent-start.sh,subagent-stop.sh,_lifecycle.sh}` | `starts.jsonl`, `agent_resumed` | hook tests under `loom-hooks/tests/` |
| Worker records † | `commands/subagents/**` | `classify`, `wait::engine` | `classify_tests.rs`, `wait/native_contract_tests.rs` |
| Claude error rows * | `plan_session/transcript/records.rs` | `isApiErrorMessage` parse | tests beside it |
| Signal native text † * | `orchestrator/signals/format/codex_native.rs` | Codex and agy implementer sections | `sections_contract_tests.rs` |
| Settings | `user_config/**`, TUI and web settings surfaces from plan 2 | `KeySpec` | `user_config/contract_tests.rs` |
| Doctrine † | `skills/loom-orchestration/SKILL.md`, `CLAUDE.md.template`, `skills/loom-plan-writer/**` | wave, watch, staffing and ladder text | `signals/tests_size.rs`, `delegation_doctrine_contract_tests.rs` |

#### Files near the 400-line cap

Production files within 30 lines of the cap at e15c51f46: `native_worker/store.rs` (396), `native_worker/runner_recover.rs` (396), `orchestrator/core/event_handler/recover_hung.rs` (396), `orchestrator/core/inbox_drain/apply.rs` (395), `orchestrator/signals/format/helpers.rs` (394), `native_worker/model.rs` (385), `orchestrator/terminal/launch/wrapper.rs` (373), `host_verify/runner.rs` (372 at eb75f61ec), `orchestrator/core/loop_recovery/park.rs` (371), `native_worker/supervisor/mod.rs` (370). The size test (`loom/tests/maintainability.rs`) shows no shell pattern, but `_spawn_policy.sh` is at 399 lines: new guard logic goes in a new sourced file.

#### Proposed shape

1. `units-skeleton`, alone: pins the `UnitQueue` type and its file schema, `Lane` and `Rung` with the ladder table, `ThrottleSignal`, `ProviderAdmission` with the ceiling and the working limit, the unit-id field of the starts ledger, the two ceiling configuration keys, the module and registration lines, and every signature the stages below call. No behaviour beyond types, serialization and the ladder table.
2. Five stages side by side, disjoint:
   - `admission`: D4.5, the quota reads, the routing deletions in `budget.rs`, the fixed cap's removal. Owns the new admission module, `budget.rs`, `native_worker/admission*.rs`, `native_worker/ids.rs`.
   - `throttle-signals`: D4.3 and D4.4. Owns `native_worker/machine/**`, `native_worker/protocol/**`, `native_worker/acp/**`, `orchestrator/retry.rs`, a new Claude transcript reader beside `records.rs`.
   - `claude-units`: D4.2 and the wake-up path of ground question 2. Owns `loom-hooks/**` and `commands/subagents/**`.
   - `dispatch`: the daemon tick that fills the queue from plan 3's units and applies D4.1, D4.6, D4.7, D4.8 and D4.9, and feeds plan 1's worker-out predicate. Owns `orchestrator/core/**` and `native_worker/runner_chain.rs`.
   - `capacity-settings`: the worker ceiling and stages at once in configuration, the TUI and the web UI, each with its waiting figure. Owns the settings files ground question 8 names.
3. `doctrine`: owns all doctrine text. The stage session's instructions become "spawn what the queue names, as named". It deletes the wave, staffing, Codex sizing and routing text a daemon-run stage no longer reads from `skills/loom-orchestration/SKILL.md`, `CLAUDE.md.template`, `codex_native.rs` and the plan-writer skill, states the ladder as code now applies it, and lists for plan 5 the code this plan orphans.

Depth three, width five, then integration-verify and knowledge-distill. The `doctrine` stage comes after the five stages beside it, so the plan is three levels deep: `doctrine` carries a reason for each of its edges (plan 1, decision D4): what it needs from that stage's finished work, behaviour its tests call or output its text quotes. Lanes: skeleton `sonnet (why: it names the types every stage builds on)`; `admission` `opus (why: a feedback loop under concurrency)`; `throttle-signals` `codex sol (why: reducer arms in a state machine)` for the reducer arms and `haiku` for the `FAILURE_RULES` rows; `claude-units` `sonnet (why: concurrent claims in shell under auto mode)`; `dispatch` `opus (why: scheduler state across daemon restarts)`; `capacity-settings` `codex terra`; doctrine deletions `haiku` with every sentence named, rewrites `sonnet (why: wording under byte ceilings and pinned literals)`.

#### Traps

Read `architecture/codex-concurrency.md`, `architecture/orchestrator-loop.md`, `architecture/hook-system.md` ("Subagent Isolation", "Spawn Guard", "Brief Handoff"), `patterns/subagent-hierarchy.md`, `patterns/stage-daemon-channels.md`, `mistakes/subagent-liveness-and-watch.md`, `mistakes/session-identity-env.md`, `mistakes/sessions-and-liveness.md`, `concerns/claude-quota-poller.md`, `concerns/worktree-build-cold-start.md`. Hazards:

- `SubagentStop` can be missing or doubled; a unit's end is reconciled from the handback and the transcript, never from the stop row alone.
- The guard may deny and warn, never rewrite; a denial that does not name what to spawn instead makes the session loop.
- `LOOM_STAGE_ID` leaks into plain shells; the guard's daemon-run check stays behind the live-ancestor gate (`GATE_PASSED`).
- An expired Claude token reads as HTTP 401 at the poller, and login expiry as `authentication_failed` rows; neither is a throttle.
- No throttle was ever observed on this installation; every admission test is synthetic, and the first real throttle is an operator check after the run.
- A Codex `error` with `will_retry: true` is followed by Codex's own retry; halving on it is intended, failing the unit is not.
- Units writing in one checkout contend for its build output and caches (problem 8); a unit running its own unscoped test loop defeats admission. Checks go through `loom test` and plan 2's ceiling.
- Plan 1's worker-out predicate reads `starts.jsonl`; a unit queued but not yet spawned, or queued again one rung up, must keep the gate from starting.
- An escalated native attempt inherits partial work in the shared checkout: the next rung must start from that tree, not from a reset.
- The ceiling is per plan; two plans on one machine each get their own. The doctrine must not promise a machine-wide bound.

#### Acceptance

Structural, on any installation:

- No fixed per-stage native cap: `rg -n "MAX_ACTIVE_PER_STAGE" loom/src` prints nothing.
- No routing prose: `rg -n "CLAUDE_ROUTING|CODEX_ROUTING|BOTH_ROUTING" loom/src` prints nothing.
- Dropped signals are classified: a reducer test feeds a Codex `error` notification and an agy prompt error and asserts a throttle action.
- A throttle lowers that provider's working limit within one tick and leaves the others unchanged, and the limit never exceeds the configured ceiling: an admission test with a fake clock and three providers.
- With the default ceiling, six units of one provider are admitted at once and the seventh waits, with its wait recorded; with the ceiling set to twelve, twelve independent units are admitted at once; a spawn the queue does not name is denied: a dispatch test on a twelve-unit fixture and a hook test under `loom-hooks/tests/`.
- A unit whose own attempt fails its checks is queued one rung up on its own provider with its evidence, for each rung of the three ladders; a unit marked for a review-finding fix is queued on Claude; a top-rung failure queues an exception: one dispatch test per rung.
- `codex luna` is chosen only for a unit marked mechanical, and `codex astra` never as a starting rung without an explicit request: dispatch tests.
- The worker ceiling and stages at once are set in configuration, the TUI and the web UI, each with a contract test, and each shows its waiting figure.
- The plan deletes more than it adds outside tests: `git diff --shortstat <base>..HEAD -- loom/src loom-hooks skills CLAUDE.md.template ':!*tests*'` shows more deletions than insertions.

#### Not in this plan

- Claude Code headless mode and the Agent SDK as a worker backend: rejected by the operator. `doc/evidence/execution-rebuild/facts-headless-claude.md` is kept as the record of that direction.
- Sessions per Claude unit through the session launcher (option 1), unless the revisit condition above is met.
- A worktree per worker or a worktree pool.
- A budget shared by every plan on one machine, and any model of the machine.
- The unit schema and plan-time checks (plan 3); `loom test`, the check ceiling and per-file review tracking (plan 2).
- Deleting watch leases, unused guard arms and the remaining orchestration code (plan 5).
- Per-model quota, live requests or tokens per minute, and provider response headers: loom reads none of them.

### 5. Cleanup

#### What this plan changes

Plans 1 to 4 add a gate that executes what failed, a daemon that runs the tail, compiled plans and daemon-decided spawning. Each leaves behind text and mechanism written for a model that scheduled, waited and routed by itself. This plan deletes them, and it gives a worker a doctrine sized for a worker. Sessions outside loom plans load the reduced template too, and delegation doctrine loads on demand through the orchestration skill (O). It turns recorded mistakes into checks only where a check holds in any project (O). It adds no execution behaviour.

#### What it leaves alone

The hooks that guard credentials, worktree paths, plan locations and commits; the spawn guard (the admission check) and the subagent lifecycle hooks (the record); the knowledge system; the review gate; the plan-writer's grounding protocols; contract disputes and freeze refusals, which stay with the contract phase (plan 3).

#### Depends on

Plans 1, 2, 3 and 4 merged and installed (`loom init` run by the operator, the daemon restarted), because the deletion inventory is whatever those plans actually orphaned. A plan written earlier would delete text a later plan still reads or miss what it newly orphans. Plan 4 decides how much of Rules 6 and 7 a model orchestrator still needs. Write it after plans 1 to 4, never beside one.

#### Problem and evidence

Sizes measured at e15c51f46 with `wc -c`.

1. The user-level template reaches every subagent whole: `CLAUDE.md.template` is 21,044 B, about 5,260 tokens, in a worker whose agent body is 460 to 2,320 tokens (`measure-subagent-context.md` section 1c; `doc/loom/knowledge/conventions/guidance-channels-and-plugin-scope.md`, "subagents do receive"). A Codex job loads `AGENTS.md.template`, 9,162 B (ceiling 12,288 in `loom/src/assets/mod.rs`).
2. The template is mostly orchestration and knowledge handling. Rules 4 to 7 hold 6,325 B (1,354 + 597 + 981 + 3,393), Rule 12 holds 3,415 B. The sections a worker acts on, summed as written, come to about 14,200 B, so one fifth (about 4,200 B) is a rewrite and a move as well as a deletion. Whether it fits is unverified until the author drafts it.
3. The orchestration skill is 26,144 B (Rule 6 8,044, Rule 7 6,460, plan version 2 stages 7,568), capped at 26,373 in two tests. The plan-writer is 53,665 B and its ten references 157,339 B. `design-planning.md`, `design-independent.md`, `design-verification.md`, `design-contracts-repair.md` and `design-execution-model.md` each list what their design deletes from them.
4. About 47 KB of doctrine tells a stage's main agent how to schedule the tail ("Why loom is slow", item 2). Plan 1 rewrites the gate and dispute sentences. Plans 2 to 4 make the check-timing, wave and routing text unread.
5. Hooks that exist to police a model orchestrator: `spawn-guard.sh` 13,830 B with `_spawn_policy.sh` 18,553, `subagent-start.sh` 14,119, `subagent-stop.sh` 9,769, `teammate-idle.sh` 4,826, `stage-terminal-guard.sh` 3,377, `loom-relay-stop.sh` 3,518. The program keeps the spawn guard as admission and the lifecycle hooks as the record, so most stay. `loom/src/fs/permissions/drift.rs` reports a removed hook as `obsolete` drift.
6. The worker's hook-injected brief is capped at 10,000 B, 6,200 B of it retrieval (`measure-subagent-context.md` 1b). Median plan brief: 7,401 B.
7. About 7% of 501 sampled review findings could have been caught by an existing tool; 83% of 35 briefs read were silent on the defect (`measure-review-findings.md` sections e and g). Mechanical checks are hygiene and no lever on time.
8. Most recurring plan defects are wrong claims about code (about 150) and ownership gaps (about 120); they belong to plan 3's verify (`omissions-log-classes.md` section C).

#### Settled decisions

Source: the operator's decisions of 2026-12-20 where marked (O); the rest stand from this file's earlier text.

- **D5.1 The deletion inventory is derived from the merged plans.** Each plan's merged diff and its own prose list what it orphaned; this plan deletes only what a search proves unread. Reason: plans 1 to 4 were written against a moving tree, and `mistakes/refactor-stragglers.md` records parallel deletions that missed files outside every assignment table. Deletes: nothing until the inventory exists.
- **D5.2 Orchestration doctrine leaves the shared template (O).** What a stage's main agent does (Rule 4 and 6 mechanics, the Rule 7 model table and routing prose) lives in `skills/loom-orchestration/SKILL.md` and the stage signal, loaded by a session that spawns. The template keeps the rules every session obeys. Sessions outside loom plans load the reduced template too; delegation doctrine loads on demand through the orchestration skill, which Rule 6 already requires before spawning. Reason: the template reaches workers whole. Deletes: Rule 7's table and routing text from the template; every skill sentence that tells a model to time checks, wait on a lease, run waves or pick a lane the daemon now decides.
- **D5.3 The worker core is one fifth of today's template.** At most 4,200 B, with the ceiling set to the measured size in `tests_size.rs` and `delegation_doctrine_contract_tests.rs`. It holds the hard stops a worker can break (no commit, no branch, native tools, no attribution, silent failure, size limits, memory notes), stated at top and bottom as the guidance-channels convention requires. Deletes: Rule 12 mechanics for a worker, Rule 19's table beyond a pointer, KNOWLEDGE-FIRST beyond the lookup commands.
- **D5.4 A hook whose trigger no longer occurs is deleted with its tests, its constant in `fs/permissions/constants.rs` and its settings entry.** Reason: it still costs a size ceiling, a registration site and a drift check. Deletes: only guards of behaviour plans 1 to 4 removed; the spawn guard and lifecycle hooks stay.
- **D5.5 A recorded mistake becomes a check only when a rule detects it from the tree alone, in any project (O).** In any language, with no false positive on a clean tree. No project-declared checks and no new rule-file format. The check runs where the gate already runs checks. Reason: 7% of findings does not pay for a new mechanism, and a check that holds in one project only is a project's own lint. Deletes: the doctrine sentence that repeated the rule; the mistakes entry stays.
- **D5.6 Dead dispute kinds go with their consumers, no alias.** Contract disputes and freeze refusals stay (plan 3 keeps the contract phase), so those kinds are not in the inventory. Any other kind with no writer goes.

#### Decisions the operator must still make

None. Both questions this section once asked were answered on 2026-12-20: sessions outside loom plans load the reduced template; no project-declared mistake checks.

#### Ground first

Before writing any stage; the result replaces the inventory below.

1. For each plan, open its file under `doc/plans/execution-rebuild/` and read the stage prose for "Left for the doctrine stage", "leaves", "orphan" and the doctrine briefs' lists of retired phrases. Plan 1's are in `doc/plans/briefs/tail-and-shape/common.md` (C3, "Left for the doctrine stage", E4, E5). Then read each plan's merge diff: `git log --stat --diff-filter=D` from the base the plan records.
2. Doctrine sentences naming a removed command: `loom/src/orchestrator/signals/tests_doctrine_commands.rs` resolves every `loom` command in templates, skills, hooks and commands against the real CLI; run `cargo test doctrine_commands` on the merged tree. It reads commands only, so use `rg -F` over `skills/`, `CLAUDE.md.template`, `AGENTS.md.template`, `agents/`, `loom-hooks/`, `loom/src/orchestrator/signals/` and `README.md` for removed flags, environment names, file names and symbols.
3. Hooks whose trigger no longer occurs: list the embedded set in `loom/src/fs/permissions/constants.rs` and the events in `loom/src/hooks/config.rs`. For each hook, name what it matches (a tool name, an agent type, `LOOM_STAGE_ID`, a state file) and `rg` the producer of that thing. Dead means nothing produces it.
4. Record kinds nothing writes: `loom map --find-all` on each `DisputeKind` variant (`loom/src/models/dispute.rs`: Criterion, Findings, Contract, Integrity, ImpactTests, FreezeRefusal), each relay kind (`loom-hooks/_relay_kinds.sh`) and each journal under `.loom/work`; `loom map --impact` on the writer. No writer and no reader outside tests means delete.
5. Tests that pin deleted text: `rg` the removed sentences in `loom/src/orchestrator/signals/tests_*.rs`, `*_contract_tests.rs` and `loom-hooks/tests/`. `cargo test --no-run` on the merged tree lists the rest.
6. Which mistakes become checks: read the Prevention line of each topic under `doc/loom/knowledge/mistakes/`. Keep one only if (a) a command over the tree answers it (a search for a retired name, a line count, a registry that must list a file), (b) it recurred at least twice, and (c) it holds in any language. The sample's mechanical classes are stale references and renamed wiring patterns (about 25 findings), the size ledger (7) and a platform-gated helper (1) (`measure-review-findings.md` section e). Read how `loom check --static` and plan acceptance criteria run for a project in another language (`TestRunnerAdapter` and the language adapters under `loom/src/testrun/`, the static gates under `loom/src/verify/completion/static_gates.rs`) and express each check through that path. Unverified: how a project in another language configures its static gate.

#### Inventory so far

All expected; confirm after the merges.

| Becomes dead | Orphaned by | Where it lives | Check after merge |
| --- | --- | --- | --- |
| Remaining check-timing refusals in `verify_timing.rs` | 1 | `loom/src/commands/verify_timing.rs` (372 lines at eb75f61ec) | the worker-out refusal stays; the rest |
| Doctrine on when to run `loom check`, exit 3, `--force` after rounds, "one full check beside the final review" | 1 | orchestration skill, template Rule 4, signal text | plan 1 rewrites; confirm none survives |
| "Copy the repo's FULL canonical gate VERBATIM" and cargo-only scoping examples | 1 | `skills/loom-plan-writer/references/verification-rules.md`, `SKILL.md` | plan 1 rewrites; confirm |
| `loom request status` as a dispute step | 1 | skill, template, hooks, signals | command stays; sentences go |
| Kept-pass ledger, vouching, `criteria_kept` | 1 | code deleted by plan 1; knowledge and doctrine mentions | sweep doctrine and knowledge |
| Stage Necessity Test, "STAGES ARE EXPENSIVE", token-only merge rule | 1 | plan-writer `SKILL.md`, `references/stage-sizing.md` | plan 1 rewrites |
| "codex writes first implementations only" | 1, 4 | template Rule 7, orchestration skill, `codex_native.rs`, knowledge | plan 1 states the ladder; plan 4 applies it in code |
| Counted full-change review rounds | 2 | `verify/review/`, Rule 4 text | confirm |
| Shell-token test guard and its doctrine | 2 | `hooks/guard/verify/**` deleted by plan 2; preamble and template text | sweep doctrine |
| Pass cache, if plan 2 deleted it | 2 | `verify/criteria/cache*.rs`, `--no-cache` text | depends on plan 2's D2.7 |
| "Two host jobs" text | 2 | signal text, README | plan 2 owns the code |
| Prose worker table parser; foundation-worker and `w0-seams` pattern | 3 | `plan/schema/structural_checks/worker_table.rs`, `references/parallelization.md` | confirm |
| Serial contract handover text | 3 | `references/v2-contracts.md`, contract signal | confirm |
| Integration-verify for single-stage plans | 3 | `references/bookend-stages.md` | confirm |
| Waves, wait leases and routing prose a model followed | 4 | orchestration skill Rules 6 and 7, `signals/format/budget.rs` pressure sentence | doctrine; code if plan 4 leaves it unread |
| Fixed caps text (the fixed native cap of 6 per stage) | 4 | signal text, README | plan 4 owns the code |
| `loom-lead-engineer` agent body | 4 | `agents/` | confirm whether plan 4's exceptions still spawn it; the logic prober stays (review runs beside it) |

#### Proposed shape

Depth two: `inventory`, then four stages side by side (width four), then `integration-verify` and `knowledge-distill`. Nothing here needs shared signatures, so no skeleton stage.

- `inventory`: one worker on `sonnet (why: deciding that nothing reads a hook, a record kind or a sentence means reading behaviour)` writes the confirmed table to `doc/plans/briefs/cleanup/inventory.md` from the ground-first searches. Every later stage reads it.
- After it, side by side: `delete-code` (workers split by territory: host_verify, adjudication, hooks, plan schema; each owns its files and the tests that pin them), `delete-doctrine` (one row per surface it owns: the orchestration skill, the plan-writer references, the agents, the signal text; `haiku` or `codex terra`, mechanical once the inventory lists each sentence), `worker-doctrine` (owns the template, `CLAUDE.md.template`, alone; one worker above the floor, why: wording under byte ceilings and pinned literals) and `checks` (one floor-lane row per check, each test its own contract).
- Each doctrine surface has one owner, as in plan 1 (rule 2 of `doc/plans/briefs/tail-and-shape/common.md`): the template belongs to `worker-doctrine` and `delete-doctrine` owns no part of it, so no path is in two stages that run side by side. Code workers report sentences they falsify.

#### Traps

- Read `doc/loom/knowledge/mistakes/refactor-stragglers.md` ("Parallel Deletion Stages: Straggler Files Outside Assignment Tables", "Registering a New Global PreToolUse Hook Has a Fourth Site", "Stale References After Field Removal", "Source vs Installed") and `mistakes/doctrine-and-acceptance.md` ("After Landing a Doctrine, Grep for the Phrasing It RETIRES", "An Exception Must Live in Every Block That Gets COPIED"). After a deletion, compile the tests as well as the build (`cargo test --no-run` for loom's own code).
- Pinned literals: `tests_size.rs`, `delegation_doctrine_contract_tests.rs`, `tests_doctrine_blocks.rs`, `tests_doctrine_prefixes.rs` (KNOWLEDGE-FIRST is pinned byte for byte to `cache::KNOWLEDGE_CONSUMPTION_CONTRACT`), `tests_guidance_manifest.rs`, `allocation_contract_tests.rs` (Rule 7 must carry the lead's row), `tests_commit_timing.rs`. Moving Rule 7 breaks them by design. Raising or lowering a ceiling is an operator decision, so the plan states the new numbers.
- Literal blocks copied across surfaces (`patterns/doctrine-cross-surface.md`) change in every surface in one worker.
- Installed copies: hooks and templates are embedded in the binary and written to the user's Claude and Codex directories by `loom init`. A deleted hook shows as `obsolete` drift until reinstalled and the daemon restarted (`mistakes/dev-install.md`). Edit repository copies only; no worker runs an install.
- The template also serves sessions outside loom plans (interactive work, the plan writer, Codex). Before deleting a rule, check whether a hook enforces it: `concerns/agent-rule-bending-hardening.md` records which rules are prose only. A hook that re-injects a rule at the point of violation is the guidance (`patterns/hooks-deliver-the-answer.md`); delete a hook only with the prose that repeats it.
- A check added for a mistake must hold for a project in any language: prove it on a fixture that is not Rust.

#### Acceptance

Structural, on any installation:

- `wc -c` of the worker core is at most one fifth of 21,044 B; no surface a worker loads (agent bodies, `_subagent-preamble.txt`, `AGENTS.md.template`) grew.
- `cargo test doctrine_commands` passes, so no doctrine sentence names a command the CLI lacks. `rg -F` finds no retired phrase from the inventory in `skills/`, the templates, `agents/`, `loom-hooks/`, `loom/src/orchestrator/signals/` or `README.md`.
- Every hook file in `loom-hooks/` is named in `loom/src/fs/permissions/constants.rs`, and every registered hook names an event a producer in the tree emits.
- `loom map --find-all` finds a writer for each `DisputeKind` variant and relay kind that remains.
- Bytes of `skills/loom-orchestration/` and of `loom-hooks/*.sh` are smaller than at the start of the plan; the plan's overview records both numbers.
- Each added check fails on a fixture that reproduces its mistake and passes on a clean tree, in one non-Rust fixture as well as one Rust.
- `loom knowledge check` passes, and no knowledge page outside the mistakes files names a deleted file, command or hook.
- Outside tests, the plan deletes more lines than it adds.

#### Not in this plan

New execution behaviour, new hooks, new dispute kinds, a project rule-file format or project-declared checks, removal of the spawn guard or the lifecycle hooks, changes to review dimensions, tooling for the findings that are missing or weak tests (about 9% of the 501 review findings sampled on one installation, 312 from stage reviews and 189 from integration-verify, classes labelled partly by keyword rules judged about 75% accurate) or duplicate helpers (about 5% of the same sample, in its class "unwired, dead or duplicate"; `measure-review-findings.md` (b), (e)), and any reader for old records.

### Size bars

Source: (M), from the operator's goal of a smaller system.

- Plans 1, 2, 4 and 5 each show more lines deleted than added outside tests.
- Plan 3 reports both numbers; it is not required to delete more than it adds, because the deletion of the contract phase it once promised was dropped with the plan-time branch.
- The operator's goal is judged over the whole program after plan 5.

## Seams between the plans

What each plan builds that a later plan extends or deletes.

| Built by | What | Extended or deleted by |
| --- | --- | --- |
| Plan 1 | The results file and the continued run (G1 to G10, as built) | Plan 2 adds `failed_tests` and `failed_only_argv` to 17 adapters, so G4 reaches every recognised runner; plan 2 decides whether the pass cache goes (D2.7) |
| Plan 1 | Contract tests execute in every job that runs the gate; the results cover acceptance criteria only | Plan 2 holds contract tests that passed in a continued check job (D2.8) |
| Plan 1 | Counters per stage, including seconds waited for a slot | Plan 2 exports them and shows the check wait beside the check ceiling; plan 4 adds waits for stages and workers |
| Plan 1 | `gate-autorun`: the quiet predicate over `starts.jsonl`, `lifecycle.jsonl` and the native-unit records | Plan 3's contract writer beside the implementers must count as a writer; plan 4 feeds the predicate from the unit queue |
| Plan 1 | G7 for integration-verify | Plan 3's D3.6 gives the single stage of a one-stage plan the confirming run for its full-suite command; its first run starts as G2 says |
| Plan 1 | `plan-shape`: the shape block, `(why: ...)` on rows, `dependency_why` on deep edges | Plan 3 replaces worker rows with units and moves the reason into the unit's `why`; reuses the printer |
| Plan 1 | The fast slot for assertion-preserving replacements | Plan 3 keeps it for contract repairs after the writer starts beside the implementers |
| Plan 1 | Doctrine: ladders and native escalation applied by the stage session | Plan 4 applies them in code; plan 5 deletes the prose the daemon made unread |
| Plan 1 | Doctrine: what a stage lists as acceptance | Plan 2's doctrine adds the mark for a check that needs a shared service; plan 3's single-stage plans list the full suite in their one stage |
| Plan 2 | The check ceiling and its setting surfaces | Plan 4 puts the worker ceiling and stages at once on the same surfaces |
| Plan 2 | `loom test` as a host job | Plan 4's units run their checks through it; escalation reads its output |
| Plan 2 | Per-file review coverage | Plan 4 queues a review per unit into the same store |
| Plan 2 | Deletion of the shell-token test guard | Plan 5 sweeps its doctrine |
| Plan 3 | Typed units with lane facts, the mechanical mark and the optional `check` | Plan 4 schedules them, picks rungs from the facts and escalates on the `check` |
| Plan 3 | The stage-start claim check (option A) | Plan 4 admits only units whose claims resolved |
| Plan 3 | Regenerated paths | none planned |
| Plans 1 to 4 | Orphaned text, hooks and record kinds | Plan 5 deletes them from a derived inventory |

## Expected effect

Estimates from this installation's recorded durations, for the six plans redrawn at worker level: one installation, 26 completed runs, most of them loom building loom. The tail assumption dominates every figure.

| Shape | Wall-clock against today |
| --- | --- |
| Chains merged where stages share files | 1.3 to 2.2 times faster |
| Skeleton, then stages side by side (plan 1 doctrine) | 1.1 to 1.7 times faster with today's tail; more as the skeleton absorbs shared files |
| Units scheduled by what they wait for, one tail (plans 3 and 4) | 1.6 to 2.8 times faster; 3.6 to 6.8 on the deepest chain |
| The same with the gate rule of plan 1 | not measured; the tail is 45% of a stage and half of integration-verify |

Measurements of 2026-12-20 that bound the gate rule's effect on this installation:

- In the plan running that day, 14.4 of 51.9 minutes of gate time (28%) executed criteria that had already passed in the same stage. Under the gate rule those minutes go, except on confirming runs.
- Integration-verify stages with a gate record ran 51 gate jobs, 23 of them failing, in 6 hours 57 minutes. Under the gate rule each failing job is followed by a continued run of what failed, and the stage ends with one confirming run.
- The one fix on record changed 54 lines in 3 test files and was followed by a 470-second job that executed all 16 criteria.

No figure in this file shows the order of magnitude the first goal names. The figures are from one installation, mostly loom building loom, where a full gate job takes minutes. To know the effect on a project whose suite takes much longer, loom would need, from more than one installation: the duration of first, continued and confirming runs per stage; the number of continued runs per stage; the share of failed checks rerun by name against whole; the size of fixes between runs. Plan 1's counters record these, and plan 2's export is the route by which a user may send them.

## Open decisions

Each is put to the operator before the plan that needs it is written. Nothing else is open.

| Label | Decision | Options | Plan |
| --- | --- | --- | --- |
| 1 | The field list of the statistics export | A proposal is in plan 2's section; whether operating system family, detected languages or stage types may be included | 2 |
| 2 | Who writes a stage's unit list, and when | A: the plan, checked again by code when the stage starts (recommended); B: the stage's agent, when the stage starts | 3 |

### Decisions taken on 2026-12-20

Every decision the operator took on 2026-12-20, with its source: (O) the operator's own words, (R) a recommendation the operator accepted, (M) a consequence drawn from those.

| Subject | Decision | Source | Applied in |
| --- | --- | --- | --- |
| Scope of use | loom serves many languages; every text is stated for any language (P6) | O | Principles, every section |
| The first requirement | Stages stop running all tests all the time for minor defects fixed in seconds | O | Objective, The gate rule |
| Order of work | The five plans run next after `PLAN-agy-support`; sibling plans ignored | O | Status, plan 1 |
| Method | Knowledge first; exploration by subagents, haiku first | O | How to use this file |
| Plan time against stage time | Stage time wins; the skeleton and contracts stay in the run | O | P5, plan 3 |
| Where the full suite runs | Integration-verify only, with the unscoped lint, typecheck and build | O | P4, What a stage lists as acceptance |
| Detail in this file | Maximum detail, for a team of agents | O | this file |
| Verification proportional to the change | P1 | O, R | Principles |
| A passed check is not run again in the attempt | P2 | R | The gate rule |
| No reuse by proof | P3; results keyed on the files a check reads are dropped | R, O | Directions rejected |
| Capacity set by the user | P7 | O, R | Ceilings |
| The gate rule and its deletions | Built in plan 1, in a new `gate-results` stage | R | The gate rule, plan 1 |
| What a stage lists as acceptance | Scoped checks in standard stages; unscoped in integration-verify; examples in several ecosystems | R | that section, plan 1 doctrine |
| Workers of about 30 minutes at most | `dispute-fast-path` workers split; the stage is not | R | The stage pipeline, plan 1 |
| Review beside the probe | The first review round does not wait for the probe report | R | The stage pipeline, plan 1 doctrine |
| Contract writer beside the implementers | Built first in plan 3 | O, R | plan 3 |
| Role of `codex luna` (formerly program question G1) | Mechanical work only: scaffolding, very small and easy unit tests, boilerplate, minor UI layout fixes | O | Lanes and ladders |
| `gpt-6.3-astra` | Reached when lower GPT tiers fail, or on explicit request | O | Lanes and ladders, plan 4 |
| Native escalation | Codex and agy units escalate on their own ladder | O, R | Lanes and ladders, plan 4 |
| Limit of native escalation | Fixes for review findings and later gate failures go to Claude; debugging never to Codex | O | Lanes and ladders, plan 4 |
| Worker ceiling | 6 per provider per plan, changeable in configuration, TUI and web UI | O | Ceilings, plan 4 |
| Check ceiling (formerly O2.2) | A fixed default the user can change: 4 check commands at once across the daemon | O, R | Ceilings, plan 2 |
| Stages at once | `loom run -p` stays the bound, default 4, with setting surfaces | O, R | Ceilings, plan 4 |
| Machine budget (formerly program question G3) | Three ceilings with defaults and waiting figures; no model of the machine; per plan | O, R | Ceilings |
| Concurrent checks | Unit checks at the same time; integration checks one at a time | O | Ceilings, plan 2 |
| No grouping by build lock | Commands that share a lock wait on it by themselves | R | Ceilings, plan 2 |
| Statistics export (formerly program question G2) | Built in plan 2; fields open | R | Statistics, plan 2 |
| Plan 2 reduced | Keeps review per file and `loom test`; adds adapters, export, settings; drops results keyed on input and the moving key | R | plan 2 |
| Input sets (formerly O2.1) | Dropped | O | Directions rejected |
| Plan 1's four pressure-test rulings | They stand | O | plan 1 |
| Plan 1 dependency reasons | New decision D4 with a proposed `dependency_why` key | R | plan 1 |
| Unowned consumer | A warning, which `--strict` fails | R | plan 3 |
| Claude units | Subagents of the stage session (option 2) | O | plan 4 |
| Template outside loom plans | Sessions outside loom plans load the reduced template | O | plan 5 |
| Project-declared mistake checks | None | O | plan 5 |
| Size bars | Plans 1, 2, 4, 5 delete more than they add; plan 3 reports both | M | Size bars |
| This file and the evidence | Committed | O | Evidence |

## Directions rejected, with the evidence

| Direction | Why not |
| --- | --- |
| Results keyed on the files a check reads (declared, inferred or traced), formerly plan 2's input sets and decision O2.1 | Inside one package every check reads the whole package, so a one-line fix reruns everything; it is the third reuse by proof (P3). Dropped by the operator on 2026-12-20. |
| A cache key that moves between worktrees with the content | Built for input-set results; with those dropped and the record bound to the stage attempt, nothing needs a result to move. Dropped on 2026-12-20. |
| A full run of the gate before every stage merges | One more full run per stage for a guarantee integration-verify already gives. |
| A size bound on held results | A threshold would be a number from one installation; the completion checks and integration-verify guard a large late edit. |
| The skeleton and the contract tests at plan time (a plan-time skeleton commit, plan-level contract entries, the stages that would have deleted the contract phase, pinned contract files and built the skeleton at verify time, and the integrity event that would have guarded pinned contracts) | More plan-time work was tried and was worse; at stage time the agent has more information (O). Dropped on 2026-12-20; the contract phase stays and the writer starts beside the implementers. |
| A model of the machine or of build locks | Cores are only part of what bounds a machine, and loom cannot know what a project's tools share (P7). |
| Project-declared mistake checks | Only checks that hold in any project (O). |
| An astra tier reserved for explicit requests only | `gpt-6.3-astra` is also reached when the lower GPT tiers fail (O). |
| A worktree per worker | Every checkout pays a cold setup, in any ecosystem (a dependency install, a virtual environment, a compile), and a checkout per worker pays it once per worker. The operator's constraints (parallel stages, all languages, macOS and Linux, no copies, no worktree pool; `concerns/worktree-build-cold-start.md`) rule out copied build trees and a worktree pool. Stages stay the build shards; workers share a stage's checkout behind the skeleton. |
| Starting a dependent on a reviewed, unmerged dependency | The base selection already handles one such dependency, but every fix round then re-merges into its dependents. The skeleton removes most edges first. Revisit if plans stay deeper than two. |
| A retained stub scaffold as the cure for faulty contracts | In the stage studied the writer did run its tests against stubs: every one failed inside the stub before any fixture was exercised. A setup fault shows only against real code. |
| Accepting a setup repair with no judge | Setup is the scenario. An edit that keeps every assertion can still empty it. |
| Recorded mistakes as checks, as a main lever | About 7% of sampled findings were catchable by a tool. |
| Critical-path minutes in `loom plan verify` | There is no duration model per unit. Depth and width are exact. |
| Pinning the gate's umask | Not pursued: it was not the cause in the incident studied, where the session sandbox's view of the root owner masked the failure. Revisited if a gate failure is traced to it. |
| Claude Code headless mode or the Agent SDK as a worker backend | Rejected by the operator. loom already launches and polices its Claude sessions, and nothing in the requirement needs a new way to start Claude. `doc/evidence/execution-rebuild/facts-headless-claude.md` records what was looked up. |
| A session per Claude unit through the session launcher | The daemon keys live sessions by stage and treats two live agents on one stage as a fault; each unit would also cost a process and a terminal. Plan 4 gives the revisit condition. |

## Added by the authors

Every item marked (M) in this file and every proposal it makes beyond the operator's decisions. The operator may strike any of them; the last column says what a strike changes.

| Item | Where it is stated | Label | If struck |
| --- | --- | --- | --- |
| The adapter method `failed_only_argv`, which narrows the criterion's own command to the failed tests, in place of `select_command` and `single_test_command` | "How plan 1 builds the rule", G4; plan 2, D2.5 | (M) | The continued run builds a fresh command through `select_command` or `single_test_command`, which loses the criterion's package, flags and configuration; go-test and jest names carry no file |
| The results file and its fields: merge base, per criterion the outcome, tree, definition digest, execution identity and how to run again (whole, or up to 50 failed test names), and the last job that executed every criterion with its outcome | "How plan 1 builds the rule" | (M) | Plan 1 keeps its record in another shape; the rule G1 to G10 is unchanged |
| Holding contract tests that passed, in a continued check job, in plan 2 | Plan 2, D2.8; "How plan 1 builds the rule", G3 and G5 | (M), settled by the authors | Contract tests execute in every job that runs the gate, as in plan 1 |
| The departures of plan 1 from the rule as first written: no attempt marker, so results drop at reset, retry, a new worktree and a moved merge base (G1); results cover acceptance criteria only (G3, G5); selected tests still selected from the stage base (G5) | "How plan 1 builds the rule" | (M) | Plan 1 is amended to build the rule as first written, with an attempt marker, results for every check, and selection from the last passing tree |
| A cap of 50 failed tests rerun by name | "The gate rule", G4 | proposed | The continued run reruns however many tests failed, by name, and falls back to the whole command only on the other conditions of G4 |
| The key name `dependency_why` | Plan 1, D4; "Seams between the plans" | proposed | Another key name carries the reason for a deep edge; nothing else changes |
| The key `exclusive` on a criterion | Plan 2, D2.3 | (M), proposed | Plan 2 needs another way to mark a standard-stage check that needs a shared service |
| The mechanical fact (`facts.mechanical`) | Plan 3, D3.1 and D3.2 | (M) | `codex luna` has no eligibility test in verify; plan 4 cannot tell a mechanical unit |
| The `check` field of a unit | Plan 3, D3.1; plan 4, D4.7 | (M) | Escalation has nothing to run for a unit; every unit is judged by its report and the stage's gate |
| The stage-start check | Plan 3, D3.9 and open decision, option A | (M), recommended | Unit claims are checked at plan time only; the operator's second open decision falls away |
| The draft field list of the statistics export | Plan 2, "Decisions the operator must still make" | (M), draft | The operator writes the list from nothing |
| The three adapter stages of plan 2 and their grouping | Plan 2, "Proposed shape", item 2 | (M) | The author of plan 2 groups the 17 adapters another way |
| The capacity-settings stage of plan 4 | Plan 4, "Proposed shape", stage `capacity-settings` | (M) | The settings surfaces for the worker ceiling and stages at once move into another stage |
| A unit enters the other provider at the equivalent rung, never at `codex astra`; a unit whose own ladder is exhausted is an exception and enters no other provider | Plan 4, D4.7; "Lanes and ladders" | (M), settled by the authors | An operator decision is needed on which rung a unit enters when it leaves its provider, and on what happens to a unit whose ladder is exhausted |
| The stub exception of the skeleton stage | "Glossary", "Skeleton stage"; plan 1, E1; shapes of plans 2 and 3 | (M) | A skeleton stage may hold no stub; shared signatures must then merge with real bodies |
| The size bars | "Principles", P8; "Size bars"; plan 3's report of both numbers | (M) | No plan is required to delete more than it adds |
| A review unit counts against the Claude ceiling; a unit's effort comes from the lane table unless a fact of the unit says otherwise | Plan 4, D4.10 | (M), to be grounded | Plan 4 decides both from the tree |
| An integration check takes every slot of the daemon while it runs, so no other check command runs beside it | "Ceilings, concurrent checks and the machine budget"; plan 2, D2.3 | (M) | Integration checks run one at a time among themselves but may share the daemon with unit checks |
| loom's own file paths and symbols in code maps, deletion lists and ground-first pointers | "Principles", P6; "How to use this file", item 10 | (M) | Those sections state loom's own tree in terms free of toolchain names |
| The pass cache deleted if the record answers what it answers | Plan 2, D2.7 | (M) | The cache stays whatever ground question 2 finds |
| The first run of a one-stage plan starts as G2 says; only the confirming run comes from G7 | G7; plan 3, D3.6 | (M) | A one-stage plan's first run follows another rule the operator names |
