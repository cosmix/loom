# Evidence: worker `template`

## Start sizes

Measured before the first edit (`wc -c`):

| File | Start bytes | After bytes | Status |
| --- | --- | --- | --- |
| `CLAUDE.md.template` | 21493 | 13379 | Edited (6 edits applied; -8114 B) |
| `AGENTS.md.template` | 9502 | 9502 | Unchanged (no removed command, flag, or file) |
| `loom-hooks/_subagent-preamble.txt` | 3910 | 3910 | Unchanged (no removed command, flag, or file) |

## Command scan (K1 and K2)

Ran `loom_scan` from `doc/plans/briefs/rebuild-cleanup/common.md` against the worktree's own build (`./loom/target/debug/loom`) over `CLAUDE.md.template`, `AGENTS.md.template`, and `loom-hooks/_subagent-preamble.txt`:

- Flags checked by `loom_scan`: **29**
- `flag:` lines (K2 candidates): **0**
- `word:` lines: **17**, all prose or wildcard (`loom stage dispute-*` covering `dispute-criteria`, `dispute-findings`, `dispute-contract`, `dispute-integrity`); **0** K1 members
- Hand-checked flags after quoted arguments or prose (all confirmed present in `./loom/target/debug/loom ... --help`):
  - `loom knowledge context --budget-tokens`
  - `loom memory decision --context`
  - `loom memory decision --evidence` / `loom memory note --evidence`
  - `loom stage commit -m`

## The six edits to `CLAUDE.md.template`

| # | Anchor | Action | Destination |
| --- | --- | --- | --- |
| 1 | `## ⛔ HARD STOPS — THE SIX RULES MOST OFTEN BROKEN` | Kept 6 numbered lines word for word; added 1 paragraph naming Rules 8, 9, 13, 17 and the two git prohibitions | — |
| 2 | `## ENGINEERING DISCIPLINE` (Disciplines E and F) | Deleted Discipline E; removed last sentence of Discipline F (with preceding space); kept Disciplines A–D and rest of F word for word | `orchestration-skill` (`skills/loom-orchestration/SKILL.md`, Rule 7) |
| 3 | `### 4. COMMIT AND COMPLETE (HOOK-ENFORCED)` through end of `### 7. SKILLS, AGENTS, AND MODEL CHOICE` | Replaced Rules 4, 5, 6, 7 with `### 4-7. COMMIT, SUBAGENTS, MODEL CHOICE` pointer section, keeping the first paragraph of Rule 7 word for word | `orchestration-skill` (`skills/loom-orchestration/SKILL.md`), `loom-hooks/_subagent-preamble.txt`, `skills/loom-plan-writer/SKILL.md`, `signal-text` (`loom/src/orchestrator/signals`) |
| 4 | `### 12. PROJECT KNOWLEDGE` | Kept what-to-record paragraph and 2-row stale-knowledge table; replaced curation mechanics with pointer to `/distill` | `surfaces` (`commands/distill.md`) |
| 5 | `### 13. SILENT FAILURE DETECTION` | Kept first three sentences word for word; replaced stage dispute/block/verdict sentences with pointer to signal and `loom-orchestration` | `orchestration-skill` (`skills/loom-orchestration/SKILL.md`), `signal-text` (`loom/src/orchestrator/signals`) |
| 6 | Before `---` preceding `**END OF RULES. FOLLOW EXACTLY.**` | Added `## HARD STOPS, AGAIN` closing block | — |

## Receiving worker: `orchestration-skill`

Target file: `skills/loom-orchestration/SKILL.md`

### Discipline E -> Rule 7

Already carried in Rule 7. Exact leaving text:

> **E. Cheapest capable agent.** Delegate every piece to the smallest model that can do it (Rule 7).

### Discipline F (last sentence) -> Rule 7 point 4, under "Outside a daemon-run stage"

Carries one tier up after a failed attempt; **receive if absent**: the clause on what the new brief holds (the task, both attempts and their evidence). Exact leaving text:

> The same mistake made twice goes to a subagent one tier up (Rule 7), briefed with the task, both attempts and their evidence.

### Rule 4 -> Rule 4

Carries the sequence, three completion conditions, and `loom check <stage-id> --static`. **Receive if absent**:

- `# its own Bash call, after the commit command returns`
- The `-A` and `.` prohibition in `Stage git add <specific-files> only, never -A or .; never run git commit.`
- `ONLY as the final step of the stage — never mid-stage`
- `Commits follow Conventional Commits: type(scope): description, type feat fix refactor test docs or chore, one commit per concern.`

Exact leaving text:

````markdown
### 4. COMMIT AND COMPLETE (HOOK-ENFORCED)

