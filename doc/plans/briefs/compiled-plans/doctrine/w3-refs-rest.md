Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

Stage `doctrine`, worker `w3-refs-rest`, lane agy neon (gemini-4-neon), effort high; common.md rule 13 binds you. Builds decisions D1 (units replace the worker table), D3 (claims and waive replace the foundation worker) and the contract-writer sentence of D2 in six reference files of the plan-writer skill, and writes one new reference, the conversion of a plan written with worker tables (decision V6 of common.md, Row 15).

## Files you own

- `skills/loom-plan-writer/references/authoring-detail.md`
- `skills/loom-plan-writer/references/parallelization.md`
- `skills/loom-plan-writer/references/stage-sizing.md` (no edit expected; see Row 12)
- `skills/loom-plan-writer/references/grounding-protocols.md`
- `skills/loom-plan-writer/references/codex-implementers.md`
- `skills/loom-plan-writer/references/sandbox.md`
- `skills/loom-plan-writer/references/converting-worker-tables.md` (new; Row 15 gives its whole text)

Files you read only: `doc/plans/briefs/compiled-plans/common.md` (section "The unit schema"). You never edit `SKILL.md`, the other references, README, tests or Rust.

## Code map (read at 3d7d3271f; every sentinel is searched again at the stage base)

Each row below is a sentinel found with `rg -n -F '<sentinel>' <file>`, then replaced. Line numbers are hints at 3d7d3271f. Plan 1's doctrine stage and the agy plan edit these files before you run: read the map again at the stage base, anchor by sentinel never by line, and report a sentinel that moved or vanished. A sentinel gone because an earlier plan deleted its sentence needs no edit.

Schema you teach (stage key `units:`, one entry per worker): `id`, `owns`, `creates`, `changes`, `brief`, `after`, `lane` (haiku, sonnet, opus, codex luna, codex terra, codex sol, codex astra, agy helium, agy neon, agy carbon), `facts` (`settled`, `mechanical`, `risk`: none, cross-module, concurrency, security, open-design), `check`, `why` (non-empty above the floor). Stage key `waive:` lists `path` and `reason`. A lead-engineer unit is a unit whose `facts` carry `risk: open-design` and whose `why` says which design decision is open.

## Pinned literals (never lose; rg -F each after your edits)

"share a design decision" in `authoring-detail.md`; "waves of at most three" in `parallelization.md`; in `stage-sizing.md` the GOOD example line "Spawn ONE" naming `loom-software-developer` (untouched). A pin test counts worker tables with a haiku row in the first two files; worker w6-pins rewrites it to count units blocks with `lane: haiku`. Your texts hold exactly 2 such blocks in `authoring-detail.md` and 1 in `parallelization.md`: keep that number (report it).

## Steps: sentinels and replacements

Paste replacement text word for word. Keep each file's other text. After each edit the surrounding markdown still reads whole.

### Row 1. authoring-detail.md, layer split

Sentinel: `a foundation step for the shared contract, then parallel subagents over disjoint files`. Replace that span with:

```text
one unit that owns the shared contract, then parallel units over disjoint files, each naming that unit in `after`
```

### Row 2. authoring-detail.md, ownership bullet

Sentinel: `Include a file-ownership table in the stage description.` Replace with:

```text
List the stage's workers as a `units:` block in the stage YAML: each path appears in exactly one unit's `owns`, and `loom plan verify` checks it.
```

### Row 3. authoring-detail.md, type and import dependencies

Sentinel: `Assign the shared type/signature/API to a FOUNDATION worker that finishes BEFORE the consumer subagents fan out;`. Replace that span (up to and including the semicolon) with:

```text
Give the shared type/signature/API to one unit (its `creates` or `changes` entry) and name that unit in each consumer unit's `after`, so it finishes BEFORE the consumers start; every tracked file that holds a changed symbol is owned by a unit or listed under the stage's `waive` with a reason, and `loom plan verify` finds them;
```

The text after the semicolon ("the main agent writes it only when it passes orchestration Rule 7's small-change test.") stays.

