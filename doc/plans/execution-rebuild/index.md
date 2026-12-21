# Execution Rebuild Metaplan

This file is the hand-over for a program of five plans that changes how loom verifies and executes plans. It is not a loom plan. A team of agents with no other context writes plans 2 to 5 from it, each when its turn comes, and reads in it what plan 1 is now. The operator asked for maximum detail here, so every plan section carries its evidence, its settled decisions with their reasons, the questions still open, the code it changes, a proposed shape and its acceptance.

How the plans are specified and written:

- Plan 1 is written: [PLAN-tail-and-shape.md](PLAN-tail-and-shape.md), with its briefs under `doc/plans/briefs/tail-and-shape/`. It was revised on 2026-12-20 to the operator's decisions of that day. The section "1. Tail and shape" below states what it now carries.
- Plans 2 to 5 are sections of this file. Each is authored with `/loom-plan-writer` against the tree the earlier plans leave, and only after the operator has answered the decisions its section lists as open. (O, 2026-12-20) The operator then asked for all five to be written that day, at commit 3d7d3271f, while `PLAN-agy-support` was still running: each plan refers to what an earlier plan builds by the name that plan's stage YAML and `common.md` give it, carries a "Before this plan runs" section, and is read again against the tree before it runs. "Seams between the plans" holds the names.
- The operator's decisions of 2026-12-20 are folded into every section. Each settled item carries its source: (O) the operator's own words, (R) a recommendation the operator accepted, (M) a consequence drawn from those, which stands unless the tree contradicts it. A team that finds the tree contradicting an item reports it to the operator and changes nothing on its own.

The evidence behind every figure and decision is in [doc/evidence/execution-rebuild/](../../evidence/execution-rebuild/README.md).

## Status

| Plan | State | Waits on |
| --- | --- | --- |
| 1. Tail and shape | Written. Revised on 2026-12-20; it passes `loom plan verify --strict`. Cross-checked by the team on 2026-12-20 on the five pressure dimensions, against the tree at 3d7d3271f, and against what plans 2 to 5 take from it. Re-read at 30ecfcef1 for the nine files it names that changed since 3d7d3271f: no anchor, signature or pinned literal moved. The re-read found that the statistics schema version had moved to 2 while every archived record is version 1; by the operator's decision of the same day worker r5 of `gate-results` reads version 1 as well. The `/pressure` command was not run since the revision, and the plan is not dry-run: both remain to do before it runs. (The first pressure round, before the revision, found 67 findings, folded in.) | Commit of the plan and its briefs; a dry run from a host shell on the revised plan; a second pressure round on the revised plan. It runs after `PLAN-agy-support`, which is complete; the operator's install of that build remains. |
| 2. Verification core | Written on 2026-12-20 at 3d7d3271f and 62beb743c: `PLAN-verification-core.md`, 55 briefs and the recorded adapter runs under `doc/plans/briefs/verification-core/`; it passes `loom plan verify --strict`. Eleven implementation stages, depth three, width six. Cross-checked by the team on 2026-12-20 against plan 1, the operator's decisions and this file: thirteen findings, all folded in by its author. The `/pressure` command was not run on it. Not dry-run. | Plan 1 merged and installed; then its "Before this plan runs" steps. Nothing open: the operator decided the export's fields on 2026-12-20. |
| 3. Compiled plans | Written on 2026-12-20 at 3d7d3271f: `PLAN-compiled-plans.md`, briefs under `doc/plans/briefs/compiled-plans/`; it passes `loom plan verify --strict`. Eleven implementation stages, depth four. Cross-checked by the team on 2026-12-20 against plan 1 and this file: thirteen findings in a first pass, twelve folded in by its author and one rejected with a reason (a criterion whose runner selects zero tests already fails at the gate); a second pass over the ownership of six stages and the rewritten briefs found no path in two rows and four small mismatches between a brief and its row, which its author fixed. The `/pressure` command was not run on it. Not dry-run. | Plans 1 and 2 merged and installed; then its "Before this plan runs" steps. Nothing open: the operator chose option A on 2026-12-20. |
| 4. Native units and admission | Written on 2026-12-20 (read at 3d7d3271f and 62beb743c): `PLAN-native-units-and-admission.md`, briefs under `doc/plans/briefs/native-units-and-admission/`; it passes `loom plan verify --strict`. Two skeleton stages, seven stages beside each other, one doctrine stage; depth three; 54 units and 98 contracts. Cross-checked by the team on 2026-12-20 against plan 1, plan 3's red rule, the operator's decisions and this file: fourteen findings, all folded in by its author. The `/pressure` command was not run on it. Not dry-run. | Plans 1 to 3 merged and installed; then its "Before this plan runs" steps. |
| 5. Cleanup | Written on 2026-12-20 at 3d7d3271f: `PLAN-rebuild-cleanup.md`, briefs under `doc/plans/briefs/rebuild-cleanup/`; it passes `loom plan verify --strict`. One implementation stage; its members are derived at stage time by listing rules. Cross-checked by the team on 2026-12-20 against plan 1 and this file at 3d7d3271f: sixteen findings, all folded in by its author, two of them in another way than proposed. The `/pressure` command was not run on it. Not dry-run. | Plans 1 to 4 merged and installed; then its "Before this plan runs" steps. |

Whoever writes, runs or merges a plan updates this table and corrects any section the merge made untrue.

On 2026-12-20 the operator asked for plans 2 to 5 to be written now, at commit 3d7d3271f, ahead of the merges of the earlier plans (O). Nothing an earlier plan builds was in the tree when they were written. Each of them therefore carries a "Before this plan runs" section: the earlier plans merged and installed by the operator, the plan and its briefs committed, the marker lines of "The form plan 1's verify requires of plans 2 to 5" (under "Seams between the plans") turned into YAML, `loom plan verify --strict` run again with the installed binary, and the code maps of the briefs read again against the tree.

All five plans are written, pass `loom plan verify --strict` and are cross-checked. After the last code merge of `PLAN-agy-support` (30ecfcef1, two commits past 62beb743c), `main` gave each author the list of files its plan and briefs name that changed since 3d7d3271f, to re-read against that commit. All five are re-read against 30ecfcef1 for the files that changed, each with its fixes, as their authors reported to `main`: plan 1 as its row says (one finding, the statistics schema version, settled by the operator); plan 2 the line count of `web/src/api/schema.ts`; plan 3 a byte figure of the template; plan 4 the `None` arm in `acp/answers.rs`, two sizes and three constants; plan 5 one quoted sentence and its sizes. `PLAN-agy-support` is complete: its knowledge-distill rewrote 49 knowledge files, and the five bundles were checked against those pages. Of 48 mentions 11 had moved, all on `patterns/doctrine-cross-surface.md` (its section "Doctrine Block Cross-Surface Pinning" now names the ceiling constants and states no byte figure) and one sentence of `subagent-hierarchy.md`; each author corrected its own. Plan 1's first precondition is therefore met apart from the operator's install.

Authoring stopped on 2026-12-20 at about 18:24 UTC, when the account reached its weekly limit, and resumed after the limit reset. The plan files and briefs on disk were intact. The plan that was running in the same checkout stalled at the same limit.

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
    - at most about six workers in a stage; past that, add a stage beside it (a rule for shaping stages, whose workers share one checkout; loom sets no limit on how many subagents a session runs);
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
- Each mechanism a plan replaces is deleted in that plan, and plan 5 proves by its listing rules that nothing orphaned remains. Every plan reports lines added and deleted outside tests, per stage; none is required to delete more than it adds (O, 2026-12-20; section "Size bars" under "Plans").

## Principles

Every plan of this program rests on these. Each names its reason.

- **P1. The cost of verifying a change is proportional to the change (O, R).** A stage's checks scale with what the stage touches, never with the size of the codebase. Reason: a stage that edits three files of a large codebase today pays for the whole codebase on every gate run, and the operator measures that cost in hundreds of hours.
- **P2. A check that passed is not run again in the same stage attempt (R).** A rerun continues from what failed. Reason: on 2026-12-20, 28% of the gate time of the running plan executed checks that had already passed in an earlier job of the same stage (section "Evidence and its limits").
- **P3. No reuse by proof (R).** Three designs asked loom to prove that an edit cannot affect a check before skipping it: the pass cache (keyed on every file of the checkout), the kept-pass ledger (the impact gate vouches for each changed file) and this file's former plan 2 (results keyed on the files a check reads). Such a proof needs each language's dependency rules. It works for one runner today, Rust's `cargo test --lib` of a single package, and for none of the other 22 adapters. No design of this program may depend on such a proof. Reason: inside one package every check reads the whole package, so a proof saves nothing where the operator's cost lies, and loom cannot hold the dependency rules of every ecosystem.
- **P4. Whole-codebase checks run in integration-verify only (O).** These are the full test suite and the repository's lint, typecheck and build gates in their unscoped form. Reason: integration-verify runs once per plan on the merged tree and already gives the guarantee a full run gives.
- **P5. Stage time over plan time (O).** A decision that needs the real tree is taken at stage time by the agent that has it. Plan-time work is kept to what must be reviewed before a run: stages, their territory, their acceptance, their workers and lanes. Reason: more work at plan time was tried and was worse; at stage time the agent sees the code its decision depends on.
- **P6. Any language (O).** Every problem, decision and example is stated in terms that hold for any language and runner: a check, a test selection, a full run, a checkout, its dependencies and build output, its test data, a machine, an account's quota. A toolchain name appears in the acceptance commands of a plan that changes loom's own code, or beside a second example from another ecosystem. (M) loom's own file paths and symbols may also stand in code maps, deletion lists and ground-first pointers, because those describe loom's own tree; this sentence is the authors' addition to the operator's rule. Before a verification design is settled, walk it through a single-package project in another language and state what a one-line fix reruns there. Reason: loom drives hundreds of projects in many languages; a design argued from loom's own build was wrong twice.
- **P7. Capacity is set by the user (O, R).** loom keeps no model of a machine (cores, memory) and no knowledge of what a project's tools share inside a checkout. It offers ceilings with fixed defaults (stages at once, check commands at once) and a count of workers per provider that is off by default, each changeable in loom's configuration, the TUI and the web UI, and it shows what each cost in waiting. Reason: cores are only part of what bounds a machine, and loom cannot know which locks, ports or databases a project's tools share.
- **P8. Each mechanism a plan replaces is deleted in that plan (O, 2026-12-20).** Plan 5 proves by its listing rules that nothing orphaned remains, and every plan reports lines added and deleted outside tests, per stage. This principle once read "a smaller system at the end of the program than at its start" and carried a bar per plan (each deletes more than it adds). The bars were the authors' derivation from the operator's goal; measured on 2026-12-20, three of the four plans bound by them failed them, and the operator dropped them: meeting them would have cut things the operator asked for. Reason for the rule that stays: mechanism built to compensate for a missing rule (the kept-pass ledger, the vouching, the check-timing refusals) is what made loom slow and hard to change.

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
- **Ceiling.** A user-set upper bound. Stages at once and check commands at once have fixed defaults. A count of workers per provider is a user setting that is off by default (O, 2026-12-20).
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
| **Throttle avoidance, and ceilings the user sets** | Every ready unit starts: no provider has a default limit on its workers. A throttle or overload response backs a provider off and it grows back; quota headroom shifts new units to a provider with more room and stops none. Two ceilings have fixed defaults, changeable in configuration, TUI and web UI: stages at once 4, check commands at once 4. A count of workers per provider is a user setting, off by default. loom shows what each limit cost in waiting. | `--max-parallel 4` as the only knob; the fixed native cap; `DEFAULT_SLOTS = 2`; the pressure sentence | 2, 4 |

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
- `rg -n 'KeptPasses|VouchSlot|selection_closed|selection_equivalent' loom/src web/src` prints nothing, and `criteria_kept` remains only as the key the statistics reader accepts from a record written before plan 1.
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
- **Leaving a provider (O, 2026-12-20: shift, never stall).** The daemon watches each provider's remaining allowance. When a provider's used share of a quota window passes a threshold, new units that another licensed provider can do go to the provider with more room, at the equivalent rung and never at `codex astra`. Work is never held back for that reason: a unit no other provider can take starts where it was planned. Review and fix units stay on Claude. (M) A unit whose own ladder is exhausted is an exception (plan 4, D4.9) and enters no other provider.
- **Reasons above the floor.** A row or unit above the floor states why (plan 1, decision D2).

## Ceilings, concurrent checks and the machine budget

Source: (O, R), the operator's decisions of 2026-12-20, as the operator corrected them the same day. This section read "workers per provider per plan: 6" and labelled it (O); the operator rejected that reading on 2026-12-20: "We cannot limit claude to just 6 subagents. We need much more than that. [...] we should be aiming NOT TO GET THROTTLED. [...] The goal is to increase performance, not handicap our loom execution!"

- **Two ceilings with fixed defaults, and no default limit on workers**, each setting changeable by the user in loom's configuration, the TUI and the web UI:

  | Ceiling | Default | Today | Built in |
  | --- | --- | --- | --- |
  | Stages at once | 4 | `loom run -p`, default 4 (`max_parallel_sessions: 4` in `orchestrator/core/orchestrator.rs:71` at eb75f61ec) | plan 4 adds the setting surfaces |
  | Workers per provider | none: a user setting per provider, off by default (O) | 6 native units per stage (`native_worker/ids.rs::MAX_ACTIVE_PER_STAGE`); Claude subagents uncapped | plan 4 drops the native cap of six and adds the three settings |
  | Check commands at once, across the daemon | 4 | 2 host jobs (`host_verify/runner.rs::DEFAULT_SLOTS = 2`) | plan 2 |

- **What holds work back is throttle avoidance (O).** Every ready unit starts, and no default of this program holds back work loom would start at 3d7d3271f (Claude subagents have no count cap there; native units have six per stage). Per provider, headroom in its rate-limit and quota windows is the leading signal: it shifts new units to another licensed provider with more room and stops none. A throttle or overload response is the lagging signal: it backs that provider off, and the provider grows back as its units end cleanly. What bounds the right level, in the operator's words: throttling and rate limits, the weekly allowance, the machine.
- **Who creates Claude subagents (O).** "Only the main stage agent OR a lead-engineer that the main stage agent has spawned can create subagents." Worker agent types stay leaves, read-only helpers included. Claude Code runs as many subagents as the work needs.
- **Subagents of Codex and agy workers (O).** A Codex or agy worker may have subagents of its own, and they may write code inside the unit. The stage's main Claude agent is told that they did and what they changed, Claude reviews all of it, and their tokens are in loom's accounting. They are enabled only for a provider that reports what its children did and their tokens in a form loom counts; for any other provider they stay off, with the reason recorded and shown. Plan 4 builds it.
- **Per plan.** Limits and backoff are per plan ((M), plan 2: the check ceiling is per project). Throttle backoff shares one account between plans without coordination. A budget shared by every plan on one machine is not built.
- **Waiting is shown.** loom records, per run, how long ready stages, ready workers and check commands waited for a slot, and shows the figure beside each setting. That is how the right level is found per machine and project.
- **Concurrent checks (O).** Unit checks may run at the same time. Integration checks may not. loom tells them apart by stage type: a standard stage's checks are unit checks; integration-verify's checks are integration checks and run one at a time. (M) An integration check takes every slot of the daemon while it runs, so no other check command runs beside it. A standard-stage check that needs a shared service (a database, a port, a device) is marked in the plan and then runs alone: it takes every slot.
- **No grouping by build lock.** Two commands that share a lock wait on it by themselves. loom does not know which locks a project's tools take, and does not try to.
- **For plan authors**, in terms every project has: a stage owns one checkout and everything a project keeps in it (installed dependencies, build output, caches, test data), and its workers share that. Add a worker when pieces can share a checkout. Add a stage when they would fight over it (a port, a test database, a generated file), or past about six workers. This shapes stages; it is no limit on how many subagents a session runs.
- **A worktree per worker stays ruled out** by the operator's constraints recorded in `doc/loom/knowledge/concerns/worktree-build-cold-start.md` ("Constraints set by the operator": parallel stages, all languages, macOS and Linux, no copies, no worktree pool). Every ecosystem pays a cold setup per checkout: a dependency install for JavaScript, a virtual environment for Python, a compile for Go, Rust and C++.

## Statistics

Source: (R), the operator's decisions of 2026-12-20.

