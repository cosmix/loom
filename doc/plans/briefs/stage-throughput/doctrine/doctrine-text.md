# Brief: doctrine-text

Worker for stage `doctrine`. Tier: `loom-software-engineer` (sonnet). Read
`doc/plans/briefs/stage-throughput/common.md` first (decisions D1 to D17), then
`doc/plans/briefs/stage-throughput/doctrine/contract-surface.md` for the three doctrine contract tests this worker's edits must make pass.

## Goal

Make every surface that states a rule below say the same thing, and update every pin test in the same
change. The pinned copies agree byte for byte, so one worker edits all of them. The rules:

- D9: a fix for codex-written code goes to a Claude fix worker (`loom-software-engineer`, then the
  ladder) and never back to codex; the ladder's codex step applies to a job that returned no usable work.
- D8: codex effort is `high`; `xhigh` appears only for a unit the plan marks as algorithmically hard.
  Sizing sentences keep their numbers and say which effort they describe (they already say "at high effort").
- D7: a unit's ordered jobs start together with `--after`; one watch covers the chain; a timed-out
  job's `report.md` (first line `TIMED OUT: partial work`) feeds the re-split.
- D4: `loom check <stage-id> --static` runs after each fix round and before `loom stage commit`; it is
  exempt from the one-full-check rule.
- D6: file every dispute, each kind with its own command, then `loom stage verdict <stage-id> --wait 540`
  (again while it prints `pending`) and continue with what it prints; a session that ends its turn instead
  is replaced.
- D5, D13: a scoped review of a finished unit while other units are written; the reviewer echoes
  `scope:`; the final round is unscoped; the probe starts once the workers of its files returned.
- D1, D2, D3, D10, D14, D15, D16, D17: plan-writer doctrine, language skill, contract-phase signal, session start.

## Files owned (write)

Doctrine text:
`CLAUDE.md.template`, `skills/loom-orchestration/SKILL.md`, `skills/loom-orchestration/references/logic-probe.md`,
`skills/loom-plan-writer/SKILL.md`, `skills/loom-plan-writer/references/codex-implementers.md`,
`skills/loom-plan-writer/references/stage-sizing.md`, `skills/loom-plan-writer/references/v2-contracts.md`,
`skills/loom-typescript/SKILL.md`, `agents/loom-code-reviewer.md`, `README.md`,
`loom-hooks/_common.sh`, `loom-hooks/codex-forward-guard.sh`.

Rust text and constants:
`loom/src/codex.rs`, `loom/src/orchestrator/signals/helpers.rs`, `loom/src/orchestrator/signals/v2_section_review.rs`,
`loom/src/orchestrator/signals/cache/blocks.rs`, `loom/src/orchestrator/signals/format/helpers.rs`,
`loom/src/orchestrator/signals/format/codex.rs`, `loom/src/orchestrator/signals/format/codex_native.rs`,
`loom/src/orchestrator/signals/contract/rules.rs`, `loom/src/orchestrator/signals/contract/choose.rs`,
`loom/src/commands/stage/dispute_transport.rs`, `loom/src/commands/stage/dispute_next_step.rs` (new),
`loom/src/commands/stage/dispute_next_step_tests.rs` (new), `loom/src/commands/stage/mod.rs` (one `mod` line), `loom/src/verify/completion/guidance.rs`.

Pin tests:
`loom/src/orchestrator/signals/tests_doctrine_blocks.rs`, `tests_doctrine.rs`, `tests_doctrine_gate.rs`,
`tests_doctrine_v2.rs`, `v2_section_tests.rs`, `tests_size.rs`, `contract_tests.rs`,
all under `loom/src/orchestrator/signals/`; `loom/src/verify/completion/guidance_tests.rs`.
The three contract test files `effort_doctrine_contract_tests.rs`, `verdict_doctrine_contract_tests.rs` and
`session_start_doctrine_contract_tests.rs` in that directory, and their plain `mod` lines in `mod.rs`, are written and
frozen before this worker starts. They are read-only for you; the edits below must make them pass (`contract-surface.md` lists
what each asserts). The session-start contract cuts the `## Session start` section of `skills/loom-orchestration/SKILL.md` up to
the next `## ` heading: keep the D17 rule inside that one section.

## Files read-only

Everything else, in particular `loom/src/commands/subagents/**`, `loom/src/hooks/**`, `loom/src/plan/**`,
`loom/src/verify/review/**` (other workers own them), `loom-hooks/_relay_kinds.sh`, and every frozen contract file.

## Byte budget (the two capped files)

| File | Before | After the edits below | Cap before | Cap after |
| --- | --- | --- | --- | --- |
| `CLAUDE.md.template` | 20,499 | 20,490 | 20,500 | 20,490 (set `CLAUDE_MD_TEMPLATE_MAX_BYTES` to the measured size; the ceiling equals the actual size) |
| `skills/loom-orchestration/SKILL.md` | 23,174 | 25,434 | 23,177 | 25,434 (set `ORCHESTRATION_SKILL_MAX_BYTES` to the measured size) |

The template fits by rewriting: T1 to T3 add 248 bytes and T4 to T8 remove 257. The skill cannot fit by trimming:
the session-start and exploration rule (D17) adds 794 + 176 bytes, the fix lane 302, the static, chain, scope
and verdict rules 887. The skill's raise is 2,257 bytes over its present cap (2,260 over its present size).
Doc comment for the raised constant in `tests_size.rs`, replacing the sentence that ends "authorized the raises":
`The stage-throughput plan authorized the raise to 25,434 bytes: the orchestrator's session-start rule (knowledge index, graph lookups, exploration delegated to Explore at effort high), the codex fix lane, and the static-check, chain, scoped-review and verdict rules all live only here.`
Update the template constant's comment to say the actual size is 20,490 bytes. Measure both files with
`wc -c` after the last edit and write the measured values; they must equal the figures above unless an edit was reworded.

## Order of edits

1. Group "Signal text" items R14, R9 to R13: the constant and the codex sections; then test edits TP1, TP2, TP3.
   Run `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::format` and `orchestrator::signals::tests_doctrine_gate`.
2. Template T1 to T8, skill K1 to K12 and the BLOCK_B mirrors in `tests_doctrine_blocks.rs`; add TP6 (RETIRED_PHRASES) last
   so the sweep is checked against finished text. Run `orchestrator::signals::tests_doctrine`.
3. Review and exit text: R1 to R8, R15 to R17, R18; then TP4, TP5, TP7 to TP10.
   Run `orchestrator::signals::tests_doctrine_v2`, `orchestrator::signals::v2_section`, `orchestrator::signals::exit_doctrine`,
   `orchestrator::signals::tests_size`, `orchestrator::signals::contract`.
4. Plan-writer, reference, agent, language-skill, README and hook text: P*, L*, D*, H-*.
5. `dispute_next_step.rs`, its test file and the `mod` line (TP9), then run the whole signals and stage test filters below.
6. Sweep: `rg -n 'xhigh' CLAUDE.md.template skills agents loom-hooks/_common.sh loom-hooks/codex-forward-guard.sh loom/src/orchestrator/signals loom/src/codex.rs`
   lists only the allowed sentences (algorithmically hard units, `advisor`/`bookend`/`pressure` rows, hook allow-lists, tests that pass an effort through).
   `rg -n -i 'filing ends|ends the (stage )?session by design|ends this session by design|tier that wrote' skills agents CLAUDE.md.template loom/src` finds nothing.
   `wc -c CLAUDE.md.template skills/loom-orchestration/SKILL.md` matches the caps.

## Edit table

Each row: file, the current text quoted exactly (a substring that occurs the stated number of times), the
replacement, the pin test. Rust rows quote the source text (escapes included). A row whose replacement says
`(delete)` removes the current text and nothing else. A row listed with "mirror" must carry the same bytes as the row it mirrors.


### Group: Template


#### T1 - `CLAUDE.md.template` (+84 bytes)

