# Canonical Plan Template

Read when writing plan YAML. Copy and adapt this single-implementation-stage example; add stages only when the change is too large for one session; the shape rule in ../SKILL.md Section 5 says how to split it. A plan with two or more implementation stages adds the integration-verify stage after them (`bookend-stages.md`). This is the canonical bookend template.

````markdown
# Plan: [Title]

Implements: [section_<nn>, section_<nn>, ... or none]

## Overview
[2–3 sentences: what this accomplishes and why.]

## Goals
- [Primary goal]  - [Constraint / non-goal]

## Execution Diagram
```mermaid
graph LR
    knowledge-bootstrap --> stage-a
    stage-a --> knowledge-distill
```

## Stages

### 1. Knowledge Bootstrap
Explore codebase, populate `doc/loom/knowledge/`. Acceptance: the knowledge check passes against the committed baseline.

### 2. Feature A (the one implementation stage)
Purpose, dependencies, the units (id, owns, lane, brief, check), files, acceptance with the whole-suite command, code_review dimensions, and the risk-checklist walk: the areas that apply and the contract covering each. A plan with two or more implementation stages adds the integration-verify stage after them (bookend-stages.md).

### Knowledge Distillation
Curate memories → knowledge, unimplemented reviewer suggestions included; update README/CONTRIBUTING. Depends on stage-a.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  stages:
    - id: knowledge-bootstrap
      name: "Bootstrap Knowledge Base"
      summary: "Maps the codebase into the knowledge base so later stages start informed."
      stage_type: knowledge
      description: |
        Explore codebase and populate doc/loom/knowledge/.
        Use parallel subagents and skills to maximize performance.
        Run loom knowledge sync to rebuild derived retrieval artifacts. The knowledge
        directory scaffold and source graph are created automatically at loom init and
        at run startup, so this stage exists to write CONTENT, never to create the
        directory or seed it from static analysis.
        Spawn parallel Explore subagents (`model: sonnet`; entry-points, patterns, conventions),
        each returning loom knowledge update commands. Review mistakes.md first.
        TIER ROUTING: findings ~40 lines or fewer go inline in the tier-1 file;
        larger findings go via loom knowledge update <category>/<slug> with a
        2-4 line tier-1 summary + link. INDEX.md regenerates automatically on
        every knowledge write; there is no final index step.
        Use loom knowledge CLI, NOT Write/Edit. NEVER Claude Code auto-memory.
      dependencies: []
      acceptance:
        # fails only on structural issues the committed baseline does not record
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
      files: ["doc/loom/knowledge/**"]
      working_dir: "."
      artifacts:
        - "doc/loom/knowledge/architecture.md"
        - "doc/loom/knowledge/entry-points.md"

    - id: stage-a
      name: "Feature A"
      summary: "Adds feature A behind its public entry point, with tests for the rejected cases."
      stage_type: standard
      skills: ["loom-rust"]
      description: |
        Use parallel subagents and skills to maximize performance.
        Implement feature A. [Exact paths, signatures, patterns to follow,
        wiring, error handling — see Section 4. Workers are the units below,
        one brief file each.]
        [Name the public surface the contracts call, e.g.
        create_feature_a(name: &str) -> Result<Record, CreateError>: the
        contract writer, a companion session that starts with this stage, writes
        them from this description while the units are built.]
        [When the contracts span two or more files:]
        The contract writer writes them as an agent team, one teammate per contract file; it writes the shared harness first, settles conflicts between teammates, and runs the single freeze.
        You never edit a contract file or a path under the stage's harness globs.
        This stage is the plan's only implementation stage, so its acceptance
        carries the whole-suite command and code_review lists the dimensions.
        MEMORY: record mistakes/decisions/surprises via loom memory immediately;
        NEVER loom knowledge (implementation stage); NEVER auto-memory.
      dependencies: ["knowledge-bootstrap"]
      # dependency_why: { <dependency id>: "<one sentence>" }  only for a dependency that itself depends on an implementation stage: what this stage needs from that stage's finished work
      units:
        - id: w1-core
          owns: ["src/feature_a/mod.rs", "src/main.rs", "src/lib.rs"]
          creates: ["feature_a.create_feature_a"]
          brief: doc/plans/briefs/feature-a/w1-core.md
          lane: haiku
          facts: { settled: true, mechanical: false, risk: none }
          check: ["cargo test --lib feature_a::"]     # scoped to this unit; the project's own form: pytest tests/feature_a, go test ./feature_a/..., bun test src/feature_a
        - id: w2-tests
          owns: ["tests/feature_a_extra.rs"]
          brief: doc/plans/briefs/feature-a/w2-tests.md
          after: [w1-core]
          lane: haiku
          facts: { settled: true, mechanical: true, risk: none }
          check: ["cargo test --test feature_a_extra"]
      acceptance:
        - command: "cargo test"    # the whole-suite command of the project's runner (pytest, go test ./..., bun test): required on the one implementation stage
          exclusive: true          # it runs alone: beside it the stage's other checks would share its checkout
        - "cargo clippy -- -D warnings"   # the project's lint (ruff check ., go vet ./..., bunx eslint .)
        - "cargo build"
        - "myapp --help"           # functional smoke
      before_stage:                 # true at the stage's base, false once the work is done
        - command: "myapp feature-a --help"
          exit_code: 2
          description: "The subcommand does not exist yet."
      after_stage:                  # a post-condition of this stage's own work
        - command: "myapp feature-a --help"
          description: "The new subcommand is reachable."
      code_review:
        dimensions: ["security", "architecture", "build/test/sandbox", "functional", "performance"]
      files: ["src/feature_a/**", "src/main.rs", "src/lib.rs", "tests/feature_a_contracts.rs", "tests/feature_a_extra.rs"]
      working_dir: "."
      artifacts: ["src/feature_a/mod.rs"]
      reachable:
        - symbol: create_feature_a    # a bare, distinctive symbol: only the last scope segment is compared
          from: dispatch
          description: "The CLI dispatches to feature A."
      contracts:                   # risk area: untrusted input
        - id: rejects-empty-name
          file: tests/feature_a_contracts.rs
          test: rejects_empty_name
          runner: cargo-test
          scenario: "calls create_feature_a with an empty name"
          rejects: "a create that stores the empty name instead of returning CreateError"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records what this plan learned in the knowledge base and updates the user docs."
      stage_type: knowledge-distill
      description: |
        Curate all stage memories into permanent knowledge; update user docs.
        NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents — memories are compact summaries;
        lean on them and keep code spot-reads narrow.
        START with loom memory pending --group (corrections, mistakes,
        decisions, other); read the plan's Overview, any Decisions section and
        the stage sections it concerns, by line range, and the knowledge sections it touches.
        CORRECTIONS FIRST: apply every `stale-knowledge:` memory in place with
        loom knowledge replace-section <file> "<heading>" "<body>" - never with
        loom knowledge update, which appends the fix below the stale text.
        Then curate mistakes (prevention rules), patterns, decisions, conventions via
        loom knowledge update. TIER ROUTING: findings ~40 lines or fewer go
        inline in the tier-1 file; larger findings go via loom knowledge update
        <category>/<slug> with a 2-4 line tier-1 summary + link. INDEX.md
        regenerates automatically on every knowledge write.
        Update README/CONTRIBUTING for changed behavior (relevant sections only);
        if nothing user-facing changed, skip but record WHY in memory.
        SUGGESTIONS: record every unimplemented reviewer suggestion (listed
        under suggestions by loom memory pending --group) in concerns or the
        topic it belongs to, then resolve it promoted, merged or discarded.
        RECEIPTS: every Note/Decision/Question taken into knowledge gets
        loom memory resolve <id> --outcome promoted|merged|discarded|deferred
        right after the write that used it (--target/--reason as appropriate);
        finish with loom memory pending --strict and resolve whatever it lists.
        LAST, if this stage removed structural issues, ratchet the baseline:
        loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      dependencies: ["stage-a"]
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"   # fails only on NEW structural issues; never opens the context store
        - "loom memory pending --strict"    # fails if any memory event lacks a receipt — reads .loom/work/memory only
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
      working_dir: "."
```

<!-- END loom METADATA -->
````

**When files overlap** — the shared lines go to the skeleton stage and the file to one owner; chain two stages with `dependencies` only when neither can own it (`authoring-detail.md`). **Large fan-out (>~6 units)** — a hierarchical `units` block with `after` edges; example in `parallelization.md`.
