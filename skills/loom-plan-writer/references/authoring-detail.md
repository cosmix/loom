# Authoring Detail — full text behind the short forms

Read when: a short form in `SKILL.md` Sections 2, 4, 5, 6, 7, 9 or 10 leaves a question open. Each heading names the `SKILL.md` section it expands.

## Sections 2 and 4 — Exploration and model selection

Follow `../SKILL.md` Sections 2 and 4. The allocation policy lives in
`../../loom-orchestration/SKILL.md#rule-7--model-allocation`; quote applicable
rules in each worker brief.

## Section 5 — Parallelization

The shape rule and the worker rule are in `SKILL.md` Section 5; this section holds examples.

Classic mistakes:

- A chain of stages in which each waits for the last because it imports a signature the first could have merged as a stub → one skeleton stage, then stages side by side.
- 4 stages each editing an independent config file, when the whole change fits one session → 1 stage with one worker per file territory.
- A change too large for one stage split by layer (schema, then runtime, then doctrine) so that each layer waits for the one before → split by territory behind a skeleton instead; the layers' shared signatures and registrations are the skeleton's.

### Subagent file exclusivity (CRITICAL)

- Each subagent MUST have EXCLUSIVE write access to its files — **two subagents writing one file = LOST WORK.** List the stage's workers as a `units:` block in the stage YAML: two units own one path only when `after` orders them, and `loom plan verify` checks it.
- **File-exclusivity is necessary but NOT sufficient — check TYPE/import dependencies too.** If subagent A's file DEFINES a type/signature/API that subagent B's file imports, running them in parallel is a race even with disjoint WRITE sets (B compiles against a contract A hasn't written). Give the shared type/signature/API to one unit (its `creates` or `changes` entry) and name that unit in each consumer unit's `after`, so it finishes BEFORE the consumers start; every tracked file that holds a changed symbol is owned by a unit or listed under the stage's `waive` with a reason, and `loom plan verify` finds them; the main agent writes it only when it passes orchestration Rule 7's small-change test.
- **Keep the worker chain parallel.** A worker that only needs a signature or type does not need the file that defines it: pin that interface in the dependant's brief and both start at once. Flag in the plan prose any worker expected to run past ~30 minutes (one such worker held a whole stage while its siblings finished) and any chain of 3 or more strictly sequential workers in one stage; split the long worker at a seam a brief can pin, or pin the interfaces so the later workers start without waiting.

### Briefs as files

Each unit's brief is written to `doc/plans/briefs/<plan-slug>/<unit-id>.md` and committed alongside the plan, not pasted into the stage description. The stage lists its workers as a `units:` block in the stage YAML (the fields are in `SKILL.md` Section 6): `id`, `owns`, `creates`, `changes`, `brief`, `after`, `lane`, `facts`, `check`, `why`. Territories are DISJOINT: only units ordered by `after` may share a path. Workers NEVER spawn subagents. The stage session staffs from the units section of its signal: one worker per unit on the unit's lane, units with an empty `after` together in ONE message, each spawn given a short fixed prompt plus the line `Your brief: <path>. Read it in full before anything else.` The full task detail (exact paths, signatures, patterns to match, explicit steps, acceptance) lives in the brief file.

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

For each Codex job, hand the unit its absolute brief path; nobody retypes the brief.
Without a committed brief, write one under the worktree scratch directory.
The brief names owned files, entry symbols, done condition and traps, and quotes applicable
declared-skill rules: Codex opens no skill files. Keep a concern's code, consumers and tests
together in dependency order, spanning several files where cohesive. Waves follow dependencies
on another job's result on disk; never slice jobs into waves by the cap of 6.

Use `loom-software-developer` (haiku) for every unit on lane haiku whose brief settles its decisions, `loom-software-engineer` (sonnet) for a unit that needs exploration or test iteration, `loom-senior-software-engineer` for judgment, and `loom-lead-engineer` for an opus unit whose brief says it needs a lead (below). On a stage that licenses Codex or agy, the main agent starts its units using the commands in the stage signal. See [Codex Implementers and Lane Choice](codex-implementers.md) and [Agy Implementers](agy-implementers.md).

### Lead engineer units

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
stage own disjoint territories, like any two units. A lead counts as one worker toward the more-than-about-6-workers count;
a hierarchy of more than ~6 tasks uses leads as its coordinators (`parallelization.md`).

The lead is one unit on `lane: opus`, never a small or single-file one, whose `facts` carry `risk: open-design` and whose `why` says which design decision is open. Its brief says it needs a lead and states the problem, the constraints, the interfaces it must
keep or expose to other units, the acceptance and the focused test command; it names no team split,
because choosing one is the lead's job. The stage agent spawns it BY AGENT TYPE like any worker and
keeps the gate, the review loop and the commit.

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

l1-export is spawned as a `loom-lead-engineer` that designs the export sub-system and builds it with a team of at most 3 subagents; its team gets no units.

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
    - "cargo test --lib feature::"     # scoped to this stage's own module (TypeScript `bunx vitest run <path>`, Python `uv run pytest <file>`, Go `go test ./<pkg>/...`)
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

**Merge vs. separate stages** — independent file changes that fit one session belong in ONE stage with one worker per independent piece (worktree + session + merge ×1). A change too large for one session is split by territory into stages that run side by side behind a skeleton stage (`SKILL.md` Section 5), never into a chain. A type that one worker writes and another imports is settled by a unit's `after` inside a stage and by the skeleton across stages, never by a new stage edge.

**Sequential stages when files overlap** — give a file two stages would both edit to one of them, after the skeleton has merged the shared lines. When both must change it, in order, chain them with `dependencies` so loom serializes the worktrees (no merge conflict):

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

A chain that makes the plan deeper than two states its reason in the stage key `dependency_why`, a map from a dependency's id to one sentence: `dependency_why: { api: "the docs build reads the registry the api fills" }`. `loom plan verify` warns on a missing or blank reason and on a key that is no dependency of the stage, and `--strict` fails the warning.