- **Counters recorded from plan 1**, per stage:
  - runs by kind: first, continued, confirming, forced and answered from the record;
  - checks held, and checks answered from the record;
  - reruns by name against reruns whole, with the number of tests rerun by name;
  - seconds spent running again checks that held a pass (zero outside confirming and forced runs);
  - seconds a job waited for a slot.

  `criteria_kept` goes as a counter; the web schema changes with it. (O, 2026-12-20) Archived records from before plan 1 stay readable: the reader accepts and ignores the retired key and the new counters take a default when absent. Such a record shows zero for every new counter because they were never recorded; `GateStats::has_run_classes` tells it from a recorded zero (it counted runs and no run class), and plan 2's export and waiting figure leave its new counters out. (O, 2026-12-20, a second decision) The exception covers schema version 1 as well. At 30ecfcef1 `plan_stats::record::SCHEMA_VERSION` is 2 (raised from 1 by `PLAN-agy-support`, which also made the array `WorkingStats.agy` required) and the readers refuse every other version, while the operator's archive holds 26 records, all version 1. Plan 1's worker r5 makes `PlanStatsRecord::from_json` and the archive reader accept versions 1 and 2, gives `agy` a default filled with zeros, and hands the record on in the current shape at the current version, so the web schema stays strict; no file is rewritten on read and the build writes version 2 only. Every other version stays refused.
- **Why.** On 2026-12-20 the statistics could not say which runs were full, 18 of 26 integration-verify stages carried no gate record, and no report had measured how small the fixes between runs were.
- **A statistics export, in plan 2.** One command writes a numbers-only file from the statistics loom already keeps. loom has no upload code; the user sends the file if they choose. It is the only route to evidence beyond one installation. Names of plans and stages, paths, commands and prompts never leave the machine. The fields are decided (O, 2026-12-20): the draft list of plan 2's section, plus the operating system family, the languages loom detected, and the stage type standing in for each stage's name. (M) The file is numbers plus strings from closed sets: no free-form string leaves the machine: every string in the export is a member of a closed set compiled into the binary (operating system family, language, stage type, stage status, lane, tier), and a value outside its set is written as that set's fixed `other` member or refused.
- **Waiting figures, in plan 4**, for ready stages and for units that a backoff or a user-set limit held, beside those settings. (O) The tokens of the subagents of Codex and agy workers join loom's accounting, which touches plan 2's statistics record and export fields.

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

The plan file holds the worker rows, their lanes and the contract counts. This section does not repeat them. On 2026-12-21 the operator restaffed plan 1 onto codex and agy (sol and neon for the substantial pieces, terra and helium for the rest; Claude keeps fixes, review, the probe and the bookends).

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
- `doctrine`, decision E3, amended the same day while plans 2 to 5 were written: `common.md` and block N of `doctrine/blocks.md` said a unit leaves its provider when its ladder is exhausted or the provider has no room. They now say what "Lanes and ladders" and plan 4's D4.7 say: a unit leaves its provider only when the provider has no room, and one that fails at the top rung of its ladder is an exception and enters no other provider.
- Consistency pass of the same day, each defect grounded against the tree at 3d7d3271f first; no decision changed. Doctrine: every phrase the eight doctrine contracts require is now carried verbatim by a replacement text (the ladder sentence reads "goes one rung up on its own provider"; block A lands in the plan-writer skill as well as in `verification-rules.md`; the review-loop step 0 is given as text), `dependency_why` gets rows for `plan-template.md`, `authoring-detail.md` and the README's Stage Fields table, and the stage says why `AGENTS.md.template`, the subagent preamble and the other agent files have no row. `gate-results`: `tests_child.rs` and `tests_child_reuse.rs`, whose cached-pass tests a held result changes, belong to worker r3; the conditional files `results_facts.rs` and `child_results_name.rs` are in rows and in `files:`. `integration-verify` measures lines added against deleted outside tests and records both numbers. Wording that disagreed between prose, YAML and briefs is aligned to the briefs (the integration-verify gate starts one quiet period after its session, the Stop hook has four bounds, the Tier check reads the first table of a description).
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
- The mechanisms the plan replaces are gone (the kept-pass ledger, the vouching, the three check-timing refusals, the grouping warning), and the plan reports lines added and deleted outside tests (O, 2026-12-20: no size bar).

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

