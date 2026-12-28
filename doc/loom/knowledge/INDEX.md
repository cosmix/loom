<!-- generated automatically on knowledge writes — do not edit by hand -->

# Knowledge Index

> Read this index first, then only what it points to: the section for your area in a tier-1 summary (`rg -n '^## ' <file>` lists them) and the tier-2 topics your task touches. A specific question is cheaper to pull than to read — `loom knowledge context --query "..."` returns the matching sections quoted.

## Tier 1 — Summaries

| File | Description | Lines |
| --- | --- | --- |
| [architecture.md](architecture.md) | High-level component relationships, data flow, module dependencies | 247 |
| [entry-points.md](entry-points.md) | Key files agents should read first | 106 |
| [patterns.md](patterns.md) | Architectural patterns discovered in the codebase | 208 |
| [conventions.md](conventions.md) | Coding conventions discovered in the codebase | 247 |
| [mistakes.md](mistakes.md) | Mistakes made and lessons learned - what to avoid | 250 |
| [stack.md](stack.md) | Dependencies, frameworks, and tooling used in the project | 120 |
| [concerns.md](concerns.md) | Technical debt, warnings, and issues to address | 244 |

## Tier 2 — Topics

### architecture

| Topic | Blurb | Lines |
| --- | --- | --- |
| [adjudication-lifecycle](architecture/adjudication-lifecycle.md) |  | 182 |
| [agy-boundary](architecture/agy-boundary.md) | agy login, run homes, boundary launch | 41 |
| [agy-hooks](architecture/agy-hooks.md) | agy hook keys and contract | 27 |
| [agy-quota-and-accounting](architecture/agy-quota-and-accounting.md) | agy quota, budget routing, usage, token flow | 21 |
| [agy-worker-lane](architecture/agy-worker-lane.md) | agy workers: ACP machine, supervisor, selectors | 48 |
| [check-slots](architecture/check-slots.md) | Check ceiling, exclusive, concurrency | 28 |
| [codex-concurrency](architecture/codex-concurrency.md) | Limits | 110 |
| [codex-plugin](architecture/codex-plugin.md) |  | 66 |
| [context-ceiling](architecture/context-ceiling.md) |  | 111 |
| [context-retrieval](architecture/context-retrieval.md) |  | 400 |
| [context-retrieval-corpus](architecture/context-retrieval-corpus.md) | BM25 | 178 |
| [context-retrieval-state](architecture/context-retrieval-state.md) | Layers | 265 |
| [contract-collection](architecture/contract-collection.md) |  | 132 |
| [contract-phase](architecture/contract-phase.md) | Freeze | 304 |
| [core-abstractions](architecture/core-abstractions.md) | Graph | 225 |
| [daemon-owned-commits](architecture/daemon-owned-commits.md) | How a session's disposition is proven trustworthy | 185 |
| [directory-structure](architecture/directory-structure.md) | Tree | 50 |
| [docs-root](architecture/docs-root.md) | Docs root: name rule, resolution, delivery, loom docs move | 52 |
| [execution-containment](architecture/execution-containment.md) |  | 386 |
| [global-statistics](architecture/global-statistics.md) | Statistics view: reader, routes, wire fixture | 67 |
| [hook-system](architecture/hook-system.md) |  | 395 |
| [host-git-routing](architecture/host-git-routing.md) | Which git directory each host git call is pinned to | 30 |
| [kept-pass-reuse](architecture/kept-pass-reuse.md) | Gate results record and self-starting gate | 57 |
| [knowledge-hierarchy](architecture/knowledge-hierarchy.md) | KB fs | 324 |
| [memory-spool](architecture/memory-spool.md) |  | 211 |
| [merge-flow](architecture/merge-flow.md) |  | 206 |
| [native-subagents](architecture/native-subagents.md) | Subagent gate, probe, tokens | 45 |
| [orchestrator-loop](architecture/orchestrator-loop.md) | Ticks | 196 |
| [plan-lifecycle-and-fields](architecture/plan-lifecycle-and-fields.md) |  | 392 |
| [plan-server](architecture/plan-server.md) | Chat | 302 |
| [planner-drafts-and-uploads-hardening](architecture/planner-drafts-and-uploads-hardening.md) | Draft landing, upload staging | 24 |
| [planner-feature-screens](architecture/planner-feature-screens.md) | Spine | 113 |
| [planner-findings-selection-and-import](architecture/planner-findings-selection-and-import.md) | Findings ledger and import | 77 |
| [planner-hosted-mode](architecture/planner-hosted-mode.md) | loom plan --hosted: identity, roles, access, stop | 197 |
| [planner-live-collaboration](architecture/planner-live-collaboration.md) | Live co-editing, disk merge, versions | 97 |
| [planner-presence-and-people](architecture/planner-presence-and-people.md) | Presence and people UI | 50 |
| [planner-room-panel-and-inbox-ui](architecture/planner-room-panel-and-inbox-ui.md) | Room composer, guide, inbox UI | 34 |
| [planner-rooms-and-reviews](architecture/planner-rooms-and-reviews.md) | Chat rooms, comments, reviews, inbox | 293 |
| [planner-web-shell](architecture/planner-web-shell.md) | Shell | 170 |
| [planning-document-model](architecture/planning-document-model.md) | Docs | 305 |
| [planning-session-bridge](architecture/planning-session-bridge.md) |  | 386 |
| [planning-session-sandbox](architecture/planning-session-sandbox.md) |  | 201 |
| [planning-trace](architecture/planning-trace.md) |  | 135 |
| [read-gate](architecture/read-gate.md) |  | 221 |
| [remote-control](architecture/remote-control.md) |  | 84 |
| [run-handoff](architecture/run-handoff.md) |  | 52 |
| [security-and-isolation](architecture/security-and-isolation.md) | Deny | 209 |
| [sensitive-files](architecture/sensitive-files.md) | Secret files: guard, mask, override | 34 |
| [signal-generation](architecture/signal-generation.md) |  | 275 |
| [skill-catalog](architecture/skill-catalog.md) |  | 191 |
| [source-graph](architecture/source-graph.md) |  | 389 |
| [source-graph-build](architecture/source-graph-build.md) |  | 142 |
| [source-graph-resolution](architecture/source-graph-resolution.md) |  | 279 |
| [stage-build-cache](architecture/stage-build-cache.md) | Per-stage cache root: env, seeds, sockets, read roots | 114 |
| [stage-exit-recording](architecture/stage-exit-recording.md) | Stage exit records | 45 |
| [stats-export](architecture/stats-export.md) | Export: closed label sets | 12 |
| [status-data-model](architecture/status-data-model.md) | Fields | 271 |
| [summary-store](architecture/summary-store.md) |  | 352 |
| [target-guard](architecture/target-guard.md) | Tip | 178 |
| [terminal-backends](architecture/terminal-backends.md) |  | 198 |
| [test-jobs](architecture/test-jobs.md) | loom test host jobs | 25 |
| [test-runner-adapters](architecture/test-runner-adapters.md) | Failed-test parsers, unproven mark | 35 |
| [token-accounting-and-receipts](architecture/token-accounting-and-receipts.md) | Ledger | 268 |
| [unit-admission](architecture/unit-admission.md) | Limits, placement, throttles | 55 |
| [unit-scheduler](architecture/unit-scheduler.md) | Unit queue, claims, tick, checks | 80 |
| [usage-evidence](architecture/usage-evidence.md) |  | 265 |
| [verification-v2-gates](architecture/verification-v2-gates.md) | Gates | 369 |
| [web-dashboard](architecture/web-dashboard.md) | Web | 147 |
| [web-terminal](architecture/web-terminal.md) |  | 199 |

