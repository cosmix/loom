Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `doctrine`, worker `w4-runtime-doc`, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: byte ceilings with 4 bytes of room on the template and none on the skill, and the literal "share a design decision" pinned on six surfaces). Builds D1 (units replace the worker table), D2 (the contract writer works beside the implementers), D3 (claims and waive), D4 (regenerated paths), D5 (one standard stage needs no integration-verify) in the five files below.

## Files you own

- `skills/loom-orchestration/SKILL.md` (28,966 bytes at d1f0d20c6; ceiling 28,966)
- `CLAUDE.md.template` (21,746 bytes at d1f0d20c6; ceiling 21,750)
- `agents/loom-lead-engineer.md`
- `README.md`
- `commands/pressure.md`, `codex/skills/pressure/SKILL.md`, `loom/src/pressure/agy_review.md` (one sentence, the same in all three)

Files you read only: `loom-hooks/_subagent-preamble.txt` (no edit; row P1 says why), `doc/plans/briefs/compiled-plans/common.md` (sections "The unit schema", "Stage `plan-claims`", "Stage `regenerated-merge`", "Stage `single-stage`", "Stage `contract-beside`"). You never edit tests, Rust, skills/loom-plan-writer or other agents.

## Code map (read at 3d7d3271f; the template and README rows read again at 30ecfcef1)

Read again at 30ecfcef1: the sentinels of rows T1, T2 and R1 to R9 each stand where they stood at 3d7d3271f, once each ("share a design decision" twice in README.md), at the same lines. Between the two commits the template grew by 7 bytes in the closing paragraph of its Rule 7 ("codex or agy for straightforward"), a sentence no row edits, and README.md changed ten lines (`loom pressure`, `loom usage`, `loom ask`, the live dashboard, token flow, the quota poller), none of them a line a row touches.

Every row below is a sentinel found with `rg -nF '<sentinel>' <file>`, then replaced. Line numbers are hints at 3d7d3271f. Plan 1's doctrine stage and the agy plan edit these files before you run: read the map again at the stage base, anchor by sentinel never by line, and report a sentinel that moved or vanished. A sentinel gone because plan 1 deleted its sentence needs no edit (the row says which rows plan 1 touches).

## Pinned literals (rg -F each after your edits; never lose one)

"share a design decision" on the template, the orchestration skill, agents/loom-lead-engineer.md (description line and body) and README.md; every Rule 7 text of the template and the skill; the 40 frozen template lines (never edit a template heading or bullet; if an edit would hit one, stop and report). New needles the contract file looks for: the orchestration skill holds "units section" and lacks "With an `EXECUTION PLAN`"; the lead-engineer agent holds "units section" and "share a design decision"; README lacks "merges it by regenerating". Add no needle to the template. No sentence inside the Rule 7 block of the skill (the block `tests_doctrine_blocks.rs` pins byte for byte as `BLOCK_B`), inside the template's Rule 7, or inside the blocks the tests name `BLOCK_E` and `BLOCK_F` is edited by any row below; an edit a row would need there is reported and not made.

## Steps: sentinels and replacements

Replacement text is pasted word for word; `<...>` placeholders stay as written. Examples carry three ecosystems.

### Orchestration skill (skills/loom-orchestration/SKILL.md)

#### Row O1. Context order sentence

Sentinel: `scan for \`EXECUTION PLAN\` blocks, and spawn per Rule 6`. Plan 1: no (its rows O1 to O14 edit Rule 4, Rule 6 and Rule 7 sentences, not this one). Replace the span with (54 bytes cut, 68 added):

```text
read the units section of your stage signal, and staff it per Rule 6
```

#### Row O2. The EXECUTION PLAN paragraph

Sentinel: `With an \`EXECUTION PLAN\` block`. Plan 1: no. Replace the whole paragraph that starts there and ends "dependencies." (286 bytes cut) with one paragraph (842 bytes added):

```text
Staff a stage from the units section of its signal: one worker per unit, on its lane (haiku `loom-software-developer`, sonnet `loom-software-engineer`, opus `loom-senior-software-engineer`, or `loom-lead-engineer` when the unit's risk is open-design; codex and agy units through `loom subagents start` with the unit id and brief). Units with an empty `after` start together in ONE message; a unit with `after` starts once those returned. A held unit is not started: read its failures, run `loom stage units amend <stage-id> <unit-id>` with the corrected `--owns`, `--creates` or `--changes`, and start it when the answer says it is released. A worker proves its unit with its `check` commands through `loom test [--timeout-secs <n>] -- <command>`. Every prompt carries the preamble, assignment, files owned/read-only, acceptance, task detail.
```

