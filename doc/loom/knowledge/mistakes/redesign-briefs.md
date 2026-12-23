# Redesign Briefs

> Redesigns that tuned a broken mechanism

## Fix plans that tune a broken mechanism instead of replacing it

**What happened:** The planner-hosted-review plan answered "pointers move erratically, stop suddenly, lack names" by tuning the existing pointer (20 Hz sampling, constant-speed glide, replay, name chip). The pointer is a text caret (`caretPositionFromPoint` → anchor + character offset, `web/src/plan/live/pointer-input.ts`), so it still snapped between characters and vanished over whitespace; the operator reported the same issues after the plan merged. The same plan kept colour assignment keyed on the person id and left two own-avatars in the header (`PresenceBar` plus `PersonMenu`).
**Why:** Grounding read the pointer pipeline's knobs but never asked what a sample represents, and no stage reproduced the complaint in a real two-person browser session before or after the change.
**Prevention:** For a UX complaint, the plan states the mechanism's model (what is sent, what is drawn) and checks it against the complaint before choosing fixes; acceptance includes a reproduction of the reported symptom in the real UI (two browser contexts for presence), failing at base.
**Fix:** Pointers rebuilt on position coordinates; colours hashed from the display name with a hue shift; the header shows you once.

## Pointer redesign briefed without the operator's earlier implementation

**What happened:** the shared-pointer redesign (block-relative coordinates, 8 Hz, curve playback) was briefed to a worker that built it from scratch over about an hour. The operator already had a working coordinate pointer implementation in a sibling project, which the brief never mentioned.
**Why:** the main agent briefed from this repository's code alone and did not ask whether a reference implementation existed elsewhere.
**Prevention:** before briefing a redesign of a common feature (live pointers, presence, editors), ask the operator once whether a prior implementation exists in another project, and point the worker at it to port and correct rather than invent.
**Fix:** none in the tree; the redesign was kept.

## A Throughput Review Was Answered With Tuning Proposals

**What happened:** asked why loom plans come out serial and thin, and why a modest stage took three hours, the main agent proposed a stub scaffold with a freeze sentinel, sub-phase timing spans, doctrine wording edits and a merge rule for ledgers. The operator rejected the scope. Contract writers already run their contracts against stubs in the scratch directory, which the freeze discards, so the stub proposal changed little. The list added mechanisms without stating how each one shortens a plan, widens a stage or cuts the repair cycle. The operator asked for major changes to the execution model, investigated through sonnet and opus subagents.

**Why:** each proposal took an existing mechanism (the freeze, review rounds, the stage test, the doctrine caps) as fixed and adjusted it. Where stage time goes had not been measured, and no proposal asked whether the mechanism should exist in that form. The stub proposal rested on a subagent's reading of `freeze.json`; nobody read what a contract writer does before the freeze. The main agent also ran detail checks itself.

**Prevention:** for a throughput or quality complaint, write beside every proposed change the measured cost it removes (critical-path minutes, failure loops, sessions) and drop a change that has none. Before proposing a mechanism for a session type, read what that session does in a real transcript. Question the unit of work (stage, freeze, review round) before tuning it. A main session sends each fact-finding question to sonnet and each design question to opus, and keeps its own turns for the synthesis.

**Fix:** none in the tree; the review continued with delegated measurements and design studies.

## Local Run Statistics Were Presented as loom's Performance

**What happened:** a throughput review quoted stage and plan durations from one installation's statistics (`~/.loom/stats/plans`, 26 runs, most of them loom building loom) as if they described loom. The operator pointed out that loom is used by dozens of people across hundreds of projects, that no analytics exist, and that on large codebases the performance is far worse than those medians.

**Why:** the only measured data was local, and the report did not state its scope.

**Prevention:** state with every measured figure which installation and which projects it comes from, and treat it as one sample. Set design goals and acceptance bars from structure (dependency depth, runs repeated on an unchanged tree, sessions replaced, work that waits on work it does not need), which holds for any codebase size. Expect every per-run cost (cold builds, full-suite runs, exploration) to grow with the codebase.