Before ending any worktree session (hard stop 3):

```bash
git add <specific-files>
loom stage commit <stage-id> -m "feat(scope): <description>"
loom request status <id> --wait 90   # its own Bash call, after the commit command returns
loom stage complete <stage-id>
```

Stage `git add <specific-files>` only, never `-A` or `.`; never run `git commit`.

**When to commit — at exit.** Exception: commit before filing a block or dispute when the stage cannot finish. For completion, commits happen ONLY as the final step of the stage — never mid-stage — once every subagent returned, every finding and failed criterion is fixed and re-reviewed, and the stage's gate then passed (`loom-orchestration` skill). `loom check <stage-id> --static` runs before the commit. Completion is the session's last act: `loom stage complete` prints `Host job: <state>` first. Run it alone; at most `2>&1 | tail -N` may follow it. `requested`/`pending`/`stopped`: rerun; `failed`/`rejected`/`refused`: fix, commit, rerun; `completed`: stop.

Commits follow Conventional Commits: `type(scope): description`, type `feat` `fix` `refactor` `test` `docs` or `chore`, one commit per concern.
````

### Rule 5 -> Coordinator preamble and beside `WORKER PREAMBLE`

Verification rules are carried by `loom-hooks/_subagent-preamble.txt` and the coordinator preamble. **Receive if absent**:

- `Subagents code and report; the main agent fixes and owns git (hard stop 3).`
- Beside `WORKER PREAMBLE`: `Loom's SubagentStart hook gives typed subagents loom-hooks/_subagent-preamble.txt; never paste it. Codex and agy workers use their own preamble.`

Exact leaving text:

> Subagents code and report; the main agent fixes and owns git (hard stop 3). They compile freely; in a stage, test by `loom test -- <command>`, never the full suite. The main agent runs full suites only through `loom check`. Integration-verify orchestrators and verifiers may run the full suite through `loom check integration-verify [--criterion <n>]`; never a bare runner. Loom's SubagentStart hook gives typed subagents `loom-hooks/_subagent-preamble.txt`; never paste it. Codex and agy workers use their own preamble.

### Rule 6 -> Rule 6 and waiting block

Carries ONE WORKER PER INDEPENDENT PIECE, "Two subagents never write one file.", and the in-stage waiting/queue protocol. **Receive if absent**:

- `Subagents are ONE-SHOT: brief completely, wait, harvest once, let it end. A follow-up is a fresh spawn of the same type.` (Rule 6)
- `Never pass name to a subagent spawn (agent teams are the exception): a named spawn idles as a teammate instead of stopping, so loom subagents watch cannot bind it and a named loom-code-reviewer records no review round.` (Rule 6)
- `Outside a stage the watch exits 5 (no LOOM_STAGE_ID, LOOM_SESSION_ID, LOOM_WORK_DIR) and a background Agent-tool subagent reports its own completion.` (after the waiting block)
- Any other bullet with no copy in Rule 6.

Exact leaving text:

```markdown
### 6. SUBAGENTS

Load the `loom-orchestration` skill before spawning: it holds the shapes, units staffing, preambles and waiting protocol. Four rules bind every spawn:

- ONE WORKER PER INDEPENDENT PIECE: pieces that can run at the same time each get a worker; two pieces share a worker only when they run in order, edit one file, or one is the mechanical companion of the other. Two subagents never write one file.
- Subagents are ONE-SHOT: brief completely, wait, harvest once, let it end. A follow-up is a fresh spawn of the same type.
- Never pass `name` to a subagent spawn (agent teams are the exception): a named spawn idles as a teammate instead of stopping, so `loom subagents watch` cannot bind it and a named `loom-code-reviewer` records no review round.
- Inside a loom stage, wait for a Claude-only wave with foreground parallel `Agent` calls, and for `run_in_background` spawns with one background `loom subagents watch`; in a stage whose signal lists units, spawn what the queue names, as named, from `loom subagents watch --queue`; never poll. Outside a stage the watch exits 5 (no `LOOM_STAGE_ID`, `LOOM_SESSION_ID`, `LOOM_WORK_DIR`) and a background Agent-tool subagent reports its own completion.
```

### Rule 7 -> Rule 7 (points 1, 3–5, Session start) and review loop step 1

Carries the Claude rows, floor lanes (`gpt-6-luna`, `gpt-6.1-terra`, `gemini-helium`), daemon-run native unit queue, 1500 s deadline, escalation ladder, fix-request path, and delegation cost test. `skills/loom-plan-writer/SKILL.md` (section 4, "Implementation lanes") and its agy implementers reference carry the unit-authoring model clauses (`gpt-6.2-sol`, `gpt-6.3-astra`, `gemini-4-neon`, `gemini-4-carbon`, top-rung move to agy).

