---
name: loom-orchestration
description: Load before spawning subagents or running a loom stage as its main agent; skip for single-agent work. Delegation cost, briefs, waits, commits.
allowed-tools:
  - Read
  - Grep
  - Glob
  - Bash
  - Task
triggers:
  - spawn subagents
  - spawning subagents
  - delegate implementation
  - subagent brief
  - worker brief
  - fan out
  - file ownership table
  - coordinator preamble
  - worker preamble
  - subagents watch
  - harvest subagents
  - orchestrator commits
  - escalate tier
  - two-level hierarchy
---

# Loom Orchestration

Rules for spawning subagents or running a stage as main agent, beyond CLAUDE.md and the signal.

A stage whose signal lists units follows “In a daemon-run stage” via the unit queue. A session with no unit queue follows “Outside a daemon-run stage”.

## Session start

Take context in this order: your Knowledge Brief; the project's knowledge `INDEX.md` when it has one
(`doc/loom/knowledge/INDEX.md` unless the project configures another docs root), then only the
sections it points to; `loom knowledge context --query "<question>"` for a specific question;
`loom map --outline|--find-all|--impact` to locate code before opening a file. In a stage, find your session ID in `.loom/work/signals/` and read the signal's
units section if present. Ask the user if the stage signal is missing.

Exploration beyond one graph lookup or one ranged read always goes to an `Explore` subagent with a
concrete question and a bounded report: `model: haiku` to locate (an omitted `model` gets haiku),
`model: sonnet` when the answer needs reading behavior, both at `effort: medium`; `effort: high`
only to trace concurrency or a state machine. A main session on opus or fable never
sweeps the codebase itself: it reads the cheaper tiers' conclusions with `file:line` evidence.

## Rule 4 — Commit and complete

For completion, commits happen ONLY as the final step of the stage.

