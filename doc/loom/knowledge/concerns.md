# Concerns & Technical Debt

> Debt and open issues
> Every section here must be an OPEN concern. When one is resolved, DELETE it — do not strike the
> heading and leave the body, which is how eleven dead entries accumulated before 2026-08-26. Git
> history keeps the record and [mistakes.md](mistakes.md) keeps the lesson. If a resolved concern
> leaves a genuine residual, keep only the residual, under a plain heading.
>
> **Related files:** [mistakes.md](mistakes.md) for lessons learned, [architecture.md](architecture.md) for context.

## Architecture Concerns

The recovery sync can force a finished `ExecutionGraph` node back to `WaitingForDeps`. See [Code Quality and Hook Debt](concerns/code-quality-and-hook-debt.md).

### Layering Violations

Lower layers import from higher ones. Each edge was checked against the tree (the HMAC helpers moved to `utils/hmac.rs`, and `git` no longer imports `orchestrator`); the full list, with the module cycles, is in [Core Abstractions](architecture/core-abstractions.md#layering-violations-known-issues).

- daemon calls commands: `loom/src/daemon/server/client.rs::authorize_preface` (`fs::admin_proof::verify_and_consume_admin_proof`)
- orchestrator calls commands: `loom/src/orchestrator/core/coherence.rs::begin_scheduling_pass` (`commands::stage::complete::strip_privileged_env_for_runtime`) and `loom/src/orchestrator/skip.rs::skip_stage` (`native_worker::gate::ensure_no_native_workers`)
- models imports plan, git and fs: `models/stage/{types,checks,methods}.rs` and `models/dispute_criterion.rs` (`plan`), `models/stage/merge_block.rs` (`git`), `models/stage/sandbox_config.rs` (`fs::permissions`)

## Code Quality Concerns

### Oversized Rust Units Remain Controlled Debt

`loom/maintainability-baseline.txt` and `loom/tests/maintainability.rs` track exact Rust size exceptions and reject growth or stale entries; they do not establish universal compliance. Several shell hook owners also exceed the repository's 400-line limit.

Extension-to-language lookup is shared; project manifest detection still has competing registries. The subagent verification hook uses a private command-position scanner, while its stage-type exemption scans whole Markdown. Remote hooks ship through the embedded binary's `install-assets` command.

→ [Code Quality and Hook Debt](concerns/code-quality-and-hook-debt.md)

### Hook False-Positive Plan Follow-Ups

Three shell hooks exceed 400 lines and the built-in guards have known gaps. Several shell guards and the codex lane record no blocks. The scratch-repo exemption reads repository state at hook time, and several tokenizer and resolver gaps remain (backslash-newline, `function`/`coproc`, logical `..`, `HOME`).
→ [Hook False-Positive Plan Follow-Ups](concerns/code-quality-and-hook-debt.md#hook-false-positive-plan-follow-ups)

## Automatic-Knowledge Plan Followups

Three open items: one production-dead `KnowledgeDir` method (`read_target`), a
writer/reader plan-key normalisation mismatch, and a `LOOM_PERMISSIONS_WORKTREE` constant with no non-test consumer.
Refresh source reads are bounded (`SourceRead` hashes through a fixed 16 KiB buffer and retains at most
`MAX_EXTRACTED_FILE_BYTES`); source windows read through a separate path that needs its own bound audit. The topic also
covers natural-language queries that corpus stopwording empties.

Full detail: [automatic-knowledge-source-graph-followups.md](concerns/automatic-knowledge-source-graph-followups.md).

## Tier-1 Knowledge Housekeeping Backlog

`loom knowledge check --strict` enforces the tier-1 limits (250 lines per file, 40 per section), the tier-2 limits (400 per file, 80 per section), resolvable source references and a byte budget on `INDEX.md` (`MAX_INDEX_BYTES` = 24,576, `loom/src/fs/knowledge/catalog/size.rs`). `INDEX.md` is under that budget, and the gate is `loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt`; every new topic adds an INDEX row, so keep blurbs short.
What remains of the CLI's own rough edges: `replace-section`'s CRLF/trailing-blank-line quirks, `update`'s stdin-vs-inline trim mismatch, no blurb flag on `update`, and no in-place heading rename (delete-section plus update is the workaround).

→ [Knowledge CLI Gaps](concerns/knowledge-cli-gaps.md)

## Web Dashboard Latent Issues

Four issues reviewed and deliberately left unchanged in `loom/src/commands/status/web/`: a mutex-poisoning cascade risk, a cosmetic `GET /ws` status-code mismatch, an inherited partial-frame truncation risk shared with the TUI, and a left-in-place bundle-size warning. Detail: [concerns/web-dashboard-latent-issues.md](concerns/web-dashboard-latent-issues.md).

## Markdown Lint Blocks Only at Push

`loom/.githooks/pre-commit:72` runs `markdownlint-cli2 --fix` and ignores its exit status (it warns only when `bunx`
cannot run), so an error `--fix` cannot repair, such as a table row missing a cell (MD055/MD056), commits silently;
`pre-push:78` blocks it. Lint new markdown with `bunx markdownlint-cli2 <files>` before committing.

## Source Graph Limits and Review Backlog

The graph states what it cannot see: C/C++ macros and templates, reflection and dynamic dispatch, JavaScript
`#private` members, Ruby bare calls, inherited members, and Kotlin, Swift and shell (not supported). Open decisions:
the storage engine waits on warm `--timings` data, the agent-task comparison and `scripts/retrieval-ab` have not been
run, and the labelled corpora enter loom's own graph because `EXCLUDED_ROOTS` matches only a first path segment. About
150 small reviewer suggestions are grouped by area in the backlog. A `reachable` entry the graph cannot connect
(usually `from: main`) parks its stage for an operator; a plan-time check and a dispute route are specified, unbuilt.

→ [Source Graph Known Gaps](concerns/source-graph-known-gaps.md), [Source Graph Review Backlog](concerns/source-graph-review-backlog.md), [Unpassable Reachable Entries](concerns/unpassable-reachable-entries.md)

## Platform, Commit-Relay and Stall Gaps

Remaining platform/runtime questions include live macOS branch coverage, process limits on hook tests, full daemon re-exec coverage, the filtered session environment, which drops Bedrock, Vertex and Foundry sign-in variables, synchronous commit and login-probe costs, merge-side authorization, and status/watch evidence. Hook stdin reads use the portable bounded helper; separate direct-command timeout fallbacks remain. A dedicated Linux capsule step requires sandbox availability, while general test jobs can still skip capability-gated cases. Open items on the busy line and `busy::while_busy` are in [Busy Status Follow-Ups](concerns/platform-and-commit-gaps.md#busy-status-follow-ups). The macOS lib test build swaps on the 7 GB runner, so the macOS suites run nightly: [CI macOS Test Build Time](concerns/worktree-build-cold-start.md#the-lib-test-crates-rustc-needs-more-memory-than-the-macos-runner-has).

→ [Platform and Commit Gaps](concerns/platform-and-commit-gaps.md)

## Token Accounting Follow-Ups

Open follow-ups from the token-accounting plans: git and bounded-runner hygiene, worker-brief compaction, and the unimplemented reviewer suggestions of the delivery-truth and usage-evidence plans.

→ [Token Accounting Follow-Ups](concerns/token-accounting-and-proof-defects.md). Token flow limits, hardening and structure: [Token Flow Gaps](concerns/token-accounting-and-proof-defects.md#token-flow-gaps). Proposed checks and web build warnings: [Codex Accounting Follow-Ups](concerns/codex-accounting-followups.md).

## `loom ask` and Read Gate Concerns

`loom ask` has no evaluation and no isolation probe yet, and its Codex lane is experimental, so no agent, skill, hook or doctrine text may tell an agent to use it until the evaluation and the replays pass. The read gate ships on by default with no replay behind it. Also the unimplemented reviewer suggestions for both, and proposed guards for two recurring mistakes.

→ [`loom ask` and Read Gate Concerns](concerns/loom-ask-and-read-gate.md)

## Host-Verification Review Suggestions

Open and fixed reviewer findings on the host-verification code, one bullet per defect with its file:line. The open ones cover the apply and recovery path, criteria confinement, observer git discovery, and skill and reference text that still describes the session sandbox as the criteria environment.

→ [Host-Verification Review Suggestions](concerns/source-graph-review-backlog.md); dispute-guard and host-job test follow-ups: [dispute-guards-followups](concerns/contract-autonomy-followups.md#dispute-guards-open-follow-ups), [Host-Job Test Gaps](concerns/sandbox-and-confinement-gaps.md#host-job-test-gaps)

## Pressure Gaps

`loom pressure`'s real-invocation smokes are manual-only, its dry-run argv is not shell-quoted, repo-root resolution is duplicated, Claude steps have no timeout and the marker command is the only completion route. [Run-lane backlog](concerns/runtime-and-session-safety.md#run-lane-backlog-server); [fallback items](concerns/runtime-and-session-safety.md#pressure-fallback-open-items).

## Deferred Worktree Cleanup Has Two Residual Edge Cases

Two residuals in worktree cleanup: daemon cleanup can still race SessionEnd hooks during the short
SIGTERM teardown window, and manual `loom stage complete` with no daemon running defers cleanup
until the next recovery pass or an explicit `loom worktree remove`.

## Guard Hooks: Four Design Questions Deliberately Left Open

The adversarial review of the guard hooks left four behaviours unpatched pending a spec decision (the
deny threshold, ledger TSV atomicity, `loom_deny_enabled`'s line-oriented match, an unreachable
`poll-guard` branch). The entry also covers the wider runtime/session cluster: tmux-warning false
failures, live overview-attach panes, the unreaped viewer socket, path-swap races, `loom attach`'s
stage-bound lifetime, startup-only orphan adoption, `get_work_dir()`'s substring trust, and
process-global cwd mutation in memory tests.

→ [Runtime and Session Safety](concerns/runtime-and-session-safety.md)

## State Confinement Gaps [DETAILED]

Shared package-manager caches stay session-writable, so a stage can edit an extracted crate's
`build.rs` that the operator's next host build runs.

→ [State Confinement Gaps](concerns/state-confinement-gaps.md)

## Agent Rule-Bending Hardening

The OS sandbox, attached session capsule and daemon ancestry checks carry authority; hook command matching is best effort. Remaining questions concern broad Git and cache write grants, native file-tool credential coverage, live enforcement probes and knowledge-result validation. The authoritative merge-stage control-path gate fails closed on a diff error; the early orchestrator filter can defer to it.

→ [Agent Rule-Bending Hardening](concerns/agent-rule-bending-hardening.md)

## Typed Config Values: Known Gaps

Accepted limitations and test-coverage gaps in the typed config read-path (TUI control-char stripping, no non-interactive unset, an untagged-enum wire limitation, a TUI test gap). See [Typed Config Values: Known Gaps](concerns/planner-follow-ups-followups.md#typed-config-values-known-gaps).

## Verification v2 Follow-Ups

Nine of the 23 test-runner adapters (cargo-nextest, gradle, maven, sbt, rspec, phpunit, pest, swift-test, mix-test) have
fixtures written from documented output, not captured runs, so their parsers are unproven. Adapter gaps, contract-phase
gaps, duplicated helpers, provision and environment-lint gaps, gate and dispute backlog: [verification-v2-followups](concerns/verification-v2-followups.md). Contract chain-check blind spots, freeze-refusal filing, verdict and briefing gaps, test gaps and the relayed-command background hook proposal: [contract-autonomy-followups](concerns/contract-autonomy-followups.md). Units, claims, contract writer, freeze, guard and merge limits: [compiled-plans-followups](concerns/compiled-plans-followups.md).

## Merge Path and Recovery Gaps

The merge/recovery edge cases: `loom stage merge`'s worktree-cwd requirement, a git-error-as-unverified
revert path, the `BranchMissing` phantom-merge risk, `retry --force` racing orphan-recovery, the completion-broker's
post-transition nonce-burn ordering, the attribution code that has nothing left to attribute, the
`update-ref` window,
`human-review --force-complete` requiring no operator proof by design, a
newline inside a refused fast-forward path, and a loom gate error that parks a stage with no self-recovery (no
dispute covers loom's own gates, a deliberate block is never retried; proposed: a could-not-evaluate gate result),
and a merge held by uncommitted edits in the main checkout, which waits for an operator with no escalation
(proposed: auto-land non-colliding hunks, or alert on a long hold).

→ [Merge and Recovery Edge Cases](concerns/merge-and-recovery-edge-cases.md)

## Sandbox Denial Is Unproven End to End

CI proves selected emitted capsule denies under bubblewrap; it does not exercise a credentialed Claude Code session or every native tool route. The srt stand-in emulates the linked-worktree common-directory grant and built-in git denies. The release checklist (`doc/sandbox-release-checklist.md`) remains the live runtime check.

Open boundaries include native file-tool credential coverage in checkout-rooted sessions, broad Git and shared cache grants, spawn-time sibling-directory enumeration, unmeasured tool routes, and bootstrap launches without the shared capsule. Stage capsules deny reads of `~/.codex/auth.json` and writes to `~/.codex/hooks/**`, `~/.codex/hooks.json`, `~/.codex/config.toml`, `~/.codex/AGENTS.md`, `~/.codex/prompts/**`, `~/.codex/loom-skill-catalog/**` and Loom-installed skill directories under `~/.codex/skills/`. Preserve the ban on `Read(...)` permission denies and keep stage environment filtering explicit.

→ [Sandbox and Confinement Gaps](concerns/sandbox-and-confinement-gaps.md), [Agent Rule-Bending Hardening](concerns/agent-rule-bending-hardening.md)

A confined command on macOS has no IP networking unless its stage sets `sandbox.network.allow_local_binding`; the opt-in cannot hold binds to loopback. See [macOS Confined IP Networking](concerns/state-confinement-gaps.md#macos-confined-ip-networking-is-off-by-default).

## Dependency Findings Follow-Ups

The plan 4 harness printed a stop-rule FAIL on all three recorded pairs (guard-core to guard-integration gains -444 and -2,221 tokens against a 12,190 cost); the operator overrode it and the verdict is printed, not asserted. Also open: spool id validation, render and path-normalization cost bounds, evidence-matching edges, test gaps, and the finalization-guard heredoc scan.

→ [Dependency Findings Follow-Ups](concerns/token-accounting-and-proof-defects.md#dependency-findings-follow-ups)

## Planning Document Model Open Items

Unapplied reviewer suggestions for `loom::planning`: heading and cross-reference parsing edges, refresh and lock-scan cost, symlink and non-UTF-8 handling in `LockedSet::scan` and `collect_inputs`, Unicode folding in the locked-name rules, and untested branches; plus the summary store's open robustness items (store lock timeout, unreadable summary files, claim-removal failure after a seal) and test gaps.

The planning trace's open checks (journeys that need a real session or tmux, the settle stale window, the `Settled:` prose-line hash, signed-commit `git log` output) and its unapplied reviewer suggestions are in [Planning Trace Limits](concerns/planning-document-model-followups.md#planning-trace-limits).

→ [Planning Document Model Followups](concerns/planning-document-model-followups.md)

## Every Stage Worktree Builds From Cold [DETAILED]

A new stage worktree has no build state, so its first compile or install is cold in every ecosystem; the contract freeze pays it first (about 2 min 20 s of a 3.5-minute contract phase on loom). Each stage now has one build-cache root shared by its session, workers and host jobs, so dependencies are warm; compiled objects on a stage's first build, npm/uv/bun downloads on a first install and Maven older than 3.9 stay cold. Options, constraints (parallel stages, all languages, macOS and Linux, no copies, no worktree pool) and next steps:

→ [Every Stage Worktree Builds From Cold](concerns/worktree-build-cold-start.md), [Stage Build Cache Gaps](concerns/state-confinement-gaps.md#open-reviewer-suggestions-from-the-stage-cache-plan) (open reviewer suggestions, the xcrun residual)

## Concept Mode Open Items

Reviewer suggestions left open on concept mode: engine-failure and claims-fallback paths that name no pages or call no listener, a summary hash read apart from its evaluation, accessibility and path-rendering gaps, passage provenance scope, and presence not wired to concept pages. → [Planning Document Model Followups](concerns/planning-document-model-followups.md#concept-mode-server-gaps)

## Planning Session Sandbox Limits

Accepted limits of the planning sandbox (Bash writes inside `doc/loom/`, new top-level paths, locks taken mid-session, the guard's check-to-write race), the untested Seatbelt and provenance paths, and the unimplemented reviewer suggestions. → [Planning Session Sandbox Limits](concerns/planning-session-sandbox-limits.md)

## Planning Session Bridge Follow-ups

Open teardown, race, transcript-mapper, chat-wire and trust-entry items from the bridge plan, the unverified operator e2e, and a recurring flock-after-drop proposal. The background-task and slash-command work added open items (native table pinned to Claude Code 2.1.321, an agent that never stalls, test gaps, web nits, the sandbox journeys). → [Planning Session Sandbox Limits](concerns/planning-session-sandbox-limits.md#planning-session-bridge-follow-ups)

## Plan Chat Follow-ups

The chat plan left the live-session operator test unrun, a SHA-256 ref gap and git edge cases in the review server, reconnect, draft and layout-state defects in the chat model, accessibility notes, and a list of duplicated helpers and missing tests, each with its file. → [Plan Chat Follow-ups](concerns/planner-follow-ups-followups.md#chat-web-follow-ups) The planner UI repair left the Codex summary backend unrun live, raw server strings outside the Untrusted rule, duplicated helpers and unshot layout details. → [Planner UI Repair Follow-ups](concerns/planner-ui-repair-followups.md) The planner redesign left the pressure mark split between the spine and the Rust step mark, owner-watch limits (one start, one kill attempt, children not terminated), chat context-attach edges, journey-script and bundle-rule gaps, and tracked-bundle and sealed-summary rebuilds, in the same file under "Planner redesign follow-ups". Claude Code's TMPDIR stays writable in sandboxed sessions because a deny would break Bash exit codes and relayed loom commands. → [State Confinement Gaps](concerns/state-confinement-gaps.md)

## Planner Follow-ups: Review Fixes, Polish, Kickoff and Trace Screens

- Review fixes: operator checks no stage sandbox can run (rebuilt summaries, a real image read, a kickoff round trip, journeys J2-J5 and J8), one open question about server-written sends returned on end, and about forty unimplemented reviewer suggestions on uploads, drafts, summaries and the web screens. → [Planner UI Repair Follow-ups](concerns/planner-ui-repair-followups.md#planner-review-fixes-unchecked-here-and-reviewer-suggestions) Planner kickoff fixes: a proposed check for a stale embedded `web/dist`, the criterion-sandbox failures no local run reproduces, and the unimplemented reviewer suggestions on set aside, the confined Delete and the draft page. → [Planner Kickoff Fixes Follow-ups](concerns/planner-follow-ups-followups.md#reviewer-suggestions-not-implemented)
- Polish: operator checks no stage sandbox can run (a rebuilt metaplan summary, a real Stop, journeys J3-J5 and J8) and about twenty unimplemented reviewer suggestions on chat tests, the Stop button look, roundel CSS, spine row accessibility and metaplan breadcrumbs. → [Planner UI Repair Follow-ups](concerns/planner-ui-repair-followups.md#planner-polish-unchecked-here-and-reviewer-suggestions) Planner feedback fixes: the scope gap of the spine heads (Home cards, the queue and the progress strip read only the server step mark), open reviewer suggestions on bulk settle, `/api/built`, the diff view and the chat ending, layout shift, the bundle budget. → [Planner UI Repair Follow-ups](concerns/planner-ui-repair-followups.md#home-cards-the-queue-and-the-progress-strip-read-only-the-server-step-mark)
- Follow-ups of follow-ups: open items from the plan-summary levels and fragment column, the three-theme palette, the Hearth chat (client `userWrote` mirror, closing block limits), the spine and run reviews, the requirement walk's "could not check here" lines and the operator checks no stage sandbox can run. → [Planner follow-ups open items](concerns/planner-follow-ups-followups.md) Trace screens: unapplied review suggestions on the trace screens (focus and status regions on the Coverage and Findings pages, popover overflow, comment and DESIGN.md drift, two missing tests), a server/browser mismatch on `(my call` inside code fences, four open questions (spine group counts, the chat greeting's face, mermaid chunk warnings) and two screens no stage sandbox can walk. → [Trace Screens Follow-ups](concerns/planner-follow-ups-followups.md)
- Hosted mode: proposed checks for repeated gate mistakes, paths no stage could run, behaviour gaps and unimplemented review suggestions. → [Hosted Foundation Follow-Ups](concerns/hosted-foundation-followups.md) Rooms, reviews and inbox: unrun host checks, one Stop case unverified against the real CLI, open review suggestions and two gate proposals. → [Rooms and Reviews Follow-Ups](concerns/planner-rooms-and-reviews-followups.md)
- Live co-editing: open server, version, presence, web and quality-run items, and proposed checks for recurred mistakes. → [Live Collaboration Follow-ups](concerns/planner-live-collaboration-followups.md)
- Hosted review: open presence recheck and follow-race items, draft and upload follow-ups, sandbox limits for the journeys, and a proposed check for contract files no `mod` declares. → [Planner Hosted Review Follow-ups](concerns/planner-hosted-review-followups.md)

## Open Items After the Helper Consolidation

Symlink, FIFO and size-cap gaps in writers the consolidation left alone, remaining private-index and read-only-runner copies, process-group diagnostics, and frontmatter and path edge cases. See [consolidation-followups](concerns/consolidation-followups.md). Guard gaps and leftover unisolated git calls in tests: [consolidation-followups](concerns/consolidation-followups.md).

## Review Remediation Follow-Ups

Reviewer suggestions the November 2026 remediation plan left open (merge quarantine, returned planner input, dashboard and runtime, orchestration, tokens, hooks and CI, web sockets and drafts, contract tooling, knowledge and graph) and the findings it left out, each with its reason. → [Review Remediation Follow-Ups](concerns/review-remediation-followups.md), [Priority-Fixes Review Suggestions](concerns/priority-fixes-review-suggestions.md)

## Stage Exits and Guards Follow-Ups

The stage-exits plan's out-of-scope decisions with their revisit conditions, two unreproduced daemon warnings, the unimplemented reviewer suggestions (idle-stop, main-checkout rule, ledger hook, feedback file, frozen-file cover, `NegatedSearch`, doctrine pins) and two proposed checks for recurring mistakes. → [Stage Exits and Guards Follow-Ups](concerns/stage-exits-and-guards-followups.md). Dry-run checks: an exit-1 check passes when bubblewrap fails to start; an after_stage test flakes on Linux CI, cause unconfirmed. → [Dry-Run Verification Gaps](concerns/dry-run-verification-gaps.md). Logic probe: snapshot blind spots, unverified `before.sha`, proposed recurrence checks. → [Logic Probe Follow-ups](concerns/logic-probe-followups.md)

## Verification Gate Bugs

Three open bugs that park a finished stage: `human-review --approve` keeps the spent dispute budget; aggregated wiring at integration-verify fails on patterns a later reviewed fix renamed, one dispute each; the leftover-file scan flags gitignored build temporaries. Details: [verification-gate-bugs](concerns/verification-gate-bugs.md). Open items in codex chains, the verdict wait, gates and guards: [Stage Throughput Follow-Ups](concerns/stage-throughput-followups.md). Open gate history, plan overview and guard items: [Gate Pass Reuse Follow-Ups](concerns/gate-pass-reuse-followups.md). Gate results, self-starting gate, verdict wait, review tooling and doctrine wording gaps: [tail-and-shape-followups](concerns/tail-and-shape-followups.md). Unmeasured routing defaults, review suggestions and recurring-slip proposals: [Model Routing Follow-ups](concerns/model-routing-followups.md). Operator questions and leftovers after the rebuild cleanup: [rebuild-cleanup-followups](concerns/rebuild-cleanup-followups.md).

## Docs Root Follow-Ups

Open items after the docs-root plan: validation-only callers that pass the default root, `Offer`'s `Serialize`, a doubled root resolution in the plan-session write check, a duplicated knowledge-dir matcher, `FileSnapshot` following symlinks, unwritten tests and one duplicated style string. → [Docs Root Follow-Ups](concerns/docs-root-followups.md)

## Global Statistics Follow-Ups

Reader races and caps, page accessibility and layout gaps, duplicated helpers and four checks proposed for repeated mistakes: [global-statistics-followups](concerns/global-statistics-followups.md).

## Planner Findings Follow-ups

Open reviewer suggestions on the findings sort, ledger writers, chat opening size and Findings page, each with its file. → [Planner Findings Follow-ups](concerns/planner-findings-followups.md)

## Claude Quota Poller Gaps

An expired OAuth token shows as `HTTP 401` and grows the backoff to 15 minutes. A refreshed token then waits out that backoff. Lock files of retired tokens pile up in `~/.loom/quota/`. → [Claude Quota Poller Gaps](concerns/claude-quota-poller.md).

## Knowledge Retrieval Reach

Every typed subagent now sees a lookup block (`loom map`, `loom knowledge context`) in the spawn preamble, and the reviewer brief carries changed-file outlines because the reviewer has no Bash. Adoption is read from `loom usage` (section `retrieval`). Open: a project without `linguist-generated` on build output indexes it, the preamble's opening clause is false for `Explore`, the reviewer brief can lose outlines silently, and a list of `graph-answer` gaps. → [Knowledge Retrieval Reach](concerns/knowledge-retrieval-reach.md)
