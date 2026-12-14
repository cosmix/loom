<!-- generated automatically on knowledge writes — do not edit by hand -->

# Knowledge Index

> Read this index first, then only what it points to: the section for your area in a tier-1 summary (`rg -n '^## ' <file>` lists them) and the tier-2 topics your task touches. A specific question is cheaper to pull than to read — `loom knowledge context --query "..."` returns the matching sections quoted.

## Tier 1 — Summaries

| File | Description | Lines |
| --- | --- | --- |
| [architecture.md](architecture.md) | High-level component relationships, data flow, module dependencies | 250 |
| [entry-points.md](entry-points.md) | Key files agents should read first | 97 |
| [patterns.md](patterns.md) | Architectural patterns discovered in the codebase | 208 |
| [conventions.md](conventions.md) | Coding conventions discovered in the codebase | 243 |
| [mistakes.md](mistakes.md) | Mistakes made and lessons learned - what to avoid | 250 |
| [stack.md](stack.md) | Dependencies, frameworks, and tooling used in the project | 120 |
| [concerns.md](concerns.md) | Technical debt, warnings, and issues to address | 248 |

## Tier 2 — Topics

### architecture

| Topic | Blurb | Lines |
| --- | --- | --- |
| [adjudication-lifecycle](architecture/adjudication-lifecycle.md) |  | 176 |
| [codex-concurrency](architecture/codex-concurrency.md) | Limits | 105 |
| [codex-plugin](architecture/codex-plugin.md) |  | 66 |
| [context-ceiling](architecture/context-ceiling.md) |  | 111 |
| [context-retrieval](architecture/context-retrieval.md) |  | 400 |
| [context-retrieval-corpus](architecture/context-retrieval-corpus.md) | BM25 | 178 |
| [context-retrieval-state](architecture/context-retrieval-state.md) | Layers | 265 |
| [contract-collection](architecture/contract-collection.md) |  | 128 |
| [contract-phase](architecture/contract-phase.md) | Freeze | 285 |
| [core-abstractions](architecture/core-abstractions.md) | Graph | 225 |
| [daemon-owned-commits](architecture/daemon-owned-commits.md) | How a completed/parked/stalled session's disposition is proven trustworthy, and… | 185 |
| [directory-structure](architecture/directory-structure.md) | Tree | 50 |
| [docs-root](architecture/docs-root.md) | Docs root: name rule, resolution, docs.root, hook/web delivery, loom docs move | 52 |
| [execution-containment](architecture/execution-containment.md) |  | 355 |
| [global-statistics](architecture/global-statistics.md) | Statistics view: cross-project reader, routes, wire fixture, view model | 63 |
| [hook-system](architecture/hook-system.md) |  | 383 |
| [host-git-routing](architecture/host-git-routing.md) | Which git directory every host git call is pinned to, and what stays exposed | 30 |
| [kept-pass-reuse](architecture/kept-pass-reuse.md) | Kept-pass ledger, check recording, completion phases, vouching, decisions | 47 |
| [knowledge-hierarchy](architecture/knowledge-hierarchy.md) | KB fs | 320 |
| [memory-spool](architecture/memory-spool.md) |  | 211 |
| [merge-flow](architecture/merge-flow.md) |  | 165 |
| [orchestrator-loop](architecture/orchestrator-loop.md) | Ticks | 181 |
| [plan-lifecycle-and-fields](architecture/plan-lifecycle-and-fields.md) |  | 307 |
| [plan-server](architecture/plan-server.md) | Chat | 302 |
| [planner-drafts-and-uploads-hardening](architecture/planner-drafts-and-uploads-hardening.md) | Draft landing, committed guard, per-session upload staging | 24 |
| [planner-feature-screens](architecture/planner-feature-screens.md) | Spine | 113 |
| [planner-findings-selection-and-import](architecture/planner-findings-selection-and-import.md) | Findings ledger, import, Resolves, routes, sort session, findings chat, page | 77 |
| [planner-hosted-mode](architecture/planner-hosted-mode.md) | loom plan --hosted: identity, records, roles, access checks, stop, harness | 197 |
| [planner-live-collaboration](architecture/planner-live-collaboration.md) | Hosted live co-editing, disk merge, writer, versions, presence | 97 |
| [planner-presence-and-people](architecture/planner-presence-and-people.md) | Colours, pointer wire, replay, follow across features, people UI | 50 |
| [planner-room-panel-and-inbox-ui](architecture/planner-room-panel-and-inbox-ui.md) | Room composer, guide, inbox empty state, review entry in the heading | 34 |
| [planner-rooms-and-reviews](architecture/planner-rooms-and-reviews.md) | Hosted chat rooms, turn gate, comments, reviews, settle, inbox, last seen | 293 |
| [planner-web-shell](architecture/planner-web-shell.md) | Shell | 170 |
| [planning-document-model](architecture/planning-document-model.md) | Docs | 303 |
| [planning-session-bridge](architecture/planning-session-bridge.md) |  | 382 |
| [planning-session-sandbox](architecture/planning-session-sandbox.md) |  | 200 |
| [planning-trace](architecture/planning-trace.md) |  | 135 |
| [read-gate](architecture/read-gate.md) |  | 221 |
| [remote-control](architecture/remote-control.md) |  | 82 |
| [run-handoff](architecture/run-handoff.md) |  | 52 |
| [security-and-isolation](architecture/security-and-isolation.md) | Deny | 205 |
| [signal-generation](architecture/signal-generation.md) |  | 261 |
| [skill-catalog](architecture/skill-catalog.md) |  | 191 |
| [source-graph](architecture/source-graph.md) |  | 389 |
| [source-graph-build](architecture/source-graph-build.md) |  | 142 |
| [source-graph-resolution](architecture/source-graph-resolution.md) |  | 277 |
| [stage-build-cache](architecture/stage-build-cache.md) | Per-stage cache root: env, seeds, sockets, read roots, xcrun bypass | 60 |
| [stage-exit-recording](architecture/stage-exit-recording.md) | Stage exits: refused commit, idle stop, verdicts, artifact disputes | 45 |
| [status-data-model](architecture/status-data-model.md) | Fields | 269 |
| [summary-store](architecture/summary-store.md) |  | 352 |
| [target-guard](architecture/target-guard.md) | Tip | 178 |
| [terminal-backends](architecture/terminal-backends.md) |  | 198 |
| [token-accounting-and-receipts](architecture/token-accounting-and-receipts.md) | Ledger | 267 |
| [usage-evidence](architecture/usage-evidence.md) |  | 261 |
| [verification-v2-gates](architecture/verification-v2-gates.md) | Gates | 342 |
| [web-dashboard](architecture/web-dashboard.md) | Web | 145 |
| [web-terminal](architecture/web-terminal.md) |  | 199 |

