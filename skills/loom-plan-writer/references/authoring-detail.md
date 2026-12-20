# Authoring Detail — full text behind the short forms

Read when: a short form in `SKILL.md` Sections 2, 4, 5, 6, 7, 9 or 10 leaves a question open. Each heading names the `SKILL.md` section it expands.

## Sections 2 and 4 — Exploration and model selection

Follow `../SKILL.md` Sections 2 and 4. The allocation policy lives in
`../../loom-orchestration/SKILL.md#rule-7--model-allocation`; quote applicable
rules in each worker brief.

## Section 5 — Parallelization

> ⚠️ **STAGES ARE EXPENSIVE** — each creates a worktree, spawns a session, costs real time and tokens. STRONGLY prefer subagents within ONE stage over additional stages.
>
> ⚠️ **BIAS TOWARD AS FEW SUBAGENTS AS POSSIBLE.** Fewer, larger-context subagents with well-scoped disjoint file territories beat many tiny ones — every subagent spin-up costs coordination overhead and a slice of context, and a well-specified subagent can absorb more work than a narrowly-scoped one. Before fanning out, ask whether ONE subagent (or a small number, each owning a whole disjoint territory) can do it; split further only when a territory is a whole separate job or a single subagent's assignment would blow its own context budget. Group small tasks into ONE subagent, never one subagent per task or per file — four files with a one-line edit each is ONE subagent. The `>~6 worker tasks?` column below counts subagents after grouping, never raw tasks.

Classic mistakes:

- 4 stages each editing an independent config file → 1 stage with as few subagents as the file territories require.
- A cohesive feature split BY LAYER (schema / runtime / doctrine, or model / service / controller) because each layer imports the one before it. Every one of those is a compile-order dependency, so they all answer NO to Q1: one stage, a foundation step for the shared contract, then parallel subagents over disjoint files. This is the most common fragmentation there is, because "B imports A" feels like a stage boundary when it is only a compile ordering.

### Subagent file exclusivity (CRITICAL)