Pin: none quote it (the prefix and skill pin the shorter sentence `no `loom check` runs between the last review round and it`, which stays).

Current:

````text
No `loom check` runs between the last review round and `loom stage complete`.
````

Replacement:

````text
No `loom check` runs between the last review round and `loom stage complete`, except `loom check <stage-id> --static` after each fix round and before the commit.
````

#### T2 - `CLAUDE.md.template` (+48 bytes)

Pin: none (table rows are not in FROZEN_LINES).

Current:

````text
| `Explore` | — | Codebase exploration; `model: haiku` for locate-only sweeps |
````

Replacement:

````text
| `Explore` | — | Codebase exploration past one lookup, at `effort: high`; `model: haiku` to locate, sonnet to read behaviour |
````

#### T3a - `CLAUDE.md.template` (+43 bytes)

Pin: `tests_doctrine.rs` asserts the template contains `loom-codex-forwarder` (stays).

Current:

````text
(on the native lane the main agent runs `loom subagents start --provider codex` instead); state `--model <tier> --effort xhigh`;
````

Replacement:

````text
(natively the main agent runs `loom subagents start --provider codex`); state `--model <tier> --effort high` (`xhigh` only for a unit the plan marks algorithmically hard);
````

#### T3b - `CLAUDE.md.template` (+73 bytes)

Pin: same as T3a.

Current:

````text
overruns re-split against the partial tree, never re-forward as is |
````

Replacement:

````text
overruns re-split against the partial tree, never re-forward as is; codex writes first implementations only, so fixes go to a Claude worker |
````

#### T4 - `CLAUDE.md.template` (-34 bytes)

Pin:  none (offset for the added text).

Current:

````text
 Never page the tree file by file.
````

Replacement:

````text
(delete)
````

#### T5 - `CLAUDE.md.template` (-75 bytes)

Pin: none (Rule 14 already says read ranges).

Current:

````text
, and read line ranges rather than whole files once a lookup has named them.
````

Replacement:

````text
.
````

#### T6 - `CLAUDE.md.template` (-49 bytes)

Pin: none.

Current:

````text
 `loom run` and `install.sh` also report the gap.
````

Replacement:

````text
(delete)
````

#### T7 - `CLAUDE.md.template` (-63 bytes)

Pin: none.

Current:

````text
 A correction living only in conversation is lost next session.
````

Replacement:

````text
(delete)
````

#### T8 - `CLAUDE.md.template` (-36 bytes)

Pin: none.

Current:

````text
, even when your task lies elsewhere.
````

Replacement:

````text
.
````

### Group: Skill


#### K1 - `skills/loom-orchestration/SKILL.md` (+794 bytes)

Pin: `exploration_doctrine_contract_tests.rs`, `tests_doctrine_gate.rs`; nothing quotes the replaced words.

Current:

````text
Read your Knowledge Brief, find your session ID in `.loom/work/signals/`, scan for `EXECUTION PLAN`
blocks, and spawn per Rule 6; with no signal, ask the user.
````

Replacement:

````text
Take context in this order: your Knowledge Brief; the project's knowledge `INDEX.md` when it has one
(`doc/loom/knowledge/INDEX.md` unless the project configures another docs root), then only the
sections it points to; `loom knowledge context --query "<question>"` for a specific question;
`loom map --outline|--find-all|--impact` to locate code before opening a file. Then find your
session ID in `.loom/work/signals/`, scan for `EXECUTION PLAN` blocks, and spawn per Rule 6; with
no signal, ask the user.

Exploration beyond one graph lookup or one ranged read always goes to an `Explore` subagent with a
concrete question and a bounded report: `model: haiku` to locate, the default sonnet when the
answer needs reading behavior, both at `effort: high`. A main session on opus or fable never
sweeps the codebase itself: high-volume reading belongs to the cheaper, faster tiers, and the
expensive tier reads their conclusions with `file:line` evidence.
````

#### K2 - `skills/loom-orchestration/SKILL.md` (+93 bytes)

Pin: `tests_doctrine_gate.rs::signal_and_skill_forbid_a_check_before_completion` (needle stays as a prefix of the new sentence).

Current:

````text
so no `loom check` runs between the last review round and it.
````

Replacement:

````text
so no `loom check` runs between the last review round and it, except `loom check <stage-id> --static` after each fix round and before `loom stage commit`.
````

#### K3 - `skills/loom-orchestration/SKILL.md` (+22 bytes)

Pin: none quote the replaced words.

Current:

````text
stage's `loom check` refuses both (exit 3); `--force`
````

Replacement:

````text
stage's `loom check` refuses both (exit 3; `--static` is exempt); `--force`
````

#### K4 - `skills/loom-orchestration/SKILL.md` (+215 bytes)

Pin: none quote the replaced words.

Current:

````text
on the native lane only the main agent runs `loom subagents start`. Codex tiers:
````

Replacement:

````text
on the native lane only the main agent runs `loom subagents start`, and a unit's ordered jobs start together, each later one with `--after codex:<earlier unit>`; one watch covers the chain, and a timed-out job's `report.md` (first line `TIMED OUT: partial work`) feeds the re-split. Codex tiers:
````

#### K5 - `skills/loom-orchestration/SKILL.md` (+176 bytes)

Pin: `tests_doctrine.rs::block_b_agrees_across_every_surface` (byte equality with BLOCK_B in `tests_doctrine_blocks.rs`).

Current:

````text
   Spawn `Explore` with `model: haiku` for locate-only sweeps (paths, symbols,
   call sites, where a string occurs); the default sonnet when the answer
   requires reading behavior. CODEX (effort xhigh) takes
   straightforward, well-specified implementation (one concern, pinned
   interfaces, mechanical acceptance, no git, no `.loom/`) when the stage lists
   codex in implementers, the lane is available and quota has
   room. No lane is first or default; list order means nothing.
````

Replacement:

````text
   Exploration beyond one graph lookup or one ranged read goes to `Explore` at
   `effort: high`, never to a main session on opus or fable: `model: haiku` for
   locate-only sweeps (paths, symbols, call sites, where a string occurs), the
   default sonnet when the answer requires reading behavior. CODEX (effort high)
   takes straightforward, well-specified implementation (one concern, pinned
   interfaces, mechanical acceptance, no git, no `.loom/`) when the stage lists
   codex in implementers, the lane is available and quota has
   room; a unit the plan marks algorithmically hard runs at xhigh. No lane is
   first or default; list order means nothing.
````

#### K7 - `skills/loom-orchestration/SKILL.md` (+95 bytes)

Pin: `tests_doctrine.rs::block_b_agrees_across_every_surface` (byte equality with BLOCK_B in `tests_doctrine_blocks.rs`).

Current:

````text
   haiku or codex wrote (those return to the tier that wrote the piece and
   escalate only on a failed fix), and no mainstream feature code. The

````

Replacement:

````text
   haiku or codex wrote (those return to sonnet or haiku, whichever wrote the
   piece, and escalate only on a failed fix; code codex wrote goes to
   `loom-software-engineer` and never back to codex), and no mainstream feature
   code. The

````

#### K8 - `skills/loom-orchestration/SKILL.md` (+207 bytes)

Pin: `tests_doctrine.rs::block_b_agrees_across_every_surface` (byte equality with BLOCK_B in `tests_doctrine_blocks.rs`).

Current:

````text
   sonnet, opus at effort medium, opus at `effort: high`; codex terra, sol,
   then Claude at the tier the piece needs. Never skip a tier or rerun one on
   the same failure.
````

Replacement:

````text
   sonnet, opus at effort medium, opus at `effort: high`. Codex writes first
   implementations only: a failing test, failed criterion or finding in code
   codex wrote starts at sonnet and never returns to codex. Codex terra, sol,
   then Claude at the tier the piece needs applies only to a job that returned
   no usable work. Never skip a tier or rerun one on the same failure.