**Fix:** none in the tree.

## Headless Claude Workers Were Proposed Where loom Already Launches and Polices Its Sessions

**What happened:** the design for daemon-scheduled workers made Claude Code's headless mode (`claude -p`) the Claude backend, listed "headless workers under the subscription login" as an operator decision, and commissioned a documentation study of headless flags. The operator answered that loom always runs Claude under the user's login, that almost nothing in loom uses `claude -p`, and that it is not needed.

**Why:** the design started from a platform feature and its documentation and never named the loom mechanism that covers the same need. loom already launches and supervises Claude sessions itself (stage, contract, adjudicator and resolver sessions), records every subagent start and stop through its hooks, and can refuse a spawn in the spawn guard. `mistakes/plan-authoring.md` records the same fault for the advisor tool.

**Prevention:** state the requirement first (here: the daemon decides which unit runs when and on which lane). Then name the loom mechanism that already does the job and what a platform feature adds that the mechanism cannot. With nothing to add, build on the mechanism. Before listing an operator decision, check that loom does not already behave that way.

**Fix:** the metaplan's plan 4 builds on loom's own session launcher and spawn guard; headless mode is listed as a rejected direction.

## A Rebuild for Every loom Project Was Argued in Rust Tooling Terms

**What happened:** the execution-rebuild metaplan stated gate cost and its remedies in the terms of loom's own toolchain: Cargo criteria, clippy, the Cargo target lock, a single-crate repository. The operator read it as written by someone who did not know that loom, though written in Rust and often used to build itself, drives hundreds of projects in many languages and environments. The operator then restated the first requirement: stages must stop running every test again, repeatedly, for minor defects that are fixed in seconds, which has cost hundreds of hours. The same session repeated the fault one exchange later: its question to the operator about the machine budget argued from the size of loom's own cold build, and the operator answered that this was again thinking about Rust alone and asked for loom in general.

**Why:** every measurement and transcript behind the program came from loom building loom, and the design text kept the vocabulary of its evidence. The requirement had been written down as "no check runs twice on unchanged input". A fix changes the input, so that wording leaves out the reruns the operator meant: the gate designs reuse a result only for an unchanged tree or for an edit outside the files a check reads, and the metaplan itself notes that in a single-package repository every criterion reads the whole package, so the gain is between packages and languages. The repeated question quoted the figure from the document under review and labelled it as loom's own; the label did not change that the question was still framed by it.

**Prevention:** state a verification problem and its remedy in terms that hold for any language and runner: a check, the files it reads, a selection of tests, a full run. Keep toolchain names to the acceptance commands of a plan that changes loom's own code; elsewhere give a second example from another ecosystem. Before a verification design is settled, walk it through a single-package project in another language and state what a one-line fix reruns there. Write the operator's requirement into the objective in the operator's words, and test each design against it. Put a question about capacity, isolation or cost in terms every project has: a checkout, its dependencies and build output, its test data, a machine, an account's quota. A figure from loom's own repository is no argument in such a question, labelled or not.

**Fix:** none in the tree.

## A Who-Spawns Rule Took the Advisor's Exploration Away

**What happened:** the rebuild-cleanup plan applied "only the main agent or a lead engineer creates subagents" to `loom-advisor`. Its body lost the `Explore` delegation and asked the orchestrator to run the sweep instead, and a test pinned that. The follow-up question to the operator then proposed removing the advisor's `Agent` tool as well.

**Why:** the rule was read as covering every agent the main agent spawns, read-only ones included. Nobody asked who would do the exploration afterwards: the main agent, which orchestrates and never explores.

**Prevention:** before removing an agent's delegation, name who does that work next and check it against the orchestrator's role. An agent that diagnoses or designs sends `Explore` itself, on a cheap tier; no rule or question may hand its exploration to the main agent.

**Fix:** `agents/loom-advisor.md` delegates to `Explore` again, the template names the advisor beside the lead engineer, and `delegation_doctrine_contract_tests.rs` pins the spawn line.
