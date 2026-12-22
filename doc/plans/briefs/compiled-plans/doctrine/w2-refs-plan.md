Read `doc/plans/briefs/compiled-plans/common.md` in full before this brief.

In the replacement texts below, `<slug>` inside a brief path stands for the word `feature-a`: write `feature-a` in the file. The placeholder keeps this brief from naming a brief path that does not exist.

# w2-refs-plan: stage doctrine, lane codex sol (gpt-6.2-sol), effort high; common.md rule 13 binds you (why: plan-template.md must pass the worktree's `loom plan verify`; 36 KB v2-contracts.md with 12 rows). Role: four plan-writer reference files, about 30 minutes. Builds decisions D2, D4, D5 and the units, claims and lane rules of D1 as they touch these files.

Read at 3d7d3271f. At the stage base read every sentinel again with `rg -F`, anchor by sentinel and never by line number, and report a sentinel that moved or vanished. Plan 1's doctrine stage and the agy plan edit the same files before this stage; a row below says where plan 1 touches the same sentence first.

## Files you own

- `skills/loom-plan-writer/references/v2-contracts.md`
- `skills/loom-plan-writer/references/plan-template.md`
- `skills/loom-plan-writer/references/bookend-stages.md`
- `skills/loom-plan-writer/references/verification-rules.md`

Read only: `skills/loom-plan-writer/SKILL.md` (w1-skill owns it; keep its wording of units, lanes, claims and waive). The pins live in `loom/src/orchestrator/signals/tests_doctrine_v2.rs` and `loom/tests/planning_guidance_contracts.rs` (w6-pins owns them; do not edit) and in `loom/src/orchestrator/signals/tests_doctrine_gate.rs` (nobody in this stage edits it: its pin on the plan template must keep passing as it stands).

## Rules for every edit

- Find each sentinel with `rg -F '<sentinel>' <file>` before the edit, edit by the sentinel, run the `rg -F` again: the old phrase is gone.
- Every example names three ecosystems at least. Regenerated paths: a web bundle (`web/dist/**` by `bun run build` in `web`), a generated API client (`clients/python/**` by an openapi generator command, or a Go package by `go generate ./...`), a lockfile (`Cargo.lock` by `cargo generate-lockfile`, `uv.lock` by `uv lock`, `bun.lock` by `bun install`). Unit checks: `pytest tests/store/test_load.py`, `go test ./store/...`, `bun test store/load.test.ts`, `cargo test --lib store::load`.
- Laconic prose, no invented compounds, every code fence names a language.
- Pinned needles that stay (w6-pins asserts them): in v2-contracts.md the heading "5. What completion enforces in v2", "assertion statement", "loosens", "loom hook reviewer-brief"; in bookend-stages.md the review dimensions list and no "test coverage"; plan-template.md never names the retired agent.

## v2-contracts.md (read at 3d7d3271f)

At d1f0d20c6 plans 1 and 2 have edited this file: read each sentence before replacing it and keep what they added. Each row: the sentinel for `rg -F` and what replaces the sentence that holds it.

| # | Sentinel | Replaces |
| --- | --- | --- |
| V1 | `Loom starts a contract session before the implementation session` | the first sentence of the bullet "The stage description must let the contracts be written first" |
| V2 | `lists the extra files the contract session may write` | the lead of the harness bullet, plus one appended sentence |
| V3 | `1. The contract session writes the contract tests and harness files` | step 1 of the sequence |
| V4 | `3. Loom stores a hash and a copy of every frozen file` | the first sentence of step 3 |
| V5 | `a contract fails, does not build` | a clause of the "Contract check" row |
| V6 | `Integration-verify lists the full test command` | the whole bullet |
| V7 | `Each one costs contract-session work` | one clause |
| V8 | `The full suite runs in integration-verify.` | the Section 6 bullet |
| V9 | `the contract session runs in its own context` | one clause |
| V10 | `no stage owns a ledger on behalf of the others` | a clause of the ratchet paragraph |
| V11 | `### `ratchet_files`` | new sibling section after the ratchet_files section |

V1: replace "Loom starts a contract session before the implementation session, and it writes every contract test from the stage description alone." with:

```text
The daemon starts the contract writer, a companion session, together with the stage session, and the writer writes every contract test from the stage description alone while the units are built.
```

V2: replace "lists the extra files the contract session may write" with "lists the extra files the contract writer may write", change "whether the contract session touched it or not" to "whether the contract writer touched it or not", and append to that bullet:

```text
The stage session never writes a contract file or a path under a harness glob: the commit guard refuses the commit and the sandbox denies the write. Only the writer does.
```