````

#### K9 - `skills/loom-orchestration/SKILL.md` (+86 bytes)

Pin: none quote the replaced words.

Current:

````text
spawn ONE `loom-logic-prober` BY AGENT TYPE after the workers return, before the first review and the one `loom check`. Snapshot, brief, restore and failure: `references/logic-probe.md`. Paste its `## Probe Report` into the first reviewer brief.
````

Replacement:

````text
spawn ONE `loom-logic-prober` BY AGENT TYPE once every worker that writes a logic-risk file has returned (others may still be out), before the first review and the one `loom check`. Snapshot, brief, restore and failure: `references/logic-probe.md`. Paste its `## Probe Report` into the first reviewer brief that covers those files.
````

#### K10 - `skills/loom-orchestration/SKILL.md` (+287 bytes)

Pin: none quote the replaced words.

Current:

````text
   and its description into every reviewer brief.

````

Replacement:

````text
   and its description into every reviewer brief. While other units are still being written, a finished unit may get a scoped review: list its files in the brief and the reviewer echoes them as `scope:` in its `loom-review` block. A scoped round never satisfies the review gate or ends the one-check window; the final round is unscoped.

````

#### K11 - `skills/loom-orchestration/SKILL.md` (+201 bytes)

Pin: `tests_doctrine_v2.rs::verdict_completion_doctrine_agrees_across_every_surface` (needle `lets the daemon complete a passing tree` stays).

Current:

````text
4. Dispute a round in one command:
   `loom stage dispute-findings <stage-id> --finding <id> ... --reason "..."`.
   Filing ends the session; a verdict that upholds no finding lets the daemon complete a passing tree. A fourth dispute of a kind means `NeedsHumanReview`.
````

Replacement:

````text
4. File every dispute you have, each kind with its own command; a round's findings in one:
   `loom stage dispute-findings <stage-id> --finding <id> ... --reason "..."`.
   Then run `loom stage verdict <stage-id> --wait 540`, again while it prints `pending`, and continue with what it prints. A session that ends its turn instead is replaced; a verdict that upholds no finding lets the daemon complete a passing tree. A fourth dispute of a kind means `NeedsHumanReview`.
````

#### K12 - `skills/loom-orchestration/SKILL.md` (+84 bytes)

Pin: `tests_doctrine_v2.rs::block_e_agrees_across_every_surface`.

Current:

````text
re-check failures with `loom check <stage-id> --criterion <n>`, then one re-review on the follow-up model, then complete. Run no `loom check` after the re-review; `loom stage complete` runs every criterion.
````

Replacement:

````text
re-check failures with `loom check <stage-id> --criterion <n>` and run `loom check <stage-id> --static`, then one re-review on the follow-up model, then complete. Run no other `loom check` after the re-review, except `--static` before the commit; `loom stage complete` runs every criterion.
````

### Group: Pin test


#### K5-mirror - `loom/src/orchestrator/signals/tests_doctrine_blocks.rs`

Pin: identical bytes to the skill edit K5.

Current:

````text
   Spawn `Explore` with `model: haiku` for locate-only sweeps (paths, symbols,
   call sites, where a string occurs); the default sonnet when the answer
   requires reading behavior. CODEX (effort xhigh) takes
   straightforward, well-specified implementation (one concern, pinned
   interfaces, mechanical acceptance, no git, no `.loom/`) when the stage lists
   codex in implementers, the lane is available and quota has
   room. No lane is first or default; list order means nothing.
````

Replacement:

````text
   Exploration beyond one graph lookup or one ranged read goes to `Explore` at
   `effort: high`, never to a main session on opus or fable: `model: haiku` for
   locate-only sweeps (paths, symbols, call sites, where a string occurs), the
   default sonnet when the answer requires reading behavior. CODEX (effort high)
   takes straightforward, well-specified implementation (one concern, pinned
   interfaces, mechanical acceptance, no git, no `.loom/`) when the stage lists
   codex in implementers, the lane is available and quota has
   room; a unit the plan marks algorithmically hard runs at xhigh. No lane is
   first or default; list order means nothing.
````

#### K7-mirror - `loom/src/orchestrator/signals/tests_doctrine_blocks.rs`

Pin: identical bytes to the skill edit K7.

Current:

````text
   haiku or codex wrote (those return to the tier that wrote the piece and
   escalate only on a failed fix), and no mainstream feature code. The

````

Replacement:

````text
   haiku or codex wrote (those return to sonnet or haiku, whichever wrote the
   piece, and escalate only on a failed fix; code codex wrote goes to
   `loom-software-engineer` and never back to codex), and no mainstream feature
   code. The

````

#### K8-mirror - `loom/src/orchestrator/signals/tests_doctrine_blocks.rs`

Pin: identical bytes to the skill edit K8.

Current:

````text
   sonnet, opus at effort medium, opus at `effort: high`; codex terra, sol,
   then Claude at the tier the piece needs. Never skip a tier or rerun one on
   the same failure.
````

Replacement:

````text
   sonnet, opus at effort medium, opus at `effort: high`. Codex writes first
   implementations only: a failing test, failed criterion or finding in code
   codex wrote starts at sonnet and never returns to codex. Codex terra, sol,
   then Claude at the tier the piece needs applies only to a job that returned
   no usable work. Never skip a tier or rerun one on the same failure.
````

### Group: Signal text


#### R1 - `loom/src/orchestrator/signals/helpers.rs`

Pin: `tests_doctrine_v2.rs::block_f_agrees_across_every_surface`, `exit_doctrine_contract_tests.rs` (8192-byte ceiling on the standard prefix).

Current:

````text
Filing ends your session. If the verdict changes nothing, loom reruns completion on your last-completed tree and completes on a pass. Else a new session starts.
````

Replacement:

````text
File each dispute with its own command, then run `loom stage verdict <stage-id> --wait 540` (again while it prints `pending`) and continue with what it prints. A session that ends its turn instead is replaced; if the verdict changes nothing, loom reruns completion on your last-completed tree and completes on a pass.
````

### Group: Pin test


#### R1-mirror - `loom/src/orchestrator/signals/tests_doctrine_v2.rs`

Pin: identical bytes to R1.

Current:

````text
Filing ends your session. If the verdict changes nothing, loom reruns completion on your last-completed tree and completes on a pass. Else a new session starts.
````

Replacement:

````text
File each dispute with its own command, then run `loom stage verdict <stage-id> --wait 540` (again while it prints `pending`) and continue with what it prints. A session that ends its turn instead is replaced; if the verdict changes nothing, loom reruns completion on your last-completed tree and completes on a pass.
````

### Group: Signal text


#### R2 - `loom/src/orchestrator/signals/v2_section_review.rs`

Pin: `tests_doctrine_v2.rs::block_e_agrees_across_every_surface`.

Current:

````text
re-check failures with `loom check <stage-id> --criterion <n>`, then one re-review on the follow-up model, then complete. Run no `loom check` after the re-review; `loom stage complete` runs every criterion.
````

Replacement:

````text
re-check failures with `loom check <stage-id> --criterion <n>` and run `loom check <stage-id> --static`, then one re-review on the follow-up model, then complete. Run no other `loom check` after the re-review, except `--static` before the commit; `loom stage complete` runs every criterion.
````

### Group: Pin test


#### R2-mirror-a - `loom/src/orchestrator/signals/tests_doctrine_v2.rs`

Pin: identical bytes to K12.

Current:

````text
re-check failures with `loom check <stage-id> --criterion <n>`, then one re-review on the follow-up model, then complete. Run no `loom check` after the re-review; `loom stage complete` runs every criterion.
````

Replacement:

````text
re-check failures with `loom check <stage-id> --criterion <n>` and run `loom check <stage-id> --static`, then one re-review on the follow-up model, then complete. Run no other `loom check` after the re-review, except `--static` before the commit; `loom stage complete` runs every criterion.
````