### Row 4. authoring-detail.md, Briefs as files (first example)

Sentinels: `TABLE, not prose, naming` and `Files owned | Shared context`. Delete everything from the line beginning `Each worker's brief is written to` up to and including the closing fence of the first yaml block after it (the example whose description starts "Implement auth, logging, and metrics modules."; it holds the table row `W3     | Metrics`). In its place put these two paragraphs and the block (the outer four-backtick fence below is this brief's frame only). The paragraph starting `For each Codex job` stays below them.

````text
Each unit's brief is written to `doc/plans/briefs/<plan-slug>/<stage-id>/<unit-id>.md` and committed alongside the plan, not pasted into the stage description. The stage lists its workers as a `units:` block in the stage YAML (the fields are in `SKILL.md` Section 6): `id`, `owns`, `creates`, `changes`, `brief`, `after`, `lane`, `facts`, `check`, `why`. Territories are DISJOINT: each path appears in exactly one unit's `owns`. Workers NEVER spawn subagents. The stage session staffs from the units section of its signal: one worker per unit on the unit's lane, units with an empty `after` together in ONE message, each spawn given a short fixed prompt plus the line `Your brief: <path>. Read it in full before anything else.` The full task detail (exact paths, signatures, patterns to match, explicit steps, acceptance) lives in the brief file.

Start each unit on the floor lane and write its brief by `SKILL.md` Section 4's lowest-lane, fullest-brief rule: a unit above the floor carries a non-empty `why` that names the decision its brief cannot settle. In the example, auth and logging sit above the floor (`sonnet`) for that reason; metrics stays on `haiku` because its brief pins each counter name and registration edit.

```yaml
units:
  - id: w1-auth
    owns: [src/auth/session.ts, src/auth/session.test.ts]
    creates: [auth.renewSession]
    brief: doc/plans/briefs/<plan-slug>/w1-auth.md
    lane: sonnet
    why: "open decision: how session renewal is traced across its callers"
    facts: { settled: false, mechanical: false, risk: cross-module }
    check: ["bun test src/auth/session.test.ts"]
  - id: w2-logging
    owns: [src/logging/startup.ts, src/logging/startup.test.ts]
    creates: [logging.initLogging]
    brief: doc/plans/briefs/<plan-slug>/w2-logging.md
    lane: sonnet
    why: "exploration: the fixture-backed startup tests need iteration"
    facts: { settled: false, mechanical: false, risk: none }
    check: ["bun test src/logging/startup.test.ts"]
  - id: w3-metrics
    owns: [src/metrics/counters.ts, src/metrics/counters.test.ts]
    creates: [metrics.registerCounters]
    brief: doc/plans/briefs/<plan-slug>/w3-metrics.md
    lane: haiku
    facts: { settled: true, mechanical: false, risk: none }
    check: ["bun test src/metrics/counters.test.ts"]
```
````

### Row 5. authoring-detail.md, lane sentence

Sentinel: `every row whose brief settles its decisions`. Replace the words `every row whose brief settles its decisions` with `every unit on lane haiku whose brief settles its decisions` and `for a row that needs exploration or test iteration` with `for a unit that needs exploration or test iteration`.

### Row 6. authoring-detail.md, lead engineer units

Edit these in the section whose heading is `### Lead engineer rows`, by sentinel:

| Sentinel | Replacement |
| --- | --- |
| `### Lead engineer rows` | `### Lead engineer units` |
| `like any two rows.` | `like any two units.` |
| `The lead is one table row.` | `The lead is one unit whose `facts` carry `risk: open-design` and whose `why` says which design decision is open.` |
| `expose to other rows,` | `expose to other units,` |

The bullet "its pieces share a design decision that is not yet settled" stays word for word.

Sentinel for the example: `Tier        | Files owned`. Delete the second yaml block of the section (the description starting "Add the export pipeline, settings page and export configuration examples."; it holds the table row `L1     | Export pipeline`) and put in its place:

```yaml
units:
  - id: l1-export
    owns: [internal/export/**]
    creates: [export.NewPipeline]
    brief: doc/plans/briefs/<plan-slug>/l1-export.md
    lane: opus
    why: "open decision: whether export streams rows or batches them, which shapes the writer interface its three pieces share"
    facts: { settled: false, mechanical: false, risk: open-design }
    check: ["go test ./internal/export/..."]
  - id: w1-settings
    owns: [web/src/settings.tsx, web/src/settings.test.tsx]
    creates: [Settings]
    brief: doc/plans/briefs/<plan-slug>/w1-settings.md
    lane: sonnet
    why: "exploration: settings persistence is traced across the store and the page"
    facts: { settled: false, mechanical: false, risk: none }
    check: ["bun test web/src/settings.test.tsx"]
  - id: w2-config-examples
    owns: [docs/export-options.md, examples/export.yaml]
    brief: doc/plans/briefs/<plan-slug>/w2-config-examples.md
    lane: haiku
    facts: { settled: true, mechanical: true, risk: none }
    check: ["go run ./cmd/export --check-config examples/export.yaml"]
```

Add one line after the block: `l1-export is spawned as a `loom-lead-engineer` that designs the export sub-system and builds it with a team of at most 3 subagents; its team gets no units.`

### Row 7. authoring-detail.md, merge versus separate stages

Sentinel (read at d1f0d20c6, in the paragraph `**Merge vs. separate stages**`): `A compile-order dependency (B imports a type A writes) is settled by the skeleton, not by a dependency edge.` Replace with:

```text
A type that one worker writes and another imports is settled by a unit's `after` inside a stage and by the skeleton across stages, never by a new stage edge.
```

The words `A compile-order dependency` must be gone from the file afterwards: an acceptance criterion searches for them.

### Row 8. parallelization.md, hierarchy bullet

Sentinel: `Shared context | Brief path` in the bullet starting `**2-level hierarchy**`. Replace the span that starts at the words `Use an` before `EXECUTION PLAN - HIERARCHICAL` and ends with the comma after `<worker>.md`` (the span holds the table-format parenthesis) with:

```text
Use a `units:` block (the fields are in `SKILL.md` Section 6) with one unit per coordinator, owning the coordinator's whole territory glob, and one unit per worker the main agent starts itself; a coordinator's own workers get no units; each unit's brief is written to `doc/plans/briefs/<plan-slug>/<stage-id>/<unit-id>.md`,
```

Then in the same bullet replace the words `OPTIONAL per-coordinator `Verify:` line` with `OPTIONAL per-coordinator `check` entry`. Everything else in the bullet stays, including "waves of at most three".

### Row 9. parallelization.md, example

Sentinels: `Hierarchical worker table example` (heading) and `EXECUTION PLAN - HIERARCHICAL` (in the next sentence). Replace the heading with `## Hierarchical units example`. In the sentence that follows, replace the words `an `EXECUTION PLAN - HIERARCHICAL` block (coordinators × workers)` with `a `units:` block with one unit per coordinator (coordinators × workers)`. Delete the yaml block that follows (description "Implement 12 endpoint handlers plus tests."; sentinel `Shared context | Brief path |` inside it) and put in its place:

```yaml
units:
  - id: w1-schemas
    owns: [src/api/schemas/*.py]
    creates: [api.schemas.UserOut, api.schemas.OrderOut]
    brief: doc/plans/briefs/<plan-slug>/w1-schemas.md
    lane: codex terra
    facts: { settled: true, mechanical: false, risk: none }
    check: ["pytest tests/api/test_schemas.py"]
  - id: c1-rest
    owns: [src/api/rest/**, tests/api/rest/**]
    creates: [api.rest.register_routes]
    brief: doc/plans/briefs/<plan-slug>/c1-rest.md
    after: [w1-schemas]
    lane: sonnet
    why: "open decision: the pagination and error envelope the REST handlers share"
    facts: { settled: false, mechanical: false, risk: open-design }
    check: ["pytest tests/api/rest"]
  - id: c2-graphql
    owns: [src/api/graphql/**, tests/api/graphql/**]
    creates: [api.graphql.build_schema]
    brief: doc/plans/briefs/<plan-slug>/c2-graphql.md
    after: [w1-schemas]
    lane: sonnet
    why: "open decision: resolver batching shared by queries, mutations and subscriptions"
    facts: { settled: false, mechanical: false, risk: open-design }
    check: ["pytest tests/api/graphql"]
  - id: w2-docs
    owns: [docs/api/endpoints.md]
    brief: doc/plans/briefs/<plan-slug>/w2-docs.md
    after: [c1-rest, c2-graphql]
    lane: haiku
    facts: { settled: true, mechanical: true, risk: none }
    check: ["python docs/api/check_links.py"]
```

After the block add this paragraph (it replaces the old closing lines "Coordinator A verify ... never substitutes for it.", which hold the `loom test --` verify examples; delete those lines with the block):

```text
c1-rest and c2-graphql are spawned as `loom-lead-engineer` coordinators, each with a team of at most 3 subagents that gets no units. Territories are DISJOINT and workers NEVER spawn subagents. Coordinators return compact summaries only. The stage's full check is the gate; the daemon starts it when the last worker returns, and a unit's `check` never substitutes for it.
```

### Row 10. parallelization.md, closing sentence

Sentinel: `worker table names their`. Replace the two sentences that start `In a hierarchical plan, assign Codex and agy rows` and end `launch commands.` with:

```text
In a hierarchical plan, assign Codex and agy units to the main agent. A unit's `lane` (`codex terra`, `agy helium`) names its implementer, and the stage signal carries their launch commands.
```

### Row 11. grounding-protocols.md

Sentinel (read at d1f0d20c6, the end of the list item `2. **Owned.**`): `so the consumers in later stages start side by side.` Keep the sentence and append to the same item:

```text
 Inside one stage, make the owner a unit that its consumers name in `after`. The consumers of a changed symbol are owned by a unit or listed under the stage's `waive` with a reason: `loom plan verify` finds them, and `loom stage units amend` corrects a held unit.
```

This edit is required: contract `claims-replace-foundation-worker` reads `waive` and `loom stage units amend` in this file, and neither stands there today. The older sentinel `a foundation step within` is gone since plan 1.

### Row 12. stage-sizing.md

No inventory row. Run `rg -n -i -e 'worker table' -e 'Files owned' -e 'foundation' -e 'Tier cell' -e 'ownership table' skills/loom-plan-writer/references/stage-sizing.md`. Expected: no hit, no edit. If a hit appears, apply the rule of Rows 3 and 7 and report the sentence.

### Row 13. codex-implementers.md

Three edits by sentinel.

| Sentinel | Old text | New text |
| --- | --- | --- |
| `or ownership table the implementer column says` | the two lines `In a wave` / `   or ownership table the implementer column says `codex`. Leave launch` | `In a `units:` block a codex unit's `lane` is `codex luna`, `codex terra`, `codex sol` or `codex astra`. Leave launch` (the words `In a wave` at the end of the previous line go; the sentence before ends "...then commit yourself.")  |
| `in ONE file-ownership table.` | `in ONE file-ownership table.` | `in ONE `units:` block, each unit with its own `lane`.` |
| `Every codex unit names an` | (checklist line) | unchanged: it already speaks of units; report that you kept it |

### Row 14. sandbox.md

Sentinel: `The contract phase's own`. Two edits: replace `The contract phase's own spawns on a worktree (the` with `The contract writer, a companion session in the stage's worktree, and a replacement writer`; and replace `contract-to-implementation handoff and a replacement contract session) reuse the install.` with `reuse the install.`.

### Row 15. converting-worker-tables.md (new file)

Decision V6 of common.md and the operator's decision of 2026-12-20: `loom plan verify` rejects a plan written with worker tables, and the plan-writer skill tells a session how to convert one. Create `skills/loom-plan-writer/references/converting-worker-tables.md` with exactly the text of the fence below (the fence has four backticks because the text holds a yaml fence of its own), ending in one newline. Worker w1-skill adds the row that names the file in the reference table of `SKILL.md`; the build embeds every file under a skill directory, so nothing else is wired.

This is the one file of the skill that describes a worker table, on purpose: it is what a session reads to remove one. It never writes the table's header as a table row (the retired-phrase searches of this stage run over `skills`), so keep the column names as the comma list of its first paragraph. Its yaml fence holds two `lane: haiku` lines; the pin test counts such lines in `authoring-detail.md` and `parallelization.md` only.

````markdown
# Converting a Plan Written with Worker Tables

`loom plan verify` rejects a `version: 2` plan whose standard stage has no `units`. A plan written before units names its workers in a markdown table inside each stage description, with the columns Worker, Role, Tier, Files owned, Shared context and Brief path. No code reads that table. This file tells a session how to turn each table into units. The rules for units are in `SKILL.md`, Sections 4 and 5: read them first.

The conversion is a judgement over the plan's text. Two sessions may convert one plan differently, and `loom plan verify` passes a wrong order as long as it has no cycle. The author reads the diff before the plan runs: that reading is the only check on order.

## Before you start

1. **Never convert a plan that is running.** Stop when the file name starts with `IN_PROGRESS-`, or when `loom status` shows a run of this plan. A run reads the plan it was started with.
2. Run `loom plan verify <plan>`. Convert only the stages it names as needing at least one unit. A plan that passes is left as it is.
3. Read each of those stages whole: its description, its table, its prose section outside the YAML when the plan has one, and every brief the table names.

## Where a table sits

`loom plan verify` only ever read a table inside a stage's `description`. A plan may keep one in its prose, outside the YAML, as well or instead. A prose table belongs to the stage whose id or name the nearest heading above it holds: use it as that stage's table, and say that you took it from the prose. When the description and the prose hold tables for one stage that differ, ask which is current. When no heading ties a prose table to one stage, say so and leave it unused.

## One unit per row

| Unit key | Where it comes from |
| --- | --- |
| `id` | The Worker cell in lower case, every character outside `a-z`, `0-9` and `-` replaced by `-`. An id is unique in the plan: when two stages use one label, prefix each with its stage id (`store-w1`, `web-w1`). List every rename. |
| `owns` | The Files owned cell, one entry per path or glob, without backticks and without a trailing note such as `(new)`. Keep every entry as written. |
| `brief` | The Brief path cell. A row without one has no brief: ask who writes it. |
| `lane` | The Tier cell, through the lane table below. |
| `why` | The text of `(why: ...)` in the Tier cell, word for word. |

Cut from the Tier cell, in this order: the `(why: ...)` reason, backticks, and one trailing note that gives an effort or an agent (`(effort high)`, `/xhigh`, `(loom-senior-software-engineer)`). Compare what is left without regard to case. Say every note you dropped: a unit has no effort.

| What is left of the Tier cell | `lane` |
| --- | --- |
| `haiku`, `loom-software-developer` | `haiku` |
| `sonnet`, `loom-software-engineer` | `sonnet` |
| `opus`, `loom-senior-software-engineer` | `opus` |
| `codex luna`, `luna`, `gpt-6-luna` | `codex luna` |
| `codex terra`, `terra`, `gpt-6.1-terra` | `codex terra` |
| `codex sol`, `sol`, `gpt-6.2-sol` | `codex sol` |
| `codex astra`, `astra`, `gpt-6.3-astra` | `codex astra` |
| `agy helium`, `helium`, `gemini-helium` | `agy helium` |
| `agy neon`, `neon`, `gemini-4-neon` | `agy neon` |
| `agy carbon`, `carbon`, `gemini-4-carbon` | `agy carbon` |

Any other cell names no lane: put it to the author and write nothing for that row until they answer. A lead row (Tier `lead (opus)`) is such a cell. Propose one unit on `lane: opus` with `risk: open-design` in its `facts` and a `why` that names the design decision the row or its brief calls open; its team members had no rows and get no units.

## What a row does not hold

- **`after`.** Take it from the order the stage states: in its description, its prose section, the Shared context cells and the briefs ("W3 starts after W2 returns", a list of waves, "first", "then", "once W1 has returned"). A unit lists in `after` the ids of the units of its own stage that it waits for. Units the text says start together get no `after`. For every unit, keep the sentence its `after`, or its absence, came from.
- **Never guess an order.** Two units with no `after` between them start at once in one worktree. Never assert that two units are independent because nothing says otherwise. Where the text says nothing about the order inside a stage, or reads two ways, ask the author. With nobody to ask, leave that stage as it is, without units, and say so: verify keeps naming it, and the plan cannot run until someone decides.
- **`facts`.** Leave them out unless the text says otherwise: the defaults are `settled: true`, `mechanical: false`, `risk: none`. For a unit above the floor lanes (`haiku`, `codex terra`, `codex luna`, `agy helium`) verify warns when the facts say settled with no risk and when the `why` is blank. Read the row's reason and the brief: "undecided" or "open" is `settled: false` with `risk: open-design`; an invariant that spans modules is `risk: cross-module`; a lock, a queue or shared state is `risk: concurrency`; untrusted input, credentials or a permission check is `risk: security`. A `codex luna` unit needs `mechanical: true`: set it when the row describes scaffolding, boilerplate or very small tests. When the text gives no reason for a lane above the floor, ask. Never write a `why` the plan does not hold: with nobody to ask, leave it blank and list the unit.
- **`check`, `creates`, `changes`.** Write a `check` only when the brief names the unit's own scoped test command (`pytest tests/store/test_merge.py`, `bun test web/src/cart`, `go test ./export/...`, `cargo test --lib store::`). Write `creates` and `changes` only when the brief lists the symbols. Left out, they claim nothing and nothing is checked.

## A stage with no table

Invent no units. Read the description and `files:`. When the description names the pieces of work and the files of each, propose one unit per piece, with the brief you would write for each, and ask the author before you write anything. With nobody to ask, stop at the proposal.

## Finish

1. Write the `units:` list as a key of the stage, beside `files:`.
2. Change nothing else. Never widen `files:`, add a `waive` entry, change `implementers` or drop a path to make a finding go away. An `owns` entry outside the stage's `files:`, or a lane whose provider `implementers` does not list, is a defect the old plan already had: report it and ask.
3. Run `loom plan verify --strict <plan>`. Repair what your conversion caused, and run it again until the only findings left are the ones you report.
4. Remove the table of every stage whose units now verify, from the description and from the prose, with any sentence that only points at it. Keep the rest of the text. A stage you left without units keeps its table.
5. Show the author the diff of the plan file, then your list: every rename, every dropped note, every `after` with its sentence, every stage or unit you left open and the question that settles it. Do not commit, and do not run the plan.

## Example

A stage `store` of a Python service. Its table has three rows:

- Worker `W1`, Tier `haiku`, Files owned `src/store/load.py`, Brief path `<briefs>/store-load.md`
- Worker `W2`, Tier `sonnet (why: the merge order of two writers is undecided)`, Files owned `src/store/merge.py`, Brief path `<briefs>/store-merge.md`
- Worker `W3`, Tier `haiku`, Files owned `tests/store/test_merge_cases.py`, Brief path `<briefs>/store-tests.md`

The description says "W3 starts after W2 returns", and the brief of W2 says "Start after W1 returns". Another stage of the plan has a `W1` too, so the ids take the stage id:

```yaml
units:
  - id: store-w1
    owns: [src/store/load.py]
    brief: <briefs>/store-load.md
    lane: haiku
  - id: store-w2
    owns: [src/store/merge.py]
    brief: <briefs>/store-merge.md
    after: [store-w1]
    lane: sonnet
    facts: {settled: false, risk: open-design}
    why: "the merge order of two writers is undecided"
  - id: store-w3
    owns: [tests/store/test_merge_cases.py]
    brief: <briefs>/store-tests.md
    after: [store-w2]
    lane: haiku
```

A TypeScript stage whose rows own `web/src/cart/total.ts` and a Go stage whose rows own `export/csv.go` convert by the same table; their checks, where a brief names one, are `bun test web/src/cart` and `go test ./export/...`.
````

The verify error of stage `units-verify` names this file by the path `references/converting-worker-tables.md`, and a contract of this stage checks that the path exists: do not rename it. A contract of this stage reads these word runs in the file, with whitespace collapsed: "Never guess an order", "ask the author", "IN_PROGRESS-", "loom plan verify --strict", "Remove the table", "Never widen", "the diff", "Do not commit", "pytest", "bun test", "go test". If `loom status` is not a command of the worktree's build (`cargo run --quiet --manifest-path loom/Cargo.toml -- status --help`), report it and leave the sentence as written.

## Tests

None in this worker. After your edits run from the repository root and report each count:

```bash
rg -F -c -e 'Every row of a worker table' -e 'TABLE, not prose' -e 'Files owned | Shared context' -e 'FOUNDATION' -e 'a foundation step' -e 'Hierarchical worker table' -e 'EXECUTION PLAN - HIERARCHICAL' -e 'file-ownership table' skills/loom-plan-writer/references/authoring-detail.md skills/loom-plan-writer/references/parallelization.md skills/loom-plan-writer/references/grounding-protocols.md skills/loom-plan-writer/references/codex-implementers.md
rg -F -c -e 'share a design decision' skills/loom-plan-writer/references/authoring-detail.md
rg -F -c -e 'waves of at most three' skills/loom-plan-writer/references/parallelization.md
rg -c 'lane: haiku' skills/loom-plan-writer/references/authoring-detail.md skills/loom-plan-writer/references/parallelization.md
rg -F -c -e 'loom stage units amend' -e 'waive' skills/loom-plan-writer/references/grounding-protocols.md
rg -F -c -e 'Never guess an order' -e 'ask the author' -e 'Remove the table' -e 'Never widen' -e 'Do not commit' skills/loom-plan-writer/references/converting-worker-tables.md
rg -F -c -e 'Files owned | Shared context' skills/loom-plan-writer/references/converting-worker-tables.md
wc -l skills/loom-plan-writer/references/converting-worker-tables.md
```

Expected: the first prints nothing; the second and third print at least 1; the fourth prints 2 and 1; the fifth prints at least 1; the sixth prints at least 5; the seventh prints nothing; the line count is under 400 (the read guard's exemption covers `SKILL.md` alone).

## Checks to run

```bash
rg -c '^```' skills/loom-plan-writer/references/authoring-detail.md skills/loom-plan-writer/references/parallelization.md
rg -n '^```$' skills/loom-plan-writer/references/authoring-detail.md skills/loom-plan-writer/references/parallelization.md
```

Every fence count is even and every fence opening names a language. No build or test run.

## Traps

- Every example is given for three ecosystems across the files: Row 4 is TypeScript with bun, Row 6 Go plus TypeScript, Row 9 Python with pytest. Generic text names no tool only some projects have.
- A brief path in a block is a placeholder `doc/plans/briefs/<plan-slug>/<unit-id>.md`: keep the angle brackets as written; never write the path of another plan's brief.
- The pin on the lead rule is the word run "share a design decision": the Lead bullet list keeps it word for word.
- `authoring-detail.md` and `parallelization.md` are read by the pin test `worked_examples_carry_haiku_rows` in `loom/tests/routing_guidance_contracts.rs` (owner w6-pins), which counts Tier tables until w6 rewrites it to count `lane: haiku` lines inside a `units:` fence: write each haiku unit's lane exactly as `lane: haiku` on its own line.
- Sentences naming "Worker | Role | Tier" elsewhere in these six files: none besides the rows above. If `rg -n 'Tier' ` on authoring-detail shows a leftover table, report it.

## Report back

Files changed. Whether `converting-worker-tables.md` holds the text of Row 15 unchanged. Number of units blocks with `lane: haiku` in `authoring-detail.md` (2 expected) and in `parallelization.md` (1 expected). Sentinels that moved or vanished. `Every codex unit names an` kept. Output of the Tests commands. Any README or other reference sentence you saw that still says "worker table" (for plan 5).
