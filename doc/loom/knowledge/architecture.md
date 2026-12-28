# Architecture

> Components and data flow
>
> **Related files:** [patterns.md](patterns.md) for design patterns, [entry-points.md](entry-points.md) for code navigation, [conventions.md](conventions.md) for coding standards.

## Project Overview

Loom is a Rust CLI for orchestrating parallel agent sessions across Git worktrees, with crash recovery, context handoffs, verification, and progressive merging. Module structure is documented in [Directory Structure](architecture/directory-structure.md).

## Directory Structure

Full `loom/src/` module tree, `.loom/work/` state layout, repo-root asset directories.

→ [Directory Structure](architecture/directory-structure.md)

## Core Abstractions

`ExecutionGraph`, `Stage`, `Session`, `Orchestrator`, `TerminalBackend`, `KnowledgeDir`, data flow, `.loom/work/` file ownership.

→ [Core Abstractions, Data Flow & File Ownership](architecture/core-abstractions.md)

## Worktree Isolation (4-Layer Defense) and Security Model

→ [Worktree Isolation & Security](architecture/security-and-isolation.md), [Host-Side Git Routing](architecture/host-git-routing.md), [Sensitive Files](architecture/sensitive-files.md)

## Context Budget Enforcement

`context_ceiling_tokens` — an ABSOLUTE resident-token ceiling, resolved stage -> project `[context]` -> user `~/.loom/config.toml` `[context]` -> default, enforced at three independent thresholds (1.0x hook, 1.25x daemon, 1.5x native compaction).

→ [Context Ceiling](architecture/context-ceiling.md)

## Merge Flow (post-completion auto-merge) [DETAILED]