#### R2-mirror-b - `loom/src/orchestrator/signals/v2_section_tests.rs`

Pin: identical bytes to K12.

Current:

````text
re-check failures with `loom check <stage-id> --criterion <n>`, then one re-review on the follow-up model, then complete. Run no `loom check` after the re-review; `loom stage complete` runs every criterion.
````

Replacement:

````text
re-check failures with `loom check <stage-id> --criterion <n>` and run `loom check <stage-id> --static`, then one re-review on the follow-up model, then complete. Run no other `loom check` after the re-review, except `--static` before the commit; `loom stage complete` runs every criterion.
````

### Group: Signal text


#### R3 - `loom/src/orchestrator/signals/v2_section_review.rs`

Pin: `logic_review_contract_tests.rs` (needles `spawn ONE `loom-logic-prober` BY AGENT TYPE`, `first review round`, `never on a re-review`, `## Probe Report` all stay).

Current:

````text
const LOGIC_PROBE_BULLET: &str = "- Logic probe: when the change touches a logic-risk area \
    (parsing or formats, state machines, trust or permission decisions, check-then-use of one \
    resource, numeric width or boundary rules, concurrency or retries, a rule applied to a sibling \
    case) or the description carries an `INVARIANTS:` line, spawn ONE `loom-logic-prober` BY AGENT \
    TYPE, without `name`, after the workers return and before the first review round and the one \
    `loom check`; never on a re-review. Brief it with the changed files, the `INVARIANTS:` line, \
    the acceptance criteria and the build command. Snapshot the worktree before it and restore any \
    change it made per the orchestration skill's `references/logic-probe.md`, then paste its \
    `## Probe Report` into the first reviewer brief. Integration-verify runs one over the plan's \
    changed files in those areas before its `loom check`.\n";
````

Replacement:

````text
const LOGIC_PROBE_BULLET: &str = "- Logic probe: when the change touches a logic-risk area \
    (parsing or formats, state machines, trust or permission decisions, check-then-use of one \
    resource, numeric width or boundary rules, concurrency or retries, a rule applied to a sibling \
    case) or the description carries an `INVARIANTS:` line, spawn ONE `loom-logic-prober` BY AGENT \
    TYPE, without `name`, once every worker that writes a logic-risk file has returned (other \
    workers may still be out) and before the first review round and the one `loom check`; never on \
    a re-review. Brief it with the changed files, the `INVARIANTS:` line, the acceptance criteria \
    and the build command. Snapshot the files in its scope before it and restore any change it made \
    to them per the orchestration skill's `references/logic-probe.md`, then paste its \
    `## Probe Report` into the first reviewer brief that covers those files. Integration-verify \
    runs one over the plan's changed files in those areas before its `loom check`.\n";
````

#### R4 - `loom/src/orchestrator/signals/v2_section_review.rs`

Pin: `v2_section_tests.rs` (add a needle, see tests).

Current:

````text
         findings. A finding closes when a later round lists its id under `resolved`.\n\

````

Replacement:

````text
         findings. A finding closes when a later round lists its id under `resolved`.\n\
         - While other units are still being written, a finished unit may get a scoped review: \
         list its files in the reviewer brief and the reviewer echoes them as `scope:` in its \
         `loom-review` block. A scoped round never satisfies the gate and never ends the window \
         for the one `loom check`; the final round is unscoped and covers the whole change.\n\

````

#### R5 - `loom/src/orchestrator/signals/v2_section_review.rs`

Pin: `v2_section_tests.rs` line ~201 (`dispute-findings s1 --finding <id> ... --reason ...` needle stays).

Current:

````text
         `--finding` for each finding. File every dispute from one review round in one \
         command: each filing ends this session by design. A verdict that upholds no finding \
         lets loom rerun the completion of the tree your latest `loom stage complete` ran on \
         and complete the stage if it passes; any other verdict starts a fresh session.\n\

````

Replacement:

````text
         `--finding` for each finding. File every dispute from one review round in one \
         command and every other dispute you have with its own command, then run \
         `loom stage verdict {stage_id} --wait 540`, again while it prints `pending`, and \
         continue with what it prints. A session that ends its turn instead is replaced. A \
         verdict that upholds no finding lets loom rerun the completion of the tree your \
         latest `loom stage complete` ran on and complete the stage if it passes.\n\

````

#### R6 - `loom/src/orchestrator/signals/cache/blocks.rs`

Pin: `tests_doctrine_gate.rs` (needles `loom check`, `--criterion` stay); prefix ceiling 8192.

Current:

````text
for failed criteria, lint and format.
````

Replacement:

````text
for failed criteria, `loom check <stage-id> --static`, lint and format.
````

#### R7a - `loom/src/orchestrator/signals/format/helpers.rs`

Pin: `tests_commit_timing.rs` (finds the heading text only).

Current:

````text
(none failed: no check) → one re-review →
````

Replacement:

````text
(none failed: no check) and `loom check <stage-id> --static` → one re-review →
````

#### R7b - `loom/src/orchestrator/signals/format/helpers.rs`

Pin: none.

Current:

````text
Run no `loom check` between the last review round and `loom stage complete`: completion runs every criterion.
````

Replacement:

````text
Run no `loom check` between the last review round and `loom stage complete`, except `--static` before `loom stage commit`: completion runs every criterion.
````

#### R8 - `loom/src/orchestrator/signals/helpers.rs`

Pin: `tests_doctrine_gate.rs::signal_and_skill_forbid_a_check_before_completion` (needle is a prefix of the new line); prefix ceiling 8192.

Current:

````text
no `loom check` runs between the last review round and it\n
````

Replacement:

````text
no `loom check` runs between the last review round and it, except `--static`\n
````

#### R9 - `loom/src/orchestrator/signals/format/codex.rs`

Pin: `tests_doctrine_gate.rs::codex_job_doctrine_pins_sizing_and_brief_handoff` needle `twice the time at xhigh` becomes `only for a unit the plan marks as algorithmically hard`.

Current:

````text
Each job starts near 23,000 tokens. Budget twice the time at xhigh.
````

Replacement:

````text
Each job starts near 23,000 tokens. Use `--effort xhigh` only for a unit the plan marks as algorithmically hard, and budget twice the time for it.
````

#### R10 - `loom/src/orchestrator/signals/format/codex.rs`

Pin: `native_doctrine_contract_tests.rs`, `tests_codex_lane.rs` (neither quotes the bullet; add the needle in the native test).

Current:

````text
simple unit tests; sol takes substantial units and failed terra units; luna only on request.\n\

````

Replacement:

````text
simple unit tests; sol takes substantial units and failed terra units; luna only on request.\n\
         Codex writes first implementations only: a failing test, failed criterion or review finding in\n\
         code codex wrote goes to a Claude fix worker (`loom-software-engineer`, then the ladder), never\n\
         back to codex.\n\

````

#### R11 - `loom/src/orchestrator/signals/format/codex_native.rs`

Pin: `codex_native.rs` test `native_text_interpolates_models_and_effort` (see tests).

Current:

````text
Budget twice the time at xhigh. Keep peak context\n
````

Replacement:

````text
Use `--effort xhigh` only for a unit the plan marks as algorithmically hard, and budget twice the time for it. Keep peak context\n
````

#### R12 - `loom/src/orchestrator/signals/format/codex_native.rs`

Pin: `native_text_names_every_command` (add needles).

Current:

````text
            "  file-sized changes on sol, about 12 on terra. At the deadline the host cancels the worker and it ends\n",
            "  timed out: the unit was too large. A timed-out unit is NEVER restarted as is: re-split against its\n",
            "  partial tree, giving each part its own unit id. A retry of the same logical unit keeps the SAME unit id.\n",
````

Replacement:

