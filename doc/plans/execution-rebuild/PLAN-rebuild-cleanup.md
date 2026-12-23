# Plan: Rebuild Cleanup

Implements: none

## Overview

Fifth and last plan of the execution rebuild (`doc/plans/execution-rebuild/index.md`, section "5. Cleanup"). Plans 1 to 4 add a gate that executes what failed, a daemon that runs the tail, compiled plans and daemon-decided spawning. Each leaves text written for a model that scheduled, waited and routed by itself. This plan deletes it, deletes the code those plans left unread, and takes out of the user-level template what tells a session how to orchestrate a stage or curate knowledge. No byte bound is set for the template (operator's decision of 2026-12-20): every rule a session obeys keeps its wording, and the file's size is whatever that content needs. Measured at a70818d95 the edit leaves 13,372 B of 21,493 B; the template is loaded whole by every session and every subagent, so each carries about 2,000 tokens less. Orchestration doctrine stays in the orchestration skill and the stage signal, where a session that spawns loads it. Sessions outside loom plans load the same reduced template. The plan adds no execution behaviour and no check.

Doctrine is not deleted from a list frozen when the plan was written. Each class of orphan has a rule that lists its members on the tree the stage runs on, and a proof that none remains (`doc/plans/briefs/rebuild-cleanup/common.md`, section "Orphan classes"). A class a command decides is proved by that command, from git and the tree alone, in `integration-verify` or `knowledge-distill`. A class that needs a judgement is derived by the worker that owns the files, recorded with its proof under `doc/evidence/execution-rebuild/cleanup/`, and derived again over the whole tree by one subagent of `integration-verify`. Code is the exception: stage `cleanup-code` deletes the items the revision of 2026-12-23 proved unread, named in common.md, section "Stage `cleanup-code`".

Depth 2, width 1: `cleanup-code`, then `cleanup-doctrine`, then `integration-verify` and `knowledge-distill`. `loom run -p 1` runs it.

The plan was written on 2026-12-20 at commit 3d7d3271f, before plans 1 to 4 ran, and revised on 2026-12-23 at a70818d95, after all four had merged. A statement about the repository that names a70818d95 was read there; any other was read at 3d7d3271f, or is written as a condition. At a70818d95 the six edits of the template apply as written.

## Goals

- `CLAUDE.md.template` is smaller than before the plan, under no byte bound set in advance. It states the hard stops a worker can break first and again last, carries no sentence that tells a session how to schedule, wait or route in a stage or how to curate knowledge, and keeps every other rule word for word. Every rule number another surface cites still resolves in it.
- Every sentence that left the template has a home that carries it: the orchestration skill, the plan-writer skill, the stage signal, the subagent preamble or `commands/distill.md`. Nothing is dropped.
- No doctrine surface names a command, flag, path or environment name the program removed, and no surface keeps a sentence a doctrine stage of plans 1 to 4 retired.
- The orchestration skill tells a daemon-run stage session nothing the daemon decides, and keeps what a session outside a loom plan needs to delegate by itself.
- `CLAUDE.md.template` is smaller than before the plan, and so are `CLAUDE.md.template` and `skills/loom-orchestration/` together. No surface a worker loads grew: `AGENTS.md.template`, the subagent preamble, the agent bodies. The hook scripts together are no larger, and smaller by each hook or arm proved dead.
- Doctrine text this plan writes holds for a project in any language: an example of a command is given for at least three ecosystems wherever one is given. Two lines the template keeps name what only some projects have; they are put to the operator as questions and left as they are.
- The code the earlier plans left unread is gone with its tests and re-exports: the behaviour map of a review round, the Rust writer of the hook journal, the queued line of the worker watch, the deadline constant of the codex module, one method of the lane set and the job phase `queued` of the web schema. The contracts of `cleanup-code` prove it, and no reader for an older record shape is added.
- The plan deletes the mechanisms it replaces: the orchestration and curation sections of the user-level template (Rules 4 to 7, discipline E, the last sentence of discipline F, the curation mechanics of Rule 12, the dispute mechanics of Rule 13), which one pointer section and their homes replace; the contract `core-carries-no-orchestration-doctrine` proves them gone, and the listing rules of the orphan classes prove nothing the program orphaned remains. It reports lines added and deleted outside tests, per stage, and no size bar binds it (operator's decision of 2026-12-20). Estimated at a70818d95: about 50 lines added against about 215 deleted; `integration-verify` measures the real numbers. Per stage: `cleanup-code` about 10 added against about 150 deleted (measured in a trial on 2026-12-23: 94 lines of items, the rest their doc comments, imports and literals in inline test modules), and in tests about 55 added beside a contract file of about 160 lines, against about 290 deleted; `cleanup-doctrine` about 40 added (11 of them in the template, the rest the sentences its homes receive) against about 65 deleted, before any member of classes K1 to K5 is counted; `integration-verify` adds none and deletes what its sweep proves dead, at most 200 lines (decision C4); `knowledge-distill` changes knowledge pages only. The evidence files under `doc/evidence/execution-rebuild/cleanup/` add about 300 lines of record beside that.

## Before this plan runs

State on 2026-12-23. "Done" names the commit the step was checked at.

1. Done at a70818d95: `PLAN-agy-support` and plans 1 to 4 of the program (`PLAN-tail-and-shape`, `PLAN-verification-core`, `PLAN-compiled-plans`, `PLAN-native-units-and-admission`) have merged, and the operator has installed the result. A stage session and the gate run the installed loom, hooks and skills.
2. Done: the units stand in the YAML as plain keys, with no marker in front of a line.
3. Done at a70818d95: `loom plan verify --strict doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md` with the installed binary reports no error and no warning. Run it again after every later edit.
4. Done at a70818d95: every top-level file of the signal directory that a unit must own is in one unit's `owns`. The one file no unit named, `loom/src/orchestrator/signals/units_section_tests.rs`, is with `signal-text`, and two test files plan 4 deleted left `pins`.
5. Done at a70818d95: the anchors, quotes and figures of the briefs were checked against the tree and corrected. The retired phrases of plans 1 to 4 are copied into doc/plans/briefs/rebuild-cleanup/retired-phrases.md, because the finished plan files are ignored by git and absent from a stage worktree.
6. Done at a70818d95: the candidates of `doc/evidence/execution-rebuild/cleanup/plan4-orphans.md` and of common.md were decided. The proved items count 94 lines in 12 non-test files, with no hook script and no record kind; the file count passes the bound of six, so stage `cleanup-code` deletes them. The rest is the straggler sweep's.
7. Done: the plan and its briefs, `doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md` and `doc/plans/briefs/rebuild-cleanup/`, are committed. `loom run` refuses a plan that is not committed.
8. A pressure round ran on 2026-12-23, and its findings are in this text and the briefs. The dry run (`loom plan verify --strict --dry-run`) was left out by the operator's decision of that day.
9. After the plan merges, the operator installs the changed binary, template, skills, agents and hooks while no plan runs in any project: the new binary refuses a review round an older one recorded (common.md, section "Stage `cleanup-code`"). The installed template is every session's instruction file from then on.

## Decisions

The settled decisions of every stage are in `doc/plans/briefs/rebuild-cleanup/common.md`. Every brief starts from it.

YAML is authoritative where the prose and the YAML differ.

Departures from the shape the program's section proposed, each forced by the tree and each listed in common.md, section "Added by the authors", for the operator to strike:

- **No inventory stage.** A version 2 standard stage needs a contract proved red, and an inventory writes no behaviour; a knowledge stage commits knowledge files only; an acceptance command may not read a path under the plans directory. The members are derived inside the stage that deletes them, by the rule of their class.
- **One doctrine stage.** The tests that pin doctrine read several surfaces at once: one file holds the byte ceilings of the template and of the orchestration skill, another reads the template, the skill and the signal prefixes. Two stages side by side cannot own one test file.
- **A stage for code.** Decision C4 lets the fix worker of `integration-verify` delete at most 200 lines in at most six non-test files. The code proved unread at a70818d95 sits in 12, so `cleanup-code` deletes it behind three contracts that are red at its base. It runs before `cleanup-doctrine`, whose unit `pins` edits one test file the first stage also edits, and whose byte measurements and test build are taken on the tree the deletion leaves.
- **No checks stage.** No class of recorded mistake passes the operator's rule D5.5. The program's acceptance line on added checks therefore binds nothing here.
- **The size checks** set no number in advance: the template is smaller than before the plan, and so is what a move between the template and the skill cannot inflate, their sum. Both are read from git, so no worker writes the figure its own work is measured against.
- **Nothing is dropped from the template.** A sentence stays word for word or moves to a home; "Notes for the operator" lists what moves and where.

## Notes for the operator

No byte bound is set for the template (operator's decision of 2026-12-20: no limit is imposed arbitrarily). Its size is whatever its content needs: measured at a70818d95, 13,372 B after the six edits of the template brief (`doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/template.md`) against 21,493 B before. The tests pin the measured size; acceptance requires that the file is smaller than before the plan and names no figure.

**What moves, and where.** Only what tells a session how to orchestrate a stage or how to curate knowledge.

| Leaves the template | Home |
| --- | --- |
| Rule 4: the end sequence, when to commit, the host-job states, the commit-message convention | the stage signal's exit block and the orchestration skill, Rule 4 |
| Rule 5: what a subagent may run | the subagent preamble, which reaches every typed subagent, and the orchestration skill |
| Rules 6 and 7: subagents, the agent table, tiers, lanes, the delegation test | the orchestration skill; the plan-writer skill for which native model takes which unit, a choice of the plan's author |
| Discipline E: the cheapest capable agent | the orchestration skill, Rule 7 |
| Discipline F, last sentence: the same mistake made twice goes one tier up | the orchestration skill, Rule 7, under "Outside a daemon-run stage"; in a stage the daemon escalates a failed unit |
| Rule 12: the tier paragraph, "Current truth only", the write steps, the knowledge-distill row, the receipts sentence | `commands/distill.md` |
| Rule 13: disputing and blocking in a stage | the stage signal's exit block and the orchestration skill, which receives the block sentence because the signal of a `knowledge` stage has no exit block |

In their place the template carries one section, `### 4-7.`, of two paragraphs: where rules 4 to 7 live, when to load the orchestration skill, who spawns (only a session's main agent, in a loom stage the stage's, or a lead engineer it spawned; a worker agent never spawns one), the two git prohibitions a worker can break, and rule 7's first line on checking skills and agents first, which stays word for word. Rule 12 keeps what to record, the personal-data rule and the stale-knowledge rule with the two rows a session outside a knowledge stage acts on. Rule 13 keeps the rule, its examples and its stop words.

**What stays, word for word.** The preface, the six numbered hard stops, KNOWLEDGE-FIRST, disciplines A to D, discipline F up to its last sentence, rules 1, 2, 3, 3b, 8, 9, 9b, 10, 11, 14, 15, 16, 17, 18 and 19 with its table, and the closing banner.

**What is added.** A paragraph after the six hard stops that names four more a worker breaks as easily (native tools, attribution, silent failure, size limits) with the two git prohibitions, and a closing block that restates the stops: the program's decision that they stand first and again last.

**What is dropped because something else holds it.** Nothing. Every sentence of the template is in the reduced file or in the home the table names; the template brief lists rules 4 to 7 sentence by sentence.

**Kept against the program's delete list.** The program's decision D5.3 still lists two deletions this plan does not make: Rule 19's table beyond a pointer, and KNOWLEDGE-FIRST beyond the lookup commands. Both stay whole. No worker loads the technical-writing skill, where the table would go, and a pointer loses the six kinds the table names. KNOWLEDGE-FIRST is held equal to the stage signal's constant by a test; its first two paragraphs (498 B) are also carried by the hook `knowledge-orient.sh`, the stage signal and the subagent preamble. Striking this paragraph moves the table (1,042 B) to the technical-writing skill and removes those two paragraphs, with the test replaced.

**Questions.** Two lines stay as they are and name what only some projects have, on a surface every project loads. Each may stay, move to a project-level file, or be reworded; an answer is an edit of the template brief.

1. Rule 8: "Package managers: `uv`, `bun`/`bunx` — never `npm`, `pip`."
2. Rule 1 and hard stop 1 name `doc/plans/` as the only location of a plan file, and a project may configure another docs root.

**Plans not yet run.** `PLAN-autonomous-recovery` and `PLAN-live-test-lane` add sentences to rule 13 and to the orchestration doctrine of the template. When they are grounded again, a sentence on disputing or blocking in a stage goes to the orchestration skill and the signal's exit block.

**Planned edits of frozen tests.** The contract tests of the earlier plans are ordinary tests once those plans have merged. The unit `pins` makes every edit below, and each edit of an assertion raises a test-integrity event the stage disputes as expected.

| Test | Asserts | After this plan | Owner |
| --- | --- | --- | --- |
| Plan 1, `tail_shape_doctrine_contract_tests.rs`, contract `delegation-surfaces-state-one-worker-per-piece` | `one worker per independent piece`, case-insensitive | asserted on the orchestration skill only | `pins` |
| Same file, contract `floor-lanes-name-luna-and-helium-with-a-stated-reason` | `gpt-6-luna for mechanical work only`; `when the lower tiers fail or on explicit request` | the first asserted on the orchestration skill; the second stood on the template alone and its clause lives on the plan-writer skill, where the test asserts `when the lower tiers fail the piece, or when the user or the plan asks` | `pins` |
| Same file, contract `dispute-doctrine-waits-once-for-filing-and-verdict` | `reports a refused filing with the command to rerun` | asserted on the orchestration skill and the signal prefixes only | `pins` |
| Same file, contract `plan-writer-states-shape-and-worker-rules` | `A skeleton stage of a plan is the one exception`, in rule 2 | unchanged: rule 2 stays whole under its heading | `pins` |
| Same file, contracts `gate-doctrine-agrees-on-every-surface` and the retired lists of the others | phrases that must be absent | unchanged: the template carries none | `pins` |
| `tests_commit_timing.rs` | "commits happen ONLY as the final step of the stage", exactly once; the end-sequence commands | asserted on the orchestration skill and the signal prefixes | `pins` |
| `loom/src/codex/limits_contract_tests.rs` | the native worker row of the agent table with the deadline | asserted on the orchestration skill; stage `cleanup-code` first removes the test's use of a deleted constant | `pins` |
| `allocation_contract_tests.rs`, `delegation_doctrine_contract_tests.rs`, `agy_doctrine_contract_tests.rs` | the lead's row, "share a design decision", "never sweeps the codebase itself", the agy model names, `loom subagents start --unit-id`; the advisor's line "- Spawn only `Explore`" | asserted on the orchestration skill and the other surfaces they already read; the names of the agy neon and carbon models on the plan-writer skill; the advisor assertion becomes one that the body sends an exploration need to its caller, because the sentence that lets the advisor spawn is a class K5 member | `pins` |
| `tests_guidance_manifest.rs` | 40 frozen lines, 21 of them `### <n>.` headings | the headings of rules 4, 5, 6 and 7 and the lines inside those rules name their home in `RELOCATIONS`; the heading `### 4-7.` is new; the counts follow; every other frozen line stays | `pins` |
| `tests_doctrine_prefixes.rs` | the template's KNOWLEDGE-FIRST equals the signal's constant | unchanged: the section stays byte for byte | `pins` |
| Plan 1, same file, contract `floor-lanes-name-luna-and-helium-with-a-stated-reason`, the halves that read other surfaces | in the plan-writer skill `codex luna`, `agy helium`, `(why: <reason>)`; in the plan-writer skill, the orchestration skill and `references/codex-implementers.md` `luna, terra, sol, astra` and `one rung up` | a needle whose sentence a unit deletes as class K5 (the Tier-cell text once plan 3 has units; the ladder a session applied once plan 4 applies it) leaves the test with the sentence and joins the retired strings; a needle whose sentence stays is asserted where it now is | `pins` |
| Plan 1, same file, contracts `plan-writer-states-shape-and-worker-rules` and `acceptance-doctrine-scopes-standard-stages-and-gives-three-ecosystems`, the halves that read the plan-writer skill and `references/verification-rules.md` | the shape rule, the worker rule, `skeleton stage`, `dependency_why`, the scoped-acceptance sentences, commands in three ecosystems | stay: plan-author guidance is no member; the rule of the row above where a unit deleted one | `pins` |
| Plan 4, `native_units_doctrine_contract_tests.rs` | "spawn what the queue names, as named", "loom subagents watch --queue", "loom subagents start --unit-id <id> --brief <path>", "the daemon starts each native unit", "1500 s deadline", "one rung up", "gpt-6-luna for mechanical work only" required on the template; `--model <tier>` absent | the seven are asserted on the orchestration skill only, two of them in its wording: "it starts each on the lane its unit names" and "loom subagents start --unit-id <id> --brief <absolute path>"; the template leaves the contract on the queue sentence; the absence stays | `pins` |
| Plan 3, `compiled_plans_doctrine_contract_tests.rs` | no template needle; needles on skill and signal surfaces | a needle whose sentence a unit of this stage deleted or moved follows it | `pins` |
| Plan 2, `verification_core_doctrine_contract_tests.rs`, contract `worker-test-runs-use-loom-test-on-every-surface` | `loom test -- <command>` required on the template, in rule 5; `test their code and module` absent | the template leaves the contract's list of surfaces for the needle, because rule 5 reaches a subagent through the preamble; the preamble, the stable prefix, the native prompt, `AGENTS.md.template`, the orchestration skill, the README and the testing skill stay asserted; the absence stays on the template | `pins` |
| Same file, the other six contracts | the preamble block at most 765 B; on the orchestration skill `due for review`, `every changed file is covered by`, `exclusive: true`, `ceilings.check_commands` and the sentences on setup per criterion, on integration-verify checks one at a time and on the uncounted slot wait; on the signal's Review Gate section `due for review` | unchanged: the units keep those sentences, which say how the gate behaves and how a fix is reviewed; a needle whose sentence a unit moved follows it | `pins` |

## Execution Diagram

```mermaid
graph LR
    CC[cleanup-code] --> CD[cleanup-doctrine]
    CD --> IV[integration-verify]
    IV --> KD[knowledge-distill]
```

`cleanup-code`, then `cleanup-doctrine`, then `integration-verify`, then `knowledge-distill`.

## Environment inventory

| Need | Stages | State |
| --- | --- | --- |
| crates.io for `cargo` builds | `cleanup-code`, `cleanup-doctrine`, `integration-verify` | allowed (`sandbox.network.allowed_domains`) |
| The installed packages under web/ for `markdownlint-cli2`, `vitest`, `tsc`, `oxlint`, `oxfmt` and the bundle build | `cleanup-code`, `cleanup-doctrine`, `integration-verify` when its fix worker changes web source, `knowledge-distill` | provisioned (`loom.provision`, `bun install --frozen-lockfile --ignore-scripts`) |
| A rebuilt `web/dist`, which carries a hash of the web source that `loom/tests/web_bundle_fresh.rs` checks | `cleanup-code` | the unit `web-queued-phase` runs the build after its edits and owns `web/dist`; it needs no network. A build into a scratch directory reproduced the committed bundle byte for byte at a70818d95 |
| The repository's commit hooks (`cargo fmt`, the maintainability limits) | every stage | each stage's acceptance runs them |
| Read-only git history in the gate (`git log`, `git diff`, `git grep`, `git ls-tree`, `git cat-file`) | every stage | a command confined to a linked worktree reads the repository's git metadata read-only (`loom/src/verify/criteria/confine_git.rs` at 3d7d3271f); the commands were run under `sh` at that commit. Two limits: a criterion that names git is never served from the pass cache, so each such criterion executes on every gate job that selects it; and a provisioning command gets no git metadata, so no `loom.provision` entry of this plan runs git |
| Unix sockets, credentials, host daemons | none | not needed |

## Stages

### Stage: cleanup-code (the code plans 1 to 4 left unread)

Purpose. Delete the items listed in common.md, section "Stage `cleanup-code`": each was proved unread at a70818d95, with every test, re-export, struct literal and web consumer that must change with it. What was found read or undecided is untouched, the "## Model Budget" section of the stage signal included.

Why a stage of its own. The items sit in 12 non-test files, and decision C4 stops the fix worker of `integration-verify` at six. `cleanup-doctrine` waits for it, so both can own `loom/src/codex/limits_contract_tests.rs`: the unit `small-items` removes that test's use of a deleted constant, and the unit `pins` moves its assertion on the template afterwards. No other path is owned in both stages.

Units. Four, with disjoint owned paths, all on floor lanes and all beside each other; each brief settles every decision.

- `review-behaviour`, haiku: the behaviour digest, the two record fields and the literal lines of 33 more files. About 20 minutes.
- `hook-events`, codex luna: the Rust writer of the hook event journal and what only tests used beside it. About 12 minutes.
- `small-items`, codex luna: the queued line of the worker watch, the deadline constant of the codex module, one method of the lane set. Three deletions of at most ten lines each share one unit, because each is smaller than its own compile check and they share one crate. About 12 minutes.
- `web-queued-phase`, agy helium: the job phase `queued` of the web schema and its branch. About 10 minutes.

The three Rust units compile one crate, so a unit can meet a neighbour's half-made edit. Each brief says what to do then, and the build after the units is the proof.

Web bundle. `web/dist` is committed and carries a hash of the web source; `loom/tests/web_bundle_fresh.rs` fails when the two differ. That test compares the hash only, so a new stamp over an old bundle passes it. The unit `web-queued-phase`, the one unit that changes web source, owns `web/dist` and runs `bun run build` in `web/` after its edits: the daemon may start the gate and writes the brief of the final review before the stage's main agent acts, so a bundle built later is tested stale and reviewed by nobody. Its check, the stage's acceptance and `integration-verify` build once more into a scratch directory and compare every file with `web/dist`. A fix that changes `web/src` builds again as its last step.

Contract risk walk (references/v2-contracts.md Section 2). The stage deletes code and adds no behaviour.

| Risk area | Applies | Covered by |
| --- | --- | --- |
| 1 Untrusted input | No: the web schema accepts one word less | none needed |
| 2 Filesystem paths and symlinks | No new path is opened. The append that refused a symlink goes with its writer; the shared append keeps its own tests | `fs::append_contract_tests` |
| 3 Process I/O volume and scale | No: no process is spawned | none needed |
| 4 Configuration propagation | No setting changes | none needed |
| 5 Lifecycle and concurrency | No: the deleted writer had no caller | none needed |
| 6 Reachability from the entry point | Yes, reversed: an uncalled `pub` item in a library draws no compiler warning | contract unread-items-are-gone-from-the-source |
| 7 External data correctness | Yes: the web schema must accept every phase the daemon writes | contract web-job-phases-are-the-phases-the-daemon-writes |
| 8 Check-then-use and rule scope | Yes: a review round and a fingerprint each lose one map and must keep the one the gate reads | contract review-records-carry-no-behaviour-map |

Module lines. The contract file `loom/tests/unread_code_contracts.rs` is a test target of its own, which Cargo finds without a `mod` line or a `[[test]]` entry. It names no deleted item in code: it reads source text and serialised records, so it builds at the base and fails there by assertion.

Acceptance. Module filters and test targets for the files the units own, the web tests, type check, lint and format, and the package-wide build, lint, format, maintainability and rustdoc checks for the reasons given under `cleanup-doctrine`. The full suite runs in `integration-verify` only.

Estimated critical path: about 60 minutes. The slowest unit about 20, the bundle and the build about 8, one review round with its fixes about 20, the gate and completion about 12.

### Stage: cleanup-doctrine (the template, and the doctrine the daemon made unread)

Purpose. Take the orchestration and curation mechanics out of `CLAUDE.md.template` (decisions T1 to T4 of common.md), give every sentence that left it a home, delete from every doctrine surface the members of classes K1 to K5 (commands, flags and names the program removed; phrases the earlier doctrine stages retired; sentences that tell a stage session to take a decision the daemon takes), and move every test needle to where its sentence now lives (T6). It sets the byte ceilings to the measured sizes and writes the list of retired strings.

Why one stage. It waits for `cleanup-code`, which leaves the test file and the tree it measures. It cannot be cut into stages side by side: the pin tests read several surfaces at once (common.md, section "Added by the authors"), and a literal block shared across surfaces changes on every surface in one stage.

Units. Their owned paths are disjoint and stand in the YAML. No unit is estimated above about 20 minutes, because a native unit is stopped at 1500 s; the stage holds six.

- `template`: the six edits of its brief (13,372 B of 21,493 B when made at a70818d95) and for each home the list of what it must receive. About 20 minutes.
- `orchestration-skill`: receives what left the template (the template brief lists it, so this unit starts beside `template`), puts what a session outside a loom plan needs under one heading, deletes class K5. About 20 minutes.
- `surfaces`: sweeps the plan-writer skill, three other skills, the agent bodies, the slash commands and the README for classes K1 to K5; receives the knowledge curation steps in the distill command. About 20 minutes.
- `signal-text`: sweeps the signal text for classes K1 to K5 and deletes the code that only served a deleted sentence, with its tests. About 20 minutes.
- `ceilings`, after those four: the size constants set to the measured sizes. About 10 minutes.
- `pins`, after `ceilings`: every test needle moved to where its sentence now lives, the frozen-line manifest, the retired-phrase ledger and the retired list. About 20 minutes.

`ceilings` is on the floor lane `agy helium`; `template` is on `agy neon` and the other four on `codex sol` (`surfaces` too: it is the widest sweep, and neon units of plan 4 ran up to 1,418 s of the 1500 s a unit has); the lane fixes the effort. The five above the floor are there for the reason each unit states: each decides, per sentence or per test needle, what the tree at the stage base requires, and no brief can list those sentences today.

Contract risk walk (references/v2-contracts.md Section 2). The stage edits text and test constants; it spawns no process, parses no untrusted input and opens no path at run time.

| Risk area | Applies | Covered by |
| --- | --- | --- |
| 1 Untrusted input | No: no value from a user or a file is parsed | none needed |
| 2 Filesystem paths and symlinks | No: the tests read files compiled in with include_str! | none needed |
| 3 Process I/O volume and scale | No: no process is spawned | none needed |
| 4 Configuration propagation | Yes: the byte ceilings must hold the measured sizes, with no slack left from the old ones | contract ceilings-follow-the-reduced-template reads the four constants and compares each with the measured size |
| 5 Lifecycle and concurrency | No: stateless text | none needed |
| 6 Reachability from the entry point | Yes: the template reaches a session through the install, and what left it must reach a session through its home | contract orchestration-skill-holds-what-left-the-core; the existing install tests under `loom/src/assets/`, which the gate runs; five wiring entries name the receiving surfaces |
| 7 External data correctness | Yes: commands and flags the surfaces name belong to the merged CLI | `tests_doctrine_commands.rs` resolves every command path; flags are checked by the workers against the help text of the worktree's build (class K2) |
| 8 Check-then-use and rule scope | Yes: a hard stop is stated in two blocks; a rule number is cited by hooks, guards and skills | contracts hard-stops-open-and-close-the-core, every-rule-stays-whole-and-numbered and core-carries-no-orchestration-doctrine |

The contracts read files and constants only: none calls a function with an early return, so no scenario has a precondition beyond the files existing. The first contract holds each byte ceiling within 64 B above the measured size of its file, so a later small edit of the template or the skill does not turn a test of this plan red. No contract holds a byte figure for the template, because a test that keeps the file below a number is a limit and the operator set none: that the file is smaller than before the plan is proved once, by acceptance from git, in this stage and in `integration-verify`.

Acceptance. The stage lists the tests of the modules it touches, by module filter and by test target; the full suite runs in `integration-verify` only. Five entries cover the whole `loom` package, each for a stated reason. `cargo fmt --check`, the `maintainability` test target and the rustdoc build are what the repository's pre-commit hook runs (`loom/.githooks/pre-commit`; rustdoc when a doc comment changed), and `loom stage commit` runs that hook: a stage that fails one cannot commit. `cargo build --all-targets` and `cargo clippy --all-targets` are scoped to the stage's package, which for this repository is its one Rust crate; a deletion in a text constant breaks a test of another module at compile time, and the lint denies the unused import a deleted assertion leaves.

Estimated critical path: about 100 minutes, above the 90-minute target. The chain that sets it is the slowest text unit (`surfaces` or `signal-text`, about 20 minutes), then `ceilings` (about 10), then `pins` (about 20): 50 minutes of work in sequence, then the logic probe and one review round about 20, the handover fix and one fix round with the ceilings set again about 15, the gate and completion about 15. `ceilings` and `pins` cannot start earlier: they measure and follow what the four text units wrote. The stage cannot be cut into two stages side by side, because one test file would then have two owners: `loom/src/orchestrator/signals/tests_size.rs` and `delegation_doctrine_contract_tests.rs` each hold the byte ceiling of the template and of the orchestration skill; `tests_commit_timing.rs` asserts on the template, the skill and the four signal prefixes; `allocation_contract_tests.rs` and `agy_doctrine_contract_tests.rs` assert on the template, the skills, an agent body and the README. Cutting it into two stages in sequence (text, then pins) would add a second contract session, review and gate to the same chain.

Reviews and fixes. The daemon queues one scoped review per unit and one unscoped review over the whole change, and its guard refuses a reviewer it did not queue until the queue has drained. The fourth counted round over one file that leaves a finding open parks the stage, so the two review subjects (doctrine against code, every language) go into each queued review and no extra reviewer is spawned. The daemon refuses the id of a unit that passed: a member handed over between units, a review finding and a ceiling that moved again each go through one fix request under a new id. The handover fix is filed while the scoped review of `pins` runs: every writer has passed by then, and the daemon holds the unscoped review back until the fix has passed too. Once the unscoped review is offered it holds a Claude place, so a session that waited for a fix first could wait for ever under a ceiling of one Claude worker: from then on the review runs on the still tree, and what is left goes with its findings into one fix after the queue has drained, with a re-review the session spawns itself. A fix sets the four size constants last.

Install. The changed assets take effect for later runs only after the operator installs them once this plan has merged. The session of this stage reads the installed template, which is the one this stage replaces; the stage installs nothing.

### integration-verify

**Stage type: bookend.** It runs on the merged tree. Its acceptance is the repository's full gate (every Rust test target, the doc tests, the lint with warnings as errors, the formatter, the documentation build, the web tests and type check) and the proofs of common.md, section "Orphan classes", none of which reads a file a worker of this plan wrote, apart from the retired list:

- no doctrine surface, hook or web source names a path the program deleted (from git);
- no doctrine surface or web source names an environment name the program removed (from git); a name counts as live only where code outside tests, signal text and comment lines uses it;
- the doctrine surfaces of these three proofs include the four other trees the binary embeds: `codex/`, `agy/`, `command-skills/` and `plan-plugin/`;
- the template is smaller than before the plan, and so are the template and the orchestration skill directory together; `AGENTS.md.template`, the preamble and each agent body are no larger; the hook scripts together are no larger (all from git);
- `web/dist` equals a fresh build of the web source, and every markdown file the plan changed passes the linter the pre-push hook runs;
- every file under `loom-hooks/` is embedded and every embedded hook file exists;
- the retired list of `cleanup-doctrine` matches nothing on any doctrine surface, in loom's source, its hooks, its tests outside fixtures, or the web source; in `cleanup-doctrine` a command proves that every string of the four "Retired strings" blocks is in that list or among the strings `pins.md` dropped with a reason;
- the three contracts of `cleanup-code`, the five of `cleanup-doctrine` and the doctrine contracts of plans 1 to 4 pass in the full suite.

One `Explore` subagent runs every listing rule of the orphan classes again over the whole tree, with no file set, before the review. A member it finds is a straggler outside every unit's files, or a code candidate `cleanup-code` left as read that has lost its reader since; the stage's fix worker deletes it by decisions C1 to C4, with every sentence and test that named it. When the sweep proves no hook and no hook arm dead, the stage records that with the output of the rule. The stage measures the plan's lines added and deleted outside tests, records both numbers with `loom memory` and states them in its final message; the figure is a report and no bar.

Two reviewers run in parallel, because each unscoped round counts toward the cap of four: doctrine against code (every command, flag, rule number and path a surface names exists in the merged tree; every sentence that left the template is in its home; the hard stops stand in both blocks); and every language with the deletions (each rule and example this plan wrote holds for a project in another language, with three ecosystems wherever a command is shown; each string of a "Retired strings" block is in the retired list or has a reason; each deleted item is gone from every site, and nothing a session outside a loom plan needs went with it).

### knowledge-distill

**Stage type: bookend.** It curates the stage memories into `doc/loom/knowledge/`, applying every `stale-knowledge:` memory first. Pages this plan makes stale, read at 8f5690c0c: `patterns/doctrine-cross-surface.md` (its sentence that the template and skill ceilings are budgets with headroom, since this plan sets each to the measured size, and the rows of its block table for a block this plan moved or rewrote; the page states no byte figure for those two ceilings and sends the reader to the constants), `conventions/guidance-channels-and-plugin-scope.md` (what the template carries and what reaches a subagent), `concerns/agent-rule-bending-hardening.md` (the hard-stop table), `architecture/verification-v2-gates.md`, section "Review Gate: Rounds and Coverage" (it says a change to comments or blank lines needs no new review when the `behaviour` maps agree; the gate compares the digest of each file and exempts unprotected markdown only), every page that names the template's rule 4, 5, 6, 7, 12 or 13 as the home of a text that moved (read at a70818d95: `patterns/subagent-hierarchy.md`, `architecture/hook-system.md`, `architecture/knowledge-hierarchy.md`, `concerns/code-quality-and-hook-debt.md`, `concerns/stage-throughput-followups.md`; `patterns/doctrine-cross-surface.md` too), and `entry-points/hooks.md` (the registration counts) only when `integration-verify` deleted a hook. It records the table of common.md, section "Recorded mistakes as checks", under concerns, and what the program leaves open. Its acceptance also proves, from git, that no knowledge page outside the mistakes files names a path the program deleted, that none carries a retired string, and that each page the plan changed passes the markdown linter.

## Not in this plan

| Left out | Why |
| --- | --- |
| New execution behaviour, new hooks, new dispute kinds | the plan deletes |
| A check for a recorded mistake | no class passes rule D5.5: a deleted path still named was measured over 177 deleted paths and found only in plan files and knowledge pages, which existing checks cover; a size limit and a registry are project-declared; the platform-gated helper is one language; a weak test has no rule over text. The full table is in common.md |
| A project rule-file format, project-declared checks | operator decision |
| Removal of the spawn guard, the lifecycle hooks, the watch lease or the lead engineer's agent body | they are the admission check, the record, and surfaces plan 4 still uses |
| Changes to review dimensions | plan 2 owns review |
| A reader for old records, such as a review round that still carries the behaviour map | no compatibility code |

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read:
        ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains:
        [
          "crates.io",
          "index.crates.io",
          "static.crates.io",
          "registry.npmjs.org",
        ]
      allow_local_binding: false
      allow_unix_sockets: []
  stages:
    - id: cleanup-code
      name: "Unread code deletion"
      summary: "Deletes the code the earlier plans of the program left without a reader, with its tests, re-exports and record fields, and rebuilds the web bundle after one unused job phase leaves the schema."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript"]
      implementers: ["codex", "agy", "claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: []
      description: |
        Code stage of doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md (IN_PROGRESS- once running): decisions C1 to C4 and class K8. Read doc/plans/briefs/rebuild-cleanup/common.md first: the rules for every stage and the section "Stage cleanup-code", which lists the items this stage deletes and what stays beside each.
        Use parallel subagents and skills to maximize performance.
        SCOPE: exactly the items of that list, each proved unread at a70818d95, with every test, re-export, struct literal and web consumer that changes with it. Nothing else is deleted: the "## Model Budget" section and every candidate common.md lists as read stay. No doctrine surface, README line or knowledge page changes here.
        PATHS: working_dir is the repository root; every path is repo-relative and every cargo command takes --manifest-path loom/Cargo.toml. Edits are anchored by symbol; the line numbers in the briefs were read at a70818d95.
        PUBLIC SURFACE: doc/plans/briefs/rebuild-cleanup/cleanup-code/contract-surface.md. The contract session reads it before writing a test. The three contracts live in one new file, loom/tests/unread_code_contracts.rs, which Cargo finds as its own test target: no mod line, no Cargo.toml entry. It calls loom::verify::review::fingerprint::fingerprint_from, and parses loom::verify::review::store::ReviewRound and loom::native_worker::model::Phase; it names no deleted item in code and builds each searched name with concat!. Rustfmt it, functions under 50 lines.
        UNITS: four, with disjoint owned paths, each with its brief doc/plans/briefs/rebuild-cleanup/cleanup-code/<unit-id>.md: review-behaviour, hook-events, small-items and web-queued-phase. None waits for another. The daemon starts the native units and names the Claude unit in the queue. The three Rust units compile one crate, so a unit's check can fail on a neighbour's half-made edit: read the failing file before you act on an exit 8. A path both this stage and cleanup-doctrine own is loom/src/codex/limits_contract_tests.rs; the dependency orders them, and this stage removes only the use of the deleted constant.
        WEB BUNDLE: web-queued-phase owns web/dist and builds it after its edits. Do not build it yourself. AFTER THE UNITS, you write nothing: spawn review-final as the watch names it, on the still tree, because an unscoped round is refused when the tree changes while it runs. The brief of a fix that changes a file under web/src says that its last step is cd web && bun run build.
        INVARIANTS: the review gate's decision and every change fingerprint value are what they were, because both read files and base only; is_prose keeps its answers; read_recent_events and read_stage_events read the journal the shell hooks write; the worker watch prints the same progress line for an active native worker; the web schema accepts each of the five phases the daemon writes; no reader, alias or default for an older record shape is added; no hook script, relay kind or record kind is touched.
        INTEGRITY: expected events, each because the asserted item is deleted. Tests deleted: four in loom/src/verify/review/prose_tests.rs, one in fingerprint_tests.rs, three in loom/src/hooks/tests.rs, one in loom/src/fs/append_contract_tests.rs, one in web/src/lib/codex-jobs.test.ts. Assertions removed or changed: prose_tests.rs, fingerprint_tests.rs, gate_tests.rs, hooks/tests.rs, loom/src/codex/limits_contract_tests.rs, loom/src/plan/schema/tests/implementer_tests.rs, loom/src/commands/init/tests.rs, loom/tests/integration/implementer_defaults.rs, web/src/api/schema.test.ts, web/src/components/agy-token-lane.contract.test.tsx. The other test files lose one struct literal line and raise none. After the final review, file the events in ONE loom stage dispute-integrity cleanup-code with the ids from loom stage review integrity cleanup-code, reason "tests of deleted unread code go with it (plan decision C4)".
        REVIEW: the daemon queues one scoped review per unit, then review-final over the whole change; spawn each as the watch names it and no other reviewer until the queue has drained (exit 7); a re-review due after that is yours to spawn. Each checks: each deleted item is on the list and has no reader left, each kept item stands as the list says, each changed assertion is as strong as the one it replaces where its subject stays.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), and a stale-knowledge note for each knowledge section the deletion contradicts (expected: concerns/consolidation-followups.md, its entry on the digest test in prose_tests.rs; architecture/verification-v2-gates.md, section "Review Gate: Rounds and Coverage", which says an edit of comments or blank lines needs no new review when the behaviour maps agree: coverage.rs compares the digest of each file and exempts unprotected markdown only, and a round that carries the removed key is refused); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/src/commands/hook/reviewer_model.rs"
        - "loom/src/commands/hook/review_harvest.rs"
        - "loom/src/commands/hook/review_harvest_scope_tests.rs"
        - "loom/src/commands/stage/review_status_tests.rs"
        - "loom/src/commands/usage/run_evidence_tests.rs"
        - "loom/src/commands/verify_timing_iv_tests.rs"
        - "loom/src/commands/verify_timing_tests.rs"
        - "loom/src/daemon/server/dispute_kinds_tests.rs"
        - "loom/src/daemon/server/observer_tests.rs"
        - "loom/src/host_verify/tests_complete_support.rs"
        - "loom/src/orchestrator/adjudication/apply_kinds_tests.rs"
        - "loom/src/orchestrator/core/inbox_drain/tests_merge_handback.rs"
        - "loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs"
        - "loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs"
        - "loom/src/orchestrator/core/unit_dispatch/review_pass_tests.rs"
        - "loom/src/orchestrator/monitor/no_progress_scan_tests.rs"
        - "loom/src/plan_stats/build/contract_tests.rs"
        - "loom/src/plan_stats/tests_files.rs"
        - "loom/src/verify/integrity/edits.rs"
        - "loom/src/verify/review/churn_tests.rs"
        - "loom/src/verify/review/coverage_contract_tests.rs"
        - "loom/src/verify/review/coverage_tests.rs"
        - "loom/src/verify/review/fingerprint.rs"
        - "loom/src/verify/review/fingerprint_tests.rs"
        - "loom/src/verify/review/gate_base_move_tests.rs"
        - "loom/src/verify/review/gate_hint_tests.rs"
        - "loom/src/verify/review/gate.rs"
        - "loom/src/verify/review/gate_scoped_contract_tests.rs"
        - "loom/src/verify/review/gate_tests.rs"
        - "loom/src/verify/review/prose.rs"
        - "loom/src/verify/review/prose_tests.rs"
        - "loom/src/verify/review/store.rs"
        - "loom/src/verify/review/store_tests.rs"
        - "loom/tests/adjudication_e2e/kinds.rs"
        - "loom/tests/check_timing_gate_contracts.rs"
        - "loom/tests/host_verification_e2e.rs"
        - "loom/tests/retry_bounds_contracts.rs"
        - "loom/tests/review_cap_agreement_contracts.rs"
        - "loom/tests/review_severity_contracts.rs"
        - "loom/tests/usage_evidence_contracts/support.rs"
        - "loom/src/hooks/events.rs"
        - "loom/src/hooks/mod.rs"
        - "loom/src/hooks/tests.rs"
        - "loom/src/orchestrator/mod.rs"
        - "loom/src/fs/append_contract_tests.rs"
        - "loom/src/commands/subagents/wait/native.rs"
        - "loom/src/commands/subagents/wait/mod.rs"
        - "loom/src/commands/subagents/wait/output.rs"
        - "loom/src/codex.rs"
        - "loom/src/codex/limits.rs"
        - "loom/src/codex/limits_contract_tests.rs"
        - "loom/src/models/stage/implementers.rs"
        - "loom/src/plan/schema/tests/implementer_tests.rs"
        - "loom/src/commands/init/tests.rs"
        - "loom/tests/integration/implementer_defaults.rs"
        - "web/src/api/token-schema.ts"
        - "web/src/lib/codex-jobs.ts"
        - "web/src/api/schema.test.ts"
        - "web/src/lib/codex-jobs.test.ts"
        - "web/src/components/agy-token-lane.contract.test.tsx"
        - "web/dist/**"
        - "loom/tests/unread_code_contracts.rs"
      units:
        - id: review-behaviour
          owns:
            - "loom/src/commands/hook/reviewer_model.rs"
            - "loom/src/commands/hook/review_harvest.rs"
            - "loom/src/commands/hook/review_harvest_scope_tests.rs"
            - "loom/src/commands/stage/review_status_tests.rs"
            - "loom/src/commands/usage/run_evidence_tests.rs"
            - "loom/src/commands/verify_timing_iv_tests.rs"
            - "loom/src/commands/verify_timing_tests.rs"
            - "loom/src/daemon/server/dispute_kinds_tests.rs"
            - "loom/src/daemon/server/observer_tests.rs"
            - "loom/src/host_verify/tests_complete_support.rs"
            - "loom/src/orchestrator/adjudication/apply_kinds_tests.rs"
            - "loom/src/orchestrator/core/inbox_drain/tests_merge_handback.rs"
            - "loom/src/orchestrator/core/loop_recovery/no_progress_tests.rs"
            - "loom/src/orchestrator/core/loop_recovery/park_no_progress_tests.rs"
            - "loom/src/orchestrator/core/unit_dispatch/review_pass_tests.rs"
            - "loom/src/orchestrator/monitor/no_progress_scan_tests.rs"
            - "loom/src/plan_stats/build/contract_tests.rs"
            - "loom/src/plan_stats/tests_files.rs"
            - "loom/src/verify/integrity/edits.rs"
            - "loom/src/verify/review/churn_tests.rs"
            - "loom/src/verify/review/coverage_contract_tests.rs"
            - "loom/src/verify/review/coverage_tests.rs"
            - "loom/src/verify/review/fingerprint.rs"
            - "loom/src/verify/review/fingerprint_tests.rs"
            - "loom/src/verify/review/gate_base_move_tests.rs"
            - "loom/src/verify/review/gate_hint_tests.rs"
            - "loom/src/verify/review/gate.rs"
            - "loom/src/verify/review/gate_scoped_contract_tests.rs"
            - "loom/src/verify/review/gate_tests.rs"
            - "loom/src/verify/review/prose.rs"
            - "loom/src/verify/review/prose_tests.rs"
            - "loom/src/verify/review/store.rs"
            - "loom/src/verify/review/store_tests.rs"
            - "loom/tests/adjudication_e2e/kinds.rs"
            - "loom/tests/check_timing_gate_contracts.rs"
            - "loom/tests/host_verification_e2e.rs"
            - "loom/tests/retry_bounds_contracts.rs"
            - "loom/tests/review_cap_agreement_contracts.rs"
            - "loom/tests/review_severity_contracts.rs"
            - "loom/tests/usage_evidence_contracts/support.rs"
          changes: ["behaviour_digest", "ChangeFingerprint", "ReviewRound"]
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-code/review-behaviour.md"
          lane: "haiku"
          facts: { settled: true, mechanical: true, risk: none }
          check:
            - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::review::"
              timeout_secs: 1800
            - command: "cargo test --manifest-path loom/Cargo.toml --no-run --lib --test adjudication_e2e --test check_timing_gate_contracts --test host_verification_e2e --test retry_bounds_contracts --test review_cap_agreement_contracts --test review_severity_contracts --test usage_evidence_contracts"
              timeout_secs: 1800
        - id: hook-events
          owns:
            - "loom/src/hooks/events.rs"
            - "loom/src/hooks/mod.rs"
            - "loom/src/hooks/tests.rs"
            - "loom/src/orchestrator/mod.rs"
            - "loom/src/fs/append_contract_tests.rs"
          changes: ["log_hook_event", "read_session_events"]
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-code/hook-events.md"
          lane: "codex luna"
          facts: { settled: true, mechanical: true, risk: none }
          check:
            - command: "cargo test --manifest-path loom/Cargo.toml --lib hooks::tests::events_tests"
              timeout_secs: 1800
            - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::append_contract_tests"
              timeout_secs: 1800
        - id: small-items
          owns:
            - "loom/src/commands/subagents/wait/native.rs"
            - "loom/src/commands/subagents/wait/mod.rs"
            - "loom/src/commands/subagents/wait/output.rs"
            - "loom/src/codex.rs"
            - "loom/src/codex/limits.rs"
            - "loom/src/codex/limits_contract_tests.rs"
            - "loom/src/models/stage/implementers.rs"
            - "loom/src/plan/schema/tests/implementer_tests.rs"
            - "loom/src/commands/init/tests.rs"
            - "loom/tests/integration/implementer_defaults.rs"
          changes: ["queued_line", "UNIT_DEADLINE_MS", "is_mixed"]
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-code/small-items.md"
          lane: "codex luna"
          facts: { settled: true, mechanical: true, risk: none }
          check:
            - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::wait::"
              timeout_secs: 1800
            - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::implementer_tests"
              timeout_secs: 1800
            - command: "cargo test --manifest-path loom/Cargo.toml --lib codex::limits_contract_tests"
              timeout_secs: 1800
            - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::init::tests"
              timeout_secs: 1800
            - command: "cargo test --manifest-path loom/Cargo.toml --test integration implementer_defaults"
              timeout_secs: 1800
        - id: web-queued-phase
          owns:
            - "web/src/api/token-schema.ts"
            - "web/src/lib/codex-jobs.ts"
            - "web/src/api/schema.test.ts"
            - "web/src/lib/codex-jobs.test.ts"
            - "web/src/components/agy-token-lane.contract.test.tsx"
            - "web/dist/**"
          changes: ["CODEX_PHASES", "jobStatus"]
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-code/web-queued-phase.md"
          lane: "agy helium"
          facts: { settled: true, mechanical: true, risk: none }
          check:
            - "cd web && node_modules/.bin/vitest run src/api/schema.test.ts src/lib/codex-jobs.test.ts src/components/agy-token-lane.contract.test.tsx"
            - 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/web-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir > /dev/null && diff -r -x .source-hash "$d" dist && rm -rf "$d"'
      waive:
        - { path: "loom/src/commands/hook/review_harvest_scope.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/commands/hook/review_harvest_sweep.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/commands/hook/review_start.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/commands/stage/review_status.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/daemon/protocol.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/daemon/server/observer.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/verify/integrity/count.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/verify/integrity/gate.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/verify/integrity/mod.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/verify/review/base_move.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/verify/review/churn.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/verify/review/coverage.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/verify/review/observer.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "loom/src/verify/review/store_scope.rs", reason: "names the type and reads none of the deleted field" }
        - { path: "web/src/components/stage-token-lanes.tsx", reason: "calls the function, whose signature and other branches stay" }
        - { path: "doc/**", reason: "plan texts, finished briefs, evidence and mistakes entries are history; the one live knowledge claim goes to knowledge-distill as a stale-knowledge note" }
      artifacts:
        - "loom/tests/unread_code_contracts.rs"
        - "web/dist/index.html"
        - "web/dist/.source-hash"
      before_stage:
        - command: "rg -qF 'fn behaviour_digest' loom/src/verify/review/prose.rs"
          description: "the first item is still in the tree, so the list of common.md describes this base"
        - command: "rg -qF 'fn log_hook_event' loom/src/hooks/events.rs"
          description: "the hook journal's Rust writer is still in the tree"
        - command: "test -f loom/src/codex/limits.rs"
          description: "the codex module still holds the unread deadline constant"
      after_stage:
        - command: "test ! -e loom/src/codex/limits.rs"
          description: "the emptied module file is gone"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml --all-targets"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::review::"
          timeout_secs: 1800
          stdout_contains: ["only_unprotected_markdown_is_prose ... ok", "a_prose_edit_changes_the_fingerprint_which_round_trips ... ok", "daemon_response_preserves_the_fingerprint ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib hooks::"
          timeout_secs: 1800
          stdout_contains: ["test_read_events ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::append_contract_tests"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::init::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::stage::review_status"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::wait::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::usage::run_evidence"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::verify::timing::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib codex::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan::schema::tests::implementer_tests"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_stats::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib host_verify::"
          timeout_secs: 1800
          description: "the unit review-behaviour edits the fixture file most tests of this module read"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib verify::integrity::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib daemon::server::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::adjudication::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::inbox_drain::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::event_handler::loop_recovery::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::core::unit_dispatch::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::monitor::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration implementer_defaults"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test adjudication_e2e --test check_timing_gate_contracts --test host_verification_e2e --test retry_bounds_contracts --test review_cap_agreement_contracts --test review_severity_contracts --test usage_evidence_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test web_bundle_fresh"
          timeout_secs: 1800
          description: "the stamp of the committed web bundle is that of the changed source"
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/web-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir > /dev/null && diff -r -x .source-hash "$d" dist && rm -rf "$d"'
          timeout_secs: 600
          description: "the committed bundle is what the source builds: a new stamp over an old bundle fails here"
        - command: "cd web && node_modules/.bin/vitest run src/api src/lib/codex-jobs.test.ts src/components/agy-token-lane.contract.test.tsx src/components/stage-token-jobs.test.tsx"
          timeout_secs: 900
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - command: "cd web && node_modules/.bin/oxlint --deny-warnings src/api src/lib src/components"
          timeout_secs: 600
        - command: "cd web && node_modules/.bin/oxfmt --check src/api/token-schema.ts src/lib/codex-jobs.ts src/api/schema.test.ts src/lib/codex-jobs.test.ts src/components/agy-token-lane.contract.test.tsx"
          timeout_secs: 300
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
          description: "the pre-commit hook runs rustdoc with warnings denied when a doc comment changed, and three units edit doc comments"
      contracts:
        - id: unread-items-are-gone-from-the-source
          file: loom/tests/unread_code_contracts.rs
          test: unread_items_are_gone_from_the_source
          scenario: "walks every .rs file under loom/src and loom/tests except the contract file itself, collects each line that holds one of seven deleted names as a whole word (the watch's queued field and line, the codex deadline constant, the lane set's method, the hook journal's writer and per-session reader, the behaviour digest) and each line of loom/src/hooks/events.rs that defines one of the three deleted methods of the event log, and asserts the list is empty; it also asserts that the walk read more than 500 files and that events.rs still defines the per-stage reader"
          rejects: "a deletion that removes the callers and leaves an uncalled pub function or its re-export in hooks/mod.rs or orchestrator/mod.rs, which the compiler does not report in a library, or a walk that reads nothing and passes"
        - id: review-records-carry-no-behaviour-map
          file: loom/tests/unread_code_contracts.rs
          test: review_records_carry_no_behaviour_map
          scenario: "calls fingerprint_from with base and one changed file a.rs and serialises the result, then parses a ReviewRound from JSON that has no behaviour key and serialises it again; asserts neither object has the key behaviour and both still hold files with the entry a.rs; it also asserts that the same ReviewRound JSON with a key behaviour added is refused"
          rejects: "a change that deletes the digest function and keeps the field, so every recorded round carries an empty map, one that keeps the field unserialised as a reader for the older shape, or one that drops the files map the review gate reads"
        - id: web-job-phases-are-the-phases-the-daemon-writes
          file: loom/tests/unread_code_contracts.rs
          test: web_job_phases_are_the_phases_the_daemon_writes
          scenario: "reads the CODEX_PHASES list out of web/src/api/token-schema.ts, parses each entry as the Rust Phase of a native worker, and asserts the list equals the five serialised variants admitted, starting, running, finalizing and terminal"
          rejects: "a web schema that keeps the phase queued, which the daemon never writes, or one that drops a phase the daemon does write, after which the dashboard refuses the whole snapshot"

    - id: cleanup-doctrine
      name: "Template and doctrine cleanup"
      summary: "Takes the orchestration and knowledge-curation mechanics out of the user-level template, keeps every other rule word for word, gives every sentence that left it a home, deletes doctrine the daemon made unread and names the program removed, and moves the pin tests and byte ceilings with the text."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: ["cleanup-code"]
      description: |
        Doctrine stage of doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md (IN_PROGRESS- once running): decisions T1 to T7 and orphan classes K1 to K5. Read doc/plans/briefs/rebuild-cleanup/common.md first, in full: the rules for every stage, the evidence files, the orphan classes with their listing rules, and the section on this stage.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; every path is repo-relative and every cargo command takes --manifest-path loom/Cargo.toml. Plans 1 to 4 of the program and stage cleanup-code have merged. The briefs were written at 3d7d3271f and corrected at a70818d95, after plans 1 to 4 merged: a figure or anchor in them is a hint, each worker reads its ranges again, and an edit is anchored by heading, symbol or sentinel phrase, never by line number. Command and flag spellings are confirmed against the help text of the worktree's own build (cargo run --quiet --manifest-path loom/Cargo.toml -- <subcommand> --help); a spelling that differs is corrected in the text and reported, never in the code.
        DERIVE, THEN DELETE: no brief carries a frozen list of things to delete. Each worker lists the members of its own files by the rule of each orphan class, writes each with its proof to its evidence file under doc/evidence/execution-rebuild/cleanup/, and only then deletes. A member outside a worker's files goes under "Outside my files" in its evidence file: a member another unit of this stage owns goes into the handover fix; record a member no unit owns with loom memory note for integration-verify.
        PUBLIC SURFACE: doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/contract-surface.md. The contract session reads it before writing a test. The five contracts live in one new file, loom/src/orchestrator/signals/worker_core_contract_tests.rs, declared with a plain mod item in loom/src/orchestrator/signals/mod.rs, never #[path]. A phrase a test asserts absent is built with concat! split inside the phrase. Frozen files pass through the commit hook: rustfmt them, functions under 50 lines, files under 400.
        UNITS: six, with disjoint owned paths, each with its brief doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/<unit-id>.md. template, orchestration-skill, surfaces and signal-text start together; ceilings runs after those four; pins runs after ceilings. The daemon starts each unit from the queue on its lane, and a unit whose own check fails is confirmed and escalated by the daemon; a gate failure or a review finding in passed work goes to a Claude worker through a fix request. The frozen contract file is off limits to every unit. Workers NEVER spawn subagents. surfaces owns the plan-writer, usage, code-review and skills skills, the agents, the slash commands with the command skills Codex and agy install from them, and the README; a member in another skill directory is outside every unit's files. signal-text owns the code under loom/src/orchestrator/signals/ and the tests of that code; pins owns the doctrine pin tests there (the test files that read a template, a skill, an agent body or the preamble), the command-count tests, the retired-phrase ledger and the doctrine contract files plans 1 to 4 added; ceilings owns the two test files that hold size constants. A literal block shared across surfaces (doc/loom/knowledge/patterns/doctrine-cross-surface.md) changes on every surface in this stage: a worker that must change one leaves its copy, writes the old and the new text into its evidence file, and the handover fix changes every copy with its pin.
        The mod line the contract session added to loom/src/orchestrator/signals/mod.rs stays.
        HANDOVER BETWEEN WORKERS: the template brief lists every sentence of rules 4 to 7 with its class and home, so the receiving units start beside it. The template worker's evidence file lists, per receiving worker, the sentences that left the template. HANDOVER FIX: the daemon starts ceilings as soon as the four text units have passed, then pins, and a fix entry carries no dependency; a fix filed earlier would edit a file while it is measured. File nothing until pins has passed: the watch then names the scoped review of the files of pins. Spawn that review, and while it runs collect from the evidence files and reports each sentence a home lacks, each member under "Outside my files" that a unit of this stage owns, each shared-block change and each retired-string hit, and file ONE fix request for all of them, in the form under FIX ROUNDS: the daemon holds review-final back until that fix has passed and been reviewed. With nothing collected, file none. When the watch has already offered review-final, file no fix: spawn it, leave the tree still, and put the collected items with its findings into one fix after the queue has drained. An offered review holds a Claude place, so a fix you wait for first may never start. No sentence may leave the template without a home that carries it. The template worker also lists under "For the operator" two questions on lines the template keeps (the package-manager line of rule 8 and the docs root of rule 1): put both in your completion report.
        INVARIANTS: CLAUDE.md.template is smaller than at the stage base, under no byte bound set in advance, and its first line is unchanged; outside rules 4 to 7, discipline E, the last sentence of discipline F, the curation part of rule 12, the stage part of rule 13 and the two additions to the hard stops, every line of the template is the stage base's, KNOWLEDGE-FIRST included; each of the seven hard stops (no git commit and no staging by pattern, no branch, native tools, no attribution, no silent failure, the size limits, memory through loom memory) stands in the opening block and in the closing block; every rule number 1 to 19 with 3b and 9b and every hard-stop number 1 to 6 resolves in the template; the template names no agent type, no tier, no end-sequence command and no dispute command, tells a session to load loom-orchestration before spawning a subagent or running a stage as its main agent, and says a worker agent never spawns one, and does not forbid the main agent of a session outside a loom plan to delegate; no sentence of the stage-base template is gone without a home, and none is dropped; every sentence that left the template is carried by the home common.md decision T2 names; CLAUDE.md.template and the directory skills/loom-orchestration together are smaller than at the stage base, and the skill grew by no byte a received sentence does not explain; AGENTS.md.template, loom-hooks/_subagent-preamble.txt and each agents/*.md are no larger than at the stage base; every byte-for-byte doctrine block still agrees across its surfaces; no rule or example this stage wrote is argued from one toolchain, and a command example names at least three ecosystems; nothing a session outside a loom plan, an integration-verify session or a knowledge stage session needs to delegate by itself was deleted; no hook was deleted or weakened.
        INTEGRITY: pin tests change with the text they pin and still assert it where it now lives. Expected TI-edit events: delegation_doctrine_contract_tests.rs (the advisor assertion among them), allocation_contract_tests.rs, tests_commit_timing.rs, tests_guidance_manifest.rs, native_units_doctrine_contract_tests.rs, tail_shape_doctrine_contract_tests.rs (three contracts whose required phrase left the template for the orchestration skill, and the halves of its contracts on the plan-writer skill, the orchestration skill and codex-implementers.md where a unit deleted the sentence as class K5), loom/src/codex/limits_contract_tests.rs, compiled_plans_doctrine_contract_tests.rs and verification_core_doctrine_contract_tests.rs where they assert a needle this stage moved, and a test of signal code whose asserted sentence signal-text deleted; possibly agy_doctrine_contract_tests.rs (it asserts through a helper), retrieval_guidance_contract_tests.rs, tests_doctrine_gate.rs and session_start_doctrine_contract_tests.rs. After the final review, file the events in ONE loom stage dispute-integrity cleanup-doctrine with the ids from loom stage review integrity cleanup-doctrine, reason "doctrine pins follow the sentences that left the template for their homes (plan decisions T2 and T6)".
        AFTER THE UNITS, with no write of your own: rustfmt --edition 2021 --check on the edited Rust files; compile once; lint the edited markdown, the evidence files included, with web/node_modules/.bin/markdownlint-cli2 WITHOUT --fix; run rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt over the surfaces this stage owns; every hit and failure of these goes into the handover fix; then the logic probe with the INVARIANTS line and the review rounds: the daemon queues one scoped review per unit, then review-final over the whole change: spawn each as the watch names it and no other reviewer until the queue has drained (exit 7), because the guard refuses one the queue did not admit; a re-review due after that is yours to spawn, from loom stage review status; and the fourth counted round over one file that leaves a finding open parks the stage. Each review checks (a) every doctrine sentence against the merged commands, every sentence that left the template against its home, and the growth of the orchestration skill against the "received" rows of its evidence file; (b) the any-language rule over every sentence this stage wrote. While review-final is offered or runs, nothing writes: an unscoped round is refused when the tree changes while it runs. FIX ROUNDS: all findings of a round go in ONE fix request under a new id (fix-1, fix-2): loom subagents start --unit-id fix-<n> --brief <absolute path of an uncommitted file in this worktree> --check "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::". The id of a unit that passed is refused, so ceilings and pins cannot be sent again. The ceilings carry no headroom: when a fix changes the template or the skill, its brief says that its last step sets the four constants CLAUDE_MD_TEMPLATE_MAX_BYTES and ORCHESTRATION_SKILL_MAX_BYTES (tests_size.rs), CLAUDE_MD_TEMPLATE_CAP and ORCHESTRATION_SKILL_CAP (delegation_doctrine_contract_tests.rs) to the wc -c size of their file; when it shrinks a stable prefix, the prefix constants follow by step 6 of "Ceilings" in the pins brief; a minimum of tests_doctrine_commands.rs is lowered only when its group falls below it. The re-review comes after it. Delete the brief files before the commit. CRITICAL PATH: about 100 minutes (the four text units about 20, ceilings about 10, pins about 20, probe and review about 20, handover and review fixes with the ceilings about 15, gate and completion about 15). The stage cannot split: the pin tests read several surfaces at once.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), and a stale-knowledge note for each knowledge section the new doctrine contradicts (expected: patterns/doctrine-cross-surface.md, its sentence that the template and skill ceilings are budgets with headroom and the block-table rows of a block this stage changed, the page stating no byte figure for those ceilings; conventions/guidance-channels-and-plugin-scope.md; concerns/agent-rule-bending-hardening.md, the hard-stop table); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "CLAUDE.md.template"
        - "AGENTS.md.template"
        - "loom-hooks/_subagent-preamble.txt"
        - "skills/loom-orchestration/**"
        - "skills/loom-plan-writer/**"
        - "skills/loom-usage/**"
        - "skills/loom-code-review/**"
        - "skills/loom-skills/**"
        - "agents/**"
        - "commands/**"
        - "command-skills/**"
        - "README.md"
        - "loom/src/orchestrator/signals/**"
        - "loom/src/codex/limits_contract_tests.rs"
        - "loom/src/planning/guidance/exploration_contract_tests.rs"
        - "loom/tests/routing_guidance_contracts.rs"
        - "loom/tests/software_developer_contracts.rs"
        - "loom/tests/token_optimization_contracts.rs"
        - "doc/evidence/execution-rebuild/cleanup/template.md"
        - "doc/evidence/execution-rebuild/cleanup/orchestration-skill.md"
        - "doc/evidence/execution-rebuild/cleanup/surfaces.md"
        - "doc/evidence/execution-rebuild/cleanup/signal-text.md"
        - "doc/evidence/execution-rebuild/cleanup/ceilings.md"
        - "doc/evidence/execution-rebuild/cleanup/pins.md"
        - "doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt"
      units:
        - id: template
          owns:
            - "CLAUDE.md.template"
            - "AGENTS.md.template"
            - "loom-hooks/_subagent-preamble.txt"
            - "doc/evidence/execution-rebuild/cleanup/template.md"
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/template.md"
          lane: "agy neon"
          facts: { settled: false, mechanical: false, risk: none }
          check:
            - 'test "$(wc -c < CLAUDE.md.template)" -lt "$(git cat-file -s HEAD:CLAUDE.md.template)"'
            - 'rg -qx "## Retired strings" doc/evidence/execution-rebuild/cleanup/template.md && web/node_modules/.bin/markdownlint-cli2 doc/evidence/execution-rebuild/cleanup/template.md'
          why: "sentences of four earlier plans are placed by what each tells a session to do"
        - id: orchestration-skill
          owns:
            - "skills/loom-orchestration/**"
            - "doc/evidence/execution-rebuild/cleanup/orchestration-skill.md"
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/orchestration-skill.md"
          lane: "codex sol"
          facts: { settled: false, mechanical: false, risk: none }
          check:
            - 'web/node_modules/.bin/markdownlint-cli2 "skills/loom-orchestration/**/*.md"'
            - 'rg -qx "## Retired strings" doc/evidence/execution-rebuild/cleanup/orchestration-skill.md && web/node_modules/.bin/markdownlint-cli2 doc/evidence/execution-rebuild/cleanup/orchestration-skill.md'
          why: "deciding which sentence a session still acts on is reading behaviour"
        - id: surfaces
          owns:
            - "skills/loom-plan-writer/**"
            - "skills/loom-usage/**"
            - "skills/loom-code-review/**"
            - "skills/loom-skills/**"
            - "agents/**"
            - "commands/**"
            - "command-skills/**"
            - "README.md"
            - "doc/evidence/execution-rebuild/cleanup/surfaces.md"
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/surfaces.md"
          lane: "codex sol"
          facts: { settled: false, mechanical: false, risk: none }
          check:
            - 'web/node_modules/.bin/markdownlint-cli2 README.md "skills/loom-plan-writer/**/*.md" "skills/loom-usage/**/*.md" "skills/loom-code-review/**/*.md" "skills/loom-skills/**/*.md" "agents/*.md" "commands/*.md" "command-skills/**/*.md"'
            - 'rg -qx "## Retired strings" doc/evidence/execution-rebuild/cleanup/surfaces.md && web/node_modules/.bin/markdownlint-cli2 doc/evidence/execution-rebuild/cleanup/surfaces.md'
            - command: "cargo test --manifest-path loom/Cargo.toml --lib assets::"
              timeout_secs: 1800
            - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::"
              timeout_secs: 1800
          why: "each hit is deleted, rewritten to the current truth or kept, and the truth is read from the code"
        - id: signal-text
          owns:
            - "loom/src/orchestrator/signals/cache/**"
            - "loom/src/orchestrator/signals/contract/**"
            - "loom/src/orchestrator/signals/format/**"
            - "loom/src/orchestrator/signals/generate/**"
            - "loom/src/orchestrator/signals/merge/**"
            - "loom/src/orchestrator/signals/tests_dependency_harness/**"
            - "loom/src/orchestrator/signals/adjudication.rs"
            - "loom/src/orchestrator/signals/agy_lane_contract_tests.rs"
            - "loom/src/orchestrator/signals/budget_contract_tests.rs"
            - "loom/src/orchestrator/signals/budget_hold_contract_tests.rs"
            - "loom/src/orchestrator/signals/cache.rs"
            - "loom/src/orchestrator/signals/contract.rs"
            - "loom/src/orchestrator/signals/contract_tests.rs"
            - "loom/src/orchestrator/signals/crud.rs"
            - "loom/src/orchestrator/signals/generate.rs"
            - "loom/src/orchestrator/signals/generate_declared_skills_tests.rs"
            - "loom/src/orchestrator/signals/generate_dependency_findings_tests.rs"
            - "loom/src/orchestrator/signals/generate_feedback_tests.rs"
            - "loom/src/orchestrator/signals/generate_missing_allow_write_tests.rs"
            - "loom/src/orchestrator/signals/handoffs.rs"
            - "loom/src/orchestrator/signals/handoffs_contract_tests.rs"
            - "loom/src/orchestrator/signals/helpers.rs"
            - "loom/src/orchestrator/signals/knowledge.rs"
            - "loom/src/orchestrator/signals/merge.rs"
            - "loom/src/orchestrator/signals/merge_discovery.rs"
            - "loom/src/orchestrator/signals/merge_discovery_tests.rs"
            - "loom/src/orchestrator/signals/merge_launch.rs"
            - "loom/src/orchestrator/signals/merge_liveness_tests.rs"
            - "loom/src/orchestrator/signals/merge_snapshot.rs"
            - "loom/src/orchestrator/signals/mod.rs"
            - "loom/src/orchestrator/signals/native_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/parse.rs"
            - "loom/src/orchestrator/signals/recovery.rs"
            - "loom/src/orchestrator/signals/recovery_format.rs"
            - "loom/src/orchestrator/signals/recovery_parsing.rs"
            - "loom/src/orchestrator/signals/recovery_sections.rs"
            - "loom/src/orchestrator/signals/recovery_signal_contract_tests.rs"
            - "loom/src/orchestrator/signals/recovery_signal_tests.rs"
            - "loom/src/orchestrator/signals/recovery_types.rs"
            - "loom/src/orchestrator/signals/retrieval.rs"
            - "loom/src/orchestrator/signals/retrieval_change_set_tests.rs"
            - "loom/src/orchestrator/signals/retrieval_tests.rs"
            - "loom/src/orchestrator/signals/section_formatters.rs"
            - "loom/src/orchestrator/signals/tests.rs"
            - "loom/src/orchestrator/signals/tests_brief.rs"
            - "loom/src/orchestrator/signals/tests_brief_e2e.rs"
            - "loom/src/orchestrator/signals/tests_brief_rendering.rs"
            - "loom/src/orchestrator/signals/tests_cache.rs"
            - "loom/src/orchestrator/signals/tests_dependency_harness.rs"
            - "loom/src/orchestrator/signals/tests_merge.rs"
            - "loom/src/orchestrator/signals/tests_merge_protected.rs"
            - "loom/src/orchestrator/signals/tests_merge_task.rs"
            - "loom/src/orchestrator/signals/tests_model_budget.rs"
            - "loom/src/orchestrator/signals/tests_signal_publication.rs"
            - "loom/src/orchestrator/signals/tests_working_dir.rs"
            - "loom/src/orchestrator/signals/types.rs"
            - "loom/src/orchestrator/signals/v2_section.rs"
            - "loom/src/orchestrator/signals/v2_section_effective_tests.rs"
            - "loom/src/orchestrator/signals/v2_section_review.rs"
            - "loom/src/orchestrator/signals/v2_section_tests.rs"
            - "loom/src/orchestrator/signals/verdict_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/wrap.rs"
            - "loom/src/orchestrator/signals/units_section.rs"
            - "loom/src/orchestrator/signals/units_section_tests.rs"
            - "doc/evidence/execution-rebuild/cleanup/signal-text.md"
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/signal-text.md"
          lane: "codex sol"
          facts: { settled: false, mechanical: false, risk: none }
          check:
            - command: "cargo check --manifest-path loom/Cargo.toml --lib"
              timeout_secs: 1800
            - 'rg -qx "## Retired strings" doc/evidence/execution-rebuild/cleanup/signal-text.md && web/node_modules/.bin/markdownlint-cli2 doc/evidence/execution-rebuild/cleanup/signal-text.md'
          why: "a sentence goes with the function that renders it, and whether a caller remains is read from the code"
        - id: ceilings
          owns:
            - "loom/src/orchestrator/signals/tests_size.rs"
            - "loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs"
            - "doc/evidence/execution-rebuild/cleanup/ceilings.md"
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/ceilings.md"
          after: ["template", "orchestration-skill", "surfaces", "signal-text"]
          lane: "agy helium"
          check:
            - 'for p in "CLAUDE_MD_TEMPLATE_MAX_BYTES CLAUDE.md.template" "ORCHESTRATION_SKILL_MAX_BYTES skills/loom-orchestration/SKILL.md"; do set -- $p; c=$(rg -N -o "const $1: usize = [0-9_]+" loom/src/orchestrator/signals/tests_size.rs | rg -o "[0-9_]+$" | tr -d _); n=$(wc -c < "$2" | tr -d " "); test "$c" = "$n" || { echo "$1 is $c, $2 is $n"; exit 1; }; done'
        - id: pins
          owns:
            - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/allocation_contract_tests.rs"
            - "loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/tests_commit_timing.rs"
            - "loom/src/orchestrator/signals/tests_guidance_manifest.rs"
            - "loom/src/orchestrator/signals/tests_doctrine_prefixes.rs"
            - "loom/src/orchestrator/signals/tests_doctrine_blocks.rs"
            - "loom/src/orchestrator/signals/tests_doctrine_waiting.rs"
            - "loom/src/orchestrator/signals/tests_doctrine_v2.rs"
            - "loom/src/orchestrator/signals/tests_doctrine_gate.rs"
            - "loom/src/orchestrator/signals/tests_doctrine.rs"
            - "loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/logic_review_contract_tests.rs"
            - "loom/src/orchestrator/signals/retrieval_guidance_contract_tests.rs"
            - "loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs"
            - "loom/src/orchestrator/signals/tests_doctrine_commands.rs"
            - "loom/src/orchestrator/signals/test_prose.rs"
            - "loom/src/orchestrator/signals/tests_doctrine/**"
            - "loom/src/codex/limits_contract_tests.rs"
            - "loom/src/planning/guidance/exploration_contract_tests.rs"
            - "loom/tests/routing_guidance_contracts.rs"
            - "loom/tests/software_developer_contracts.rs"
            - "loom/tests/token_optimization_contracts.rs"
            - "doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt"
            - "doc/evidence/execution-rebuild/cleanup/pins.md"
          brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/pins.md"
          after: ["template", "orchestration-skill", "surfaces", "signal-text", "ceilings"]
          lane: "codex sol"
          facts: { settled: false, mechanical: false, risk: none }
          check:
            - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
              timeout_secs: 1800
          why: "it converges failing pins against four evidence files and decides the rows read at stage time"
      artifacts:
        - "loom/src/orchestrator/signals/worker_core_contract_tests.rs"
        - "doc/evidence/execution-rebuild/cleanup/template.md"
        - "doc/evidence/execution-rebuild/cleanup/orchestration-skill.md"
        - "doc/evidence/execution-rebuild/cleanup/surfaces.md"
        - "doc/evidence/execution-rebuild/cleanup/signal-text.md"
        - "doc/evidence/execution-rebuild/cleanup/ceilings.md"
        - "doc/evidence/execution-rebuild/cleanup/pins.md"
      before_stage:
        - command: "rg -qF 'The gate runs itself' skills/loom-orchestration/SKILL.md"
          description: "plan 1 of the program has merged: the orchestration skill carries its gate paragraph"
        - command: 'rg -qF "loom test -- <command>" loom-hooks/_subagent-preamble.txt'
          description: "plan 2 of the program has merged: the subagent preamble sends a worker's tests through loom test"
        - command: "test -f loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs"
          description: "plan 3 of the program has merged: its doctrine contract file exists"
        - command: "test -f loom-hooks/_unit_queue.sh"
          description: "plan 4 of the program has merged: the hook file of the unit queue exists"
      after_stage:
        - command: "rg -qF 'HARD STOPS, AGAIN' CLAUDE.md.template"
          description: "the template closes with the hard stops stated a second time"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml --all-targets"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
          timeout_secs: 1800
        - "cargo test --manifest-path loom/Cargo.toml --lib codex::limits_contract_tests"
        - "cargo test --manifest-path loom/Cargo.toml --lib assets::"
        - "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::"
        - "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::reviewer_brief"
        - command: "cargo test --manifest-path loom/Cargo.toml --test routing_guidance_contracts --test software_developer_contracts --test token_optimization_contracts --test planning_guidance_contracts"
          timeout_secs: 1800
        - "cargo test --manifest-path loom/Cargo.toml --lib fs::permissions::tests::hooks_tests"
        - command: "cargo test --manifest-path loom/Cargo.toml --test agent_definitions_pins --test reviewer_brief_guard_contracts --test spawn_retrieval_contracts --test workflow_pin_contracts"
          timeout_secs: 1800
          description: "tests outside the units' files that read the agent bodies or the preamble"
        - command: "cargo test --manifest-path loom/Cargo.toml --test integration install_assets"
          timeout_secs: 1800
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: |
            out=$(web/node_modules/.bin/markdownlint-cli2 README.md "skills/loom-orchestration/**/*.md" "skills/loom-plan-writer/**/*.md" "skills/loom-usage/**/*.md" "skills/loom-code-review/**/*.md" "skills/loom-skills/**/*.md" "agents/*.md" "commands/*.md" "command-skills/**/*.md" "doc/evidence/execution-rebuild/cleanup/*.md" 2>&1); rc=$?
            printf '%s\n' "$out"; test $rc -eq 0 && printf '%s\n' "$out" | rg -q 'markdownlint-cli2 v'
          description: "every markdown file this stage owns passes the linter the pre-push hook runs, and the linter ran"
        - command: |
            P=$(git log --first-parent --merges --format=%H -E --grep="^Merge loom/cleanup-code into " -n 1); test -n "$P" || { echo "no stage base"; exit 1; }
            strip() { awk '/^### 4-7[.]|^### [4567][.] |^### 1[23][.] |^## HARD STOPS, AGAIN/{s=1;next} /^### |^## |^---$/{s=0} /^[*][*]E[.] Cheapest/ || /^A worker breaks four more/{k=1;next} k{k=0; if(!NF) next} /^[*][*]F[.] /{sub(/ The same mistake made twice goes to .*$/, "")} !s'; }
            old=$(git show "$P:CLAUDE.md.template" | strip); new=$(strip < CLAUDE.md.template)
            test -n "$old" && test "$old" = "$new" || { echo "a kept line of the template changed"; exit 1; }
          description: "from git: outside rules 4 to 7, 12 and 13, discipline E, the last sentence of discipline F and the two hard-stop additions, every line of the template, blank ones included, is the stage base's"
        - command: 'P=$(git log --first-parent --merges --format=%H -E --grep="^Merge loom/cleanup-code into " -n 1); test -n "$P" || { echo "no stage base"; exit 1; }; old=$(git cat-file -s "$P:CLAUDE.md.template") || exit 1; new=$(wc -c < CLAUDE.md.template); echo "$old -> $new"; test "$new" -lt "$old"'
          description: "from git: the template is smaller than at the stage base; no byte bound is set (it measured 21,493 at a70818d95)"
        - command: 'P=$(git log --first-parent --merges --format=%H -E --grep="^Merge loom/cleanup-code into " -n 1); test -n "$P" || { echo "no stage base"; exit 1; }; old=$(git ls-tree -r -l "$P" -- CLAUDE.md.template skills/loom-orchestration | awk ''{s+=$4} END{print s+0}''); new=$(cat CLAUDE.md.template skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/*.md | wc -c); echo "$old -> $new"; test "$new" -lt "$old"'
          description: "from git: the template and the orchestration skill directory together are smaller than at the stage base"
        - command: 'P=$(git log --first-parent --merges --format=%H -E --grep="^Merge loom/cleanup-code into " -n 1); test -n "$P" || { echo "no stage base"; exit 1; }; for f in AGENTS.md.template loom-hooks/_subagent-preamble.txt agents/*.md; do old=$(git cat-file -s "$P:$f") || { echo "$f is new"; exit 1; }; test "$(wc -c < "$f")" -le "$old" || { echo "$f grew"; exit 1; }; done'
          description: "from git: no surface a worker loads is larger than at the stage base: the Codex template, the preamble and each agent body"
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; gone=$(git diff --no-renames --diff-filter=D --name-only "$B^1" --) && test -n "$gone" || { echo "no list of deleted paths"; exit 1; }; printf "%s\n" "$gone" | while read -r p; do case "$p" in doc/*) continue;; */*) ;; *) continue;; esac; rg -n -F -e "$p" CLAUDE.md.template AGENTS.md.template README.md skills/loom-orchestration skills/loom-plan-writer skills/loom-usage skills/loom-code-review skills/loom-skills agents commands command-skills loom-hooks/_subagent-preamble.txt loom/src/orchestrator/signals; test $? -eq 1 || exit 1; done'
          description: "class K3, from git: no surface this stage owns names a path the program deleted"
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; names=$(git grep -ohwE "LOOM_[A-Z0-9_]+" "$B^1" -- loom/src loom-hooks) && test -n "$names" || { echo "no list of environment names"; exit 1; }; printf "%s\n" "$names" | sort -u | while read -r n; do rg -w --no-filename -e "$n" -g "!**/tests/**" -g "!**/tests.rs" -g "!**/tests_*" -g "!**/test_*" -g "!**/*_tests.rs" -g "!loom/src/orchestrator/signals/**" loom/src loom-hooks | rg -qv "^[[:space:]]*(#|//)" && continue; rg -n -w -e "$n" -g "!loom-hooks/tests/**" -g "!**/*_tests.rs" -g "!**/tests_*" CLAUDE.md.template AGENTS.md.template README.md skills/loom-orchestration skills/loom-plan-writer skills/loom-usage skills/loom-code-review skills/loom-skills agents commands command-skills loom-hooks/_subagent-preamble.txt loom/src/orchestrator/signals; test $? -eq 1 || exit 1; done'
          description: "class K3, from git: no surface this stage owns names an environment name the program removed; a mention in signal text, a test or a comment does not make a name live"
        - command: "test -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt"
          description: "the retired list exists; it may be empty, because the template drops nothing"
        - command: |
            cd doc/evidence/execution-rebuild/cleanup || exit 1
            block() { awk -v h="## $1" '$0==h{s=1;next} /^## /{s=0} s&&/^```text$/{p=1;next} /^```$/{p=0} p&&NF' "$2"; }
            for f in template orchestration-skill surfaces signal-text; do rg -qx "## Retired strings" "$f.md" || { echo "$f.md has no section Retired strings"; exit 1; }; done
            rg -qx "## Dropped strings" pins.md || { echo "pins.md has no section Dropped strings"; exit 1; }
            for f in template orchestration-skill surfaces signal-text; do block "Retired strings" "$f.md"; done | sort -u | while IFS= read -r l; do { cat doctrine.retired.txt; block "Dropped strings" pins.md; } | rg -qxF -e "$l" || { echo "in no list: $l"; exit 1; }; done
          description: "every string a text worker retired is in the retired list or among the strings pins.md dropped"
        - command: 'P=$(git log --first-parent --merges --format=%H -E --grep="^Merge loom/cleanup-code into " -n 1); test -n "$P" || { echo "no stage base"; exit 1; }; old=$(git ls-tree -r -l "$P" -- skills/loom-orchestration | awk ''{s+=$4} END{print s+0}''); new=$(cat skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/*.md | wc -c); echo "$old -> $new"; test "$new" -le "$((old + 2600))"'
          description: "from git: the orchestration skill directory grew by at most the 2,600 bytes the received sentences and two headings can explain (1,895 when tried at a70818d95, before the block clause)"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
          description: "the pre-commit hook runs rustdoc with warnings denied when a doc comment changed, and the ceilings worker edits doc comments"
        - command: 'rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt -g "!skills/loom-plan-writer/references/converting-worker-tables.md" CLAUDE.md.template AGENTS.md.template README.md skills/loom-orchestration skills/loom-plan-writer skills/loom-usage skills/loom-code-review skills/loom-skills agents commands command-skills loom-hooks/_subagent-preamble.txt loom/src/orchestrator/signals'
          exit_code: 1
          description: "no surface this stage owns still carries a string it retired"
      wiring:
        - source: "CLAUDE.md.template"
          pattern: "HARD STOPS, AGAIN"
          literal: true
          description: "the template closes with the hard stops stated a second time"
        - source: "CLAUDE.md.template"
          pattern: "### 4-7. COMMIT, SUBAGENTS, MODEL CHOICE"
          literal: true
          description: "rules 4 to 7 resolve through one section that points at the orchestration skill"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: "## Outside a daemon-run stage"
          literal: true
          description: "the orchestration skill keeps, under one heading, what a session outside a loom plan needs to delegate by itself"
        - source: "commands/distill.md"
          pattern: "loom knowledge annotate"
          literal: true
          description: "the knowledge-writing steps that left the template are in the distill command"
        - source: "commands/distill.md"
          pattern: 'loom knowledge sync'
          literal: true
          description: "the distill command received the step that follows a direct edit of a knowledge file"
        - source: "commands/distill.md"
          pattern: 'belongs only there'
          literal: true
          description: "the distill command received the sentence that history belongs only in the mistakes files"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: 'Conventional Commits'
          literal: true
          description: "the orchestration skill received the commit-message convention"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: 'Fable-tier work has no pinned agent type'
          literal: true
          description: "the orchestration skill received the sentence on work with no pinned agent type"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: 'codex:codex-rescue'
          literal: true
          description: "the orchestration skill received the sentence of rule 7 on codex work outside a stage"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: 'loom-hooks/_subagent-preamble.txt'
          literal: true
          description: "the orchestration skill received the sentence of rule 5 on the preamble the hook delivers"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: 'Subagents are ONE-SHOT'
          literal: true
          description: "the orchestration skill received the one-shot rule of rule 6"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: 'loom stage block <stage-id>'
          literal: true
          description: "the orchestration skill received the block sentence of rule 13, which the knowledge stage prefix does not carry"
        - source: "skills/loom-plan-writer/SKILL.md"
          pattern: 'gemini-4-carbon under the condition of astra'
          literal: true
          description: "the plan-writer skill still carries the native model choice that left rule 7"
      contracts:
        - id: ceilings-follow-the-reduced-template
          file: loom/src/orchestrator/signals/worker_core_contract_tests.rs
          test: orchestrator::signals::worker_core_contract_tests::ceilings_follow_the_reduced_template
          scenario: "asserts CLAUDE.md.template is the reduced one (one heading for rules 4 to 7, and the closing hard-stop heading), then reads, by name, the constants CLAUDE_MD_TEMPLATE_MAX_BYTES and ORCHESTRATION_SKILL_MAX_BYTES out of tests_size.rs and CLAUDE_MD_TEMPLATE_CAP and ORCHESTRATION_SKILL_CAP out of delegation_doctrine_contract_tests.rs, and asserts each is at least the measured length of its file and at most 64 above it; the test holds no byte figure for the template"
          rejects: "ceilings measured on a template that was not reduced, ceilings that keep their old slack after the text left, or a ceiling below the size of its file"
        - id: hard-stops-open-and-close-the-core
          file: loom/src/orchestrator/signals/worker_core_contract_tests.rs
          test: orchestrator::signals::worker_core_contract_tests::hard_stops_open_and_close_the_core
          scenario: "finds in CLAUDE.md.template the opening block (from the first level-2 heading that contains HARD STOPS to the next level-2 heading) and the closing block (from the line that reads HARD STOPS, AGAIN as a level-2 heading to the end of the file), lower-cases both with whitespace collapsed, and asserts each needle of the seven hard stops (git commit, git add, branch, native tools, attribution, silent failure, size limit, loom memory) occurs in each block and no heading follows the closing one"
          rejects: "a template that states the hard stops once at the top, puts the second block anywhere but last, or drops a stop from one block because a numbered rule also states it"
        - id: core-carries-no-orchestration-doctrine
          file: loom/src/orchestrator/signals/worker_core_contract_tests.rs
          test: orchestrator::signals::worker_core_contract_tests::core_carries_no_orchestration_doctrine
          scenario: "reads CLAUDE.md.template and asserts it has no table row naming a loom- agent type, none of the tier words haiku, sonnet or opus as a whole word, no end-sequence command (stage complete, stage commit, request status), no dispute command, no knowledge write command (annotate, sync, replace-section) outside KNOWLEDGE-FIRST, and that the section of rules 4 to 7 names loom-orchestration, says to load it before spawning and says a worker agent never spawns one"
          rejects: "a template that shortens the model rule and keeps one agent row or tier name, keeps the end sequence as a reminder, keeps the knowledge write steps, or drops the pointer to the skill"
        - id: every-rule-stays-whole-and-numbered
          file: loom/src/orchestrator/signals/worker_core_contract_tests.rs
          test: orchestrator::signals::worker_core_contract_tests::every_rule_stays_whole_and_numbered
          scenario: "reads CLAUDE.md.template and asserts a heading of its own for each of rules 1, 2, 3, 3b, 8, 9, 9b and 10 to 19, one heading that covers rules 4 to 7 and none for 4, 5, 6 or 7 alone, the six hard stops as list lines numbered 1 to 6 in the opening block, and one short needle in the section of each rule that stays (ExitPlanMode on 1, the skeleton-stage exception and Decompose on 2, the package-manager line and the fenced-block rule on 8, co-author on 9, git switch -c on 9b, .worktrees/ on 10, target/debug/loom on 11, personal data and /distill on 12, connection refused on 13, never redirect on 14, the quoted pre-existing sentence on 15, uv add on 16, refactor immediately on 17, Contrastive opposites on 19)"
          rejects: "a template that renumbers or drops a rule a hook or guard message cites by number, keeps rules 4 to 7 as full sections, or shortens a kept rule and loses one of its clauses"
        - id: orchestration-skill-holds-what-left-the-core
          file: loom/src/orchestrator/signals/worker_core_contract_tests.rs
          test: orchestrator::signals::worker_core_contract_tests::orchestration_skill_holds_what_left_the_core
          scenario: "reads the template and skills/loom-orchestration/SKILL.md and asserts the skill carries the four agent types with their tier words and the commit sequence, while the template carries none of them"
          rejects: "a doctrine deleted from the template with no home in the skill, or copied to the skill while the template keeps it"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Confirms on the merged tree that the reduced template and its homes hold together, that no retired string, removed name or dead hook registration survives anywhere, reads the remaining code candidates again, and checks that the full suite, lint and docs pass and reviewers found nothing open."
      stage_type: integration-verify
      skills: ["loom-rust"]
      implementers: ["claude"]
      working_dir: "."
      dependencies: ["cleanup-doctrine"]
      description: |
        Final verification of doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md (IN_PROGRESS- once running). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        LANE: Claude only. The fix worker, the sweep and the reviewers are Claude subagents; the stage starts no native worker.
        CONTEXT: read the plan (its stage sections), doc/plans/briefs/rebuild-cleanup/common.md in full (the orphan classes with their listing rules and proofs, the sections "Stage cleanup-code" and "Code the earlier plans may leave unread" with decisions C1 to C4, rule 6 on what stays, and doc/plans/briefs/rebuild-cleanup/retired-phrases.md), loom memory show --all, and the evidence files under doc/evidence/execution-rebuild/cleanup/, plan4-orphans.md among them. This stage runs at the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        BUILD AND TEST (zero tolerance; nothing is pre-existing): every acceptance command below, through the stage's gate as its signal describes it.
        STRAGGLER SWEEP, first: spawn ONE Explore subagent (model sonnet) that runs every listing rule of common.md, section "Orphan classes" (K1 to K8), over the WHOLE tree with no file set, from the program base that section computes, and reads again each candidate of the section "Code the earlier plans may leave unread", each row of plan4-orphans.md that stage cleanup-code did not delete, and the hits listed at the end of retired-phrases.md. It reports each surviving member with file and line and the output of the command that proves it: a doctrine sentence naming a removed command, flag, path or environment name; a retired phrase on any surface, in a hook message, a CLI message or a comment under loom/src, or in web/src; a sentence that tells a stage session to take a decision the daemon takes; a hook or hook arm whose trigger nothing produces; a record kind nothing writes; code whose last reader outside tests the program removed. Hand every member to ONE loom-software-engineer fix worker with the deletion rules of common.md (rules 5 and 6, decisions C1 to C4): a deletion takes every site and carries, in the same fix, the tests of the deleted item and each doctrine sentence that named it; nothing rule 6 names is touched; a hook is dead only by its trigger. The sweep checks K1 and K2 with the command scan of common.md over every surface, codex/, agy/, command-skills/ and plan-plugin/ included, and reads K3 for each environment name whose only uses are mentions. Two comments the advisor edit makes stale are members no unit owns: loom/src/commands/usage/sections/lifecycle_orientation.rs and loom-hooks/_unit_queue.sh say that loom-advisor spawns or sends Explore. What stage cleanup-code deleted is outside the bound. BOUND (decision C4): the fix worker deletes at most 200 lines in at most six non-test files in total (a test file has a path component that, once the extension is removed, equals tests, starts with tests_ or test_, or ends with _tests; loom/src/testrun is production), no registered hook script whole and no record kind; a member past the bound, or one that needs an operator decision, is recorded with loom memory note and left. A fix, for a member or a finding, that changes CLAUDE.md.template or skills/loom-orchestration/SKILL.md sets as its last step CLAUDE_MD_TEMPLATE_MAX_BYTES and ORCHESTRATION_SKILL_MAX_BYTES (loom/src/orchestrator/signals/tests_size.rs) and CLAUDE_MD_TEMPLATE_CAP and ORCHESTRATION_SKILL_CAP (delegation_doctrine_contract_tests.rs beside it) to the wc -c size of the file: a contract allows 64 bytes above it. When the fix changes a file under web/src, run cd web && bun run build and commit web/dist with it (loom/tests/web_bundle_fresh.rs). After the fix the stage completes through its gate, which executes every check once more on the final tree. HOOKS: when the sweep proves no hook and no hook arm dead, record that with the output of the rule (loom memory note "hooks: none dead ..."); when it proves one dead, record its bytes, and the hook scripts end smaller by at least that.
        CODE REVIEW, on a still tree after the fix: two parallel loom-code-reviewer subagents, no third: each unscoped round counts, and the fourth that leaves a finding open parks the stage. (1) doctrine against code: every command, flag, rule number, hook name and path that the template, the skills, the agents, the slash commands, the signals and the README name exists with that spelling in the merged tree; every sentence that left the template (doc/evidence/execution-rebuild/cleanup/template.md) is carried by its home; the seven hard stops stand in both blocks of the template; every byte-for-byte doctrine block agrees across its surfaces. (2) every language, and deletions: each rule and example this plan wrote holds for a single-package project in another language, a command example names at least three ecosystems, no rule is argued from one toolchain, and the template names no tool only some projects use apart from the package-manager line of rule 8 and the docs root of rule 1, which stand as questions to the operator and are no finding; every string of a "Retired strings" block of the four text workers' evidence files is in doctrine.retired.txt and in RETIRED_PHRASES (loom/src/orchestrator/signals/tests_doctrine_blocks.rs), or pins.md gives the reason it was dropped; each deleted sentence, test or item is gone from every site, each pin test still asserts its sentence where it now lives, and nothing a session outside a loom plan, an integration-verify session or a knowledge stage session needs to delegate by itself went with it. Fix or dispute every finding; never defer one.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>; leave the rest pending.
        FUNCTIONAL: the template is installed from the binary's embedded copy, and the tests read the same embedded file; the install test checks its first line only (loom/src/assets/mod.rs), so the byte bound and the contracts over the embedded text are what prove the reduced file. Run cargo run --quiet --manifest-path loom/Cargo.toml -- --help once to confirm the worktree's binary starts. LINE COUNT (no acceptance entry: the plan reports lines added and deleted outside tests, and no size bar binds it). From the worktree root run: base=$(git log --first-parent --merges --reverse -E --grep='^Merge loom/(cleanup-code|cleanup-doctrine) into' --format=%P | head -1 | cut -d' ' -f1); git diff --no-renames --numstat "$base" HEAD -- loom/src loom/tests loom-hooks web/src skills agents commands command-skills codex agy plan-plugin CLAUDE.md.template AGENTS.md.template README.md | awk -F'\t' '$1!="-"{n=split($3,p,"/");t=0;for(i=1;i<=n;i++){c=p[i];sub(/\.[^.]*$/,"",c);if(c ~ /[.]test$/)t=1;if((c=="tests"||c ~ /^tests_/||c ~ /^test_/||c ~ /_tests$/)&&c!="impact_tests"&&c!="wiring_tests"&&c!="zero_tests")t=1} if(t){ta+=$1;td+=$2}else{a+=$1;d+=$2}} END{print "outside tests: added",a+0,"deleted",d+0,"| tests: added",ta+0,"deleted",td+0}'. The pattern names this plan's two standard stages only: earlier plans merged stages named doctrine, integration-verify and knowledge-distill. For the figure of one stage run the same over that stage's merge commit against its first parent. Record both numbers with loom memory note and state them in your final message.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file contradicted by the tree: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
          stdout_contains: ["ceilings_follow_the_reduced_template ... ok", "hard_stops_open_and_close_the_core ... ok", "core_carries_no_orchestration_doctrine ... ok", "every_rule_stays_whole_and_numbered ... ok", "orchestration_skill_holds_what_left_the_core ... ok", "unread_items_are_gone_from_the_source ... ok", "review_records_carry_no_behaviour_map ... ok", "web_job_phases_are_the_phases_the_daemon_writes ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cd web && node_modules/.bin/vitest run"
          timeout_secs: 900
          description: "the whole web suite: the fix worker may change web source, and cleanup-code did"
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/web-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir > /dev/null && diff -r -x .source-hash "$d" dist && rm -rf "$d"'
          timeout_secs: 600
          description: "web/dist is what the merged web source builds"
        - command: |
            P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(cleanup-code|cleanup-doctrine) into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }
            files=$(git diff --no-renames --name-only --diff-filter=AM "$P^1" -- '*.md' ':!doc/plans' ':!loom/tests/fixtures') && test -n "$files" || { echo "no list of changed files"; exit 1; }
            out=$(printf '%s\n' "$files" | xargs web/node_modules/.bin/markdownlint-cli2 2>&1); rc=$?
            printf '%s\n' "$out"; test $rc -eq 0 && printf '%s\n' "$out" | rg -q 'markdownlint-cli2 v'
          description: "every markdown file the plan changed passes the linter the pre-push hook runs; a file the plan did not touch is not judged here"
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; gone=$(git diff --no-renames --diff-filter=D --name-only "$B^1" --) && test -n "$gone" || { echo "no list of deleted paths"; exit 1; }; printf "%s\n" "$gone" | while read -r p; do case "$p" in doc/*) continue;; */*) ;; *) continue;; esac; rg -n -F -e "$p" CLAUDE.md.template AGENTS.md.template README.md skills agents commands command-skills codex agy plan-plugin loom-hooks web/src loom/src/orchestrator/signals; test $? -eq 1 || exit 1; done'
          description: "class K3, from git: no doctrine surface, hook or web source names a path the program deleted"
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; names=$(git grep -ohwE "LOOM_[A-Z0-9_]+" "$B^1" -- loom/src loom-hooks) && test -n "$names" || { echo "no list of environment names"; exit 1; }; printf "%s\n" "$names" | sort -u | while read -r n; do rg -w --no-filename -e "$n" -g "!**/tests/**" -g "!**/tests.rs" -g "!**/tests_*" -g "!**/test_*" -g "!**/*_tests.rs" -g "!loom/src/orchestrator/signals/**" loom/src loom-hooks | rg -qv "^[[:space:]]*(#|//)" && continue; rg -n -w -e "$n" -g "!loom-hooks/tests/**" -g "!**/*_tests.rs" -g "!**/tests_*" CLAUDE.md.template AGENTS.md.template README.md skills agents commands command-skills codex agy plan-plugin loom-hooks web/src loom/src/orchestrator/signals; test $? -eq 1 || exit 1; done'
          description: "class K3, from git: no doctrine surface names an environment name the program removed; a mention in signal text, a test or a comment does not make a name live"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(cleanup-code|cleanup-doctrine) into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; old=$(git cat-file -s "$P^1:CLAUDE.md.template") || exit 1; new=$(wc -c < CLAUDE.md.template); echo "$old -> $new"; test "$new" -lt "$old"'
          description: "from git: the template is smaller than before the plan; no byte bound is set"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(cleanup-code|cleanup-doctrine) into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; old=$(git ls-tree -r -l "$P^1" -- CLAUDE.md.template skills/loom-orchestration | awk ''{s+=$4} END{print s+0}''); new=$(cat CLAUDE.md.template skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/*.md | wc -c); echo "$old -> $new"; test "$new" -lt "$old"'
          description: "from git: the template and the orchestration skill directory together are smaller than before the plan"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(cleanup-code|cleanup-doctrine) into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; for f in AGENTS.md.template loom-hooks/_subagent-preamble.txt agents/*.md; do old=$(git cat-file -s "$P^1:$f") || { echo "$f is new"; exit 1; }; test "$(wc -c < "$f")" -le "$old" || { echo "$f grew"; exit 1; }; done'
          description: "from git: the Codex template, the subagent preamble and each agent body are no larger than before the plan"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(cleanup-code|cleanup-doctrine) into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; old=$(git ls-tree -l "$P^1" -- loom-hooks/ | awk ''$5 ~ /[.]sh$/ {s+=$4} END{print s+0}''); new=$(cat loom-hooks/*.sh | wc -c); echo "$old -> $new"; test "$new" -le "$old"'
          description: "from git: the hook scripts together are no larger than before the plan"
        - command: 'for p in loom-hooks/*; do test -f "$p" || continue; f="${p##*/}"; case "$f" in git-pre-commit-hook.sh|git-reference-transaction-hook.sh) continue;; esac; rg -qF "loom-hooks/$f" loom/src/fs/permissions/constants.rs || { echo "$f is not embedded"; exit 1; }; done'
          description: "class K6: every file directly under loom-hooks is named in the embedded hook table"
        - command: 'rg -o "loom-hooks/[A-Za-z0-9_.-]+" loom/src/fs/permissions/constants.rs | sort -u | while read -r p; do test -e "$p" || { echo "$p is embedded and missing"; exit 1; }; done'
          description: "class K6: every embedded hook file exists"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(cleanup-code|cleanup-doctrine) into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; old=$(git ls-tree -r -l "$P^1" -- skills/loom-orchestration | awk ''{s+=$4} END{print s+0}''); new=$(cat skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/*.md | wc -c); echo "$old -> $new"; test "$new" -le "$((old + 2600))"'
          description: "from git: the orchestration skill directory grew by at most the 2,600 bytes the received sentences and two headings can explain"
        - command: |
            P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(cleanup-code|cleanup-doctrine) into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }
            strip() { awk '/^### 4-7[.]|^### [4567][.] |^### 1[23][.] |^## HARD STOPS, AGAIN/{s=1;next} /^### |^## |^---$/{s=0} /^[*][*]E[.] Cheapest/ || /^A worker breaks four more/{k=1;next} k{k=0; if(!NF) next} /^[*][*]F[.] /{sub(/ The same mistake made twice goes to .*$/, "")} !s'; }
            old=$(git show "$P^1:CLAUDE.md.template" | strip); new=$(strip < CLAUDE.md.template)
            test -n "$old" && test "$old" = "$new" || { echo "a kept line of the template changed"; exit 1; }
          description: "from git: outside rules 4 to 7, 12 and 13, discipline E, the last sentence of discipline F and the two hard-stop additions, every line of the template, blank ones included, is the one before the plan"
        - command: 'for f in credential-guard.sh worktree-file-guard.sh plans-path-guard.sh spawn-guard.sh subagent-start.sh subagent-stop.sh no-preexisting-failures.sh stage-terminal-guard.sh loom-relay.sh loom-relay-stop.sh post-tool-use.sh session-start.sh knowledge-orient.sh read-guard.sh; do test -f "loom-hooks/$f" || { echo "$f is gone"; exit 1; }; done'
          description: "no hook this plan keeps was deleted: the guards, the spawn guard, the lifecycle and relay hooks, the hooks that state a rule where it is broken"
        - command: 'rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt -g "!skills/loom-plan-writer/references/converting-worker-tables.md" -g "!loom/tests/fixtures/**" CLAUDE.md.template AGENTS.md.template README.md skills agents commands command-skills codex agy plan-plugin loom-hooks loom/src loom/tests web/src'
          exit_code: 1
          description: "no retired string survives on a doctrine surface, in loom's source, its hooks, its tests outside fixtures or the web source"
      wiring:
        - source: "CLAUDE.md.template"
          pattern: "HARD STOPS, AGAIN"
          literal: true
          description: "the merged template closes with the hard stops stated a second time"
        - source: "skills/loom-orchestration/SKILL.md"
          pattern: "## Outside a daemon-run stage"
          literal: true
          description: "the merged orchestration skill keeps what a session outside a loom plan needs"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records what this plan changed about the template, the homes of its rules and the pin tests in the knowledge base, corrects the pages the cleanup made stale, and checks the README against the merged tree."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; check the user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; keep code spot-reads narrow.
        START with loom memory pending --group (corrections, mistakes, decisions, other); read the plan's stage sections, doc/plans/briefs/rebuild-cleanup/common.md and the knowledge sections they touch.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; read each command's output to confirm the heading matched. Pages this plan makes stale: patterns/doctrine-cross-surface.md (its sentence that the template and skill ceilings are budgets with headroom, since each now equals the measured size, and the block-table rows of a block this plan moved or rewrote; the page states no byte figure for those ceilings), conventions/guidance-channels-and-plugin-scope.md (what the template carries and what reaches a subagent), concerns/agent-rule-bending-hardening.md (the hard-stop table), architecture/verification-v2-gates.md (replace the section "Review Gate: Rounds and Coverage" in place: the gate compares the digest of each file's bytes, so an edit of comments or blank lines makes the file due again; only unprotected markdown is exempt; ReviewRound refuses a record that carries the removed key), and entry-points/hooks.md (the registration counts) only when integration-verify deleted a hook. No acceptance command finds a page that names a template rule as the home of a text that moved: list them with rg -n "(CLAUDE.md|[Tt]emplate).{0,12}Rules? (4|5|6|7|12|13)([^0-9]|$)" doc/loom/knowledge -g "!**/mistakes/**" -g "!**/mistakes.md", read each hit against the merged template, and correct the false ones (at a70818d95: patterns/subagent-hierarchy.md, architecture/hook-system.md, architecture/knowledge-hierarchy.md, concerns/code-quality-and-hook-debt.md, concerns/stage-throughput-followups.md and others that stay true). Mistakes entries stay: they are history.
        DELETED PATHS AND RETIRED STRINGS: no knowledge page outside mistakes.md and the mistakes/ topics may name a path the program deleted or carry a string of doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt. Two acceptance commands below list each such line; rewrite each section they name to the current truth with replace-section.
        Then curate, current truth only outside the mistakes files: what the template holds after this plan (no byte bound; the two hard-stop blocks; the one section for rules 4 to 7; the pointer of rule 12 to the distill command), the home of each rule that left it, the heading of the orchestration skill for sessions outside a daemon-run stage, how the pin tests and the retired-phrase ledger follow a moved sentence, and the orphan classes with their listing rules as a reusable pattern for a deletion plan. Record under concerns the table of common.md, section "Recorded mistakes as checks" (which classes were tested and why none became a check), what stage cleanup-code deleted (in one line, with the older review rounds the new binary refuses), every member integration-verify recorded as left for an operator decision, what the sweep found about hooks, the line counts integration-verify recorded, the two operator questions of the template evidence file (the package-manager line of rule 8, the docs root of rule 1), whether loom-advisor keeps the Agent tool and its place in the queue guard's exempt list now that its body spawns nothing, the lead engineer's limit of three subagents as a question to the operator, and what the program leaves open. TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger ones via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link and loom knowledge annotate --blurb for a new topic. Prefer folding a finding into an existing topic.
        DOCS: correct any README line the merged tree contradicts. Lint README.md and every knowledge page you changed with web/node_modules/.bin/markdownlint-cli2 WITHOUT --fix; a non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "web/node_modules/.bin/markdownlint-cli2 README.md"
        - "web/node_modules/.bin/markdownlint-cli2 README.md 2>&1 | rg -q 'markdownlint-cli2 v'"
        - command: |
            P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(cleanup-code|cleanup-doctrine) into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }
            files=$(git diff --no-renames --name-only --diff-filter=AM "$P^1" -- 'doc/loom/knowledge/*.md' 'README.md') && test -n "$files" || { echo "no list of changed files"; exit 1; }
            out=$(printf '%s\n' "$files" | xargs web/node_modules/.bin/markdownlint-cli2 2>&1); rc=$?
            printf '%s\n' "$out"; test $rc -eq 0 && printf '%s\n' "$out" | rg -q 'markdownlint-cli2 v'
          description: "every knowledge page the plan changed passes the linter the pre-push hook runs"
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; gone=$(git diff --no-renames --diff-filter=D --name-only "$B^1" --) && test -n "$gone" || { echo "no list of deleted paths"; exit 1; }; printf "%s\n" "$gone" | while read -r p; do case "$p" in doc/*) continue;; */*) ;; *) continue;; esac; rg -n -F -e "$p" -g "!**/mistakes/**" -g "!**/mistakes.md" doc/loom/knowledge; test $? -eq 1 || exit 1; done'
          description: "class K10, from git: no knowledge page outside the mistakes files names a path the program deleted"
        - command: 'rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt -g "!**/mistakes/**" -g "!**/mistakes.md" doc/loom/knowledge'
          exit_code: 1
          description: "no knowledge page outside the mistakes files carries a retired string"
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-23: Claude opus, Codex gpt-6.3-astra, Agy gemini-4-carbon-high; 1 round, review addressed