V3: replace step 1 with:

```text
1. The contract writer, a companion session that starts with the stage session in the stage worktree, writes the contract tests and harness files and implements nothing. The stage session starts at the same time and does not wait for the freeze. Every contract must be red at the stage's base, proved in a checkout of the base: it builds against the merged skeleton and fails. A contract that does not build counts as red only in a stage with no standard stage among its dependencies; in a stage that depends on a standard stage a build failure is refused, because the base builds and the contract is written against its real symbols. When a contract does not build at the base, the writer reads the dependency's merged code (the paths its units own and the symbols they create, listed in the stage signal), corrects the contract to those names and freezes again; it never makes a build pass by writing production code. For a plan author this is a rule on the skeleton: every symbol a contract of a stage behind a skeleton names exists in the skeleton, whole or as a stub; a symbol that only the stage itself adds cannot be named by its contracts, and a freeze-refusal dispute does not help there: it can only amend or drop the contract, its harness or a criterion.
```

V4: replace the sentence "Loom stores a hash and a copy of every frozen file, ends the contract session, and starts the implementation session, whose signal lists the frozen contracts. That session never edits a frozen file." with:

```text
Loom stores a hash and a copy of every frozen file and ends the contract writer. The stage session is already running; its signal lists the frozen contracts once they exist, and it never edits a frozen file.
```

Keep the rest of step 3 (from "`loom stage contracts show`") unchanged.

V5: in the "Contract check" row only, change "a contract fails, does not build" to "a contract fails at completion, does not build".

V6: replace the bullet with:

```text
- **The whole-suite command sits in one stage.** In v2, `loom plan verify` fails an integration-verify stage whose `acceptance` has no command an adapter recognises as a whole-suite run (`cargo test`, `cargo test --all-targets`, `uv run pytest`, `go test ./...`, `bun test`). A plan with exactly one standard stage has no integration-verify stage: that stage lists the whole-suite command and carries `code_review.dimensions`, the full-suite warning skips it, and its completion is the confirming run. A filter such as `--lib <module>::`, a positional test name, or `-t` makes a run partial.
```

V7: replace "Each one costs contract-session work" with "Each one costs contract-writer work".

V8: replace the bullet with:

```text
- **The full suite runs once, in integration-verify, or in the one standard stage of a one-stage plan.**
```

V9: replace "the contract session runs in its own context" with "the contract writer runs in its own context".

V10: replace the sentence beginning "A stage that shrinks code a ledger records" with:

```text
A stage that shrinks code a ledger records lowers or removes its own rows in the same commit; each ledger has one owner unit (`owns`), and a unit that does not own it leaves it alone, because the repository's commit hook may refuse a commit with a stale row.
```

Keep the next sentence ("Never write ..., tightening is always allowed ...") as it is.

V11: insert after the ratchet_files section, before "## 5. What completion enforces in v2", this section (shown here in a five-backtick fence; the file gets the content inside it):

`````markdown
### `regenerated`

```yaml
loom:
  version: 2
  regenerated:
    - paths: ["web/dist/**"]
      command: bun run build
      working_dir: web
    - paths: ["clients/python/**"]
      command: openapi-python-client generate --path api/openapi.yaml --output-path clients/python --overwrite
      working_dir: "."
    - paths: ["Cargo.lock"]
      command: cargo generate-lockfile
      working_dir: "."
```

A plan-level list of paths a command writes and a merge may regenerate: a web bundle, a generated API client (`go generate ./...` for a Go package), a lockfile (`Cargo.lock`, `uv.lock` by `uv lock`, `bun.lock` by `bun install`, `go.sum` by `go mod tidy`). Each entry holds `paths` (globs from the repository root), an idempotent `command` that writes only inside `paths`, and a `working_dir` from the repository root. No unit lists a regenerated path in `owns:`; a stage that builds and commits the output lists it in `files:`, and the path still forces no dependency edge between stages. When a merge conflicts only on regenerated paths, the daemon runs the declared commands in a scratch checkout of the merged tree and lands the result; any failure leaves the conflict to the resolver session. The command runs with no network and takes no check slot, so it can run beside a stage's checks: it needs no shared service or port. A stage whose acceptance reads the output builds it in its own worktree first, inside the criterion. The command sees the merged files only: it cannot read git history or objects (`git describe`, a version stamped from a tag), and such a command leaves the conflict to the resolver. A merge with no textual conflict on a declared path runs no command, so an output can merge cleanly and be stale: the plan's integration-verify (in a one-stage plan, its one standard stage) runs each declared command, commits what it changes and lists the check in its acceptance, for example `(cd web && bun run build) && test -z "$(git status --porcelain -- web/dist)"`, `go generate ./... && test -z "$(git status --porcelain -- clients/go)"`, `uv lock --check`. `git status --porcelain` shows a new file as well, which `git diff` does not.
`````