````text
            "  file-sized changes on sol, about 12 on terra. At the deadline the host cancels the worker after one\n",
            "  hand-off turn and it ends timed out: the unit was too large. Its `report.md` (first line `TIMED OUT:\n",
            "  partial work`; `loom subagents result --worker codex:<unit-id>` prints it) says what is finished, what\n",
            "  remains in order and what a successor must know. A timed-out unit is NEVER restarted as is: re-split\n",
            "  against its partial tree and that report, giving each part its own unit id. A retry of the same logical\n",
            "  unit keeps the SAME unit id.\n",
````

#### R13 - `loom/src/orchestrator/signals/format/codex_native.rs`

Pin: `native_text_names_every_command` (add needles).

Current:

````text
        "  request for it is refused. The host admits at most 6 running workers per stage.\n",

````

Replacement:

````text
        "  request for it is refused. The host admits at most 6 running workers per stage.\n",
        "- CHAIN a unit's ordered jobs by starting them together: give each later job `--after codex:<earlier unit-id>`\n",
        "  (repeatable). The host starts it when every predecessor ended in success and cancels it, naming the\n",
        "  predecessor, when one failed, timed out or was cancelled. A queued job holds none of the 6 slots (a stage\n",
        "  holds at most 32 queued) and has no stall clock, so one watch with a `--worker codex:<unit-id>` per job\n",
        "  covers the chain. Order work in a chain, never in a wave.\n",

````

#### R14 - `loom/src/codex.rs`

Pin: `tests_doctrine.rs:173`, `allocation_contract_tests.rs::codex_section_names_the_sol_spawn_form` (interpolate the constant).

Current:

````text
pub const CODEX_IMPLEMENTER_EFFORT: &str = "xhigh";
````

Replacement:

````text
pub const CODEX_IMPLEMENTER_EFFORT: &str = "high";
````

#### R15 - `loom/src/commands/stage/dispute_transport.rs`

Pin: new file `dispute_next_step.rs` with its own test (TP9); the file stays at or under 400 lines.

Current:

````text
                "The stage is now in NeedsAdjudication and this session's turn is over. When \
                 the verdict is applied, or when the dispute escalates to human review, the \
                 daemon writes this session's handoff and retires it; a verdict then starts a \
                 fresh session {}. Do not continue working the stage and do not \
                 run `loom stage complete` — this session may end now.",
                wording.successor
````

Replacement:

````text
                "{}",
                next_step(stage_id, wording.successor)
````

#### R16 - `loom/src/verify/completion/guidance.rs`

Pin: `guidance_tests.rs::failure_guidance_names_every_route` (add a needle).

Current:

````text
Commit first; filing ends this session by design:
````

Replacement:

````text
Commit first, file each dispute, then run `loom stage verdict <stage-id> --wait 540` and continue with what it prints:
````

#### R17 - `loom/src/orchestrator/signals/contract/rules.rs`

Pin: `contract_tests.rs::contract_rules_name_the_formatter_and_size_limits` (needles stay; add `commit hook`).

Current:

````text
     the freeze runs the stage's formatter, lint and search checks over what you wrote \
     (run them first), and a frozen file cannot change afterwards.\n\
````

Replacement:

````text
     the freeze runs the stage's formatter, lint and search checks over what you wrote \
     (run them first), and a frozen file cannot change afterwards. The stage's commit also \
     passes every frozen file through the repository's commit hook: read the hook first \
     and keep the files inside its formatter, size limits and lints that need no build.\n\
````

#### R18 - `loom/src/orchestrator/signals/contract/choose.rs`

Pin: `contract/choices_tests.rs` (needle `--cwd <id>=<dir>` stays).

Current:

````text
holding the runner's root marker as committed at
````

Replacement:

````text
holding the runner's root marker or being that runner's package root, as committed at
````

#### R18b - `loom/src/orchestrator/signals/contract/choose.rs`

Pin: same.

Current:

````text
daemon refuses a directory whose marker you added yourself.
````

Replacement:

````text
daemon refuses a directory whose marker or package file you added yourself.
````

### Group: Hooks


#### H-_common.sh - `loom-hooks/_common.sh`

Pin: `loom-hooks/tests/codex-forward-guard-native-lane.sh` (matches the prefix `loom subagents start --provider codex --unit-id <unit>` only).

Current:

````text
--model <tier> --effort xhigh'
````

Replacement:

````text
--model <tier> --effort high'
````

#### H-codex-forward-guard.sh - `loom-hooks/codex-forward-guard.sh`

Pin: `loom-hooks/tests/codex-forward-guard-native-lane.sh` (matches the prefix `loom subagents start --provider codex --unit-id <unit>` only).

Current:

````text
--model gpt-6.1-terra --effort xhigh --write [--unit-id <unit>]
````

Replacement:

````text
--model gpt-6.1-terra --effort high --write [--unit-id <unit>]
````

### Group: Plan writer


#### P1 - `skills/loom-plan-writer/SKILL.md`

Pin: `exploration_doctrine_contract_tests.rs` (words around the sentence stay).

Current:

````text
Budget twice the time at xhigh.
````

Replacement:

````text
Use `--effort xhigh` only for a unit the plan marks as algorithmically hard, and budget twice the time for it.
````

#### P2 - `skills/loom-plan-writer/SKILL.md`

Pin: none.

Current:

````text
Re-split a
timeout against its partial tree.
````

Replacement:

````text
Re-split a
timeout against its partial tree and the unit's `report.md` (first line `TIMED OUT: partial work`).
````

#### P3 - `skills/loom-plan-writer/SKILL.md`

Pin: none.

Current:

````text
Up to 6 jobs run
at once; waves follow real dependencies, never that cap.
````

Replacement:

````text
Up to 6 jobs run
at once; waves follow real dependencies, never that cap, and a job that needs only an earlier job of its unit queues behind it with `--after codex:<unit>`.
````

#### P4 - `skills/loom-plan-writer/SKILL.md`

Pin: none.

Current:

````text
Codex runs no fixture-backed tests and touches no git or `.loom/`.
````

Replacement:

````text
Codex runs no fixture-backed tests and touches no git or `.loom/`. Codex writes first implementations only: a failing test, failed criterion or review finding in code codex wrote goes to a Claude fix worker, never back to codex.
````

#### P5 - `skills/loom-plan-writer/SKILL.md`

Pin: none.

Current:

````text
Never plan a stage that relies on a handoff to complete.
````

Replacement:

````text
Never plan a stage that relies on a handoff to complete.

**Plan every stage to finish in under 90 minutes of wall-clock time.** Estimate the critical path: the slowest worker chain, plus the logic probe when the stage has logic-risk files, plus one review round and its fixes. A stage whose estimate passes 90 minutes is split at a seam (Section 5) or says in its description why it cannot be.
````

#### P6 - `skills/loom-plan-writer/SKILL.md`

Pin: none.

Current:

````text
The stage waits for its slowest chain.
````

Replacement:

````text
The stage waits for its slowest chain.
- **No tree-editing pass on the critical path.** Never prescribe a pass that edits and restores the tree across a whole stage (a mutation run over the contracts): nothing can run beside it, and the freeze already proves each contract red. To ask for more, have the first-round reviewer judge each contract against its `rejects` text.
````

#### P7a - `skills/loom-plan-writer/SKILL.md`

Pin: `tests_doctrine_v2.rs::verdict_completion_doctrine_agrees_across_every_surface` (needle `lets the daemon complete the stage without a session` stays; stale phrases absent).

Current:

````text
Filing a dispute ends the stage session by design, so the agent never waits on a verdict.
````

Replacement:

````text
A stage session files every dispute it has, then waits with `loom stage verdict <stage-id> --wait 540` (again while it prints `pending`) and continues with what it prints; a session that ends its turn instead is replaced.
````

#### P7b - `skills/loom-plan-writer/SKILL.md`

Pin: same.

Current:

````text
every other verdict, and a failing rerun, starts a fresh session with the verdict.
````

Replacement:

````text
every other verdict, and a failing rerun, reaches the waiting session through `loom stage verdict` and starts a fresh session with the verdict only when none waits.
````

