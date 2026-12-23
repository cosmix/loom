# Orchestration skill cleanup

## Start

```text
$ wc -c skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md
32124 skills/loom-orchestration/SKILL.md
 7459 skills/loom-orchestration/references/logic-probe.md
39583 total
```

The template snapshot still had Rule 4. It measured 21,493 B.

## Received

Compared the template worker's final evidence with the snapshot and the skill. There were no
additional arrivals. Byte counts cover the received clauses, with the original commit command
and hook description counted as existing text. BLOCK_C already gives the one-shot wait and harvest.

| Template sentence | Class | Skill anchor or placement | Added B |
| --- | --- | --- | ---: |
| “Before ending any worktree session” and its four commands | Carried, except the wait clause | `Commit with`; `loom stage complete` | 0 |
| “`loom request status <id> --wait 90` # its own Bash call, after the commit command returns” | Arrives, wait clause | Rule 4 commit paragraph | 46 |
| “Stage `git add <specific-files>` only, never `-A` or `.`” (then “never run `git commit`”) | Arrives, staging clause | Rule 4 commit paragraph | 28 |
| “**When to commit — at exit.** Exception: commit before filing a block or dispute when the stage cannot finish.” | Arrives | Rule 4 commit paragraph | 69 |
| “commits happen ONLY as the final step of the stage — never mid-stage” | Arrives | Rule 4 opening | 67 |
| “once every subagent returned, every finding and failed criterion is fixed and re-reviewed, and the stage's gate then passed” | Carried | `The commit is legitimate only once`; `A failed criterion goes to a fix worker` | 0 |
| “`loom check <stage-id> --static` runs before the commit.” | Carried | `--static` runs before | 0 |
| “Completion is the session's last act: `loom stage complete` prints `Host job: <state>` first. Run it alone; at most `2>&1 \| tail -N` may follow it. `requested`/`pending`/`stopped`: rerun; `failed`/`rejected`/`refused`: fix, commit, rerun; `completed`: stop.” | Kept out: carried by the signal | `append_commit_timing_rules`, `append_completion_rules` and `generate_knowledge_stable_prefix` | 0 |
| “Commits follow Conventional Commits: `type(scope): description`, type `feat` `fix` `refactor` `test` `docs` or `chore`, one commit per concern.” | Arrives, names and scope | Rule 4 commit paragraph | 108 |
| “Subagents code and report; the main agent fixes and owns git (hard stop 3).” | Arrives | Rule 6, after preambles | 61 |
| “They compile freely; in a stage, test by `loom test -- <command>`, never the full suite.” | Carried | `Compile freely. Workers test their code with` | 0 |
| “The main agent runs full suites only through `loom check`.” | Carried | `The same holds for the main agent's`, `Integration-verify full runs use` | 0 |
| “Integration-verify orchestrators and verifiers may run the full suite through `loom check integration-verify [--criterion <n>]`; never a bare runner.” | Carried | `Integration-verify full runs use` | 0 |
| “Loom's SubagentStart hook gives typed subagents `loom-hooks/_subagent-preamble.txt`; never paste it. Codex and agy workers use their own preamble.” | Arrives, path, paste rule and native preambles | Rule 6, WORKER PREAMBLE lead-in | 106 |
| “Load the `loom-orchestration` skill before spawning: it holds the shapes, units staffing, preambles and waiting protocol. Four rules bind every spawn:” | Carried | `Load before spawning subagents`; reduced template §4-7 also carries load rule | 0 |
| “ONE WORKER PER INDEPENDENT PIECE” with the three exceptions | Carried | `one worker per independent piece` | 0 |
| “Two subagents never write one file.” | Carried | `Two subagents never write one file` | 0 |
| “Subagents are ONE-SHOT: brief completely, wait, harvest once, let it end. A follow-up is a fresh spawn of the same type.” | Arrives | Rule 6, by ownership | 102 |
| “Never pass `name` to a subagent spawn (agent teams are the exception): a named spawn idles as a teammate instead of stopping, so `loom subagents watch` cannot bind it and a named `loom-code-reviewer` records no review round.” | Arrives | Rule 6, by agent types | 149 |
| “Inside a loom stage, wait for a Claude-only wave” through “one background `loom subagents watch`” and “never poll” | Carried | `Checking on subagents` | 0 |
| “in a stage whose signal lists units, spawn what the queue names, as named, from `loom subagents watch --queue`” | Carried | `spawn what the queue names, as named` | 0 |
| “Outside a stage the watch exits 5 (no `LOOM_STAGE_ID`, `LOOM_SESSION_ID`, `LOOM_WORK_DIR`) and a background Agent-tool subagent reports its own completion.” | Arrives | Rule 6, after waiting block | 150 |
| “Check skills and agents first; the prompt-submit hook names matches and their invocation. UI or visual work loads `loom-frontend-design` via `/loom-skills`.” | Stays in template | §4-7 | 0 |
| Developer row, tier, effort and settled-brief conditions | Carried | `the default for a piece whose brief` | 0 |
| “wiring, boilerplate, fixtures, renames, doc sync, contained unit tests, mechanical review fixes” | Arrives | Rule 7, after allocation block | 111 |
| Engineer row, tier, effort and open-ended work | Carried | `high` to debug or converge failing tests | 0 |
| “stateful verification, behavioural review fixes; refactors to spec” | Arrives | Rule 7, after allocation block | 83 |
| Senior row, tier, domains, exclusions and escalation | Carried | `implements architecture across modules`; `THE LADDER ENDS AT` | 0 |
| Lead row, tier, shared decision, three-worker limit and exclusions | Carried | `share a design decision`; `briefs at most 3 typed subagents` | 0 |
| “`loom-code-reviewer` … Read-only code/security/architecture review” | Arrives | Review loop step 1 | 69 |
| Explore row, models, effort and exploration rule | Carried | `concrete question and a bounded report` | 0 |
| Advisor row, read-only diagnosis after opus high | Carried | `THE LADDER ENDS AT` | 0 |
| Native floor models, including luna for mechanical work only | Carried | `gpt-6-luna for mechanical work only` | 0 |
| Native row, sol/astra and neon/carbon choices, carbon at top rung | Carried in plan-writer | `Implementation lanes`; agy implementers reference | 0 |
| Native row, daemon starts workers on the named lane | Carried | `it starts each on the lane` | 0 |
| Native row, 1500 s deadline | Carried | `A native unit has a 1500 s` | 0 |
| Native row, escalation on own provider and exhausted lead | Carried | `one rung up on its own provider`; `a lead has no higher rung` | 0 |
| Native row, returned work goes to Claude through a fix request | Carried | `The daemon queues the fix on Claude` | 0 |
| “Fable-tier work has no pinned agent type; pass the model override at spawn.” | Arrives | Rule 7, after allocation block | 75 |
| “Outside a loom stage, with the Codex plugin installed, delegate codex work to `codex:codex-rescue` or `/codex:rescue`; agy runs only as a native worker inside a stage.” | Arrives | Rule 7, after allocation block | 128 |
| Rule 7 paragraph and discipline E, cost, small-change test, Fable, cheapest tier and failed-attempt escalation | Carried | `DELEGATION IS A COST DECISION`; `EVERYTHING BEYOND POINT 1 IS DELEGATED`; `FAILURE MOVES THE WORK UP ONE TIER` | 0 |
| “The same mistake made twice goes to a subagent one tier up (Rule 7), briefed with the task, both attempts and their evidence.” | Carried | `one tier with every attempt and its`; `Keep each assignment within point 3's size` | 0 |
| “blocks only a credential, a host install or a decision only a person can make with `loom stage block <stage-id> "<what is needed and why>"` (refused while the latest `loom stage complete` shows a failure a dispute covers)” | Arrives | Rule 4 closing | 202 |
| “a subagent reports either to its orchestrator” | Arrives | Rule 6, after preambles | 53 |
| Rule 13, dispute a wrong or environment-only check and group criteria in one filing | Kept out: carried by the signal | `STAGE_EXIT_RULES` (`BLOCK_F`) on the standard, integration-verify and knowledge-distill prefixes | 0 |
| Rule 13, wait once for a verdict, reporting refused filing and rerunning on pending | Carried | `reports a refused filing with the command` and `STAGE_EXIT_RULES` | 0 |
| Plan 1 gate start and continued gate results | Carried | `The gate runs itself` | 0 |
| Plan 1 skeleton-stage exception | Stays in template | Rule 2 | 0 |

