# Brief: worker `template`

- Plan: `doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md`
- Stage: `cleanup-doctrine`
- Worker: `template`
- Lane: agy neon; common.md rule 15 binds you (why: sentences of four earlier plans are placed by what each tells a session to do)
- Files owned: `CLAUDE.md.template`, `AGENTS.md.template`, `loom-hooks/_subagent-preamble.txt`, `doc/evidence/execution-rebuild/cleanup/template.md`
- Read `doc/plans/briefs/rebuild-cleanup/common.md` first.

`CLAUDE.md.template` is the operator's own rule file, installed for every session and loaded whole by every subagent. It measures 21,493 B at a70818d95. This worker takes out of it what tells a session how to orchestrate a stage or curate knowledge, and nothing else. No byte bound is set (operator's decision of 2026-12-20: no limit is imposed arbitrarily): the file's size is whatever its content needs, measured after the edit and pinned by the tests. Every rule that stays keeps its wording. Facts below were read again at a70818d95, after the four earlier plans merged: each of the six edits applies there as written. Read each section again on the stage base, anchored by its heading. Outside the six edits not one line may change, blank lines included: an acceptance command compares every other line of the file with the stage base's.

Order of work: before the first edit write the evidence file with the start size of your three files (`wc -c`) and, per receiving worker, the full text of every sentence that will leave, quoted. Then edit. The unit `orchestration-skill` runs beside you and reads the quoted text there once the sections are gone from the template. You run no git (common.md, rule 15).

## The six edits

Keep the file of the stage base as it is, and make these six edits. Each names its anchor and gives the exact text. Where the stage base words a kept sentence differently from this brief, the stage base's wording stays: an earlier plan wrote it.

**1. The hard stops, first block.** Keep the six numbered lines as they stand. After line 6 add one paragraph, so the block reads:

````markdown
## ⛔ HARD STOPS — THE SIX RULES MOST OFTEN BROKEN

1. **PLANS** — plan files only under `doc/plans/`. (Rule 1)
2. **MEMORY** — `loom memory`/`loom knowledge`, never Claude Code auto-memory. (Rule 12)
3. **GIT** — only the main agent stages, commits, or completes a stage, and only as its final step. (Rule 4)
4. **CONTEXT** — handoff only on the hook's ceiling report, never pre-emptively. (Rule 3)
5. **BRANCHES** — never create one unasked. (Rule 9b)
6. **DELEGATION** — a cost decision, tokens times model tier: beyond a small change, the main agent delegates. (Rule 7)

A worker breaks four more as easily, each a rule below: **NATIVE TOOLS** (Rule 8), **NO ATTRIBUTION** (Rule 9), **SILENT FAILURE** (Rule 13), **SIZE LIMITS** (Rule 17). Under GIT: never run `git commit` in a loom stage, and never `git add -A` or `git add .`.
````

**2. Discipline E leaves.** Delete the paragraph that starts "**E. Cheapest capable agent.**". It is delegation doctrine; the orchestration skill carries it (its Rule 7). Disciplines A to D stay word for word, with their letters. Discipline F loses its last sentence, "The same mistake made twice goes to a subagent one tier up (Rule 7), briefed with the task, both attempts and their evidence.", with the space before it, and stays word for word otherwise: the sentence tells a session to route work, and in a stage the daemon escalates a failed unit.

**3. Rules 4, 5, 6 and 7 become one pointer section.** Replace everything from the heading of rule 4 up to the heading of rule 8 with the text below. Its last paragraph is the first line of rule 7, which every session acts on and which stays word for word:

````markdown
### 4-7. COMMIT, SUBAGENTS, MODEL CHOICE

Rules 4, 6 and 7 are in the `loom-orchestration` skill and, in a stage, in your signal; Rule 5 reaches a subagent in its preamble. Load the skill before spawning a subagent or running a loom stage as its main agent. Only a session's main agent (in a loom stage, the stage's), or a lead engineer it spawned, creates subagents: a worker agent never spawns one. In a loom stage never run `git commit`, and never `git add -A` or `git add .`: the main agent stages named files and commits through loom as its last act.

Check skills and agents first; the prompt-submit hook names matches and their invocation. UI or visual work loads `loom-frontend-design` via `/loom-skills`.
````