#### P8a - `skills/loom-plan-writer/references/v2-contracts.md`

Pin: same.

Current:

````text
Filing ends the session by design, so the agent never waits on a verdict.
````

Replacement:

````text
A stage session files every dispute it has, then waits with `loom stage verdict <stage-id> --wait 540` (again while it prints `pending`) and continues with what it prints; a session that ends its turn instead is replaced.
````

#### P8b - `skills/loom-plan-writer/references/v2-contracts.md`

Pin: same.

Current:

````text
every other verdict, and a failing rerun, starts a fresh session with the verdict.
````

Replacement:

````text
every other verdict, and a failing rerun, reaches the waiting session through `loom stage verdict` and starts a fresh session with the verdict only when none waits.
````

#### P9 - `skills/loom-plan-writer/references/v2-contracts.md`

Pin: none.

Current:

````text
filing ends the session by design, and each filing costs a judge session plus, unless its verdict lets the daemon complete the stage, a fresh session.
````

Replacement:

````text
file every other dispute the stage has before waiting: each filing costs a judge session, and the session waits once with `loom stage verdict <stage-id> --wait 540` for all of them, so a verdict that ends the wait costs no fresh session.
````

#### P10 - `skills/loom-plan-writer/references/v2-contracts.md`

Pin: none.

Current:

````text
re-check only the failed criteria with `--criterion <n>` and re-review the changed files, then complete.
````

Replacement:

````text
re-check only the failed criteria with `--criterion <n>`, run `loom check <stage-id> --static`, and re-review the changed files, then complete.
````

#### P11 - `skills/loom-plan-writer/references/v2-contracts.md`

Pin: none (replace both occurrences: the `cwd` row and the `runner` row). Occurrences: 2.

Current:

````text
holding the runner's root marker as committed at the stage's base)
````

Replacement:

````text
holding the runner's root marker or being its package root, as committed at the stage's base)
````

#### P11b - `skills/loom-plan-writer/references/v2-contracts.md`

Pin: none.

Current:

````text
Omitted: the nearest ancestor of the file holding the runner's config or project file (`bunfig.toml` for `bun-test`, `Cargo.toml`, `go.mod`, a `vitest`/`jest`/`mocha` config, `pubspec.yaml`, `phpunit.xml`, ...), up to the worktree root, else `working_dir`.
````

Replacement:

````text
Omitted, in this order: the nearest ancestor of the file holding the runner's root marker (`bunfig.toml` for `bun-test`, `Cargo.toml`, `go.mod`, a `vitest`/`jest`/`mocha` config, `pubspec.yaml`, `phpunit.xml`, ...), then the nearest ancestor that project detection reports as a package whose runner is this adapter, then `working_dir`.
````

#### P12 - `skills/loom-plan-writer/references/v2-contracts.md`

Pin: none.

Current:

````text
The freeze refuses a red whose output shows an environment failure (a refused sandbox, no name resolution, a read-only file system), which proves nothing about the implementation.
````

Replacement:

````text
The freeze refuses a red whose output shows an environment failure (a refused sandbox, no name resolution, a read-only file system), which proves nothing about the implementation. For the JS adapters (`vitest`, `jest`, `mocha`, `bun-test`, `node-test`) it also refuses a red whose output shows an unresolved bare package (`Cannot find package '<name>'`, `Cannot find module '<name>'`, `Failed to resolve import "<name>"`): the run directory is wrong, and the refusal names it and the package. A relative import that does not resolve stays an accepted red.
````

#### P13 - `skills/loom-plan-writer/references/v2-contracts.md`

Pin: none.

Current:

````text
- **Keep contracts few**: one per risk area that applies, plus the behaviour the stage exists to add.
````

Replacement:

````text
- **Keep contracts few**: one per risk area that applies, plus the behaviour the stage exists to add. `loom plan verify` warns on a `standard` stage with more than 16 contracts, naming the stage and the count; split it at a seam.
````

#### P14 - `skills/loom-plan-writer/references/v2-contracts.md`

Pin: none.

Current:

````text
an upheld finding stays open. The stage signal carries this procedure,
````

Replacement:

````text
an upheld finding stays open. A round whose block lists `scope:` files covers only those files: it records findings but never satisfies the gate, and `loom stage review status` labels it. The stage signal carries this procedure,
````

#### P15a - `skills/loom-plan-writer/references/codex-implementers.md`

Pin: `exploration_doctrine_contract_tests.rs` (reference text; other words stay).

Current:

````text
always at effort xhigh. A plan names the implementer,
````

Replacement:

````text
at effort high (`xhigh` only for a unit the plan marks as algorithmically hard). A plan names the implementer,
````

#### P15b - `skills/loom-plan-writer/references/codex-implementers.md`

Pin: same.

Current:

````text
— always effort xhigh, and a DISJOINT file set
````

Replacement:

````text
— at effort high, and a DISJOINT file set
````

#### P15c - `skills/loom-plan-writer/references/codex-implementers.md`

Pin: same.

Current:

````text
At xhigh,
   budget twice the time.
````

Replacement:

````text
Use xhigh only for a unit the plan marks as algorithmically hard, and
   budget twice the time for it.
````

#### P15d - `skills/loom-plan-writer/references/codex-implementers.md`

Pin: same.

Current:

````text
Loom cancels a unit at the deadline. Re-split a timed-out job against its partial tree; never
   restart it as is.
````

Replacement:

````text
Loom cancels a unit at the deadline after one hand-off turn; the unit's `report.md` (first line `TIMED OUT: partial work`) says what is finished, what remains in order and what a successor must know. Re-split a timed-out job against its partial tree and that report; never restart it as is. Ordered jobs of one unit start together, each later job with `--after codex:<earlier unit>`: loom starts it when every predecessor succeeded and cancels it, naming the predecessor, when one failed, timed out or was cancelled. One watch covers the chain.
````

#### P15e - `skills/loom-plan-writer/references/codex-implementers.md`

Pin: same.

Current:

````text
xhigh budgets twice the high-effort time.
````

Replacement:

````text
an xhigh unit (only one the plan marks as algorithmically hard) budgets twice the high-effort time.
````

#### P15f - `skills/loom-plan-writer/references/codex-implementers.md`

Pin: same.

Current:

````text
— always effort xhigh; an overrun
````

Replacement:

````text
— effort high, xhigh only for a unit the plan marks as algorithmically hard; an overrun
````

#### P15g - `skills/loom-plan-writer/references/codex-implementers.md`

Pin: same.

Current:

````text
**Claude** when any of these holds:


````

Replacement:

````text
**Claude** when any of these holds:

- the work is a fix: a failing test, failed criterion or review finding in code codex wrote goes to a Claude fix worker (`loom-software-engineer`, then the ladder), never back to codex; the ladder's codex step applies only to a job that returned no usable work;

````

#### P16a - `skills/loom-plan-writer/references/stage-sizing.md`

Pin: none.

Current:

````text
opus at effort high, with every attempt and its evidence in the new brief.**
````

Replacement:

````text
opus at effort high, with every attempt and its evidence in the new brief. A failing test or finding in code codex wrote starts at sonnet and never returns to codex.**
````

#### P16b - `skills/loom-plan-writer/references/stage-sizing.md`

Pin: none.

Current:

````text
Codex job
sizing uses the measured model rates, context and deadline in `codex-implementers.md`.
````

Replacement:

````text
Codex job
sizing uses the measured model rates, context and deadline in `codex-implementers.md`.

**Estimate the critical path in minutes.** The slowest worker chain, plus the logic probe, plus one review round and its fixes; past 90 minutes the stage is split at a seam or its description says why not (`SKILL.md` Section 4).
````

### Group: Language skill


#### P17 - `skills/loom-typescript/SKILL.md`

Pin: `tests_doctrine_v2.rs::every_adapter_is_named_in_its_language_skill` (adapter names stay).