### entry-points

| Topic | Blurb | Lines |
| --- | --- | --- |
| [cli-and-plan-pipeline](entry-points/cli-and-plan-pipeline.md) | CLI | 196 |
| [context-and-source-graph](entry-points/context-and-source-graph.md) |  | 80 |
| [filesystem-and-integration-modules](entry-points/filesystem-and-integration-modules.md) |  | 134 |
| [hooks](entry-points/hooks.md) |  | 140 |
| [orchestrator-daemon-and-sessions](entry-points/orchestrator-daemon-and-sessions.md) |  | 258 |
| [remote-control](entry-points/remote-control.md) | RC | 96 |

### patterns

| Topic | Blurb | Lines |
| --- | --- | --- |
| [canonical-helpers](patterns/canonical-helpers.md) |  | 90 |
| [cli-process-and-conventions](patterns/cli-process-and-conventions.md) |  | 225 |
| [doctrine-cross-surface](patterns/doctrine-cross-surface.md) | Pins | 153 |
| [hook-content-stripping](patterns/hook-content-stripping.md) | Text | 123 |
| [hooks-deliver-the-answer](patterns/hooks-deliver-the-answer.md) | A hook that carries the result beats a hint | 37 |
| [merge-and-recovery](patterns/merge-and-recovery.md) |  | 116 |
| [orchestrator-daemon-loop](patterns/orchestrator-daemon-loop.md) | Loop | 112 |
| [remote-control](patterns/remote-control.md) | RC | 51 |
| [security-sandbox-and-hooks](patterns/security-sandbox-and-hooks.md) |  | 148 |
| [stage-daemon-channels](patterns/stage-daemon-channels.md) |  | 215 |
| [stage-lifecycle-and-verification](patterns/stage-lifecycle-and-verification.md) |  | 228 |
| [subagent-hierarchy](patterns/subagent-hierarchy.md) |  | 194 |