- Each subagent MUST have EXCLUSIVE write access to its files — **two subagents writing one file = LOST WORK.** Include a file-ownership table in the stage description.
- **File-exclusivity is necessary but NOT sufficient — check TYPE/import dependencies too.** If subagent A's file DEFINES a type/signature/API that subagent B's file imports, running them in parallel is a race even with disjoint WRITE sets (B compiles against a contract A hasn't written). Assign the shared type/signature/API to a FOUNDATION worker that finishes BEFORE the consumer subagents fan out; the main agent writes it only when it passes orchestration Rule 7's small-change test.
- **Keep the worker chain parallel.** A worker that only needs a signature or type does not need the file that defines it: pin that interface in the dependant's brief and both start at once. Flag in the plan prose any worker expected to run past ~30 minutes (one such worker held a whole stage while its siblings finished) and any chain of 3 or more strictly sequential workers in one stage; split the long worker at a seam a brief can pin, or pin the interfaces so the later workers start without waiting.

### Briefs as files

Each worker's brief is written to `doc/plans/briefs/<plan-slug>/<stage-id>/<worker>.md` and committed
alongside the plan — not pasted inline into the stage description. The stage description then carries
a TABLE, not prose, naming every worker:

`Worker | Role | Tier | Files owned | Shared context | Brief path`

The rules the old prose `EXECUTION PLAN` block carried still apply and belong in the prose around the
table: territories are DISJOINT — no two rows share a write path; workers NEVER spawn subagents; the
orchestrator spawns every worker BY AGENT TYPE, ALL in ONE message. Each spawn gets a short fixed
prompt plus the line `Your brief: <path>. Read it in full before anything else.` — the full task detail
(exact paths, signatures, patterns to match, explicit steps, acceptance) lives in the brief file, not
in the prompt or the table. Pick each row's tier and write its brief by `SKILL.md` Section 4's lowest-tier,
fullest-brief rule.

```yaml
description: |
  Implement auth, logging, and metrics modules.
  Auth needs sonnet to trace session renewal across callers. Logging needs
  sonnet to iterate on fixture-backed startup tests. The metrics brief pins
  each counter name and registration edit, so metrics goes to haiku.
  Use parallel subagents and skills to maximize performance.
  Territories below are DISJOINT. Workers NEVER spawn subagents. Spawn every
  worker BY AGENT TYPE, ALL in ONE message, each with the fixed prompt plus
  "Your brief: <path>. Read it in full before anything else."

  | Worker | Role     | Tier   | Files owned      | Shared context            | Brief path |
  | ------ | -------- | ------ | ---------------- | -------------------------- | ---------- |
  | W1     | Auth     | sonnet | src/auth/*.rs     | src/config.rs (read-only)  | doc/plans/briefs/add-modules/add-auth-logging-metrics/w1-auth.md |
  | W2     | Logging  | sonnet | src/logging/*.rs  | src/config.rs (read-only)  | doc/plans/briefs/add-modules/add-auth-logging-metrics/w2-logging.md |
  | W3     | Metrics  | haiku  | src/metrics/*.rs  | src/config.rs (read-only)  | doc/plans/briefs/add-modules/add-auth-logging-metrics/w3-metrics.md |
```

For each Codex job, hand the unit its absolute brief path; nobody retypes the brief.
Without a committed brief, write one under the worktree scratch directory.
The brief names owned files, entry symbols, done condition and traps, and quotes applicable
declared-skill rules: Codex opens no skill files. Keep a concern's code, consumers and tests
together in dependency order, spanning several files where cohesive. Waves follow dependencies
on another job's result on disk; never slice jobs into waves by the cap of 6.

Use `loom-software-developer` (haiku) for every row whose brief settles its decisions, `loom-software-engineer` (sonnet) for a row that needs exploration or test iteration, `loom-senior-software-engineer` for judgment, and `loom-lead-engineer` for a self-contained sub-system (below). On a stage that licenses Codex or agy, the main agent starts its units using the commands in the stage signal. See [Codex Implementers and Lane Choice](codex-implementers.md) and [Agy Implementers](agy-implementers.md).

### Lead engineer rows

Direct the stage agent to a `loom-lead-engineer` when all of these hold:

- the stage holds a self-contained sub-system (a component, sub-feature or group of modules) behind
  interfaces the plan can state;
- its pieces share a design decision that is not yet settled, so splitting them into independent
  worker briefs would leave the plan author settling that decision before the code answers it;
- its work splits into 2-3 narrow pieces across more than one file, a team of at most 3 subagents.

Do not use one for a small or single-file change (a worker), one hard piece
(`loom-senior-software-engineer`, which implements alone), pieces that share no design decision or
whose interfaces with each other the plan already pinned (workers directly), or reading alone
(`Explore`). The interfaces in the first condition are the lead's outer boundary; a pinned interface
between its own pieces means the plan settled the design and workers take them. Two leads in one
stage own disjoint territories, like any two rows. A lead counts as one subagent toward the
`>~6 worker tasks?` column;
a hierarchy of more than ~6 tasks uses leads as its coordinators (`parallelization.md`).

The lead is one table row. Its brief states the problem, the constraints, the interfaces it must
keep or expose to other rows, the acceptance and the focused test command; it names no team split,
because choosing one is the lead's job. The stage agent spawns it BY AGENT TYPE like any worker and
keeps the gate, the review loop and the commit.

```yaml
description: |
  Add the export pipeline, settings page and export configuration examples.
  Use parallel subagents and skills to maximize performance.
  Territories below are DISJOINT. Spawn every row BY AGENT TYPE, ALL in ONE
  message, each with the fixed prompt plus
  "Your brief: <path>. Read it in full before anything else."
  L1 is a loom-lead-engineer: it designs the export sub-system and builds it
  with a team of at most 3 subagents; its team gets no rows here.
  W1 needs sonnet to trace settings persistence. W2 uses haiku because its
  brief pins the config keys, defaults and text for both files.

  | Worker | Role            | Tier        | Files owned         | Shared context             | Brief path |
  | ------ | --------------- | ----------- | ------------------- | -------------------------- | ---------- |
  | L1     | Export pipeline | lead (opus) | src/export/**       | src/config.rs (read-only)  | doc/plans/briefs/export/add-export/l1-export.md |
  | W1     | Settings page   | sonnet      | src/ui/settings.rs  | src/config.rs (read-only)  | doc/plans/briefs/export/add-export/w1-settings.md |
  | W2     | Config examples | haiku       | doc/export-options.md, examples/export.toml | src/config.rs (read-only) | doc/plans/briefs/export/add-export/w2-config-examples.md |
```

## Section 6 — Prose promises

**⛔ Prose promises MUST land in the YAML — a deliverable named only in prose is built by NOBODY.** Loom's gates see only `acceptance`/`artifacts`/`wiring`/`wiring_tests`; a capability that lives in the overview alone lets every stage complete green while the promise is never written. (Logged: a plan called an uploader "load-bearing" in prose, assigned it to no stage, closed green — and stalled its consumer plan at zero code.) Mechanics:

- **Write the overview LAST, derived from the stage graph** — never the reverse. Prose describing work no stage owns is the single highest-value thing to lint for.
- For every capability the prose names ("ships X", "exposes Y", a public-contract section), grep your OWN plan: the symbol must appear in exactly ONE stage's `artifacts:` AND be proven by a `wiring:` pattern or behavioral `acceptance` entry. Zero YAML hits outside the prose = plan defect.
- **Stage completion is not interface completion.** "All stages Completed" implies "all promised symbols exist" ONLY if each promised export is encoded as an artifact plus a consumer-side proof — encode it.
- If a stage's acceptance can only be met by editing file X, X belongs in that stage's `files:` — a read-only list that excludes the seam converts a 3-line edit into a blocker.

## Section 7 — working_dir and memory routing

`EXECUTION_PATH = WORKTREE_ROOT / working_dir`. ALL paths — `acceptance`, `artifacts`, `wiring.source` — resolve relative to it. Imagine you `cd`-ed into `EXECUTION_PATH` first.

**Pre-flight (answer before writing any acceptance criterion):** (Q1) what is `working_dir`? (Q2) do the build files exist at that path — if `working_dir: "loom"`, `Cargo.toml` must be at `loom/`? (Q3) are all my paths relative to `working_dir`, not repo root?

```yaml
- id: build-check
  working_dir: "loom"          # Cargo.toml lives in loom/
  acceptance:
    - "cargo test --lib feature::"     # scoped to this stage's own module
    - "./target/debug/myapp --help"    # ✅  (or bare "myapp --help" if on PATH)
  artifacts: ["src/feature.rs"]        # ✅ resolves to loom/src/feature.rs
  # ❌ "loom/src/feature.rs" would become loom/loom/src/feature.rs
```

Common symptoms: `could not find Cargo.toml` → `working_dir` wrong; double-path `loom/loom/...` → drop the redundant prefix; `rg` finds nothing → searching from the wrong dir. **Mixed directories? Separate stages — one working_dir each.**

For memory routing, use `../SKILL.md` Section 7 and quote applicable instructions
in worker briefs.

## Section 9 — Silent-failure awareness

Follow the failure, dispute and block rules in `../SKILL.md` Section 9.

## Section 10 — Merge vs. separate, sequential stages

**Merge vs. separate stages** — independent file changes belong in ONE stage with parallel subagents (worktree + session + merge ×1), NOT one stage each (×N cost, N merges, conflict risk). Separate stages only when the Stage Necessity Test (`SKILL.md` Section 5) forces it: a merge-order dependency, file overlap, a named verification checkpoint, or a context-budget overflow. A compile-order dependency is a foundation step, not a stage boundary.

**Sequential stages when files overlap** — two edits to the SAME file can't run in parallel; chain them with `dependencies` so loom serializes the worktrees (no merge conflict):

```yaml
- id: add-auth-to-handler
  dependencies: ["knowledge-bootstrap"]
  files: ["src/api/handler.rs"]
  wiring:
    - source: "src/api/handler.rs"
      pattern: "auth_middleware"
      description: "Auth middleware applied to handler"
- id: add-logging-to-handler
  dependencies: ["add-auth-to-handler"]   # sequential — same file
  files: ["src/api/handler.rs"]
  wiring:
    - source: "src/api/handler.rs"
      pattern: "log_request"
      description: "Request logging added to handler"
```