## Moved under the heading

| Sentinel | From | To |
| --- | --- | --- |
| `A daemon-run stage: spawn what the queue names` through fix request | Rule 6 | In a daemon-run stage, intact |
| `A held unit of the units section` through whole-list replacement detail | Rule 6, no-queue paragraph | In a daemon-run stage, after queue procedure |
| `A native unit has a 1500 s deadline` | Rule 6, coordinator paragraph | In a daemon-run stage |
| `Declared skills.` | Rule 6 | In a daemon-run stage, with a pointer from no-queue staffing |
| `Flat fan-out` and team lead | Rule 6 | Outside a daemon-run stage, Rule 6 |
| `Two subagents never write one file` and ownership table | Rule 6 | Outside a daemon-run stage, Rule 6 |
| `Sibling-read ledger` | Rule 6 | Outside a daemon-run stage, Rule 6 |
| `Checking on subagents` | Rule 6 | Outside a daemon-run stage, Rule 6, byte intact |
| `2-level cap`, no-queue staffing and prompt contents | Rule 6 | Outside a daemon-run stage, Rule 6 |
| `COORDINATOR ROLE` and `WORKER RESTRICTIONS` fences | Rule 6 | Outside a daemon-run stage, Rule 6, byte intact |
| `DELEGATION IS A COST DECISION` through point 5, and brief length | Rule 7 | Outside a daemon-run stage, Rule 7, allocation block byte intact |