Current:

````text
joined by single spaces (mocha calls it the full title).
````

Replacement:

````text
joined by single spaces (mocha calls it the full title). Write it with single spaces for every runner: loom builds the vitest `-t` pattern from these words and matches the titles joined by ` > ` or by a space, so one value selects the test on either vitest.
````

### Group: Agent


#### P18 - `agents/loom-code-reviewer.md`

Pin: `logic_review_contract_tests.rs`, `tests_doctrine_gate.rs` quote other reviewer sentences.

Current:

````text
- The block is the last thing in your message. Nothing follows it.
````

Replacement:

````text
- **`scope`** (optional): when your brief lists files to review alone, add `"scope": ["src/a.rs", ...]` with exactly those worktree-relative paths, no globs. Loom records a scoped round when none of them changed while you ran; a scoped round never satisfies the review gate. Without a scope in your brief, omit the key.
- The block is the last thing in your message. Nothing follows it.
````

### Group: Probe reference


#### L1 - `skills/loom-orchestration/references/logic-probe.md`

Pin: none.

Current:

````text
It runs once per stage, after the implementation workers return and before the first review round
and the stage's one `loom check`, never on a re-review round.
````

Replacement:

````text
It runs once per stage, once every worker that writes a logic-risk file has returned (workers on other files may still be out) and before the first review round and the stage's one `loom check`, never on a re-review round. Its snapshot and restore cover its scope, the files its brief lists, so files other workers are still writing are never touched. Its report goes to the first reviewer that covers those files, scoped or not.
````

#### L2 - `skills/loom-orchestration/references/logic-probe.md`

Pin: none.

Current:

````text
The stage's work is still uncommitted, so the snapshot is what protects it. Take it from the
worktree root after the workers return:

```bash
snap="$LOOM_SCRATCH_DIR/pre-probe"; mkdir -p "$snap"
sum='command -v sha256sum >/dev/null && exec sha256sum -- "$@"; exec shasum -a 256 -- "$@"'
git ls-files -z -c -o --exclude-standard | xargs -0 sh -c "$sum" sh > "$snap/before.sha" 2>/dev/null
{ git diff -z --name-only HEAD; git ls-files -z -o --exclude-standard; } > "$snap/dirty"
tar --null -T "$snap/dirty" -cf "$snap/dirty.tar" 2>/dev/null
```
````

Replacement:

````text
The stage's work is still uncommitted, so the snapshot is what protects it. It covers the
prober's scope only: the files its brief lists, never empty, because an empty `xargs` input
would list the whole tree. Take it from the worktree root once the workers of those files have
returned:

```bash
snap="$LOOM_SCRATCH_DIR/pre-probe"; mkdir -p "$snap"
printf '%s\0' <scope file> ... > "$snap/scope"
sum='command -v sha256sum >/dev/null && exec sha256sum -- "$@"; exec shasum -a 256 -- "$@"'
xargs -0 git ls-files -z -c -o --exclude-standard -- < "$snap/scope" | xargs -0 sh -c "$sum" sh > "$snap/before.sha" 2>/dev/null
{ xargs -0 git diff -z --name-only HEAD -- < "$snap/scope"; xargs -0 git ls-files -z -o --exclude-standard -- < "$snap/scope"; } > "$snap/dirty"
tar --null -T "$snap/dirty" -cf "$snap/dirty.tar" 2>/dev/null
```
````

#### L3 - `skills/loom-orchestration/references/logic-probe.md`

Pin: none.

Current:

````text
{ git diff -z --name-only HEAD; git ls-files -z -o --exclude-standard; } 2>/dev/null | cmp - "$snap/dirty"
````

Replacement:

````text
{ xargs -0 git diff -z --name-only HEAD -- < "$snap/scope"; xargs -0 git ls-files -z -o --exclude-standard -- < "$snap/scope"; } 2>/dev/null | cmp - "$snap/dirty"
````

#### L4 - `skills/loom-orchestration/references/logic-probe.md`

Pin: none.

Current:

````text
git ls-files -z -c -o --exclude-standard | xargs -0 sh -c "$sum" sh > "$snap/after.sha" 2>/dev/null
````

Replacement:

````text
xargs -0 git ls-files -z -c -o --exclude-standard -- < "$snap/scope" | xargs -0 sh -c "$sum" sh > "$snap/after.sha" 2>/dev/null
````

#### L5 - `skills/loom-orchestration/references/logic-probe.md`

Pin: none.

Current:

````text
Gitignored files (build output) are outside the snapshot by design.
````

Replacement:

````text
Gitignored files (build output) and files outside the scope are outside the snapshot by design: the prober writes only to its scratch workspace, so a path it creates elsewhere is not detected.
````

### Group: README


#### D1 - `README.md`

Pin: none.

Current:

````text
all at effort `xhigh`.
````

Replacement:

````text
all at effort `high` (`xhigh` only for a unit the plan marks as algorithmically hard).
````

#### D2 - `README.md`

Pin: none.

Current:

````text
which return to the tier that wrote the piece and escalate only on a failed fix;
````

Replacement:

````text
which return to Sonnet or Haiku, whichever wrote the piece, and escalate only on a failed fix, while fixes to code Codex wrote go to a Claude fix worker and never back to Codex;
````

#### D3 - `README.md`

Pin: none.

Current:

````text
and for `Explore` locate-only sweeps;
````

Replacement:

````text
and for `Explore` locate sweeps (Sonnet when the answer needs reading behaviour, both at effort high, and a main session on Opus or Fable never sweeps the codebase itself);
````

#### D4 - `README.md`

Pin: none.

Current:

````text
A fix round re-runs only the failed criteria with `--criterion <n>`.
````

Replacement:

````text
A fix round re-runs only the failed criteria with `--criterion <n>`, and `loom check <stage-id> --static` runs the tree-reading gates alone.
````

#### D5 - `README.md`

Pin: none.

Current:

````text
--model <model> --effort xhigh
loom request status
````

Replacement:

````text
--model <model> --effort high
loom request status
````

#### D6 - `README.md`

Pin: none.

Current:

````text
so one filing names every such criterion. A credential,
````

Replacement:

````text
so one filing names every such criterion. After filing, the session runs `loom stage verdict <stage-id> --wait 540` (again while it prints `pending`) and continues with what it prints. A credential,
````

#### D7 - `README.md`

Pin: none.

Current:

````text
loom stage dispute-criteria <stage-id> --field impact-tests --test <id>... --reason <text>  # Plan version 2: challenge failing impact-selected tests the stage did not cause

````

Replacement:

````text
loom stage dispute-criteria <stage-id> --field impact-tests --test <id>... --reason <text>  # Plan version 2: challenge failing impact-selected tests the stage did not cause
loom stage verdict <stage-id> --wait <secs>   # Block until every open dispute of the stage has an applied verdict, then print each ruling, the feedback and every amended criterion or re-frozen contract; prints `pending` at the timeout

````

#### D8 - `README.md`

Pin: none.

Current:

````text
loom check <stage-id> --criterion <n> --at-base   #
````

Replacement:

````text
loom check <stage-id> --static   # Run only the gates that read the tree (wiring, reachable, unwired files, duplicate symbols, knowledge, frozen-file hashes, test integrity); exempt from the check timing refusals; exits non-zero on a gap
loom check <stage-id> --criterion <n> --at-base   #
````

#### D9 - `README.md`

Pin: none.

Current:

````text
--model <model> --effort <effort>

````

Replacement:

````text
--model <model> --effort <effort> [--after codex:<unit>]...

````

## Test edits (pins that change with the text)

All paths under `loom/src/orchestrator/signals/` unless stated.

**TP1. `tests_doctrine_gate.rs`**, test `codex_job_doctrine_pins_sizing_and_brief_handoff`: in the needle array replace
`"twice the time at xhigh",` with `"only for a unit the plan marks as algorithmically hard",`.