### entry-points

| Topic | Blurb | Lines |
| --- | --- | --- |
| [cli-and-plan-pipeline](entry-points/cli-and-plan-pipeline.md) | CLI | 196 |
| [context-and-source-graph](entry-points/context-and-source-graph.md) |  | 80 |
| [filesystem-and-integration-modules](entry-points/filesystem-and-integration-modules.md) |  | 134 |
| [hooks](entry-points/hooks.md) |  | 147 |
| [orchestrator-daemon-and-sessions](entry-points/orchestrator-daemon-and-sessions.md) |  | 270 |
| [remote-control](entry-points/remote-control.md) | RC | 96 |

### patterns

| Topic | Blurb | Lines |
| --- | --- | --- |
| [canonical-helpers](patterns/canonical-helpers.md) |  | 90 |
| [cli-process-and-conventions](patterns/cli-process-and-conventions.md) |  | 229 |
| [doctrine-cross-surface](patterns/doctrine-cross-surface.md) | Pins | 166 |
| [hook-content-stripping](patterns/hook-content-stripping.md) | Text | 123 |
| [hooks-deliver-the-answer](patterns/hooks-deliver-the-answer.md) | Hook that carries the result beats a hint naming a command; adoption figures | 37 |
| [merge-and-recovery](patterns/merge-and-recovery.md) |  | 116 |
| [orchestrator-daemon-loop](patterns/orchestrator-daemon-loop.md) | Loop | 112 |
| [remote-control](patterns/remote-control.md) | RC | 51 |
| [security-sandbox-and-hooks](patterns/security-sandbox-and-hooks.md) |  | 148 |
| [stage-daemon-channels](patterns/stage-daemon-channels.md) |  | 211 |
| [stage-lifecycle-and-verification](patterns/stage-lifecycle-and-verification.md) |  | 225 |
| [subagent-hierarchy](patterns/subagent-hierarchy.md) |  | 208 |