The gate rule and its record (plan 1); contracts, the freeze and disputes (plan 3), except the hold of contract tests that passed (D2.8); the plan schema, except the mark for a check that needs a shared service; who launches workers and the worker ceiling (plan 4); the confinement profile, umask included (see "Directions rejected"), in every respect but one (O, 2026-12-20): under the gate's confinement a stage worktree's `.claude/`, `.loom/` and the `loom test` request directory are read-only for every host job, on Linux and macOS. Read at 3d7d3271f: `confine_protected::protected` returns nothing for a stage worktree and the whole tree is bound writable, so a criterion or test command, which runs agent-written code, could plant project settings the next session loads or forge an entry in the request directory; the session sandbox and the native boundary already deny those paths; the impact-selected tests as a completion check of their own.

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
  - A new top-level command hands one command to the daemon through one channel for every lane (O, 2026-12-20): a per-stage request directory that the worker's sandbox or boundary can write and the daemon reads without following links, with the result under the stage's verification records. There is no relay kind: a native unit's boundary holds no session or stage identity and no relay code, so the ticket relay cannot carry a Codex or agy unit's request (read at 3d7d3271f), and this plan must serve those lanes. The daemon runs the command as a host job of a new `JobKind` in the caller's stage worktree, with the gate's confinement, stage cache and environment, and the command prints its output and exit code.
  - It takes a check-command slot like any check command, and never supersedes, joins or waits behind a gate job. Its result is no gate record. Plan 1's daemon tick waits while the stage has any live job record (`host_verify/submit_quiet.rs`: `live_job`, `submit_if_idle`) and `record_gate_run` reaches every terminal job, so the test job stays out of the stage's gate slots and of the gate history, or this plan changes both.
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
- **D2.6 The statistics export (R).** One command writes a numbers-only file from the statistics loom already keeps. loom has no upload code; the user sends the file if they choose. Names of plans and stages, paths, commands and prompts never leave the machine. The field list is decided (O, 2026-12-20) and stands under "Decisions the operator must still make" below: numbers, plus strings from closed sets ((M): no free-form string leaves the machine: every string in the export is a member of a closed set compiled into the binary (operating system family, language, stage type, stage status, lane, tier), and a value outside its set is written as that set's fixed `other` member or refused). Reason: problem 9; it is the only route to evidence beyond one installation.
- **D2.7 The pass cache, if it no longer answers anything (M).** Ground question 2 decides. If, after plan 1, the record answers every request the pass cache answers inside a stage attempt, and no job outside one needs the cache, this plan deletes `verify/criteria/cache*.rs` with `--no-cache` and its tests. If not, the cache stays and the plan states what it still answers. Grounded on 2026-12-20: the cache stays. Plan 1's record takes its execution identity and its contract digest from these files (`ExecutionIdentity`, `contract_and_execution_digests`) and its forcing from `CachePolicy`, and the line it prints for a recorded completion names `loom stage complete <stage> --no-cache`: a deletion first moves those three out of the cache files and keeps a forcing flag on `loom stage complete`.
- **D2.8 Contract tests that passed are held in a continued check job (M, settled by the authors; it is no operator decision).** Plan 1 holds acceptance criteria only, and the stage's contract tests execute in every job that runs the gate, because in plan 1 the code that runs contracts (`verify/contracts`) is owned by `gate-evidence`. A continued check job holds a contract test that passed on the recorded tree, with its contract digest and execution identity unchanged, and executes the contract tests that failed or have no result. Completion and `--contracts` still execute every contract test on the committed tree, as the freeze requires. The result goes where plan 1's results file keeps acceptance results, or in a sibling record under the same lock; ground question 1 decides which. Reason: a contract test is a check like any other, and a one-line fix should not run the passed ones again. Deletes: nothing.

#### Decisions the operator must still make

None. Decided on 2026-12-20 (O):

- **The field list of the statistics export.** The draft list ((M)), drawn only from what `plan_stats` keeps: loom version; per plan, the number of stages by type and the wall time; per stage, the phase durations, gate jobs by kind, checks executed, held and returned from the record, seconds executing checks that held a pass, failed tests rerun by name against criteria rerun whole, seconds waited for a slot, review rounds, workers by lane and tier; per run, the three ceilings in force. To it the operator added the operating system family, the languages loom detected, and the stage type standing in for each stage's name. Names of plans and stages, paths, commands and prompts never leave the machine.

#### Ground first

1. **What did plan 1 merge?**
   - Look: the record's module and its store under the work directory, `host_verify/submit_quiet.rs`, the gate-autorun tick under `orchestrator/core/`, the counters in `plan_stats/`, and the gate sections of `PLAN-tail-and-shape.md`.
   - Also look: what a new request does to a running job of the same stage once `gate-autorun` has merged; the results file's type and how `verify/contracts` runs a stage's contract tests after `gate-evidence` has merged.
   - Decides: where concurrent checks plug into the job, which plan-1 contracts this plan touches, what a new request does to a running job, and where D2.8 keeps the result of a held contract test.
2. **Does the pass cache still answer anything the record does not?**
   - Look: the callers of the cache lookup and store (`verify/criteria/runner.rs:202-226` at 561e89f03), jobs that run outside a stage attempt (`loom check` outside a stage, the dry run's checkout under `commands/plan/verify/dry_run*`), `verify/contracts/completion.rs::judge_cached` (in `verify/contracts/completion_judge.rs` after plan 1), and the cached passed-test names.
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
| Contract run (D2.8) | `verify/contracts/{completion,completion_judge,store}.rs` and the job path that calls them (`host_verify/child_contracts.rs::record_check`) | `judge_cached`, the contract digest | `verify/contracts` tests, `loom/tests/` contract files |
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

1. `verification-skeleton`, alone at the first level with the adapter stages beside it. It pins and merges: the `JobKind` variant for `loom test`, its request and result types and their store, with the clap entry; the per-file coverage function in `verify/review` (proposed: `fn due_files(rounds: &[ReviewRound], current: &ChangeFingerprint) -> Vec<String>`); the check-ceiling configuration key and the slot type the runner and host jobs share; the criterion's exclusive mark in the plan schema; the export command's entry; module lines. No behaviour beyond types, registrations and stubs that compile; each stub fails loudly when called and names the stage that replaces it, and the plan's integration-verify lists a check that none remains ("Glossary", "Skeleton stage").
2. Three adapter stages at the first level, depending on nothing, one unit per adapter on a floor lane:
   - `adapters-scripted`: bun-test, mocha, node-test, minitest, rspec, unittest;
   - `adapters-jvm-php-dotnet`: gradle, maven, sbt, phpunit, pest, dotnet-test;
   - `adapters-native-mobile`: ctest, dart-test, flutter-test, swift-test, mix-test.

   Each unit owns its adapter file, a new parser submodule where the file is near the cap, and its fixture directory. The shared fixture list in `testrun/failed_tests.rs` is owned by one unit of one stage, which ground question 7 names; the other units add their tests beside their adapter.
3. After the skeleton, side by side:
   - `review-coverage`: `verify/review/**`, `commands/hook/review_*`, `commands/stage/review_status.rs`; D2.1.
   - `worker-tests`: `commands/test.rs` (new), the request directory and the daemon's reader of it, `host_verify/{submit,pending,store/slots}*` and a new child module for the test job (no file under `relay/` or `inbox_drain/`: the request does not travel by relay), `hooks/guard/verify/**`, `hooks/guard/registry/interest.rs`, the two hook registrations; D2.2.
   - `check-concurrency`: `verify/criteria/runner.rs` with any module extracted from `confine.rs`, `host_verify/runner.rs`, and `verify/criteria/cache*.rs` if D2.7 deletes them; D2.3. It also owns the contract-run code under `verify/contracts` for D2.8, because it already changes what a check job executes.
   - `check-settings`: the configuration key, the TUI and web settings for the check ceiling with the waiting figure; D2.4.
   - `stats-export`: the export command and its reader over `plan_stats/`; D2.6.
4. `doctrine` after all of them, owning every text surface: the preamble's "Run the tests for the code YOU wrote" block becomes `loom test`; the review-round sentences; the plan-writer's guidance on marking a check that needs a shared service; any text naming two host jobs.

The `doctrine` stage comes after every stage above, so the plan is three levels deep: `doctrine` carries a reason for each of its edges (plan 1, decision D4): what it needs from that stage's finished work, behaviour its tests call or output its text quotes.

Width: five after the skeleton, plus three adapter stages at the first level. Stages beyond the stages-at-once ceiling wait their turn; the plan states the `loom run -p` it expects.

(M, as the plan was written on 2026-12-20; where it differs from the wording above.) `review-coverage` stands at the first level beside the skeleton and the three adapter stages, and `due_files` is built there, so the skeleton does not pin it. A sixth first-level stage, `gate-boundary`, holds the read-only control directories of every host job (worker `protected-dirs`, `opus`) and the deletion of the shell-token test guard (worker `guard-removal`, `haiku`). Behind the skeleton stand `worker-tests` (which also depends on `gate-boundary`), `check-concurrency`, `check-settings` and `stats-export`. `doctrine` depends on `review-coverage` and on those four; integration-verify also depends on the three adapter stages directly. Depth three, width six, eleven implementation stages. D2.8 keeps a held contract result in `results.json` under the key `contract:<id>` and edits `host_verify/child_results.rs`, `host_verify/child_contracts.rs` and `verify/contracts/completion.rs`. The read-only control directories of every host job (O) are worker `protected-dirs` of `gate-boundary`. The export adds two optional record fields, `StageStats.review_rounds` and `PlanStatsRecord.languages`, with no schema version change. Its doctrine raises the orchestration skill's byte ceiling by about 1.3 KB. Three stages estimate above ninety minutes, each with what was weighed in the plan: `review-coverage` 115, `check-concurrency` 110, `worker-tests` 100.

Lanes:

- Adapter parsers: `codex terra` or `haiku`.
- Deletions with their tests: `haiku` or `codex terra`.
- CLI and scaffold lists: `codex terra`; the drain of the request directory, the job child and the confinement: `opus`, each with its reason in the plan (they read and run what any worker of the stage can plant).
- Settings surfaces: `haiku`.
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
- An export field that is a string can carry a name; no free-form string leaves the machine: every string in the export is a member of a closed set compiled into the binary (operating system family, language, stage type, stage status, lane, tier), and a value outside its set is written as that set's fixed `other` member or refused; a test seeds plan, stage, path and command sentinels and asserts none appears.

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
- The export of a fixture run contains numbers and members of the closed sets only (operating system family, language, stage type, stage status, lane, tier), a value outside its set written as `other` or refused, and none of the seeded sentinel strings.
- No stub of the skeleton stage remains: a search for the marker its stubs share prints nothing.
- `cargo test --manifest-path loom/Cargo.toml --test maintainability` passes: no production file over 400 lines.
- The plan reports lines added and deleted outside tests; it is not required to delete more than it adds (O, 2026-12-20).

#### Not in this plan

Results keyed on a check's input set, and a cache key that moves between worktrees: dropped on 2026-12-20 (see "Directions rejected"). The ledger and vouching deletion (plan 1). The contract writer beside the implementers (plan 3). Failure attribution labels and the assertion-level freeze are in no plan of this program: they belonged to the plan-time branch that was dropped on 2026-12-20. Running checks as units finish, review dispatched per unit, and the worker ceiling (plan 4). Pinning the runner's umask (not pursued; see "Directions rejected"). Recorded mistakes as checks (plan 5).

### 3. Compiled plans

#### What this plan changes

The plan becomes data that code checks, and the contract writer stops making the implementers wait.

- **The contract writer starts with the stage (built first).** It runs beside the implementers, in the same worktree. A commit guard refuses implementer writes to contract and harness paths until the freeze. The serial handover before the stage session goes. A build failure stays an accepted red outcome only for a stage whose contracts had a base to build in.
- **Typed units.** Each standard stage carries typed units in YAML: id, owned paths, brief, what the unit waits for, lane facts, a mark for mechanical work and an optional `check`. The prose worker table goes.
- **Claims resolve.** `loom plan verify` resolves every path and symbol the plan and its briefs name; a changed symbol used in a file no unit owns is a warning, which `--strict` fails.
- **Claims are checked again at stage start (O, 2026-12-20: option A).** When a stage starts, code checks every unit's claims against the tree that stage sees, and holds a unit whose claims do not resolve for the stage session to repair.
- **Regenerated paths.** A plan declares regenerated paths with their command. Stages do not own them; a merge that conflicts only on them regenerates them.
- **One implementation stage, no integration-verify.** Such a plan's single stage carries the full-suite command; its first run starts as rule G2 says, and it takes from G7 the confirming run at completion. Plan 1 gives a confirming run to integration-verify only, so this plan extends `results::classify` (D3.6).

The skeleton and the contract tests stay in the run (O). The branch this file once offered, writing them at plan time, is dropped whole: no `skeleton:` key, no plan-time contract entries, no stage that deletes the contract phase or pins contract files, no plan-time skeleton build, and no new integrity event for pinned contracts. The freeze, its hashes and contract disputes stay, with plan 1's fast repair path. The deletion of about 11,400 lines that branch promised does not happen.

#### What it leaves alone

Who launches workers and picks their lane at run time (plan 4); the gate rule (plan 1); concurrent checks, `loom test` and per-file review (plan 2); the gate's timing and the dispute waits (plan 1); the stage as the unit of worktree, gate and merge; the freeze and disputes, except where the contract writer's start moves.

#### Depends on

Each merged and installed before authoring, because `loom plan verify` on this plan's text runs the installed binary.

- `PLAN-agy-support`: the lane vocabulary includes `agy helium` and `Implementer::Agy` exists.
- Plan 1: its `plan-shape` stage prints depth, width and each edge's shared files, enforces `(why: ...)` on worker rows and reasons on deep edges (D4). This plan replaces those rows with units and reuses that printer. Its `dispute-fast-path` stage provides the fast slot for assertion-preserving replacements. Its `gate-autorun` stage starts a stage's first run when the last writing worker has returned (G2); the single stage of a one-stage plan takes that, and from G7 the confirming run at completion (D3.6), which plan 1's `results::classify` gives to `StageType::IntegrationVerify` only. The tick (`orchestrator/core/gate_autorun.rs::autorun_stage`) stays idle while a standard stage has contracts and no freeze record; with the writer beside the implementers the freeze comes later, so D3.8 says what that test becomes.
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
  - Deletes: the worker table, `worker_table.rs` (261 lines at eb75f61ec) and `worker_table_tests.rs` (234), and plan 1's Tier-cell parsing, which becomes a field check: `structural_checks/worker_table/tier.rs` with `tier_tests.rs`, `check_worker_tiers` and `worker_tier_counts`. `TierCounts` in `PlanShape.workers` and the `Workers:` line of the shape block are then fed from units, and the four contracts of `loom/tests/plan_shape_contracts.rs` that pin worker rows go or are rewritten over units, which raises test-integrity events in the stage that does it.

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
  - (M) The stage's first run starts as rule G2 says, when its last writing worker has returned; continued runs follow G3 and G4. From rule G7 it takes the confirming run at completion, one run of every check on the final tree, for the full-suite command. Plan 1's `results::classify` returns `Confirming` for `StageType::IntegrationVerify` only, so the `single-stage` stage owns the change to `host_verify/results.rs`.
  - Deletes one stage session and its review rounds per such plan. Knowledge-distill stays.
- **D3.7 No compatibility.** A version 2 plan without `units` fails verify; no reader for worker tables, no alias. (O, 2026-12-20: "loom plan verify should reject them, but we should offer a 'migration' utility, if possible." Verify rejects an old-form plan as this decision says, and plan 3 offers a migration aid that turns a plan's worker tables into units where that is mechanical and reports what the author must add where it is not; the order between workers is never guessed. The operator asked whether the aid could be a skill. (M) for the form, which grounding supports (a command would leave every converted stage failing verify for the order between workers, and 26 of 66 tables sit in prose a command would not read): the aid is a skill reference, `skills/loom-plan-writer/references/converting-worker-tables.md`: no command and no worker-table reader in the binary, and verify's error for a standard stage without units names `/loom-plan-writer`, that file and `loom install-assets` (plan 3, decision V6; stage `units-verify` now estimates about 105 minutes on its critical path). It is the operator's exception to the rule against migration routines, for plan files only.)
- **D3.8 The contract writer starts beside the implementers (O, R; built first).**
  - The contract writer starts with the stage, beside the implementers, in the same worktree.
  - A commit guard refuses implementer writes to contract and harness paths until the freeze.
  - The serial handover before the stage session goes: no implementer waits for `ContractPhaseFinished`.
  - A build failure leaves the accepted red outcomes only for a stage that has an implementation-stage dependency: its skeleton merged first, so its contracts could build at the base. A first or single stage has no base in which its contracts could build, and keeps `build_failed` as red (ground question 1 confirms). How the freeze proves red for a stage with a base is also ground question 1.
  - (O, 2026-12-20) The red proof of a contract written beside the implementers runs in a second checkout of the stage's base, shared between stages that start from one commit where grounding shows that sound and reusing tool-native caches where it can; otherwise one per stage with contracts. Reason, read at 3d7d3271f: the freeze refuses changed paths outside contract files and binds the whole tree digest, so red cannot be proved in a worktree the implementers are writing in. Result of the grounding: sharing a base checkout between stages was found unsound (plan 3, decision F1), so the red proof uses one checkout per stage with contracts, the fallback this decision names.
  - Reason: problem 1 and 2; principle P5.
  - Deletes: the serial handover in `core/event_handler/contract_phase.rs`, and `build_failed` from the red outcomes for stages with a base.
- **D3.9 The stage-start check (O, 2026-12-20: the operator chose option A; the design below is (M)).**
  - When a stage starts, code checks every unit's claims (D3.3, D3.4) against the tree that stage sees, and holds a unit whose claims do not resolve for the stage session to repair; the other units start.
  - Reason: principle P5; it adds no model step to every stage.
  - Adds: a held state per unit and a repair command or signal for the session.

#### Decisions the operator must still make

None. Decided on 2026-12-20 (O): option A. The question and its two options, as they were put:

**Who writes a stage's unit list, and when.**

- **Option A (chosen, O): the unit list stays in the plan, and code checks every unit's claims again when its stage starts.** At stage start, against the tree that stage sees, the daemon runs the claim checks of D3.3 and D3.4 over the stage's units (D3.9). A unit whose claims do not resolve is held, and the stage session gets the failures to repair (amend the unit's paths or symbols, then release it); the other units start.
  - Keeps: the review of workers and lanes before a run, which the operator reads today; plan 4's daemon reads units that exist before the stage starts.
  - Costs: a few seconds of code per stage start; no model step. Adds the hold-and-repair path (a held state per unit, a repair command or signal for the session).
  - Applies principle P5 without adding a model step to every stage.
- **Option B (not chosen): each stage's agent writes its unit list when the stage starts.** The plan keeps stages, territory, acceptance and a lane budget; the stage's main agent writes the units against the real tree, and the checks run on that list.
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
   - Look: `orchestrator/core/merge_handler/resolver_spawn.rs` and `landing.rs` for whether the stage worktree still exists at landing.
   - Decides: whether D3.5 reuses the stage worktree or needs a temporary checkout and its cold setup.
5. **How are symbols named in briefs?**
   - Look: sample ten briefs under `doc/plans/briefs/` for backticked qualified names and call forms.
   - Decides: whether D3.3 extracts brief symbols or checks only `creates` and `changes`.
6. **How noisy is the D3.4 scan?**
   - Look: run `rg -w -l <name>` for the changed symbols of two merged plans.
   - Decides: a minimum-specificity rule (qualified names, a per-symbol file cap) so the warning stays readable.
7. **What did plans 1 and 2 merge?**
   - Look: the shape printer (`plan/schema/structural_checks/shape.rs::plan_shape`, `commands/plan/verify/shape_print.rs`), the floor test D2 added (`structural_checks/worker_table/tier.rs::check_worker_tiers`), the `dependency_why` key and `structural_checks/dependency_why.rs`, what is left of `worker_table.rs`; after plan 2, the exclusive mark on criteria and the check ceiling; after the agy plan, the lane names in `Implementers`.
   - Decides: the skeleton's file list and what the units schema reuses.
8. **Does any other surface read the worker table?**
   - Look: `rg -n "Worker table|worker table" skills loom/src loom-hooks`.
   - Decides: the doctrine stage's sentinel list.
9. **For D3.9: where does a stage start?**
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
| Bookends, suite * | `plan/schema/validation/v2_lints/{bookends,contracts}.rs`, `plan/schema/validation_suite.rs` | `check_verify`, `check_distill`, `warn_full_suite_outside_integration_verify` | `tests/v2_lint_bookend_tests.rs`, `tests/validation_suite_tests.rs` |
| Merge * | `git/merge/{mod,index_conflict,tree}.rs`, `orchestrator/core/merge_handler/{resolver_spawn,landing}.rs` | `merge_stage`, `merge_tree_resolving_index` | `index_conflict_contract_tests.rs`, `index_conflict/tests.rs`, `landing_contract_tests.rs` |
| Integrity | `verify/integrity/{mod,count,edits,gate}.rs` | `scan_changes`, `base_test_files`, `shortfall` | `integrity/tests.rs`, `tests_statements.rs`, `lost_contract_tests.rs` |
| Stage start | `orchestrator/core/stage_executor.rs` | `start_ready_stages` | `stage_executor_tests.rs` |

#### Files near the 400-line cap

`host_verify/freeze.rs` 398 and `stage_service/contracts.rs` 398 (at eb75f61ec); `adjudication/verdict_freeze_refusal.rs` 399, `adjudication/prompt/freeze_refusal_evidence.rs` 393, `signals/contract.rs` 385, `verify/contracts/{store,completion,choices_validate,freeze}.rs` 385, 383, 377, 371, `adjudication/prompt/contract.rs` 372, `collection/rust/{chain,targets}.rs` 388, 374, `merge_handler/resolver_spawn.rs` 393, `orchestrator/merge_lifecycle.rs` 385, `verify/completion/mod.rs` 392, `commands/verify_timing.rs` 372 (at `cda059095`). `skills/loom-plan-writer/SKILL.md` is near 400 lines of prose under the doctrine pins.

#### Proposed shape

- **`contract-beside`.** (M, as written on 2026-12-20: the contract writer's start is four stages, `contract-beside`, `contract-freeze` and `contract-guard` behind the skeleton and `contract-liveness` behind `contract-beside`, because it shares the stage record with the skeleton and cannot depend on nothing. With `units-verify`, `plan-claims`, `regenerated-merge`, `single-stage` and `stage-start-claims` the plan is four deep and eight wide at its widest level, with one doctrine stage. Its first stage is named `compiled-skeleton` (plan 4 keeps `units-skeleton`), so no merge pattern of either plan meets the other's. The first wording follows.) It starts with the run, depends on nothing, and no other code stage waits for it: its files (`core/event_handler/contract_phase.rs`, `verify/contracts/{mod,freeze}.rs`, `host_verify/freeze.rs`, `stage_service/contracts.rs`, the commit guard, the contract signal) are disjoint from the rest. D3.8. Split past about six units.
- **`units-skeleton`**, beside it at the first level. Pins `UnitSpec`, `UnitFacts` (with `mechanical`), `RiskClass`, `StageDefinition.units`, `StageDefinition.waive`, `RegeneratedPath` and `LoomConfig.regenerated` (copied onto `Stage` through `PlanIdentity`, as `ratchet_files` is); one shared `is_regenerated(path, &[RegeneratedPath])`; the `VerifyReport` buckets for unresolved claims and unowned consumers; module lines for `plan/schema/units.rs`, `plan_check/claims.rs`, `plan_check/consumers.rs`, `git/merge/regenerated.rs`; the merge call site switched to a resolver that tries the index, then regenerated paths, with a stub body for the second (it fails loudly when called and names `regenerated-merge`, which replaces it; the plan's integration-verify lists a check that none remains: "Glossary", "Skeleton stage"); the held unit state and the stage-start hook point (D3.9).
- **Side by side, each depending on the skeleton alone:**
  - `plan-claims`: `plan_check/**`, `structural_checks*`, deletion of `worker_table.rs`; D3.1 to D3.4.
  - `regenerated-merge`: `git/merge/**`, `orchestrator/core/merge_handler/{resolver_spawn,landing}.rs`; D3.5.
  - `single-stage`: `plan/schema/validation/v2_lints/{bookends,contracts}.rs`, `plan/schema/validation_suite.rs`, `verify/completion/complete_verification_v2.rs`, `host_verify/results.rs` (`classify`); D3.6.
  - `stage-start-claims`: the stage-start check and the hold-and-repair path under `orchestrator/core/`; D3.9.
- **Doctrine stage**, after all of them, owns every text surface (plan 1 rule 2): the plan-writer skill rewritten around units, the mechanical mark, regenerated paths and single-stage plans (`SKILL.md` sections 3-6, `references/{plan-template,v2-contracts,bookend-stages,stage-sizing,parallelization}.md`); the contract text for a writer that starts beside the implementers; the orchestration skill's worker-table reading; `CLAUDE.md.template`; the stage signal's rendering of units ((M), as written: that rendering is code in `stage-start-claims`, not doctrine); the pin tests and byte ceilings.
- **Depth and width.** Depth three among implementation stages (skeleton, then four side by side, then doctrine), then `integration-verify` and `knowledge-distill`; `contract-beside` adds no depth. Width four or five at the second level. The `doctrine` stage comes after the stages beside the skeleton, so the plan is three levels deep: `doctrine` carries a reason for each of its edges (plan 1, decision D4): what it needs from that stage's finished work, behaviour its tests call or output its text quotes.
- **Lanes.**
  - Schema types, registrations, deletions with listed files, pin-test ceilings, sentinel rewrites: `haiku` or `codex terra`.
  - The lexical scan and claim resolution: `codex terra`, the brief fixing the matching rule.
  - Regeneration at merge: `opus (why: runs plan-supplied commands under the merge lock; confinement and lock order)`.
  - The contract writer beside the implementers: `opus (why: two agents in one worktree against the one-session-per-stage invariant, and a guard on concurrent writes)`.
  - The stage-start check: `sonnet (why: a held unit must not stall the stage or the gate's quiet predicate)`.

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
6. `rg -n "fn worker_claims|check_worker_table_ownership|fn check_worker_tiers" loom/src` returns nothing.
7. Two fixture stages sharing only a regenerated path print no forcing file in the shape block and raise no overlap warning.
8. A merge test in `git/merge` merges a conflict confined to a regenerated path with no resolver session, and returns the conflict when the command fails.
9. A fixture plan with one standard stage and no integration-verify stage passes `loom plan verify --strict`; `loom plan verify` prints depth 1 for it.
10. A fixture stage whose unit claims a symbol an earlier stage removed is held at stage start with the failure named, and its other units start.
11. `git diff --shortstat <plan base>..HEAD -- loom/src skills` is reported in the plan's overview: lines added and deleted. The plan is not required to delete more than it adds (M).
12. (M, in place of "this plan's own text passes with every worker given as a unit") A contract over real unit blocks of plans 4 and 5, held in this plan's test fixtures, passes `loom plan verify --strict` in the pinned schema. This plan's own file keeps its worker rows: a gate parses the live plan file again with the installed binary, so the plan cannot rewrite its own YAML in the middle of its run.
13. No stub of the skeleton stage remains: a search for the marker its stubs share prints nothing.

#### Not in this plan

Daemon-launched units, admission and the ladder in code (plan 4). Concurrent checks and per-file review (plan 2). Writing the skeleton or the contract tests at plan time, and deleting the contract phase: dropped on 2026-12-20. Starting a dependent before its dependency merges: rejected for now. A worktree per unit: rejected. Recorded mistakes turned into checks (plan 5).

### 4. Native units and admission

#### What this plan changes

The daemon becomes the scheduler of every worker. It holds one unit queue per stage built from the plan's typed units (plan 3), decides when each unit starts, on which lane and rung, and how many units each provider runs at once, and records when each unit starts and ends.

- Codex and agy units keep the launch path they have today: the daemon admits them and `native_worker` supervises them.
- Claude units stay subagents of the stage session (O): the session spawns exactly the units the daemon queued, the spawn guard refuses any other spawn, and the subagent lifecycle hooks are the daemon's record of starts and ends.
- Admission (O, corrected on 2026-12-20): every ready unit starts and no provider has a default count limit; today's six native units per stage is dropped. A throttle or overload response backs a provider off and it grows back while the provider answers cleanly; quota headroom shifts new units to a licensed provider with more room and stops none. A count of workers per provider is a user setting, off by default.
- (O) Codex and agy workers can have subagents of their own that write inside the unit, enabled only for a provider that reports what its children did and their tokens: this plan builds the enabling, the record of children, the review scope, the token accounting, the boundary's emptiness proof and their calls in the throttle signals.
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
- Plan 3: typed units with id, owned paths, brief, `after`, lane facts (settled, mechanical, risk class) and the optional `check`. Without them the daemon has nothing to schedule. The operator chose option A in plan 3 (2026-12-20): the units are in the plan before the stage starts, and a unit that plan 3's stage-start check holds is not admitted until its claims resolve.

#### Problem and evidence

1. **The daemon cannot admit, pace or reroute Claude work.** A Claude worker exists only when the stage's model session spawns one; the spawn guard checks only type, model and effort against the agent definition (`loom-hooks/spawn-guard.sh`, sections 2 to 4b), and no code caps or orders Claude subagents (`measure-stage-overhead-and-limits.md`, section 1).
2. **Admission is three fixed numbers**: `max_parallel_sessions: 4` checked in `Orchestrator::start_ready_stages` (`orchestrator/core/stage_executor.rs:109,124` at eb75f61ec), `ids::MAX_ACTIVE_PER_STAGE = 6` refused in `admission::check_capacity` (`native_worker/admission.rs:213-222`) and in `runner_chain.rs:89`, and `host_verify/runner.rs::DEFAULT_SLOTS = 2` (plan 2 replaces the last).
3. **Quota changes one sentence in a prompt.** `signals/format/budget.rs::under_pressure` (`QUOTA_PRESSURE_PERCENT = 75.0` and more than 1,800 s to reset) selects `CLAUDE_ROUTING`, `CODEX_ROUTING` or `BOTH_ROUTING`; nothing in `orchestrator`, `native_worker` or `agent_state` reads quota (`measure-throttling.md`, section 1).
4. **Throttle signals are dropped.** Codex `error` notifications with `will_retry` are parsed (`protocol::wire::Notification::Error`) and fall through `Machine::on_notification` in `machine/turns.rs`; a failed turn ends the unit with free text. agy prompt errors end the unit as `session/prompt failed: <message>` (`acp/answers.rs::on_prompt_err`, line 98 at eb75f61ec). `orchestrator/retry.rs::FAILURE_RULES` has no throttle class. Claude API-error rows (`isApiErrorMessage`) are parsed only for plan sessions (`plan_session/transcript/records.rs:139`) (`measure-throttling.md`, sections 2 and 5).
5. **No throttle has been observed to calibrate against**: in 30 days no 429 and no usage-limit event, six 529 responses, up to 23 agents in one minute without an error, and no error events in Codex rollouts (`measure-throttling.md`, section 3).
6. **Staffing follows habit**: in 20 stages Claude implementers were 54 sonnet, 6 opus, 4 haiku; Codex units 37 sol, 10 terra, 7 astra, 0 luna; peak concurrent implementers median 4.5 (`measure-stage-time.md`).
7. **The binding limit is one provider's weekly quota while another is idle**: Claude 49% used, Codex 0% on the day measured (`measure-throttling.md`, section 1).
8. **Workers of one stage share one checkout and everything the project's tools keep in it**: installed dependencies, build output, caches, test data. In any project, several agents that run those tools at once wait on one another or collide on those files. One sample, from loom's own repository: four concurrent agents in one package spent 60 to 85% of their time waiting on its build (`mistakes/completion-runtime.md`), and parallel fix workers collided through build output and formatting (`mistakes/dispute-guards-delivery.md`). A worktree per worker is ruled out (`concerns/worktree-build-cold-start.md`, "Constraints set by the operator").
9. **Native units do not climb.** At eb75f61ec doctrine says Codex writes first implementations only; a failed native attempt goes to Claude (plan 1's doctrine stage replaces the sentence with the ladder as the stage session applies it), so a cheaper provider's higher rungs go unused for its own work (`conventions/model-and-effort-config.md`, "Codex Implementers Run at Effort High and Never Fix").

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
- **D4.5 Admission by throttle avoidance (O, corrected on 2026-12-20; the first wording, a ceiling of 6 workers per provider per plan, is struck).**
  - Every ready unit starts. No provider has a default count limit. A count per provider is a user setting, off by default (as the plan was written: `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`, 0 meaning none).
  - The lagging signal: a rate-limit, quota or overload response sets that provider's working limit below its running count; the limit rises as its units end cleanly and is dropped when it is back at the count it was cut from ((M), the numbers are the plan's).
  - The leading signal: a fresh quota reading under pressure (`budget.rs::under_pressure` today) sends new units that another licensed provider can do to the provider with more room (D4.6). Alone it holds nothing: a unit no other provider can take starts where it was planned. Review and fix units stay on Claude. A stale or missing reading (`quota::STALE_AFTER_SECS`, 600 s at eb75f61ec) changes nothing.
  - The count is Claude units started and not ended plus native units neither `Terminal` nor `Queued`, across every stage of the plan.
  - Limits and backoff are per plan. Throttle backoff shares one account between plans without coordination. A budget shared by every plan on one machine is not built.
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

- **D4.10 Review units and effort (M, the authors' choice, to be grounded).** A review unit runs on Claude and is never shifted to another provider (O); with no default count limit it counts against a Claude limit only when the user sets one. A unit's effort comes from the lane table unless a fact of the unit says otherwise. Ground question 9 confirms both against the tree.

#### Decisions the operator must still make

None. The five questions this section once asked were answered on 2026-12-20: the starting concurrency has no count limit (the first answer recorded here, a ceiling of 6 per provider per plan, was rejected by the operator the same day); the machine budget is the three ceilings of "Ceilings, concurrent checks and the machine budget", with `loom run -p` staying the bound on stages; the Codex ladder includes luna at the bottom and astra at the top, reached on failure or request; native units escalate on their own ladder, with fixes and debugging kept to Claude; Claude units stay subagents of the stage session.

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

Answers, as the plan was written on 2026-12-20 ((M), read at 62beb743c; every brief reads again at its stage base):

1. The two skeleton stages' merge list holds what plans 1 to 3 were expected to merge.
2. `loom subagents watch --queue` returns when a Claude entry is admitted (exit 0), the queue has drained (7) or an entry needs a decision (8); the guard's denial prints the same lines from one formatter.
3. The gating holds. The SubagentStart payload carries no description or prompt, so D4.2's ledger field is dropped: the daemon binds a start to its unit from the first row of the worker's transcript, whose first line is the unit's prompt head.
4. Checks run only as test jobs of plan 2's host-job lane, at most twelve of one stage at once; a failure is the unit's own only when no other writer was out or an adapter classifies it.
5. Transcript rows with `isApiErrorMessage: true` whose error code or text matches the marker table; no hook payload loom registers carries an API error.
6. Not observed. The marker row for agy is constructed from documentation (`RESOURCE_EXHAUSTED`, code 429) and says so.
7. The next rung starts from the same tree with an attempt brief: the unit's brief, then per earlier attempt its lane, its end, the tail of its report and of the failing output; at most 256 KiB.
8. `user_config/ceilings.rs` and the `ConfigEntry.figure` field of plan 2; the figure is `plan_stats::waits::figure_line`. The names taken from plan 2, confirmed by its author: `TestSubmission::Refused(TestRefusal { kind, reason })` with `RefusalKind { Capacity, NotLive, Permanent }`, `test_jobs::read_log_tail`, `coverage::due_files` with `load_rounds`, `fingerprint::compute` and `Exempt::for_stage`, and a minimum per key in `user_config/keys.rs` with no maximum (plan 4 adds one for `ceilings.shift_percent`). From plan 3: the stage record field `stage.unit_record.units`.
9. A review entry counts against a Claude count only when the user sets one, and runs on Claude only; effort comes from the ladder table, lowered to medium for a mechanical unit on a floor rung, never `xhigh`.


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
| Unit scheduler (new, as the plan was written) | `loom/src/units/**`, `orchestrator/core/unit_dispatch/**` | `UnitQueue`, `place`, `apply_tick`, `tick_units`, `request_unit` | contract files beside each |
| Native subagents (new, as the plan was written) | `native_worker/{subagent_gate,subagent_probe,index_children}.rs`, `native_worker/machine/children.rs`, `native_worker/acp/children.rs`, `tokens/children.rs` | `launch_decision`, `ensure_probed`, `run_probe`, `family_record`, `child_tokens`, `foreign_rollouts`, `unreported_units` | `subagent_gate_contract_tests.rs`, `children_contract_tests.rs`, `discover_children_contract_tests.rs` |

#### Files near the 400-line cap

Production files within 30 lines of the cap at e15c51f46: `native_worker/store.rs` (396), `native_worker/runner_recover.rs` (396), `orchestrator/core/event_handler/recover_hung.rs` (396), `orchestrator/core/inbox_drain/apply.rs` (395), `orchestrator/signals/format/helpers.rs` (394), `native_worker/model.rs` (385), `orchestrator/terminal/launch/wrapper.rs` (373), `host_verify/runner.rs` (372 at eb75f61ec), `orchestrator/core/loop_recovery/park.rs` (371), `native_worker/supervisor/mod.rs` (370). The size test (`loom/tests/maintainability.rs`) shows no shell pattern, but `_spawn_policy.sh` is at 399 lines: new guard logic goes in a new sourced file.

#### Proposed shape

(M, as the plan was written on 2026-12-20; the first wording of this part had one skeleton, five stages and a `capacity-settings` stage.)

1. Two skeleton stages side by side, which share no file and no symbol. `queue-skeleton`: the `crate::units` module (queue file, ladder table over plan 3's lane type, wait record, admission state, claim tokens, decision stubs), `quota::pressure`, the daemon tick module with its call in the loop, the scheduling report's fields, the `unit-claim` hook entry. `native-skeleton`: the native journal events `Throttled` and `Child` with their fold, every literal site of the native records, the launch arguments as a function of one flag, the reducers' calls into inert children modules, the gate, probe, native unit admission and child token stubs, the `probe` and `watch --queue` entries, and seven configuration keys (`ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers`, `ceilings.stages_at_once`, `ceilings.shift_percent`, `native.codex_subagents`, `native.agy_subagents`). No behaviour beyond types, serialization and the ladder table; a stub panics naming the stage that fills it, or is inert where a side-by-side stage's tests reach it.
2. Seven stages side by side, disjoint:
   - `admission`: D4.5, the working limit after a throttle, placement and the shift on a leading signal, the routing deletions in `budget.rs`, the wait record and its figure beside each setting. Owns `units/{admission,place}.rs`, `quota/pressure.rs`, `signals/format/budget.rs`, `plan_stats/**` and the web statistics schema.
   - `throttle-signals`: D4.3, one marker table, the Codex and agy reducer arms, the Claude transcript reader. Owns `units/{throttle,throttle_claude}.rs` and the throttle arms in `native_worker/{machine,acp}/**`. `orchestrator/retry.rs` is not touched: the throttle class sits on the unit's end in the queue.
   - `claude-units`: D4.2. Owns `loom-hooks/**`, `commands/hook/{unit_claim,idle_stop_units}.rs`, `units/{token,bind}.rs`, `commands/subagents/wait/**`.
   - `native-lane`: the daemon admits native units (`admit_unit`), the session's start becomes a fix request, and the fixed cap, the native queue and its chain runner are deleted. Owns the native lane's admission, queue and store files and `commands/subagents/{native_start,native_args,fix_lane}.rs`.
   - `dispatch`: the daemon tick that fills the queue from plan 3's units, applies D4.1 and D4.6 to D4.10, and feeds plan 1's quiet predicate. Owns `orchestrator/core/unit_dispatch/**`, `units/{decide,attempt,request}.rs`, `orchestrator/core/stage_executor.rs`, `host_verify/submit_quiet.rs`.
   - `native-subagents`: the launch switch, the children modules of both reducers, the gate by probe record, the probe (which the daemon starts by itself at a provider's first unit), the family record. Owns `native_worker/boundary/mod.rs`, `native_worker/machine/children.rs`, `native_worker/acp/{children,wire}.rs`, `native_worker/subagent_gate.rs`, `native_worker/subagent_probe.rs`, `commands/subagents/probe.rs`, `native_worker/index_children.rs`.
   - `native-subagent-tokens`: a child's tokens in the live flow and in scoped `loom usage`, and the completeness reader. Owns `tokens/{children,discover,discover_agy,accumulate}.rs` and `commands/usage/{native_threads,codex_scope,provider,provider_types,completeness}.rs`.
3. `doctrine`: owns all doctrine text, as in the first wording, plus the README's key table and the plugin-spawn refusal text in `loom-hooks/_spawn_policy.sh`.

Depth three, width seven, then integration-verify and knowledge-distill. `doctrine` carries a reason for each of its seven edges (plan 1, decision D4).

Units by lane: 24 `haiku`, 17 `codex terra`, 8 `sonnet`, 5 `opus`. Thirteen units stand above the floor: four in `doctrine`, two in `dispatch`, four in `native-subagents`, two in `native-subagent-tokens` and one in `claude-units`. The reason of each is the `why` of its unit in the plan's YAML, which is the only wording that binds. Stage `queue-skeleton` estimates about 95 minutes.

Three sentences of the settled decisions above are not built as written ((M), accepted by `main`): D4.1's native chain runner and `--after` are deleted and the queue's `after` is the only wait; D4.2's unit id in the `starts.jsonl` row is dropped, the daemon binding a start to its unit from the first row of the worker's transcript; D4.4's throttle class in `FAILURE_RULES` is `AttemptEnd::Throttled` on the queue entry.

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
- Limits and backoff are per plan; two plans on one machine each get their own. The doctrine must not promise a machine-wide bound.

#### Acceptance

Structural, on any installation:

- No fixed per-stage native cap: `rg -n "MAX_ACTIVE_PER_STAGE" loom/src` prints nothing.
- No routing prose: `rg -n "CLAUDE_ROUTING|CODEX_ROUTING|BOTH_ROUTING" loom/src` prints nothing.
- Dropped signals are classified: a reducer test feeds a Codex `error` notification and an agy prompt error and asserts a throttle action.
- A throttle lowers that provider's working limit within one tick and leaves the others unchanged, and the limit grows back and is dropped: an admission test with a fake clock and three providers.
- With no setting, twelve independent units of one provider are admitted at once; with that provider's limit set to six, six are admitted and the seventh waits, with its wait recorded; a provider under quota pressure sends a unit another licensed provider can do to that provider and starts a unit no other provider can take; a spawn the queue does not name is denied: a dispatch test on a twelve-unit fixture and a hook test under `loom-hooks/tests/`.
- A Codex or agy worker's subagents are off for a provider that does not report their work and tokens, with the reason shown; where they are on, the stage session is told what they changed, the change is in the review scope and their tokens are counted.
- A unit whose own attempt fails its checks is queued one rung up on its own provider with its evidence, for each rung of the three ladders; a unit marked for a review-finding fix is queued on Claude; a top-rung failure queues an exception: one dispatch test per rung.
- `codex luna` is chosen only for a unit marked mechanical, and `codex astra` never as a starting rung without an explicit request: dispatch tests.
- The worker ceiling and stages at once are set in configuration, the TUI and the web UI, each with a contract test, and each shows its waiting figure.
- The plan reports lines added and deleted outside tests, measured by a step of its integration-verify (base: the first parent of the earliest merge of one of the plan's own code stages; `git diff --numstat` with test paths split off by the maintainability scanner's rule), and each mechanism it replaces is deleted, as the lines above name them (O, 2026-12-20: no size bar).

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

1. The user-level template reaches every subagent whole: `CLAUDE.md.template` is 21,044 B at e15c51f46 (21,269 B at 3d7d3271f, and plan 1 adds to it), about 5,260 tokens, in a worker whose agent body is 460 to 2,320 tokens (`measure-subagent-context.md` section 1c; `doc/loom/knowledge/conventions/guidance-channels-and-plugin-scope.md`, "subagents do receive"). A Codex job loads `AGENTS.md.template`, 9,162 B (ceiling 12,288 in `loom/src/assets/mod.rs`).
2. The template is mostly orchestration and knowledge handling. Rules 4 to 7 hold 6,325 B (1,354 + 597 + 981 + 3,393), Rule 12 holds 3,415 B. The sections a worker acts on, summed as written, come to about 14,200 B, so one fifth (about 4,200 B) is a rewrite and a move as well as a deletion. Whether it fits is unverified until the author drafts it.
3. The orchestration skill is 26,144 B (Rule 6 8,044, Rule 7 6,460, plan version 2 stages 7,568), capped at 26,373 in two tests (26,515 B under a ceiling of 26,550 at 3d7d3271f). The plan-writer is 53,665 B and its ten references 157,339 B. `design-planning.md`, `design-independent.md`, `design-verification.md`, `design-contracts-repair.md` and `design-execution-model.md` each list what their design deletes from them.
4. About 47 KB of doctrine tells a stage's main agent how to schedule the tail ("Why loom is slow", item 2). Plan 1 rewrites the gate and dispute sentences. Plans 2 to 4 make the check-timing, wave and routing text unread.
5. Hooks that exist to police a model orchestrator: `spawn-guard.sh` 13,830 B with `_spawn_policy.sh` 18,553, `subagent-start.sh` 14,119, `subagent-stop.sh` 9,769, `teammate-idle.sh` 4,826, `stage-terminal-guard.sh` 3,377, `loom-relay-stop.sh` 3,518. The program keeps the spawn guard as admission and the lifecycle hooks as the record, so most stay. `loom/src/fs/permissions/drift.rs` reports a removed hook as `obsolete` drift.
6. The worker's hook-injected brief is capped at 10,000 B, 6,200 B of it retrieval (`measure-subagent-context.md` 1b). Median plan brief: 7,401 B.
7. About 7% of 501 sampled review findings could have been caught by an existing tool; 83% of 35 briefs read were silent on the defect (`measure-review-findings.md` sections e and g). Mechanical checks are hygiene and no lever on time.
8. Most recurring plan defects are wrong claims about code (about 150) and ownership gaps (about 120); they belong to plan 3's verify (`omissions-log-classes.md` section C).

#### Settled decisions

Source: the operator's decisions of 2026-12-20 where marked (O); the rest stand from this file's earlier text.

- **D5.1 The deletion inventory is derived from the merged plans.** Each plan's merged diff and its own prose list what it orphaned; this plan deletes only what a search proves unread. Reason: plans 1 to 4 were written against a moving tree, and `mistakes/refactor-stragglers.md` records parallel deletions that missed files outside every assignment table. Deletes: nothing until the inventory exists.
- **D5.2 Orchestration doctrine leaves the shared template (O).** What a stage's main agent does (Rule 4 and 6 mechanics, the Rule 7 model table and routing prose) lives in `skills/loom-orchestration/SKILL.md` and the stage signal, loaded by a session that spawns. The template keeps the rules every session obeys. Sessions outside loom plans load the reduced template too; delegation doctrine loads on demand through the orchestration skill, which Rule 6 already requires before spawning. Reason: the template reaches workers whole. Deletes: Rule 7's table and routing text from the template; every skill sentence that tells a model to time checks, wait on a lease, run waves or pick a lane the daemon now decides.
- **D5.3 The worker core (O, corrected on 2026-12-20: no byte bound).** The first wording, "one fifth of today's template, at most 4,200 B", is struck as arbitrary; the operator: "i don't want to impose a limit arbitrarily." What stands is D5.2 and the pin tests: the ceilings in `tests_size.rs` and `delegation_doctrine_contract_tests.rs` are set to the measured size, which measures and does not limit. The core holds the hard stops a worker can break (no commit, no branch, native tools, no attribution, silent failure, size limits, memory notes), stated at top and bottom as the guidance-channels convention requires. Deletes: Rule 12 mechanics for a worker, Rule 19's table beyond a pointer, KNOWLEDGE-FIRST beyond the lookup commands. ((M), as the plan was written after the bound was struck: only rule 12's curation mechanics leave; Rule 19's table and KNOWLEDGE-FIRST stay. See "Added by the authors".)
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

All expected; confirm after the merges. Read against the tree at 3d7d3271f by the author of plan 5 on 2026-12-20; the last column carries the corrections. The plan derives its members at stage time by a listing rule per orphan class and does not read this table.

| Becomes dead | Orphaned by | Where it lives | Check after merge |
| --- | --- | --- | --- |
| Check-timing refusals in `verify_timing.rs` | 1 | `loom/src/commands/verify_timing.rs` (372 lines at eb75f61ec) | plan 1's `gate-autorun` deletes the three itself (`rounds_refusal`, `iv_review_refusal`, `reviewer_refusal`); the worker-out refusal stays; confirm nothing else remains |
| Doctrine on when to run `loom check`, exit 3, `--force` after rounds, "one full check beside the final review" | 1 | orchestration skill, template Rule 4, signal text | plan 1 rewrites; confirm none survives |
| "Copy the repo's FULL canonical gate VERBATIM" and cargo-only scoping examples | 1 | `skills/loom-plan-writer/references/verification-rules.md`, `SKILL.md` | plan 1 rewrites; confirm |
| `loom request status` as a dispute step | 1 | Rust output, not doctrine: `commands/stage/dispute_next_step.rs`, `verdict_wait/report.rs`, `adjudicate.rs`, `orchestrator/adjudication/prompt.rs`. The hits in the template and the orchestration skill are the commit wait | plan 1 rewrites the relayed next step and keeps the others on purpose; nothing is left for plan 5 |
| Kept-pass ledger, vouching, `criteria_kept` | 1 | code deleted by plan 1; knowledge and doctrine mentions | sweep doctrine and knowledge |
| Stage Necessity Test, "STAGES ARE EXPENSIVE", the merge arithmetic | 1 | plan-writer `SKILL.md` and `references/authoring-detail.md` (`references/stage-sizing.md` carries only the merge arithmetic; no "token-only" wording exists) | plan 1 rewrites |
| "codex writes first implementations only" | 1, 4 | template Rule 7, orchestration skill, `codex_native.rs`, knowledge | plan 1 replaces the sentence on every doctrine surface with the ladder applied by the session; plan 4 applies the ladder in code; what remains to delete is that session-applied wording and the knowledge entry |
| Counted full-change review rounds | 2 | `verify/review/`; the text reads "scoped rounds do not count" (README) and "fourth full-change review round" (orchestration skill) | confirm |
| Shell-token test guard and its doctrine | 2 | `hooks/guard/verify/**` deleted by plan 2; preamble and template text | sweep doctrine |
| Pass cache | 2 | `verify/criteria/cache*.rs`, `--no-cache` text | not dead: plan 2 keeps the cache (D2.7, as written on 2026-12-20) |
| "Two host jobs" text | 2 | no sentence states the number; only `DEFAULT_SLOTS` in `host_verify/runner.rs` | plan 2 owns the code; nothing for plan 5 |
| Prose worker table parser; the foundation-worker rule | 3 | `plan/schema/structural_checks/worker_table.rs` (deleted by plan 3 with plan 1's `worker_table/tier.rs`); "FOUNDATION worker" in the plan-writer `SKILL.md` and `references/authoring-detail.md`, not in `references/parallelization.md`; with them the Tier-cell and worker-table sentences plan 1 writes | confirm |
| Serial contract handover text | 3 | no sentence tells implementers to wait: `references/v2-contracts.md` describes the order and the signal says a contract session wrote the tests | confirm |
| Integration-verify for single-stage plans | 3 | the ALWAYS line of the plan-writer `SKILL.md`, section 3 (`references/bookend-stages.md` has no such rule) | confirm |
| Waves and routing prose a model followed | 4 | orchestration skill Rules 6 and 7, `signals/format/budget.rs` pressure sentence; the wait lease is code under `commands/subagents/wait/` and plan 4 keeps it | doctrine; code if plan 4 leaves it unread |
| Fixed caps text (the fixed native cap of 6 per stage) | 4 | signal text, README | plan 4 owns the code |
| `loom-lead-engineer` agent body | 4 | `agents/` | stays: plan 4 queues a lead for its exceptions; the logic prober stays (review runs beside it) |

#### Proposed shape

Depth two: `inventory`, then four stages side by side (width four), then `integration-verify` and `knowledge-distill`. Nothing here needs shared signatures, so no skeleton stage.

- (M, as written on 2026-12-20: the plan has ONE implementation stage, `cleanup-doctrine`, with six units, then integration-verify and knowledge-distill; depth one. It has no `inventory` stage, because an acceptance command cannot read a file under the plans directory (the `PlanPath` hazard), and no `cleanup-code` stage, because no earlier plan names code certain to be unread and a version 2 stage needs a contract that is red at its base. The first wording follows.)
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

- The template holds no orchestration doctrine (D5.2), it is smaller than before the plan (read from git), and its pin ceilings follow its measured size, each within 64 B above it; no byte bound applies to it (O, 2026-12-20). No surface a worker loads (agent bodies, `_subagent-preamble.txt`, `AGENTS.md.template`) grew.
- `cargo test doctrine_commands` passes, so no doctrine sentence names a command the CLI lacks. `rg -F` finds no retired phrase from the inventory in `skills/`, the templates, `agents/`, `loom-hooks/`, `loom/src/orchestrator/signals/` or `README.md`.
- Every hook file in `loom-hooks/` is named in `loom/src/fs/permissions/constants.rs`, and every registered hook names an event a producer in the tree emits.
- `loom map --find-all` finds a writer for each `DisputeKind` variant and relay kind that remains.
- Bytes of `skills/loom-orchestration/` and of `loom-hooks/*.sh` are smaller than at the start of the plan; the plan's overview records both numbers.
- Each added check fails on a fixture that reproduces its mistake and passes on a clean tree, in one non-Rust fixture as well as one Rust.
- `loom knowledge check` passes, and no knowledge page outside the mistakes files names a deleted file, command or hook.
- The plan reports lines added and deleted outside tests (O, 2026-12-20: it still reports; the figure is no longer a bar).

#### Not in this plan

New execution behaviour, new hooks, new dispute kinds, a project rule-file format or project-declared checks, removal of the spawn guard or the lifecycle hooks, changes to review dimensions, tooling for the findings that are missing or weak tests (about 9% of the 501 review findings sampled on one installation, 312 from stage reviews and 189 from integration-verify, classes labelled partly by keyword rules judged about 75% accurate) or duplicate helpers (about 5% of the same sample, in its class "unwired, dead or duplicate"; `measure-review-findings.md` (b), (e)), and any reader for old records.

### Size bars

Source: (O), the operator's decision of 2026-12-20. The section keeps its name; the bars are dropped.

- No size bar binds any plan of the program. Each plan reports lines added and deleted outside tests, per stage, and none is required to delete more than it adds. Scope stays as it is.
- What replaces the bar is structural: each mechanism a plan replaces is deleted in that plan and named in the plan, and plan 5 proves by its listing rules that nothing orphaned remains.
- The bars were the authors' derivation ((M)) from the goal of a smaller system: plans 1, 2, 4 and 5 were each to delete more than they added, and plan 3 to report both numbers. Measured on 2026-12-20, three of the four plans bound by them failed them.

Estimates, lines outside tests, as the plans were written on 2026-12-20. They are estimates: the integration-verify stage of each plan records the real numbers.

| Plan | Added | Deleted | Source |
| --- | --- | --- | --- |
| 1. Tail and shape | about 5,800 (4,700 to 7,250) | about 3,200 (2,650 to 3,950) | estimated from its briefs and the tree at 3d7d3271f: stated sizes where a brief gives one, else 25 lines per pinned function; moved code counted on both sides |
| 2. Verification core | about 6,400 | about 1,000 | its author's estimates per stage (an earlier figure of 2,100 and 750 was withdrawn by its author as a guess): `verification-skeleton` 560 and 25; `adapters-scripted` 830 and 0; `adapters-jvm-php-dotnet` 710 and 0; `adapters-native-mobile` 470 and 0; `review-coverage` 430 and 290; `gate-boundary` 130 and 610; `worker-tests` 1,370 and 0; `check-concurrency` 1,035 and 70; `check-settings` 235 and 15; `stats-export` 650 and 5; `doctrine` text only. Deleted, each with a search that proves it gone: the guard `subagent-verify-guard`, the daemon's job limit `DEFAULT_SLOTS`, `counts_for_gate` with the whole-change review rule |
| 3. Compiled plans | about 4,800 | about 1,800 | its author's estimates per stage: `compiled-skeleton` 650 and 20; `contract-beside` 380 and 150; `contract-freeze` 500 and 160; `contract-guard` 180 and 10; `units-verify` 330 and 620; `plan-claims` 520 and 40; `regenerated-merge` 620 and 5; `single-stage` 90 and 5; `stage-start-claims` 640 and 0; `contract-liveness` 260 and 90; `doctrine` 600 and 700 |
| 4. Native units and admission | about 6,145 | about 1,712 | its author's total after the cross-check; the per-stage estimates before it, at 62beb743c, summed to 5,955: `queue-skeleton` 600 and 0; `native-skeleton` 450 and 0; `admission` 430 and 110; `throttle-signals` 270 and 16; `claude-units` 900 and 15; `native-lane` 245 and 1,040; `dispatch` 1,740 and 4; `native-subagents` 880 and 2; `native-subagent-tokens` 250 and 5; `doctrine` 190 and 520 |
| 5. Cleanup | about 40 | about 65, before the members its listing rules find | its author's estimate for `cleanup-doctrine` after the template bound was struck; integration-verify adds none and deletes at most 200; knowledge-distill changes knowledge pages only |

Plan 1 by stage, same estimate: `dispute-fast-path` 1,350 added and 330 deleted; `gate-evidence` 800 and 320; `gate-results` 1,550 and 1,950; `gate-autorun` 1,100 and 280; `plan-shape` 900 and 80; `doctrine` 120 and 230. Only `gate-results` and `doctrine` delete more than they add. Plan 1's integration-verify measures the real numbers.

## Seams between the plans

What each plan builds that a later plan extends or deletes.

| Built by | What | Extended or deleted by |
| --- | --- | --- |
| Plan 1, `gate-results` | The results file `<state root>/verification/<stage>/results.json` and the continued run: `host_verify/results.rs` (`StageResults`, `CheckResult`, `Rerun`, `RunClass`, `CheckPlan`, `classify`, `plan_checks`, `record`, `forget`, `FAILED_TEST_CAP`; keys `acceptance-<i>`), `host_verify/child_results.rs`, the adapter method `TestRunnerAdapter::failed_only_argv` with `testrun/rerun.rs` (`sole_runner_invocation`, `narrowed_command`) and `testrun/rerun_argv.rs` | Plan 2 adds `failed_tests` and `failed_only_argv` to 17 adapters, so G4 reaches every recognised runner, and takes each out of the test `every_adapter_without_an_override_names_no_narrowed_command`; plan 2 decides whether the pass cache goes (D2.7). The record takes `ExecutionIdentity`, `contract_and_execution_digests` and `CachePolicy` from `verify/criteria/cache*.rs`, and `--rerun`, `--no-cache` and run class `Forced` are `CachePolicy` values: a deletion of the cache keeps or moves them |
| Plan 1, `gate-results` and `gate-evidence` | Contract tests execute in every job that runs the gate; the results cover acceptance criteria only, and a `--contracts` job reads no record. Contracts are recorded by `host_verify/child_contracts.rs::record_check` as outcomes `contract:<id>`; `judge_cached` moves to `verify/contracts/completion_judge.rs` | Plan 2 holds contract tests that passed in a continued check job (D2.8): a second kind of key in `results.rs`, planned in `child_results::open` |
| Plan 1, `gate-results` | Counters per stage in `GateStats` (`plan_stats/record.rs`, same names in `web/src/api/schema-gates.ts`): `runs_first`, `runs_continued`, `runs_confirming`, `runs_forced`, `runs_answered`, `wait_secs`, `criteria_held`, `criteria_answered`, `held_pass_secs`, `reruns_by_name`, `tests_by_name`, `reruns_whole`; per job `GateRun.class` and `GateRun.waited_secs`, the whole seconds a job spent between queued and started | Plan 2 exports them and shows the check wait beside the check ceiling; once slots are per check command the wait is another quantity, and plan 2 owns that change of counter; plan 4 adds waits for stages and workers |
| Plan 1, `gate-autorun` | The quiet predicate `host_verify/submit_quiet.rs::tree_writers` over `starts.jsonl`, `lifecycle.jsonl`, each worker's handback and the native-unit records (`stage_disposition`, `stage_units`); it excludes `READ_ONLY_AGENT_TYPES` and counts every other started agent; `QUIET_PERIOD_SECS` = 90. The tick `orchestrator/core/gate_autorun.rs::autorun_stage`, which is idle while a standard stage has contracts and no freeze record, and waits while the stage has any live job record (`live_job`, `submit_if_idle`) | Plan 2 keeps a `loom test` job out of the stage's gate slots and of the gate history (`record_gate_run`), or changes both; plan 3's contract writer beside the implementers counts as a writer when it is a logged subagent, and plan 3 decides what the contract-phase test of `autorun_stage` becomes; plan 4 adds a read of its unit queue to `tree_writers`, which sees recorded starts only |
| Plan 1, `gate-results` | G7 for integration-verify: `results::classify` returns `Confirming` only for `StageType::IntegrationVerify` with a `Complete` or `VerdictComplete` job (contract `integration-verify-confirms-once-on-its-last-tree`); a standard stage has no confirming run | Plan 3's D3.6 gives the single stage of a one-stage plan the confirming run for its full-suite command by changing `classify`; its first run starts as G2 says |
| Plan 1, `plan-shape` | The shape block (`plan/schema/structural_checks/shape.rs`: `PlanShape`, `ShapeEdge`, `TierCounts`, `plan_shape`; printer `commands/plan/verify/shape_print.rs`: `print_shape`, `shape_lines`), `(why: ...)` on rows (`structural_checks/worker_table/tier.rs`: `check_worker_tiers`, `worker_tier_counts`), `dependency_why` on deep edges (`StageDefinition.dependency_why`, `structural_checks/dependency_why.rs::check_dependency_reasons`), contracts in `loom/tests/plan_shape_contracts.rs` | Plan 3 replaces worker rows with units and moves the reason into the unit's `why`; it feeds `plan_shape` its own `TierCounts`, and its deletion of `worker_table.rs` takes `worker_table/tier.rs`, `worker_tier_counts`, the `Workers:` line's source and the four contracts that pin worker rows; reuses the printer. Plan 4: the block's default comes from `OrchestratorConfig::default().max_parallel_sessions`, pinned as a wiring literal, which a setting surface for stages at once keeps or re-pins |
| Plan 1, `dispute-fast-path` | The fast slot for assertion-preserving replacements: `orchestrator/adjudication/slot.rs::slot_for` and `keeps_every_assertion`, slot `AdjudicationSlot::AssertionEdit`, set by `models.adjudication_edit_model`; reachable only through a `dispute-contract` filing against a freeze record | Plan 3 keeps it for contract repairs after the writer starts beside the implementers |
| Plan 1, `doctrine` | Ladders and native escalation applied by the stage session: orchestration Rule 7 point 4 and `BLOCK_B` ("is started again one rung up on its own provider"), the Codex and agy sections of the signal ("goes one rung up on its own provider"), README and the plan-writer skill ("a failed unit moves up its own provider's ladder"). No surface says native workers write first implementations only after plan 1 | Plan 4 applies them in code; plan 5 deletes the prose the daemon made unread |
| Plan 1, `doctrine` | What a stage lists as acceptance: plan-writer `SKILL.md` Section 6 and `references/verification-rules.md`, sentinel "A standard stage's acceptance lists checks scoped to what the stage touches" | Plan 2's doctrine adds the mark for a check that needs a shared service; plan 3's single-stage plans list the full suite in their one stage |
| Plan 1, `doctrine` | Pins on the rewritten text: byte ceilings set to the measured size with no headroom (`tests_size.rs`, `delegation_doctrine_contract_tests.rs`, `exit_doctrine_contract_tests.rs`), the literal blocks `BLOCK_B`, `BLOCK_E` and `BLOCK_F`, the retired-phrase lists, and eight contracts in `orchestrator/signals/tail_shape_doctrine_contract_tests.rs` | Every later doctrine stage moves the pins with the text it changes and names the test-integrity events that follow; plan 5 deletes the pins of the text it deletes |
| Plan 1, `gate-autorun` | `loom check --rerun` (`CheckArgs::forces_run`), the unchanged-tree answer (`host_verify/submit_recorded.rs`: `gate_inputs`, `recorded_key`, the job file `recorded-from`) and its line `Recorded: nothing ran. ...`, which names `loom stage complete <stage> --no-cache` for a completion | Plan 2: a new job kind has no recorded key; D2.7 keeps `--no-cache` on `loom stage complete` or changes the line |
| Plan 2, `verification-skeleton` and `check-settings` | The check ceiling `ceilings.check_commands` (section `[ceilings]`, `loom/src/user_config/ceilings.rs`, `UserConfig::ceiling_check_commands()`) and its setting surfaces with the waiting figure (`plan_stats::waits::figure_line`, `ConfigEntry.figure`) | Plan 4 puts the worker ceiling and stages at once in the same section and file and on the same surfaces, with one match arm per ceiling and its own wait counters |
| Plan 2, `verification-skeleton` and `worker-tests` | `loom test [--timeout-secs <n>] -- <command>...` as a host job, with one channel for every lane and no relay kind (O): `JobKind::Test`, `host_verify::test_jobs::{TestRequest, TestResult, submit, load_result}`, records under `verification/<stage>/tests/<job>/`, the request directory `<worktree>/.loom-test/` | Plan 3 stores a unit's `check`, which runs through it; plan 4's daemon runs a unit's `check` through `test_jobs::submit`, and escalation reads `TestResult` and the log |
| Plan 2, `check-concurrency` | The check slots (`verify::criteria::slots`: `hold_one`, `hold_all`; lock files under `<state root>/check-slots/`) and `exclusive: true` on an extended criterion (`TruthCheck.exclusive`) | Plan 3: a one-stage plan's full suite runs under the slots, and a unit's `check` may carry the mark; plan 4 leaves them alone |
| Plan 2, `check-concurrency`; plan 3, the unit schema; plan 4, `dispatch` | `exclusive` on a unit's check: plan 3 stores the mark, plan 4's tick copies it into the request, and plan 2 honours it for a test job the daemon submits (`TestRequest.exclusive`, contract `an-exclusive-test-job-takes-every-slot`), never for a worker's own `loom test` call | Nothing later |
| Plan 2, the three adapter stages | `failed_tests` and `failed_only_argv` on the 17 adapters, each in `loom/src/testrun/adapters/<adapter>/failed.rs` | Plan 4's escalation reads failed-test names in every recognised runner |
| Plan 1, `gate-results` and `gate-evidence`; plan 2, `verification-skeleton` and `check-concurrency` | Plan 2 edits what plan 1 leaves, for the unproven mark. Worker `w6-unproven-mark` of the skeleton: the adapter trait in `loom/src/testrun/mod.rs`, `host_verify/history.rs` (`record_ended`), `plan_stats/record.rs` and `plan_stats/gates.rs`, the literals of `GateStats` and `GateCriterionRun` in the nine files that hold them (two of them plan 1's contract files), `web/src/api/schema-gates.ts`. Worker `w3` of `check-concurrency`: the narrowed-run path of `host_verify/child_results.rs` or `child_results_name.rs`, a sibling of `Progress::acceptance` in `host_verify/child_progress.rs` (`acceptance_noted`, which puts the note on the summary's second line), and `write_marks` in `host_verify/wait_report.rs`, which appends ` (rerun by name, unproven parser)` after ` (kept)` on an outcome's line. Bound by plan 1: every `GateStats` literal carries `retired_kept: None` and the field order ends `reruns_whole`, `reruns_unproven`, `slowest`, `retired_kept`; the serde output of the fixture record in `commands/status/web/model_tests_plan_stats.rs` must equal `web/src/api/fixtures/plan-stats-snapshot.json`, so hand-built literals carry `None`; `write_failure` and what `gate-evidence` moves into `wait_report/failure.rs` are not touched; the note's text holds no count, so a repeated failure keeps its fingerprint | Plan 4's escalation reads the same failed-test names |
| Plan 1, `gate-results`; plan 2, `stats-export` and `check-settings` | The reading of archived statistics records (O): `plan_stats::record::OLDEST_READABLE_VERSION`, `PlanStatsRecord::from_json` and `read_record` in `plan_stats/publish.rs` accept schema versions 1 and 2 and hand a record on in the current shape at the current version; `GateStats::has_run_classes` is false for a record that counted runs and no run class | Plan 2's export and waiting figure read archive records through these readers and seed their tests with a version 1 file as JSON text; plan 2's two new record fields are optional, so a version 1 record still parses after it |
| Plan 2, D2.7 | The pass cache stays: `verify/criteria/cache*.rs` and `--no-cache` are kept | Not in plan 5's inventory |
| Plan 2, `review-coverage` | Per-file review coverage: `verify::review::coverage::due_files`, `ReviewRound::is_full()`, coverage read from `ReviewRound.files` and `ReviewRound.scope` | Plan 4 queues one scoped round per unit into the same store |
| Plan 2, `worker-tests` | Deletion of the shell-token test guard (`loom/src/hooks/guard/verify/**`, `VERIFY_PROGRAMS`, the registration `hook run subagent-verify-guard`) | Plan 5 sweeps its doctrine; an installed copy of the registration stays harmless until the operator reinstalls |
| Plan 3, `compiled-skeleton` | Typed units with lane facts, the mechanical mark and the optional `check`: `UnitSpec`, `UnitFacts`, `RiskClass`, `Lane` (`as_str`, `provider`, `is_floor`), `WaivedPath` in `loom/src/models/stage/units.rs`; `Stage.units` and `Stage.waive` on the stage record; the units section of the stage signal | Plan 4 schedules them, picks rungs from the facts and escalates on the `check` |
| Plan 3, `stage-start-claims` | The stage-start claim check (D3.9): the unit-claims record in the work directory and `loom stage units` | Plan 4 admits only units the record shows resolved |
| Plan 3, `contract-beside` | The contract writer beside the implementers: `Stage.contract_session` and the companion session map | Plan 4's dispatch and plan 1's quiet predicate see it as a writer that is no unit |
| Plan 3, `regenerated-merge` | Regenerated paths: `loom.regenerated`, `is_regenerated` in `loom/src/plan/regenerated.rs` | none planned |
| Plan 2 | Under the gate's confinement a stage worktree's `.claude/`, `.loom/` and the `loom test` request directory are read-only for every host job (O) | Every criterion and test command of plans 3 to 5 runs under it; plan 4's native units write requests from their boundary, not from a host job |
| Plan 4, `native-subagents` and `native-subagent-tokens` | Subagents of Codex and agy workers (O): command `loom subagents probe --provider <codex or agy>`; keys `native.codex_subagents`, `native.agy_subagents`; the probe records under `<loom user dir>/native-probes/`; journal event `NativeEvent::Child` and `Usage.child`; manifest fields `NativeManifest.{subagents, subagents_off}`; `SchedulingReport.native_subagents`; statistics field `PlanStatsRecord.native_children_unreported`; the completeness lines of `loom usage`; the review brief section `## Subagents of this unit` | Plan 2's statistics record and export gain the field; plan 5 reads these as built |
| Plan 1, `gate-autorun`; plan 4, `dispatch` | Plan 4 edits three files plan 1 leaves: `loom/src/host_verify/submit_quiet.rs` (`TreeWriters` gains a field for queued units, which `writing()` reads and `out` never holds), `loom/src/commands/verify_timing.rs` (`worker_refusal` prints one line per queued unit and says what `--force` means while the queue may still write) and the `TreeWriters` literals in `verify_timing_tests.rs` and `orchestrator/core/gate_autorun_tests.rs`. `AutorunView` is unchanged, so plan 1's two frozen autorun contracts stand | Plan 3's `contract-liveness` edits the same refusal before it; plan 5 reads both as built |
| Plan 1, `dispute-fast-path`; plan 4, `claude-units` | The unit rule of the Stop hook is called in `commands/hook/idle_stop.rs` right after plan 1's dispute branch (`dispute::dispute_block(`) and before the children-quiet gate; a filed dispute answers first | Nothing later |
| Plan 3, `doctrine` and `units-verify` | The migration aid for old-form plans: `skills/loom-plan-writer/references/converting-worker-tables.md` and the sentence of verify's error that names it | Plan 5 keeps both; they are deleted when no plan with a worker table is left to run |
| Plans 1 to 4 | Orphaned text, hooks and record kinds | Plan 5 deletes them from a derived inventory |

### The form plan 1's verify requires of plans 2 to 5

This subsection also holds the form plans 4 and 5 take for plan 3's schema (at its end).

Plan 1's `plan-shape` stage changes what `loom plan verify` asks of a plan file. Plans 2 to 5 were written before it merged, and each had to pass the binary installed that day (loom 2.0.4-dev.11) as well. Tested on 2026-12-20 on scratch copies of plan 1.

| Form | Under plan 1's verify | Under the binary of 2026-12-20 |
| --- | --- | --- |
| Tier cell of a worker row | A cell above the floor with no `(why: <reason>)` is a structural warning, which `--strict` fails. The floor spellings, any case, as the whole cell: `haiku`, `codex terra`, `codex luna`, `agy helium`, `terra`, `luna`, `gpt-6.1-terra`, `gpt-6-luna`, `gemini-helium`, `loom-software-developer`; one trailing note is dropped only when it starts with `effort` or `loom-`. The reason is the last thing in the cell. Every stage type's table is read, and only the first sound table of a description. | Accepted and not enforced. |
| `dependency_why` | A stage key, a map from a dependency's id to one sentence. Required on every edge from a standard stage to a standard stage that itself has a standard stage among its ancestors. A missing or blank reason warns; so does a key that is no dependency of the stage. | Rejected: `StageDefinition` is `deny_unknown_fields` (`loom/src/plan/schema/types.rs:174` at 3d7d3271f), so the plan fails to parse. |
| Four or more worker rows that each own one path | No warning: `check_worker_granularity` is deleted. | Warns, and `--strict` fails. A row that also owns its test file is the usual way out; an author who would have to merge workers that the doctrine keeps apart reports it. |
| Shape block | Printed in the human output; it asks nothing of the file. Doctrine asks the overview to state depth, width and the `loom run -p` value. | Not printed. |

(M) Because one file cannot satisfy both binaries on `dependency_why`, plans 2 to 5 carry each entry as commented YAML directly under the stage's `dependencies:`, at the indentation of the stage's keys, every line starting with the marker `#after-plan-1#` and one space:

```yaml
      dependencies: ["skeleton", "side-stage"]
      #after-plan-1# dependency_why:
      #after-plan-1#   side-stage: "one sentence naming what this stage needs from that stage's finished work"
```

The marker starts a line (after indentation) nowhere else in the file. With the lines commented, the binary of 2026-12-20 gives the same result as without them; with the marker removed, the lines parse as the map of strings that `plan-shape` defines (`dependency_why: BTreeMap<String, String>`). Each plan's "Before this plan runs" has the step, after plan 1 is merged and installed: remove the marker and its space from the start of every line that carries it; run `rg -c '^\s*#after-plan-1# ' <plan file> || echo 0` and see it print 0; run `loom plan verify --strict` with the installed binary; commit.

(O, 2026-12-20) Plan 3 replaces worker rows with typed units, and the binary before plan 3 rejects the new stage key as the binary of 2026-12-20 rejects `dependency_why`. Plans 4 and 5 therefore carry their workers as units in the schema plan 3 pins, as commented YAML in their own stage blocks, every line starting with the marker `#after-plan-3#` and one space, and they carry no prose worker table. Before each runs, the operator removes the marker from every line that carries it, checks that none is left as above, runs `loom plan verify --strict` with the installed binary and commits. Plan 3 pins the schema with a contract built from real unit blocks of plans 4 and 5, held in its test fixtures. No plan converts another. The form, as plan 3 pins it (tested on 2026-12-20 with loom 2.0.4-dev.11 on a scratch copy of plan 1: with the lines commented the result is the same as without them; with the marker removed that binary rejects the unknown key `units`, and a YAML parser reads the units and the waived paths):

```yaml
      #after-plan-3# units:
      #after-plan-3#   - id: w1-store
      #after-plan-3#     owns: ["src/feature_a/store.py", "tests/feature_a/test_store.py"]
      #after-plan-3#     brief: "doc/plans/briefs/<slug>/<stage-id>/w1-store.md"
      #after-plan-3#     lane: "haiku"
      #after-plan-3#     check: ["pytest tests/feature_a/test_store.py"]
      #after-plan-3#   - id: w2-api
      #after-plan-3#     owns: ["src/feature_a/api.py"]
      #after-plan-3#     brief: "doc/plans/briefs/<slug>/<stage-id>/w2-api.md"
      #after-plan-3#     after: ["w1-store"]
      #after-plan-3#     lane: "sonnet"
      #after-plan-3#     why: "the retry budget against streaming callers is open"
```

A unit's `id` is unique in the plan, at most 64 bytes, and may equal a stage id; `owns` is a required key and may be an empty list; every `owns` entry lies inside its own stage's `files:`, and a path claim also resolves under one of the plan's regenerated globs. Ownership of a path ((M), plan 3): it is an error when two units of one stage own overlapping entries, and when units of two stages own overlapping entries and neither stage depends on the other, directly or through other stages; units of stages on one dependency path may own the same path, and so may two units of one stage when one waits for the other through `after`, directly or through other units (the later unit is then the path's owner for review scope and for stray paths). Overlap is decided on the text of the entries, as `check_overlapping_files_without_dependency` compares `files:` at 3d7d3271f: an entry's literal prefix is its text before the first `*`, `?` or `[`, without a trailing slash; two entries overlap when their prefixes are equal or one is a prefix of the other at a path-component boundary; an entry with no literal prefix overlaps every entry. `after` names units of the same stage; `lane` is one of ten strings whose provider is in the stage's `implementers`; `facts`, `creates`, `changes` and `waive` are optional; `why` is blank on a floor lane. Rejected: a conversion stage in each plan (a criterion that reads the plans directory draws the `PlanPath` warning of `loom/src/plan/schema/criterion_hazards/hazard.rs`, and it adds a stage tail to two plans), and keeping the reader of worker rows until plan 5 (it reverses D3.7).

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

None. The two decisions that were open when the plans were specified (the field list of the statistics export, and who writes a stage's unit list) were taken by the operator on 2026-12-20; they are the last rows of the table below.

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
| Worker ceiling | Struck. This row read "6 per provider per plan" and was labelled (O); the operator rejected that reading on 2026-12-20. No provider has a default count limit; today's six native workers per stage is dropped; a per-provider ceiling is a user setting that is off by default ("we're good as you designed it: no hard limits on agy or codex") | O | Ceilings, plan 4 |
| What holds work back | Throttle avoidance only: every ready unit starts; a throttle or overload response backs a provider off and it grows back; no default of the program holds back work loom starts today | O | Ceilings, plan 4 |
| Quota headroom | Shift, never stall: when a provider's used share of a quota window passes a threshold, new units another licensed provider can do go to the provider with more room at the equivalent rung; a unit no other provider can take starts where it was planned; review and fix units stay on Claude | O | Lanes and ladders, Ceilings, plan 4 |
| Who creates Claude subagents | Only the stage's main agent, or a lead engineer it spawned; worker agent types stay leaves, read-only helpers included | O | Ceilings, plans 1, 4 and 5 |
| Subagents of Codex and agy workers | They may write code inside the unit; the stage's main Claude agent is told that they did and what they changed; Claude reviews all of it; their tokens are in loom's accounting | O | Ceilings, Statistics, plans 2 and 4 |
| No accounting, no native subagents | A Codex or agy worker's subagents are enabled only where the provider reports what its children did and their tokens in a form loom counts; otherwise they stay off for that provider, with the reason recorded and shown | O | Ceilings, plan 4 |
| Gate confinement | A stage worktree's `.claude/`, `.loom/` and the `loom test` request directory (`.loom-test/`) are read-only under the gate's confinement, for every host job, on Linux and macOS; a worker of plan 2's `worker-tests` stage builds it | O | plan 2 |
| Old statistics | Archived statistics records from before plan 1 stay readable: the reader accepts and ignores the retired `criteria_kept` key and the new counters take a default when absent. It is the one exception to the rule against readers for an older shape; the before-and-after comparison of gate figures is the operator's evidence that the program worked. It covers both schema versions: the operator's word was "yes" to reading version 1 records too, since the tree at 30ecfcef1 reads only version 2 and all 26 archived records are version 1. Fields with a reading: `schema_version` 1 accepted and handed on as the current one; `WorkingStats.agy` absent, defaulted to zeros of the other arrays' length; `GateStats.criteria_kept` read and never written; the twelve new gate counters absent, defaulted to 0 and told from a recorded zero by `has_run_classes`. A record is never rewritten on read; the writer stays at the current version | O | Statistics, plan 1 (`gate-results`), plan 2 |
| Check ceiling (formerly O2.2) | A fixed default the user can change: 4 check commands at once across the daemon | O, R | Ceilings, plan 2 |
| Stages at once | `loom run -p` stays the bound, default 4, with setting surfaces | O, R | Ceilings, plan 4 |
| Machine budget (formerly program question G3) | Two ceilings with defaults (stages at once, check commands at once), no default limit on workers, waiting figures; no model of the machine; per plan | O, R | Ceilings |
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
| Template size | No byte bound on the reduced template: "i don't want to impose a limit arbitrarily." The bound of 4,200 B and the rule "one fifth of today's template" (D5.3) are struck. D5.2 stands, and the pin tests set each ceiling to the measured size | O | plan 5, D5.3 |
| Project-declared mistake checks | None | O | plan 5 |
| Size bars | Dropped for every plan. Each plan reports lines added and deleted outside tests, per stage, and none is required to delete more than it adds; scope stays. Each mechanism a plan replaces is deleted in that plan, and plan 5 proves that nothing orphaned remains. The bars were the authors' derivation and three of the four plans bound by them failed them when measured | O | P8, Size bars, every plan |
| `loom test` transport | One channel for every lane: a per-stage request directory the worker's sandbox or boundary can write and the daemon reads without following links; the result under the stage's verification records; no relay kind | O | plan 2, D2.2 |
| Red proof beside the implementers | A second checkout of the stage's base for the red proof of a contract, shared between stages that start from one commit where that is sound, else one per stage with contracts. Grounding found sharing unsound, so plan 3 builds one checkout per stage with contracts | O | plan 3, D3.8 |
| Plans 4 and 5 across plan 3's schema change | They carry their workers as units in plan 3's pinned schema, commented behind `#after-plan-3#`, with no prose worker tables; the operator strips the marker before each runs. Plan 3 pins the schema with a contract over real unit blocks of plans 4 and 5. No plan converts another | O | "The form plan 1's verify requires of plans 2 to 5", plans 3 to 5 |
| Plan 2's size | Plan 2 reports both numbers and is not required to delete more than it adds: the pass cache stays and the 17 adapters are additions | O | Size bars, plan 2 |
| This file and the evidence | Committed | O | Evidence |
| Statistics export fields (formerly open decision 1) | The draft field list, plus the operating system family, the languages loom detected, and the stage type standing in for each stage's name; names of plans and stages, paths, commands and prompts never leave the machine | O | Statistics, plan 2 |
| Who writes a stage's unit list (formerly open decision 2) | Option A: the unit list stays in the plan, and code checks each unit's claims again at stage start, holding a unit whose claims do not resolve for the stage session to repair | O | plan 3 (D3.9), plan 4 |
| Old-form plans | `loom plan verify` rejects a version 2 plan whose standard stages carry no units, and a migration aid is offered: "loom plan verify should reject them, but we should offer a 'migration' utility, if possible." The operator asked whether it could be a skill. (M) for the form: the aid is a skill reference, `skills/loom-plan-writer/references/converting-worker-tables.md`: no command and no worker-table reader in the binary, and verify's error for a standard stage without units names `/loom-plan-writer`, that file and `loom install-assets`. The operator's exception to the rule against migration routines, for plan files only | O; the form (M) | plan 3, D3.7 |
| Plans 2 to 5 written ahead of the merges | All four written on 2026-12-20 at 3d7d3271f, while `PLAN-agy-support` ran; each carries a "Before this plan runs" section | O | Status, every plan |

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
| The design of the stage-start check: a held state per unit and a repair command or signal for the session | Plan 3, D3.9 | (M); the check itself is the operator's choice of option A (O, 2026-12-20) | The operator names another way for a stage session to repair a unit whose claims do not resolve |
| The draft field list of the statistics export | Plan 2, "Decisions the operator must still make" | (M) draft, accepted by the operator with three additions (O, 2026-12-20) | The operator writes the list from nothing |
| `dependency_why` entries carried in plans 2 to 5 as commented YAML behind the marker `#after-plan-1#`, turned into YAML by a step of each plan's "Before this plan runs" | "Seams between the plans", "The form plan 1's verify requires of plans 2 to 5" | (M) | Plans 2 to 5 are written only after plan 1 is installed, or they carry no reasons and fail `--strict` under plan 1's verify until someone writes them |
| The three adapter stages of plan 2 and their grouping | Plan 2, "Proposed shape", item 2 | (M) | The author of plan 2 groups the 17 adapters another way |
| The capacity-settings stage of plan 4 | Plan 4, "Proposed shape", stage `capacity-settings` | (M), superseded: the plan folds it into `admission` | The settings surfaces for stages at once and the per-provider counts move into another stage |
| A unit enters the other provider at the equivalent rung, never at `codex astra`; a unit whose own ladder is exhausted is an exception and enters no other provider | Plan 4, D4.7; "Lanes and ladders" | (M), settled by the authors | An operator decision is needed on which rung a unit enters when it leaves its provider, and on what happens to a unit whose ladder is exhausted |
| The stub exception of the skeleton stage | "Glossary", "Skeleton stage"; plan 1, E1; shapes of plans 2 and 3 | (M) | A skeleton stage may hold no stub; shared signatures must then merge with real bodies |
| The export's strings: no free-form string leaves the machine: every string in the export is a member of a closed set compiled into the binary (operating system family, language, stage type, stage status, lane, tier), and a value outside its set is written as that set's fixed `other` member or refused | Plan 2, D2.6, traps and acceptance | (M) | The export carries numbers and the three fields the operator named only; lane, tier and stage status become numbers or leave the field list. As written, plan 2 has six sets and exports no job kind: the gate's counters are numbers |
| Plan 3's acceptance 12 replaced by a contract over real unit blocks of plans 4 and 5 | Plan 3, "Acceptance", item 12 | (M), accepted pending the operator | Plan 3 must pass verify on its own text with units, which it cannot do while it runs: a gate parses the live plan file with the installed binary |
| The contract writer's start as four stages (`contract-beside`, `contract-freeze`, `contract-guard`, then `contract-liveness`), making plan 3 four deep and eight wide | Plan 3, "Proposed shape" | (M), accepted pending the operator | The contract writer's start is one stage that depends on nothing, which the shared stage record does not allow |
| Plan 5 has no inventory stage: members are derived inside the stage that deletes them, by a listing rule per orphan class (K1 to K10) | Plan 5, "Decisions"; its `common.md`, "Orphan classes" | (M), accepted pending the operator | A first stage writes the inventory under `doc/evidence/` and carries a contract over that file |
| One doctrine stage for the template and every other surface | Plan 5, "Decisions" | (M) | Nothing else is possible while the size, delegation and commit-timing pin tests each read several surfaces |
| No stage for code: candidates are decided by the straggler sweep of integration-verify, whose fix worker deletes at most 200 lines in at most six non-test files, no whole hook script and no record kind; past that the operator's session adds a `cleanup-code` stage before the run | Plan 5, "Before this plan runs" and decision C4 | (M), accepted pending the operator | The stage is authored before the run, with a contract on the code the merged tree shows unread |
| Open for the operator, two questions and no departure: the package-manager line of rule 8 names tools only some projects use, on a surface every project loads, and the template keeps it; rule 1 and hard stop 1 name `doc/plans/` while `loom-hooks/plans-path-guard.sh` follows the configured docs root | Plan 5, "Notes for the operator" | questions, not decisions | Each line stays, changes or goes by the operator's word |
| No recorded mistake qualifies as a check under D5.5 | Plan 5, its `common.md`, "Recorded mistakes as checks" | (M), accepted pending the operator | A `checks` stage adds the check the operator names |
| Plan 5's size checks, with no number set in advance: the template smaller than before the plan (read from git, in acceptance; no test holds a byte figure for it); the template and the orchestration skill directory together smaller; the skill directory at most its size before plus 1,500 B; hooks no larger | Plan 5, its `common.md`, "Added by the authors" | (M), accepted pending the operator | The section's bullets stand as written: the skill directory and the hook scripts each strictly smaller |
| Each of the four template ceilings in the pin tests sits within 64 B above the measured size (contract `ceilings-follow-the-reduced-template`) | Plan 5, contracts | (M), ruled by `main` | A test holds a byte figure for the template, or the ceilings equal the measured size exactly |
| The reduced template is the tree's file with six edits: every section outside rules 4 to 7, discipline E, the curation part of rule 12 and the stage part of rule 13 stays byte for byte, and nothing is dropped. Measured at 3d7d3271f: 21,269 B before, 13,259 B after | Plan 5, the template brief | (M) | The template is rewritten, and clauses or rules leave it |
| A paragraph after the six hard stops names four more a worker can break, and a closing block restates them | Plan 5, the template brief | (M) | The hard stops stay six, stated once |
| Orphan classes that a command decides are proved by acceptance commands in integration-verify and knowledge-distill; worker-written lists cover judgement classes only | Plan 5, its `common.md`, "Evidence files" | (M) | The proofs read the worker lists |
| `commands/distill.md` is the home of rule 12's curation mechanics | Plan 5, decision T2 | (M) | The operator names another home |
| Rule 19's table and the whole of KNOWLEDGE-FIRST stay in the template, against D5.3's delete list | Plan 5, the template brief | (M) | The table (1,042 B) moves to the technical-writing skill and two paragraphs of KNOWLEDGE-FIRST (498 B) leave, with the equality test replaced |
| Plan 3's migration aid for old-form plans (a skill reference and one sentence of verify's error; no reader in the binary) is kept on purpose and is no orphan under any class | Plan 5, its `common.md`, "What stays" and class K5 | (M), from the operator's decision on old-form plans | The listing rules would name it as unread code |
| `loom test` is refused under `command_confinement: inherit`, and for a command an adapter recognises as a full run in a standard stage | Plan 2, D2.2 | (M) | A worker can run the whole suite, or an unconfined command, through the daemon from a standard stage |
| The review park rule counts, per file, the well-formed rounds that reviewed it | Plan 2, D2.1 | (M) | The park rule keeps counting full-change rounds per stage, which per-file coverage no longer produces |
| `review-coverage`, `gate-boundary` and the three adapter stages at the first level beside the skeleton; each adapter's parser and narrowing rule in `testrun/adapters/<adapter>/failed.rs` | Plan 2, "Proposed shape" | (M) | They move behind the skeleton, one level deeper, or the 17 rules share one file that three stages would edit |
| A gate job's waited seconds are its queue wait plus the seconds at least one of its commands waited for a check slot; `GateRun.waited_secs` and `GateStats.wait_secs` keep their names | Plan 2, D2.3 and D2.4 | (M) | The figure beside the check ceiling needs a counter of its own, and plan 1's counter keeps meaning queue wait only |
| Contract results held in `results.json` under keys `contract:<id>` | Plan 2, D2.8 | (M) | Held contract results go to a sibling record under the same lock |
| The check ceiling is read by the job child at each slot attempt; the daemon re-reads nothing | Plan 2, D2.4 | (M) | A changed ceiling applies only to jobs the daemon starts after it re-reads its configuration |
| Readings of the check ceiling's surfaces: "the TUI" is the settings screen `loom config` opens; the key has a user value and a project override; "across the daemon" is per project | Plan 2, D2.4 | (M) | The operator names another screen, one scope, or a bound across every project of one daemon |
| The pass cache stays, answering contract and impact-selected runs on a byte-identical checkout after a commit and jobs outside a stage attempt | Plan 2, D2.7 | (M), from ground question 2 | The cache is deleted after its three shared types move out, and those runs execute again |
| The throttle class sits on the unit's end in the queue; `FAILURE_RULES` is untouched | Plan 4, throttle signals | (M), accepted pending the operator | A row is added to `FAILURE_RULES` that nothing reads, and a throttled unit escalates as a failed one |
| The daemon binds a start row to its unit from the first row of the worker's transcript | Plan 4, Claude units | (M), accepted pending the operator | An operator decision is needed on how a start is tied to its unit: the SubagentStart payload carries no description |
| A new side-by-side stage, `native-lane` (seven side by side in all) | Plan 4, stage map | (M), accepted pending the operator | The native lane's files return to `admission` and `dispatch`, and the deleted constant is referenced from two stages' files |
| The native lane's own queue is deleted (`admission_chain.rs`, `runner_chain.rs`, `Phase::Queued`, `--after`) | Plan 4, native lane | (M), accepted pending the operator | Two queues exist and a unit can wait in either |
| `loom subagents start` becomes the session's request for a fix unit | Plan 4, native lane and dispatch | (M), accepted pending the operator | The session has no route to a fix worker under the guard, or the guard exempts fix spawns from the queue |
| Four kinds of queue entry; spawns of `Explore`, `loom-logic-prober` and `loom-advisor` pass the guard without an entry | Plan 4, terms and Claude units | (M), accepted pending the operator | Every spawn of a stage session needs a queue entry |
| A failed unit check is the unit's own only when attributable (no other writer of the stage ran during the check, or an adapter classifies the run as failed tests); otherwise the check is confirmed in a run no other writer overlaps, an overlapped run is void and repeated at most three times, and then the entry is undecided and goes to the stage session with both outputs, charged to no unit | Plan 4, dispatch | (M), accepted pending the operator | A unit escalates on a build that another unit's half-written file broke, or an unattributable failure loops |
| "A conflict between units" means a confirmed failing output that names a path another unit owns | Plan 4, D4.9 | (M), accepted pending the operator | No lead is queued for a conflict, since nothing else detects one |
| An attempt that ended by throttle, was lost or ended by a daemon stop is queued again on the same rung at most twice | Plan 4, dispatch | (M), accepted pending the operator | Such a unit is retried without bound, or escalates at once |
| The daemon reads its ceiling keys again on every tick, and `loom run -p` overrides the stages key for that run | Plan 4, dispatch | (M), accepted pending the operator | A changed key applies at the next `loom run` |
| The daemon never picks effort `xhigh` | Plan 4, skeleton | (M), accepted pending the operator | An operator decision is needed on which unit fact marks a hard unit |
| `loom subagents watch --queue` and a bounded Stop-hook rule tell the session which units are admitted | Plan 4, Claude units | (M), accepted pending the operator | The session learns of admitted units only from a guard denial |
| After a cut, signals inside 60 seconds cut nothing, and a signal is applied once | Plan 4, admission | (M), accepted pending the operator | One overload episode halves a limit on every tick, and a daemon restart backs off again on rows already applied |
| A working limit is dropped when it is back at the count it was cut from; growth after a cut depends on clean ends alone | Plan 4, admission | (M), accepted pending the operator | A limit stands for the rest of the run after one event |
| The shift threshold is a user key, `ceilings.shift_percent`, default 75, the figure the tree holds | Plan 4, skeleton and admission | (M) | The threshold is a constant |
| A start that cannot be bound to its unit: the token is never given back, the entry runs unbound and ends when every unbound start of its agent type has returned, with an alert line | Plan 4, Claude units | (M) | An unreadable first row stalls the unit or lets it be spawned twice |
| Native subagents are on for a provider only while a passing record of `loom subagents probe` exists for the installed version of its program; the daemon runs the probe by itself, once per provider and version, beside the provider's first unit, and the keys `native.codex_subagents` and `native.agy_subagents` set to false stop it | Plan 4, native subagents | (M) | The operator runs the probe by hand after every install, and a forgotten step leaves subagents off |
| A single token figure for parent plus children, with no split, does not count as reported: each child needs token figures of its own, and a record no reported child accounts for fails the gate (stage `native-subagent-tokens`) | Plan 4, native subagents | (M) | A documented combined figure counts as reported |
| A unit whose lane cannot start (the provider's program is missing) and that no licensed provider can take runs on Claude at the equivalent rung | Plan 4, admission | (M) | The unit waits for a program that is missing, or the stage fails |
| Bounds in plan 4 the operator has not reviewed: at most three void confirmation runs of a unit check, at most twelve check jobs of one stage at once, the unit Stop rule at most three times | Plan 4, "Decisions" | (M) | The operator sets each bound, or a bound becomes a setting |
| A file changed outside every unit's `owns` is listed by the daemon and named in the unscoped review's brief | Plan 4, dispatch | (M) | Nothing reports a write outside a unit's territory |
| Plan 4's stage map: `queue-skeleton` and `native-skeleton` side by side; then `admission` (with the capacity settings folded in), `throttle-signals`, `claude-units`, `native-lane`, `dispatch`, `native-subagents` and `native-subagent-tokens`; then `doctrine`: depth three, width seven | Plan 4, stage map | (M) | The skeleton is one stage, the settings return to a stage of their own, or native subagents or their token readers join another stage |
| A fix request that names an exhausted entry's id takes that entry over | Plan 4, dispatch | (M) | An exhausted unit's dependents never start |
| `failed_tests` returns `None` when the distinct names it found do not number the failures the adapter's own parse counts in the same output | Plan 2, D2.5 | (M) | A parser that names fewer tests than failed lets a narrowed rerun pass over a test that still fails |
| The unproven mark on an adapter's parser is recorded at run time and changes no decision: the adapter trait gains `failed_tests_proven()` (false for the eight names of the constant `UNPROVEN_FAILED_PARSERS`), a narrowed rerun of such an adapter is recorded with a summary line starting with `UNPROVEN_RERUN_MARK`, `GateCriterionRun` gains `unproven` and `GateStats` gains `reruns_unproven` (both optional on read and skipped when unset). The mark also stays a row in the fixture's `PROVENANCE.md` and the first doc-comment line of `adapters/<adapter>/failed.rs` | Plan 2, D2.5; worker `w6-unproven-mark` of `verification-skeleton`, worker `w3` of `check-concurrency` | (M), ruled by `main` | The mark has no effect at run time, or the operator chooses what an unproven parser may not do |
| `loom test` exits 124 on a timeout, 125 when the job was refused or cancelled and 75 while the job is still pending (the same command run again keeps waiting for it); at most 12 test jobs of one stage are queued or running, and a 13th is refused with kind `Capacity` | Plan 2, D2.2 | (M) | The operator sets the codes or the bound, or the bound becomes a setting |
| The recorded runner outputs under the plan's fixture directories are frozen as harness of the adapter stages' contracts: the contract session copies them and no worker edits them; `PROVENANCE.md` and `TESTS.md` stay with the workers | Plan 2, D2.5 | (M) | A worker may edit a recorded run to make its parser pass |
| The proof of the read-only control directories is the policy contracts in the run (they read the generated confinement policy and launch no confined process), plus a launched command in CI and an operator check with `loom test` in the worktree of an executing stage (the plan's section "After this plan is installed"), because no gate can start a nested sandbox | Plan 2, D2.2, stage `gate-boundary` | (M) | The operator names another place for a launch |
| `TestRequest.exclusive`, set only by a host-side caller, makes a test job take every check slot: a unit's check marked `exclusive` is honoured when the daemon runs it and never for a worker's own `loom test` call | Plan 2, D2.2 and D2.3 | (M) | The mark has no effect on a unit's check |
| Doctrine raises the orchestration skill's byte ceiling by about 1.3 KB and the standard stable prefix's by 14 bytes | Plan 2, stage `doctrine` | (M) | The doctrine text is cut to fit the ceilings as they stand |
| A test job reports the command's exit code without the zero-test guard, and may run up to one tick into a landing's gates | Plan 2, D2.2 | (M) | The guard runs on test jobs, and the drain cancels them before a landing starts |
| Plan 2 rewrites the capture directory in the recorded runs under `loom/src/testrun/fixtures/` of ten adapters, six of its own and four of adapters plan 1 changes (cargo-test, go-test, pytest, vitest): the prefix becomes `/home/user/project`, every line is kept, the adapters' existing parser tests run on the result, and one search over the fixture root proves none is left | Plan 2, worker `fixture-paths` of `adapters-native-mobile` | (M), placed by `main` | The four directories go to plan 1's worker r2, or stay as recorded with a session's directory in tracked files |
| The export carries workers by lane and tier per plan, not per stage | Plan 2, D2.6 | (M), put to the operator | The figure is per stage, as the draft field list reads |
| A standard stage's criterion outcomes keep plan 1's grouping (held first, then executed in criterion order, then narrowed reruns in criterion order) instead of one strict index order | Plan 2, D2.3 | (M) | Plan 1's job wiring has to sort its outcomes by index |
| Under Seatbelt and under `inherit` confinement a double-forked orphan of a timed-out command that ran beside a sibling command survives that timeout; criteria still run concurrently there | Plan 2, D2.3 | (M) | Such jobs run their criteria one at a time |
| Plan 2 adds statistics record fields as additive fields with a serde default and changes no schema version; the export's languages come through one such field | Plan 2, D2.6 | (M), settled by `main` | Plan 2 moves the schema version, and every record written between plan 1 and plan 2 is skipped |
| One freeze checkout per stage with contracts, never shared, with its own cache and the host seeds reused | Plan 3, F1 | (M) | Stages that start from one commit share a checkout under a lock and wipe ignored output between freezes, which gives up the warmth sharing was for |
| The contract writer is a companion session named in `Stage.contract_session` | Plan 3, K2 and K3 | (M) | The writer is a subagent of the stage session, which could then freeze contracts it shaped; relay, sandbox and budget need new plumbing |
| `check` is a list of acceptance criteria; `facts` has defaults; `why` is a string | Plan 3, the unit schema | (M) | `check` is a list of plain strings with no timeout, and every unit writes all three facts |
| A lane's provider must be in the stage's `implementers` | Plan 3, V1 | (M) | Plan 4 refuses it when it fills the queue instead |
| What a path claim is (measured: 231 claims in 6,195 spans, one false failure); a contract file and a harness path need no unit owner; YAML values are no claims | Plan 3, P1 and P2 | (M) | D3.3 checks only unit briefs and `owns`, or fails shortened paths; or a unit must own every contract file, though the contract writer writes it |
| Symbol matching by segments, both segments in one file for a qualified name, a note for a name too common to scan, one summary line past 50 files | Plan 3, P5 | (M) | Every tracked file holding a short common word draws a warning |
| Regeneration runs in a temporary checkout with the provision snapshot and the exact merge stores the result; the entries travel as a snapshot taken at init, not on the stage record | Plan 3, R2, R4 and U3 | (M) | The command runs in the stage worktree, which moves a verified branch and forces a full acceptance rerun; or the list rides `PlanIdentity` with eight literal sites |
| The unit-claims record, `loom stage units show` and `amend`, two refusals for a held unit, and the units section of the signal (code in `stage-start-claims`, not doctrine) | Plan 3, C2 to C5 | (M) | A held unit is shown in the signal only and nothing refuses its start before plan 4 |
| Every unit is a worker, one-unit stages included | Plan 3, the unit schema | (M) | The session of a one-unit stage writes the code itself, and a native lane cannot be written for such a unit |
| Ownership of a path by units: an error for overlapping entries inside one stage and across stages with no dependency path between them; allowed along a dependency path, and inside a stage when one unit waits for the other through `after` | Plan 3, the unit schema, V1 | (M), ruled by `main` | Each path has one owning unit in the whole plan, and a handover of a file inside a stage needs a second stage |
| The migration aid's surface (plan 3, decision V6 in its `common.md`, section "Stage `units-verify`"). Stage `doctrine`: worker `w3-refs-rest` writes `skills/loom-plan-writer/references/converting-worker-tables.md` from text its brief gives whole, worker `w1-skill` adds its row to the reference table of `skills/loom-plan-writer/SKILL.md`; contracts `conversion-reference-states-its-rules` and `verify-names-an-existing-reference`. Stage `units-verify`: worker `w1-units-rules` adds the sentence to verify's first error for a standard stage without units (it names `/loom-plan-writer`, `references/converting-worker-tables.md` and `loom install-assets`), worker `w3-tier-tests` writes the fixture project `loom/tests/fixtures/old-form-plan/`; contract `old-form-plan-names-the-conversion`. integration-verify has the reported step CONVERSION, in which one subagent converts a copy of the fixture by the reference | Plan 3, V6 and D3.7 | (M), from the operator's decision on old-form plans | The aid is a command with a reader in the binary. Revisit: delete the reference, its row, the sentence, the three contracts and the fixture when no plan with a worker table is left that anyone means to run, at the earliest after plan 5 merges |
| Details of the migration aid: it is a reference of the plan-writer skill and no skill of its own; the sentence in verify's error is printed once per report; the proof is the fixture and one followed run; a lead row and every Tier cell that is no lane are put to the author; a table in prose is tied to its stage by the heading above it; the reference cuts the reason and one effort or agent note from a Tier cell as plan 1's grammar does | Plan 3, V6 | (M) | The aid becomes a skill of its own, the sentence repeats per stage, or the reference guesses a lane for a cell it cannot read |
| A limit of the migration aid, for the operator: the conversion is a session following a text, two conversions may differ, and a passing verify does not show that an `after` is right | Plan 3, "Decisions", the fifth limit | (M) | The operator asks for a deterministic converter, which grounding found cannot derive the order between workers |
| Limits of plan 3 the operator should know, beside the migration aid's: the contract writer has no reliable local build (it works in a worktree the implementers are editing, and the freeze job at the base is its truth); the write-deny on contract and harness paths covers literal paths for a Claude stage session and its subagents, while a harness glob with a wildcard before its last segment and Codex and agy units are held by the commit guard and by the freeze voiding itself; two stages estimate above ninety minutes (`contract-freeze` about 115, `units-verify` about 105); one checkout per stage with contracts, since sharing did not survive grounding. Plan 3's own contracts freeze under the earlier rule (a build failure is red) and several would be refused under its decision F3, which binds the plans after it | Plan 3, "Decisions", "Limits the operator should know" | (M) | The operator asks for a stronger guarantee on one of them, which changes the stage that carries it |
| One doctrine stage of six workers | Plan 3, stage map | (M) | Two doctrine stages in sequence, one level deeper |
| The sole standard stage of a one-stage plan passes the integration-verify type at the one call of `classify`, which keeps its signature | Plan 3, stage `single-stage` | (M) | `classify` gains a parameter, and plan 1's contract and unit test change |
| A check of a stage with unfrozen contracts does not pass, and completion's refusal tells the stage session the writer is still working | Plan 3, F5 | (M) | A daemon-started check can pass a stage whose contracts are not frozen |
| The stage session's write-deny on contract and harness paths holds for the whole stage | Plan 3, F4 | (M) | The commit guard alone separates the two parties |
| One field on `TreeWriters` for the live contract writer session; the writer keeps its own heartbeat file | Plan 3, K6 and K8 | (M) | The worker-out refusal does not see a live writer, and its heartbeat overwrites the stage's |
| The skeleton writes some small bodies whole instead of stubs | Plan 3, stage `compiled-skeleton` | (M) | Each becomes a loud stub and a later stage owns a file two stages need |
| The size bars | "Principles", P8; "Size bars" | (M), struck by the operator on 2026-12-20 | Done: no plan is required to delete more than it adds |
| A review unit counts against the Claude ceiling; a unit's effort comes from the lane table unless a fact of the unit says otherwise | Plan 4, D4.10 | (M), to be grounded | Plan 4 decides both from the tree |
| An integration check takes every slot of the daemon while it runs, so no other check command runs beside it | "Ceilings, concurrent checks and the machine budget"; plan 2, D2.3 | (M) | Integration checks run one at a time among themselves but may share the daemon with unit checks |
| loom's own file paths and symbols in code maps, deletion lists and ground-first pointers | "Principles", P6; "How to use this file", item 10 | (M) | Those sections state loom's own tree in terms free of toolchain names |
| The pass cache deleted if the record answers what it answers | Plan 2, D2.7 | (M) | The cache stays whatever ground question 2 finds |
| The first run of a one-stage plan starts as G2 says; only the confirming run comes from G7 | G7; plan 3, D3.6 | (M) | A one-stage plan's first run follows another rule the operator names |