**4. Rule 12 keeps what every session does.** Replace the section with the text below: the paragraph on what to record stays word for word, the stale-knowledge rule keeps its two rows a session outside a knowledge stage acts on, and the curation mechanics leave for `commands/distill.md`.

````markdown
### 12. PROJECT KNOWLEDGE

Record mistakes, decisions with rationale, reusable patterns, and conventions — never ephemera, procedural steps, anything derivable from git history or code, or personal data: names, emails, home or scratch paths, private project names, hostnames, secrets. Plans, briefs, memories and fixtures too: write repo-relative paths or placeholders (`/home/user/...`), scrub quoted output, and keep tests independent of the host's layout. Each mistake: a `## [Short description]` heading with **What happened**, **Why**, **Prevention**, **Fix**. In a stage, use `loom memory` per signal; the knowledge-distill stage curates it. Where this directory exists, never use Claude Code auto-memory (`~/.claude/projects/*/memory/`, `MEMORY.md`, the memory tool); otherwise normal.

**Stale knowledge is a defect — fix it where you find it.** Stale means wrong about the tree, naming a file, symbol, or flag that no longer exists, or history outside the mistakes files.

| Where you are | What to do with the stale claim |
| --- | --- |
| Executing a loom stage | `loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>"`, then continue. Do NOT write knowledge files by any route unless yours is a knowledge stage. |
| Outside a stage | Fix it now, by the steps of `/distill`. |

How knowledge is written and curated (the tiers, the write steps through the CLI, current truth only, the receipts) is in `/distill`; a knowledge-distill stage also has it in its signal.
````

**5. Rule 13 keeps the rule.** The first three sentences stay word for word; the sentences on disputing and blocking in a stage are replaced by one pointer:

````markdown
### 13. SILENT FAILURE DETECTION

Exit code 0 ≠ success: sandbox blocks, dependency-fetch failures and write denials all exit 0. Read stderr; on "blocked", "denied", "connection refused", "failed to download": stop and investigate. Confirm external dependencies exist. In a stage, how a wrong check is disputed and what is blocked is in your signal and the `loom-orchestration` skill.
````

**6. The hard stops, again.** Before the horizontal rule that precedes the closing banner add:

````markdown
## HARD STOPS, AGAIN

No `git commit` in a stage, no `git add -A`. No branch unasked. Native tools. No attribution. No silent failure. Size limits. `loom memory`, never auto-memory.
````

Everything else stays byte for byte: the preface, KNOWLEDGE-FIRST (a test holds it equal to the constant the stage signal carries), disciplines A to D, discipline F up to its last sentence, rules 1, 2, 3, 3b, 8, 9, 9b, 10, 11, 14, 15, 16, 17, 18 and 19 with its table, and the closing banner.

Measured at a70818d95: the six edits leave 13,372 B of 21,493 B (`wc -c`). The figure is a record, and no bound.

## What leaves, and where it lives

Nothing leaves without a home. "Carries" means the home held the text at a70818d95; "receives" means its worker places the quoted sentences. Receiving workers: `orchestration-skill` (`skills/loom-orchestration/SKILL.md`), `surfaces` (`commands/distill.md`), `signal-text` (`loom/src/orchestrator/signals`).

