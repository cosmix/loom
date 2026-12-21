# Brief: worker `template`

- Plan: `doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md`
- Stage: `cleanup-doctrine`
- Worker: `template`
- Lane: agy neon, effort high; common.md rule 15 binds you (why: sentences of four earlier plans are placed by what each tells a session to do)
- Files owned: `CLAUDE.md.template`, `AGENTS.md.template`, `loom-hooks/_subagent-preamble.txt`, `doc/evidence/execution-rebuild/cleanup/template.md`
- Read `doc/plans/briefs/rebuild-cleanup/common.md` first.

`CLAUDE.md.template` is the operator's own rule file, installed for every session and loaded whole by every subagent. It measured 21,276 B at 30ecfcef1 (21,269 B at 3d7d3271f: one sentence of rule 7 gained the agy lane since). This worker takes out of it what tells a session how to orchestrate a stage or curate knowledge, and nothing else. No byte bound is set (operator's decision of 2026-12-20: no limit is imposed arbitrarily): the file's size is whatever its content needs, measured after the edit and pinned by the tests. Every rule that stays keeps its wording. Facts below were read at 3d7d3271f and checked again at 30ecfcef1, where each of the six edits applies as written; four plans edit the file before you run, so read each section again on the stage base, anchored by its heading.

## The six edits

Keep the file of the stage base as it is, and make these six edits. Each names its anchor and gives the exact text. Where the stage base words a kept sentence differently from 3d7d3271f, the stage base's wording stays: an earlier plan wrote it.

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

**2. Discipline E leaves.** Delete the paragraph that starts "**E. Cheapest capable agent.**". It is delegation doctrine; the orchestration skill carries it (its Rule 7). Disciplines A to D and F stay word for word, with their letters.

**3. Rules 4, 5, 6 and 7 become one pointer section.** Replace everything from the heading of rule 4 up to the heading of rule 8 with the text below. Its last paragraph is the first line of rule 7, which every session acts on and which stays word for word:

````markdown
### 4-7. COMMIT, SUBAGENTS, MODEL CHOICE

Rules 4, 6 and 7 are in the `loom-orchestration` skill and, in a stage, in your signal; Rule 5 reaches a subagent in its preamble. Load the skill before spawning a subagent or running a loom stage as its main agent. Only a stage's main agent, or a lead engineer it spawned, creates subagents: a worker agent never spawns one. In a loom stage never run `git commit`, and never `git add -A` or `git add .`: the main agent stages named files and commits through loom as its last act.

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

How knowledge is written and curated (the tiers, the write steps through the CLI, current truth only, the receipts) is in `/distill` and, in a knowledge stage, in your signal.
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

Everything else stays byte for byte: the preface, KNOWLEDGE-FIRST (a test holds it equal to the constant the stage signal carries), disciplines A to D and F, rules 1, 2, 3, 3b, 8, 9, 9b, 10, 11, 14, 15, 16, 17, 18 and 19 with its table, and the closing banner.

Measured at 30ecfcef1: the six edits leave 13,259 B of 21,276 B (`wc -c`), the same text as at 3d7d3271f, because the sentence that changed between the two sits in rule 7. The figure is a record, and no bound: at the stage base the file is larger, because plan 1 adds to it.

## What leaves, and where it lives

Nothing leaves without a home. "Carries" means the home held the text at 3d7d3271f; "receives" means its worker places the quoted sentences. Receiving workers: `orchestration-skill` (`skills/loom-orchestration/SKILL.md`), `surfaces` (`commands/distill.md`), `signal-text` (`loom/src/orchestrator/signals`).

| Leaves | Home | Carries or receives |
| --- | --- | --- |
| Rule 4 (the end sequence, when to commit, the host-job states, the commit-message convention) | the stage signal's exit block; the orchestration skill, Rule 4 | carries the sequence and the conditions. `orchestration-skill` receives, if absent: "Commits follow Conventional Commits: `type(scope): description`, type `feat` `fix` `refactor` `test` `docs` or `chore`, one commit per concern." |
| Rule 5 (what a subagent may run) | `loom-hooks/_subagent-preamble.txt`, which reaches every typed subagent; the orchestration skill | carries |
| Rule 6 (subagents) | the orchestration skill, Rule 6 | carries; `orchestration-skill` receives any bullet with no copy there |
| Rule 7 (skills, the agent table, tiers, lanes, the delegation test) | the orchestration skill, Rule 7 | carries the table and the tiers. `orchestration-skill` receives, if absent: "Fable-tier work has no pinned agent type; pass the model override at spawn." and the paragraph that starts "Outside a loom stage, with the Codex plugin installed" |
| Discipline E | the orchestration skill, Rule 7 | carries |
| Rule 12: the tier-1 and tier-2 paragraph; "Current truth only, outside the mistakes files." with its paragraph; "Outside a stage `loom memory` has no journal ..." with the four numbered steps; the knowledge-distill row of the stale-knowledge table; the closing sentence on `loom memory resolve` | `commands/distill.md` | `surfaces` receives each sentence that file lacks, word for word (at 3d7d3271f it has the corrections-first rule, the current-truth rule in short form, tier routing and the receipts; it lacks the write steps 1 to 4 in full, the `annotate` and `sync` steps, and the sentence that history belongs only in the mistakes files) |
| Rule 13: the sentences from "In a stage, the main agent disputes a wrong check" to the end | the stage signal's exit block; the orchestration skill | carries; `orchestration-skill` receives any clause with no copy there |

