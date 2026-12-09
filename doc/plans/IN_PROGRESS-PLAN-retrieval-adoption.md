# Plan: Make Agents Use the Source Graph and Knowledge Retrieval

Implements: none

## Overview

Agents working in loom projects locate code with `rg`, `grep`, `fd` and whole-file reads, and
almost never ask `loom map` or `loom knowledge context`. This plan makes the two lookups fast
enough to compete with `rg`, has the hooks hand over graph answers at the moment an agent
searches, tells every subagent (the built-in `Explore` included) what the lookups are for, fixes
the retrieval defects that make an agent who tries once go back to `rg`, and adds a report that
measures adoption.

## Evidence

A study of the Claude Code transcripts of this repository and its stage worktrees (2,493
transcripts, 116,000 tool calls, 2026-11-09 to 2026-12-09):

- `loom map` plus `loom knowledge context` are 1.0 of every 100 exploration calls. 85% of agents
  never call either. The rate is flat across the whole window: no guidance edit caused it.
- Stage subagents are lowest (0.2 per 100, 96% never). Subagents whose prompt names the commands
  use them three to six times as often as those whose prompt does not.
- Hooks pushed agents to `rg`, `fd` and Read about 2,600 times; 18 hook events on a search
  mentioned a loom command. No hook fires on `rg`, Grep or Glob.
- A warning that names `loom map --outline` fired 680 times and was followed 7 times.
- Median wall time: `rg` 0.4 s, `loom knowledge context` 2.5 s, `loom map` 6 to 9 s. In a stage
  session `.loom` is write-denied, so every `loom map` call rebuilds layers in memory.
- `loom-code-reviewer` (a quarter of all subagents) has no Bash tool and receives a
  `loom knowledge context` footer it cannot run.