The commit is legitimate only once all three hold: (1) every subagent, coordinator, team, and
Workflow returned and was absorbed (an abandoned one counts only if you recorded
why); (2) the mini adversarial code review returned, every finding is fixed, the re-review is
clean; (3) the gate passed on the complete tree (in a standard stage the daemon runs it when your last worker returns, and `loom check <stage-id>` reads it). `loom stage complete` verifies every criterion itself from the recorded results: a check that passed is held, a check that failed or has no result runs again, and the completion checks run on the committed tree. `loom check <stage-id> --static` runs before `loom stage commit`. In a plan version 2 stage `loom stage complete` enforces condition (2): it fails until every changed file is covered by a recorded review round at its current content, one unscoped round is recorded and no finding is open. Loom bounds the loops: the eighth counted failed completion run (a failed `loom check` run counts only when its failure repeats the previous failed run's) and the fourth counted review round over one file that leaves a finding open park the stage for an operator (an unscoped round counts for every file, a scoped round for the files it lists); `loom stage review status <stage-id>` prints the review budget and the files due, and a `Run limit:` notice names the count on the seventh and eighth. A handoff never
justifies committing unverified work; list uncommitted files in it.

The gate runs itself. When your last worker returns, the daemon starts the stage's gate. After a fix, only the checks that failed run again. `loom check <stage-id>` returns the gate's current result and runs nothing on an unchanged tree; `loom check <stage-id> --rerun` runs every check. Read a failed report's output and recorded causes before briefing a fix.

Commit with `git add <specific-files>` then `loom stage commit <stage-id> -m "type(scope): description"`.
After the commit returns, run `loom request status <id> --wait 90` in its own Bash call.
Never stage with `-A` or `.` or run `git commit`. Use Conventional Commits, one commit per concern,
with `feat`, `fix`, `refactor`, `test`, `docs` or `chore`.
Commit before filing a block or dispute when the stage cannot finish.

Use `loom stage block <stage-id> "<what is needed and why>"` only for a credential, a host install
or a decision only a person can make. A disputable failure in the latest `loom stage complete` bars it.
A wrong check, or one that fails only because of where completion runs (no network, git metadata,
timeout, sandbox denial), is disputed: name every such criterion in one
`loom stage dispute-criteria <stage-id> --criterion-index <n> ... --reason "..."` filing, followed
by `loom stage verdict <stage-id> --wait 540`; a subagent reports it to its orchestrator.

## In a daemon-run stage

**A daemon-run stage: spawn what the queue names, as named.** When the stage signal lists units, the daemon owns a queue of them and decides which unit starts, when, on which provider and tier, and how many run at once. You never pick a tier, a provider or a number of workers, and you never start a native Codex or agy unit. Run `loom subagents watch --queue --timeout 540` in the foreground, with a shell-call timeout above the wait. Treat its exit distinctly:

1. **Exit 0** — units are admitted. Each is printed on one line with the exact `subagent_type`, `model`, `effort`, description prefix and first prompt line. Spawn each one as named, with the Agent tool, in the background, all in ONE message, then run the watch again. A spawn that differs from its line is denied.
2. **Exit 2** — the deadline passed with nothing for you to do. Run the watch again.
3. **Exit 4** — another wait of this session exists. Wait for it; start no second one.
4. **Exit 5** — the queue is unreadable, the stage has none, or the wait was interrupted by a restart. Run the watch once more; a second exit 5 means stop spawning and report it.
5. **Exit 7** — the queue is drained: every unit passed and the daemon's reviews are done. Go on to the stage's tail (Rule 4). A re-review due after this is yours: spawn `loom-code-reviewer` yourself, briefed from `loom stage review status <stage-id>`.
6. **Exit 8** — an entry needs a decision: an `exhausted` unit (its top rung failed, then the Claude opus lead; a lead has no higher rung), a unit whose check could not be judged (`undecided`: its confirmation runs were overlapped by other writers, or its check jobs ended without running the command; the line names the file with the details, and the unit was charged nothing), a unit the daemon cannot start (`cannot start: <text>`), a unit held by the stage-start check, or `cannot go on: <text>` (the operator runs `loom subagents release`). Write a brief and take an exhausted, undecided or cannot-start unit over with `loom subagents start --unit-id <its id> --brief <absolute path>`; release a held unit with `loom stage units amend`.

The watch also prints `stray: <path>` for a changed path no unit owns: review it. The queue watch is the one watch you run again; the `--worker` watch below is never re-armed.

In a daemon-run stage, to have a review finding or a gate failure fixed, write one brief and run `loom subagents start --unit-id <id> --brief <absolute path>`, alone in its own Bash call; add `--mechanical` when every finding is mechanical, and `--check <command>` once for each command that proves the fix. Then read the verdict in your next Bash call with `loom request status <id> --wait 90`, before you run the watch again: until the daemon has queued the fix the watch still answers as before, and a refusal is shown only there. The daemon queues the fix on Claude and the watch names it. A new id adds a fix, the id of an exhausted, undecided or cannot-start unit takes that unit over, and an id that names any other unit is refused. `Explore`, `loom-logic-prober` and `loom-advisor` spawns need no queue entry. Only the stage's main agent, or a lead engineer it spawned, creates Claude subagents.

A held unit of the units section is not started: read its failures, run `loom stage units amend <stage> <unit> [--owns <path>]... [--creates <symbol>]... [--changes <symbol>]...` with only the failed claim's flags (each replaces that whole list; repeat kept entries); the queue takes it once it is released.

A native unit has a 1500 s deadline; one that passes it ends timed out and is queued again one rung up with its partial tree.

**Declared skills.** A stage may list `skills:` (full names such as `loom-rust`). Pass declared skills and their signal-named invocation to applicable Claude briefs.
Quote applicable rules in Codex and agy briefs; they do not open skills.

Rule 7 gives the daemon's ladder and the tiers for workers a lead briefs. Use Rule 6 for those
briefs and for queue-exempt waits.

## Outside a daemon-run stage

Sessions without daemon-started units or a unit queue delegate here, including sessions outside a plan, integration-verify and knowledge stages.

### Rule 6 — Subagents

| Shape | When | Cost | Who commits | Which preamble |
| --- | --- | --- | --- | --- |
| **Flat fan-out** (default) | Independent file changes, tests alongside implementation, exploration | 1 spawn level | Main agent | Worker preamble |
| **Lead engineer** | One self-contained sub-system whose 2-3 narrow pieces across files share a design decision not yet settled; NOT for a small or single-file change, one hard piece, pieces whose interfaces are already pinned, or reading alone | +1 opus spawn | Main agent | Worker preamble |
| **2-level hierarchy** | >~6 tasks in 2-4 DISJOINT territories, 2+ tasks each, well-defined for sonnet workers; NOT for ≤~6 tasks, shared files, cross-territory iteration, or sequential work | +1 coordinator per territory | Main agent | Coordinator preamble for leads, worker preamble for leaves |
| **Agent teams** | Wide, exploratory work needing inter-agent messaging or dynamic task discovery; NOT for concrete assignments with clear file ownership | ~7x whole-job | Team lead, who alone runs `loom stage complete` and `loom memory` | Worker preamble |

Team lead: TeamCreate → TaskCreate → spawn → monitor (TaskList) → shut down ALL teammates.
In a stage, read the gate and complete (Rule 4). Delegate and keep context <40%.

Subagents are ONE-SHOT. Brief them fully and let them end. Spawn the same type afresh for a follow-up.

Two subagents never write one file; serialize in one subagent or split stages. Every prompt carries a file-ownership table:

| Subagent | Files Owned (write) | Files Read-Only | Shared context — quoted in the brief, do not open |
| --- | --- | --- | --- |
| Subagent 1 — [role] | `path/to/files` | `shared/config` | `patterns.md#<heading>` |
| Subagent 2 — [role] | `other/files` | `shared/config` | `patterns.md#<heading>` |

**Sibling-read ledger.** Reads ledgers are
`$LOOM_WORK_DIR/hooks/reads/<LOOM_SESSION_ID>/<agent-id>.tsv` (outside a stage, per session
under `${TMPDIR:-/tmp}/loom-reads/`). When a subagent reads whole a file of over 200
lines that a sibling already requested whole and unchanged, the read guard appends
`<absolute path>\t<lines>\t<agent count>\t<UTC timestamp>` to that directory's `_shared.tsv`
(latest row per path wins). Read it before the next briefs: quote such a file
in the brief as `file:line` ranges.

**Checking on subagents: foreground `Agent` calls for a Claude-only wave, one owned `loom subagents` wait otherwise, never a poll loop.** Put a Claude-only wave's `Agent` spawns in ONE message without `run_in_background`; the results return together, with no watch. For `run_in_background` spawns, spawn every worker first and capture each agent ID from the spawn result. Then run ONE `loom subagents watch --worker claude:<agent-id> --timeout 3600` through the Bash tool's `run_in_background`, one `--worker` per worker. It binds them once, holds one lease for the parent session, prints an initial and a terminal record, then exits. Treat its exit distinctly:

1. **Exit 0** — every bound worker has fresh, correlated success evidence; a recorded `SubagentHandback` counts without its `SubagentStop`.
2. **Exit 2** — the wait deadline passed. This is not proof that any worker died.
3. **Exit 3** — a bound worker failed or was cancelled.
4. **Exit 4** — a wait for this parent session already exists: `AlreadyWaiting` for the same worker set or `Busy` for a different set. No second monitor was started.
5. **Exit 5** — worker identity or terminal evidence is unknown. This is never success.
6. **Exit 6** — a bound worker hung: no transcript growth past the stall budget (`--stall-secs`, default the stage's `subagent_timeout_secs`, else 600 s). `TaskStop` the Claude worker, confirm it stopped, then RE-DELEGATE the rest in a smaller brief.

Harvest each worker's terminal report exactly once. Never re-arm the watch and never poll with `loom subagents list`, `loom subagents harvest`, `git status`, `wc`, or `ls`; `list` and `harvest` remain one-shot diagnostics. Only exact authoritative terminal evidence permits completion. An exit 6 stall is no proof of termination. Never absorb the work into yourself — the orchestrator decomposes, delegates, owns the gate, and commits; it does not implement (hard stop 6). Re-read the tree before writing the new brief: a stale brief is worse than no brief. Never complete the stage while any subagent is still out (Rule 4).

Outside a stage, the watch exits 5 without `LOOM_STAGE_ID`, `LOOM_SESSION_ID` and `LOOM_WORK_DIR`.
Background Agent calls report their own completion.

**2-level cap:** main agent → coordinators → workers. Spawn each coordinator as `loom-lead-engineer`
(outside units, pass `model: sonnet` unless its integration needs judgment); the other engineer types
are leaves. Spawn workers BY AGENT TYPE — untyped spawns are denied inside a stage, and outside one unless they pass `model`.

Omit `name` except for agent teams. A named spawn idles as a teammate, so the watch cannot bind it
and a named `loom-code-reviewer` records no round.

In a stage with no unit queue, staff Claude workers only: one per independent piece, by agent type (haiku `loom-software-developer`, sonnet `loom-software-engineer`, opus `loom-senior-software-engineer`, or `loom-lead-engineer` for a sub-system), independent ones in ONE message; it has no native lane.

In a stage, pass declared skills as above and use `loom test [--timeout-secs <n>] -- <command>` for worker tests. Every prompt carries preamble, assignment, files, acceptance, task detail.

COORDINATOR PREAMBLE — start every coordinator prompt with it:

```text
COORDINATOR ROLE - YOU ARE A SUBAGENT COORDINATING WORKERS (ONE LEVEL ONLY):
- You own ONE territory: [TERRITORY]. Never touch files outside it.
- Partition your territory into DISJOINT worker file sets - shared writes = LOST WORK
- Spawn workers via the Task tool BY AGENT TYPE (loom-software-developer = haiku; loom-software-engineer = sonnet; loom-senior-software-engineer = opus) and never pass `name`; include the WORKER PREAMBLE as the first lines of EVERY worker prompt; spawn independent workers in ONE message
- Never sweep the codebase yourself: past one graph lookup or ranged read, spawn `Explore` (`model: haiku` to locate, `sonnet` to read behaviour, `effort: medium`; `high` only to trace concurrency or a state machine)
- Workers NEVER spawn subagents - LEAVES in loom's 2-level tree
- Delegate implementation; write at most small glue/fixes within your territory
- Compile freely. Workers test their code with `loom test -- <command>`, never the full suite: a standard stage's gate runs it and loom refuses a full run there. The same holds for the main agent's own test runs. Integration-verify full runs use `loom check integration-verify [--criterion <n>]`, never a bare runner. The main agent fixes.
- Return files changed, verification command + result, failures/blockers, insights; no file dumps or diffs.
- NEVER run git commit, git add -A/., or loom stage complete - the main agent commits with `loom stage commit`
- Record insights via loom memory note/decision; NEVER use Claude Code auto-memory
- Pick targets with `loom map --find-all|--outline|--impact` and `loom knowledge context --query` before reading
```

WORKER PREAMBLE — SubagentStart supplies `loom-hooks/_subagent-preamble.txt` to typed subagents.
Give them the addendum below and leave the preamble to the hook. Codex and agy use their own preambles.

```text
WORKER RESTRICTIONS - YOU ARE A LEAF AGENT:
- NEVER spawn subagents (Task tool) - the hierarchy is capped at 2 levels; do the work yourself
- Touch ONLY your assigned files: [FILES]
- Return a short report: what changed, anything surprising, anything unresolved
```

Subagents code and report to their orchestrator, including blocks and disputes. The main agent fixes and owns git.

### Rule 7 — Model allocation

1. DELEGATION IS A COST DECISION: TOKENS TIMES MODEL TIER (hard stop 6). A
   stage's main agent decomposes the work, briefs subagents, owns the gate and
   commits. A spawn costs a written brief, the subagent's boot (about 28,000
   tokens before it reads anything) and a harvest turn. The main agent makes a
   change itself only when ALL of these hold: at most 20 changed lines, in at
   most 2 files it has already read this session, no further exploration, and
   one command proves it. Anything larger is delegated. A main session running
   FABLE delegates even those: a cheaper tier can do them, and every fable turn
   costs more than the spawn.
2. INVESTIGATION ENDS IN A BRIEF OR IN A SMALL CHANGE. The moment you finish
   reading the code and know what the fix is, apply point 1's test. If it
   fails, you are at the delegation boundary: write the understanding down
   (file:line, root cause, the change to make, signatures, patterns to match,
   acceptance) and spawn. The diagnosis being yours does not make a large
   change yours.
3. EVERYTHING BEYOND POINT 1 IS DELEGATED, one worker per independent piece,
   at the CHEAPEST tier that can do the piece. Pieces that can run at the same
   time each get a worker; two pieces share a worker only when they must run
   in order, edit one file, or one is the mechanical companion of the other.
   A spawn costs about 28,000 tokens of boot and a brief: small beside a
   stage, and never the reason to make one worker do two independent pieces in
   turn. Split a worker expected to run past about 30 minutes; keep each under
   about 400,000 tokens. Pick PER SUBAGENT by what that piece needs, never once
   for the whole stage, and
   default downward. HAIKU (loom-software-developer, effort high; pass
   `effort: medium` for mechanical edits): the default for a piece whose brief
   settles every decision — files, visibility, exact change, check command.
   Never haiku: an open decision, a bug of unknown cause, concurrency,
   security-sensitive code, a data-loss path, stateful git or server
   verification. Exploration beyond one graph lookup or one ranged read goes to
   `Explore` as Session start says, never to a main session on opus or fable.
   CODEX and AGY units are the daemon's: it starts each on the lane its unit
   names, and you never start one or pick its model, effort or number. The floor
   lanes are gpt-6.1-terra and gemini-helium, and
   gpt-6-luna for mechanical work only (an unmarked one starts on terra). No lane is first or default;
   list order means nothing.
   SONNET (loom-software-engineer, effort medium; pass
   `effort: high` to debug or converge failing tests): pieces that need
   open-ended exploration across modules, debugging, or the initial iteration
   on failing tests, or are too large to brief in that detail. A piece between
   sonnet and opus goes to sonnet.
   OPUS (loom-senior-software-engineer, effort medium)
   implements architecture across modules, new algorithms, concurrency,
   distributed systems, security-sensitive code, bugs of unknown cause. It
   takes no visual or CSS fixes, no fixes for review findings in code sonnet,
   haiku, codex or agy wrote (a fix request starts on sonnet, haiku with
   `--mechanical`; other fixes return to sonnet or haiku, whichever wrote the
   piece; escalate only on a failed fix, never to a native lane), and no
   mainstream feature
   code. The
   orchestrator passes no `effort` to opus on a first attempt. LEAD
   (loom-lead-engineer, opus, effort medium) owns one self-contained
   sub-system whose 2-3 narrow pieces span files and share a design decision
   not yet settled: it designs it, briefs at most 3 typed subagents and
   validates their work; never a small or single-file change, one hard piece,
   pieces whose interfaces are already pinned (workers directly) or reading
   alone (`Explore`). FABLE implements only
   visual/UI design and extremely challenging algorithmic design. In a standard
   stage the GATE is the gate the daemon starts when your last worker returns;
   an integration-verify stage's gate starts with the session. Either way the
   orchestrator reads the result, owns fixes and the commit. Spawn BY AGENT TYPE.
4. FAILURE MOVES THE WORK UP ONE TIER. A failure misses clear acceptance:
   a failing test, a correctness finding. A vague brief, or a worker that
   stopped on an open decision, is an orchestrator failure: complete the
   brief and respawn the same tier.
   Settle every decision one lookup would answer before choosing a tier; one
   left open is no reason to pick sonnet over haiku. A real failure moves up
   one tier with every attempt and its evidence in the new brief: haiku,
   sonnet, opus at effort medium, opus at `effort: high`.
   Never skip a tier or rerun one on the same failure.
   The daemon applies the ladder. It starts every unit on its lane, and no
   provider has a count bound by default: every ready unit starts. A unit
   whose own attempt fails its check is queued again one rung up on its own provider
   (Claude: haiku, sonnet, opus; Codex: luna, terra, sol, astra; agy:
   helium, neon, carbon), with every attempt and its evidence in the new
   brief. A first attempt moves to another licensed provider when its own has no
   room, shows the shift signal or is unavailable; a retried one waits, or goes
   to Claude if its lane is unavailable, at the equivalent rung,
   never at codex astra. A top-rung failure queues
   an opus exception; a check naming another unit's file, a lead. A fix of returned work goes to Claude.
   The daemon holds work back only on a signal of the provider itself: a
   rate-limit, quota or overload response backs that provider off, and it
   grows back with clean ends and quiet periods. A unit
   whose attempt a provider throttle ended is started again after 60 s, and
   after 120 s when a throttle ends it a second time. A quota window past
   `ceilings.shift_percent` (default 75) moves new eligible units to another
   licensed provider with headroom and stops nothing. A ceiling on a
   provider's running workers is the user's to set (`ceilings.claude_workers`,
   `ceilings.codex_workers`, `ceilings.agy_workers`; 0 is none). Loom sets no
   bound for the machine.
5. THE LADDER ENDS AT `loom-advisor` (fable, read-only), RARELY: spawn it
   only after an opus implementer failed at effort high, typically a stubborn
   bug, with every attempt. Its diagnosis goes to an opus implementer at
   `effort: high`.

Haiku takes wiring, boilerplate, fixtures, renames, doc sync, contained unit tests and mechanical
review fixes. Sonnet takes stateful verification, behavioural review fixes and refactors to spec.
Fable-tier work has no pinned agent type. Pass the model override at spawn.

Outside a stage, use `codex:codex-rescue` or `/codex:rescue` if the plugin is installed.
agy runs only as a native stage worker.

Keep each assignment within point 3's size; decompose via Rule 6 instead of escalating for
context headroom. The cheaper the tier, the fuller the brief: paths, `file:line` ranges (opus and
fable briefs too), signatures, patterns, steps, per-step acceptance, decisions settled, traps
named. Never paste code the worker can open. Plan authors: rubric in `/loom-plan-writer`.

## Plan version 2 stages

The signal names contracts, review gate and carried findings; this is the flow.

**Contracts** (standard stages with `contracts`). The contract writer is a companion session beside you, never a subagent: never write a contract or harness path (a commit changing one is refused; once frozen, commit them unchanged). Until its freeze `loom check` names it and starts nothing and completion is refused: keep working, never pass `--force`. The write-deny skips Codex and agy units, and nothing catches their pre-freeze edit (the freeze binds the bytes it finds): native briefs name contract and harness paths off limits from the start. `loom stage contracts show|restore <stage-id>` prints or restores them.
Contracts run confined (no network, writes only in the worktree and TMPDIR, no nested sandbox): `loom check <stage-id> --contracts` runs them alone at the gate; a plain `loom check
<stage-id>` runs them after the goal-backward checks. A wrong contract is disputed; a frozen file
changes only by replacement: copy it to `$LOOM_SCRATCH_DIR`, edit the copy, run the project's formatter in check mode,
trial it with `loom check <stage-id> --contracts --replacement <frozen-file>=<path>`, then file
ONE `loom stage dispute-contract <stage-id> --replacement <frozen-file>=<path> --reason "..."` (repeat `--replacement` per file; loom names the contracts of each replaced file) (refused without a passing trial of those bytes at
HEAD). An accept writes it to the worktree.

**The review loop** (standard and integration-verify stages):

0. Logic probe (once per stage): when the change touches a logic-risk area or the description carries an `INVARIANTS:` line, spawn ONE `loom-logic-prober` BY AGENT TYPE after the last writer returns, in the same message as the queued unscoped review (or the first round in a stage without a queue). Reviewers do not wait for its report. Snapshot, brief, restore and failure: `references/logic-probe.md`. Paste its `## Probe Report` into the fix worker's brief with the round's findings and into the follow-up reviewer's brief; the first-round reviewers never receive it.
1. In a daemon-run stage the daemon queues the reviews (scoped ones per unit, then one unscoped review) and the watch names each. Spawn it as named. After exit 7, spawn each re-review yourself. For reviews you spawn yourself, use `loom-code-reviewer` BY AGENT TYPE, without `name`, with the model and effort `loom stage review status` prints. The guard refuses a mismatch. The reviewer is read-only and covers code, security and architecture.
   The guard uses `models.code_reviewer_model` (opus by default) for the first round,
   `models.code_reviewer_followup_model` (sonnet by default) once an unscoped well-formed round is recorded.
   Only this type records rounds. Its hook reads the `loom-review` block from its
   `SubagentHandback` report, else its final message. Invalid/missing blocks do not count. Reviewers lack the signal:
   paste the stage's acceptance criteria (with `exit_code` and `stdout_contains` where set),
   every other expectation the signal lists for a criterion and the stage's description into the
   brief of every review you start yourself. A queued review's brief carries the commands and
   description only: in its prompt, below the named first line (the only one the guard compares),
   add every expectation the signal lists for a criterion. For a scoped reviewer you brief, list its files. The reviewer echoes them as `scope:` in its `loom-review` block. A scoped round covers the files it lists. The gate needs every changed file covered at its current content and one unscoped round. Scope a re-review to the files due and the open findings' files; if the stage does not change one of them, run it unscoped. Its reviewer reads the callers of what changed.
2. Send all findings of a round to ONE fix worker before ONE re-review on the follow-up model. In a daemon-run stage the fix worker is a fix request: `loom subagents start --unit-id <id> --brief <absolute path>`.
   Brief with `loom stage review status <stage-id>`: rounds, all open finding ids
   (own and carried), the files due for review and the files covered. Review the files due and the open findings; list each open id under `resolved` or `unresolved`.
   A finding whose scenario names a concrete input gets its regression test first: the fix worker sees it fail on the current tree, then fixes; one it cannot reproduce returns as a dispute candidate.
3. Findings block completion; a `minor` one becomes a `[minor]` suggestion. Suggestions never block.
   Fix and re-review or dispute each finding. `resolved` later, or a judge's `dismiss` or `defer`,
   closes it; `uphold` does not.
4. File every dispute you have, each kind with its own command, one after another; a round's findings in one:
   `loom stage dispute-findings <stage-id> --finding <id> ... --reason "..."`.
   Then run `loom stage verdict <stage-id> --wait 540` once, in the foreground, with a shell-call timeout above the wait. It waits for your filings to reach loom, reports a refused filing with the command to rerun, and prints the verdict; run it again while it prints `pending`. A verdict that upholds no finding lets the daemon complete a passing tree. A fourth dispute of one kind, or a seventh agent-filed dispute across all kinds, means `NeedsHumanReview`; each dispute command prints what is left.

**Review order (plan v2):** review comes first and the gate after it. One fix worker handles all findings of a round, then one re-review on the follow-up model, until the review is clean. Then read `loom check <stage-id>` (the daemon also starts the gate itself when workers return), run `loom check <stage-id> --static`, commit and complete. A failed criterion goes to a fix worker and back through re-review before the gate is read again. `loom stage complete` verifies every criterion from the recorded results. After the final round, code edits including formatting need re-review. Two kinds of file need none: an intact frozen file while the latest unscoped round is on the current merge base, and prose markdown outside skills/, agents/, commands/, loom-hooks/, .claude/, .codex/, tests/, fixtures/ and guidance/ whose name does not start with CLAUDE or AGENTS. Every other edit, comments and blank lines included, needs re-review. Commits do not change it.

**Test integrity** (standard, integration-verify). Completion compares test files to base.
Fewer declarations or assertions in a language, assertion statements lost or changed in a test file
at base (a reflow or a lowered ledger entry does not count; an identical move into a collected file
cancels, an edited move or one into an undeclared file raises TI-edit), or a loosened
`ratchet_files` entry each raise an event; `loom stage review integrity <stage-id>` lists them.
Revert the cause or dispute: `loom stage dispute-integrity <stage-id> --event <id> ...`. Reviewers
see them; fix their findings before the final round. An accepted count event holds while its total
does not drop; accepted TI-edit and TI-ratchet events pin the file's sha256, so a later edit reopens them.

**What `loom stage complete` checks, in order.** The daemon checks steps 7 and 8 before it queues
the host job and again when it applies a passing run. The job first runs the gates that only read the
tree (knowledge scope, `wiring` and `reachable`, unwired files, duplicate symbols, frozen-file
hashes), records every gap and ends on any with `acceptance not run: fix the static gaps first`;
`loom check <stage-id> --static` runs them without acceptance. Then step 1; only a pass continues to
steps 2 to 6, each run even after an earlier one failed.

1. Acceptance criteria. A criterion whose test runner selected zero tests fails. In a standard stage the criteria run at the same time, each holding one check slot (at most `ceilings.check_commands` slots, default 4; `loom config -k ceilings.check_commands <n>`). They share the stage's checkout and whatever the project's tools keep there, and `setup` prefixes each criterion, so it runs several times at once. A criterion that needs a shared service (a database, a port, a device) carries `exclusive: true` in the extended form and runs alone, as `pytest tests/test_store.py`, `go test ./store/...` or `bun test store.test.ts` would. Integration-verify criteria run one at a time. A wait for a slot counts against no timeout; `loom config --list` shows how long gate jobs waited.
2. Goal-backward checks: `artifacts`, `wiring`, `wiring_tests`, the dead-code check,
   `regression_test` and `reachable`.
3. Standard stages with contracts: every frozen file matches its frozen hash, and every contract
   test passes.
4. Standard stages: the tests that reach the stage's changed code pass. A test loom cannot select
   or run only prints a note, and so does a selection whose tests fail at the stage's base with
   at least as many failures counted (a build failure or unreadable output at both still fails).
   A failure the stage did not cause is disputed, never blocked:
   `loom stage dispute-criteria <stage-id> --field impact-tests --test <id> ... --reason "..."`,
   with the ids (`IT-<runner>:<package>`) the last failing run of the exact
   `loom stage complete <stage-id>` listed. An accepted failure stays accepted while it gets no worse.
5. Integration-verify: every completed stage's `reachable` checks, re-run on the merged tree.
6. Every stage: `after_stage` commands, unwired files and duplicate symbols. Integration-verify also re-runs every completed stage's `wiring` checks.
7. Test integrity (standard and integration-verify).
8. Review gate (standard and integration-verify): every changed file is covered by a
   well-formed round at its current content, one well-formed unscoped round exists, and no
   finding, own or carried, is open.

**Integration-verify.** Its signal lists every pending reviewer suggestion of the plan's stages,
with its id. Consider each one: implement it, or leave it pending for knowledge-distill to record.
Resolve each one you implement with
`loom memory resolve <id> --outcome implemented --reason "<what changed>"`. Integration-verify
never defers a finding: fix it or dispute it. A `defer` ruling on its dispute is turned into a
request for more evidence.

## Reference

**Stage lifecycle:** `WaitingForDeps → Queued → Executing → Completed → Verified` (also `Blocked`,
`NeedsHandoff`, `WaitingForInput`). Retry a failed merge: `loom stage merge <stage-id>`.

**References:** cite code as `path:first-last`.
