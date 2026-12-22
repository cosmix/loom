# Coding Conventions

> Coding conventions
>
> **Related files:** [patterns.md](patterns.md) for design patterns, [architecture.md](architecture.md) for system overview.

## File & Branch Naming

Rust-level style and structure conventions: naming (files, branches, sessions), error
handling, serialization, module layout, testing, ID/input validation, shared constants,
display/color rules, enum/builder patterns, comment style, code size limits, dependency
management, import deduplication, map module conventions, splitting a file safely,
docstring honesty, test fixtures, native-grammar dependency pins, the `INDEX_VERSION`
bump rule, and version/release identity → [Code Style and Structure](conventions/code-style-and-structure.md).

## Error Handling

Application code returns `anyhow::Result<T>` with actionable context at layer crossings; typed errors only where callers match on variants; native adapter errors stay native at their boundary; git errors carry command, directory, exit code, stdout and stderr.
Full rules: [Code Style and Structure](conventions/code-style-and-structure.md#error-handling).

## Git Operations

Git/worktree/build workflow conventions: git worktree and merge command shapes, the
active-merge guard and phantom-merge revert logging rules, `cargo fmt`/`cargo test`
invocation discipline in a shared worktree, the real test gate
(`cargo test --all-targets --no-fail-fast`) and its two non-hermetic tests, the shared
`maintainability-baseline.txt` ledger, the Bash tool's persistent working directory
gotcha, the explicit-push-only rule, and the daemon-credential read ban
→ [Git and Build Workflow](conventions/git-and-build-workflow.md).

## Plan YAML Schema

Plan/stage/signal/skill contract conventions: the plan YAML schema and its `acceptance`
field shape, hook conventions and the hook stdin/stdout contract (exit codes,
`hookSpecificOutput`, per-event schemas), permission-mode YAML values, signal file
format, the additive-schema-field pattern (`#[serde(default)]` over bespoke migration),
which seven knowledge files exist, and the skill file format/frontmatter/trigger rules
→ [Plan YAML and Hook Contracts](conventions/plan-yaml-and-hooks.md).

## Enum Conventions

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Builder Pattern

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Hook Conventions

See [Plan YAML and Hook Contracts](conventions/plan-yaml-and-hooks.md).

## Comment Style

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Skill File Format

See [Plan YAML and Hook Contracts](conventions/plan-yaml-and-hooks.md).

## Code Size Limits

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Dependency Management

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Knowledge Files

See [Plan YAML and Hook Contracts](conventions/plan-yaml-and-hooks.md).

## Import Deduplication

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Signal File Format

See [Plan YAML and Hook Contracts](conventions/plan-yaml-and-hooks.md).

## Map Module Conventions

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Permission Mode YAML Values

See [Plan YAML and Hook Contracts](conventions/plan-yaml-and-hooks.md).

## Plan YAML Schema: Acceptance Field

See [Plan YAML and Hook Contracts](conventions/plan-yaml-and-hooks.md).

## Hook Output Contract

See [Plan YAML and Hook Contracts](conventions/plan-yaml-and-hooks.md).

## Dispute File Ownership Convention

Dispute/adjudication conventions: per-dispute file ownership and authority split, the
adjudicator's scope (which fields it may amend), the dispute/evidence/amendment budget
caps, the on-disk `attempts` respawn counter,
the daemon-as-filesystem-writer rule for `.loom/work/` persistence, and the adjudicator's
spawned-session transport (no API key, no subprocess)
→ [Dispute and Adjudication](conventions/dispute-and-adjudication.md).

## Adjudicator Scope Convention

See [Dispute and Adjudication](conventions/dispute-and-adjudication.md).

## Dispute Budget Limits Convention

See [Dispute and Adjudication](conventions/dispute-and-adjudication.md).

## Adjudication Attempt Budget Convention

See [Dispute and Adjudication](conventions/dispute-and-adjudication.md).

## Daemon-as-Filesystem-Writer Convention

See [Dispute and Adjudication](conventions/dispute-and-adjudication.md).

## Adjudicator Transport Convention

See [Dispute and Adjudication](conventions/dispute-and-adjudication.md).

## Vendored Agent Assets Live at Repo Root

See [Guidance Channels and Plugin Scope](conventions/guidance-channels-and-plugin-scope.md).

## Guidance Delivery Channels Convention

Vendored-asset location, guidance-channel selection (hooks vs. signals vs. skills vs.
CLAUDE.md, and when to escalate prose to a hook), the implementers-do-not-verify rule and the orchestrator's
`loom check` gate, and Claude Code plugin scope/settings-regeneration behaviour in loom repos
→ [Guidance Channels and Plugin Scope](conventions/guidance-channels-and-plugin-scope.md).

## Git Push Requires Explicit User Request

See [Git and Build Workflow](conventions/git-and-build-workflow.md).

## Claude Code Plugin Scope in Loom Repos

See [Guidance Channels and Plugin Scope](conventions/guidance-channels-and-plugin-scope.md).

## Formatting and Test Invocation in a Shared Worktree

See [Git and Build Workflow](conventions/git-and-build-workflow.md).

## Dependency Pins for Native-Grammar Crates

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Splitting a File

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Docstring Honesty

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Deliberately-Invalid Test Fixtures

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Working Directory

See [Git and Build Workflow](conventions/git-and-build-workflow.md).

## `cargo test` Is Not This Repo's Test Gate — `--all-targets --no-fail-fast` Is

Run Rust gates from `loom/`: `cargo test --all-targets --no-fail-fast -- --test-threads=4`, plus the separate doctest, fmt, clippy and rustdoc commands.
Reconcile Cargo metadata with harness summaries; a timeout before harness entry leaves a target unverified.
Full gate, CI jobs and ambient-identity caveats: [Git and Build Workflow](conventions/git-and-build-workflow.md#cargo-test-is-not-this-repos-test-gate--all-targets---no-fail-fast-is).

## Bump `INDEX_VERSION` Whenever `lexical::tokenize` Changes

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Never Read the Daemon Credential Files

See [Git and Build Workflow](conventions/git-and-build-workflow.md).

## A Function Called From `$(...)` Cannot `exit` to Block Its Caller

See [Git and Build Workflow](conventions/git-and-build-workflow.md).

## Version and Release Identity

See [Code Style and Structure](conventions/code-style-and-structure.md).

## Web Dashboard Typography

Controls, cues and status words in the dashboard use the body face in sentence case; monospace only for ids and code, uppercase only via `eyebrow`, `.stage-tag` and `.rank-caption`. See [Web Dashboard Typography](conventions/web-dashboard-typography.md). The planning app's Markdown renderer and CodeMirror rules, its visual-stage screenshot script and its UI test rules are in [plan-web](conventions/plan-web.md).

## Model and Effort Config

`[pressure]` (the three `loom pressure` steps) and `[models]` (each stage type's main-agent
session) resolve model and effort per key: per-invocation value → project config → user config
→ built-in default. See [Model and Effort Config](conventions/model-and-effort-config.md).

## Verification v2 Conventions

Plan authoring for `version: 2`, shell-quoting adapter commands, relay `RequestKind` additions, wave briefs and the pre-commit gate: [plan-yaml-and-hooks](conventions/plan-yaml-and-hooks.md). Tests that launch confined commands, signal, allocate PTYs or bind sockets probe `process/sandbox_probe.rs` and skip in a macOS host job, while CI fails a skip: [host-job-test-guards](conventions/host-job-test-guards.md).

## Configuration, Plan and Gate Rules

Configuration is the only authority for configurable behavior (no marker or state file may override it), work that needs a loom plan goes entirely into the plan, completion and cleanup gates never hardcode one ecosystem's directories or tools, and the README states current behavior only
→ [Config, Plan and Gate Rules](conventions/config-plan-and-gate-rules.md).

## Additive Schema Fields: Prefer `#[serde(default)]` Over Bespoke Migration

See [Plan YAML and Hook Contracts](conventions/plan-yaml-and-hooks.md).

## Live Paired Trials

A candidate that needs subscription-quota evidence runs as an operator procedure, one clone per run,
one arm at a time, with each run's evidence produced by `loom usage --run-evidence` as soon as it
ends and every artifact judged by `loom usage --compare` under the net-total rule. Full procedure:
[Live Paired Trials](architecture/usage-evidence.md#live-paired-trials).

## Implementers Do Not Verify

In an orchestrated Loom stage, a subagent compiles its own files freely (`cargo check`, `cargo build`, `cargo test --no-run`, `tsc --noEmit`, `<pm> run build`) and runs targeted tests for its code and module when ready, with no run-count limit. The stage gate runs full suites through `loom check`; integration-verify orchestrators and verifiers use `loom check integration-verify`. See [Guidance Channels and Plugin Scope](conventions/guidance-channels-and-plugin-scope.md).

## Defect Triage

A defect that blocks a stage or opens a security hole is fixed in the session that finds it, never deferred. See [defect-triage](conventions/defect-triage.md).

## The Maintainability Ledger: The Commit Hook Lowers Rows, Nothing Raises Them

The pre-commit hook runs `LOOM_LEDGER_TIGHTEN=1 cargo test --test maintainability`, which removes stale rows and lowers shrunk ones; growth still fails. No stage owns the ledger, and a plan criterion is the plain `cargo test --test maintainability`. See [Git and Build Workflow](conventions/git-and-build-workflow.md#the-maintainability-ledger-the-commit-hook-lowers-rows-nothing-raises-them).

## Reviews Stay on Claude

Code review, logic probes and verification run on Claude agent types. Never route review work, or
judgment derived from a review, to codex; codex takes implementation units only.

## Docs Root in New Code

New production code never spells `doc/` for loom's own tree: it resolves the root (`docs_root_for(repo_root)`) or takes a `&DocsRoot` and builds paths with `plans()`, `knowledge()`, `summaries()` and `prefix()`. Code with no repo root and no config access matches the root-agnostic shape with `names_knowledge_dir`. A change that adds `Path::new("doc")` or a `doc/` glob is a defect; static agent text (templates, skills, pinned preambles) is the only place the literal stays. See [Docs Root](architecture/docs-root.md).

## Web commands run through bun

Run web tooling through bun from `web/`: `bun run test [paths]`, `bun run typecheck`, `bun run lint`, `bun run format`, `bun run format:check`, and `bunx <tool>` for anything without a script (`bunx vite build`, `bunx markdownlint-cli2`). Never `node`, `node --test` or `node_modules/.bin/<tool>` in plans, briefs, acceptance criteria or ad-hoc commands; the operator corrected this.

## Workers Run Their Own Tests Through loom test

A worker runs the tests of its own code with `loom test -- <command>`, never the whole suite; no hook polices test or lint commands. See [test jobs](architecture/test-jobs.md).