| Leaves | Home | Carries or receives |
| --- | --- | --- |
| Rule 4 (the end sequence, when to commit, the host-job states, the commit-message convention) | the stage signal's exit block; the orchestration skill, Rule 4 | carries the sequence and the conditions. `orchestration-skill` receives, if absent: "Commits follow Conventional Commits: `type(scope): description`, type `feat` `fix` `refactor` `test` `docs` or `chore`, one commit per concern." |
| Rule 5 (what a subagent may run) | `loom-hooks/_subagent-preamble.txt`, which reaches every typed subagent; the orchestration skill | carries |
| Rule 6 (subagents) | the orchestration skill, Rule 6 | carries; `orchestration-skill` receives any bullet with no copy there |
| Rule 7 (skills, the agent table, tiers, lanes, the delegation test) | the orchestration skill, Rule 7; for the model names of the native worker row, the plan-writer skill, section 4, paragraph "Implementation lanes" | the skill carries the Claude rows, the floor lanes, the native ladder and the delegation test; the plan-writer skill carries which native model takes which unit. `orchestration-skill` receives, if absent: "Fable-tier work has no pinned agent type; pass the model override at spawn.", the paragraph that starts "Outside a loom stage, with the Codex plugin installed" and the clauses the next section names |
| Discipline E | the orchestration skill, Rule 7 | carries |
| Discipline F, last sentence | the orchestration skill, Rule 7 point 4, under "Outside a daemon-run stage" | the skill carries one tier up after a failed attempt; `orchestration-skill` receives the clause on what the new brief holds (the task, both attempts and their evidence), if absent |
| Rule 12: the tier-1 and tier-2 paragraph; "Current truth only, outside the mistakes files." with its paragraph; "Outside a stage `loom memory` has no journal ..." with the four numbered steps; the knowledge-distill row of the stale-knowledge table; the closing sentence on `loom memory resolve` | `commands/distill.md` | `surfaces` receives each sentence that file lacks, word for word (at 3d7d3271f it has the corrections-first rule, the current-truth rule in short form, tier routing and the receipts; it lacks the write steps 1 to 4 in full, the `annotate` and `sync` steps, and the sentence that history belongs only in the mistakes files) |
| Rule 13: the sentences from "In a stage, the main agent disputes a wrong check" to the end | the stage signal's exit block; the orchestration skill | carries; `orchestration-skill` receives "a subagent reports either to its orchestrator" and the sentence on blocking: a credential, a host install or a decision only a person can make is blocked with `loom stage block <stage-id> "<what is needed and why>"`, refused while the latest `loom stage complete` shows a failure a dispute covers. The prefix of a `knowledge` stage (`generate_knowledge_stable_prefix`) has no exit block, so without it such a session reads no block command |

## Rules 4 to 7, sentence by sentence

Read at a70818d95. Each sentence is in one of three classes: it **stays** word for word, its **home** carries or receives it, or it is deleted as class **K5** (it tells a stage session to take a decision the daemon takes, and nobody outside a stage needs it). No sentence of these four rules is K5: the native worker row states facts, and each has a home.