### conventions

| Topic | Blurb | Lines |
| --- | --- | --- |
| [code-style-and-structure](conventions/code-style-and-structure.md) |  | 295 |
| [commits](conventions/commits.md) | Format | 24 |
| [config-plan-and-gate-rules](conventions/config-plan-and-gate-rules.md) |  | 46 |
| [defect-triage](conventions/defect-triage.md) | Blocking and security defects are fixed when found, not deferred | 9 |
| [dispute-and-adjudication](conventions/dispute-and-adjudication.md) |  | 162 |
| [git-and-build-workflow](conventions/git-and-build-workflow.md) |  | 254 |
| [guidance-channels-and-plugin-scope](conventions/guidance-channels-and-plugin-scope.md) |  | 135 |
| [host-job-test-guards](conventions/host-job-test-guards.md) | macOS host-job denials, sandbox_probe guards, strict-CI skips | 84 |
| [model-and-effort-config](conventions/model-and-effort-config.md) |  | 237 |
| [plan-web](conventions/plan-web.md) |  | 265 |
| [plan-yaml-and-hooks](conventions/plan-yaml-and-hooks.md) |  | 201 |
| [web-dashboard-typography](conventions/web-dashboard-typography.md) |  | 81 |

### mistakes

| Topic | Blurb | Lines |
| --- | --- | --- |
| [adjudication-autonomy-deadlock](mistakes/adjudication-autonomy-deadlock.md) |  | 254 |
| [ambient-filesystem-trust](mistakes/ambient-filesystem-trust.md) |  | 200 |
| [briefs-and-bug-reports](mistakes/briefs-and-bug-reports.md) |  | 396 |
| [cargo-under-confinement](mistakes/cargo-under-confinement.md) | Cargo in sandboxes and confined runs: audit fetches, cold builds, Seatbelt | 100 |
| [checkout-identity](mistakes/checkout-identity.md) | Persisted checkout identity: pin path and inode, never st_dev | 13 |
| [ci-gate-rollout](mistakes/ci-gate-rollout.md) | CI gate rollout slips: untested strict gates, shared index, known-red runs | 137 |
| [ci-toolchain-and-cargo](mistakes/ci-toolchain-and-cargo.md) |  | 399 |
| [closed-pipe-panics](mistakes/closed-pipe-panics.md) | println! on a closed stdout panics a server thread; drain piped stdout in tests | 23 |
| [codex-lane-rogue-wrapper](mistakes/codex-lane-rogue-wrapper.md) |  | 207 |
| [codex-navigation](mistakes/codex-navigation.md) | Reader | 212 |
| [codex-worker-briefing](mistakes/codex-worker-briefing.md) |  | 290 |
| [completion-broker-credential](mistakes/completion-broker-credential.md) |  | 225 |
| [completion-runner-blocks](mistakes/completion-runner-blocks.md) |  | 251 |
| [completion-runtime](mistakes/completion-runtime.md) | Churn | 134 |
| [computed-values-and-hidden-couplings](mistakes/computed-values-and-hidden-couplings.md) | Values | 314 |
| [concurrency-and-locking](mistakes/concurrency-and-locking.md) |  | 227 |
| [consolidation-drift](mistakes/consolidation-drift.md) |  | 139 |
| [contract-autonomy-delivery](mistakes/contract-autonomy-delivery.md) | Bypass | 149 |
| [daemon-singleton](mistakes/daemon-singleton.md) |  | 176 |
| [detached-spawn-in-tests](mistakes/detached-spawn-in-tests.md) |  | 95 |
| [dev-install](mistakes/dev-install.md) | Daemon | 75 |
| [dispute-guards-delivery](mistakes/dispute-guards-delivery.md) | host-job hangs, parallel worker collisions, scaffold wording, hook quirks | 141 |
| [docs-root-delivery](mistakes/docs-root-delivery.md) | Docs root slips: scripted edits, rustfmt, hook dodges, probe-found move bugs | 62 |
| [doctrine-and-acceptance](mistakes/doctrine-and-acceptance.md) |  | 399 |
| [fixture-replay-waits](mistakes/fixture-replay-waits.md) | Test waits on state already held or on any answer race async writes | 25 |
| [gate-pass-reuse-delivery](mistakes/gate-pass-reuse-delivery.md) | Kept-pass invalidation, background restore, HOME race, zero-test filters | 83 |
| [hooks-macos-and-bash32](mistakes/hooks-macos-and-bash32.md) | macOS Bash 3.2 and BSD tool faults that Linux hook runs hid | 96 |
| [hooks-shell-portability](mistakes/hooks-shell-portability.md) |  | 319 |
| [host-verify-group-containment](mistakes/host-verify-group-containment.md) |  | 57 |
| [hosted-foundation-delivery](mistakes/hosted-foundation-delivery.md) | Hosted mode build: no-op web gates, contract cwd, session writes, after_stage | 134 |
| [knowledge-base-drift](mistakes/knowledge-base-drift.md) |  | 313 |
| [knowledge-cli-invariants](mistakes/knowledge-cli-invariants.md) | Rules | 241 |
| [knowledge-write-channel](mistakes/knowledge-write-channel.md) | Writes | 166 |
| [ledger-tui-rendering](mistakes/ledger-tui-rendering.md) |  | 84 |
| [live-collaboration-delivery](mistakes/live-collaboration-delivery.md) | yrs fork bugs, merge preconditions, disk base, gate and fixture traps | 73 |
| [live-state-pollution](mistakes/live-state-pollution.md) |  | 153 |
| [macos-socket-and-pty-tests](mistakes/macos-socket-and-pty-tests.md) | macOS setsockopt EINVAL after peer close; PTY 1 KiB reads in pacing tests | 45 |
| [maintainability-baseline](mistakes/maintainability-baseline.md) |  | 134 |
| [merge-cleanup-boundary](mistakes/merge-cleanup-boundary.md) |  | 244 |
| [merge-in-operator-checkout](mistakes/merge-in-operator-checkout.md) |  | 77 |
| [model-routing-delivery](mistakes/model-routing-delivery.md) | git private-index rebuild and ls-tree cwd gotchas from the index-only merge | 28 |
| [native-macos-delivery](mistakes/native-macos-delivery.md) | macOS boundary delivery slips: lint scope, pinned fields, shared TMPDIR | 67 |
| [parallel-worktree-shared-state](mistakes/parallel-worktree-shared-state.md) | Shared | 375 |
| [phantom-merges](mistakes/phantom-merges.md) | Merges | 347 |
| [pinned-literals-ledgers-and-wiring](mistakes/pinned-literals-ledgers-and-wiring.md) | Pins | 370 |
| [plan-authoring](mistakes/plan-authoring.md) |  | 394 |
| [plan-chat-test-races](mistakes/plan-chat-test-races.md) | Chat tests asserting before the publisher thread or bridge delivery | 23 |
| [plan-scope-and-owner-decisions](mistakes/plan-scope-and-owner-decisions.md) | Plan scope cuts and removals adopted without the owner's decision | 43 |
| [plan-server-delivery](mistakes/plan-server-delivery.md) | Slips | 376 |
| [plan-stats-phase-timing](mistakes/plan-stats-phase-timing.md) | Phase spans and timeline bars that ended a stage at completed_at | 13 |
| [planner-design-brainstorm](mistakes/planner-design-brainstorm.md) | Stubs | 141 |
| [planner-drafts](mistakes/planner-drafts.md) | Planner draft delete guard: empty .git above the root, fixture traps | 23 |
| [planner-findings-delivery](mistakes/planner-findings-delivery.md) | Findings page, chip, import and plan-check mistakes from the findings rethink | 103 |
| [planner-follow-ups-delivery](mistakes/planner-follow-ups-delivery.md) | Slips | 196 |
| [planner-hosted-review-delivery](mistakes/planner-hosted-review-delivery.md) | Hosted review: grant errors, scaffold gaps, brief ownership, jsdom blind spots | 103 |
| [planner-polish](mistakes/planner-polish.md) | Polish | 172 |
| [planner-redesign](mistakes/planner-redesign.md) |  | 131 |
| [planner-review-fixes](mistakes/planner-review-fixes.md) |  | 149 |
| [planner-rooms-and-reviews](mistakes/planner-rooms-and-reviews.md) | Two-mode streams, plan moves, fix lanes, lost timeouts, lazy-boundary tests | 163 |
| [planner-solo-chats](mistakes/planner-solo-chats.md) | Solo multi-chat: pins on teardown, shared atoms, split ownership, web tests | 75 |
| [planner-ui-repair](mistakes/planner-ui-repair.md) | Repair | 245 |
| [planning-sandbox-delivery](mistakes/planning-sandbox-delivery.md) |  | 98 |
| [pre-commit-hardening](mistakes/pre-commit-hardening.md) |  | 93 |
| [priority-fixes-delivery](mistakes/priority-fixes-delivery.md) | Trust anchors, routed env, state writers, retired hooks, parser sweeps | 106 |
| [push-and-ci-watch](mistakes/push-and-ci-watch.md) | Unread push results, CI watches on unpushed commits, unchecked knowledge appends | 23 |
| [redesign-briefs](mistakes/redesign-briefs.md) | Redesigns that tuned a broken mechanism or ignored an earlier implementation | 17 |
| [refactor-stragglers](mistakes/refactor-stragglers.md) |  | 371 |
| [remediation-delivery](mistakes/remediation-delivery.md) | Code-quality remediation: weak tests, test environments, orchestration slips | 53 |
| [retrieval-adoption-delivery](mistakes/retrieval-adoption-delivery.md) | Prior tests, contract fixtures, layering, size pins, prober scratch, guard rows | 91 |
| [review-continuation-verification](mistakes/review-continuation-verification.md) | Repair | 331 |
| [review-final-wave](mistakes/review-final-wave.md) |  | 200 |
| [review-integration-verification](mistakes/review-integration-verification.md) |  | 311 |
| [review-remediation-stage-practice](mistakes/review-remediation-stage-practice.md) | Stage-practice mistakes: scratch rm, cwd, fmt, gate timing, briefs | 160 |
| [review-tracker](mistakes/review-tracker.md) |  | 363 |
| [sandbox-and-settings](mistakes/sandbox-and-settings.md) |  | 390 |
| [sandbox-protected-hooks-dir](mistakes/sandbox-protected-hooks-dir.md) | Sandbox-protected hooks/ dir, inert Write() rules, hook preflight denylist | 113 |
| [sandbox-state-channels](mistakes/sandbox-state-channels.md) |  | 299 |
| [sandbox-tooling-and-network](mistakes/sandbox-tooling-and-network.md) |  | 397 |
| [schema-reuse-and-silent-skips](mistakes/schema-reuse-and-silent-skips.md) |  | 130 |
| [session-identity-env](mistakes/session-identity-env.md) | Env | 126 |
| [sessions-and-liveness](mistakes/sessions-and-liveness.md) |  | 399 |
| [shared-tree-git-stash](mistakes/shared-tree-git-stash.md) | No git stash on a tree a background subagent is still editing | 10 |
| [shell-command-matchers](mistakes/shell-command-matchers.md) |  | 325 |
| [source-graph-delivery](mistakes/source-graph-delivery.md) | Misses | 182 |
| [spawn-observer-and-group-retirement-races](mistakes/spawn-observer-and-group-retirement-races.md) | Process-wide spawn observer races; killpg missing a concurrent fork on macOS | 70 |
| [spurious-waiting-for-input](mistakes/spurious-waiting-for-input.md) | Idle | 53 |
| [stage-throughput](mistakes/stage-throughput.md) | Slow stage causes and the delivery slips of the throughput plan | 92 |
| [status-broadcast-hardening](mistakes/status-broadcast-hardening.md) | Status frame overflow, relay ticket leaks and backgrounded relayed commands | 120 |
| [store-without-consumer](mistakes/store-without-consumer.md) | Unread | 104 |
| [subagent-briefing](mistakes/subagent-briefing.md) |  | 394 |
| [subagent-liveness-and-watch](mistakes/subagent-liveness-and-watch.md) |  | 397 |
| [subagent-orchestration](mistakes/subagent-orchestration.md) | Agents | 399 |
| [test-concurrency-and-fixtures](mistakes/test-concurrency-and-fixtures.md) | Races | 396 |
| [test-sweep-and-fixture-discipline](mistakes/test-sweep-and-fixture-discipline.md) |  | 398 |
| [testing-and-lint](mistakes/testing-and-lint.md) |  | 397 |
| [tests-that-cannot-fail](mistakes/tests-that-cannot-fail.md) |  | 392 |
| [tmux-backend](mistakes/tmux-backend.md) | tmux | 176 |
| [typed-config-values-process](mistakes/typed-config-values-process.md) | Dev | 96 |
| [untrusted-value-boundaries](mistakes/untrusted-value-boundaries.md) | Trust | 252 |
| [verification-harness](mistakes/verification-harness.md) |  | 399 |
| [verification-v2-delivery](mistakes/verification-v2-delivery.md) | v2 | 396 |
| [visibility-and-reachability](mistakes/visibility-and-reachability.md) |  | 151 |
| [web-dashboard](mistakes/web-dashboard.md) | UI | 313 |
| [web-dashboard-server](mistakes/web-dashboard-server.md) | Races | 298 |
| [web-terminal](mistakes/web-terminal.md) | TTY | 173 |
| [writer-reader-address](mistakes/writer-reader-address.md) | Keys | 115 |