## Deleted

The graph's quick and full paths use checkout metadata and the work directory
(`commands/map.rs::execute_graph_views`, `map/quick.rs::load`, `commands/map/load.rs::load_graph`).
The implementation boundary precludes those paths. Symbol definitions and reader counts below
come from source searches. Counts include the declaration where it is inside the searched path.

| Class and retired sentinel | Decision | Mechanism | Reader proof | Plan | Outside use |
| --- | --- | --- | --- | --- | --- |
| K5, `≤~6 worker tasks` | Worker cap | `units/place.rs::place` | `rg -n '\.place\(' loom/src/orchestrator/core --glob '!**/*test*'` → 1, `place_pass.rs` | 4 | Outside shapes still use independence and disjoint territories. |
| K5, `Mix lanes under ONE ownership table` | Lane assignment | `units/place.rs::place` | Same reader, 1 | 4 | No unit lanes outside. The table still applies to manually briefed workers. |
| K5, `After each wave of workers returns` | Gate timing | `orchestrator/core/gate_autorun.rs::autorun_gates` | `rg -n 'autorun_gates\(' loom/src/orchestrator/core --glob '!**/*test*'` → 2, called by `host_jobs.rs` | 1 | No stage gate outside. Manual work still has acceptance in its brief. |
| K5, `While other units are being written, a finished unit may get a scoped review` | When a unit is reviewed | `orchestrator/core/unit_dispatch/review_pass.rs::queue_reviews` | `rg -n 'queue_reviews\(' loom/src/orchestrator/core --glob '!**/*test*'` → 2, called by `stage_pass.rs` after checks | 4 | No queue-timed unit reviews outside. The scope instruction stays for reviewers the session briefs. |
| K5, `in the same message as the first review round` (daemon-run clause in step 0 and probe reference) | When units are reviewed | `units/decide/reviews.rs::unscoped_review`, `orchestrator/core/unit_dispatch/review_pass.rs::queue_reviews` | `rg -n 'unscoped_review\(' loom/src/orchestrator/core --glob '!**/*test*'` → 1, `review_pass.rs` | 4 | First-round pairing stays without a queue. Scoped reviews can precede the last writer. The session still starts the prober alongside the queued unscoped review. |
| Duplicate, `In the first round, spawn the reviewers in the same message as the logic probe` | Probe pairing | Review loop step 0 and probe reference | Pairing remains in step 0 | 1, 4 | Apply step 0. |
| K5, `A worker proves its work with its` (queued unit check clause) | How a worker runs its checks | `orchestrator/core/unit_dispatch/check_jobs.rs::drive_checks` | `rg -n 'drive_checks\(' loom/src/orchestrator/core --glob '!**/*test*'` → 4, including `stage_pass.rs` | 2, 4 | A manually briefed worker in a stage still runs its own focused tests with `loom test`. A queued unit's check is driven by the daemon. |

### K2, K3 and K4