→ [Merge Flow](architecture/merge-flow.md), [Merge Checkout State](architecture/merge-flow.md), [regenerated-path conflicts](architecture/merge-flow.md#regenerated-path-conflicts); compiled plans: [units and claims](architecture/plan-lifecycle-and-fields.md#units-the-schema-and-its-rules), [contract writer](architecture/contract-phase.md#contract-writer-a-companion-session-beside-the-stage-session)

**Target guard** (`git/target_guard/`, `loom-hooks/git-reference-transaction-hook.sh`): a daemon-owned record of the last target tip loom accepted plus a git `reference-transaction` hook that attests host-side moves. A move loom did not make is evaluated (history rewrite, control paths, unattested gap, unmerged `loom/*` work); a hit holds every merge (`MergeBlock::TargetHeld`) until `loom target accept` or a restore, and loom never restores. → [Target Guard](architecture/target-guard.md)

**Daemon-owned commits and launch**: sessions never run `git commit`; `loom stage commit` relays the staged index and the daemon commits and signs it with plumbing, and loom's merge commits sign under `commit.gpgsign`. The daemon is re-executed as `loom run --daemon-child`, never forked, and every client dials `daemon::socket_path`. → [Daemon-Owned Commits](architecture/daemon-owned-commits.md), [Daemon Launch](architecture/orchestrator-loop.md)

## Skills Module (loom/src/skills/)

Also covers the Diagnosis (`loom/src/diagnosis/`) and Map (`loom/src/map/`) modules.

→ [Skill Catalog § Component Architecture](architecture/skill-catalog.md)

## Handoff System

→ [Context Ceiling § Handoff System](architecture/context-ceiling.md)

## KnowledgeDir API (fs/knowledge/dir.rs)

KnowledgeFile enum: Architecture, EntryPoints, Patterns, Conventions, Mistakes, Stack, Concerns. Tier-1 methods: `new(project_root) -> Result<Self>` (fallible: resolves the docs root, see [Docs Root](architecture/docs-root.md)), from_root(path) (infallible, takes the knowledge directory itself), root(), exists(), has_content(), initialize(), file_path(file), read(file), append(file, content), replace_section(file, heading, body). Tier-2 and index methods: layout(), index_path(), read_index(), write_index(), target_path(target), read_target(target), append_target(target, content), replace_section_target, delete_section_target, set_section_state_target(target, heading, state), list_topics(). There is no read_all, list_files or summary method.

## Adding New Plan Fields Checklist

The 10-step checklist for adding a new stage/plan field end-to-end.

→ [Plan Lifecycle & Fields](architecture/plan-lifecycle-and-fields.md)

## Goal-Backward Verification (verify/goal_backward/)

Four verification layers; **`truths` is NOT one of them** — merged into acceptance.

→ [Plan Lifecycle & Fields § Goal-Backward Verification](architecture/plan-lifecycle-and-fields.md)

## Hook System Architecture (loom-hooks/)

The `loom-hooks/` scripts, how they are embedded and installed, the SessionStart `hookSpecificOutput` contract, and the enforcement layers that keep subagents inside their lane (`commit-filter`, the worktree guards). The guards resolve paths physically against a tracked cwd (`_containment.sh`) and record their blocks in a per-stage ledger read by `loom hook blocks`.

→ [Hook System](architecture/hook-system.md), [Agy Hooks](architecture/agy-hooks.md)

## Monitor Subsystem (orchestrator/monitor/)

→ [Orchestrator Loop & Monitor](architecture/orchestrator-loop.md)

## Status Data Model [DETAILED]

Where every `loom status` field comes from, the 13 `StageStatus` variants, and what is not yet surfaced.

→ [Status Data Model](architecture/status-data-model.md); the finished-plan record, archive and overview screens: [Plan Stats Overview](architecture/plan-lifecycle-and-fields.md)

## Status Command Architecture (commands/status/)

→ [Status Data Model § Status Command Module Layout](architecture/status-data-model.md)

## Orchestrator Main-Loop Tick Sequence (Exact Call Order)

→ [Orchestrator Loop & Monitor](architecture/orchestrator-loop.md)

## Stage State Machine — 13 Variants

→ [Core Abstractions § Stage State Machine](architecture/core-abstractions.md)

## Adjudication Persistence and Stage Resumption [DETAILED]

Durable artifact chain under `.loom/work/disputes/`, materialization into stage state, and what a fresh successor session receives. An accepted integrity or impact-tests dispute, or a findings ruling that upholds nothing, holds the stage with no session and the daemon finishes a passing committed tree through `JobKind::VerdictComplete`.

→ [Adjudication Persistence and Stage Resumption](architecture/adjudication-lifecycle.md)

## Plan Versioning / Runtime Amendment (Shipped — `plan/amendment.rs`)

→ [Plan Lifecycle & Fields § Plan Versioning / Runtime Amendment](architecture/plan-lifecycle-and-fields.md)

## Plan Immutability Invariant (Narrowed, Not Removed)

→ [Plan Lifecycle & Fields § Plan Immutability Invariant](architecture/plan-lifecycle-and-fields.md)

## Remote Control Module (loom/src/remote_control.rs)

→ [Remote Control Module](architecture/remote-control.md)

## Signal Generation Pipeline (orchestrator/signals/) [DETAILED]

→ [Signal Generation Pipeline](architecture/signal-generation.md)

## before_stage / after_stage / code_review Schema Fields — Execution Status

Also covers `load_stage_definition_from_plan` — the centralized plan lookup.

→ [Plan Lifecycle & Fields § before_stage / after_stage / code_review](architecture/plan-lifecycle-and-fields.md)

## `loom pressure` Command (Plan Pressure-Testing Driver)

`loom pressure` and the planning app's pressure run share one pipeline, `loom::pressure::run_pipeline`, with a `PressureDriver` per surface (terminal, app). The record rules, drivers, stop and recovery rules: [Pressure](architecture/planning-document-model.md). The terminal command's own design: [Remote Control Module § loom pressure Command](architecture/remote-control.md). The execution handoff lane (start, commit, abandon, dashboard child, run strip): [Run Handoff](architecture/run-handoff.md).

## Tiered Knowledge Base (`fs/knowledge/`, `commands/knowledge/`)

Two-tier curated knowledge: generated `INDEX.md`, tier-1 summary files, and tier-2 topics at
`<category>/<slug>.md`. Layout is `Hierarchical` **iff** `INDEX.md` exists. Covers module split,
target parsing, index generation, the `catalog::build` diagnostics (duplicate heading, generic
blurb, broken link, missing source ref), opt-in migration, and lock ordering.

→ [Knowledge Hierarchy](architecture/knowledge-hierarchy.md)

## `loom knowledge bootstrap` (Operator Command)

Rebuilds `doc/loom/knowledge/` from scratch in a repo not managed by loom plans: a deterministic
host phase (scaffold, refresh, directory clusters with content digests) followed by an
interactive Claude session that writes only through `loom knowledge`, then a committed receipt
(`doc/loom/knowledge/.bootstrap-receipt.json`) that makes `--refresh` incremental and idempotent.

→ [Knowledge Bootstrap](architecture/knowledge-hierarchy.md)

## Codex Plugin (openai-codex) [DETAILED]

Marketplace install, scope and `codex:codex-rescue` use outside gated stages.

→ [Codex Plugin](architecture/codex-plugin.md)

## Codex Concurrency [DETAILED]

The daemon starts, checks, retries and reviews the units of a standard stage from a per-stage queue ([unit scheduler](architecture/unit-scheduler.md)); it bounds no provider by default and backs off only on a provider throttle ([unit admission](architecture/unit-admission.md)). Each Codex supervisor runs `codex app-server`, each agy supervisor `agy acp`, behind an allowlist proxy in Linux bubblewrap or macOS Seatbelt. `native_worker::index::stage_disposition` supplies gate and ownership evidence.

→ [Native Codex Workers](architecture/codex-concurrency.md), [Native Subagents](architecture/native-subagents.md), [Qualification Gaps](concerns/native-codex-qualification.md), [Agy Worker Lane](architecture/agy-worker-lane.md), [Agy Boundary](architecture/agy-boundary.md), [Agy Quota and Accounting](architecture/agy-quota-and-accounting.md), [Agy Qualification Gaps](concerns/native-agy-qualification.md)

## Terminal Backends: SessionBackend / TmuxBackend [DETAILED]

`TmuxBackend` (`orchestrator/terminal/tmux/backend.rs`) is the type every spawn, kill and liveness call goes through; every session runs in its own detached tmux server. Loom needs tmux on PATH: `loom run` refuses to start without it, and a spawn without it fails with one message.

→ [Terminal Backends](architecture/terminal-backends.md)

## Context Retrieval (`loom/src/context/`)

Deterministic, model-free, network-free retrieval over the curated knowledge hierarchy: chunk the prose (curated plus indexed project prose under `doc/`), rank per channel, fuse by **two-tier fusion** (exact-rung candidates first by raw score, the lexical remainder by reciprocal-rank fusion — NOT plain RRF), pack to a token budget. One entry point — `context::retrieve_for_stage` — serves the `loom knowledge context`/`loom knowledge eval` commands, signal generation and the prompt hook alike. Two graphs exist — the knowledge-chunk catalog and the tree-sitter source graph — and both are ranked and fused into one pack, each through a persistent per-revision BM25 index behind the full scan (the scan stays the correctness oracle).

Full detail: [architecture/context-retrieval.md](architecture/context-retrieval.md); the base/overlay layering rule and what is derived versus durable are in [architecture/context-retrieval-state.md](architecture/context-retrieval-state.md), and the stopwording, BM25 index and prose corpus in [architecture/context-retrieval-corpus.md](architecture/context-retrieval-corpus.md).

## Source Graph (`loom/src/context/source_graph/`, `context/extract/`)

A derived tree-sitter graph of the repo's own source over twelve dialects in three grammar packs, read by `loom map`
and the `Source` retrieval channel (`context::rank_source`, fused into the same `ContextPack` as knowledge chunks).
Every edge carries one of seven evidence classes with a named confidence constant, cross-file binding refuses rather
than guesses, and a degraded file is reported, never omitted. A persisted resolved view keeps queries cheap and its
incremental relink is proven equal to a cold build.

Topics: [source-graph](architecture/source-graph.md) (contract, extractors, cache),
[resolution](architecture/source-graph-resolution.md) (binding rules 1 to 7), [build](architecture/source-graph-build.md)
(freshness, lease), [view](architecture/source-graph-resolution.md) (relink), [evaluation](architecture/source-graph-resolution.md)
(census, windows), [routing](architecture/context-retrieval-state.md) (intent routing, neighbours).

## Execution Containment (`loom/src/verify/criteria/confine.rs`)

Plan-authored commands run through `spawn_confined`, which scrubs the environment and enforces OS isolation through Seatbelt or bubblewrap (`verify/criteria/confine_host.rs::wrap`). They run only in a host job child (`loom stage verify-host`, see [Host Verification Jobs](architecture/verification-v2-gates.md)), never inside a session. → [Execution Containment](architecture/execution-containment.md), [Seatbelt Completion Profile](architecture/stage-build-cache.md)

## Stage Build Cache (`loom/src/stage_cache/`)

Each stage has one build-cache root outside its worktree, `<base>/loom/stage-cache/<24 hex>`, shared by its session, its Linux workers and its confined host jobs. Per-ecosystem variables point every tool's cache there, host caches are read-only seeds, toolchains under the operator's home are readable, each consumer runs its own sccache server, and on macOS the real developer binaries replace the xcrun shims. → [Stage Build Cache](architecture/stage-build-cache.md)

## Memory Spool and Drain (`fs/memory/spool.rs`, `orchestrator/core/spool_drain.rs`) [DETAILED]

A sandboxed stage cannot write `.loom/work/memory/<stage>.md` — `.loom/work` is a symlink out of the
worktree and the sandbox grants no `Edit` there — so `loom memory` appends to
`<worktree>/.loom/memory-spool.jsonl` instead and the daemon drains it each tick, plus once
more in `cleanup_after_merge` before the worktree is destroyed. The payload carries **no
stage id**: attribution comes from which worktree an entry was drained from, which an agent
cannot forge.

Why the allowlist could not simply be widened, the drain invariants that are easy to break,
and the read-path merge: [architecture/memory-spool.md](architecture/memory-spool.md).

## Telemetry (`loom/src/telemetry/`)

→ [Signal Generation Pipeline § Telemetry](architecture/signal-generation.md)

## Quota Poller

A daemon thread (`loom/src/quota/poller.rs`) polls the Claude OAuth usage endpoint and `codex app-server` every 180 s and caches one `ProviderQuota` per provider under `.loom/work/quota/`; `StatusData.quota` is read from that cache, never polled, and rendered in the `--live` and `--web` footers. Sources, backoff, cache hygiene, and the token-handling rules: [architecture/usage-evidence.md](architecture/usage-evidence.md). A second daemon thread (`loom/src/tokens/tracker.rs`) reads stage transcripts every 5 s into `.loom/work/tokens/flow.json`, which `StatusData.tokens` carries to the TUI and web (fresh tokens, rates, series, quota time left): [architecture/usage-evidence.md](architecture/usage-evidence.md).

## Web Dashboard

`loom status --web [PORT] [--host HOST]` serves an embedded React SPA over HTTP/WebSocket, streaming the same `StatusData` the live TUI renders, on the shared `loom/src/web_server/` transport. The views of the current run remain public on remote binds; the startup token protects configuration writes, terminal access and the machine-wide Statistics view ([global-statistics](architecture/global-statistics.md)) (`web_server::serve` runs the `Host` gate; `statistics_api.rs`, `config_api/request.rs` and `terminal/upgrade.rs::admit` check the cookie). Bare `loom plan` serves the planning app from `loom/src/plan_server/` on the same transport (per-project lock, cookie pair, typed WebSocket, authoring holder, two-signal shutdown) and file mode (document tree, documents, diffs, saves, validation, search): [Plan Server](architecture/plan-server.md).

→ [Web Dashboard](architecture/web-dashboard.md)

## Token Accounting and Receipts [DETAILED]

`loom usage` provider ledger and `--compare`, the certified criterion cache, native rollout attribution, worker briefs and their hook phases: [architecture/token-accounting-and-receipts.md](architecture/token-accounting-and-receipts.md). The deny-once read gate and `[hooks] read_gate`: [architecture/read-gate.md](architecture/read-gate.md). The `loom usage` Attribution section: [architecture/read-gate.md](architecture/read-gate.md#the-attribution-section-of-loom-usage). The `loom ask` evaluation instrument (no agent may use it yet): [architecture/read-gate.md](architecture/read-gate.md). Partial reasons, Codex thread scope and the `--run-evidence` producer: [architecture/usage-evidence.md](architecture/usage-evidence.md). Token usage sources (transcripts, rollouts, external execution receipts, quota history): [architecture/usage-evidence.md](architecture/usage-evidence.md).

## Owned Subagent Waits

`loom subagents watch` bind an explicit `--worker claude:<id>`/`--worker codex:<unit-id>` set once per session. Trusted writers (the host-job application and receipt persistence) HMAC-sign completion evidence with a host-only key, closing a forgery path through sandbox-writable `handoffs/`; `Session.exit_reason` is independent from `SessionStatus`. See [Owned Waits](architecture/orchestrator-loop.md) and [Completion Recovery](architecture/daemon-owned-commits.md).

## Typed Config Values (`ConfigValue` Read-Path Seam)

Typed value read-path replacing the old stringly `UserConfig::value_of`. See [Typed Config Values](architecture/core-abstractions.md).

## Verification v2 (Plan Version 2)

`loom.version: 2` turns on contracts (tests written and frozen by a separate `Contract` session before the
implementer starts), the zero-test guard, wiring v2 and `reachable`, test integrity, impact-selected tests, and a
recorded review gate, all read from `stage.plan_version == 2`. Disputes gain five kinds (findings, contract,
integrity, impact tests, and the loom-filed freeze refusal). Rust contracts are proven compiled under their test name by the scaffold and chain check ([contract-collection](architecture/contract-collection.md)); a refused freeze goes to adjudication, never to the operator. The contract writer names each test (and a runner or directory the plan left open) at freeze, and the freeze runs the stage's formatters, lints and `rg` checks on the writer's files, returning a failure that names a writer file to the live writer session ([contract-phase](architecture/contract-phase.md#writer-chosen-contract-details)). The integrity gate compares assertion statements, cancels tests moved to a collected file and raises a ratchet event only when a ledger loosens; `loom hook reviewer-brief` hands every reviewer the stage's events ([hook-system](architecture/hook-system.md#reviewer-brief-hook-loom-hook-reviewer-brief)). `loom plan verify --dry-run` runs every criterion at the base tree, and `consumer_deferred` replaces an invented wiring check. Detail: [contract-phase](architecture/contract-phase.md), [verification-v2-gates](architecture/verification-v2-gates.md),
[test-runner-adapters](architecture/target-guard.md), [plan fields and lints, provision, freeze formatter gate](architecture/plan-lifecycle-and-fields.md),
[adjudication-lifecycle](architecture/adjudication-lifecycle.md), contract trial and replacement receipts ([contract-trial](architecture/contract-collection.md)), base-run evidence, `leaves_out` narrowing and hand-offs ([criterion-narrowing-evidence](architecture/contract-collection.md)). A stage session ends in a recorded state: the refused-commit route, the Stop-hook idle-stop block, per-round verdict notices, a replacement trial that follows its request and a review round that survives an accepted frozen-file replacement ([stage-exit-recording](architecture/stage-exit-recording.md)). The daemon starts a stage's gate itself; a passed check is not run again in the attempt, a failed one reruns only its failed tests where the runner names them, and an unchanged tree returns the recorded result ([kept-pass-reuse](architecture/kept-pass-reuse.md)). Host check commands share one ceiling ([check slots](architecture/check-slots.md)); workers run tests with `loom test` ([test jobs](architecture/test-jobs.md)); failed tests are named per runner ([adapters](architecture/test-runner-adapters.md)); [stats export](architecture/stats-export.md) writes finished-plan figures to a file.

## Planning Document Model (`planning/`, `commands/plan/check.rs`)

`loom::planning` models a project's `doc/` tree as features (`doc/product/<feature>/`, `doc/plans/<feature>/`) plus standalone plans: kinds and ids, plan slugs (most advanced state wins), heading anchors and span hashes, the locked set, the polling watcher with `OwnWrites`, the runtime directory, and the checklist behind `loom plan check` (exit 0 clean, 1 problems, 2 cannot check). → [Planning Document Model](architecture/planning-document-model.md)
`planning/summary/` keeps sentence-level summaries of product sections, plans and each feature's two overviews in `doc/loom/summaries/`; each sentence cites its source by hash (a plan summary also cites the plan's brief bundle and records each brief's hash under `bundle`), so every summary evaluates `current`, `stale`, `incomplete`, `rebuilding` or `missing`, and `loom plan summary brief|seal|status|release` claims, validates and writes them under one store lock. The planning server also rebuilds stale and missing summaries itself, after their sources stay unchanged for 5 minutes: a pure scheduler (up to 5 without asking, else one question), one summary session at a time, and an append-only cost ledger behind the panel's estimates and totals. → [Summary Store](architecture/summary-store.md#rebuilds-and-cost) Claude Code or Codex builds them (`plan.summary_backend`): → [Summary Backends](architecture/summary-store.md#summary-backends-claude-and-codex)
Concept mode (`plan_server/concept/`, `web/src/plan/concept/`) serves the reading views (the product overview, document summaries, and the metaplan page as the Plans home): the server resolves each page and drives plan 4's engine from the watcher, the browser renders it, opens sentences down to source passages and carries open runs across rebuilds by the source sections they rest on. → [Plan Server](architecture/plan-server.md#page-route-and-page-model) The review loop (`plan_server/review/`: restore through the save path with pinned text, suggestions to the authoring holder, ref compare, built notes) and the chat panel (`web/src/plan/chat/`, `web/src/plan/review/`) are in [Plan Server](architecture/plan-server.md#review-loop-server). The app bar, home, reading column, chat home and panel, and help: → [Planner Web Shell and Screens](architecture/planner-web-shell.md) A feature's layout route, spine, offer ownership, Pressure and Run pages and the six-step wire: → [Planner Feature Screens](architecture/planner-feature-screens.md) The planning trace (`planning/trace/`, `planning/findings/`, `plan_server/trace/`, `web/src/plan/trace/`) links a feature's documents by plain edge lines (`Covers:`, `Implements:` with heading anchors, `Implements (stage:<id>):`, `About:`), records a reader's settle decision as a `Settled:` line with body, stub and upstream hashes, derives per-document settle states, coverage gaps and a five-hint frontier, and keeps a findings ledger (`doc/plans/<f>/findings.md`) fed from run reviews. The server serves it at `GET /api/trace/<feature>`, `POST /api/settle`, `POST /api/settle-all`, `POST /api/findings/status` and `GET /api/settled-version`, and announces changes with `trace_changed`; the browser draws settle controls, edge chips, a Coverage page and a Findings page. Settling answers at once and commits the settled files afterwards on a queued worker with the user's own git hooks. → [Settle Commits](architecture/planning-trace.md#settle-commits) It is separate from the `loom map` source graph. → [Planning Trace](architecture/planning-trace.md)
Planning sessions run under `plan_session::sandbox::write_session_sandbox`'s `settings.json` and `guard.json`: OS write/read denies, `Edit(//...)` rules and a `loom plan hook PreToolUse` guard that denies or stays silent, never `allow`. → [Planning Session Sandbox](architecture/planning-session-sandbox.md). The bridge starts each session in its own tmux server (`loom-plan-<12 hex>`), reads the hook spool and transcript, runs the state machine, delivers chat input only while Idle, answers permission requests through answer files and ends or recovers sessions. → [Planning Session Bridge](architecture/planning-session-bridge.md) The bridge also keeps a per-session background-task table that ends a task only on evidence and gates the close (→ [Background tasks](architecture/planning-session-bridge.md#background-tasks-in-the-planner-chat)), and a slash-command table (native rows plus a side process's list) that decides which `/` messages the chat sends (→ [Slash commands and skills](architecture/plan-server.md#slash-commands-and-skills-in-the-planner-chat)). Planning sessions are told what to do by a per-session `loom-plan` plugin and brief: `plan-plugin/` (skills and agents, embedded as `PLAN_PLUGIN`) plus `commands/pressure.md` and `commands/address.md` rendered from `CLAUDE_COMMANDS` are written into `<session dir>/plugin/` by `planning::guidance::render_session_guidance`, with agent `model`/`effort` frontmatter filled from the `[plan]` keys; `plan_server::guidance` installs the provider and serves `GET /api/session/brief`. → [Planning Session Guidance](architecture/planning-document-model.md) Kickoff (`/new`) and draft-all team sessions stay `SessionKind::Authoring`; a per-session `scope.json` (`plan_session/scope.rs`) limits the files they may write, and the browser holds features in `projectAtom`. → [Planner Kickoff, Draft-All Teams and the Feature Web Model](architecture/planning-session-bridge.md#planner-kickoff-draft-all-teams-and-the-feature-web-model)
`loom plan --hosted` adds a sign-in identity on every request, SQLite records, superowner and owner levels, per-feature roles checked on every route, command and frame, and an ordered SIGTERM stop. → [Planner Hosted Mode](architecture/planner-hosted-mode.md) Hosted documents are edited live over `yrs` on the tab's WebSocket (`plan_server/live/`): disk changes merge in, a writer saves within 2 s, versions are commits on `refs/loom/versions/`, with presence and pointers. → [planner-live-collaboration](architecture/planner-live-collaboration.md) Hosted chats are shared rooms, with comments, reviews and a per-person inbox. → [Planner Rooms and Reviews](architecture/planner-rooms-and-reviews.md) The people layer (colours, pointer wire, following across features, the person card) is in [Planner Presence and People](architecture/planner-presence-and-people.md), the room composer, inbox empty state and review entry in [Room Panel and Inbox UI](architecture/planner-room-panel-and-inbox-ui.md), draft landing, the committed-delete guard and per-session upload staging in [Drafts and Uploads Hardening](architecture/planner-drafts-and-uploads-hardening.md). Findings are imported from run reviews into a per-feature ledger, sorted by a background session and acted on from the Findings page or a findings chat; plans claim them with `Resolves:`. → [Planner Findings](architecture/planner-findings-selection-and-import.md)

## Docs Root (`fs/docs_root.rs`)

Plans, product docs, knowledge and summaries live under one first-level directory, `doc` by default. One resolver (`resolve_docs_root`, `docs_root_for`) picks it: an existing `<root>/loom/knowledge` tree, then the `docs.root` preference (project tier over user tier), then a single existing `doc/` or `docs/`, then `doc`. Hooks get it from `LOOM_DOCS_ROOT` or a shell copy of the scan, the planner web from `ServerInfo.docs_root`, and agents reading static `doc/` text from a one-line remap. `loom docs show` and `loom docs move <root>` inspect and rename the tree. → [Docs Root](architecture/docs-root.md)