**TP2. `tests_doctrine.rs`** (about line 173, inside `block_b_agrees_across_every_surface`): replace
`BLOCK_B.contains(crate::codex::CODEX_IMPLEMENTER_EFFORT),` with
`BLOCK_B.contains(&format!("CODEX (effort {})", crate::codex::CODEX_IMPLEMENTER_EFFORT)),`.
The bare word `high` occurs in BLOCK_B for haiku, so the old assertion would pass for any constant that is a substring of the text.

**TP3. `format/codex_native.rs`** test module: in `native_text_interpolates_models_and_effort` replace
`assert!(text.contains("--effort xhigh"));` with `assert!(text.contains("--effort high"));`. In
`native_text_names_every_command` add the needles `"--after codex:"`, `"TIMED OUT: partial work"`,
`"only for a unit the plan marks as algorithmically hard"` and `"Order work in a chain, never in a wave"`
(the test collapses whitespace first).

**TP4. `v2_section_tests.rs`**, the test that asserts `File every dispute from one review round in one command`
(about line 198): add `assert!(content.contains("`loom stage verdict s1 --wait 540`"));`,
`assert!(content.contains("`scope:`"));`, `assert!(content.contains("once every worker that writes a logic-risk file has returned"));`
and `assert!(!content.contains("each filing ends this session by design"));`.

**TP5. `tests_size.rs`**: `CLAUDE_MD_TEMPLATE_MAX_BYTES` and `ORCHESTRATION_SKILL_MAX_BYTES` to the measured sizes, with the
doc comments from "Byte budget". Do not touch the prefix constants unless the measurement below fails.

**TP6. `tests_doctrine_blocks.rs`** `RETIRED_PHRASES`: append, each assembled with `concat!` as the file requires:

```text
    // Retired with the fix lane: a fix for code codex wrote goes to a Claude fix worker, never to the author tier.
    concat!("return to the tier that ", "wrote the piece"),
    // Retired with effort high: codex implementers run at high; xhigh is for a unit the plan marks algorithmically hard.
    concat!("always at effort ", "xhigh"),
    concat!("always effort ", "xhigh"),
    concat!("twice the time at ", "xhigh"),
    concat!("CODEX (effort ", "xhigh)"),
    // Retired with `loom stage verdict`: filing a dispute no longer ends the session.
    concat!("Filing ends your ", "session"),
    concat!("Filing ends the ", "session"),
    concat!("ends this session ", "by design"),
    concat!("ends the stage session ", "by design"),
```

**TP7. `contract_tests.rs`**, `contract_rules_name_the_formatter_and_size_limits`: add
`assert!(content.contains("the repository's commit hook"));`.

**TP8. `loom/src/verify/completion/guidance_tests.rs`**: add `"loom stage verdict <stage-id> --wait 540",` to the route array.

**TP9. New `loom/src/commands/stage/dispute_next_step.rs`**, declared as `mod dispute_next_step;` beside `mod dispute_transport;` in
`loom/src/commands/stage/mod.rs`, and used by `dispute_transport.rs` through `use super::dispute_next_step::next_step;`:

```rust
//! What a session reads after it files a dispute.

/// The step printed after `Filed dispute #<id>`: file the other disputes, then wait for the verdict.
pub(super) fn next_step(stage_id: &str, successor: &str) -> String {
    format!(
        "The stage is now in NeedsAdjudication. File every other dispute you have, each kind with its own \
         command, then run `loom stage verdict {stage_id} --wait 540` (again while it prints `pending`) and \
         continue with what it prints. A session that ends its turn instead is retired when the verdict is \
         applied, and a fresh session starts {successor}. Do not run `loom stage complete` while a dispute is open."
    )
}

#[cfg(test)]
#[path = "dispute_next_step_tests.rs"]
mod tests;
```

`dispute_next_step_tests.rs` asserts that `next_step("s1", "with the verdict applied")` contains
`loom stage verdict s1 --wait 540`, `pending` and `with the verdict applied`, and contains neither `turn is over` nor
`this session may end now` (those strings fail on the old text). `dispute_transport.rs` holds exactly 400 lines now; the
edit R15 removes five lines and adds two, and the new `use` adds one. Keep it at or under 400.
`handle_response` shrinks, so lower its row in `loom/maintainability-baseline.txt` if the maintainability test reports a row to tighten.

## Traps

- BLOCK_B mirror rows (K5, K7, K8 and their `-mirror` rows) must carry identical bytes: the lines wrap at column 80 with a
  three-space indent in both files. `tests_doctrine.rs::block_b_agrees_across_every_surface` fails on one differing byte.
- BLOCK_E exists in four files (K12, R2, R2-mirror-a, R2-mirror-b) and BLOCK_F in two (R1, R1-mirror). Edit all of them.
- Rust string literals: a `\` at a line end drops the next line's leading whitespace, so keep the space before it. Rows quote
  the source, including `\n` and `\`.
- `allocation_contract_tests.rs` fails the skill if it contains the backticked form `effort: xhigh`. The replacement text writes
  `xhigh` bare. `effort: high` is allowed.
- Prefix ceiling: `generate_stable_prefix()` must stay at or under 8,192 bytes (`tests_size.rs`, `exit_doctrine_contract_tests.rs`).
  R1, R6 and R8 add 210 source bytes to it. Run `cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::tests_size`
  and `orchestrator::signals::exit_doctrine` after step 3. When the prefix is over, shorten R8 to nothing (the skill and BLOCK_E
  carry the exception) and R6 to "`--criterion <n> ...` and `--static`". Raising either constant is the last resort and needs the reason in the doc comment.
- `loom stage verdict`, `loom check --static` and `--after` are added by earlier stages. Before writing, confirm each
  flag and spelling with `rg -n 'verdict|static|after' loom/src/cli`; when one differs, write the real spelling and record
  `loom memory note "plan-conflict: D<n> ..."`. R12 and P15d assume `loom subagents result --worker codex:<unit-id>` prints the
  hand-off `report.md`; when it does not, name the command that does.
- Do not edit `loom-hooks/_relay_kinds.sh`: the shell mirror needs no change (see `contract-surface.md`).
- Markdown edits: no trailing spaces; a list stays a list (blank line before and after); every fenced block names a language.
  `bunx markdownlint-cli2 <file>` must pass for each edited `.md` outside `doc/plans/`.
- Knowledge claims that this stage makes stale. Do not write knowledge files (stage rule); record each with
  `loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>"`:
  `architecture/codex-plugin.md` (`CODEX_IMPLEMENTER_EFFORT = "xhigh"`), `patterns/subagent-hierarchy.md` (the codex effort `xhigh` and
  "return to the tier that wrote the piece"), `patterns/doctrine-cross-surface.md` (the template and skill byte caps, 20,388 and 21,794; the
  Filing-ends-the-session wording of BLOCK-F), `concerns/agent-rule-bending-hardening.md` (BLOCK-F wording).
- Rows T4 to T8 delete text; each is one sentence nothing pins. Do not delete anything else to make room.

## Tests to run (module filters, from the repository root)

```bash
cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals
cargo test --manifest-path loom/Cargo.toml --lib commands::stage
cargo test --manifest-path loom/Cargo.toml --lib verify::completion::guidance
cargo test --manifest-path loom/Cargo.toml --lib commands::subagents::render
cargo test --manifest-path loom/Cargo.toml --test maintainability
cargo fmt --manifest-path loom/Cargo.toml --check
```

The first filter covers every doctrine pin (`tests_doctrine*`, `allocation_contract_tests`, `native_doctrine_contract_tests`,
`tests_codex_lane`, `exploration_doctrine_contract_tests`, `exit_doctrine_contract_tests`, `tests_size`, `tests_guidance_manifest`,
`v2_section*`, `contract_tests`, and the three frozen contract files). Shell hook tests that name the edited hook text:
`bash loom-hooks/tests/codex-forward-guard-native-lane.sh`.

