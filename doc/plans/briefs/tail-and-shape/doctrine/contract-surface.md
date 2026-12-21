Read doc/plans/briefs/tail-and-shape/common.md first.

# Public surface for the doctrine contracts

Read doc/plans/briefs/tail-and-shape/common.md first. The contract session reads this file before it writes a test. Every contract lives in one new file, loom/src/orchestrator/signals/tail_shape_doctrine_contract_tests.rs; the freeze adds `#[cfg(test)] mod tail_shape_doctrine_contract_tests;` to loom/src/orchestrator/signals/mod.rs and no worker removes it. The file holds contract tests only; helpers the tests need are written inside it.

## Surfaces the tests read (all crate-internal, all exist at the stage base)

- `super::test_prose::{CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL, collapse_whitespace}` (loom/src/orchestrator/signals/test_prose.rs).
- `include_str!` relative to the contract file, as loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs does it: `../../../../README.md` and `../../../../skills/loom-plan-writer/references/{authoring-detail,grounding-protocols,stage-sizing,codex-implementers,v2-contracts,bookend-stages,plan-template}.md`.
- `super::cache::{generate_stable_prefix, generate_integration_verify_stable_prefix, generate_knowledge_distill_stable_prefix}`, each returning a String.
- `super::v2_section::append_v2_section(&mut String, &Stage, &Path)` with `Stage { id: "doctrine".to_string(), plan_version: 2, stage_type: StageType::Standard (or IntegrationVerify), ..Stage::default() }` and a temporary work directory; the review gate is the text from the line "## Review Gate" to the next "## " heading. The fixture is the one in loom/src/orchestrator/signals/tests_doctrine_v2.rs (`block_e_agrees_across_every_surface`).

Retired phrases are built with `concat!` split in the middle of the phrase, as loom/src/orchestrator/signals/tests_doctrine_blocks.rs builds RETIRED_PHRASES, so a search of the directory for the retired wording finds nothing in the test file. Match with whitespace collapsed (`collapse_whitespace`) on every markdown surface. Each phrase below is one line of a text block, exactly as the surface writes it.

## The eight contracts

Each test fails on the stage base (the retired text is there, the new text is not) and passes after the five doctrine workers finish. Where a phrase below sits inside a code span in a surface, match it whitespace-collapsed and without the backticks only where the line says so. "Required" means every listed surface contains the phrase. "Retired" means no listed surface contains it.

### 1. plan_writer_surfaces_state_the_shape_and_worker_rules

Required in PLAN_WRITER_SKILL:

```text
PLAN FOR THE SHORTEST CRITICAL PATH
ONE WORKER PER INDEPENDENT PIECE
skeleton stage
dependency_why
A stage owns one checkout
the one place where a body may be a stub
replaced by stage
```

Required in CLAUDE_MD_TEMPLATE (rule 2, NO PLACEHOLDERS):

```text
A skeleton stage of a plan is the one exception
```

Retired in PLAN_WRITER_SKILL, authoring-detail.md, grounding-protocols.md and stage-sizing.md:

```text
STAGES ARE EXPENSIVE
Stage Necessity Test
AS FEW SUBAGENTS
1.25 times
Merge task B
```

### 2. delegation_surfaces_state_one_worker_per_piece

Required, compared case-insensitively, in CLAUDE_MD_TEMPLATE and in ORCHESTRATION_SKILL:

```text
one worker per independent piece
```

Retired in CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL and PLAN_WRITER_SKILL:

```text
as FEW subagents
as few subagents as possible
Group small tasks into ONE subagent
```

Retired in the README (`../../../../README.md`): `as few workers as the work allows`. Retired in the lead engineer agent (`include_str!("../../../../agents/loom-lead-engineer.md")`): `Group small tasks into one member`; required there, case-insensitively: `independent piece`.

### 3. floor_lanes_name_luna_and_helium_with_a_stated_reason

Required in PLAN_WRITER_SKILL:

```text
`codex luna`
`agy helium`
(why: <reason>)
```

Required in ORCHESTRATION_SKILL: `gpt-6-luna for mechanical work only`. Required in CLAUDE_MD_TEMPLATE: `gpt-6-luna for mechanical work only`. Required in PLAN_WRITER_SKILL, ORCHESTRATION_SKILL and codex-implementers.md, whitespace collapsed: `luna, terra, sol, astra` (the Codex ladder) and `one rung up on its own provider` (in the orchestration skill) or `one rung up` (in the other two). Required in CLAUDE_MD_TEMPLATE: `when the lower tiers fail or on explicit request`.