## bookend-stages.md (read at 3d7d3271f)

Plan 1's doctrine stage does not touch this file.

| # | Sentinel | Replaces |
| --- | --- | --- |
| B1 | `## integration-verify (second-to-last)` | the heading, plus a lead paragraph after the blockquote that follows it |
| B2 | `Integration-verify runs AFTER all feature stages:` | the lead of the bullet list |

B1: the heading becomes:

```text
## integration-verify (second-to-last, when the plan has two or more standard stages)
```

Add after the blockquote:

```text
A plan with exactly one standard stage has no integration-verify stage. That stage carries what the bookend carries: the whole-suite command in its `acceptance` (`cargo test`, `uv run pytest`, `go test ./...` or `bun test`), `code_review.dimensions` with the dimensions listed below, and the build and lint lines; its completion is the confirming run. Knowledge-bootstrap and knowledge-distill stay. Write that command in the extended form with `exclusive: true`, so it runs alone and never beside the stage's other checks in one checkout; the stage's workers prove their units with scoped commands through `loom test`, which refuses a whole-suite command in a standard stage, and the suite runs at the gate.
```

B2: replace "Integration-verify runs AFTER all feature stages:" with "In a plan with two or more standard stages, integration-verify runs AFTER all of them:". Keep the dimension list (security, architecture, build/test/sandbox, functional, performance); the file never holds the words "test coverage".

## verification-rules.md (read at 3d7d3271f)

Plan 1's doctrine stage edits, first, the "Per-stage gate coverage" paragraph (it replaces the sentences "Each stage's `acceptance` must include every repo-wide gate", "Copy the repo's FULL canonical gate VERBATIM" and the "Scoped subsets" sentence with its own acceptance rule) and appends words to "Reserve the unfiltered run for the integration-verify stage". Never touch those sentences. Edit only the rows below; use the fallback of a row when its sentinel is gone at the base.

| # | Sentinel | Replaces |
| --- | --- | --- |
| G1 | `Per-stage gate coverage` (`build/bundle budget` is gone at d1f0d20c6) | the parenthesis, plus a new paragraph after the paragraph |
| G2 | `**A criterion is worth the plausible wrong implementations it rejects.**` | a new paragraph before it |
| G3 | `6. **The full suite runs once, in integration-verify.**` | the rule lead |
| G4 | `Reserve the unfiltered run and the repository's unscoped lint, typecheck and build for the integration-verify stage` (prefix only) | the prefix |
| G5 | `appears outside integration-verify` | the warning clause |

G1: when `build/bundle budget` is present, change "(lint, typecheck, the tests covering its files, build/bundle budget)" to "(lint, typecheck, the tests covering its files)". In every case insert directly after the "Per-stage gate coverage" paragraph:

```text
**A regenerated path is built by its declared command, never by every stage.** A bundle, a generated client or a lockfile that a command writes belongs under the plan's `regenerated` key (`v2-contracts.md`, the `regenerated` section) and in no unit's `owns:`. A stage that never reads the output neither rebuilds nor commits it. A stage whose acceptance reads the output (a test that imports `web/dist`, a check against `clients/python`) runs the declared command first, inside the criterion, and lists the output in its `files:` when it commits it. The plan's last verifying stage rebuilds every declared output and checks that nothing changed: `bun run build && bun test web/src/app.test.ts`, `go generate ./... && go test ./clients/go/...`, `uv lock --check && uv run pytest tests/api/`.
```

G2: insert before the sentinel paragraph:

```text
**A unit's check is scoped to the unit.** Each `check` entry of a unit proves the files that unit owns and runs from the stage's `working_dir` through `loom test` (`loom test [--timeout-secs <n>] -- <command>`). A unit's check never holds the whole suite, a repository lint or a build: those belong to the stage's `acceptance`. Examples: `pytest tests/store/test_load.py`, `go test ./store/...`, `bun test store/load.test.ts`, `cargo test --lib store::load`.
```

G3: replace "6. **The full suite runs once, in integration-verify.**" with "6. **The full suite runs once: in integration-verify, or in the one standard stage of a one-stage plan.**".

G4: replace the prefix with "Reserve the unfiltered run and the repository's unscoped lint, typecheck and build for the integration-verify stage (or, in a one-stage plan, for its one standard stage)"; the words after it stay.

