# Hierarchies, Teams, Ultracode

Read when: a stage needs more than about six workers, inter-agent messaging, or a Workflow fan-out.

- **2-level hierarchy** (main → coordinators → workers; workers NEVER spawn subagents) — for >~6 well-defined tasks in 2–4 DISJOINT file territories. Use an `EXECUTION PLAN - HIERARCHICAL` table (`SKILL.md` Section 5's `Worker | Role | Tier | Files owned | Shared context | Brief path` format, one row per coordinator and per nested worker), each worker's brief written to `doc/plans/briefs/<plan-slug>/<stage-id>/<worker>.md`, an OPTIONAL per-coordinator `Verify:` line — the tests for the code that coordinator's workers wrote and its module, never the whole suite; it is not a substitute for real verification, which stays the stage's main agent's job (full compile/test/lint) — plus the statements "Territories are DISJOINT" and "Workers NEVER spawn subagents." Each coordinator is a `loom-lead-engineer` (opus; `model: sonnet` when its territory's integration needs no judgment), the one typed agent that spawns implementers; worker model follows `../../loom-orchestration/SKILL.md#rule-7--model-allocation` per task. A coordinator has at most 3 subagents out at once, so a territory of more than three workers runs in waves of at most three. Spawn workers BY AGENT TYPE: inside a stage an untyped spawn is denied; outside one it needs an explicit `model`. On a larger or harder territory, an opus coordinator orchestrating sonnet or codex workers is a common shape (judgment at the seam, cheap execution at the leaves), chosen per task rather than by rote. Mechanics/preambles: the `loom-orchestration` skill, `## Rule 6 — Subagents`.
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

## Hierarchical worker table example

**Large fan-out (>~6 workers)** — use an `EXECUTION PLAN - HIERARCHICAL` block (coordinators × workers) instead of a flat wave, so the main agent absorbs a few compact summaries instead of a dozen raw results (the `loom-orchestration` skill, `## Rule 6 — Subagents`):

```yaml
description: |
  Implement 12 endpoint handlers plus tests.
  Use parallel subagents and skills to maximize performance.
  EXECUTION PLAN - HIERARCHICAL (2-LEVEL CAP). Each brief is written to
  doc/plans/briefs/endpoints-plan/add-endpoints/<worker>.md and committed
  alongside the plan. Spawn coordinators as loom-lead-engineer with model
  sonnet, ALL in ONE message; each coordinator spawns its own workers BY
  AGENT TYPE, each with the fixed prompt plus "Your brief: <path>. Read it in
  full before anything else."
  This stage licenses both lanes (implementers ["codex", "claude"]).
  The main agent starts A1, A2, B1 and B2 as codex units, each with its
  absolute brief path. The coordinators spawn A3 and B3 on haiku because
  their briefs pin the billing and subscription handler wiring. A4 and B4
  use sonnet for fixture-backed test convergence.

  | Worker | Role | Tier | Files owned | Shared context | Brief path |
  | ------ | ---- | ---- | ------------ | --------------- | ---------- |
  | Coordinator A | REST | lead (sonnet) (why: the handler layout is shared and undecided) | src/api/rest/** | — | doc/plans/briefs/endpoints-plan/add-endpoints/coord-a.md |
  | A1 | users.rs | codex terra | src/api/rest/users.rs | src/api/rest/mod.rs | doc/plans/briefs/endpoints-plan/add-endpoints/a1-users.md |
  | A2 | orders.rs | codex terra | src/api/rest/orders.rs | src/api/rest/mod.rs | doc/plans/briefs/endpoints-plan/add-endpoints/a2-orders.md |
  | A3 | billing.rs | haiku | src/api/rest/billing.rs | src/api/rest/mod.rs | doc/plans/briefs/endpoints-plan/add-endpoints/a3-billing.md |
  | A4 | REST tests | sonnet (why: fixture-backed test convergence) | tests/api/rest/** | src/api/rest/** (read-only) | doc/plans/briefs/endpoints-plan/add-endpoints/a4-tests.md |
  | Coordinator B | GraphQL | lead (sonnet) (why: the handler layout is shared and undecided) | src/api/graphql/** | — | doc/plans/briefs/endpoints-plan/add-endpoints/coord-b.md |
  | B1 | queries.rs | codex terra | src/api/graphql/queries.rs | src/api/graphql/mod.rs | doc/plans/briefs/endpoints-plan/add-endpoints/b1-queries.md |
  | B2 | mutations.rs | codex terra | src/api/graphql/mutations.rs | src/api/graphql/mod.rs | doc/plans/briefs/endpoints-plan/add-endpoints/b2-mutations.md |
  | B3 | subscriptions.rs | haiku | src/api/graphql/subscriptions.rs | src/api/graphql/mod.rs | doc/plans/briefs/endpoints-plan/add-endpoints/b3-subscriptions.md |
  | B4 | GraphQL tests | sonnet (why: fixture-backed test convergence) | tests/api/graphql/** | src/api/graphql/** (read-only) | doc/plans/briefs/endpoints-plan/add-endpoints/b4-tests.md |

  Coordinator A verify (optional; the tests for its workers' code and module, never the whole suite): loom test -- cargo test --test rest_api   # TypeScript `loom test -- bunx vitest run tests/rest`, Python `loom test -- uv run pytest tests/test_rest.py`, Go `loom test -- go test ./rest/...`
  Coordinator B verify (optional; the tests for its workers' code and module, never the whole suite): loom test -- cargo test --test graphql   # same shape in the other ecosystems
  Territories are DISJOINT. Workers NEVER spawn subagents.
  Coordinators return compact summaries only. The stage's full check is the gate;
  the daemon starts it when the last worker returns, and a coordinator's scoped
  check never substitutes for it.
```

In a hierarchical plan, assign Codex and agy rows to the main agent. The worker table names their implementer as `codex` or `agy`, and the stage signal carries their launch commands.
