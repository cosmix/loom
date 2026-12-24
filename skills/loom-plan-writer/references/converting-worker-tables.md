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
| `id` | The Worker cell in lower case, every character outside `a-z`, `0-9` and `-` replaced by `-`, leading hyphens dropped, at most 64 bytes. An id is unique in the plan: when two stages use one label, prefix each with its stage id (`store-w1`, `web-w1`). List every rename. |
| `owns` | The Files owned cell, one entry per path or glob, without backticks and without a trailing note such as `(new)`. Keep every entry as written. |
| `brief` | The Brief path cell. A row without one has no brief: ask who writes it. |
| `lane` | The Tier cell, through the lane table below. |
| `why` | The text of `(why: ...)` in the Tier cell, word for word. |

Cut from the Tier cell, in this order: the `(why: ...)` reason, backticks, and one trailing note that gives an effort or an agent (`(effort high)`, `/xhigh`, `(loom-senior-software-engineer)`). An effort note becomes the unit's `effort` key. Compare what is left without regard to case. Say every note you dropped.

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

Any other cell names no lane: put it to the author and write nothing for that row until they answer. A lead row (Tier `lead (opus)`) is such a cell. Propose one unit on `lane: opus` with `risk: open-design` in its `facts` and a `why` that names the design decision the row or its brief calls open, and say in its brief that it needs a lead; its team members had no rows and get no units.

## What a row does not hold

- **`after`.** Take it from the order the stage states: in its description, its prose section, the Shared context cells and the briefs ("W3 starts after W2 returns", a list of waves, "first", "then", "once W1 has returned"). A unit lists in `after` the ids of the units of its own stage that it waits for. Units the text says start together get no `after`. For every unit, keep the sentence its `after`, or its absence, came from.
- **Never guess an order.** Two units with no `after` between them start at once in one worktree. Never assert that two units are independent because nothing says otherwise. Where the text says nothing about the order inside a stage, or reads two ways, ask the author. With nobody to ask, leave that stage as it is, without units, and say so: verify keeps naming it, and the plan cannot run until someone decides.
- **`facts`.** Leave them out unless the text says otherwise: the defaults are `settled: true`, `mechanical: false`, `risk: none`. For a unit above the floor lanes (`haiku`, `codex terra`, `codex luna`, `agy helium`) verify warns when the facts say settled with no risk and when the `why` is blank. Read the row's reason and the brief: "undecided" or "open" is `settled: false` with `risk: open-design`; an invariant that spans modules is `risk: cross-module`; a lock, a queue or shared state is `risk: concurrency`; untrusted input, credentials or a permission check is `risk: security`. A `codex luna` unit needs `mechanical: true`: set it when the row describes scaffolding, boilerplate or very small tests. When the text gives no reason for a lane above the floor, ask. Never write a `why` the plan does not hold: with nobody to ask, leave it blank and list the unit.
- **`check`, `creates`, `changes`.** Write a `check` only when the brief names the unit's own scoped test command (`pytest tests/store/test_merge.py`, `bun test web/src/cart`, `go test ./export/...`, `cargo test --lib store::`). Write `creates` and `changes` only when the brief lists the symbols. Left out, they claim nothing and nothing is checked.

## A stage with no table

Invent no units. Read the description and `files:`. When the description names the pieces of work and the files of each, propose one unit per piece, with the brief you would write for each, and ask the author before you write anything. With nobody to ask, stop at the proposal.

## Finish

1. Write the `units:` list as a key of the stage, beside `files:`.
2. Change nothing else. Never widen `files:`, add a `waive` entry, change `implementers` or drop a path to make a finding go away. An `owns` entry outside the stage's `files:`, or a lane whose provider `implementers` does not list, is a defect the old plan already had: report it and ask. So are two rows that own one file with no stated order (verify refuses the overlap).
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
