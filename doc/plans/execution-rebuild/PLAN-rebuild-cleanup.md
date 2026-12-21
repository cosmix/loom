# Plan: Rebuild Cleanup

Implements: none

## Overview

Fifth and last plan of the execution rebuild (`doc/plans/execution-rebuild/index.md`, section "5. Cleanup"). Plans 1 to 4 add a gate that executes what failed, a daemon that runs the tail, compiled plans and daemon-decided spawning. Each leaves text written for a model that scheduled, waited and routed by itself. This plan deletes it, and takes out of the user-level template what tells a session how to orchestrate a stage or curate knowledge. No byte bound is set for the template (operator's decision of 2026-12-20): every rule a session obeys keeps its wording, and the file's size is whatever that content needs. Measured at 30ecfcef1 the edit leaves 13,259 B of 21,276 B; the template is loaded whole by every session and every subagent, so each carries about 2,000 tokens less. Orchestration doctrine stays in the orchestration skill and the stage signal, where a session that spawns loads it. Sessions outside loom plans load the same reduced template. The plan adds no execution behaviour and no check.

Nothing is deleted from a list frozen when the plan was written. Each class of orphan has a rule that lists its members on the tree the stage runs on, and a proof that none remains (`doc/plans/briefs/rebuild-cleanup/common.md`, section "Orphan classes"). A class a command decides is proved by that command, from git and the tree alone, in `integration-verify` or `knowledge-distill`. A class that needs a judgement is derived by the worker that owns the files, recorded with its proof under `doc/evidence/execution-rebuild/cleanup/`, and derived again over the whole tree by one subagent of `integration-verify`.

Depth 1, width 1: one implementation stage, then `integration-verify` and `knowledge-distill`. `loom run -p 1` runs it.

The plan was written on 2026-12-20 at commit 3d7d3271f, before plans 1 to 4 ran. Every statement about the repository below was read at that commit unless it says otherwise, or is written as a condition. `CLAUDE.md.template`, `README.md` and `loom/src/plan_stats/build.rs` changed after it and were read again at 30ecfcef1: the template gained 7 B in one sentence of rule 7, which leaves it with rules 4 to 7, so the six edits apply as written and leave the same text.

## Goals

- `CLAUDE.md.template` is smaller than before the plan, under no byte bound set in advance. It states the hard stops a worker can break first and again last, carries no sentence that tells a session how to schedule, wait or route in a stage or how to curate knowledge, and keeps every other rule word for word. Every rule number another surface cites still resolves in it.
- Every sentence that left the template has a home that carries it: the orchestration skill, the stage signal, the subagent preamble or `commands/distill.md`. Nothing is dropped.
- No doctrine surface names a command, flag, path or environment name the program removed, and no surface keeps a sentence a doctrine stage of plans 1 to 4 retired.
- The orchestration skill tells a daemon-run stage session nothing the daemon decides, and keeps what a session outside a loom plan needs to delegate by itself.
- `CLAUDE.md.template` is smaller than before the plan, and so are `CLAUDE.md.template` and `skills/loom-orchestration/` together. No surface a worker loads grew: `AGENTS.md.template`, the subagent preamble, the agent bodies. The hook scripts together are no larger, and smaller by each hook or arm proved dead.
- Doctrine text this plan writes holds for a project in any language: an example of a command is given for at least three ecosystems wherever one is given. Two lines the template keeps name what only some projects have; they are put to the operator as questions and left as they are.
- The plan deletes the mechanisms it replaces: the orchestration and curation sections of the user-level template (Rules 4 to 7, discipline E, the curation mechanics of Rule 12, the dispute mechanics of Rule 13), which one pointer section and their homes replace; the contract `core-carries-no-orchestration-doctrine` proves them gone, and the listing rules of the orphan classes prove nothing the program orphaned remains. It reports lines added and deleted outside tests, per stage, and no size bar binds it (operator's decision of 2026-12-20). Estimated at 3d7d3271f: about 40 lines added against about 65 deleted; `integration-verify` measures the real numbers. Per stage: `cleanup-doctrine` about 40 added (11 of them in the template, the rest the sentences its homes receive) against about 65 deleted, before any member of classes K1 to K5 is counted; `integration-verify` adds none and deletes what its sweep proves dead, at most 200 lines (decision C4); `knowledge-distill` changes knowledge pages only. The evidence files under `doc/evidence/execution-rebuild/cleanup/` add about 300 lines of record beside that.

## Before this plan runs

1. `PLAN-agy-support` and plans 1 to 4 of the program (`PLAN-tail-and-shape`, `PLAN-verification-core`, `PLAN-compiled-plans`, `PLAN-native-units-and-admission`) are done, and the operator has installed the result and restarted the daemon. A stage session and the gate run the installed loom, hooks and skills.
2. The units of this plan stand in its YAML behind a marker, because the binary that verified the plan when it was written rejects the key. From the start of every line that carries it, after the indentation, remove the marker `#after-plan-3#` together with the one space after it. Then `rg -c '^\s*#after-plan-[0-9]# ' doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md || echo 0` prints 0. The plan has no dependency deeper than two, so it carries no line behind the marker of plan 1.
3. Run `loom plan verify --strict doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md` with the installed binary. For every claim it reports unresolved (a backticked path in the plan's prose or a brief that neither exists in the tree nor is owned by a unit), read the brief's code map again against the tree and correct the unit or the brief. A path an earlier plan deleted is named in words, without backticks. Two units of the stage may not own overlapping entries, and overlap is decided on the text of the entries: keep a file out of a directory another unit owns by glob.
4. Bring the owned paths up to the tree. `fd -t f -d 1 . loom/src/orchestrator/signals` lists the top-level files of the signal directory: each one no unit names goes to `pins` when it is a test that reads a template, a skill, an agent body or the preamble (the doctrine contract files of plans 2 to 4 are such files), and to `signal-text` otherwise.
5. Read the briefs again against the tree: each names what it read at 3d7d3271f, and each tells its worker to read every range again. A brief whose anchor no longer exists is corrected before the run.
6. Read `doc/evidence/execution-rebuild/cleanup/plan4-orphans.md`, which plan 4's doctrine stage writes, and the candidates of common.md, section "Code the earlier plans may leave unread", against the tree. Count what the checks prove unread, in non-test files: when it is more than 200 lines, or sits in more than six files, or includes a whole registered hook script or a record kind, add a stage `cleanup-code` that `cleanup-doctrine` depends on, with a contract on that code and decisions C1 to C4 of common.md. Below those bounds the straggler sweep of `integration-verify` decides the candidates and its fix worker deletes them.
7. Commit the plan and its briefs: `doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md` and `doc/plans/briefs/rebuild-cleanup/`. `loom run` refuses a plan that is not committed.
8. The plan was verified with `loom plan verify --strict` only, because another plan was running in the checkout when it was written. A dry run from a host shell and a pressure round remain to do.
9. After the plan merges, the operator installs the changed template, skills, agents and hooks. The installed template is every session's instruction file from then on.

## Decisions

The settled decisions of every stage are in `doc/plans/briefs/rebuild-cleanup/common.md`. Every brief starts from it.

YAML is authoritative where the prose and the YAML differ.

Departures from the shape the program's section proposed, each forced by the tree at 3d7d3271f and each listed in common.md, section "Added by the authors", for the operator to strike:

- **No inventory stage.** A version 2 standard stage needs a contract proved red, and an inventory writes no behaviour; a knowledge stage commits knowledge files only; an acceptance command may not read a path under the plans directory. The members are derived inside the stage that deletes them, by the rule of their class.
- **One doctrine stage.** The tests that pin doctrine read several surfaces at once: one file holds the byte ceilings of the template and of the orchestration skill, another reads the template, the skill and the signal prefixes. Two stages side by side cannot own one test file.
- **No stage for code.** No sheet of plans 1 to 4 names code that is certain to be unread; each names candidates with the check that decides them after the merge. A stage needs a contract that is red at its base, and a deletion nobody can name today has none. Step 6 above adds the stage when the merged tree calls for it.
- **No checks stage.** No class of recorded mistake passes the operator's rule D5.5. The program's acceptance line on added checks therefore binds nothing here.
- **The size checks** set no number in advance: the template is smaller than before the plan, and so is what a move between the template and the skill cannot inflate, their sum.
- **Nothing is dropped from the template.** A sentence stays word for word or moves to a home; "Notes for the operator" lists what moves and where.

## Notes for the operator

No byte bound is set for the template (operator's decision of 2026-12-20: no limit is imposed arbitrarily). Its size is whatever its content needs: measured at 30ecfcef1, 13,259 B after the six edits of the template brief (`doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/template.md`) against 21,276 B before (both at 30ecfcef1). The tests pin the measured size; acceptance requires that the file is smaller than before the plan and names no figure.

**What moves, and where.** Only what tells a session how to orchestrate a stage or how to curate knowledge.

| Leaves the template | Home |
| --- | --- |
| Rule 4: the end sequence, when to commit, the host-job states, the commit-message convention | the stage signal's exit block and the orchestration skill, Rule 4 |
| Rule 5: what a subagent may run | the subagent preamble, which reaches every typed subagent, and the orchestration skill |
| Rules 6 and 7: subagents, the agent table, tiers, lanes, the delegation test | the orchestration skill |
| Discipline E: the cheapest capable agent | the orchestration skill, Rule 7 |
| Rule 12: the tier paragraph, "Current truth only", the write steps, the knowledge-distill row, the receipts sentence | `commands/distill.md` |
| Rule 13: disputing and blocking in a stage | the stage signal's exit block and the orchestration skill |

In their place the template carries one section, `### 4-7.`, of four paragraphs: where rules 4 to 7 live, when to load the orchestration skill, who spawns (only a stage's main agent, or a lead engineer it spawned; a worker agent never spawns one), the two git prohibitions a worker can break, and rule 7's first line on checking skills and agents first, which stays word for word. Rule 12 keeps what to record, the personal-data rule and the stale-knowledge rule with the two rows a session outside a knowledge stage acts on. Rule 13 keeps the rule, its examples and its stop words.

**What stays, word for word.** The preface, the six numbered hard stops, KNOWLEDGE-FIRST, disciplines A to D and F, rules 1, 2, 3, 3b, 8, 9, 9b, 10, 11, 14, 15, 16, 17, 18 and 19 with its table, and the closing banner.

**What is added.** A paragraph after the six hard stops that names four more a worker breaks as easily (native tools, attribution, silent failure, size limits) with the two git prohibitions, and a closing block that restates the stops: the program's decision that they stand first and again last.

**What is dropped because something else holds it.** Nothing. Every sentence of the template is in the reduced file or in the home the table names.

**Kept against the program's delete list.** The program's decision D5.3 still lists two deletions this plan does not make: Rule 19's table beyond a pointer, and KNOWLEDGE-FIRST beyond the lookup commands. Both stay whole. No worker loads the technical-writing skill, where the table would go, and a pointer loses the six kinds the table names. KNOWLEDGE-FIRST is held equal to the stage signal's constant by a test; its first two paragraphs (498 B) are also carried by the hook `knowledge-orient.sh`, the stage signal and the subagent preamble. Striking this paragraph moves the table (1,042 B) to the technical-writing skill and removes those two paragraphs, with the test replaced.

**Questions.** Two lines stay as they are and name what only some projects have, on a surface every project loads. Each may stay, move to a project-level file, or be reworded; an answer is an edit of the template brief.

1. Rule 8: "Package managers: `uv`, `bun`/`bunx` — never `npm`, `pip`."
2. Rule 1 and hard stop 1 name `doc/plans/` as the only location of a plan file, and a project may configure another docs root.

**Planned edits of frozen tests.** The contract tests of the earlier plans are ordinary tests once those plans have merged. The unit `pins` makes every edit below, and each edit of an assertion raises a test-integrity event the stage disputes as expected.

| Test | Asserts | After this plan | Owner |
| --- | --- | --- | --- |
| Plan 1, `tail_shape_doctrine_contract_tests.rs`, contract `delegation-surfaces-state-one-worker-per-piece` | `one worker per independent piece`, case-insensitive | asserted on the orchestration skill only | `pins` |
| Same file, contract `floor-lanes-name-luna-and-helium-with-a-stated-reason` | `gpt-6-luna for mechanical work only`; `when the lower tiers fail or on explicit request` | asserted on the orchestration skill while plan 4's doctrine keeps the sentence there; deleted from the test with the sentence otherwise | `pins` |
| Same file, contract `dispute-doctrine-waits-once-for-filing-and-verdict` | `reports a refused filing with the command to rerun` | asserted on the orchestration skill and the signal prefixes only | `pins` |
| Same file, contract `plan-writer-states-shape-and-worker-rules` | `A skeleton stage of a plan is the one exception`, in rule 2 | unchanged: rule 2 stays whole under its heading | `pins` |
| Same file, contracts `gate-doctrine-agrees-on-every-surface` and the retired lists of the others | phrases that must be absent | unchanged: the template carries none | `pins` |
| `tests_commit_timing.rs` | "commits happen ONLY as the final step of the stage", exactly once; the end-sequence commands | asserted on the orchestration skill and the signal prefixes | `pins` |
| `loom/src/codex/limits_contract_tests.rs` | the agent-table row with `--model <tier>` and the deadline | asserted on the orchestration skill | `pins` |
| `allocation_contract_tests.rs`, `delegation_doctrine_contract_tests.rs`, `agy_doctrine_contract_tests.rs` | the lead's row, "share a design decision", "never sweeps the codebase itself", the agy model names | asserted on the orchestration skill and the other surfaces they already read | `pins` |
| `tests_guidance_manifest.rs` | 40 frozen lines, 21 of them `### <n>.` headings | the headings of rules 4, 5, 6 and 7 and the lines inside those rules name their home in `RELOCATIONS`; the heading `### 4-7.` is new; the counts follow; every other frozen line stays | `pins` |
| `tests_doctrine_prefixes.rs` | the template's KNOWLEDGE-FIRST equals the signal's constant | unchanged: the section stays byte for byte | `pins` |
| Plan 1, same file, contract `floor-lanes-name-luna-and-helium-with-a-stated-reason`, the halves that read other surfaces | in the plan-writer skill `codex luna`, `agy helium`, `(why: <reason>)`; in the plan-writer skill, the orchestration skill and `references/codex-implementers.md` `luna, terra, sol, astra` and `one rung up` | a needle whose sentence a unit deletes as class K5 (the Tier-cell text once plan 3 has units; the ladder a session applied once plan 4 applies it) leaves the test with the sentence and joins the retired strings; a needle whose sentence stays is asserted where it now is | `pins` |
| Plan 1, same file, contracts `plan-writer-states-shape-and-worker-rules` and `acceptance-doctrine-scopes-standard-stages-and-gives-three-ecosystems`, the halves that read the plan-writer skill and `references/verification-rules.md` | the shape rule, the worker rule, `skeleton stage`, `dependency_why`, the scoped-acceptance sentences, commands in three ecosystems | stay: plan-author guidance is no member; the rule of the row above where a unit deleted one | `pins` |
| Plan 4, `native_units_doctrine_contract_tests.rs` | "spawn what the queue names, as named", "loom subagents watch --queue", "loom subagents start --unit-id <id> --brief <path>", "the daemon starts each native unit", "1500 s deadline", "one rung up", "gpt-6-luna for mechanical work only" required on the template; `--model <tier>` absent | the seven are asserted on the orchestration skill only (the last while plan 4's doctrine keeps it there); the absence stays | `pins` |
| Plan 3, `compiled_plans_doctrine_contract_tests.rs` | no template needle; needles on skill and signal surfaces | a needle whose sentence a unit of this stage deleted or moved follows it | `pins` |
| Plan 2, `verification_core_doctrine_contract_tests.rs`, contract `worker-test-runs-use-loom-test-on-every-surface` | `loom test -- <command>` required on the template, in rule 5; `test their code and module` absent | the template leaves the contract's list of surfaces for the needle, because rule 5 reaches a subagent through the preamble; the preamble, the stable prefix, the native prompt, `AGENTS.md.template`, the orchestration skill, the README and the testing skill stay asserted; the absence stays on the template | `pins` |
| Same file, the other six contracts | the preamble block at most 765 B; on the orchestration skill `due for review`, `every changed file is covered by`, `exclusive: true`, `ceilings.check_commands` and the sentences on setup per criterion, on integration-verify checks one at a time and on the uncounted slot wait; on the signal's Review Gate section `due for review` | unchanged: the units keep those sentences, which say how the gate behaves and how a fix is reviewed; a needle whose sentence a unit moved follows it | `pins` |

## Execution Diagram

```mermaid
graph LR
    CD[cleanup-doctrine] --> IV[integration-verify]
    IV --> KD[knowledge-distill]
```

`cleanup-doctrine`, then `integration-verify`, then `knowledge-distill`.

## Environment inventory

| Need | Stages | State |
| --- | --- | --- |
| crates.io for `cargo` builds | `cleanup-doctrine`, `integration-verify` | allowed (`sandbox.network.allowed_domains`) |
| The installed packages under web/ for `markdownlint-cli2` | `cleanup-doctrine`, `knowledge-distill` | provisioned (`loom.provision`, `bun install --frozen-lockfile --ignore-scripts`) |
| The repository's commit hooks (`cargo fmt`, the maintainability limits) | every stage | each stage's acceptance runs them |
| Read-only git history in the gate (`git log`, `git diff`, `git grep`, `git ls-tree`, `git cat-file`) | every stage | a command confined to a linked worktree reads the repository's git metadata read-only (`loom/src/verify/criteria/confine_git.rs` at 3d7d3271f); the commands were run under `sh` at that commit. Two limits: a criterion that names git is never served from the pass cache, so each such criterion executes on every gate job that selects it; and a provisioning command gets no git metadata, so no `loom.provision` entry of this plan runs git |
| Unix sockets, credentials, host daemons | none | not needed |

## Stages

### Stage: cleanup-doctrine (the template, and the doctrine the daemon made unread)

Purpose. Take the orchestration and curation mechanics out of `CLAUDE.md.template` (decisions T1 to T4 of common.md), give every sentence that left it a home, delete from every doctrine surface the members of classes K1 to K5 (commands, flags and names the program removed; phrases the earlier doctrine stages retired; sentences that tell a stage session to take a decision the daemon takes), and move every test needle to where its sentence now lives (T6). It sets the byte ceilings to the measured sizes and writes the list of retired strings.

Why one stage. It is the only implementation stage, so no dependency question arises. It cannot be cut into stages side by side: the pin tests read several surfaces at once (common.md, section "Added by the authors"), and a literal block shared across surfaces changes on every surface in one stage.

Units. Their owned paths are disjoint and stand in the YAML. No worker is estimated above about 30 minutes; the stage holds six.

- `template`: the six edits of its brief (13,259 B of 21,276 B when made at 30ecfcef1), the sentences of plans 1 to 4 placed, and for each home the list of what it must receive. About 20 minutes.
- `orchestration-skill`: receives what left the template, puts what a session outside a loom plan needs under one heading, deletes class K5. About 25 minutes.
- `surfaces`: sweeps the plan-writer skill, three other skills, the agent bodies, the slash commands and the README for classes K1 to K5; receives the knowledge curation steps in the distill command. About 30 minutes.
- `signal-text`: sweeps the signal text for classes K1 to K5 and deletes the code that only served a deleted sentence, with its tests. About 30 minutes.
- `ceilings`, after those four: the start sizes, the size constants set to the measured sizes, the command minimums. About 12 minutes.
- `pins`, after `ceilings`: every test needle moved to where its sentence now lives, the frozen-line manifest, the retired-phrase ledger and the retired list. About 30 minutes.

`ceilings` is on the floor lane `agy helium`; `template` and `surfaces` are on `agy neon` and the other three on `codex sol`, all at effort high. The five above the floor are there for the reason each unit states: each decides, per sentence or per test needle, what the tree at the stage base requires, and no brief can list those sentences today.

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

Estimated critical path: about 115 minutes, above the 90-minute target. The chain that sets it is the slowest text unit (`surfaces` or `signal-text`, about 30 minutes), then `ceilings` (about 12), then `pins` (about 30): 72 minutes of work in sequence, then the logic probe and one review round about 20, one fix round with the ceilings set again about 10, the gate and completion about 15. `ceilings` and `pins` cannot start earlier: they measure and follow what the four text units wrote. The stage cannot be cut into two stages side by side, because one test file would then have two owners: `loom/src/orchestrator/signals/tests_size.rs` and `delegation_doctrine_contract_tests.rs` each hold the byte ceiling of the template and of the orchestration skill; `tests_commit_timing.rs` asserts on the template, the skill and the four signal prefixes; `allocation_contract_tests.rs` and `agy_doctrine_contract_tests.rs` assert on the template, the skills, an agent body and the README. Cutting it into two stages in sequence (text, then pins) would add a second contract session, review and gate to the same chain.

Install. The changed assets take effect for later runs only after the operator installs them once this plan has merged. The session of this stage reads the installed template, which is the one this stage replaces; the stage installs nothing.

### integration-verify

**Stage type: bookend.** It runs on the merged tree. Its acceptance is the repository's full gate (every Rust test target, the doc tests, the lint with warnings as errors, the formatter, the documentation build) and the proofs of common.md, section "Orphan classes", none of which reads a file a worker of this plan wrote, apart from the retired list:

- no doctrine surface, hook or web source names a path the program deleted (from git);
- no doctrine surface names an environment name the program removed (from git);
- the template is smaller than before the plan, and so are the template and the orchestration skill directory together; `AGENTS.md.template`, the preamble and each agent body are no larger; the hook scripts together are no larger (all from git);
- every file under `loom-hooks/` is embedded and every embedded hook file exists;
- the retired list of `cleanup-doctrine` matches nothing on any doctrine surface, in loom's source, its hooks, its tests outside fixtures, or the web source;
- the five contracts of `cleanup-doctrine` and the doctrine contracts of plans 1 to 4 pass in the full suite.

One `Explore` subagent runs every listing rule of the orphan classes again over the whole tree, with no file set, before the review. A member it finds is a straggler outside every unit's files, or one of the code candidates the earlier plans named; the stage's fix worker deletes it by decisions C1 to C4, with every sentence and test that named it. When the sweep proves no hook and no hook arm dead, the stage records that with the output of the rule. The stage measures the plan's lines added and deleted outside tests, records both numbers with `loom memory` and states them in its final message; the figure is a report and no bar.

Reviewers run in parallel: doctrine against code (every command, flag, rule number and path a surface names exists in the merged tree; every sentence that left the template is in its home; the hard stops stand in both blocks); every language (each rule and example this plan wrote holds for a project in another language, with three ecosystems wherever a command is shown); deletions (each deleted item is gone from every site, and nothing a session outside a loom plan needs went with it).

### knowledge-distill

**Stage type: bookend.** It curates the stage memories into `doc/loom/knowledge/`, applying every `stale-knowledge:` memory first. Pages this plan makes stale, read at 8f5690c0c: `patterns/doctrine-cross-surface.md` (its sentence that the template and skill ceilings are budgets with headroom, since this plan sets each to the measured size, and the rows of its block table for a block this plan moved or rewrote; the page states no byte figure for those two ceilings and sends the reader to the constants), `conventions/guidance-channels-and-plugin-scope.md` (what the template carries and what reaches a subagent), `concerns/agent-rule-bending-hardening.md` (the hard-stop table), and `entry-points/hooks.md` (the registration counts) only when `integration-verify` deleted a hook. It records the table of common.md, section "Recorded mistakes as checks", under concerns, and what the program leaves open. Its acceptance also proves, from git, that no knowledge page outside the mistakes files names a path the program deleted, and that none carries a retired string.

## Not in this plan

| Left out | Why |
| --- | --- |
| New execution behaviour, new hooks, new dispute kinds | the plan deletes |
| A check for a recorded mistake | no class passes rule D5.5: a deleted path still named was measured over 177 deleted paths and found only in plan files and knowledge pages, which existing checks cover; a size limit and a registry are project-declared; the platform-gated helper is one language; a weak test has no rule over text. The full table is in common.md |
| A project rule-file format, project-declared checks | operator decision |
| Removal of the spawn guard, the lifecycle hooks, the watch lease or the lead engineer's agent body | they are the admission check, the record, and surfaces plan 4 still uses |
| Changes to review dimensions | plan 2 owns review |
| A reader for old records | no compatibility code |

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
    - id: cleanup-doctrine
      name: "Template and doctrine cleanup"
      summary: "Takes the orchestration and knowledge-curation mechanics out of the user-level template, keeps every other rule word for word, gives every sentence that left it a home, deletes doctrine the daemon made unread and names the program removed, and moves the pin tests and byte ceilings with the text."
      stage_type: standard
      skills: ["loom-rust"]
      implementers: ["codex", "agy", "claude"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: []
      description: |
        Doctrine stage of doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md (IN_PROGRESS- once running): decisions T1 to T7 and orphan classes K1 to K5. Read doc/plans/briefs/rebuild-cleanup/common.md first, in full: the rules for every stage, the evidence files, the orphan classes with their listing rules, and the section on this stage.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; every path is repo-relative and every cargo command takes --manifest-path loom/Cargo.toml. Plans 1 to 4 of the program and the plan agy-support have merged. The briefs were written at commit 3d7d3271f, before those plans ran: every figure and anchor in them is a hint, each worker reads its ranges again, and an edit is anchored by heading, symbol or sentinel phrase, never by line number. Command and flag spellings are confirmed against the help text of the worktree's own build (cargo run --quiet --manifest-path loom/Cargo.toml -- <subcommand> --help); a spelling that differs is corrected in the text and reported, never in the code.
        DERIVE, THEN DELETE: no brief carries a frozen list of things to delete. Each worker lists the members of its own files by the rule of each orphan class, writes each with its proof to its evidence file under doc/evidence/execution-rebuild/cleanup/, and only then deletes. A member outside a worker's files goes under "Outside my files" in its evidence file: hand it to the unit that owns the path; record a member no unit owns with loom memory note for integration-verify.
        PUBLIC SURFACE: doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/contract-surface.md. The contract session reads it before writing a test. The five contracts live in one new file, loom/src/orchestrator/signals/worker_core_contract_tests.rs, declared with a plain mod item in loom/src/orchestrator/signals/mod.rs, never #[path]. A phrase a test asserts absent is built with concat! split inside the phrase. Frozen files pass through the commit hook: rustfmt them, functions under 50 lines, files under 400.
        UNITS: six, with disjoint owned paths, each with its brief doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/<unit-id>.md. template, orchestration-skill, surfaces and signal-text start together; ceilings runs after those four; pins runs after ceilings. STAFFING: start the six units with loom subagents start at --effort high (codex sol gpt-6.2-sol, agy neon gemini-4-neon, agy helium gemini-helium), each with its brief's path. A unit cut off at the 1500 s deadline is continued by a new unit on the same model; a failing test or finding in a unit's code goes to a loom-software-engineer fix worker. Each unit is told "Read doc/plans/briefs/rebuild-cleanup/common.md and your brief <path> in full before anything else. The frozen contract file is read-only." Workers NEVER spawn subagents. surfaces owns the plan-writer, usage, code-review and skills skills, the agents, the slash commands and the README; a member in another skill directory is outside every unit's files. signal-text owns the code under loom/src/orchestrator/signals/ and the tests of that code; pins owns the doctrine pin tests there (the test files that read a template, a skill, an agent body or the preamble), the retired-phrase ledger and the doctrine contract files plans 1 to 4 added; ceilings owns the three size and command-count test files. A literal block shared across surfaces (doc/loom/knowledge/patterns/doctrine-cross-surface.md) changes on every surface in the same wave: a worker that must change one reports it to you before editing, and you give the same text to each owner.
        The mod line the contract session added to loom/src/orchestrator/signals/mod.rs stays.
        HANDOVER BETWEEN WORKERS: the template worker's evidence file lists, per receiving worker, the sentences that left the template and must be placed in a home. If it returns after a receiving worker, send that worker's brief again with the list. No sentence may leave the template without a home that carries it. The template worker also lists under "For the operator" two questions on lines the template keeps (the package-manager line of rule 8 and the docs root of rule 1): put both in your completion report.
        INVARIANTS: CLAUDE.md.template is smaller than at the stage base, under no byte bound set in advance, and its first line is unchanged; outside rules 4 to 7, discipline E, the curation part of rule 12, the stage part of rule 13 and the two additions to the hard stops, every line of the template is the stage base's, KNOWLEDGE-FIRST included; each of the seven hard stops (no git commit and no staging by pattern, no branch, native tools, no attribution, no silent failure, the size limits, memory through loom memory) stands in the opening block and in the closing block; every rule number 1 to 19 with 3b and 9b and every hard-stop number 1 to 6 resolves in the template; the template names no agent type, no tier, no end-sequence command and no dispute command, tells a session to load loom-orchestration before spawning a subagent or running a stage as its main agent, and says a worker agent never spawns one; no sentence of the stage-base template is gone without a home, and none is dropped; every sentence that left the template is carried by the home common.md decision T2 names; CLAUDE.md.template and the directory skills/loom-orchestration together are smaller than at the stage base, and the skill grew by no byte a received sentence does not explain; AGENTS.md.template, loom-hooks/_subagent-preamble.txt and each agents/*.md are no larger than at the stage base; every byte-for-byte doctrine block still agrees across its surfaces; no rule or example this stage wrote is argued from one toolchain, and a command example names at least three ecosystems; nothing a session outside a loom plan, an integration-verify session or a knowledge stage session needs to delegate by itself was deleted; no hook was deleted or weakened.
        INTEGRITY: pin tests change with the text they pin and still assert it where it now lives. Expected TI-edit events: delegation_doctrine_contract_tests.rs, allocation_contract_tests.rs, agy_doctrine_contract_tests.rs, tests_commit_timing.rs, tests_guidance_manifest.rs, tail_shape_doctrine_contract_tests.rs (three contracts whose required phrase left the template for the orchestration skill, and the halves of its contracts on the plan-writer skill, the orchestration skill and codex-implementers.md where a unit deleted the sentence as class K5), loom/src/codex/limits_contract_tests.rs, compiled_plans_doctrine_contract_tests.rs native_units_doctrine_contract_tests.rs and verification_core_doctrine_contract_tests.rs where they assert a needle this stage moved, and a test of signal code whose asserted sentence signal-text deleted; possibly retrieval_guidance_contract_tests.rs, tests_doctrine_gate.rs and session_start_doctrine_contract_tests.rs. After the final review, file the events in ONE loom stage dispute-integrity cleanup-doctrine with the ids from loom stage review integrity cleanup-doctrine, reason "doctrine pins follow the sentences that left the template for their homes (plan decisions T2 and T6)".
        AFTER THE UNITS: rustfmt --edition 2021 on the edited Rust files; compile once; lint the edited markdown with web/node_modules/.bin/markdownlint-cli2 WITHOUT --fix; run rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt over the surfaces this stage owns and send any hit to the unit that owns the file; then the logic probe with the INVARIANTS line and the review rounds: one loom-code-reviewer on the agreement of every doctrine sentence with the merged commands, on every sentence that left the template having its home, and on the growth of the orchestration skill against the "received" rows of its evidence file; one loom-code-reviewer on the any-language rule over every sentence this stage wrote; all findings of a round to ONE loom-software-engineer fix worker. The ceilings carry no headroom: after every fix round that changes the template, the skill or a signal text, send the ceilings brief again before the gate, and the fix worker's report lists the doctrine files it changed. CRITICAL PATH: about 115 minutes (the four text units about 30, ceilings about 12, pins about 30, probe and review about 20, fix and ceilings about 10, gate and completion about 15). The stage cannot split: the pin tests read several surfaces at once.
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
        - "doc/evidence/execution-rebuild/cleanup/start-sizes.txt"
        - "doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt"
      #after-plan-3# units:
      #after-plan-3#   - id: template
      #after-plan-3#     owns:
      #after-plan-3#       - "CLAUDE.md.template"
      #after-plan-3#       - "AGENTS.md.template"
      #after-plan-3#       - "loom-hooks/_subagent-preamble.txt"
      #after-plan-3#       - "doc/evidence/execution-rebuild/cleanup/template.md"
      #after-plan-3#     brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/template.md"
      #after-plan-3#     lane: "agy neon"
      #after-plan-3#     facts: { settled: false, mechanical: false, risk: none }
      #after-plan-3#     check:
      #after-plan-3#       - 'test "$(wc -c < CLAUDE.md.template)" -lt "$(git cat-file -s HEAD:CLAUDE.md.template)"'
      #after-plan-3#     why: "sentences of four earlier plans are placed by what each tells a session to do"
      #after-plan-3#   - id: orchestration-skill
      #after-plan-3#     owns:
      #after-plan-3#       - "skills/loom-orchestration/**"
      #after-plan-3#       - "doc/evidence/execution-rebuild/cleanup/orchestration-skill.md"
      #after-plan-3#     brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/orchestration-skill.md"
      #after-plan-3#     lane: "codex sol"
      #after-plan-3#     facts: { settled: false, mechanical: false, risk: none }
      #after-plan-3#     check:
      #after-plan-3#       - 'web/node_modules/.bin/markdownlint-cli2 "skills/loom-orchestration/**/*.md"'
      #after-plan-3#     why: "deciding which sentence a session still acts on is reading behaviour"
      #after-plan-3#   - id: surfaces
      #after-plan-3#     owns:
      #after-plan-3#       - "skills/loom-plan-writer/**"
      #after-plan-3#       - "skills/loom-usage/**"
      #after-plan-3#       - "skills/loom-code-review/**"
      #after-plan-3#       - "skills/loom-skills/**"
      #after-plan-3#       - "agents/**"
      #after-plan-3#       - "commands/**"
      #after-plan-3#       - "README.md"
      #after-plan-3#       - "doc/evidence/execution-rebuild/cleanup/surfaces.md"
      #after-plan-3#     brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/surfaces.md"
      #after-plan-3#     lane: "agy neon"
      #after-plan-3#     facts: { settled: false, mechanical: false, risk: none }
      #after-plan-3#     check:
      #after-plan-3#       - 'web/node_modules/.bin/markdownlint-cli2 README.md "skills/loom-plan-writer/**/*.md" "skills/loom-usage/**/*.md" "skills/loom-code-review/**/*.md" "skills/loom-skills/**/*.md" "agents/*.md" "commands/*.md"'
      #after-plan-3#     why: "each hit is deleted, rewritten to the current truth or kept, and the truth is read from the code"
      #after-plan-3#   - id: signal-text
      #after-plan-3#     owns:
      #after-plan-3#       - "loom/src/orchestrator/signals/cache/**"
      #after-plan-3#       - "loom/src/orchestrator/signals/contract/**"
      #after-plan-3#       - "loom/src/orchestrator/signals/format/**"
      #after-plan-3#       - "loom/src/orchestrator/signals/generate/**"
      #after-plan-3#       - "loom/src/orchestrator/signals/merge/**"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_dependency_harness/**"
      #after-plan-3#       - "loom/src/orchestrator/signals/adjudication.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/agy_lane_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/budget_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/budget_hold_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/cache.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/contract.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/crud.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/generate.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/generate_declared_skills_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/generate_dependency_findings_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/generate_feedback_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/generate_missing_allow_write_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/handoffs.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/handoffs_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/helpers.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/knowledge.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/merge.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/merge_discovery.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/merge_discovery_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/merge_launch.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/merge_liveness_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/merge_snapshot.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/mod.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/native_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/parse.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/recovery.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/recovery_format.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/recovery_parsing.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/recovery_sections.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/recovery_signal_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/recovery_signal_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/recovery_types.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/retrieval.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/retrieval_change_set_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/retrieval_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/section_formatters.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_brief.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_brief_e2e.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_brief_rendering.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_cache.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_dependency_harness.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_merge.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_merge_protected.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_merge_task.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_model_budget.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_signal_publication.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_working_dir.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/types.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/v2_section.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/v2_section_effective_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/v2_section_review.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/v2_section_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/verdict_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/wrap.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/units_section.rs"
      #after-plan-3#       - "doc/evidence/execution-rebuild/cleanup/signal-text.md"
      #after-plan-3#     brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/signal-text.md"
      #after-plan-3#     lane: "codex sol"
      #after-plan-3#     facts: { settled: false, mechanical: false, risk: none }
      #after-plan-3#     check:
      #after-plan-3#       - command: "cargo check --manifest-path loom/Cargo.toml --lib"
      #after-plan-3#         timeout_secs: 1800
      #after-plan-3#     why: "a sentence goes with the function that renders it, and whether a caller remains is read from the code"
      #after-plan-3#   - id: ceilings
      #after-plan-3#     owns:
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_size.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/exit_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_doctrine_commands.rs"
      #after-plan-3#       - "doc/evidence/execution-rebuild/cleanup/start-sizes.txt"
      #after-plan-3#       - "doc/evidence/execution-rebuild/cleanup/ceilings.md"
      #after-plan-3#     brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/ceilings.md"
      #after-plan-3#     after: ["template", "orchestration-skill", "surfaces", "signal-text"]
      #after-plan-3#     lane: "agy helium"
      #after-plan-3#     check:
      #after-plan-3#       - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size"
      #after-plan-3#         timeout_secs: 1800
      #after-plan-3#   - id: pins
      #after-plan-3#     owns:
      #after-plan-3#       - "loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/allocation_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/agy_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_commit_timing.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_guidance_manifest.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_doctrine_prefixes.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_doctrine_blocks.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_doctrine_waiting.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_doctrine_v2.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_doctrine_gate.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_doctrine.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/exploration_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/effort_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/routing_signal_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/session_start_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/logic_review_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/retrieval_guidance_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/compiled_plans_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/native_units_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/verification_core_doctrine_contract_tests.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/test_prose.rs"
      #after-plan-3#       - "loom/src/orchestrator/signals/tests_doctrine/**"
      #after-plan-3#       - "loom/src/codex/limits_contract_tests.rs"
      #after-plan-3#       - "loom/src/planning/guidance/exploration_contract_tests.rs"
      #after-plan-3#       - "loom/tests/routing_guidance_contracts.rs"
      #after-plan-3#       - "loom/tests/software_developer_contracts.rs"
      #after-plan-3#       - "loom/tests/token_optimization_contracts.rs"
      #after-plan-3#       - "doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt"
      #after-plan-3#       - "doc/evidence/execution-rebuild/cleanup/pins.md"
      #after-plan-3#     brief: "doc/plans/briefs/rebuild-cleanup/cleanup-doctrine/pins.md"
      #after-plan-3#     after: ["template", "orchestration-skill", "surfaces", "signal-text", "ceilings"]
      #after-plan-3#     lane: "codex sol"
      #after-plan-3#     facts: { settled: false, mechanical: false, risk: none }
      #after-plan-3#     check:
      #after-plan-3#       - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
      #after-plan-3#         timeout_secs: 1800
      #after-plan-3#     why: "it converges failing pins against four evidence files and decides the rows read at stage time"
      artifacts:
        - "loom/src/orchestrator/signals/worker_core_contract_tests.rs"
        - "doc/evidence/execution-rebuild/cleanup/start-sizes.txt"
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
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - 'web/node_modules/.bin/markdownlint-cli2 README.md "skills/loom-orchestration/**/*.md" "skills/loom-plan-writer/**/*.md" "skills/loom-usage/**/*.md" "skills/loom-code-review/**/*.md" "skills/loom-skills/**/*.md" "agents/*.md" "commands/*.md"'
        - command: 'a=$(rg -N "^CLAUDE.md.template " doc/evidence/execution-rebuild/cleanup/start-sizes.txt | cut -d" " -f2); test -n "$a" || { echo "no start size"; exit 1; }; new=$(wc -c < CLAUDE.md.template); echo "$a -> $new"; test "$new" -lt "$a"'
          description: "the template is smaller than at the stage base; no byte bound is set (it measured 21,276 at 30ecfcef1)"
        - command: 'a=$(rg -N "^CLAUDE.md.template " doc/evidence/execution-rebuild/cleanup/start-sizes.txt | cut -d" " -f2); b=$(rg -N "^skills/loom-orchestration " doc/evidence/execution-rebuild/cleanup/start-sizes.txt | cut -d" " -f2); new=$(cat CLAUDE.md.template skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/*.md | wc -c); echo "$a + $b -> $new"; test "$new" -lt "$((a + b))"'
          description: "the template and the orchestration skill directory together are smaller than at the stage base"
        - command: 'while read -r name bytes; do case "$name" in CLAUDE.md.template|skills/*) continue;; esac; test -f "$name" || continue; test "$(wc -c < "$name")" -le "$bytes" || { echo "$name grew"; exit 1; }; done < doc/evidence/execution-rebuild/cleanup/start-sizes.txt'
          description: "no surface a worker loads is larger than at the stage base: the Codex template, the preamble and each agent body"
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; git diff --no-renames --diff-filter=D --name-only "$B^1" HEAD | while read -r p; do case "$p" in doc/*) continue;; */*) ;; *) continue;; esac; if rg -n -F -e "$p" CLAUDE.md.template AGENTS.md.template README.md skills/loom-orchestration skills/loom-plan-writer skills/loom-usage skills/loom-code-review skills/loom-skills agents commands loom-hooks/_subagent-preamble.txt loom/src/orchestrator/signals; then exit 1; fi; done'
          description: "class K3, from git: no surface this stage owns names a path the program deleted"
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; git grep -ohwE "LOOM_[A-Z0-9_]+" "$B^1" -- loom/src loom-hooks | sort -u | while read -r n; do rg -qw -e "$n" loom/src loom-hooks && continue; if rg -n -w -e "$n" CLAUDE.md.template AGENTS.md.template README.md skills/loom-orchestration skills/loom-plan-writer skills/loom-usage skills/loom-code-review skills/loom-skills agents commands; then exit 1; fi; done'
          description: "class K3, from git: no surface this stage owns names an environment name the program removed"
        - command: "test -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt"
          description: "the retired list exists; it may be empty, because the template drops nothing"
        - command: 'b=$(rg -N "^skills/loom-orchestration " doc/evidence/execution-rebuild/cleanup/start-sizes.txt | cut -d" " -f2); new=$(cat skills/loom-orchestration/SKILL.md skills/loom-orchestration/references/*.md | wc -c); echo "$b -> $new"; test "$new" -le "$((b + 1500))"'
          description: "the orchestration skill directory grew by at most the 1,500 bytes the received sentences can explain"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
          description: "the pre-commit hook runs rustdoc with warnings denied when a doc comment changed, and the ceilings worker edits doc comments"
        - command: 'rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt -g "!skills/loom-plan-writer/references/converting-worker-tables.md" CLAUDE.md.template AGENTS.md.template README.md skills/loom-orchestration skills/loom-plan-writer skills/loom-usage skills/loom-code-review skills/loom-skills agents commands loom-hooks/_subagent-preamble.txt loom/src/orchestrator/signals'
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
          scenario: "reads CLAUDE.md.template and asserts a heading of its own for each of rules 1, 2, 3, 3b, 8, 9, 9b and 10 to 19, one heading that covers rules 4 to 7 and none for 4, 5, 6 or 7 alone, and one short needle in the section of each rule that stays (ExitPlanMode on 1, the skeleton-stage exception and Decompose on 2, the package-manager line and the fenced-block rule on 8, co-author on 9, git switch -c on 9b, .worktrees/ on 10, target/debug/loom on 11, personal data and /distill on 12, connection refused on 13, never redirect on 14, the quoted pre-existing sentence on 15, uv add on 16, refactor immediately on 17, Contrastive opposites on 19)"
          rejects: "a template that renumbers or drops a rule a hook or guard message cites by number, keeps rules 4 to 7 as full sections, or shortens a kept rule and loses one of its clauses"
        - id: orchestration-skill-holds-what-left-the-core
          file: loom/src/orchestrator/signals/worker_core_contract_tests.rs
          test: orchestrator::signals::worker_core_contract_tests::orchestration_skill_holds_what_left_the_core
          scenario: "reads the template and skills/loom-orchestration/SKILL.md and asserts the skill carries the four agent types with their tier words and the commit sequence, while the template carries none of them"
          rejects: "a doctrine deleted from the template with no home in the skill, or copied to the skill while the template keeps it"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Confirms on the merged tree that the reduced template and its homes hold together, that no retired string, removed name or dead hook registration survives anywhere, decides the code the earlier plans may have left unread, and checks that the full suite, lint and docs pass and reviewers found nothing open."
      stage_type: integration-verify
      skills: ["loom-rust"]
      implementers: ["claude"]
      working_dir: "."
      dependencies: ["cleanup-doctrine"]
      description: |
        Final verification of doc/plans/execution-rebuild/PLAN-rebuild-cleanup.md (IN_PROGRESS- once running). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        LANE: Claude only. The fix worker, the sweep and the reviewers are Claude subagents; the stage starts no native worker.
        CONTEXT: read the plan (its stage sections), doc/plans/briefs/rebuild-cleanup/common.md in full (the orphan classes with their listing rules and proofs, the section "Code the earlier plans may leave unread" with decisions C1 to C4, rule 6 on what stays), loom memory show --all, and the evidence files under doc/evidence/execution-rebuild/cleanup/, plan4-orphans.md among them. This stage runs at the repository root; every cargo command takes --manifest-path loom/Cargo.toml.
        BUILD AND TEST (zero tolerance; nothing is pre-existing): every acceptance command below, through the stage's gate as its signal describes it.
        STRAGGLER SWEEP, first: spawn ONE Explore subagent (model sonnet) that runs every listing rule of common.md, section "Orphan classes" (K1 to K8), over the WHOLE tree with no file set, from the program base that section computes, and decides each candidate of the section "Code the earlier plans may leave unread" and each row of plan4-orphans.md by the check its row names. It reports each surviving member with file and line and the output of the command that proves it: a doctrine sentence naming a removed command, flag, path or environment name; a retired phrase on any surface, in a hook message, a CLI message or a comment under loom/src, or in web/src; a sentence that tells a stage session to take a decision the daemon takes; a hook or hook arm whose trigger nothing produces; a record kind nothing writes; code whose last reader outside tests the program removed. Hand every member to ONE loom-software-engineer fix worker with the deletion rules of common.md (rules 5 and 6, decisions C1 to C4): a deletion takes every site and carries, in the same fix, the tests of the deleted item and each doctrine sentence that named it; nothing rule 6 names is touched; a hook is dead only by its trigger. BOUND (decision C4): the fix worker deletes at most 200 lines in at most six non-test files in total (a test file has a path component that, once the extension is removed, equals tests, starts with tests_ or test_, or ends with _tests; loom/src/testrun is production), no registered hook script whole and no record kind; a member past the bound, or one that needs an operator decision, is recorded with loom memory note and left. After the fix the stage completes through its gate, which executes every check once more on the final tree. HOOKS: when the sweep proves no hook and no hook arm dead, record that with the output of the rule (loom memory note "hooks: none dead ..."); when it proves one dead, record its bytes, and the hook scripts end smaller by at least that.
        CODE REVIEW: parallel loom-code-reviewer subagents. (1) doctrine against code: every command, flag, rule number, hook name and path that the template, the skills, the agents, the slash commands, the signals and the README name exists with that spelling in the merged tree; every sentence that left the template (doc/evidence/execution-rebuild/cleanup/template.md) is carried by its home; the seven hard stops stand in both blocks of the template; every byte-for-byte doctrine block agrees across its surfaces. (2) every language: each rule and example this plan wrote holds for a single-package project in another language, a command example names at least three ecosystems, no rule is argued from one toolchain, and the template names no tool only some projects use. (3) deletions: each deleted sentence, test or item is gone from every site, each pin test still asserts its sentence where it now lives, and nothing a session outside a loom plan, an integration-verify session or a knowledge stage session needs to delegate by itself went with it. Fix or dispute every finding; never defer one.
        SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>; leave the rest pending.
        FUNCTIONAL: the template is installed from the binary's embedded copy, and the tests read the same embedded file; the install test checks its first line only (loom/src/assets/mod.rs), so the byte bound and the contracts over the embedded text are what prove the reduced file. Run cargo run --quiet --manifest-path loom/Cargo.toml -- --help once to confirm the worktree's binary starts. LINE COUNT (no acceptance entry: the plan reports lines added and deleted outside tests, and no size bar binds it). From the worktree root run: base=$(git log --first-parent --merges --reverse -E --grep='^Merge loom/cleanup-doctrine into' --format=%P | head -1 | cut -d' ' -f1); git diff --no-renames --numstat "$base" HEAD -- loom/src loom-hooks skills agents commands CLAUDE.md.template AGENTS.md.template README.md | awk -F'\t' '$1!="-"{n=split($3,p,"/");t=0;for(i=1;i<=n;i++){c=p[i];sub(/\.[^.]*$/,"",c);if((c=="tests"||c ~ /^tests_/||c ~ /^test_/||c ~ /_tests$/)&&c!="impact_tests"&&c!="wiring_tests"&&c!="zero_tests")t=1} if(t){ta+=$1;td+=$2}else{a+=$1;d+=$2}} END{print "outside tests: added",a+0,"deleted",d+0,"| tests: added",ta+0,"deleted",td+0}'. The pattern names this plan's own stage id only: earlier plans merged stages named doctrine, integration-verify and knowledge-distill. If the operator's session added a stage cleanup-code before the run, put its id in the pattern beside cleanup-doctrine. Record both numbers with loom memory note and state them in your final message.
        Record discoveries to loom memory for knowledge-distill, including any knowledge file contradicted by the tree: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
          stdout_contains: ["ceilings_follow_the_reduced_template ... ok", "hard_stops_open_and_close_the_core ... ok", "core_carries_no_orchestration_doctrine ... ok", "every_rule_stays_whole_and_numbered ... ok", "orchestration_skill_holds_what_left_the_core ... ok"]
        - command: "cargo test --manifest-path loom/Cargo.toml --doc --workspace --all-features -- --test-threads=1"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; git diff --no-renames --diff-filter=D --name-only "$B^1" HEAD | while read -r p; do case "$p" in doc/*) continue;; */*) ;; *) continue;; esac; if rg -n -F -e "$p" CLAUDE.md.template AGENTS.md.template README.md skills agents commands loom-hooks web/src; then exit 1; fi; done'
          description: "class K3, from git: no doctrine surface, hook or web source names a path the program deleted"
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; git grep -ohwE "LOOM_[A-Z0-9_]+" "$B^1" -- loom/src loom-hooks | sort -u | while read -r n; do rg -qw -e "$n" loom/src loom-hooks && continue; if rg -n -w -e "$n" CLAUDE.md.template AGENTS.md.template README.md skills agents commands; then exit 1; fi; done'
          description: "class K3, from git: no doctrine surface names an environment name the program removed"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/cleanup-doctrine into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; old=$(git cat-file -s "$P^1:CLAUDE.md.template") || exit 1; new=$(wc -c < CLAUDE.md.template); echo "$old -> $new"; test "$new" -lt "$old"'
          description: "from git: the template is smaller than before the plan; no byte bound is set"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/cleanup-doctrine into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; old=$(git ls-tree -r -l "$P^1" -- CLAUDE.md.template skills/loom-orchestration | awk ''{s+=$4} END{print s+0}''); new=$(git ls-tree -r -l HEAD -- CLAUDE.md.template skills/loom-orchestration | awk ''{s+=$4} END{print s+0}''); echo "$old -> $new"; test "$new" -lt "$old"'
          description: "from git: the template and the orchestration skill directory together are smaller than before the plan"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/cleanup-doctrine into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; for f in AGENTS.md.template loom-hooks/_subagent-preamble.txt agents/*.md; do old=$(git cat-file -s "$P^1:$f") || { echo "$f is new"; exit 1; }; test "$(wc -c < "$f")" -le "$old" || { echo "$f grew"; exit 1; }; done'
          description: "from git: the Codex template, the subagent preamble and each agent body are no larger than before the plan"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/cleanup-doctrine into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; old=$(git ls-tree -l "$P^1" -- loom-hooks/ | awk ''$5 ~ /[.]sh$/ {s+=$4} END{print s+0}''); new=$(cat loom-hooks/*.sh | wc -c); echo "$old -> $new"; test "$new" -le "$old"'
          description: "from git: the hook scripts together are no larger than before the plan"
        - command: 'for p in loom-hooks/*; do test -f "$p" || continue; f="${p##*/}"; case "$f" in git-pre-commit-hook.sh|git-reference-transaction-hook.sh) continue;; esac; rg -qF "loom-hooks/$f" loom/src/fs/permissions/constants.rs || { echo "$f is not embedded"; exit 1; }; done'
          description: "class K6: every file directly under loom-hooks is named in the embedded hook table"
        - command: 'rg -o "loom-hooks/[A-Za-z0-9_.-]+" loom/src/fs/permissions/constants.rs | sort -u | while read -r p; do test -e "$p" || { echo "$p is embedded and missing"; exit 1; }; done'
          description: "class K6: every embedded hook file exists"
        - command: 'P=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/cleanup-doctrine into " | head -n 1); test -n "$P" || { echo "no plan base"; exit 1; }; old=$(git ls-tree -r -l "$P^1" -- skills/loom-orchestration | awk ''{s+=$4} END{print s+0}''); new=$(git ls-tree -r -l HEAD -- skills/loom-orchestration | awk ''{s+=$4} END{print s+0}''); echo "$old -> $new"; test "$new" -le "$((old + 1500))"'
          description: "from git: the orchestration skill directory grew by at most the 1,500 bytes the received sentences can explain"
        - command: 'for f in credential-guard.sh worktree-file-guard.sh plans-path-guard.sh spawn-guard.sh subagent-start.sh subagent-stop.sh no-preexisting-failures.sh stage-terminal-guard.sh loom-relay.sh loom-relay-stop.sh post-tool-use.sh session-start.sh knowledge-orient.sh read-guard.sh; do test -f "loom-hooks/$f" || { echo "$f is gone"; exit 1; }; done'
          description: "no hook this plan keeps was deleted: the guards, the spawn guard, the lifecycle and relay hooks, the hooks that state a rule where it is broken"
        - command: 'rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt -g "!skills/loom-plan-writer/references/converting-worker-tables.md" -g "!loom/tests/fixtures/**" CLAUDE.md.template AGENTS.md.template README.md skills agents commands loom-hooks loom/src loom/tests web/src'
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
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; read each command's output to confirm the heading matched. Pages this plan makes stale: patterns/doctrine-cross-surface.md (its sentence that the template and skill ceilings are budgets with headroom, since each now equals the measured size, and the block-table rows of a block this plan moved or rewrote; the page states no byte figure for those ceilings), conventions/guidance-channels-and-plugin-scope.md (what the template carries and what reaches a subagent), concerns/agent-rule-bending-hardening.md (the hard-stop table), and entry-points/hooks.md (the registration counts) only when integration-verify deleted a hook. Mistakes entries stay: they are history.
        DELETED PATHS AND RETIRED STRINGS: no knowledge page outside mistakes.md and the mistakes/ topics may name a path the program deleted or carry a string of doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt. Two acceptance commands below list each such line; rewrite each section they name to the current truth with replace-section.
        Then curate, current truth only outside the mistakes files: what the template holds after this plan (no byte bound; the two hard-stop blocks; the one section for rules 4 to 7; the pointer of rule 12 to the distill command), the home of each rule that left it, the heading of the orchestration skill for sessions outside a daemon-run stage, how the pin tests and the retired-phrase ledger follow a moved sentence, and the orphan classes with their listing rules as a reusable pattern for a deletion plan. Record under concerns the table of common.md, section "Recorded mistakes as checks" (which classes were tested and why none became a check), every member integration-verify recorded as left for an operator decision, what the sweep found about hooks, and what the program leaves open. TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger ones via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link and loom knowledge annotate --blurb for a new topic. Prefer folding a finding into an existing topic.
        DOCS: correct any README line the merged tree contradicts. Lint with web/node_modules/.bin/markdownlint-cli2 README.md WITHOUT --fix; a non-zero exit with no "markdownlint-cli2 v" banner means the tool never ran.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "web/node_modules/.bin/markdownlint-cli2 README.md"
        - "web/node_modules/.bin/markdownlint-cli2 README.md 2>&1 | rg -q 'markdownlint-cli2 v'"
        - command: 'B=$(git log --first-parent --merges --reverse --format=%H -E --grep="^Merge loom/(dispute-fast-path|gate-evidence|gate-results|gate-autorun|plan-shape) into " | head -n 1); test -n "$B" || { echo "no program base"; exit 1; }; git diff --no-renames --diff-filter=D --name-only "$B^1" HEAD | while read -r p; do case "$p" in doc/*) continue;; */*) ;; *) continue;; esac; if rg -n -F -e "$p" -g "!**/mistakes/**" -g "!**/mistakes.md" doc/loom/knowledge; then exit 1; fi; done'
          description: "class K10, from git: no knowledge page outside the mistakes files names a path the program deleted"
        - command: 'rg -n -F -f doc/evidence/execution-rebuild/cleanup/doctrine.retired.txt -g "!**/mistakes/**" -g "!**/mistakes.md" doc/loom/knowledge'
          exit_code: 1
          description: "no knowledge page outside the mistakes files carries a retired string"
      files: ["doc/loom/knowledge/**", "README.md"]
```

<!-- END loom METADATA -->