### concerns

| Topic | Blurb | Lines |
| --- | --- | --- |
| [agent-rule-bending-hardening](concerns/agent-rule-bending-hardening.md) |  | 337 |
| [automatic-knowledge-source-graph-followups](concerns/automatic-knowledge-source-graph-followups.md) | Gap | 68 |
| [claude-quota-poller](concerns/claude-quota-poller.md) | Claude quota poller: expired-token 401s, backoff after refresh, stale lock files | 21 |
| [code-quality-and-hook-debt](concerns/code-quality-and-hook-debt.md) | Debt | 359 |
| [codex-accounting-followups](concerns/codex-accounting-followups.md) | Proposals | 9 |
| [consolidation-followups](concerns/consolidation-followups.md) |  | 127 |
| [contract-autonomy-followups](concerns/contract-autonomy-followups.md) |  | 115 |
| [docs-root-followups](concerns/docs-root-followups.md) | Docs root: default-root callers, test gaps, symlink nits | 22 |
| [dry-run-verification-gaps](concerns/dry-run-verification-gaps.md) | Dry-run check gaps: bwrap exit 1 masks setup failure; after_stage flake cause | 15 |
| [gate-pass-reuse-followups](concerns/gate-pass-reuse-followups.md) | Open gate history, overview and guard items after the pass reuse plan | 35 |
| [global-statistics-followups](concerns/global-statistics-followups.md) | Open items of the statistics view and checks proposed for repeated mistakes | 40 |
| [hosted-foundation-followups](concerns/hosted-foundation-followups.md) | Hosted mode gaps, unverified paths, perf and proposed gate checks | 94 |
| [knowledge-cli-gaps](concerns/knowledge-cli-gaps.md) |  | 82 |
| [knowledge-retrieval-reach](concerns/knowledge-retrieval-reach.md) | Lookup guidance per agent surface, how adoption is measured, remaining gaps | 61 |
| [logic-probe-followups](concerns/logic-probe-followups.md) | Logic probe snapshot gaps, open suggestions and proposed recurrence checks | 38 |
| [loom-ask-and-read-gate](concerns/loom-ask-and-read-gate.md) |  | 106 |
| [merge-and-recovery-edge-cases](concerns/merge-and-recovery-edge-cases.md) | Edges | 99 |
| [model-routing-followups](concerns/model-routing-followups.md) | Unmeasured routing defaults, open review suggestions, recurring-slip proposals | 74 |
| [native-codex-qualification](concerns/native-codex-qualification.md) |  | 126 |
| [planner-findings-followups](concerns/planner-findings-followups.md) | Open items on the findings sort, ledger, chat opening and page | 28 |
| [planner-follow-ups-followups](concerns/planner-follow-ups-followups.md) | Planner, chat, guidance, kickoff and typed-config open follow-ups | 236 |
| [planner-hosted-review-followups](concerns/planner-hosted-review-followups.md) | Open items: presence, drafts, uploads, sandbox limits | 27 |
| [planner-live-collaboration-followups](concerns/planner-live-collaboration-followups.md) | Open items of hosted live co-editing, versions and presence | 69 |
| [planner-rooms-and-reviews-followups](concerns/planner-rooms-and-reviews-followups.md) | Rooms, reviews, inbox: unrun checks and open review suggestions | 174 |
| [planner-ui-repair-followups](concerns/planner-ui-repair-followups.md) | UI | 215 |
| [planning-document-model-followups](concerns/planning-document-model-followups.md) |  | 166 |
| [planning-session-sandbox-limits](concerns/planning-session-sandbox-limits.md) |  | 242 |
| [platform-and-commit-gaps](concerns/platform-and-commit-gaps.md) |  | 223 |
| [priority-fixes-review-suggestions](concerns/priority-fixes-review-suggestions.md) | Unimplemented reviewer suggestions from the priority-fixes plan, by area | 77 |
| [review-remediation-followups](concerns/review-remediation-followups.md) | Open review suggestions and findings left out of the remediation plan | 111 |
| [runtime-and-session-safety](concerns/runtime-and-session-safety.md) |  | 232 |
| [sandbox-and-confinement-gaps](concerns/sandbox-and-confinement-gaps.md) |  | 378 |
| [source-graph-known-gaps](concerns/source-graph-known-gaps.md) | Limits | 100 |
| [source-graph-review-backlog](concerns/source-graph-review-backlog.md) | Todo | 287 |
| [stage-exits-and-guards-followups](concerns/stage-exits-and-guards-followups.md) | Out-of-scope rows, open reviewer suggestions, proposed checks after exits plan | 80 |
| [stage-throughput-followups](concerns/stage-throughput-followups.md) | Open suggestions, gaps and proposed checks after the throughput plan | 97 |
| [state-confinement-gaps](concerns/state-confinement-gaps.md) | Open confinement gaps: caches, task outputs, macOS networking, stage cache | 79 |
| [token-accounting-and-proof-defects](concerns/token-accounting-and-proof-defects.md) |  | 295 |
| [unpassable-reachable-entries](concerns/unpassable-reachable-entries.md) | reachable entry the graph cannot satisfy: recovery, plan check, dispute route | 63 |
| [verification-gate-bugs](concerns/verification-gate-bugs.md) | Bugs: approve keeps dispute budget, stale aggregated wiring, ignored-file scan | 13 |
| [verification-v2-followups](concerns/verification-v2-followups.md) |  | 244 |
| [web-dashboard-latent-issues](concerns/web-dashboard-latent-issues.md) | UI | 100 |
| [worktree-build-cold-start](concerns/worktree-build-cold-start.md) | Cold | 121 |