### conventions

| Topic | Blurb | Lines |
| --- | --- | --- |
| [code-style-and-structure](conventions/code-style-and-structure.md) |  | 295 |
| [commits](conventions/commits.md) | Format | 24 |
| [config-plan-and-gate-rules](conventions/config-plan-and-gate-rules.md) |  | 54 |
| [defect-triage](conventions/defect-triage.md) | Blocking and security defects are fixed when found, not deferred | 9 |
| [dispute-and-adjudication](conventions/dispute-and-adjudication.md) |  | 155 |
| [git-and-build-workflow](conventions/git-and-build-workflow.md) |  | 276 |
| [guidance-channels-and-plugin-scope](conventions/guidance-channels-and-plugin-scope.md) |  | 149 |
| [host-job-test-guards](conventions/host-job-test-guards.md) | macOS host-job denials, sandbox_probe guards, strict-CI skips | 83 |
| [model-and-effort-config](conventions/model-and-effort-config.md) |  | 238 |
| [plan-web](conventions/plan-web.md) |  | 265 |
| [plan-yaml-and-hooks](conventions/plan-yaml-and-hooks.md) |  | 209 |
| [web-dashboard-typography](conventions/web-dashboard-typography.md) |  | 85 |

### mistakes

| Topic | Blurb | Lines |
| --- | --- | --- |
| [adjudication-autonomy-deadlock](mistakes/adjudication-autonomy-deadlock.md) |  | 254 |
| [agy-support-delivery](mistakes/agy-support-delivery.md) | agy plan slips: sed, web/dist, waits, briefs | 73 |
| [ambient-filesystem-trust](mistakes/ambient-filesystem-trust.md) |  | 200 |
| [briefs-and-bug-reports](mistakes/briefs-and-bug-reports.md) |  | 396 |
| [cargo-under-confinement](mistakes/cargo-under-confinement.md) | Cargo in sandboxes: audit fetches, cold builds, Seatbelt | 100 |
| [checkout-identity](mistakes/checkout-identity.md) | Pin path and inode, never st_dev | 13 |
| [ci-gate-rollout](mistakes/ci-gate-rollout.md) | CI gate rollout slips: untested gates, known-red runs | 174 |
| [ci-toolchain-and-cargo](mistakes/ci-toolchain-and-cargo.md) |  | 399 |
| [closed-pipe-panics](mistakes/closed-pipe-panics.md) | println! on a closed stdout panics | 23 |
| [codex-lane-rogue-wrapper](mistakes/codex-lane-rogue-wrapper.md) |  | 207 |
| [codex-navigation](mistakes/codex-navigation.md) | Reader | 212 |
| [codex-worker-briefing](mistakes/codex-worker-briefing.md) |  | 290 |
| [compiled-plans-delivery](mistakes/compiled-plans-delivery.md) | Units, freeze, guard | 105 |
| [completion-broker-credential](mistakes/completion-broker-credential.md) |  | 225 |
| [completion-runner-blocks](mistakes/completion-runner-blocks.md) |  | 251 |
| [completion-runtime](mistakes/completion-runtime.md) | Churn | 134 |
| [computed-values-and-hidden-couplings](mistakes/computed-values-and-hidden-couplings.md) | Values | 314 |
| [concurrency-and-locking](mistakes/concurrency-and-locking.md) |  | 227 |
| [consolidation-drift](mistakes/consolidation-drift.md) |  | 139 |
| [contract-autonomy-delivery](mistakes/contract-autonomy-delivery.md) | Bypass | 149 |
| [daemon-singleton](mistakes/daemon-singleton.md) |  | 176 |
| [detached-spawn-in-tests](mistakes/detached-spawn-in-tests.md) |  | 156 |
| [dev-install](mistakes/dev-install.md) | Daemon | 75 |
| [dispute-guards-delivery](mistakes/dispute-guards-delivery.md) | Host-job hangs, worker collisions, hooks | 141 |
| [docs-root-delivery](mistakes/docs-root-delivery.md) | Docs root slips: scripted edits, rustfmt, hook dodges | 62 |
| [doctrine-and-acceptance](mistakes/doctrine-and-acceptance.md) |  | 400 |
| [failed-test-parsers](mistakes/failed-test-parsers.md) | Partial runs read as complete | 13 |
| [fixture-replay-waits](mistakes/fixture-replay-waits.md) | Test waits that race async writes | 25 |
| [gate-pass-reuse-delivery](mistakes/gate-pass-reuse-delivery.md) | State invalidation, restore, HOME race, zero-test filters | 83 |
| [hooks-macos-and-bash32](mistakes/hooks-macos-and-bash32.md) | macOS Bash 3.2 and BSD tool faults | 96 |
| [hooks-shell-portability](mistakes/hooks-shell-portability.md) |  | 329 |
| [host-verify-group-containment](mistakes/host-verify-group-containment.md) |  | 57 |
| [hosted-foundation-delivery](mistakes/hosted-foundation-delivery.md) | Hosted mode build: no-op web gates, cwd, session writes | 144 |
| [knowledge-base-drift](mistakes/knowledge-base-drift.md) |  | 313 |
| [knowledge-cli-invariants](mistakes/knowledge-cli-invariants.md) | Rules | 241 |
| [knowledge-write-channel](mistakes/knowledge-write-channel.md) | Writes | 166 |
| [ledger-tui-rendering](mistakes/ledger-tui-rendering.md) |  | 84 |
| [live-collaboration-delivery](mistakes/live-collaboration-delivery.md) | yrs fork, merge, fixture traps | 73 |
| [live-state-pollution](mistakes/live-state-pollution.md) |  | 153 |
| [macos-socket-and-pty-tests](mistakes/macos-socket-and-pty-tests.md) | macOS socket, PTY and /bin/true traps | 65 |
| [maintainability-baseline](mistakes/maintainability-baseline.md) |  | 134 |
| [merge-cleanup-boundary](mistakes/merge-cleanup-boundary.md) |  | 244 |
| [merge-in-operator-checkout](mistakes/merge-in-operator-checkout.md) |  | 77 |
| [model-routing-delivery](mistakes/model-routing-delivery.md) | git private-index rebuild and ls-tree cwd gotchas | 28 |
| [native-macos-delivery](mistakes/native-macos-delivery.md) | macOS boundary delivery slips | 77 |
| [parallel-worktree-shared-state](mistakes/parallel-worktree-shared-state.md) | Shared | 375 |
| [phantom-merges](mistakes/phantom-merges.md) | Merges | 347 |
| [pinned-literals-ledgers-and-wiring](mistakes/pinned-literals-ledgers-and-wiring.md) | Pins | 370 |
| [plan-authoring](mistakes/plan-authoring.md) |  | 394 |
| [plan-chat-test-races](mistakes/plan-chat-test-races.md) | Chat tests asserting before delivery | 43 |
| [plan-scope-and-owner-decisions](mistakes/plan-scope-and-owner-decisions.md) | Scope cuts without the owner | 183 |
| [plan-server-delivery](mistakes/plan-server-delivery.md) | Slips | 376 |
| [plan-stats-phase-timing](mistakes/plan-stats-phase-timing.md) | Timeline ended early | 13 |
| [planner-design-brainstorm](mistakes/planner-design-brainstorm.md) | Stubs | 141 |
| [planner-drafts](mistakes/planner-drafts.md) | Draft delete guard and fixture traps | 23 |
| [planner-findings-delivery](mistakes/planner-findings-delivery.md) | Findings page, chip, import and plan-check mistakes | 103 |
| [planner-follow-ups-delivery](mistakes/planner-follow-ups-delivery.md) | Slips | 196 |
| [planner-hosted-review-delivery](mistakes/planner-hosted-review-delivery.md) | Grant errors, scaffold gaps, briefs | 113 |
| [planner-polish](mistakes/planner-polish.md) | Polish | 172 |
| [planner-redesign](mistakes/planner-redesign.md) |  | 131 |
| [planner-review-fixes](mistakes/planner-review-fixes.md) |  | 149 |
| [planner-rooms-and-reviews](mistakes/planner-rooms-and-reviews.md) | Streams, plan moves, fix lanes | 163 |
| [planner-solo-chats](mistakes/planner-solo-chats.md) | Solo multi-chat: pins, shared atoms, web tests | 85 |
| [planner-ui-repair](mistakes/planner-ui-repair.md) | Repair | 245 |
| [planning-sandbox-delivery](mistakes/planning-sandbox-delivery.md) |  | 98 |
| [pre-commit-hardening](mistakes/pre-commit-hardening.md) |  | 93 |
| [priority-fixes-delivery](mistakes/priority-fixes-delivery.md) | Trust anchors, routed env, hooks | 106 |
| [push-and-ci-watch](mistakes/push-and-ci-watch.md) | Unread push results and CI watches | 23 |
| [redesign-briefs](mistakes/redesign-briefs.md) | Redesigns that tuned a broken mechanism | 67 |
| [refactor-stragglers](mistakes/refactor-stragglers.md) |  | 371 |
| [release-process](mistakes/release-process.md) | A later push cancelled release CI | 13 |
| [remediation-delivery](mistakes/remediation-delivery.md) | Remediation: weak tests, test environments, slips | 53 |
| [retrieval-adoption-delivery](mistakes/retrieval-adoption-delivery.md) | Tests, fixtures, pins, guard rows | 91 |
| [review-continuation-verification](mistakes/review-continuation-verification.md) | Repair | 331 |
| [review-final-wave](mistakes/review-final-wave.md) |  | 200 |
| [review-integration-verification](mistakes/review-integration-verification.md) | Review integration | 331 |
| [review-remediation-stage-practice](mistakes/review-remediation-stage-practice.md) | Stage practice: scratch, cwd, fmt, briefs | 160 |
| [review-tracker](mistakes/review-tracker.md) |  | 363 |
| [sandbox-and-settings](mistakes/sandbox-and-settings.md) |  | 400 |
| [sandbox-protected-hooks-dir](mistakes/sandbox-protected-hooks-dir.md) | Protected hooks/ dir, inert Write() rules | 113 |
| [sandbox-state-channels](mistakes/sandbox-state-channels.md) |  | 299 |
| [sandbox-tooling-and-network](mistakes/sandbox-tooling-and-network.md) |  | 397 |
| [schema-reuse-and-silent-skips](mistakes/schema-reuse-and-silent-skips.md) |  | 150 |
| [session-identity-env](mistakes/session-identity-env.md) | Env | 126 |
| [sessions-and-liveness](mistakes/sessions-and-liveness.md) |  | 389 |
| [shared-tree-git-stash](mistakes/shared-tree-git-stash.md) | No git stash beside a live subagent | 20 |
| [shell-command-matchers](mistakes/shell-command-matchers.md) |  | 325 |
| [source-graph-delivery](mistakes/source-graph-delivery.md) | Misses | 182 |
| [spawn-observer-and-group-retirement-races](mistakes/spawn-observer-and-group-retirement-races.md) | Spawn observer races | 70 |
| [spurious-waiting-for-input](mistakes/spurious-waiting-for-input.md) | Idle | 53 |
| [stage-throughput](mistakes/stage-throughput.md) | Slow stages and delivery slips | 182 |
| [stall-reports](mistakes/stall-reports.md) | False stall alarms | 23 |
| [status-broadcast-hardening](mistakes/status-broadcast-hardening.md) | Status frame overflow, relay ticket leaks | 120 |
| [store-without-consumer](mistakes/store-without-consumer.md) | Unread | 104 |
| [subagent-briefing](mistakes/subagent-briefing.md) |  | 394 |
| [subagent-liveness-and-watch](mistakes/subagent-liveness-and-watch.md) |  | 397 |
| [subagent-orchestration](mistakes/subagent-orchestration.md) | Agents | 399 |
| [tail-and-shape-delivery](mistakes/tail-and-shape-delivery.md) | Stage tail cost and unsafe rerun | 53 |
| [test-concurrency-and-fixtures](mistakes/test-concurrency-and-fixtures.md) | Races | 396 |
| [test-sweep-and-fixture-discipline](mistakes/test-sweep-and-fixture-discipline.md) | Test sweeps and fixtures | 398 |
| [testing-and-lint](mistakes/testing-and-lint.md) |  | 397 |
| [tests-that-cannot-fail](mistakes/tests-that-cannot-fail.md) |  | 392 |
| [tmux-backend](mistakes/tmux-backend.md) | tmux | 176 |
| [top-concerns-delivery](mistakes/top-concerns-delivery.md) | Resolver contracts, crate-name binding, gate and contract slips | 83 |
| [typed-config-values-process](mistakes/typed-config-values-process.md) | Dev | 106 |
| [untrusted-value-boundaries](mistakes/untrusted-value-boundaries.md) | Trust | 252 |
| [verification-core-delivery](mistakes/verification-core-delivery.md) | Slots, holds, test jobs | 74 |
| [verification-harness](mistakes/verification-harness.md) |  | 399 |
| [verification-v2-delivery](mistakes/verification-v2-delivery.md) | v2 | 396 |
| [visibility-and-reachability](mistakes/visibility-and-reachability.md) |  | 151 |
| [web-dashboard](mistakes/web-dashboard.md) | UI | 397 |
| [web-dashboard-server](mistakes/web-dashboard-server.md) | Races | 298 |
| [web-terminal](mistakes/web-terminal.md) | TTY | 173 |
| [writer-reader-address](mistakes/writer-reader-address.md) | Keys | 115 |