**Receive if absent**:

- `loom-software-developer` list (Rule 7): `wiring, boilerplate, fixtures, renames, doc sync, contained unit tests, mechanical review fixes`
- `loom-software-engineer` list (Rule 7): `stateful verification, behavioural review fixes; refactors to spec`
- `loom-code-reviewer` (review loop step 1): `Read-only code/security/architecture review`
- Any other clause of the developer, engineer, senior, lead, `Explore`, or advisor rows lacking a copy
- Rule 7: `Fable-tier work has no pinned agent type; pass the model override at spawn.`
- Rule 7: `Outside a loom stage, with the Codex plugin installed, delegate codex work to codex:codex-rescue or /codex:rescue; agy runs only as a native worker inside a stage.`

Exact leaving text (first paragraph of Rule 7 stays in `CLAUDE.md.template` under `### 4-7.`):

```markdown
| Agent | Model | Use for |
| --- | --- | --- |
| `loom-software-developer` | Haiku (effort high; `effort: medium` for mechanical edits) | The default when the brief settles every decision (files, signatures, visibility, check command): wiring, boilerplate, fixtures, renames, doc sync, contained unit tests, mechanical review fixes |
| `loom-software-engineer` | Sonnet (effort medium; `effort: high` to debug or converge failing tests) | Work needing open-ended exploration or iteration on failing tests, stateful verification, behavioural review fixes; refactors to spec |
| `loom-senior-software-engineer` | Opus (effort medium) | Architecture across modules, new algorithms, concurrency and distributed systems, security-sensitive code, bugs of unknown cause; never visual or CSS fixes, review-finding fixes in code sonnet, haiku, codex or agy wrote, or mainstream feature code; a failed attempt is respawned at `effort: high`, then `loom-advisor` |
| `loom-lead-engineer` | Opus (effort medium) | One self-contained sub-system whose 2-3 narrow pieces across files share a design decision not yet settled: designs it, leads at most 3 typed subagents, verifies their work; never a small or single-file change, one hard piece (`loom-senior-software-engineer`), pieces whose interfaces are already pinned, or reading alone |
| `loom-code-reviewer` | — | Read-only code/security/architecture review |
| `Explore` | Haiku; `model: sonnet` to read behaviour | Codebase exploration past one lookup, at `effort: medium` (`effort: high` only to trace concurrency or a state machine); an omitted `model` locates on haiku; a main session on opus or fable never sweeps the codebase itself |
| `loom-advisor` | Fable | Rare read-only diagnosis after an opus failure at effort high; returns a diagnosis and next step |
| Native Codex or agy worker | codex: gpt-6-luna for mechanical work only; gpt-6.1-terra; gpt-6.2-sol for substantial units; gpt-6.3-astra when the lower tiers fail or on explicit request. agy: gemini-helium; gemini-4-neon at medium effort for substantial units; gemini-4-carbon when the lower tiers fail the piece, or when the user or the plan asks | On stages listing codex or agy in `implementers` whose signal lists units, the daemon starts each native unit from its queue on the lane the plan names; the main agent never starts one, and a unit has a 1500 s deadline. A unit whose own attempt fails goes one rung up on its own provider (a failed lead is exhausted); a top-rung unit moved to agy starts on carbon; a fix of returned work goes to a Claude worker through `loom subagents start --unit-id <id> --brief <path>` |

Fable-tier work has no pinned agent type; pass the model override at spawn.

Outside a loom stage, with the Codex plugin installed, delegate codex work to `codex:codex-rescue` or `/codex:rescue`; agy runs only as a native worker inside a stage.

Delegation (full policy: `loom-orchestration`) costs tokens times model tier: the main agent makes a change itself only when it is at most 20 lines in at most 2 files already read, proven by one command, and a fable main session delegates even those. Everything else goes to one worker per independent piece at the cheapest capable tier, escalating one tier only after a failed attempt.
```

### Rule 13 -> Stage dispute and block guidance

Carries dispute filing and verdict waiting. **Receive if absent**:

- `a subagent reports either to its orchestrator`
- The blocking sentence (needed because `generate_knowledge_stable_prefix` has no exit block): `blocks only a credential, a host install or a decision only a person can make with loom stage block <stage-id> "<what is needed and why>" (refused while the latest loom stage complete shows a failure a dispute covers)`

Exact leaving text:

> In a stage, the main agent disputes a wrong check, or one that fails only because of where completion runs (no network, git metadata, timeout, sandbox denial), naming every such criterion in one `loom stage dispute-criteria <stage-id> --criterion-index <n> ...` filing, and blocks only a credential, a host install or a decision only a person can make with `loom stage block <stage-id> "<what is needed and why>"` (refused while the latest `loom stage complete` shows a failure a dispute covers); a subagent reports either to its orchestrator. After filing, run `loom stage verdict <stage-id> --wait 540` once, in the foreground, shell timeout above the wait. It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`.

## Receiving worker: `surfaces`

Target file: `commands/distill.md`

### Rule 12 curation mechanics -> `commands/distill.md`

**Receive word for word** every sentence that `commands/distill.md` lacks (including the full write steps 1 to 4, the `annotate` and `sync` steps, and the sentence that history belongs only in the mistakes files). Exact leaving text:

```markdown
Tier-1 files in `doc/loom/knowledge/` — `architecture.md`, `entry-points.md`, `patterns.md`, `conventions.md`, `mistakes.md`, `stack.md`, `concerns.md` — are summaries plus pointers. A topic past ~40 lines moves to a tier-2 file `<category>/<slug>.md`, leaving a 2-4 line summary and link in tier-1.

**Current truth only, outside the mistakes files.** Every knowledge file except `mistakes.md` and `mistakes/*` states how the tree works now: no dated headings, no "was", "used to", "supersedes", or "before this" narratives, no change logs. When the tree changes, rewrite the section to the new truth with `replace-section`; never append a correction below the old text. History (what went wrong, why, what replaced it) belongs only there; a current-state entry links to the mistake instead of retelling it.

Outside a stage `loom memory` has no journal, so write knowledge yourself: a subagent reports its mistakes and the main agent writes them.

1. Find the home in `INDEX.md`: the tier-2 topic whose blurb covers it, else a new `<category>/<slug>`. Tier-1 files take summaries only.
2. Write through the CLI; every write regenerates `INDEX.md`. `loom knowledge update <category>/<slug> "<entry>"` APPENDS, scaffolding a new topic. Correct a section with `loom knowledge replace-section <file> "<Heading>" "<body WITHOUT the ## line>"`, never `update`; on a non-matching heading it appends and SAYS so — read that line, or the stale text stands. Name the wrong claim in the replacement.
3. A new topic also gets `loom knowledge annotate <category>/<slug> --blurb "<80 chars max>"` and a 2-4 line summary plus link in its tier-1 file.
4. A direct edit (only outside a stage) leaves `INDEX.md` stale: run `loom knowledge sync` after it. End a batch with `loom knowledge check`.
```

Stale-knowledge table row leaving `CLAUDE.md.template`:

```markdown
| knowledge-distill stage | Apply EVERY `stale-knowledge:` memory BEFORE curating anything new — unapplied ones are LOST when the plan completes — confirm no heading got duplicated. |
```

Closing sentence on receipts leaving `CLAUDE.md.template`:

> In a knowledge-distill stage every memory ends with `loom memory resolve`; `loom memory pending` is the queue.

### Note on `skills/loom-plan-writer/SKILL.md` (also owned by `surfaces`)

The plan-writer skill (section 4, "Implementation lanes") and its agy implementers reference already carry the native unit-authoring model clauses (`gpt-6.2-sol`, `gpt-6.3-astra`, `gemini-4-neon`, `gemini-4-carbon`, top-rung move to agy) leaving Rule 7 of `CLAUDE.md.template`. They are kept text; delete none of them.

## Receiving worker: `signal-text`

Target directory: `loom/src/orchestrator/signals`

No new sentences to add; the stage signal already carries the stage-exit commit and completion sequence (Rule 4), full-suite `loom check` gate rule (Rule 5), units queue spawning (Rule 6), and dispute/block/verdict exit block (Rule 13). Keep those carried sentences intact.

## Kept

- `AGENTS.md.template` (9502 B): no command, flag, or file removed from the tree; kept unchanged.
- `loom-hooks/_subagent-preamble.txt` (3910 B): no command, flag, or file removed from the tree; verification block (including `loom test -- <command>`) and first line kept unchanged.
- `CLAUDE.md.template`: preface, KNOWLEDGE-FIRST, Disciplines A–D and F (up to last sentence), Rules 1, 2, 3, 3b, 8, 9, 9b, 10, 11, 14, 15, 16, 17, 18, 19 with its table, and closing banner kept byte for byte.

## Outside my files

None.

## Retired strings

```text
```

## For the operator

- Rule 8 says "Package managers: `uv`, `bun`/`bunx` — never `npm`, `pip`.", which names tools only some projects use.
- Rule 1 names `./doc/plans/` as the only valid location, and a project may configure another docs root.