| Sentence | Class and home |
| --- | --- |
| Rule 4: "Before ending any worktree session" with the four commands | home: the stage signal's commit rule and the orchestration skill, Rule 4; "its own Bash call, after the commit command returns" arrives in the skill |
| Rule 4: "Stage `git add <specific-files>` only, never `-A` or `.`; never run `git commit`." | home: `### 4-7.` of the reduced template keeps both prohibitions; the skill, Rule 4, receives the clause on `-A` and `.` |
| Rule 4: "When to commit — at exit." with its exception | home: the stage signal, "When to Commit"; the skill, Rule 4 |
| Rule 4: "For completion, commits happen ONLY as the final step of the stage — never mid-stage — once every subagent returned, every finding and failed criterion is fixed and re-reviewed, and the stage's gate then passed (`loom-orchestration` skill)." | home: the skill, Rule 4, carries the three conditions ("The commit is legitimate only once all three hold") and receives "ONLY as the final step of the stage — never mid-stage"; the stage signal carries both |
| Rule 4: "`loom check <stage-id> --static` runs before the commit." | home: the skill, Rule 4, carries it |
| Rule 4: "Completion is the session's last act" to "`completed`: stop." | home: the stage signal's completion rules carry it |
| Rule 4: "Commits follow Conventional Commits" | home: the skill, Rule 4, receives it |
| Rule 5: "Subagents code and report; the main agent fixes and owns git (hard stop 3)." | home: the preamble ("DO write code and report results back", "the main agent will commit your work"); the skill receives the clause |
| Rule 5: "They compile freely; in a stage, test by `loom test -- <command>`, never the full suite." | home: the preamble's verification block carries it, and so does the skill's coordinator preamble |
| Rule 5: "The main agent runs full suites only through `loom check`." | home: the stage signal's gate text and the skill's coordinator preamble ("The same holds for the main agent's own test runs") carry it |
| Rule 5: "Integration-verify orchestrators and verifiers may run the full suite through `loom check integration-verify [--criterion <n>]`; never a bare runner." | home: the preamble's EXCEPTION bullet and the skill's coordinator preamble carry it |
| Rule 5: the SubagentStart hook and "Codex and agy workers use their own preamble." | home: the skill, beside `WORKER PREAMBLE`, receives both |
| Rule 6: "Load the `loom-orchestration` skill before spawning: it holds the shapes, units staffing, preambles and waiting protocol. Four rules bind every spawn:" | home: `### 4-7.` of the reduced template carries the instruction to load the skill; the list of contents and the lead-in describe the skill, which holds them |
| Rule 6: "ONE WORKER PER INDEPENDENT PIECE" with its conditions and "Two subagents never write one file." | home: the skill carries both, in Rule 7 point 3 and in Rule 6 |
| Rule 6: "Subagents are ONE-SHOT" and "Never pass `name`" | home: the skill, Rule 6, receives both |
| Rule 6: "Inside a loom stage, wait for a Claude-only wave" to "one background `loom subagents watch`" | home: the skill's waiting block carries it |
| Rule 6: "in a stage whose signal lists units, spawn what the queue names, as named, from `loom subagents watch --queue`; never poll." | home: the skill's paragraph on a daemon-run stage and the units section of the stage signal carry it |
| Rule 6: "Outside a stage the watch exits 5" | home: the skill, after the waiting block, receives it |
| Rule 7: "Check skills and agents first" with the sentence on UI work | stays, in `### 4-7.` |
| Rule 7: the rows developer, engineer, senior, lead, `Explore`, advisor | home: the skill, Rule 7 points 3 to 5 and Session start; `orchestration-skill` compares clause by clause, and a clause with no copy arrives (at a70818d95: the developer row's list "wiring, boilerplate, fixtures, renames, doc sync, contained unit tests, mechanical review fixes" and the engineer row's "stateful verification, behavioural review fixes; refactors to spec") |
| Rule 7: the row `loom-code-reviewer` | home: the skill, review loop step 1, receives "Read-only code/security/architecture review" |
| Rule 7, native worker row: "gpt-6-luna for mechanical work only; gpt-6.1-terra" and "gemini-helium" | home: the skill, Rule 7 point 3, carries them as the floor lanes |
| Same row: "gpt-6.2-sol for substantial units; gpt-6.3-astra when the lower tiers fail or on explicit request" | home: the plan-writer skill, section 4, "Implementation lanes": "gpt-6.2-sol for a substantial well-specified unit" and "gpt-6.3-astra when the lower tiers fail the piece, or when the user or the plan asks". A plan's author picks a unit's lane, outside any stage; the session of a stage picks none |
| Same row: "gemini-4-neon at medium effort for substantial units; gemini-4-carbon when the lower tiers fail the piece, or when the user or the plan asks" | home: the same paragraph ("gemini-4-neon where it runs sol, gemini-4-carbon under the condition of astra") and the lane table of the plan-writer reference on agy implementers, which carries the effort |
| Same row: "On stages listing codex or agy in `implementers` whose signal lists units, the daemon starts each native unit from its queue on the lane the plan names; the main agent never starts one" | home: the skill, Rule 7 point 3 ("CODEX and AGY units are the daemon's: it starts each on the lane its unit names, and you never start one") |
| Same row: "and a unit has a 1500 s deadline." | home: the skill, Rule 6 ("A native unit has a 1500 s deadline") |
| Same row: "A unit whose own attempt fails goes one rung up on its own provider (a failed lead is exhausted)" | home: the skill, Rule 7 point 4 and the queue watch's exit 8 ("a lead has no higher rung") |
| Same row: "a top-rung unit moved to agy starts on carbon" | home: the plan-writer skill, same paragraph ("a top-rung unit moved to agy also starts on it") |
| Same row: "a fix of returned work goes to a Claude worker through `loom subagents start --unit-id <id> --brief <path>`" | home: the skill, the fix-request paragraph of the daemon-run stage and Rule 7 point 4 |
| Rule 7: "Fable-tier work has no pinned agent type" and "Outside a loom stage, with the Codex plugin installed" with its clause on agy | home: the skill, Rule 7, receives both |
| Rule 7: "Delegation (full policy: `loom-orchestration`) costs tokens times model tier" to "even those." | home: the skill, Rule 7 point 1, carries it |
| Rule 7: "Everything else goes to one worker per independent piece at the cheapest capable tier, escalating one tier only after a failed attempt." | home: the skill, Rule 7 points 3 and 4, carries it |

The plan-writer sentences named here are kept text: unit `surfaces` owns that skill and deletes none of them. A quoted home sentence that the stage base lacks is reported, and the template sentence is listed for `orchestration-skill` instead.