G5: replace "appears outside integration-verify" with "appears outside integration-verify and outside the one standard stage of a one-stage plan".

## plan-template.md (read at 3d7d3271f)

| # | Sentinel | Effect |
| --- | --- | --- |
| T1 | `single-implementation-stage example` | kept; one sentence added |
| T2 | `stage-a --> integration-verify` | gone |
| T3 | `### Integration Verification` | gone; the stage section is renamed |
| T4 | `contract session writes them` | reworded |
| T5 | `Contract session: write the` | reworded |
| T6 | `- id: integration-verify` | stage removed |
| T7 | `required on integration-verify` | gone |
| T8 | `dependencies: ["integration-verify"]` | `dependencies: ["stage-a"]` |
| T9 | `files: ["src/feature_a/**",` | stage-a gains `units` and `code_review` |

Plan 1's doctrine stage does not touch this file. Replace the whole content of `plan-template.md` with the text inside the five-backtick fence below, word for word. The block keeps `Implements:` as its second non-empty line.

`````markdown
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
        Implement feature A. [Exact paths, signatures, patterns to follow,
        wiring, error handling — see Section 4. Workers are the units below,
        one brief file each.]
        [Name the public surface the contracts call, e.g.
        feature_a::create(name: &str) -> Result<Record, CreateError>: the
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
          owns: ["src/feature_a/mod.rs"]
          creates: ["feature_a.create"]
          brief: doc/plans/briefs/<slug>/w1-core.md
          lane: haiku
          facts: { settled: true, mechanical: false, risk: none }
          check: ["cargo test --lib feature_a::"]     # scoped to this unit; the project's own form: pytest tests/feature_a, go test ./feature_a/..., bun test src/feature_a
        - id: w2-tests
          owns: ["tests/feature_a_extra.rs"]
          brief: doc/plans/briefs/<slug>/w2-tests.md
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
      code_review:
        dimensions: ["security", "architecture", "build/test/sandbox", "functional", "performance"]
      files: ["src/feature_a/**", "tests/feature_a_contracts.rs", "tests/feature_a_extra.rs"]
      working_dir: "."
      artifacts: ["src/feature_a/mod.rs"]
      contracts:                   # risk area: untrusted input
        - id: rejects-empty-name
          file: tests/feature_a_contracts.rs
          test: rejects_empty_name
          scenario: "calls feature_a::create with an empty name"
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
`````

Brief paths the template names: `doc/plans/briefs/<slug>/w1-core.md` and `doc/plans/briefs/<slug>/w2-tests.md`. The pin test (w6-pins) copies the block to `doc/plans/PLAN-feature-a.md` in a scratch repository and writes an empty-text file at each of these two paths before it runs `loom plan verify`. Name both paths in your report.

## Tests

None in these files: w6-pins owns every pin. The wrong implementation the template rejects: one that keeps an integration-verify stage or a worker table, or one the worktree's `loom plan verify` refuses.

## Checks to run

- Each retired sentinel is gone from its file: `rg -F '<sentinel>' skills/loom-plan-writer/references/<file>` prints nothing, for every sentinel of the tables above.
- Template through verify: in a scratch git repository under `$TMPDIR` (never inside the repository), copy the markdown block of `plan-template.md` to `doc/plans/PLAN-feature-a.md`, create the two empty brief files and commit; run `cargo run --quiet --manifest-path <worktree>/loom/Cargo.toml -- plan verify --strict doc/plans/PLAN-feature-a.md` from that repository. It exits 0 and its `Plan shape` block prints `Depth: 1` (acceptance 9 of the program index: a one-stage plan passes `--strict` with depth 1). If verify refuses something, fix the template, never the checker; if it demands a different briefs bundle name, rename `feature-a` in the template and report the new paths.

## Traps

- plan-template.md is pinned: the second non-empty line of the block starts with `Implements:` (`loom/tests/planning_guidance_contracts.rs`), and the file never names the retired agent (`tests_doctrine_gate.rs`).
- A unit's `owns` sits inside the stage's `files:`; the contract file `tests/feature_a_contracts.rs` is in `files:` and in no unit's `owns`.
- `loom test` exists at d1f0d20c6; state it as fact (G2).
- Write no path of another plan's brief or settled-decisions file in these four files.

## Report back

Files changed; sentinels that moved or vanished; the two brief paths; whether verify accepted the template unchanged; sentences on other surfaces your edits made false (for example SKILL.md text that says the full suite runs only in integration-verify): report them, w1-skill owns that file.