### concerns

| Topic | Blurb | Lines |
| --- | --- | --- |
| [agent-rule-bending-hardening](concerns/agent-rule-bending-hardening.md) |  | 323 |
| [automatic-knowledge-source-graph-followups](concerns/automatic-knowledge-source-graph-followups.md) | Gap | 68 |
| [code-quality-and-hook-debt](concerns/code-quality-and-hook-debt.md) | Debt | 353 |
| [codex-accounting-followups](concerns/codex-accounting-followups.md) | Proposals | 9 |
| [compiled-plans-followups](concerns/compiled-plans-followups.md) | Units, freeze, guard limits | 52 |
| [consolidation-followups](concerns/consolidation-followups.md) |  | 124 |
| [contract-autonomy-followups](concerns/contract-autonomy-followups.md) |  | 115 |
| [docs-root-followups](concerns/docs-root-followups.md) | Docs root: default-root callers, test gaps, symlink nits | 22 |
| [dry-run-verification-gaps](concerns/dry-run-verification-gaps.md) | Dry-run check gaps: bwrap exit 1, after_stage flake | 15 |
| [gate-pass-reuse-followups](concerns/gate-pass-reuse-followups.md) | Open gate history, overview and guard items | 34 |
| [global-statistics-followups](concerns/global-statistics-followups.md) | Statistics view: open items | 40 |
| [hosted-foundation-followups](concerns/hosted-foundation-followups.md) | Hosted mode gaps | 87 |
| [knowledge-cli-gaps](concerns/knowledge-cli-gaps.md) |  | 82 |
| [knowledge-retrieval-reach](concerns/knowledge-retrieval-reach.md) | Lookup guidance per surface, adoption, gaps | 61 |
| [logic-probe-followups](concerns/logic-probe-followups.md) | Logic probe gaps and proposed checks | 38 |
| [loom-ask-and-read-gate](concerns/loom-ask-and-read-gate.md) |  | 104 |
| [merge-and-recovery-edge-cases](concerns/merge-and-recovery-edge-cases.md) | Edges | 76 |
| [model-routing-followups](concerns/model-routing-followups.md) | Unmeasured routing defaults and open suggestions | 70 |
| [native-agy-qualification](concerns/native-agy-qualification.md) | agy unmeasured behaviour, exposure, checklist | 85 |
| [native-codex-qualification](concerns/native-codex-qualification.md) |  | 136 |
| [planner-findings-followups](concerns/planner-findings-followups.md) | Findings page open items | 28 |
| [planner-follow-ups-followups](concerns/planner-follow-ups-followups.md) | Planner and config follow-ups | 235 |
| [planner-hosted-review-followups](concerns/planner-hosted-review-followups.md) | Presence, drafts, uploads, sandbox | 27 |
| [planner-live-collaboration-followups](concerns/planner-live-collaboration-followups.md) | Live co-editing: open items | 69 |
| [planner-rooms-and-reviews-followups](concerns/planner-rooms-and-reviews-followups.md) | Unrun checks, open review items | 174 |
| [planner-ui-repair-followups](concerns/planner-ui-repair-followups.md) | UI | 215 |
| [planning-document-model-followups](concerns/planning-document-model-followups.md) |  | 166 |
| [planning-session-sandbox-limits](concerns/planning-session-sandbox-limits.md) |  | 242 |
| [platform-and-commit-gaps](concerns/platform-and-commit-gaps.md) |  | 231 |
| [priority-fixes-review-suggestions](concerns/priority-fixes-review-suggestions.md) | Priority-fixes: open suggestions | 77 |
| [rebuild-cleanup-followups](concerns/rebuild-cleanup-followups.md) | Cleanup leftovers | 50 |
| [review-remediation-followups](concerns/review-remediation-followups.md) | Remediation: open findings | 109 |
| [runtime-and-session-safety](concerns/runtime-and-session-safety.md) |  | 227 |
| [sandbox-and-confinement-gaps](concerns/sandbox-and-confinement-gaps.md) |  | 380 |
| [source-graph-known-gaps](concerns/source-graph-known-gaps.md) | Limits | 120 |
| [source-graph-review-backlog](concerns/source-graph-review-backlog.md) | Todo | 272 |
| [stage-cache-tool-gaps](concerns/stage-cache-tool-gaps.md) | Tools the stage cache cannot redirect, and what still fails for them | 80 |
| [stage-exits-and-guards-followups](concerns/stage-exits-and-guards-followups.md) | Exits plan: open items | 79 |
| [stage-throughput-followups](concerns/stage-throughput-followups.md) | Open gaps and proposed checks | 59 |
| [state-confinement-gaps](concerns/state-confinement-gaps.md) | Open confinement gaps | 77 |
| [tail-and-shape-followups](concerns/tail-and-shape-followups.md) | Open gate and dispute limits | 51 |
| [token-accounting-and-proof-defects](concerns/token-accounting-and-proof-defects.md) |  | 294 |
| [top-concerns-followups](concerns/top-concerns-followups.md) | Open items from the top-concerns plan | 79 |
| [verification-v2-followups](concerns/verification-v2-followups.md) |  | 251 |
| [web-dashboard-latent-issues](concerns/web-dashboard-latent-issues.md) | UI | 94 |
| [worktree-build-cold-start](concerns/worktree-build-cold-start.md) | Cold | 127 |