Retired in PLAN_WRITER_SKILL, ORCHESTRATION_SKILL, CLAUDE_MD_TEMPLATE and codex-implementers.md:

```text
gpt-6.3-astra or gpt-6-luna
Use gpt-6-luna only
`codex astra` or `codex luna`
`gpt-6.3-astra` or `gpt-6-luna`
write first implementations only
writes first implementations only
same pieces as terra
```

### 4. gate_doctrine_agrees_on_every_surface

Required in ORCHESTRATION_SKILL and in generate_stable_prefix():

```text
The gate runs itself. When your last worker returns, the daemon starts the stage's gate.
only the checks that failed run again
--rerun
```

Required in the review gate of a standard stage and of an integration-verify stage (append_v2_section): `the gate runs itself and the review runs beside it`. Required in generate_integration_verify_stable_prefix(): `The daemon starts that gate with the session`; it must not contain `The gate runs itself`.

Retired in CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, PLAN_WRITER_SKILL, v2-contracts.md, bookend-stages.md, plan-template.md, README.md, the three stable prefixes and both review gates:

```text
beside the final review
once beside the final
Never run a second full
no `loom check` runs between
refuses a full run earlier
loom refuses it earlier
ONCE, beside
criteria are re-checked with
the daemon starts the full check
runs again only what a change
```

Retired in README.md only (the sentences R12 rewrites):

```text
The gate is one `loom check`
one `loom check` is the gate
```

### 5. dispute_doctrine_waits_once_for_filing_and_verdict

A dispute command inside a stage session is relayed after it exits, so one `loom stage verdict <stage-id> --wait 540` after the filings covers them and the verdict (decision A2). Required in CLAUDE_MD_TEMPLATE, ORCHESTRATION_SKILL, the three stable prefixes and both review gates:

```text
reports a refused filing with the command to rerun
```

Retired in the same surfaces and in PLAN_WRITER_SKILL and v2-contracts.md:

```text
Ending your turn gets you replaced
A session that ends its turn instead is replaced
then waits with `loom stage verdict <stage-id>
returns its verdict
```

The retired phrase ``then waits with `loom stage verdict <stage-id>`` stops before the closing backtick: the surfaces write `<stage-id> --wait 540` inside one pair of backticks, so a phrase that closes the backtick after `verdict` matches nothing.

The held completion (decision A3). Required in PLAN_WRITER_SKILL and v2-contracts.md:

```text
while the session that waited keeps waiting
```

Retired in PLAN_WRITER_SKILL, v2-contracts.md, ORCHESTRATION_SKILL, CLAUDE_MD_TEMPLATE and README.md:

```text
a failing rerun starts a fresh session
```

Retired in README.md only:

```text
stays in `NeedsAdjudication` with no session
```

### 6. contract_replacement_lists_no_ids

The line of ORCHESTRATION_SKILL that carries `dispute-contract` together with `--replacement` does not contain `--contract <id>`. generate_stable_prefix() contains the first line below and does not contain the second:

```text
(`--replacement <file>=<path>` for each frozen file you replace
repeat `--contract <id>`
```

### 7. acceptance_doctrine_scopes_standard_stages_and_gives_three_ecosystems

Decision E6. Required in PLAN_WRITER_SKILL and verification-rules.md, whitespace collapsed:

```text
checks scoped to what the stage touches
integration-verify only
cargo test --lib
bunx vitest run
uv run pytest
go test ./
```

Retired in PLAN_WRITER_SKILL and verification-rules.md:

```text
Copy the repo's FULL canonical gate VERBATIM
must include every repo-wide gate
```

The trap sentence stays: both files say a scoped command must cover every file the stage owns (the phrase `covers every file the stage owns`).

### 8. logic_probe_runs_beside_the_first_review_round

Decision E7. Required in ORCHESTRATION_SKILL and in logic-probe.md, whitespace collapsed: `in the same message as` and `into the fix worker's brief`. Required in the review gate of a standard stage (append_v2_section) when the stage carries an INVARIANTS line: `in the same message as the first review round`. Retired in ORCHESTRATION_SKILL, logic-probe.md, the review gate, README.md and skills/loom-code-review/SKILL.md:

```text
before the first review round
before the first review and the one
into the first reviewer brief
```