## Sentences the earlier plans add

The six edits and the table above were last checked at a70818d95, where the file measures 21,493 B; stage `cleanup-code` does not touch it. `wc -c CLAUDE.md.template` before your first edit is expected to print 21493. Another number means a later change: compare each section you replace with the sentences of the table above and find what was added. A sentence added since inside rules 4 to 7, inside the curation part of rule 12 or inside the stage part of rule 13 leaves with its section: list it for the home's worker in your evidence file, quoted. A sentence added anywhere else stays where it is. Plan 1's sentence in rule 2 (a skeleton stage of a plan is the one exception to no placeholders) stays in full. Plan 4 rewrote rule 6's fourth bullet and the native row of rule 7, and its contract test requires seven phrases there: they leave with those rules, and the worker `pins` moves the test.

## What is dropped

Nothing. Every sentence of the stage-base file is in the reduced file or in the home the table names. If you find a sentence that fits neither (it is no orchestration or curation mechanic, and you would still remove it), it stays, and you say so in your evidence file.

## Notes for the stage's completion report

Two observations on the file as a surface every project loads, in every language. Neither is yours to act on; copy both into your evidence file under "For the operator", so the stage's main agent repeats them.

- Rule 8 says "Package managers: `uv`, `bun`/`bunx` — never `npm`, `pip`.", which names tools only some projects use.
- Rule 1 names `./doc/plans/` as the only valid location, and a project may configure another docs root.

## AGENTS.md.template and the preamble

- Run the command scan of common.md (section "Command scan") over your three files. Record the number of flags checked and each `flag:` line in your evidence file.
- No growth: `wc -c` of each after your edits is at most its start size in your evidence file.
- The preamble's first line says the template is already in context. That stays true; keep it.
- A contract of plan 2 holds the preamble's verification block to at most 765 B and requires `loom test -- <command>` in it. Leave the block as plan 2 wrote it.
- Change either file only where a sentence names a command, flag or file the tree no longer has.

## Evidence

Write `doc/evidence/execution-rebuild/cleanup/template.md` with:

1. The six edits as carried out, with the byte count of the file before and after.
2. One section per receiving worker (`orchestration-skill`, `surfaces`, `signal-text`), each listing the sentences it must place, quoted, with the target file and heading. The template text is deleted in this worker; a sentence is lost unless that list names it.
3. The heading `## Retired strings`, in exactly this form, and under it one fenced block of language `text` that holds only the strings: one distinctive fixed string per line for each sentence deleted outright from every surface (common.md, "Evidence files", gives the rules for an entry). With nothing dropped the block is empty, and that is the expected result.
4. "For the operator": the two observations above.

## Check

```bash
wc -c CLAUDE.md.template AGENTS.md.template loom-hooks/_subagent-preamble.txt   # against the start sizes: the first smaller, the others no larger
head -n 1 CLAUDE.md.template                                            # "# CLAUDE.md - BINDING RULES"
rg -n '^### ' CLAUDE.md.template                                        # 1, 2, 3, 3b, 4-7, 8, 9, 9b, 10 to 19
web/node_modules/.bin/markdownlint-cli2 doc/evidence/execution-rebuild/cleanup/template.md
```

The pin tests belong to the workers `ceilings` and `pins`, who run after you and follow your evidence file; run no test.

## Traps

- The file is installed as every user's own instruction file. A rule lost here is lost for every session, in every project and language loom drives. You remove orchestration and curation mechanics, and you reword nothing that stays.
- Hook and guard messages cite rule numbers (at 3d7d3271f Rule 7 forty times, Rule 5 twenty-three, rule 8 fifteen) and one quotes rule 15. Every heading `### <n>.` of a rule that stays keeps its number and title; rules 4 to 7 resolve through the one heading `### 4-7.`.
- KNOWLEDGE-FIRST is held byte for byte equal to a constant in the signal code by a test. Do not touch it.
- The hard stops appear twice, first and last, by design. A later tidy-up must not merge or drop either block.
- Tests pin many needles in this file. Edit no test; `pins` moves each needle by your evidence file, so name every moved sentence there.
- A contract test of this stage fails a template that names an agent type in a table row, a tier (haiku, sonnet, opus), an end-sequence command or a dispute command: the pointer section and the rule 13 pointer name none.
