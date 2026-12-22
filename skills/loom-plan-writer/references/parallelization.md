# Hierarchies, Teams, Ultracode

Read when: a stage needs more than about six workers, inter-agent messaging, or a Workflow fan-out.

- **2-level hierarchy** (main → coordinators → workers; workers NEVER spawn subagents) — for >~6 well-defined tasks in 2–4 DISJOINT file territories. Use a `units:` block (the fields are in `SKILL.md` Section 6) with one unit per coordinator, owning the coordinator's whole territory glob, and one unit per worker the main agent starts itself; a coordinator's own workers get no units; each unit's brief is written to `doc/plans/briefs/<plan-slug>/<unit-id>.md`, an OPTIONAL per-coordinator `check` entry — the tests for the code that coordinator's workers wrote and its module, never the whole suite; it is not a substitute for real verification, which stays the stage's main agent's job (full compile/test/lint) — plus the statements "Territories are DISJOINT" and "Workers NEVER spawn subagents." Each coordinator unit is on `lane: opus` and its brief says it needs a lead: it is a `loom-lead-engineer`, the one typed agent that spawns implementers; worker model follows `../../loom-orchestration/SKILL.md#rule-7--model-allocation` per task. A coordinator has at most 3 subagents out at once, so a territory of more than three workers runs in waves of at most three. Spawn workers BY AGENT TYPE: inside a stage an untyped spawn is denied; outside one it needs an explicit `model`. On a larger or harder territory, an opus coordinator orchestrating sonnet or codex workers is a common shape (judgment at the seam, cheap execution at the leaves), chosen per task rather than by rote. Mechanics/preambles: the `loom-orchestration` skill, `## Rule 6 — Subagents`.
- **Ultracode** (`ultracode: true`) — licenses the stage's session for Workflow orchestration: scripted fan-out/verify over tens of agents inside ONE session, zero cross-stage merges. Reach for it whenever a stage — or a would-be GROUP of sibling stages — matches any of: ≳10 homogeneous work units (files to migrate, modules to audit, endpoints to cover); breadth-first exploration or research whose total coverage exceeds one context window; a high-stakes verification gate wanting multi-perspective adversarial review (N independent skeptics / judge panels, not one reviewer); or generating competing implementations and selecting the best. Check every candidate group of parallel stages against this list before defaulting to more stages — don't wait for it to become obvious.
- **Stage-collapse rule.** Prefer ONE ultracode stage over 3+ parallel sibling stages that perform the SAME operation on different file sets — every extra stage costs a worktree, a session spin-up, a branch merge, and merge-conflict risk with its siblings, where a Workflow runs the identical fan-out inside one session with no cross-stage merge at all. Heuristic: siblings differing only in WHICH files they touch → collapse into one ultracode stage; siblings differing in WHAT they do → keep them as separate stages.
- **Cost/latency discipline — stay judicious.** Multi-agent orchestration runs roughly an order of magnitude more tokens than a single session (published measurements land around 15×), and wall-clock stretches once fan-out queues past the runtime's concurrency ceiling (~16 agents run concurrently; the rest wait). License it PER STAGE with the existing MANDATORY one-sentence justification in the description — never as a plan-wide default. Do NOT ultracode ordinary implementation, small scope (below ~10 units), or tightly coupled/sequential work — multi-agent measurably underperforms on tightly interdependent coding. Run the Workflow's worker agents at the cheapest adequate tier (haiku for settled per-file operations, sonnet when a unit needs exploration or test iteration).
- **Claude-only.** Ultracode Workflow fan-out spawns Claude subagents. On a mixed stage, the main agent starts Codex or agy workers outside the Workflow with `loom subagents start --provider codex|agy`. Choose `ultracode` and `implementers` independently.
- **Agent teams** — wide, exploratory scope needing inter-agent comms or dynamic task discovery (~7× whole-job cost; the `loom-orchestration` skill, `## Rule 6 — Subagents`). Don't use for concrete file-partitioned work.

**Codex waves follow dependencies.** Order code, consumers and tests inside one concern's job
first, across several files where cohesive. A later wave exists only when a job needs another
job's result on disk. Never slice a list into waves by the cap of 6. Two jobs never write one file.
Size by the measured rates and limits in `codex-implementers.md`. Without a committed brief,
write one under the worktree scratch directory and pass its absolute path.

## Hierarchical units example

**Large fan-out (>~6 workers)** — use a `units:` block with one unit per coordinator (coordinators × workers) instead of a flat wave, so the main agent absorbs a few compact summaries instead of a dozen raw results (the `loom-orchestration` skill, `## Rule 6 — Subagents`):

```yaml
implementers: [claude, codex]   # a codex or agy lane needs its provider here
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
    lane: opus
    why: "open decision: the pagination and error envelope the REST handlers share"
    facts: { settled: false, mechanical: false, risk: open-design }
    check: ["pytest tests/api/rest"]
  - id: c2-graphql
    owns: [src/api/graphql/**, tests/api/graphql/**]
    creates: [api.graphql.build_schema]
    brief: doc/plans/briefs/<plan-slug>/c2-graphql.md
    after: [w1-schemas]
    lane: opus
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

c1-rest and c2-graphql, whose briefs say they need a lead, are spawned as `loom-lead-engineer` coordinators, each with a team of at most 3 subagents that gets no units. Territories are DISJOINT and workers NEVER spawn subagents. Coordinators return compact summaries only. The stage's full check is the gate; the daemon starts it when the last worker returns, and a unit's `check` never substitutes for it.

In a hierarchical plan, assign Codex and agy units to the main agent. A unit's `lane` (`codex terra`, `agy helium`) names its implementer, and the stage signal carries their launch commands.