- K2, 0 members. The command scan checked 39 flags with 0 `flag:` lines. Its 6 `word:` lines
  were 4 prose matches and the compressed forms `loom memory note/decision` and
  `loom stage contracts show|restore`. Both verbs of each form resolve in the worktree binary.
- K3, 0 matches in the worker's named-symbol search. The cleanup-code path
  `loom/src/codex/limits.rs` gave 0 with `rg -nF`. The stage's acceptance commands own
  the history-derived path and environment-name counts (common.md rule 15).
- K4, 0 members. Extracting the fenced lists from `retired-phrases.md` gave 158 sentinels.
  `rg -n -Fi -f "$S/k4-sentinels.txt" skills/loom-orchestration` gave 0 lines.

## Kept

| Hint | Finding |
| --- | --- |
| `The gate runs itself.` | Explains what the daemon does and where the session reads the result. |
| `Loom bounds the loops` | A reported limit, including Plan 2's fourth counted review round per file. |
| `2-level hierarchy`, `2-level cap` | A shape for disjoint manually assigned territories and the lead's permitted level. |
| `Put a Claude-only wave` | Manual foreground wait in BLOCK_C, which moves intact. |
| `Exit 0` to `Exit 6`, `--stall-secs` and `one owned` wait | Manual worker watch stays. The prober's failure exit list also applies to a background probe waited on separately. |
| `1500 s deadline` | Runtime fact, moved to the daemon-run section. |
| `No lane is first or default`, `gpt-6-luna for mechanical work only` | Runtime facts and allocation pins in BLOCK_B. |
| `one rung up on its own provider` | Runtime fact and allocation pin. The manual Claude ladder stays for manually delegated work. |
| `Send all findings of a round to ONE fix worker`, dispute steps, `Review order (plan v2)` | Stage tail still acts on them. BLOCK_E describes when to read the gate's result. |
| `What loom stage complete checks, in order` | The eight checks describe completion; integration-verify corrected its lead-in. `rg -n -F -e criteria_kept -e kept-pass -e vouch skills/loom-orchestration` → 0, absent after Plan 1. |
| `Staff a stage from the units section` | `rg -nF 'Staff a stage from the units section' skills/loom-orchestration/SKILL.md` → 0, rewritten by Plan 4. |
| `--worker agy:<unit-id>` | `rg -nF -- '--worker agy:<unit-id>' skills/loom-orchestration` → 0 at the stage base, rewritten by Plan 4. The native signal still carries it. |

## Handoff: blocks

No proposed byte changes. The coordinator's pinned “Compile freely.” is a wording follow-up
if the main agent revises that block across pins.

## Pins this edit breaks

| Test file | Needle or ceiling | Action |
| --- | --- | --- |
| `tests_commit_timing.rs` | `commits happen ONLY as the final step of the stage` | Move the exact-once assertion to Rule 4. |
| `tests_commit_timing.rs` | `When to commit — at exit.`, `never mid-stage` and the filing exception | Assert the skill's final-step sentence and `Commit before filing a block or dispute when the stage cannot finish.`. Keep the prefix assertions. |
| `tests_guidance_manifest.rs` | `one commit per concern`, `_subagent-preamble.txt`, `Fable-tier work has no pinned agent type` | Move the homes to the orchestration skill. |
| `tests_size.rs`, `delegation_doctrine_contract_tests.rs` | `ORCHESTRATION_SKILL_MAX_BYTES`, `ORCHESTRATION_SKILL_CAP` | Pin 34,051 B. |
| `tests_commit_timing.rs`, `tests_guidance_manifest.rs`, native and deadline contracts | Template relocation needles | Move the skill-owned needles to their homes in the Received table. |

The probe timing contract in `tail_shape_doctrine_contract_tests.rs` checks
`in the same message as` in the skill and reference. Those needles stay. Its signal-only
`in the same message as the first review round` and the signal-only
`when the last writing worker returns` assertion in `v2_section_tests.rs` follow any
signal correction in the next section.

## Outside my files

- `commands/pressure.md`, `skills/loom-plan-writer/SKILL.md`,
  `skills/loom-plan-writer/references/parallelization.md` (three occurrences),
  `skills/loom-plan-writer/references/stage-sizing.md` and
  `loom/src/orchestrator/signals/format/helpers.rs` spell the old heading with `##`.
  Use `### Rule 6 — Subagents` inside “Outside a daemon-run stage”.
  The plan-writer skill also names `## Rule 7 — Model allocation`. Use `###` there.