## Sentences the earlier plans add

Diff the stage base's template against 30ecfcef1, the commit the six edits were last checked on (`git log --oneline 30ecfcef1..HEAD -- CLAUDE.md.template`, then `git diff 30ecfcef1 HEAD -- CLAUDE.md.template`). A sentence an earlier plan added inside rules 4 to 7, inside the curation part of rule 12 or inside the stage part of rule 13 leaves with its section: list it for the home's worker in your evidence file, quoted. A sentence added anywhere else stays where it is. Plan 1's sentence in rule 2 (a skeleton stage of a plan is the one exception to no placeholders) stays in full. Plan 4 rewrites rule 6's fourth bullet and the native row of rule 7 and its contract test requires seven phrases there: they leave with those rules, and the worker `pins` moves the test to the orchestration skill.

## What is dropped

Nothing. Every sentence of the stage-base file is in the reduced file or in the home the table names. If you find a sentence that fits neither (it is no orchestration or curation mechanic, and you would still remove it), it stays, and you say so in your evidence file.

## Notes for the stage's completion report

Two observations on the file as a surface every project loads, in every language. Neither is yours to act on; copy both into your evidence file under "For the operator", so the stage's main agent repeats them.

- Rule 8 says "Package managers: `uv`, `bun`/`bunx` — never `npm`, `pip`.", which names tools only some projects use.
- Rule 1 names `./doc/plans/` as the only valid location, and a project may configure another docs root.

## AGENTS.md.template and the preamble

- No growth: `wc -c` of each before and after is at most `git cat-file -s HEAD:<path>` on the stage base.
- The preamble's first line says the template is already in context. That stays true; keep it.
- A contract of plan 2 holds the preamble's verification block to at most 765 B and requires `loom test -- <command>` in it. Leave the block as plan 2 wrote it.
- Change either file only where a sentence names a command, flag or file the tree no longer has.

## Evidence

Write `doc/evidence/execution-rebuild/cleanup/template.md` with:

1. The six edits as carried out, with the byte count of the file before and after.
2. One section per receiving worker (`orchestration-skill`, `surfaces`, `signal-text`), each listing the sentences it must place, quoted, with the target file and heading. The template text is deleted in this worker; a sentence is lost unless that list names it.
3. A fenced `text` block headed "Retired strings": one distinctive fixed string per line for each sentence deleted outright from every surface (common.md, "Evidence files", gives the rules for an entry). With nothing dropped the block is empty, and that is the expected result.
4. "For the operator": the two observations above.

## Check

```bash
wc -c CLAUDE.md.template; git cat-file -s HEAD:CLAUDE.md.template      # smaller than at the stage base
head -n 1 CLAUDE.md.template                                            # "# CLAUDE.md - BINDING RULES"
rg -n '^### ' CLAUDE.md.template                                        # 1, 2, 3, 3b, 4-7, 8, 9, 9b, 10 to 19
for p in AGENTS.md.template loom-hooks/_subagent-preamble.txt; do echo "$p $(wc -c < "$p") base $(git cat-file -s HEAD:"$p")"; done
```

The pin tests belong to the workers `ceilings` and `pins`, who run after you and follow your evidence file; run no test.

## Traps

- The file is installed as every user's own instruction file. A rule lost here is lost for every session, in every project and language loom drives. You remove orchestration and curation mechanics, and you reword nothing that stays.
- Hook and guard messages cite rule numbers (at 3d7d3271f Rule 7 forty times, Rule 5 twenty-three, rule 8 fifteen) and one quotes rule 15. Every heading `### <n>.` of a rule that stays keeps its number and title; rules 4 to 7 resolve through the one heading `### 4-7.`.
- KNOWLEDGE-FIRST is held byte for byte equal to a constant in the signal code by a test. Do not touch it.
- The hard stops appear twice, first and last, by design. A later tidy-up must not merge or drop either block.
- Tests pin many needles in this file. Edit no test; `pins` moves each needle by your evidence file, so name every moved sentence there.
- A contract test of this stage fails a template that names an agent type in a table row, a tier (haiku, sonnet, opus), an end-sequence command or a dispute command: the pointer section and the rule 13 pointer name none.