- About 30% of raw search calls are replaceable (definition lookups, whole-file skims, "how does
  X work"). Literal-text searches, files a brief names and ranged reads are not.

## Goals

- `loom map --outline` and `--find-all` answer from a persisted graph without rebuilding or
  writing anything, in a stage session as well as outside one.
- A search for one identifier the graph defines gets the definition sites in the hook output.
- Every typed subagent prompt names the lookups and what each is for.
- A dirty working tree no longer demotes every source hit in retrieval.
- `loom usage` reports lookups per 100 exploration calls by agent kind. Target after install:
  10 to 15 per 100.
- Non-goals: nothing blocks or delays `rg`; no change to which paths a stage session may write;
  no new relay kind; no change to `loom map --impact` or the other map views.

## Decisions

- **Read, never rebuild, on the quick path.** `--outline` and `--find-all` need per-file nodes
  only. They read the slim index (`loom/src/context/view/slim.rs`) and patch files that changed
  since it was built, in memory. Persisting session layers under `LOOM_SCRATCH_DIR` was rejected:
  that directory is on a RAM-backed filesystem and a session would hold about 490 MB there.
  Widening the `.loom` write deny was rejected
  (`doc/loom/knowledge/mistakes/knowledge-cli-invariants.md`, "Do not treat the warning as a
  reason to widen the sandbox").
- **Hooks deliver the answer; they do not name a command.** The `graph-answer` guard is advisory,
  fires once per symbol per agent, and stays silent unless the pattern is one identifier with 1
  to 8 exact definitions. Its lookup is bounded at 1 s.
- **Mistakes entries keep their rank.** Plan prose is demoted (`plan_prose_prior`); curated
  `mistakes` chunks are prevention knowledge the stage briefs exist to deliver.
- **No generated-file heuristic.** `web/dist/**` is already excluded through
  `linguist-generated` (`.gitattributes:1`,
  `loom/src/context/refresh/source_graph/enumerate.rs:78-92`); a built bundle no longer ranks in
  this repository and the earlier hits could not be reproduced. Knowledge-distill records that a
  project without that attribute still indexes its build output.
- **Reviewer brief carries outlines, not impact.** Outline ranges let a reviewer read ranges with
  the tools it has; an impact summary per changed symbol does not fit the brief's 16 KiB cap.
- **Size ceilings become budgets.** `CLAUDE_MD_TEMPLATE_MAX_BYTES` 20,301 to 21,000 and
  `ORCHESTRATION_SKILL_MAX_BYTES` 25,269 to 25,600 (the files are 20,289 and 25,266 bytes). The
  stable-prefix ceilings do not move.
- **The preamble keeps its opening clause.** "CLAUDE.md is already in your context" is false for
  `Explore`; the clause is the guard's dedupe key and a frozen prefix
  (`delegation_doctrine_contract_tests.rs:51`). The lookup block that follows is self-contained,
  so `Explore` needs nothing else.
- **All work goes to Claude workers.** `loom usage --quota` on 2026-12-09 reports Codex at 82% of
  its 7-day quota with the routing line "Give straightforward, well-specified pieces to the
  matching Claude tier".
- **No knowledge-bootstrap stage.** `doc/loom/knowledge/` maps this codebase and the seams were
  traced while planning.

## Execution Diagram

```mermaid
graph LR
    graph-answers & retrieval-guidance --> integration-verify
    integration-verify --> knowledge-distill
```

## Stages

### 1. graph-answers

The Rust engine: the quick read path, the `graph-answer` guard, retrieval ranking, and the usage
report.

Stage Necessity Test: Q2 forces the split from `retrieval-guidance`. Both stages have four or
three workers of their own and together would pass the 500,000-token budget with their review
rounds (Q4). Neither needs the other merged first: the guard calls the quick path inside this
stage, and the guidance stage calls only code that exists at HEAD.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| a1-quick-reads | quick read path, map wiring, quiet denied writes | opus (loom-senior-software-engineer) | loom/src/map/quick.rs, loom/src/map/quick/tests.rs, loom/src/map/mod.rs, loom/src/commands/map.rs, loom/src/map/views/matching.rs, loom/src/context/view/slim.rs, loom/src/context/graph_store/fallback.rs, loom/src/context/refresh/structural_snapshot.rs, loom/src/context/refresh/source_graph.rs, loom/src/orchestrator/merge_lifecycle.rs | writes the pinned `definitions` interface first | doc/plans/briefs/retrieval-adoption/graph-answers/a1-quick-reads.md |
| a2-search-answer-guard | `graph-answer` guard, registration, prefer-modern-tools text | opus (loom-senior-software-engineer) | loom/src/hooks/guard/tools/graph_answer/mod.rs, loom/src/hooks/guard/tools/graph_answer/pattern.rs, loom/src/hooks/guard/tools/graph_answer/tests.rs, loom/src/hooks/guard/tools/mod.rs, loom/src/hooks/guard/registry.rs, loom/src/hooks/guard/entry.rs, loom/src/hooks/guard/context.rs, loom/src/hooks/guard/tools/modern_tools/warnings.rs, loom/src/fs/permissions/hooks/config.rs, loom/src/fs/permissions/tests/hooks_tests.rs | compiles against a1's pinned interface | doc/plans/briefs/retrieval-adoption/graph-answers/a2-search-answer-guard.md |
| a3-ranking | per-file staleness, plan-prose prior, lexical-only notice | sonnet | loom/src/context/retrieve/graph.rs, loom/src/context/pack.rs, loom/src/context/pack/source_item.rs, loom/src/context/rank.rs, loom/src/context/rank/tests_prior.rs, loom/src/context/config.rs, loom/src/context/config/values.rs, loom/src/context/config_tests.rs, loom/src/commands/knowledge/context.rs, loom/src/commands/knowledge/tests_context.rs, loom/src/context/tests/retrieve_source.rs | none | doc/plans/briefs/retrieval-adoption/graph-answers/a3-ranking.md |
| a4-usage-retrieval | `loom usage` retrieval section | sonnet | loom/src/commands/usage/sections/retrieval.rs, loom/src/commands/usage/sections/retrieval_tests.rs, loom/src/commands/usage/sections/mod.rs, README.md | none | doc/plans/briefs/retrieval-adoption/graph-answers/a4-usage-retrieval.md |

All four start together. a2 pins a1's `definitions` signature; the orchestrator tells a2 when a1
has finished so it can compile. a1 is the longest worker, estimated at 40 minutes; no chain of
three sequential workers exists.

Risk-checklist walk:

- Untrusted input (a shell command and a search pattern from the model):
  `graph-answer-silent-for-non-identifier`.
- Process I/O volume and scale (a 68 MB index read inside a hook): the guard's 1 s bound and
  timeout path are a2 unit tests with an injected slow lookup; no contract, because a contract
  cannot hold a wall-clock bound in the confined runner.
- Configuration propagation: `plan_prose_prior` is tested at a non-default value (a3 unit test).
- Lifecycle (second call, repeated search): `quick-find-all-leaves-readonly-cache-alone`,
  `graph-answer-once-per-symbol`.
- Reachability: `graph-answer-reaches-grep-tool` drives `loom hook run`; the quick path is driven
  through the `loom map` binary; `reachable` checks cover both.
- External data (Claude transcript format): `usage-retrieval-classifies-by-program`; the worker
  builds fixtures in the shape the existing usage tests use.
- Check-then-use and rule scope (the staleness rule applied per file):
  `stale-caveat-only-on-changed-files`.
- Filesystem paths and symlinks: no new write path; reads go through existing store readers.

### 2. retrieval-guidance

The text and shell surfaces: the subagent preamble, the sibling-read warning, the reviewer brief,
the template, the agent files and the size budgets.

Stage Necessity Test: Q2 and Q4, as above.

| Worker | Role | Tier | Files owned | Shared context | Brief path |
| --- | --- | --- | --- | --- | --- |
| b1-preamble-and-read-gate | preamble text, guard dedupe line, sibling-read warning | sonnet | loom-hooks/_subagent-preamble.txt, loom-hooks/spawn-guard.sh, loom-hooks/_read_ledger.sh, loom-hooks/_read_discipline.sh, loom/src/hooks/guard/discipline/read_discipline/mod.rs, loom/src/hooks/guard/discipline/read_discipline/tests.rs, loom/tests/integration/hooks_spawn_guard.rs, loom/tests/integration/hooks_spawn_guard_cases.rs, loom/tests/integration/hooks_spawn_guard_gate.rs, loom/tests/integration/hooks_read_guard_repeat.rs, loom-hooks/tests/read-guard-sibling-receipts.sh, loom-hooks/tests/read-guard-sibling-outline.sh, loom-hooks/tests/run-all.sh | preamble line 1 is pinned in b1 and b3 briefs | doc/plans/briefs/retrieval-adoption/retrieval-guidance/b1-preamble-and-read-gate.md |
| b2-reviewer-brief | reviewer brief footer and changed-file outlines | sonnet | loom/src/commands/hook/worker_brief.rs, loom/src/commands/hook/tests_worker_brief.rs, loom/src/commands/hook/reviewer_brief.rs, loom/src/commands/hook/reviewer_brief_plan.rs, loom/src/commands/hook/reviewer_brief_changes.rs, loom/src/commands/hook/reviewer_brief_tests.rs, loom/src/commands/hook/reviewer_brief_budget_tests.rs, loom/src/orchestrator/signals/format/brief.rs, loom/src/orchestrator/signals/format/brief_tests_footer.rs, agents/loom-code-reviewer.md | none | doc/plans/briefs/retrieval-adoption/retrieval-guidance/b2-reviewer-brief.md |
| b3-guidance-text | template, signal copy, agent files, skill fence, budgets | sonnet | CLAUDE.md.template, loom/src/orchestrator/signals/cache/blocks.rs, loom/src/orchestrator/signals/tests_size.rs, loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs, skills/loom-orchestration/SKILL.md, agents/loom-software-developer.md, agents/loom-software-engineer.md, agents/loom-senior-software-engineer.md | preamble line 1 is pinned in b1 and b3 briefs | doc/plans/briefs/retrieval-adoption/retrieval-guidance/b3-guidance-text.md |

All three start together and none waits on another.

Risk-checklist walk:

- Reachability: `typed-spawn-prompt-names-lookups` and `explore-spawn-prompt-names-lookups` drive
  `spawn-guard.sh` itself; `reviewer-brief-lists-changed-files` drives the reviewer brief for a
  standard stage.
- Check-then-use and rule scope (a footer rule written for agents with a shell, applied to one
  without): `reviewer-worker-brief-has-no-pull-footer`.
- Lifecycle (two agents on one file): `sibling-read-warning-inlines-outline`.
- The behaviour the stage exists to add: `template-says-what-each-lookup-stands-in-for`,
  `rule-8-routes-definition-searches-to-the-graph`.
- Untrusted input, filesystem paths, process volume, configuration, external data: no new parser,
  write path, setting or external format.

### 3. Integration Verification

Full suite, lint, rustdoc and format with zero tolerance; the hook shell suite; parallel
reviewers; every finding fixed or disputed.

### 4. Knowledge Distillation

Curates the stage memories and rewrites the knowledge sections this plan makes stale.

## Before `loom run`

Commit this plan and `doc/plans/briefs/retrieval-adoption/` on the base branch.

## After the plan completes

The template, agents, skills and hooks are embedded in the binary and installed copies change
only on reinstall. Reinstall loom, then read the adoption figure with
`loom usage --since 7d --json` (section `retrieval`, field `lookups_per_100`) after a week of
sessions.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  auto_merge: null
  sandbox:
    enabled: true
    auto_allow: true
    allow_unsandboxed_escape: false
    excluded_commands: []
    filesystem:
      deny_read:
      - ~/.ssh/**
      - ~/.aws/**
      - ~/.config/gcloud/**
      - ~/.gnupg/**
      deny_write:
      - ../../**
      allow_write: []
    network:
      allowed_domains:
      - crates.io
      - index.crates.io
      - static.crates.io
      - registry.npmjs.org
      additional_domains: []
      allow_local_binding: false
      allow_unix_sockets: []
      allow_all_unix_sockets: false
    linux:
      enable_weaker_nested: false
    command_confinement: confined
  ratchet_files:
  - loom/maintainability-baseline.txt
  - doc/loom/knowledge/check-baseline.txt
  provision:
  - working_dir: web
    command: >-
      test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile
      --ignore-scripts --backend=copyfile --config=/dev/null
  stages:
  - id: graph-answers
    name: Fast graph reads and answers at the search
    description: |
      Build the quick read path for loom map, the graph-answer guard, three retrieval fixes and
      the loom usage retrieval section. Read the plan's Overview, Decisions and stage 1 section
      (doc/plans/, by line range) before starting.
      Use parallel subagents and skills to maximize performance.

      PUBLIC SURFACE (the contract session writes against these):
      - CLI: loom map --find-all <symbol> and loom map --outline <file>. When a persisted graph
        for the checkout is readable they answer from it, patch files changed since it was
        built in memory, write no file under .loom, and print nothing on stderr. Stdout keeps
        today's format (find-all: a header line "<name> - <n> matches" then one line per match
        with path:line, kind, name; outline: rows "L<start>-L<end>  <kind>  <name>").
      - crate::map::quick::definitions(project_root: &Path, name: &str, limit: usize)
        -> Option<Vec<Definition>> with Definition { path: String, line: u32, kind: String,
        signature: Option<String> } (crate-internal, loom/src/map/quick.rs). None when no
        persisted graph is readable.
      - Hook: loom hook run graph-answer, reading a PreToolUse payload on stdin, registered
        for the Bash and Grep tools. For a Bash command invoking rg or grep, or a Grep tool
        call, whose pattern is one identifier (optionally preceded by a definition keyword such
        as fn, class, def, function) that the graph defines 1 to 8 times, it prints one JSON
        line {"hookSpecificOutput":{"hookEventName":"PreToolUse","additionalContext":
        "LOOM_HOOK_WARN: Source graph: <name> is defined at <path>:<line> (<kind>)..."}} and
        exits 0. In every other case it prints nothing and exits 0. It answers once per
        identifier per agent of a session (payload fields session_id and agent_id).
      - Retrieval: a source item's "snapshot stale" caveat and score demotion apply only to
        items whose file changed since the graph layer was built, when the layer's revision is
        HEAD. crate::context::retrieve entry point: retrieve_for_stage.
      - CLI: loom knowledge context prints the line "No strong match: these are word matches
        only. Name a symbol or path in the query, or use loom map --find-all <symbol>." when
        the top item has low confidence.
      - CLI: loom usage --json --claude-root <dir> --all prints a top-level "retrieval" object
        with "groups" (each: scope, in_stage, agent_type, agents, agents_without_lookup,
        loom_map, knowledge_context, raw_search, file_read, lookups_per_100) and "total" (the
        same counters).
      Contract fixtures: black-box contracts run the built binary (env!("CARGO_BIN_EXE_loom"),
      as loom/tests/hook_run_contracts.rs does) in a TempDir git repository with two or three
      small source files in different languages, building the graph once with a writable
      cache before any read-only step. A read-only cache is a chmod 0555 on the cache
      directory with a probe that skips when the mode is not enforced, as
      loom/src/context/graph_store/fallback_tests.rs does. Transcript fixtures follow
      loom/src/commands/usage/sidecar_attribution_tests.rs. Contract files hold only contract
      tests.

      WORKERS: the table in the plan's stage 1 section is authoritative. Spawn all four in one
      message BY AGENT TYPE: a1-quick-reads and a2-search-answer-guard as
      loom-senior-software-engineer, a3-ranking and a4-usage-retrieval as
      loom-software-engineer, each with "Your brief: <path>. Read it in full before anything
      else." Briefs: doc/plans/briefs/retrieval-adoption/graph-answers/a1-quick-reads.md,
      a2-search-answer-guard.md, a3-ranking.md, a4-usage-retrieval.md (same directory). Tell a2
      when a1 has finished so it can compile against map::quick. Territories are disjoint;
      workers never spawn subagents. The frozen contract files are read-only for every worker.

      INVARIANTS: the quick path never writes under .loom and never calls ensure_snapshot;
      graph-answer never blocks, denies or rewrites a tool call and returns within its 1 s
      lookup bound; a pattern that is not a single identifier yields no output; retrieval with
      a revision mismatch or a missing overlay keeps whole-layer staleness.

      INTEGRITY: expected events. TI-edit on loom/src/fs/permissions/tests/hooks_tests.rs (the
      registration list and the total grow by the two graph-answer rows; the built-in guard
      count grows by one). TI-edit on loom/src/context/tests/retrieve_source.rs (the stale
      detail string gains the changed-file count; it still asserts the full string). Paste
      this line into every reviewer prompt.

      GATE: run loom check graph-answers once beside the final review round; fix failures and
      re-check with --criterion <n>.

      MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
      too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
    summary: >-
      Makes loom map answer definition and outline questions without rebuilding the
      graph, has a hook hand over definition sites when an agent searches for a symbol,
      stops a dirty tree from demoting every code hit, and adds an adoption report to
      loom usage.
    dependencies: []
    parallel_group: null
    acceptance:
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - command: "cargo test --manifest-path loom/Cargo.toml --lib map::"
      timeout_secs: 1800
    - command: "cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::tools::"
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::permissions::"
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib context::graph_store::"
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib context::tests::pack
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib context::tests::retrieve
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib context::rank::"
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::knowledge::"
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::usage::"
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test hook_run_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    setup: []
    files:
    - loom/src/map/quick.rs
    - loom/src/map/quick/**
    - loom/src/map/mod.rs
    - loom/src/commands/map.rs
    - loom/src/map/views/matching.rs
    - loom/src/context/view/slim.rs
    - loom/src/context/graph_store/fallback.rs
    - loom/src/context/refresh/structural_snapshot.rs
    - loom/src/context/refresh/source_graph.rs
    - loom/src/orchestrator/merge_lifecycle.rs
    - loom/src/hooks/guard/tools/graph_answer/**
    - loom/src/hooks/guard/tools/mod.rs
    - loom/src/hooks/guard/registry.rs
    - loom/src/hooks/guard/entry.rs
    - loom/src/hooks/guard/context.rs
    - loom/src/hooks/guard/tools/modern_tools/warnings.rs
    - loom/src/fs/permissions/hooks/config.rs
    - loom/src/fs/permissions/tests/hooks_tests.rs
    - loom/src/context/retrieve/graph.rs
    - loom/src/context/pack.rs
    - loom/src/context/pack/source_item.rs
    - loom/src/context/rank.rs
    - loom/src/context/rank/tests_prior.rs
    - loom/src/context/config.rs
    - loom/src/context/config/values.rs
    - loom/src/context/config_tests.rs
    - loom/src/context/tests/retrieve_source.rs
    - loom/src/context/changed_file_caveat_contract_tests.rs
    - loom/src/context/mod.rs
    - loom/src/commands/knowledge/context.rs
    - loom/src/commands/knowledge/tests_context.rs
    - loom/src/commands/knowledge/context_notice_contract_tests.rs
    - loom/src/commands/knowledge/mod.rs
    - loom/src/commands/usage/sections/retrieval.rs
    - loom/src/commands/usage/sections/retrieval_tests.rs
    - loom/src/commands/usage/sections/mod.rs
    - loom/tests/map_quick_contracts.rs
    - loom/tests/graph_answer_contracts.rs
    - loom/tests/usage_retrieval_contracts.rs
    - README.md
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/map/quick.rs
    - loom/src/hooks/guard/tools/graph_answer/mod.rs
    - loom/src/commands/usage/sections/retrieval.rs
    wiring:
    - source: loom/src/fs/permissions/hooks/config.rs
      pattern: hook run graph-answer
      description: the graph-answer guard is registered as a PreToolUse hook
      literal: true
    before_stage:
    - command: rg -qF 'hook run graph-answer' loom/src/fs/permissions/hooks/config.rs
      exit_code: 1
      description: no graph-answer hook is registered before the stage
    after_stage:
    - command: rg -qF 'hook run graph-answer' loom/src/fs/permissions/hooks/config.rs
      exit_code: 0
      description: the graph-answer hook is registered after the stage
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
    contracts:
    - id: quick-find-all-leaves-readonly-cache-alone
      file: loom/tests/map_quick_contracts.rs
      scenario: >-
        a TempDir git repository whose graph was built once with a writable cache, then
        the cache directory made read-only, then loom map --find-all for a function
        defined in a committed file; checks exit 0, the definition's path and line on stdout,
        and an empty stderr
      rejects: >-
        a find-all that rebuilds the overlay in memory on every call and reports
        'updated local overlay' or a cache-not-writable warning on stderr
    - id: quick-outline-shows-uncommitted-function
      file: loom/tests/map_quick_contracts.rs
      scenario: >-
        the same repository with a read-only cache, then a new function appended to a
        tracked source file without committing, then loom map --outline on that file;
        checks the new function's row with its line range is on stdout
      rejects: >-
        an outline served from the persisted graph alone, which omits a function added
        since the graph was built
    - id: graph-answer-names-definition-site
      file: loom/tests/graph_answer_contracts.rs
      scenario: >-
        a TempDir git repository with a built graph that defines compute_total once,
        then loom hook run graph-answer with a Bash PreToolUse payload whose command is rg
        -n 'fn compute_total' src/; checks exit 0 and that additionalContext names the
        defining path and line
      rejects: >-
        a guard that only tells the agent to run loom map --find-all instead of giving
        the definition site
    - id: graph-answer-silent-for-non-identifier
      file: loom/tests/graph_answer_contracts.rs
      scenario: >-
        the same repository, then loom hook run graph-answer with Bash payloads whose
        rg patterns are 'compute_total.*failed', 'loom map' and '^use '; checks exit 0 and
        empty stdout for each
      rejects: >-
        a guard that takes the first word-like token of any pattern as a symbol and
        answers on regex and literal-text searches
    - id: graph-answer-once-per-symbol
      file: loom/tests/graph_answer_contracts.rs
      scenario: >-
        the same repository, then the identical Bash payload for compute_total sent
        twice with one session_id and agent_id; checks the first call prints the answer and
        the second prints nothing
      rejects: >-
        a guard that repeats the same answer on every search for a symbol the agent
        already has
    - id: graph-answer-reaches-grep-tool
      file: loom/tests/graph_answer_contracts.rs
      scenario: >-
        the same repository, then loom hook run graph-answer with a PreToolUse payload
        for the Grep tool whose tool_input.pattern is compute_total; checks exit 0 and
        that additionalContext names the defining path and line
      rejects: >-
        a guard that returns early for every tool except Bash, so searches through the
        Grep tool never get an answer
    - id: stale-caveat-only-on-changed-files
      file: loom/src/context/changed_file_caveat_contract_tests.rs
      scenario: >-
        a store whose source layer was built at HEAD with two indexed files, then one
        of the two modified in the working tree, then retrieve_for_stage for a query
        matching a symbol in each file; checks the item from the unmodified file carries no
        caveat and the item from the modified file carries the snapshot-stale caveat
      rejects: >-
        a retrieval that marks every source item stale and demotes its score whenever
        any file in the working tree changed
    - id: low-confidence-result-prints-notice
      file: loom/src/commands/knowledge/context_notice_contract_tests.rs
      scenario: >-
        the human rendering of a context pack whose first item has low confidence, and
        of one whose first item has high confidence; checks the first rendering contains
        the line starting 'No strong match:' and the second does not
      rejects: >-
        a rendering that prints a word-match result exactly like an exact symbol or
        path match
    - id: usage-retrieval-classifies-by-program
      file: loom/tests/usage_retrieval_contracts.rs
      scenario: >-
        a claude root in a TempDir with one main transcript whose assistant turns hold
        four Bash calls (loom map --find-all Stage, loom knowledge context --query x
        --budget-tokens 800, rg -n 'loom map' src/, loom memory note y), one Grep call and
        one Read call, then loom usage --json --claude-root <dir> --all; checks
        retrieval.total has loom_map 1, knowledge_context 1, raw_search 2, file_read 1 and
        lookups_per_100 40.0
      rejects: >-
        a classifier that substring-matches the command text and counts rg -n 'loom
        map' src/ as a loom map call, or counts loom memory as a lookup
    reachable:
    - symbol: definitions
      from: check
      description: >-
        the quick definition lookup is called by the graph-answer guard
        (hooks/guard/tools/graph_answer/mod.rs check); the CLI path above it (loom hook run
        graph-answer) is exercised by this stage wiring_tests
  - id: retrieval-guidance
    name: Tell every agent what the lookups are for
    description: |
      Change the guidance surfaces: the subagent preamble and its dedupe line, the sibling-read
      warning, the reviewer brief, CLAUDE.md.template with its signal copy, three agent files,
      the coordinator preamble fence and two size budgets. Read the plan's Overview, Decisions
      and stage 2 section (doc/plans/, by line range) before starting.
      Use parallel subagents and skills to maximize performance.

      PUBLIC SURFACE (the contract session writes against these):
      - loom-hooks/spawn-guard.sh, a PreToolUse hook reading a Task/Agent payload on stdin. For
        a typed spawn (tool_input.subagent_type such as loom-software-engineer or Explore) it
        prints hookSpecificOutput.updatedInput.prompt, which begins with the contents of
        loom-hooks/_subagent-preamble.txt. After this stage that file contains the literals
        "loom map --find-all <symbol>", "loom map --outline <file>",
        "loom map --impact <symbol|path>" and "loom knowledge context --query". Existing
        harness: loom/tests/integration/hooks_spawn_guard.rs (how the guard is run against a
        payload) and loom/tests/spawn_guard_model_contracts.rs (a contract file that embeds the
        guard).
      - loom-hooks/read-guard.sh, a PreToolUse hook for the Read tool. When an agent reads
        whole a file of more than 200 lines that a sibling agent of the same session already
        requested whole and that is unchanged, and the outline command
        ("${LOOM_BIN:-loom}" map --outline <path>) prints rows of the form
        "  L<start>-L<end>  <kind>  <name>", the warning contains "Outline:" followed by those
        rows and does not tell the agent to run loom map --outline. Existing harness:
        loom/tests/integration/hooks_read_guard_repeat.rs.
      - loom hook worker-brief (loom/src/commands/hook/worker_brief.rs): for a spawn whose
        subagent_type is loom-code-reviewer the rendered Knowledge Brief has no
        "Pull more with:" paragraph; for every other type it keeps it. Existing tests:
        loom/src/commands/hook/tests_worker_brief.rs.
      - loom hook reviewer-brief (loom/src/commands/hook/reviewer_brief.rs,
        emit_reviewer_brief): for a standard stage the brief has a "## Changed files" section
        listing each file the stage worktree changed against its merge base, by
        repository-relative path. Existing tests: loom/src/commands/hook/reviewer_brief_tests.rs.
      - crate::assets CLAUDE_MD_TEMPLATE (the embedded CLAUDE.md.template): its KNOWLEDGE-FIRST
        section contains the sentence "`--outline` stands in for reading a file to learn what
        it holds, `--find-all` for a repository-wide search for a definition, `--impact` for a
        search for callers." and its Rule 8 table contains a row whose second cell is
        "`loom map --find-all`, `loom map --impact`". Existing contract tests over the template
        sit in loom/src/orchestrator/signals/ (for example
        delegation_doctrine_contract_tests.rs).
      Contract files hold only contract tests; a contract that needs a stand-in for the loom
      binary writes it into a TempDir inside the test.

      WORKERS: the table in the plan's stage 2 section is authoritative. Spawn all three in
      one message BY AGENT TYPE as loom-software-engineer, each with "Your brief: <path>. Read
      it in full before anything else." Briefs:
      doc/plans/briefs/retrieval-adoption/retrieval-guidance/b1-preamble-and-read-gate.md,
      b2-reviewer-brief.md, b3-guidance-text.md (same directory). Territories are disjoint;
      workers never spawn subagents. The first line of the preamble is spelled identically in
      b1's and b3's briefs: after both return, confirm with rg -cF that
      loom-hooks/_subagent-preamble.txt, loom-hooks/spawn-guard.sh,
      loom/tests/integration/hooks_spawn_guard.rs and skills/loom-orchestration/SKILL.md each
      hold that exact line. The frozen contract files are read-only for every worker.

      INVARIANTS: a prompt that already starts with the preamble's first line gets no second
      preamble; every line of the preamble below the new lookup block is byte-identical to
      HEAD; KNOWLEDGE_CONSUMPTION_CONTRACT equals the template's KNOWLEDGE-FIRST section;
      BLOCK_B stays byte-equal to its copy in the orchestration skill; the stable-prefix
      ceilings (8,192 and 10,350 bytes) do not change.

      INTEGRITY: expected events. TI-edit on loom/tests/integration/hooks_read_guard_repeat.rs
      and loom/src/hooks/guard/discipline/read_discipline/tests.rs (the sibling-read warning's
      expected text changes to the inlined-outline form; each still asserts the warning text).
      TI-edit on loom/src/orchestrator/signals/tests_size.rs (two assertion messages reworded
      from "trim instead of raising" to the budget rule; the comparisons are unchanged). Paste
      this line into every reviewer prompt.

      GATE: run loom check retrieval-guidance once beside the final review round; fix failures
      and re-check with --criterion <n>.

      MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents
      too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
    summary: >-
      Rewrites the subagent preamble so every typed subagent, Explore included, is
      told to ask the source graph and the knowledge retriever first, gives reviewers
      outlines of the changed files instead of a command they cannot run, and restores the
      template text that says what each lookup stands in for.
    dependencies: []
    parallel_group: null
    acceptance:
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - command: "cargo test --manifest-path loom/Cargo.toml --lib orchestrator::signals::"
      timeout_secs: 1800
    - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::hook::"
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib hooks::guard::discipline::"
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::guidance::"
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib assets::"
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test integration hooks_spawn_guard
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --test integration hooks_read_guard
      timeout_secs: 1800
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    - bash loom-hooks/tests/read-guard-sibling-outline.sh
    - bash loom-hooks/tests/read-guard-sibling-receipts.sh
    setup: []
    files:
    - loom-hooks/_subagent-preamble.txt
    - loom-hooks/spawn-guard.sh
    - loom-hooks/_read_ledger.sh
    - loom-hooks/_read_discipline.sh
    - loom-hooks/tests/**
    - loom/src/hooks/guard/discipline/read_discipline/**
    - loom/tests/integration/hooks_spawn_guard.rs
    - loom/tests/integration/hooks_spawn_guard_cases.rs
    - loom/tests/integration/hooks_spawn_guard_gate.rs
    - loom/tests/integration/hooks_read_guard_repeat.rs
    - loom/tests/spawn_retrieval_contracts.rs
    - loom/tests/read_gate_outline_contracts.rs
    - loom/src/commands/hook/worker_brief.rs
    - loom/src/commands/hook/tests_worker_brief.rs
    - loom/src/commands/hook/reviewer_brief.rs
    - loom/src/commands/hook/reviewer_brief_plan.rs
    - loom/src/commands/hook/reviewer_brief_changes.rs
    - loom/src/commands/hook/reviewer_brief_tests.rs
    - loom/src/commands/hook/reviewer_brief_budget_tests.rs
    - loom/src/commands/hook/reviewer_brief_contract_tests.rs
    - loom/src/commands/hook/mod.rs
    - loom/src/orchestrator/signals/format/brief.rs
    - loom/src/orchestrator/signals/format/brief_tests_footer.rs
    - loom/src/orchestrator/signals/cache/blocks.rs
    - loom/src/orchestrator/signals/tests_size.rs
    - loom/src/orchestrator/signals/delegation_doctrine_contract_tests.rs
    - loom/src/orchestrator/signals/retrieval_guidance_contract_tests.rs
    - loom/src/orchestrator/signals/mod.rs
    - CLAUDE.md.template
    - skills/loom-orchestration/SKILL.md
    - agents/loom-code-reviewer.md
    - agents/loom-software-developer.md
    - agents/loom-software-engineer.md
    - agents/loom-senior-software-engineer.md
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts: []
    wiring: []
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
    contracts:
    - id: typed-spawn-prompt-names-lookups
      file: loom/tests/spawn_retrieval_contracts.rs
      scenario: >-
        spawn-guard.sh run outside a stage with a Task payload whose subagent_type is
        loom-software-engineer and a short prompt; checks updatedInput.prompt contains
        'loom map --find-all <symbol>' and 'loom knowledge context --query'
      rejects: >-
        a preamble that lists only restrictions and never names the lookups a subagent
        should use to find code
    - id: explore-spawn-prompt-names-lookups
      file: loom/tests/spawn_retrieval_contracts.rs
      scenario: >-
        spawn-guard.sh run outside a stage with a Task payload whose subagent_type is
        Explore and a short prompt; checks updatedInput.prompt contains 'loom map
        --find-all <symbol>' and 'loom knowledge context --query'
      rejects: >-
        a guard that treats Explore as an untyped spawn and leaves the agent that
        receives no CLAUDE.md without the lookup block
    - id: sibling-read-warning-inlines-outline
      file: loom/tests/read_gate_outline_contracts.rs
      scenario: >-
        read-guard.sh with LOOM_BIN pointing at a stand-in script that prints two
        outline rows for map --outline; agent A of a session reads whole a 250-line file, then
        agent B of the same session reads the same unchanged file whole; checks B's
        warning contains 'Outline:' and both rows
      rejects: >-
        a warning that tells the second agent to run loom map --outline itself instead
        of giving it the rows
    - id: reviewer-worker-brief-has-no-pull-footer
      file: loom/src/commands/hook/reviewer_brief_contract_tests.rs
      scenario: >-
        the worker brief rendered for one stage and one pack, once for subagent_type
        loom-code-reviewer and once for loom-software-engineer; checks the reviewer's has
        no 'Pull more with:' and the engineer's has it
      rejects: >-
        a brief that hands the reviewer, which has no shell, a loom knowledge context
        command, or a fix that drops the footer for every agent type
    - id: reviewer-brief-lists-changed-files
      file: loom/src/commands/hook/reviewer_brief_contract_tests.rs
      scenario: >-
        a standard stage whose worktree has one committed change and one uncommitted
        change against its merge base, then the reviewer brief for that stage; checks a '##
        Changed files' section lists both repository-relative paths
      rejects: >-
        a reviewer brief that lists changed files only for integration-verify and
        leaves a standard stage's reviewer to find them by search
    - id: template-says-what-each-lookup-stands-in-for
      file: loom/src/orchestrator/signals/retrieval_guidance_contract_tests.rs
      scenario: >-
        the embedded CLAUDE.md.template, the text between '## KNOWLEDGE-FIRST' and the
        next horizontal rule, with whitespace runs collapsed; checks it contains
        '`--find-all` for a repository-wide search for a definition'
      rejects: >-
        a template that lists the three loom map views without saying which search each
        one stands in for
    - id: rule-8-routes-definition-searches-to-the-graph
      file: loom/src/orchestrator/signals/retrieval_guidance_contract_tests.rs
      scenario: >-
        the embedded CLAUDE.md.template, the table under '### 8. NATIVE TOOLS AND CODE
        FORMATTING'; checks one table row contains both 'for a definition or its callers'
        and '`loom map --find-all`'
      rejects: a tools table whose only search guidance is to use rg in place of grep
    consumer_deferred: >-
      The stage changes text and hook output that agents consume at run time; no code
      unit is added for a later stage to call.
  - id: integration-verify
    name: Integration Verification
    description: |
      Final verification after all stages. Verify FUNCTIONAL INTEGRATION, not just tests
      passing. NEVER Claude Code auto-memory.
      CONTEXT: read the plan's Overview, Decisions and stage sections by line range
      (doc/plans/), loom memory show --all, doc/loom/knowledge/INDEX.md and only the relevant
      sections.
      LOGIC PROBE: before loom check and the reviewers, one logic prober over the plan's
      changed files in logic-risk areas (review-loop step 0); its ## Probe Report goes into
      exactly one first-round reviewer brief, the reviewer covering those files. INVARIANTS:
      the quick path never writes under .loom and never calls ensure_snapshot; graph-answer
      never blocks a tool call and stays silent for a pattern that is not one identifier;
      retrieval keeps whole-layer staleness on a revision mismatch; a prompt that starts with
      the preamble's first line gets no second preamble.
      BUILD & TEST (zero tolerance, fix ALL warnings and errors): run loom check
      integration-verify once (full suite, clippy as errors, rustdoc, format, hook shell
      suite).
      CODE REVIEW: spawn parallel loom-code-reviewer subagents: (1) loom/src/map/quick.rs and
      the map wiring: no write path, the dirty-file patch honours the enumeration filters,
      output identical to the full path on the same graph; (2) the graph-answer guard: pattern
      extraction against shell quoting and flag values, the 1 s bound, the per-agent ledger,
      the registration pins; (3) the guidance surfaces: the preamble's first line identical in
      the four files that carry it, the template and KNOWLEDGE_CONSUMPTION_CONTRACT equal,
      writing style per CLAUDE.md.template Rule 19; (4) test coverage. Fix every finding with
      an engineer agent; every finding is fixed or disputed, never deferred.
      SUGGESTIONS: weigh every pending reviewer suggestion the signal lists; resolve each one
      implemented with loom memory resolve <id> --outcome implemented --reason <what changed>.
      FUNCTIONAL: with the worktree's debug binary (cargo build --manifest-path
      loom/Cargo.toml, then loom/target/debug/loom), in this worktree: (a) run map --find-all
      on a symbol twice and record both wall times and that stderr is empty; (b) pipe a Bash
      PreToolUse payload for rg -n 'fn definitions' loom/src into hook run graph-answer and
      confirm the answer names loom/src/map/quick.rs; (c) run usage --since 7d --json and
      confirm the retrieval object is present. Record the three results in loom memory.
      Record discoveries to loom memory for knowledge-distill, including any knowledge file the
      tree contradicts: loom memory note "stale-knowledge: ...".
    summary: >-
      Runs the full suite and the hook shell suite on the merged tree, reviews the
      quick read path, the new guard and the guidance text, and confirms a symbol search
      gets its answer through the registered hook.
    dependencies:
    - graph-answers
    - retrieval-guidance
    parallel_group: null
    acceptance:
    - command: cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast
      timeout_secs: 3600
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: >-
        RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml
        --workspace --all-features --no-deps
      timeout_secs: 1800
    - command: >-
        cargo build --manifest-path loom/Cargo.toml && LOOM_HOOK_TEST_REQUIRE_BINARY=1
        bash loom-hooks/tests/run-all.sh
      timeout_secs: 3600
    setup: []
    files: []
    auto_merge: null
    working_dir: '.'
    stage_type: integration-verify
    artifacts: []
    wiring: []
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    skills:
    - loom-rust
  - id: knowledge-distill
    name: Knowledge Distillation
    description: |
      Curate all stage memories into permanent knowledge. NEVER Claude Code auto-memory.
      SINGLE-AGENT: do NOT spawn subagents; lean on the memories and keep code spot-reads
      narrow.
      START with loom memory pending --group; read the plan's Overview, Evidence, Decisions and
      stage sections by line range, and the knowledge sections they touch.
      CORRECTIONS FIRST: apply every stale-knowledge: memory in place with loom knowledge
      replace-section <file> "<heading>" "<body>", never with loom knowledge update.
      KNOWN STALE SECTIONS to rewrite to current truth:
      - architecture/source-graph.md "Stage Worktree Cache Is Read-Only: In-Memory Fallback":
        loom map --outline and --find-all read the persisted graph and patch changed files in
        memory; only the other views rebuild.
      - patterns/doctrine-cross-surface.md: the orchestration skill ceiling (it states 25,278),
        and the rule that the ceilings are budgets with headroom.
      - mistakes/review-remediation-stage-practice.md "A Doctrine Addition Broke a Size Pin":
        keep the history; its Prevention line states the budget rule.
      - architecture/docs-root.md: the claim that the template is at its byte ceiling.
      - entry-points/hooks.md and architecture/hook-system.md: the graph-answer guard on Bash
        and Grep, and the preamble's lookup block.
      - architecture/context-retrieval.md: per-file staleness, plan_prose_prior, the
        lexical-only notice.
      NEW ENTRIES: a patterns entry "Hooks deliver the answer" (a hint that names a command was
      followed about 1% of the time across 680 firings; a hook that carries the result needs no
      follow-up), with the adoption figures from the plan's Evidence section and the
      loom usage retrieval section as the way to re-measure. A concerns entry: a project
      without a linguist-generated attribute on its build output still indexes it; the
      subagent preamble's opening clause is false for Explore.
      Then curate mistakes, patterns, decisions and conventions via loom knowledge update.
      TIER ROUTING: findings of about 40 lines or fewer go inline in the tier-1 file; larger
      ones go to loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary and
      link.
      Update the README only where a stage memory says user-facing behaviour changed and the
      usage section does not already cover it.
      SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic,
      then resolve it promoted, merged or discarded.
      RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome
      promoted|merged|discarded|deferred right after the write that used it; finish with
      loom memory pending --strict and resolve whatever it lists.
      LAST, if this stage removed structural issues, ratchet the baseline:
      loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
    summary: >-
      Records how agents are steered to the source graph and the knowledge retriever,
      and corrects the knowledge sections this plan makes stale.
    dependencies:
    - integration-verify
    parallel_group: null
    acceptance:
    - loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt
    - loom memory pending --strict
    setup: []
    files:
    - doc/loom/knowledge/**
    - README.md
    auto_merge: null
    working_dir: '.'
    stage_type: knowledge-distill
    artifacts: []
    wiring: []
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
```

<!-- END loom METADATA -->