- `v2_section_review.rs::append_review_gate` still asks a stage session to choose a
  review for a finished unit. Scope instructions still apply to re-reviews the session
  briefs. `LOGIC_PROBE_BULLET` couples the stage-wide probe to the first review round.
  Follow the queued unscoped review in a daemon-run stage and the first round in a
  stage without a queue.
- stale-knowledge: doc/loom/knowledge/patterns/doctrine-cross-surface.md#Doctrine Block Cross-Surface Pinning
  claims the template and skill ceilings are budgets with headroom. The stage sets them
  to measured bytes (loom/src/orchestrator/signals/tests_size.rs:64 after the ceiling handoff).
  Correction: The template and orchestration skill ceilings equal their measured sizes.

## End

| Duty | Skill B | Probe B | Total B |
| --- | ---: | ---: | ---: |
| Start | 32124 | 7459 | 39583 |
| Delete and reconcile probe timing | 31737 | 7187 | 38924 |
| Separate daemon and manual flows | 32258 | 7187 | 39445 |
| Receive template clauses | 33853 | 7187 | 41040 |
| Trim the reference | 33853 | 7118 | 40971 |
| Final, after review fixes | 34051 | 7118 | 41169 |
| integration-verify straggler sweep | 34079 | 7183 | 41262 |
| integration-verify review fixes | 34818 | 7183 | 42001 |

The deletion pass removed 659 B net, counting the replacement probe and scope prose. The
final reference lost 341 B. Received clauses total 1,607 B. The directory grew by 1,586 B,
within the 2,600 B allowance. With the template, the total went from 61,076 B to 54,548 B,
a decrease of 6,528 B.

```text
$ wc -c skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md
34051 skills/loom-orchestration/SKILL.md
 7118 skills/loom-orchestration/references/logic-probe.md
41169 total
$ web/node_modules/.bin/markdownlint-cli2 skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md doc/evidence/execution-rebuild/cleanup/orchestration-skill.md
Linting: 3 files
Summary: 0 issues in 0 files
$ rg -c -F -f "$S/retired.txt" skills/loom-orchestration
[no output]
$ rg -n -F -f "$S/retired.txt" skills CLAUDE.md.template AGENTS.md.template agents commands loom-hooks loom/src/orchestrator/signals README.md
[no output]
$ LOOM_SCAN_BIN=./loom/target/debug/loom loom_scan skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/logic-probe.md
39 flags checked, 0 flag lines, 6 word lines
$ rg -n -F '## Outside a daemon-run stage' skills/loom-orchestration/SKILL.md
93:## Outside a daemon-run stage
$ rg -n -F -e '### Rule 6 — Subagents' -e '### Rule 7 — Model allocation' skills/loom-orchestration/SKILL.md
97:### Rule 6 — Subagents
180:### Rule 7 — Model allocation
```

Manual help checks covered `subagents start --mechanical --check`, `subagents watch --stall-secs`,
`stage units amend --owns --creates --changes`, `request status --wait`, `stage commit -m`,
`stage block`, `map --outline --find-all --impact`, `test --timeout-secs` and both combined verb forms.

For each block, `rg -c -F -- "<first line>" skills/loom-orchestration/SKILL.md` returned 1.
Byte diffs of extracted blocks against the Rust constants or the starting file returned 0 lines.

| Block | Compared with | Bytes |
| --- | --- | ---: |
| BLOCK_B | `tests_doctrine_blocks.rs` | 6507 |
| BLOCK_C | `tests_doctrine_waiting.rs` | 2085 |
| BLOCK_E | `tests_doctrine_v2.rs` | 820 |
| Coordinator preamble | Stage-base fenced block | 1634 |
| Worker preamble | Stage-base fenced block | 261 |
| Daemon queue procedure | Stage-base procedure through fix requests | 3201 |

## Retired strings

```text
≤~6 worker tasks
Mix lanes under ONE ownership table
After each wave of workers returns
While other units are being written, a finished unit may get a scoped review
In the first round, spawn the reviewers in the same message as the logic probe
A worker proves its work with its
```