Plan 2 has merged: `loom test [--timeout-secs <TIMEOUT_SECS>] -- <COMMAND>...` exists at d1f0d20c6. Do not invent other options.

#### Row O3. Per-prompt ownership table and lane mix

Sentinels: `carries a file-ownership table` (the table of one subagent per row) and `lanes under ONE ownership table`. Plan 1: no. No edit: both describe the table the orchestrator writes in each prompt, which the plan no longer has and the skill still teaches. They never say a plan table exists. Report if the sentence after the table says otherwise.

#### Row O4. Contracts bullet

Sentinel: `**Contracts** (standard stages`. Plan 1: no. In the bullet replace `Never edit a frozen file; name them read-only in\nevery brief.` (the phrase wraps over two lines; 61 bytes cut) with (316 bytes added):

```text
The contract writer is a companion session beside you, never a subagent: never write a contract or harness path (a commit that touches one is refused). Until its freeze `loom check` names it and starts nothing and completion is refused: keep working, never pass `--force`. Name frozen files read-only in every brief.
```

#### Row O5. Run the contracts

Sentinel: `once they compile`. Plan 1: no. Replace with `once your units compile` (17 cut, 23 added).

#### Row O6. Integration-verify full runs

Sentinel: `Integration-verify full runs use`. Plan 1: yes (Rule 5 gate wording nearby, rows O1 and O14 area): re-read, edit nothing. The sentence stays true for plans with two or more standard stages.

### CLAUDE.md.template

#### Row T1. Rule 6 pointer

Sentinel: `it holds the shapes, ownership table, preambles and waiting protocol`. Plan 1: yes (its rows T2 and T3 edit the Rule 6 first bullet and the Rule 7 closing paragraph, the next lines; not this clause). Replace `ownership table` with `units staffing` (15 cut, 14 added). Not a frozen line (checked: tests_guidance_manifest.rs does not hold it).

#### Row T2. Integration-verify orchestrators

Sentinel: `Integration-verify orchestrators and reviewers may run`. No edit: true for every plan that has an integration-verify stage. No other template sentence changes; add no sentence.

### agents/loom-lead-engineer.md

#### Row A1. Skills bullet

Sentinel: `file-ownership table, the worker preamble`. No edit: it points at the orchestration skill's per-prompt table (row O3).

#### Row A2. Two members never write one file

Sentinel: `Every brief carries a file-ownership table inside the`. Plan 1: yes, its row L1 edits the first bullet of Team ("Group small tasks into one member"), a different sentence; keep it. Replace the span from `Every brief carries a file-ownership table inside the\n  territory your own brief gives you.` with:

```text
Every brief names the files its member owns, inside the
  territory your own brief gives you (the units section of the stage signal lists it).
```

#### Row A3. Foundation member

Sentinel: `goes to a foundation member that`. Plan 1: no. Replace `A shared type or signature goes to a foundation member that\n  finishes before its consumers, or is pinned in each consumer's brief.` with:

```text
A shared type or signature goes to the member the others wait for (an ordered wave), or is pinned in each consumer's brief.
```

Keep the description line and line 19 ("share a design decision") untouched.

### loom-hooks/_subagent-preamble.txt

#### Row P1

Sentinel: `EXCEPTION - integration-verify`. No edit: the exemption holds for plans with two or more standard stages and says nothing about every plan. tests_doctrine_prefixes.rs pins its literals.

### README.md

#### Row R1. Merge, user-facing step 5

Sentinel: `A real conflict gets a dedicated resolution session`. Plan 1: no. Replace that sentence's opening `A real conflict gets a dedicated resolution session that works in the stage's own worktree;` with:

```text
A conflict confined to the paths a plan lists under `loom.regenerated` is resolved by running the declared commands in a scratch checkout of the merged tree; any other real conflict keeps the resolver session, which works in the stage's own worktree;
```

#### Row R2. Merge, architecture paragraph

Sentinel: `a real conflict spawns a dedicated resolution session`. Plan 1: no. Replace the clause `a real conflict spawns a dedicated resolution session in the stage's worktree rather than stalling the run` with:

```text
a conflict confined to regenerated paths is resolved by running the declared commands in a scratch checkout, and any other real conflict starts a resolution session in the stage's worktree rather than stalling the run
```

#### Row R3. Resolver paragraph

Sentinel: `merges it by regenerating`. Plan 1: no. Replace `When the conflict is confined to the knowledge \`INDEX.md\`, loom merges it by regenerating the index and starts no resolver session.` with:

```text
When the conflict is confined to the knowledge `INDEX.md` or to paths the plan lists under `loom.regenerated`, loom regenerates them (the index by its own command, the others by the declared command run in a scratch checkout of the merged tree) and starts no resolver session; a failing command leaves the conflict to the resolver.
```

#### Row R4. Contract paragraph

Sentinel: `starts with a separate contract session`. Plan 1: no. Replace the first sentence, `A v2 standard stage starts with a separate contract session that writes the contract tests, runs them red, and ends with \`loom stage contracts freeze\`; loom then hands the stage to the implementing session.`, with:

```text
A v2 standard stage starts its contract writer beside the stage session, in the same worktree. The writer is a companion session of its own: it writes the contract tests, runs them red and ends with `loom stage contracts freeze`, while the implementers work. The stage session never writes a contract or harness path (a commit that touches one is refused), and completion before the freeze is refused. A contract for a stage that depends on a standard stage must build and fail at its base (a Rust test that links the base's crate, a pytest module that imports its package, a go test whose package compiles); a stage with no standard dependency keeps a build failure as red.
```

#### Row R5. Integration-verify in the ancestor rule

Sentinel: `not an ancestor of an \`integration-verify\` stage`. Plan 1: no. Append after it, before the semicolon or comma that follows: ` (a plan with exactly one standard stage has no \`integration-verify\` stage)`. Reword the clause so the rule reads true.

#### Row R6. What comes back checked

Sentinel: `then the plan's \`integration-verify\` stage reviews and tests everything together`. Replace with `then, in a plan with two or more standard stages, its \`integration-verify\` stage reviews and tests everything together`.

#### Row R7. Stage-type list

Sentinel: `\`integration-verify\`: final quality gate`. Append to that bullet: ` Required with two or more \`standard\` stages; a plan with exactly one carries none, and that stage lists the whole-suite command (\`cargo test\`, \`uv run pytest\`, \`go test ./...\`, \`bun test\`) in its acceptance and \`code_review.dimensions\`.`

#### Row R8. Verify paragraph (claims and the consumers bucket)

Sentinel: `claims overlapping paths between workers`. Plan 1: YES, same paragraph: its row R9 adds three sentences after the warnings list and its sentinel is `a claim outside the stage's declared`. At the base, if `claims overlapping paths between workers` is gone, anchor on the sentence that holds `a claim outside the stage's declared`. Replace that one sentence (`It also warns when a stage description's worker/files-owned table claims overlapping paths between workers, or a claim outside the stage's declared \`files\`.`) and keep plan 1's added sentences:

```text
It also checks each stage's claims against the tree: a backticked path holding a `/` must exist at the base or sit under a unit's `owns`; a unit's `creates` symbols must be new and its `changes` symbols must exist; every tracked file that holds a changed symbol must be owned by a unit or listed under the stage's `waive` with a reason, and a `consumers` bucket lists those files for each changed symbol. Short common names are written qualified (`store.load_store`, `store::load_store`, `Store#load`). At stage start the daemon checks the claims again and holds a unit that fails; `loom stage units amend` corrects it.
```

The words `advisory warnings (structural` stay: no edit.

#### Row R9. Field table rows

Sentinels: `| \`harness\` | stage |` and `| \`ratchet_files\` | plan |`. Plan 1: yes, row R15 adds `dependency_why` to the Stage Fields table after `dependencies`: keep it. Add rows to the table that holds `harness` and `ratchet_files` (read its header and pad each row to the column widths; the plan's markdownlint run checks it): `units` and `waive` directly before `harness`, `regenerated` directly after `ratchet_files`:

```text
| `units` | stage | The stage's workers: id, owns, creates, changes, brief, after, lane, facts, check, why. One owner per path; the lane starts at the floor and above it a non-empty why states the open decision. Example: a unit with check `pytest tests/store/test_load.py`, `go test ./store/...`, `bun test store/load.test.ts` or `cargo test --lib store::load`. |
| `waive` | stage | Tracked files that hold a changed symbol and need no unit, each with a reason (a changelog entry, a fixture). |
| `regenerated` | plan | Paths (globs) a command rebuilds, with the command and its working_dir; no unit owns them, and they force no dependency edge. Examples: `web/dist/**` by `bun run build`, `clients/python/**` by an openapi generator, `Cargo.lock` by `cargo generate-lockfile`, `uv.lock` by `uv lock`. |
```

Re-pad to the table's widths; put the long cell text as the table's other rows do.

#### Row R10. Verify paragraph, the shape's last line

Sentinel (read at d1f0d20c6, in the same paragraph as R8): `the last line counts worker rows`. Replace `the last line counts worker rows on the floor lanes and rows above. A worker row above the floor lanes whose Tier cell gives no \`(why: <reason>)\` is a warning.` with:

```text
the last line counts units on the floor lanes and units above them. A unit above the floor lanes with a blank `why`, or one whose facts say settled with risk none, and a `codex luna` unit without `mechanical: true` are warnings.
```

#### Row R11. Three sentences that give every plan an integration-verify stage

Read at d1f0d20c6; each stands once.

| Sentinel | Replacement |
| --- | --- |
| `then checks all of it together in a final integration-verify stage.` | `then checks all of it together: in a final integration-verify stage, or in the one implementation stage of a plan that has only one.` |
| `Once every stage has merged, an \`integration-verify\` stage reviews and tests the combined work as one system.` | `In a plan with two or more implementation stages, an \`integration-verify\` stage then reviews and tests the combined work as one system; a plan with one implementation stage runs the full suite and the review in that stage.` |
| `Once the implementation stages have merged, an \`integration-verify\` stage reviews the combined work and runs the full suite against it.` | `Once the implementation stages have merged, an \`integration-verify\` stage reviews the combined work and runs the full suite against it. A plan with one implementation stage has no such stage: the full suite and the review run in that stage.` |

#### Row R12. Attaching

Sentinel (read at d1f0d20c6): `With a stage id it attaches straight to that stage.` Replace with `With a stage id it attaches straight to that stage's session; while a contract writer works beside it, the overview lists the writer as a pane of its own.`

### commands/pressure.md, codex/skills/pressure/SKILL.md, loom/src/pressure/agy_review.md

#### Row C1. The full-suite question of the pressure review

Sentinel (read at d1f0d20c6, item `4. VERIFICATION HONESTY`): `with the one unfiltered full-suite run left to the integration-verify stage`. Replace with `with the one unfiltered full-suite run left to the integration-verify stage, or to the one standard stage of a plan that has only one`. Make the same replacement in all three files, where the sentence stands once each: `loom/tests/pressure_gate_policy_contracts.rs` fails when their gate question differs. loom installs these texts; unedited they report every valid one-stage plan as defective.

## Tests

None; w6-pins owns the pins. Run the rg checks below and the markdown lint.

## Checks to run

```bash
rg -nF -e 'With an `EXECUTION PLAN`' -e 'scan for `EXECUTION PLAN`' -e 'merges it by regenerating' -e 'separate contract session' -e 'conflict gets a dedicated' -e 'conflict spawns a dedicated' skills/loom-orchestration/SKILL.md README.md
rg -cF 'share a design decision' CLAUDE.md.template skills/loom-orchestration/SKILL.md agents/loom-lead-engineer.md README.md
wc -c skills/loom-orchestration/SKILL.md CLAUDE.md.template
web/node_modules/.bin/markdownlint-cli2 README.md skills/loom-orchestration/SKILL.md agents/loom-lead-engineer.md
```

The first prints nothing; the second prints a count of at least 1 per file. Run no cargo test.

## Byte arithmetic (passages measured at 3d7d3271f with wc -c; room read at 30ecfcef1)

| File | Cut | Added | Net | Room | Verdict |
| --- | --- | --- | --- | --- | --- |
| Orchestration skill | 54 + 286 + 61 + 17 = 418 | 68 + 842 + 316 + 23 = 1,249 | +831 | 0 (d1f0d20c6) | over by 831 |
| CLAUDE.md.template | 15 | 14 | -1 | 4 (d1f0d20c6) | room 5 |

The orchestration skill cannot hold the units text inside its ceiling. The design raises the ceiling: w6-pins sets `ORCHESTRATION_SKILL_MAX_BYTES` (and its mirror in delegation_doctrine_contract_tests.rs) to the measured size of your file, no slack. Cut what you can first: if you find a sentence the new paragraph makes redundant (the lane list that Rule 7 already holds is not one), cut it and give its bytes. Report the final `wc -c`. The template stays under its ceiling.

## Traps

- Plan 1 and the agy plan edit README.md, the template and the skill before you: read each sentinel again; keep their text (rows R8, R9, A2).
- The two EXECUTION PLAN passages are the only plan-table readers in the skill (inventory section B).
- A frozen template line may not change: row T1 touches a Rule 6 intro sentence only after you confirm it is not in FROZEN_LINES (tests_guidance_manifest.rs).
- Never name a path under another plan's briefs.

## Report back

Files changed; the final byte counts of both ceilings' files and the raise w6-pins must set; sentences made false (none expected beyond the retired phrases); each row whose sentinel moved or vanished; whether `loom test` existed at the base.
