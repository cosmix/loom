Read doc/plans/briefs/rebuild-cleanup/common.md first, in full. Its decisions are settled: a worker that finds the tree contradicts one stops and reports and changes nothing on its own.

# cleanup-doctrine / orchestration-skill

Plan: doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md (plan 5 of the execution-rebuild program). Stage: `cleanup-doctrine`. Worker: `orchestration-skill`. Lane: codex sol; common.md rule 15 binds you (why: deciding which sentence a session still acts on is reading behaviour, and the received text needs placing). Estimate: 20 minutes.

Every figure in this brief that names no other commit was read at 3d7d3271f, before plans 1 to 4 changed the skill, and is a hint. The anchors were checked again at a70818d95, after those plans merged; a row that names that commit holds there. Read every range again on the stage base. Anchor each edit by heading or sentinel phrase, never by line number. A statement here about the tree is a condition to check.

## Files

Owned (write):

- skills/loom-orchestration/SKILL.md
- skills/loom-orchestration/references/logic-probe.md
- doc/evidence/execution-rebuild/cleanup/orchestration-skill.md

Read only:

- doc/plans/briefs/rebuild-cleanup/common.md
- CLAUDE.md.template (the template worker edits it in the same stage; as your first act copy it to the scratch directory when it still holds the heading of rule 4; when that heading is gone, the template worker's evidence file quotes every sentence that left)
- doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/template.md, sections "What leaves, and where it lives" and "Rules 4 to 7, sentence by sentence" (the sentences you receive)
- doc/evidence/execution-rebuild/cleanup/template.md (the template worker's evidence file; it may appear while you work)
- doc/loom/knowledge/patterns/doctrine-cross-surface.md (whole)
- loom/src/orchestrator/signals/tests_doctrine.rs, tests_doctrine_blocks.rs, tests_doctrine_waiting.rs, tests_doctrine_v2.rs and the other test files named under "Pins"
- doc/plans/execution-rebuild/index.md, sections "1. Tail and shape" decisions E1 to E5, "4. Native units and admission" decisions D4.1 to D4.10, and "5. Cleanup"
- the doctrine briefs of plan 1 that cover this skill and the shared blocks, in the bundle `tail-and-shape` beside this plan's own bundle (what plan 1 rewrote in this skill); the skill at the stage base is the truth, these say why it reads as it does
- the doctrine briefs of plans 2, 3 and 4, in the bundles `verification-core`, `compiled-plans` and `native-units-and-admission` beside this plan's own bundle. The finished plan files are ignored by git and absent from a stage worktree: what they retired is in doc/plans/briefs/rebuild-cleanup/retired-phrases.md

No other path is yours. A member outside these paths goes under "Outside my files" in your evidence file. The skill is markdown: you need no build and no test run, and you run no `loom check`, no `loom stage` command and no install. Put a mistake, a decision or a surprise in your report.

## Why this stage exists

The orchestration skill is the one document that tells a session how to spawn and wait. Plans 1 to 4 made the daemon take the gate timing, the dispute wait, the unit queue, the lanes and the ladder. The skill still tells a stage session to take those decisions. A session outside a loom plan has no daemon and still delegates by itself, so the skill keeps the delegation text such a session needs. Meanwhile the template worker takes Rules 4, 5, 6, 7 and the dispute part of Rule 13 out of `CLAUDE.md.template` and sends them here.

Three duties: RECEIVE what the template stops carrying, SEPARATE what applies outside a daemon-run stage, DELETE what a daemon-run stage no longer reads. The skill grows only by what it receives, and the template and the skill together end smaller than they started.

## Duty 1: RECEIVE

### Procedure

1. Your input is the brief of the template worker (the two sections named under "Files") and the table below. The template worker runs beside you, so its evidence file may not exist when you start: read it before your last edit when it does, and place what it lists beyond the brief. A missing file is no reason to stop.
2. For each such sentence compare it with the skill clause by clause, on the stage base. A sentence is **carried** when the skill states the same instruction in the same strength, in any wording. A sentence that shares a topic and omits a clause is **not carried**: the omitted clause arrives.
3. A carried sentence needs no edit. Record it with the skill's anchor (a sentinel of at most 8 words, on one line).
4. A sentence with no copy arrives, written once, in the skill's own words if they are shorter, under the placement table below. Mark each: "arrives, <bytes>".
5. A sentence that plans 1 to 4 added to the template rules (their doctrine stages edited those rules) follows the same test. Examples to expect, each to verify: plan 1's one-worker-per-independent-piece bullet (the skill carries it in Rule 7 point 3), the gate paragraph "The gate runs itself" (Rule 4), the lanes and ladders sentences (Rule 7 point 3 and 4), the verdict-wait sentence "reports a refused filing with the command to rerun" (review-loop step 4), the skeleton-stage exception (stays in the template; no copy needed). Plan 4's wording about the unit queue: if the template worker moved it here, check it against what plan 4's doctrine already wrote in the skill, and add nothing the skill already says.
6. A sentence the stage signal carries byte for byte (the stable prefixes: `BLOCK_F` for the dispute and block mechanics, the commit-timing text of `helpers.rs` and `cache.rs` for the end sequence and the Host job states) is not copied into the skill unless the template worker's row names the skill as home. `BLOCK_F` is pinned to the three stable prefixes; the pattern file says the skill carries no copy of it. When a row sends dispute mechanics to the skill, put the row under "Kept out: carried by the signal" with the prefix constant that holds it, and report it in your final message so the main agent can confirm. The block sentence is the exception and arrives: `generate_knowledge_stable_prefix` (`loom/src/orchestrator/signals/cache.rs`) does not append `BLOCK_F`, the skill names no `loom stage block` at a70818d95, and the reduced template points both kinds of session here.

### Sentences with no copy in the skill at 3d7d3271f

Quote each in full in your evidence file from the template worker's own list. This table is the starting point: verify each against the stage base. A "partial" copy leaves the quoted clause to arrive.

| Template sentence (rule) | Bytes | State at 3d7d3271f | Goes |
| --- | --- | --- | --- |
| "**When to commit — at exit.** Exception: commit before filing a block or dispute when the stage cannot finish." (Rule 4) | 112 | no copy | Rule 4 section, after the commit command paragraph |
| "commits happen ONLY as the final step of the stage — never mid-stage" (Rule 4; hard stop 3 "only as its final step") | about 60 | no copy; the skill states when a commit is legitimate, never that it is the last act | Rule 4, first paragraph |
| "Completion is the session's last act: `loom stage complete` prints `Host job: <state>` first. Run it alone; at most `2>&1 \| tail -N` may follow it. `requested`/`pending`/`stopped`: rerun; `failed`/`rejected`/`refused`: fix, commit, rerun; `completed`: stop." (Rule 4) | 257 | no copy in the skill; the stage signal carries it (`helpers.rs`, `cache.rs`) | Rule 4, last paragraph, only if the template row names the skill as home (step 6) |
| "`loom request status <id> --wait 90` # its own Bash call, after the commit command returns" (Rule 4) | about 50 | partial: the skill carries the command and `--wait 90`, not "its own Bash call" | Rule 4 commit paragraph, one clause |
| "Stage `git add <specific-files>` only, never `-A` or `.`" (Rule 4) | 81 | partial: the skill says `git add <specific-files>` and never `git commit`, not "never `-A` or `.`" | Rule 4 commit paragraph, one clause |
| "Commits follow Conventional Commits: `type(scope): description`, type `feat` `fix` `refactor` `test` `docs` or `chore`, one commit per concern." (Rule 4) | 143 | partial: the skill shows `"type(scope): description"` in the command | Rule 4 commit paragraph |
| "Subagents code and report; the main agent fixes and owns git (hard stop 3)." (Rule 5) | 75 | partial: the coordinator preamble says "The main agent fixes" and never to commit | under the heading, in the Rule 6 worker-preamble paragraph, not in the pinned preamble blocks |
| "Loom's SubagentStart hook gives typed subagents `loom-hooks/_subagent-preamble.txt`; never paste it. Codex and agy workers use their own preamble." (Rule 5) | 146 | partial: the skill says the hook adds the preamble to typed subagents | under the heading, in the `WORKER PREAMBLE` lead-in sentence |
| "Subagents are ONE-SHOT: brief completely, wait, harvest once, let it end. A follow-up is a fresh spawn of the same type." (Rule 6) | 122 | no copy; the waiting block says "Harvest each worker's terminal report exactly once" | under the heading, Rule 6, beside the ownership table sentence |
| "Never pass `name` to a subagent spawn (agent teams are the exception): a named spawn idles as a teammate instead of stopping, so `loom subagents watch` cannot bind it and a named `loom-code-reviewer` records no review round." (Rule 6) | 226 | partial: the coordinator preamble says "never pass `name`", the review loop says "without `name`"; the general rule and its reason have no copy | under the heading, Rule 6, beside "Spawn workers BY AGENT TYPE" |
| "Outside a stage the watch exits 5 (no `LOOM_STAGE_ID`, `LOOM_SESSION_ID`, `LOOM_WORK_DIR`) and a background Agent-tool subagent reports its own completion." (Rule 6) | 155 | no copy | under the heading, as a paragraph after the pinned waiting block, outside its bytes |
| "Check skills and agents first; the prompt-submit hook names matches and their invocation. UI or visual work loads `loom-frontend-design` via `/loom-skills`." (Rule 7) | 156 | no copy | nowhere: the sentence stays in the template, in the section `### 4-7.` |
| "`loom-code-reviewer` ... Read-only code/security/architecture review" (Rule 7 table) | about 40 | partial: the skill spawns the reviewer and says it lacks the signal | review loop step 1, one clause |
| "Fable-tier work has no pinned agent type; pass the model override at spawn." (Rule 7) | 75 | partial: point 3 says what fable implements | under the heading, Rule 7 point 3, after the fable sentence, outside `BLOCK_B` bytes if `BLOCK_B` survives |
| "Outside a loom stage, with the Codex plugin installed, delegate codex work to `codex:codex-rescue` or `/codex:rescue`; agy runs only as a native worker inside a stage." (Rule 7, as it reads at a70818d95) | 167 | no copy | under the heading, Rule 7, a paragraph outside `BLOCK_B` |
| "wiring, boilerplate, fixtures, renames, doc sync, contained unit tests, mechanical review fixes" (Rule 7, developer row) and "stateful verification, behavioural review fixes; refactors to spec" (engineer row) | about 160 | partial at a70818d95: point 3 states when each tier takes a piece and lacks these examples | Rule 7 point 3, outside `BLOCK_B` bytes: one sentence after the block; write only the examples point 3 lacks |
| "blocks only a credential, a host install or a decision only a person can make with `loom stage block <stage-id> "<what is needed and why>"` (refused while the latest `loom stage complete` shows a failure a dispute covers)" (Rule 13) | about 200 | no copy; the prefix of a `knowledge` stage has none either | Rule 4, last paragraph. Keep the literal `loom stage block <stage-id>` |
| "The same mistake made twice goes to a subagent one tier up (Rule 7), briefed with the task, both attempts and their evidence." (discipline F, last sentence) | 126 | partial at a70818d95: Rule 7 point 4 moves a failed task one tier up | under the heading, Rule 7, outside `BLOCK_B` bytes; only the clause point 4 lacks |
| "a subagent reports either to its orchestrator" (Rule 13: dispute and block are the main agent's) | about 56 | no copy | under the heading, Rule 6, one clause |

Tried at a70818d95: the two level-2 headings with their two sentences took 294 B, the arrivals 1,601 B, without the block sentence. The directory `skills/loom-orchestration/` may grow by at most 2,600 B (common.md, T5), so make the class K5 deletions first and word each arrival tightly. Four strings are held by wiring checks and stay literal, each on one line: `codex:codex-rescue`, `loom-hooks/_subagent-preamble.txt`, `Subagents are ONE-SHOT` and `loom stage block <stage-id>`, beside `Conventional Commits` and `Fable-tier work has no pinned agent type`.

Sentences with a full copy at 3d7d3271f, to confirm (quote the skill anchor in the evidence file):

| Template sentence | Skill anchor |
| --- | --- |
| Rule 4 conditions (every subagent returned, review clean, failures fixed) | "The commit is legitimate only once all three hold" |
| Rule 4 "git add <specific-files>" then `loom stage commit`, `--wait 90`, never `git commit` | "Commit with `git add <specific-files>` then `loom stage commit <stage-id>`" |
| Rule 5 what a subagent may run: compile freely, test its module, never the full suite, integration-verify through `loom check integration-verify`, the main agent fixes | the coordinator preamble line "Compile freely. Workers test their code with `loom test -- <command>`" (inside a pinned fenced block; do not edit it) |
| Rule 6 "Two subagents never write one file" | "Two subagents never write one file; serialize in one subagent or split stages" |
| Rule 6 waiting bullet, inside a stage | the whole `Checking on subagents` block (pinned as `BLOCK_C`) |
| Rule 7 rows developer, engineer, senior, lead, Explore, advisor | Rule 7 point 3 (HAIKU, SONNET, OPUS, LEAD), Session start (Explore), point 5 (advisor) |
| hard stop 6, discipline E, Rule 7 delegation paragraph (cost decision, 20 lines, 2 files, one command, fable delegates, cheapest tier, one tier up after a failure) | Rule 7 points 1, 3 and 4 |

## Duty 2: SEPARATE

A session outside a loom plan has no daemon, no unit queue and no signal. It delegates by itself. The skill keeps what such a session needs under one heading that says so.

### Heading

Add a level-2 heading with this text:

```text
## Outside a daemon-run stage
```

It sits where `## Rule 6 — Subagents` sits today, after Rule 4 and before `## Plan version 2 stages`. Under it, as level-3 headings with their text unchanged:

- `### Rule 6 — Subagents`
- `### Rule 7 — Model allocation`

A heading's anchor comes from its text, so `#rule-7--model-allocation` and `#rule-6--subagents` still resolve. The plan-writer skill with its references on parallelization and stage sizing, `commands/pressure.md` and a code comment in `loom/src/orchestrator/signals/format/helpers.rs` cite the headings as "`## Rule 6 — Subagents`" in prose (checked at a70818d95). Those files are not yours. List each citing site under "Outside my files" with the text it now needs ("### Rule 6 — Subagents" inside "Outside a daemon-run stage"). Find them with `rg -nF "Rule 6 — Subagents"` and `rg -nF "Rule 7 — Model allocation"` over the tracked tree outside doc/plans.

The heading names this scope in one sentence that opens the section: a session with no daemon-started units and no unit queue (one outside a loom plan, an integration-verify session, a knowledge stage session) reads it to delegate by itself. An integration-verify session has a stage signal, so the sentence does not name the signal.

### What goes under it

| Today's section or text | Under the heading | Reason |
| --- | --- | --- |
| Rule 6, from "**A daemon-run stage: spawn what the queue names, as named.**" through its six exits, the `stray:` paragraph and the fix-request paragraph | no: they move up, bytes unchanged, under a level-2 heading `## In a daemon-run stage` that stands right before this one | a daemon-run stage session acts on them, and the heading above them must stay true |
| Rule 7 point 3's sentences on CODEX and AGY units and point 4's paragraph "The daemon applies the ladder." | they stay where they are, inside `BLOCK_B` | they state what the daemon does and ask for no decision; plan 4's contract requires the ladder on this skill |
| Rule 6, the paragraph "In a stage with no unit queue" | yes: its clauses on a held unit and `loom stage units amend` move up with the row above, the staffing clause stays | integration-verify and knowledge stage sessions staff by it, and the pointer sentence sends a session with no queue here |
| Rule 6 shapes table (flat fan-out, lead, 2-level hierarchy, agent teams) and the team lead sentence | yes, after the reading test of duty 3 removes staffing a daemon-run stage no longer reads | an outside session picks its own shape |
| Rule 6 ownership table and "Two subagents never write one file" | yes | an outside session writes the briefs and the ownership |
| Rule 6 declared skills | stays where a stage session reads it, unless plan 4 deleted it | `skills:` is a stage key |
| Rule 6 sibling-read ledger | yes | the read guard runs outside a stage too (its text says so) |
| Rule 6 waiting block (`BLOCK_C`) | yes, moved whole, bytes unchanged | see "Blocks" |
| Rule 6 coordinator and worker preambles (the two fenced blocks) | yes, moved whole, bytes unchanged | a coordinator spawn happens outside a stage as well |
| Rule 7 points 1 and 2 (cost decision, small-change test, investigation ends in a brief or a small change) | yes | no daemon takes it |
| Rule 7 point 3 tier text for haiku, sonnet, opus, lead, fable | yes | an outside session picks the tier |
| Rule 7 points 4 and 5 (Claude ladder, advisor) | yes, the Claude ladder only | the daemon applies a unit's own ladder; the session applies one tier up for work it spawns itself |
| Rule 7 closing paragraph (brief fullness, size) | yes | |
| Session start | stays above the heading; it applies in both | |
| Rule 4 | stays above the heading | it is a stage's exit sequence |
| Plan version 2 stages | stays below it | the review loop, test integrity, completion checks and integration-verify are a stage's |

Moving costs no bytes beyond the new heading line and the scope sentence. The pinned blocks move as whole units: a block moved intact keeps its bytes and its pin.

### What the skill tells a session inside a daemon-run stage

Plan 4's doctrine holds the text at a70818d95: the paragraph "A daemon-run stage: spawn what the queue names, as named", with the queue watch `loom subagents watch --queue`. Add one sentence near the top, under the intro paragraph, that names the two headings. The mechanism is the unit queue; refer to it by that name. Do not restate what plan 4 wrote. The sentence says: a stage whose signal lists units follows "In a daemon-run stage"; a session with no unit queue follows "Outside a daemon-run stage".

A heading must stay true. Plan 4 may leave the stage session spawning a fix worker or a reviewer by itself (review-loop steps 1 and 2 are such text today). A sentence under the heading that a daemon-run stage session still acts on moves out of it, or stays in a section outside it with a pointer. Read plan 4's doctrine to learn which.

## Classes K2, K3 and K4

The unit `surfaces` leaves this directory out of its sweeps, so they are yours. Run the procedures "K2: removed flags", "K3: removed names" and "K4: retired phrases" of doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/surfaces.md over `skills/loom-orchestration` alone, and record each class with its count in the evidence file. A member goes by the decision rule of that brief.

## Duty 3: DELETE class K5

K5 is defined in common.md (section "Orphan classes") and its table "Decisions the daemon owns". Delete every sentence that tells a stage session to take one of those decisions, when no session outside a loom plan needs it.

### The reading test

Apply to each sentence of the skill, in order. Stop at the first answer that keeps it.

Common.md, section "Decisions the daemon owns", lists four operator decisions of 2026-12-20 under the table. Two decide members in your files: a sentence that states six workers as a cap on a provider, a plan or a stage, or that tells a session to keep workers few to save spawns, is retired (the authoring guidance of about six workers per stage stays); and every sentence about who spawns must agree that only a stage's main agent, or a lead engineer it spawned, creates subagents, and that worker agent types are leaves.

1. **Which decision?** Name the row of the table the sentence tells the session to take (gate timing and what a run after a fix executes; dispute confirmation and wait; which review rounds count; how a worker runs the tests it acts on; how many checks run at once; which pieces a stage has and who owns which path; when the contract writer starts; when a unit starts, on which lane and rung, and how many at once; what happens to a unit whose attempt fails; when a unit is reviewed). A sentence that names none stays. A sentence that states a fact about what the daemon does and tells the session to do nothing about it stays when the session's next action depends on it (`The gate runs itself` stays: it tells the session what it never runs).
2. **Does the tree take it?** Prove the daemon takes the decision on the stage base: `loom map --find-all` on the mechanism (common.md, "Decisions the daemon owns" and "Needs from earlier plans", name it), and one `rg` that shows its reader. A decision whose code the tree lacks keeps its sentence, and you report the gap.
3. **Does an outside session need it?** A session with no loom plan and no daemon: would it act on the sentence when it delegates by itself? If yes the sentence stays and moves under the heading of duty 2, reworded only to drop its stage parts. The agent types, tiers, small-change test, the brief, the ownership table and waiting for subagents outside a stage belong here.
4. **Else delete.** Write its row in the evidence file with class K5, the decision row, the mechanism and its proof, and its retired string.

When one sentence mixes a stage part and an outside part, keep the outside part and delete the stage clause. A sentence that is only a table cell or a list item goes with its row or item.

### Hints: today's candidates

Sentinels are single-line strings, each searched again at a70818d95; find each again with `rg -nF "<sentinel>" skills/loom-orchestration/SKILL.md`. A hint whose sentence the earlier plans removed is gone from this table; the numbers of the others are kept.

| # | Sentinel | Decision row | Expected state before your run |
| --- | --- | --- | --- |
| 1 | `The gate runs itself.` | gate timing | plan 1 wrote it and a contract test of plan 1 requires it: it stays |
| 2 | `Loom bounds the loops` | which review rounds count | plan 2 rewrote the count to the fourth counted review round over one file: it states a limit and stays |
| 4 | `**2-level hierarchy**`; `**2-level cap:**`; `After each wave of workers returns`; `Put a Claude-only wave` | pieces; how many run at once | the shapes table and the cap stay for an outside session (move under the heading); a wave or staffing sentence addressed to a daemon-run stage goes. The `Put a Claude-only wave` sentence sits in the pinned waiting block: see "Blocks" |
| 5 | the `Exit 0` to `Exit 6` list of the `--worker` watch, `--stall-secs`, "one owned `loom subagents` wait" | not a table row | the block stays: integration-verify and knowledge stage sessions, and background spawns outside the queue, wait by it. Outside a stage the watch exits 5 and a foreground call is the wait |
| 6 | `1500 s deadline` | when a unit starts, lane | a fact the session does not decide; `loom/src/codex/limits_contract_tests.rs` pins it: it stays |
| 7 | `No lane is first or default`; `gpt-6-luna for mechanical work only` | lane and rung | both sit inside `BLOCK_B`: see "Blocks". Contract tests of plans 1 and 4 require the luna phrase in this skill: it stays |
| 8 | `one rung up on its own provider` | what happens to a failed unit | plan 4 wrote it as what the daemon does, and its contract requires it: it stays. The Claude ladder (haiku, sonnet, opus, opus at high, advisor) stays under the heading |
| 11 | `a finished unit may get a scoped review` (review loop step 1) | when a unit is reviewed | plan 4 queues a scoped review when a unit's checks pass, and the sentence before it in the same step says so. It survives at a70818d95: apply the reading test, and keep the part an integration-verify session or a session outside a plan acts on |
| 12 | `Send all findings of a round to ONE fix worker`; step 3 and 4 dispute lines; `**Review order (plan v2):**` | gate timing; dispute wait; review rounds | plans 1 and 2 rewrote them. What remains is the session's own work (fix, re-review, dispute): keep |
| 13 | `**What ``loom stage complete`` checks, in order.**` (the eight steps) | gate timing; what a run executes | describes completion; it tells the session nothing to decide. Keep unless a step names a mechanism the tree no longer has (plan 1 deleted the kept-pass ledger, vouching and `criteria_kept`; the pass cache stays). Delete or correct those steps |

Three more checks beyond the hints:

- Read `references/logic-probe.md` for the same sentences: the probe's place in the round (plan 1 row O12), the `loom subagents watch` exit list in "Failure", and a "wave" or "one check" wording.
- A sentence about `loom-lead-engineer` and its 3-member cap stays when plan 4's doctrine kept the lead as an exception (D4.9: the daemon queues a lead only for a top-rung failure, an open design question or a conflict between units). The lead is still spawned by an outside session.
- Whole sections are not candidates by name. A section that all depends on a deleted mechanism goes whole; otherwise cut by sentence.

## Constraints

### Sentences a contract of plan 2 holds

`verification_core_doctrine_contract_tests.rs` asserts on this skill: `due for review`, `every changed file is covered by`, `exclusive: true`, `ceilings.check_commands`, and the sentences on setup per criterion, on integration-verify checks running one at a time and on the uncounted slot wait. None is a class K5 member: each says how the gate behaves or how a fix is reviewed, and none asks the session for a decision the daemon takes. Keep them. If one must move inside the skill, list it under "Pins to follow" with the old and the new anchor.

### Size

The bar is a sum: `CLAUDE.md.template` and the directory `skills/loom-orchestration/` together are smaller at the end of the stage than at the stage base (common.md, T5). The template loses about 8,000 B (21,493 to 13,372 at a70818d95), so the sum holds unless this skill grows by that much. Your own rule: the skill grows by no byte that a received sentence does not explain, and every class K5 deletion shrinks it. At a70818d95 it measures 32,124 B (`SKILL.md`) and 39,583 B (the directory, with `references/logic-probe.md` at 7,459 B). The `ceilings` and `pins` workers set the byte ceilings in `tests_size.rs` and `delegation_doctrine_contract_tests.rs` to your final size, with no headroom. You never edit them.

Procedure:

1. Before any edit: `wc -c skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md`. Record both, and their sum, in the evidence file as "start".
2. Edit. Deletions first, then arrivals. After each duty: `wc -c` again and note the running figure.
3. At the end record both files and their sum, the bytes that arrived (the received sentences, summed) and the bytes that left (class K5 and duplicates). `logic-probe.md` does not grow.
4. State each arriving sentence once, no longer than the template's wording, with no clause the signal or a pinned block already carries. Where the skill states one instruction twice outside pinned blocks (for example the "never absorb the work" idea in the waiting block and again in Rule 7; the same instruction in the shapes table and in a paragraph after it), keep one.
5. Never gain bytes by changing a pinned block alone, or by dropping a sentence a pin test asserts without listing it.

### Blocks

Read doc/loom/knowledge/patterns/doctrine-cross-surface.md whole and the four test files named in "Files". A literal block pinned across surfaces stays identical on every surface. This worker owns only the skill. Its blocks have constants in test files and, for one, in a signal generator, owned by other workers. Rule: edit a block's bytes only when the block sits on no other surface and its constant is yours, which is never the case. Everything else goes to the stage's main agent as a handoff.

| Block | Where it sits at 3d7d3271f | Pin | Your action |
| --- | --- | --- | --- |
| `BLOCK_B` (Rule 7 numbered points 1 to 5, from "1. DELEGATION IS A COST DECISION") | skill only; the plan-writer links to it by anchor `#rule-7--model-allocation` | `tests_doctrine_blocks.rs` const, `block_b_agrees_across_every_surface` | move it whole (bytes unchanged). Edit inside it only through a handoff: write the old and new literal into your evidence file, section "Handoff: blocks". Plan 4's doctrine stage rewrote it and its constant together, and at a70818d95 hints 7 and 8 inside it stay, so no handoff is expected |
| `BLOCK_C` (the "Checking on subagents" paragraph through "Never complete the stage while any subagent is still out (Rule 4).") | skill only; absent from every stable prefix | `tests_doctrine_waiting.rs` const and three tests | same: move whole; edits by handoff. The sentence "Outside a stage the watch exits 5 ..." goes in a new paragraph after the block, outside its bytes |
| `BLOCK_E` (`**Review order (plan v2):**` paragraph) | skill and the v2 review section of the stage signal (`v2_section_review.rs`) | `tests_doctrine_v2.rs` const and `block_e_agrees_across_every_surface` | do not edit; plan 1 wrote it. A K5 finding in it goes to the handoff list: it changes on both surfaces in one edit by the main agent |
| `BLOCK_A`, `BLOCK_D`, `BLOCK_F` | not in the skill (signal prefixes, the preamble) | | none. Do not add a copy |
| coordinator preamble (fenced block starting `COORDINATOR ROLE`) and worker preamble block | skill only; agent types appear only as `name = tier` pairs | `delegation_doctrine_contract_tests.rs` (`coordinator_preamble()`, `a_lead_delegates_its_reading`) | move whole, bytes unchanged |

A handoff is a row: block, old text (full), new text (full), reason, the pin to change. The main agent applies it to the skill and to the constant in one step. Say in your final message which handoffs you wrote.

### Pins

You do not edit tests. For every sentence you delete or change, search for a test that asserts it: `rg -nF "<distinctive substring>" loom/src loom/tests --glob '*.rs'`. List each hit under "Pins this edit breaks" in the evidence file: test file, needle, action (move to the new home, or remove with the sentence). The pins worker reads that section. Files that read the skill at 3d7d3271f: `tests_doctrine.rs`, `tests_doctrine_blocks.rs`, `tests_doctrine_waiting.rs`, `tests_doctrine_v2.rs`, `tests_doctrine_gate.rs`, `tests_commit_timing.rs`, `tests_size.rs`, `tests_guidance_manifest.rs`, `delegation_doctrine_contract_tests.rs`, `allocation_contract_tests.rs`, `session_start_doctrine_contract_tests.rs`, `exploration_doctrine_contract_tests.rs`, `agy_doctrine_contract_tests.rs`, `native_doctrine_contract_tests.rs`, `exit_doctrine_contract_tests.rs`, the doctrine contract files of plans 1 to 4, and `loom/src/codex/limits_contract_tests.rs`. Needles that must stay in the skill unless a pin moves: the Session start phrases ("knowledge `INDEX.md`", `Explore` subagent, `never sweeps the codebase itself`), `share a design decision`, `OPUS (loom-senior-software-engineer, effort medium)`, `--worker agy:<unit-id>`, `loom stage commit` and `--wait 90`, `models.code_reviewer_model`, the reviewer-brief criteria sentence, `lets the daemon complete a passing tree`, `reports a refused filing with the command to rerun` (plan 1).

### Front matter

The `description` is what makes a session load the skill. It says the skill is loaded before spawning a subagent or before running a loom stage as its main agent, and that single-agent work skips it. At 3d7d3271f: "Load before spawning subagents or running a loom stage as its main agent; skip for single-agent work. Delegation cost, briefs, waits, commits." Keep the first sentence's meaning. Change the closing noun list only if the content it names left the skill. The `triggers` list stays unless a trigger names text you deleted (for example `subagents watch` if the watch protocol went). No pin reads the description at 3d7d3271f (`rg -nF "Load before spawning"` finds only the file); check again.

### Every language

Doctrine this worker writes states each rule so it holds for any language and runner. An example of a command names at least three ecosystems wherever one is named, and no rule is argued from one toolchain. At 3d7d3271f the skill names one:

| Where | Today | Restate as |
| --- | --- | --- |
| `## Reference`: "cite code as `src/auth.ts:45-120`" | one ecosystem | three paths of three ecosystems, for example `src/auth.ts:45-120`, `auth/service.py:45-120`, `pkg/auth/auth.go:45-120`, or one sentence naming the form `path:first-last` |
| Rule 6 last line: "the main agent compiles the tree once before the gate" | assumes a compiler | "builds, type-checks or imports the changed tree once" (a candidate K5 sentence: it follows a wave; keep only if an outside session needs it) |
| Plan version 2, contracts: "format-check it" | names no formatter | "run the project's formatter in check mode" |
| coordinator preamble: "Compile freely." | pinned bytes | leave it; report the sentence to the main agent as a pin to restate in all surfaces |

Every sentence that arrives from the template gets the same read. `tail -N` and `2>&1` are shell, not a toolchain. Check `references/logic-probe.md` the same way: at 3d7d3271f it uses shell tools (`sha256sum` with a `shasum` fallback, `tar`, `xargs`, `git`) and "the build command"; no Rust-only text.

## Evidence

Write doc/evidence/execution-rebuild/cleanup/orchestration-skill.md before you delete anything (common.md rule 2: derive, then delete). Sections, in order:

1. Start: `wc -c` of both files and their sum, before your first edit.
2. Received: one row per template sentence of your input: sentence (first 12 words), class (carried, arrives, kept out: carried by the signal), the skill anchor or the placement, bytes.
3. Moved under the heading: one row per section or sentence that moved: its sentinel, from, to.
4. Deleted: one row per K5 sentence: sentinel, decision row, mechanism that takes it (`loom map --find-all` result: file and symbol), reader proof (the `rg` command and its count), the plan that built it, outside-session test result ("no outside need" and why).
5. Kept (the reading test kept it): sentinel and the reason, for each hint of the table above that you did not delete. A hint with no sentence at the stage base is recorded as "absent: rewritten by plan N" with the `rg` command that showed it.
6. Handoff: blocks.
7. Pins this edit breaks.
8. Outside my files: citing sites of the renamed heading level, a sentence you found on another surface (the signal, the template, an agent body, the plan-writer skill) that carries a deleted sentence, a knowledge page that went stale (give "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>" ready for the main agent; expected from this stage: `doc/loom/knowledge/patterns/doctrine-cross-surface.md`, section "Doctrine Block Cross-Surface Pinning", calls the template and skill ceilings budgets with headroom, and this stage sets each to the measured size; it states no byte figure for them and names the constants in `tests_size.rs`, read at 8f5690c0c. A row of its block table is stale only for a block this stage moved or rewrote).
9. End: `wc -c` of both files and their sum, and the difference from the start.
10. Retired strings.

The list sits at the end under the heading `## Retired strings`, in exactly this form: one fenced block of language `text` that holds only the strings, one distinctive fixed string per deleted sentence, by the list rules of common.md, and is empty when nothing was deleted. An acceptance command reads it.

Rules: no blank line inside the list; each string at least 12 characters, or a path with a directory part; no string that a kept sentence also contains. Take a distinctive phrase of the deleted sentence (the sentinel when it is distinctive enough). Prove each string before you list it: `rg -n -F "<string>" skills CLAUDE.md.template AGENTS.md.template agents commands loom-hooks loom/src/orchestrator/signals README.md` prints no line that stays after the whole stage. A string that survives on another surface (the signal repeats the sentence, the template keeps it) is lengthened until it is unique to your deletion, or moved to "Outside my files" with the surface. A test that asserts a retired string is gone builds it from two halves; that is the pins worker's work. The last worker of the stage merges your list into `doctrine.retired.txt`.

## Check

Run these after your last edit. Paste each command with its output (counts) into the evidence file.

1. `wc -c skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md`: `logic-probe.md` at most its start figure, and the two together at most their start sum plus 2,600 B.
2. `web/node_modules/.bin/markdownlint-cli2 skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md` (rules in `.markdownlint.json`; `.markdownlintignore` skips `doc/plans/` and fixtures only, so the two skill files are linted). If the binary is absent, say so and run no substitute. The evidence file sits under `doc/` outside `doc/plans/`: lint it too.
3. Verify each retired string: `rg -c -F -f <(printf '%s\n' <the list>) skills/loom-orchestration` prints nothing for the files you edited. Run the proof of the "Retired strings" rules above for the other surfaces and record the hits you cannot fix under "Outside my files".
4. Verify the blocks: for each pinned block you moved, `rg -c -F "<first line of the block>" skills/loom-orchestration/SKILL.md` prints 1, and a diff of the block's text against the constant in its test file (read-only) shows no change. A block you cannot confirm identical goes under "Handoff: blocks".
5. Verify every `loom <command> --<flag>` in the lines you wrote exists: run the command scan of common.md (section "Command scan") over `skills/loom-orchestration/SKILL.md` and `references/logic-probe.md`; it prints no `flag:` line at a70818d95.
6. `rg -n -F "## Outside a daemon-run stage" skills/loom-orchestration/SKILL.md` prints one line; `rg -n -F -e "### Rule 6 — Subagents" -e "### Rule 7 — Model allocation"` prints two.

## Traps

- **Stale anchors.** This brief and common.md quote the tree at 3d7d3271f. Plans 1 to 4 rewrote many of the sentinels above. Search each sentinel; a hit count of zero is a result to record, not an error.
- **The template worker's file.** If its evidence names a sentence you find carried in the skill under a wording you doubt, record "carried" only when the instruction and its strength match. A clause missing is a clause that arrives.
- **Plan 4 wording.** Do not restate plan 4's unit-queue doctrine. Name its mechanism by the name its YAML and its doctrine use. A second copy costs bytes and drifts.
- **A daemon-run stage session still spawns some work itself.** Reviewers, fix workers and the logic prober at least until plan 4's doctrine says otherwise. Do not delete the tier text a fix worker needs because the queue names units: read the stage signal and plan 4's doctrine for who spawns them.
- **Outside sessions.** Every sentence you delete, test: could a session with no loom plan act on it? The spawn guard's first-spawn advisory names this skill for them. The agent types, tiers, small-change test, brief and ownership table, and the waiting rules outside a stage stay.
- **Pinned bytes.** Moving a block keeps it. A reflow that wraps a pinned line differently breaks the byte pin; keep the blocks' line breaks as they are.
- **Line-wrapped sentinels.** The skill hard-wraps prose. A literal that spans a line break never matches `rg -F`; search a one-line fragment.
- **The `name = tier` rule.** The coordinator preamble names agent types only as `name = tier` pairs, because `loom usage` infers an agent type from a bare name in a prompt. Do the same in any sentence you write that names an agent type inside a prompt template. Prose outside a prompt template may name a type.
- **Heading text and anchors.** Do not rename "Rule 4 — Commit and complete", "Rule 6 — Subagents", "Rule 7 — Model allocation" or "Session start": the heading texts are cited, and `session_start_doctrine_contract_tests.rs` finds "Session start" by its exact line.
- **Ceilings.** The workers `ceilings` and `pins` set the skill's byte ceilings to your final size. Measure with `wc -c` (bytes), never a character count: the skill holds multi-byte characters (`—`, `≤`, `→`).
- **Writing style.** Your sentences follow the template's writing rule: laconic; no stock words; no contrastive constructions; every fenced block names its language; repo-relative paths; no personal data or host paths.
- **Do not write knowledge.** A stage cannot write `doc/loom/knowledge/**`. Report stale claims in your final message in the `stale-knowledge:` form.
