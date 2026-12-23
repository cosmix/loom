# Mistakes & Lessons Learned

> Lessons learned
>
> **Format:** Describe what went wrong, why, and how to avoid it next time.
>
> **Related files:** [conventions.md](conventions.md) for correct patterns, [patterns.md](patterns.md) for design guidance.

## Phantom Merges: merged=true Without Verification

`merged=true` is a contract with the dependency scheduler — every phantom-merge incident came from writing it without verifying git ancestry. Ten related lessons (a retry that reset a completed stage's branch so nothing merged, git merge failing on sandbox bind mounts, defensive "assume merged" branches, `--force-unsafe`, helpers that abort active merges, merge-probe preflight, merge-conflict session lifecycle, the silent `Completed + !merged` resting state). → [Phantom Merges](mistakes/phantom-merges.md). Merges that ran git in the operator's checkout, six plan errors from the fix, and the later hardening round (quoted control paths, ignored-file overwrite, tag-shadowed branches, unproven CLI merges): [Merge in Operator Checkout](mistakes/merge-in-operator-checkout.md) Target-guard lessons (ancestry against a ref any session can move, fail-open checks, the graft environment value): [phantom-merges](mistakes/phantom-merges.md).

## File Locking: Writing to Locked Handles

`fs::write()` opens a NEW handle that ignores locks held by other handles — write to the locked handle instead. Also covers a whole-record load→mutate→save race that reverts concurrent writers even though each individual save is itself locked. → [Concurrency and Locking](mistakes/concurrency-and-locking.md)

## Source vs Installed: Editing Wrong File

Seven lessons on what a large removal or rename leaves behind — straggler initializers, stale comments, stale docs, duplicate modules, files outside the assignment table nobody owned, a missed global-hook registration site. Prevention: grep the whole workspace for the symbol, not just your assigned files. → [Refactor Stragglers](mistakes/refactor-stragglers.md)

## Sandbox: Contradictory Path Rules

Sandbox path rules, permission sync, `excludedCommands` matching, settings env leaking between the main repo and its worktrees, a worktree-only escape rule applied at the repo root, a directory literally named `hooks/` being sandbox-protected regardless of permission config, and `Write(path)` permission rules never enforcing (only `Edit(path)` does). Root cause: settings are _merged_ from several sources. The tool and network failures (sccache, `cargo audit`, loopback TCP, bind-mounted files, macOS path aliases) and the `.loom/work` state channels (credentials, `loom memory`, handoff, daemon socket, ledgers) each have their own topic, as does a merge resolver that inherited its stage's write denies and gave up silently, or was handed back because the integrity gate read its formatter reflow of an unchanged assertion as a changed one (reformat-only hunks are exempt). → [Merge Resolver Sandbox](mistakes/merge-cleanup-boundary.md), [Sandbox & Settings](mistakes/sandbox-and-settings.md), [Tooling & Network](mistakes/sandbox-tooling-and-network.md), [State Channels](mistakes/sandbox-state-channels.md), [Directory Named `hooks/`](mistakes/sandbox-protected-hooks-dir.md), [Sandbox Write Rules Inert](mistakes/sandbox-protected-hooks-dir.md#sandbox-write-rules-inert) (also the TMPDIR deny that failed every Bash call), [Seatbelt Loopback Grant](mistakes/native-macos-delivery.md#a-seatbelt-localhost-listener-was-re-added-as-if-it-held-binds-to-loopback) (a `localhost` listener re-added as if it held binds to loopback, and a port deny macOS 26 ignored after a `remote ip` grant)

## Stage Build Cache Delivery

The stage cache plan forwarded host proxy settings that can hold credentials, shared one root between consumers whose sockets bubblewrap cannot separate, read seeds from an environment that lacked them, and lost review rounds and gate runs to edits made while they ran. → [Stage Build Cache Delivery](mistakes/ci-gate-rollout.md#forwarding-the-hosts-goproxy-and-maven_opts-into-sessions-leaked-credentials). Slow stage tails, a by-name rerun that could record a wrong pass, a brief crossing a layering boundary, a self-matching wait and a base that did not compile: [tail-and-shape-delivery](mistakes/tail-and-shape-delivery.md).

## Session Identity: Backend Metadata Must Be Persisted

Session identity, liveness routing, spawn-site coverage, the struct-literal blast radius of adding a session field, settings-env identity leaking into worktrees/main-repo sessions. Root cause: a session fact derived at one call site instead of persisted and read back through the shared service.

→ [Sessions & Liveness](mistakes/sessions-and-liveness.md), [Session Identity Env](mistakes/session-identity-env.md), [False Stall Reports](mistakes/stall-reports.md)

## Hooks: Shell Command Matchers (2026-07-28)

Token-based Bash matchers repeatedly shipped with bypasses because separators that are _glued_ to a neighbour never become tokens. Also: forgeable `glob | head -1` privilege lookups, env leakage into simulated process trees, three Bash parsing traps, and cross-platform portability traps (gawk extensions on BSD awk, non-portable `timeout`, redirect order, `cmd | head` under `pipefail` killing the producer with SIGPIPE). Lexical guards also blocked 435 mostly legitimate calls in one week and agents rewrote commands until they passed: a guard blocks only what it decides soundly, names the sanctioned route, rewrites the commands loom owns, ships each relaxation with its hostile test, resolves paths physically and never keys on `TMPDIR`.

→ [Shell Command Matchers](mistakes/shell-command-matchers.md), [Hooks: Shell Portability](mistakes/hooks-shell-portability.md), [Hooks: macOS and Bash 3.2](mistakes/hooks-macos-and-bash32.md), [Lexical Hooks Blocked Legitimate Work](mistakes/shell-command-matchers.md#lexical-hooks-blocked-legitimate-work-and-were-routed-around), [Hook-Guard Delivery Slips](mistakes/shell-command-matchers.md#hook-guard-delivery-slips-ledger-parser-template-trim-gate-coverage-spawner-list)

## Doctrine, Acceptance Criteria, and Cross-Surface Drift (2026-07-28)

A grep for one phrase proves presence, never agreement. Covers doctrine drift across surfaces, stage-completion and acceptance-criteria mistakes (working_dir paths, stale/impossible criteria, premature completion, plan-authoring boundary errors, dry-run drift, hook enforcement gaps).

→ [Doctrine & Acceptance](mistakes/doctrine-and-acceptance.md)

## Verification Harnesses and Stale Binaries (2026-07-28)

When every check in a suite fails at once, suspect the harness. Also: the PATH binary lagging your build or `main`, silent review subagents, acceptance false negatives, a command whose output must report every layer it drives, untracked plan/worker briefs leaving a worktree blind. A fresh `CARGO_HOME` per confined criterion rebuilt every dependency until stall recovery killed the silent completion, and its stable per-tree replacement must be reset at every use because the stage agent can write it: [Completion Runtime](mistakes/completion-runtime.md). Operator overrides could not land a stage with no recorded completion commit until they recorded the branch tip: [Phantom Merges](mistakes/phantom-merges.md#operator-escape-hatches-could-not-land-a-stage-with-no-completion-commit-2026-10-20). Criteria the confined runner could not run (no network, no worktree git metadata, a fixed timeout, runner-only test failures) ended stages in manual blocks while a dispute was left: [Completion Runner Blocks](mistakes/completion-runner-blocks.md).

→ [Verification Harnesses](mistakes/verification-harness.md)

Group cleanup must trace each wrapper and session boundary. Bubblewrap starts a new session, so a host group guardian reaches sandbox descendants through the wrapper's parent-death contract: [Host Verify Group Containment](mistakes/host-verify-group-containment.md).

## Knowledge CLI and Filesystem Invariants (2026-07-28)

Invariants belong in the filesystem constructor, not the CLI handler; sibling-file refreshes must happen outside the directory lock; `update` appends, so retries duplicate; CWD resolution for knowledge commands.

→ [Knowledge CLI Invariants](mistakes/knowledge-cli-invariants.md)

## Knowledge Base Drift — The Base Itself Goes Stale (2026-07-30)

Repeatable failure modes: plan-authoring notes frozen as architecture facts, `[UPDATED]` sections that appended rather than replaced, invented CLI commands, features documented that were never built, stale doc claims trusted without re-verifying, a spooled-knowledge file whose claims went stale before it was applied.

→ [Knowledge Base Drift](mistakes/knowledge-base-drift.md)

## Codex Lane Rogue Wrapper (2026-08-07)

A `codex:codex-rescue` spawn received a codex prompt and implemented all 26 edits itself on sonnet instead of forwarding — plugin agents' `tools:` field is ignored by design. Now pinned by loom-hooks/codex-forward-guard.sh + the `loom-codex-forwarder` agent + the evidence-trailer rule. Systemic since (2026-09-13, four stages): a forward that outruns the 600 s Bash call is still running, and its forwarder must make no further call. → [Codex Lane Rogue Wrapper](mistakes/codex-lane-rogue-wrapper.md)

## tmux Backend: Silent Spawn Failures and Layout Traps (2026-08-08) [DETAILED]

`tmux new-session` can print an error to stderr and still exit 0, so exit status alone is never evidence a server exists — assert on the resource. Also: a spawn helper that leaked a live agent, PID-file reuse, a sticky fallback marker, the 104-byte `sun_path` budget, tmux 3.7b layout/option facts.

→ [tmux Backend](mistakes/tmux-backend.md)

## Tests That Cannot Fail (2026-08-08) [DETAILED]

A test whose _name_ states a property is not evidence the property is pinned. Detection rule: for each test ask "if I delete the production line this covers, does it fail?" Every negative assertion needs a positive control asserted at the same moment. The repo's most recurrent defect class; its 2026-09-13 form is fixtures that do not mirror production input.

→ [Tests That Cannot Fail](mistakes/tests-that-cannot-fail.md)

## Pinned Literals: the Maintainability Ledger and Wiring Checks

`maintainability-baseline.txt` is an EXACT-match ledger — it fails on shrinkage as loudly as on growth — and goal-backward wiring checks pin a literal PATTERN to a literal PATH, so a genuinely better refactor reports a phantom wiring gap. `rg` your target paths against both before fanning out.

→ [Pinned Literals, Ledgers and Wiring](mistakes/pinned-literals-ledgers-and-wiring.md)

## Ledger TUI: Wide Glyphs, Fan-Out Duplication, and Latent Panics

Five workers fanning the ledger TUI out by file each reimplemented cell-padding and truncation independently against a status set that includes a wide glyph. Also: a frozen accumulator rendered as a live clock in `loom status --live`'s TIME column.

→ [Ledger TUI Rendering](mistakes/ledger-tui-rendering.md)

## Pre-Commit Partial-Staging Guard: Design Decisions and Edge Cases (2026-09-12)

Settled disputes of the partial-staging guard: rename detection, why `commit -a`/`commit <path>` cannot false-positive it, and a NUL-safety fixture trap. → [Pre-Commit Hardening](mistakes/pre-commit-hardening.md)

## Lint and Test-Discipline Summary

Lint and test-discipline lessons spanning `--all-targets`, `--no-fail-fast`, ambient git config in tests, the maintainability ledger, `TODO` in string literals and platform-specific Bash/Rust traps. Racy tests (inherited descriptors, ETXTBSY, serial env, stdin hangs, real-home writes) and CI toolchain drift (clippy on rustup `stable`, `install.sh`) and Cargo under confinement (offline `cargo audit`, dependency rebuilds from a Cargo home path that differs from the session's, Seatbelt `stat`) have their own topics. A test asserting an `flock` is free right after `drop` must poll to a deadline, because a child forked by another test thread holds the descriptor until exec. A failing test binary stops cargo before it runs the rest, which can hide a `tests/maintainability.rs` baseline failure ([maintainability-baseline](mistakes/maintainability-baseline.md)). → [Testing & Lint](mistakes/testing-and-lint.md), [Test Concurrency & Fixtures](mistakes/test-concurrency-and-fixtures.md), [Plan Chat Test Races](mistakes/plan-chat-test-races.md) (assert only after the publisher thread or the bridge has delivered), [CI Toolchain & Cargo](mistakes/ci-toolchain-and-cargo.md), [Push and CI Watch](mistakes/push-and-ci-watch.md) (read a push's result before watching CI; end knowledge writes with the strict baseline check), [Cargo Under Confinement](mistakes/cargo-under-confinement.md), [Test Sweep & Fixture Discipline](mistakes/test-sweep-and-fixture-discipline.md)

## Verification v2 Delivery Mistakes

Twelve prevention rules from the verification-v2 plan: wave-brief ownership gaps, truncated caller searches, worker sizing and `loom subagents watch` traps, rustfmt-before-measure, the pre-commit rustdoc gate, the silent markdown lint, unregistered hook tests, commit mechanics, gates on the wrong record, unverified reviews, fixtures that cannot fail, frozen contract files, ledger lines, stage gotchas. → [verification-v2-delivery](mistakes/verification-v2-delivery.md). Token-flow stages added `reachable` call shapes, a required TypeScript field, a source edit after the dist build and a filtered commit ticket. Units, freeze and commit-guard delivery (trust no state the checked session writes): [compiled-plans-delivery](mistakes/compiled-plans-delivery.md).

## Source Graph Delivery

Resolver fixtures, candidate narrowing across files, cache mutation outside GraphStore, wiring patterns missing from briefs, formatter passes that break size caps or frozen contracts, and eval cases without expect. See [Source Graph Delivery Mistakes](mistakes/source-graph-delivery.md). `loom usage` read from a stage worktree through a symlinked work dir: [A Symlinked Work Dir](mistakes/completion-runner-blocks.md#a-symlinked-work-dir-made-every-session-record-read-as-unreadable).

## Gate and Review Rounds

Review rounds recorded twice or counted per message, a re-review after every small fix, gate runs that repeat the criteria completion runs, and a verifier round started before the cheap checks. Full suites belong at the gate; targeted runs have no count cap. Keep completed review findings separate from active assignments; coordinate shared build resources and verify integrated fixtures before claiming a green gate. Gate pass reuse: invalidate stored state before every early exit, restore a mutation probe in the foreground, mark confined tests serial, take a test filter from the `mod` line.

→ [Gate and Review Rounds](mistakes/subagent-orchestration.md), [Review Tracker](mistakes/review-tracker.md), [Review Integration Verification](mistakes/review-integration-verification.md), [Run-count framing](mistakes/test-sweep-and-fixture-discipline.md#duplicate-test-runs-were-framed-as-a-run-count-problem), [Stage Throughput](mistakes/stage-throughput.md), [Gate Pass Reuse Delivery](mistakes/gate-pass-reuse-delivery.md), [Model Routing Delivery](mistakes/model-routing-delivery.md) (private-index tree rebuilds, cwd-relative `ls-tree`)

## Runtime and Daemon Incidents

Ten incidents: merge cleanup that destroyed the evidence it needed, a tracked `<file>.tmp` symlink redirecting a locked write, a broker fallback the client could never reach, two daemons on one `.loom/work/`, the adjudication deadlock, status-broadcast eviction, live-state pollution from the tests of one stage, spurious waiting-for-input, an unbounded walk up the filesystem, and parallel worktrees sharing derived state.

→ [Runtime and Daemon Incident History](mistakes/parallel-worktree-shared-state.md)
→ [Closed-Pipe Panics](mistakes/closed-pipe-panics.md): a `println!` on a closed stdout panicked a server thread; tests drain piped stdout.
→ [Spawn Observer and Group Retirement Races](mistakes/spawn-observer-and-group-retirement-races.md): a process-wide observer captured a parallel test's spawns; one `killpg` missed a fork on macOS.

## Design and Boundary Lessons

Eight lessons: a store shipped without its consumer, a strict schema attribute breaking a second reader, writer and reader disagreeing on one address, a doctrine channel that was not privileged, computed values with hidden couplings, visibility capped by path reachability, auditing untrusted-value boundaries, and a raw string ended early by its own body. A frontmatter split must keep the YAML start and post-delimiter body start as separate offsets; tests assert both slices across line-ending variants.

→ [Design and Boundary Lessons](mistakes/untrusted-value-boundaries.md), [Frontmatter boundary offsets](mistakes/consolidation-drift.md#a-frontmatter-split-shadowed-the-yaml-start-offset)

## Agent and Process Lessons

A missing subagent report is not a missing result; codex worker briefing gotchas and native-worker delivery slips ([codex-worker-briefing](mistakes/codex-worker-briefing.md)); a native proxy socket directory left to the umask ([Native Proxy Socket Dir Umask](mistakes/codex-worker-briefing.md#native-proxy-socket-dir-umask)); harness or tool-result text does not override CLAUDE.md; typed-config process and verification gotchas; briefs and bug reports.

→ [Agent and Process Lessons](mistakes/subagent-orchestration.md)

## Contract Autonomy Delivery

A chain check that read attributes by position and refused by deny-list (a `cfg` bypass), recording-time verdict validation that skipped the apply's per-patch order, escaping names where only refusal fails closed, worker checks that missed shared-fixture consumers and the maintainability test, a package-free fixture base, frozen contracts that failed the stage's own lint because the freeze ran only the format gate, a reviewer-brief fixture without a checkout identity, and tests added inside an assertion statement's span: [contract-autonomy-delivery](mistakes/contract-autonomy-delivery.md). Plans that forced definition-shaped wiring checks on stages whose consumer came later, ordered a ritual integrity dispute that cost a fresh session, or stated brief premises the tree contradicted: [plan-authoring](mistakes/plan-authoring.md). Plans that cut a requested audit down to one run's findings, or adopted a proposal's removal of the skills mechanism without the owner's decision: [plan-scope-and-owner-decisions](mistakes/plan-scope-and-owner-decisions.md). A growth budget that ignored the stable-prefix ceiling and a compile signal the subagent hook refuses: [briefs-and-bug-reports](mistakes/briefs-and-bug-reports.md). A pointer fix that tuned a caret mechanism instead of replacing it, and a redesign briefed without the operator's earlier implementation: [redesign-briefs](mistakes/redesign-briefs.md).

## Web Dashboard Layout

Codex lanes were grouped all together instead of per forwarder/job pair, and a nested cluster frame narrowed its heat strips out of line with the plain lanes. Group on AgentFlow.forwarder, cancel a nested frame's border and padding, and measure strip x ranges in a real browser. → [Web Dashboard](mistakes/web-dashboard.md)

## Planning Sandbox Delivery

A read-denied directory is a writable private tmpfs under srt, a skipped real-sandbox test leaves the sandbox unproven, `Edit(doc/*)` covers `doc/loom`, and an `.ignore` file does not make an ancestor search safe. → [Planning Sandbox Delivery](mistakes/planning-sandbox-delivery.md)

## Plan Chat Delivery

Review handlers briefed without lock, guard and subscriber order; codex and fixer units that passed their own checks and failed the full gate, the reviewers or the 400/50-line limits; web logic slips (turn ids repeat across sessions, hunk-relative diff parsing, both authoring refusals). → [Plan Server Delivery](mistakes/plan-server-delivery.md#review-loop-handlers-were-briefed-without-lock-guard-and-subscriber-facts-2026-10-29) Solo chats: teardown left turn pins open and web tests failed for sandbox reasons ([planner-solo-chats](mistakes/planner-solo-chats.md)).

## Planner UI Redesign Delivery

A path-convention move that left hardcoded homes in the crate, jsdom tests green over a broken browser (stale fixtures, nested routers, unserved fonts), an unowned "spec changes before running" table, subset gates that hid four failures until integration-verify, briefs missing facts only the code held, and orchestration slips. → [Moving a Path Convention Left Hardcoded Homes](mistakes/plan-server-delivery.md#moving-a-path-convention-left-hardcoded-homes-in-the-crate-2026-10-29) and the entries after it The repair plan's own slips (a hidden component's hooks, a conditional hook that passed lint, rewritten tests that lost guards, parallel stages merging into red tests, a resolver dead end, a Codex backend whose ids failed its own validator): → [Planner UI Repair](mistakes/planner-ui-repair.md) The redesign's own slips (offer ownership keyed on the page, page text never read against live state, a view derived from the draft, integrity disputes that claimed guards, an acceptance run that missed consumers, journey checks written before the layout settled, codex units reporting success over unchanged files, a server announcing before its stop handler): → [Planner Redesign](mistakes/planner-redesign.md)

## Astra Review Continuation

Parallel review repairs need explicit ownership, retained user data, and finding-specific verification.
See [review-continuation-verification](mistakes/review-continuation-verification.md) for coordination and test lessons, and [review-final-wave](mistakes/review-final-wave.md) for fixtures that could not fail, git internals assumed from memory, and capping open-ended review rounds.

## Planner Review Fixes

A `loom-kickoff` fence and a composite opening reached the transcript because no test replayed a captured kickoff; a sent item and its record arrived in the opposite order and doubled a row; a fix worker satisfied a text wiring check with a comment; a chat fixture asked for a final write before the turn finished. Prevention: replay real record shapes through the mapper and the transcript, read each wiring match, run a turn to Idle before a final write. → [Planner Review Fixes Mistakes](mistakes/planner-review-fixes.md)

## Claude Code Changed Its Record Format and Text Matches Broke Silently

Claude Code began wrapping a delivered prompt in `<pasted_content id="X">` tags in the transcript and the prompt hook; every match on the delivered text stopped matching with no failing test, because the fixtures carried the old bare format. Prevention: capture fixtures from real transcripts after a Claude Code upgrade, and test a match on Claude Code's output with both forms. → [Claude Code wrapped delivered prompts](mistakes/planner-ui-repair.md#claude-code-wrapped-delivered-prompts-and-every-text-match-broke-silently-2026-11-03)

## Planner Polish

A container-query component in an unsized flex item (footer meters stacked), a stop notice produced twice from one event, spine plan rows that lost their slug to badge words, layout and glyph fixes judged from a stubbed payload or one surface, and worker slips. → [Planner Polish Mistakes](mistakes/planner-polish.md) Planner feedback fixes: a route test that sent the id form the web client never sends, a background hand-back that reopened activity after the closing Stop, a bulk route holding the project read guard across saves, tests removed with a page, a test file over 400 lines, `loom check` backgrounded. → [Planner Review Fixes Mistakes](mistakes/planner-review-fixes.md#a-route-test-sent-the-id-form-the-web-client-never-sends) A visual request needs a concrete design brief and a screenshot check, not only DOM-presence tests. → [Planner Visual Feedback Shortfall](mistakes/planner-redesign.md#visual-feedback-met-by-contract-tests-while-the-look-stayed-bland)

## Planner follow-ups delivery

A live region mounted twice, a test constant that passed vitest and failed the type check, a classifier test with a name the generator never writes, a fix that broke another stage's wiring literal, a container query on its own container, a CSS reset that lost on specificity, a screenshot clone left in the worktree root, a frozen contract that matched a plan's own truth check, and a scaffold order rustfmt reversed; then, from the background and slash work, a `position: fixed` list inside a transformed ancestor that jsdom could not show, a browser driver never run before integration-verify, a fetch gated on an atom that test harnesses seed, a contract briefed as guarding what it could not, and workers running gates outside their territory. See [mistakes/planner-follow-ups-delivery](mistakes/planner-follow-ups-delivery.md).
Hosted mode: web criteria that ran nothing, frozen contracts that could not pass, role checks that missed a session's own writes, gate gaps. → [Hosted Foundation Delivery](mistakes/hosted-foundation-delivery.md) Live collaboration: a yrs snapshot fork, unchecked merge preconditions, a disk base advanced to merged text, an unsaid spec override and gates that could not finish. → [Live Collaboration Delivery](mistakes/live-collaboration-delivery.md) Rooms and reviews: one-mode streams, plan moves, Codex fix chains, a lost criterion timeout, lazy-boundary tests. → [Planner Rooms and Reviews](mistakes/planner-rooms-and-reviews.md) Hosted review: an access helper's error returned as every grant's verdict, contract files no `mod` declares, briefs that left out the enum, wire-schema or pinned-test files, a test green because git failed, jsdom blind to clipping, a live region mounted with its text, a pointer queue keyed by class. → [Planner Hosted Review Delivery](mistakes/planner-hosted-review-delivery.md) Sorted findings: guard values captured late, a byte reserve sized from characters, hidden component state, waits on text already shown, an offer dropped on one of two paths, a verbatim quote changed on one side, fixes without receipts and plan checks that could not pass. → [Planner Findings Delivery](mistakes/planner-findings-delivery.md) Drafts: the committed guard read an empty `.git` above the root as a repository, so draft delete tests failed when another program created `/tmp/.git`. → [Planner Drafts](mistakes/planner-drafts.md)

## Planner design: stubs vs summaries, briefs unsummarized

Stubs (vision section paragraphs, metaplan entries) scope a document before it exists; summaries are generated after it is final, for review. A plan's summary covers its brief bundle, so a reviewer sees the briefs. See [planner-design-brainstorm](mistakes/planner-design-brainstorm.md). Delivery slips of the planning trace (settle hash source, socket test deadlines, CSS import order, contrast on the composited colour, assertion lines, wiring after a sibling merge) are in [planner-follow-ups-delivery](mistakes/planner-follow-ups-delivery.md#a-socket-test-waited-on-a-frame-that-never-came).

## dev-install.sh and the Running Daemon

Why `dev-install.sh` stops every loom process after the install, the review finding that removed the kill, and installing the operator's binary unasked. → [dev-install.sh and the Running Daemon](mistakes/dev-install.md)

## Planner spec scope and run review location

- A spec section adds an action, button or skill only when the vision names it; integration-verify's spec-conformance duty aligns spec and build. See [spec sections invented product features](mistakes/planner-design-brainstorm.md#spec-sections-invented-product-features-the-vision-never-asked-for).
- Feature run reviews land at the top of `doc/plans/`, and the readers search the plan's home, its `archive/` and the top of `doc/plans/`. See [a feature plan's run review](mistakes/planner-design-brainstorm.md#a-feature-plans-run-review-is-written-where-nothing-looks-for-it).

## Copies of One Helper Drifted Into Bugs

A tag named like a stage branch broke stage detection, blocks left the scheduler graph stale, spool appends followed a planted symlink, a saturating normalizer exempted files, and trimmed NUL listings lost edge whitespace. Routing a writer through a stricter opener broke callers whose anchor directory did not exist or was the `.loom/work` symlink, and briefs that deleted a helper without listing its callers broke builds. Rules: [consolidation-drift](mistakes/consolidation-drift.md); helpers: [canonical-helpers](patterns/canonical-helpers.md). The git fixture sweep added two more: runner deletions that rewrote assertion text, and a worker test over the function cap; see [consolidation-drift](mistakes/consolidation-drift.md).

## Check 5 Hook Preflight Fixes

Extending check 5's list of refused programs cannot cover what an unsandboxed hook loads (runners, shims, caches, hard links, unscanned launchers). Check 5 splits by the file the hook was read from: an unverifiable operator hook warns, a committed one is refused, and a proven writable path or a cwd-directed program run from a session-writable directory is refused in both (`sandbox/config/preflight/hook_commands/trust.rs`). See [mistakes/sandbox-protected-hooks-dir.md](mistakes/sandbox-protected-hooks-dir.md#extending-the-check-5-program-denylist-was-proposed-as-a-fix).

## Dispute Guards Delivery

Host-job test guards added only where a failure was seen (two full runs hung), parallel fix workers colliding through `rustfmt`, shared and oversized `CARGO_TARGET_DIR`s and unproven size limits, the contract signal's "No scaffold edits" wording for writer-chosen tests, a hook that blocks a Bash call quoting the completion command, and a `git checkout` that discarded edits. → [mistakes/dispute-guards-delivery.md](mistakes/dispute-guards-delivery.md)

## CI Gate Rollout

Strict CI gates pushed in bulk and untested, a commit that took another session's staged files, a CI run started on known failures, and a tool behaviour taken from memory. → [CI Gate Rollout](mistakes/ci-gate-rollout.md)

## macOS Boundary Delivery

Whole-crate lint run by a subagent, a pinned struct field whose construction sites no worker owned, and concurrent workers sharing one `$TMPDIR`; the cfg and merge slips are in [Review Integration Verification](mistakes/review-integration-verification.md).

→ [macOS Boundary Delivery](mistakes/native-macos-delivery.md), [Cargo Test Harness Layout](mistakes/native-macos-delivery.md#a-harness-relative-binary-lookup-missed-the-cargo-1100-test-layout) (kernel tests that always skipped), [Tunnel Half-Close](mistakes/native-macos-delivery.md#the-tunnel-copier-dropped-replies-after-a-client-half-close) (replies dropped once they ran), [macOS Socket and PTY Tests](mistakes/macos-socket-and-pty-tests.md) (setsockopt EINVAL after peer close; slow readers paced in messages)

## Plan Input, Convention and Amendment Slips

- [Brief-path extractor fed markdown into the run glob](mistakes/plan-authoring.md#brief-path-extractor-fed-markdown-into-the-run-glob): a plan that `loom plan verify --strict` accepted failed `loom run`'s input discovery. Rule: a check that accepts a plan runs the same discovery every later consumer runs.
- [Treating this repository's conventions as loom's product behaviour](mistakes/plan-authoring.md#treating-this-repositorys-conventions-as-looms-product-behaviour): this repository's `.gitignore` and plan habits are not loom's behaviour in a target project. Rule: find the code that does it before stating what loom does.; [Plan Amendment Strips completed_commit From a Merged Stage](mistakes/plan-authoring.md#plan-amendment-strips-completed_commit-from-a-merged-stage): an amendment cleared `completed_commit` on a merged stage and left its dependent queued. Rule: never clear it on a stage with `merged` or `merge_assumed`.
- [A Plan Forbade the Edit Its Commit Hook Demanded](mistakes/plan-authoring.md#a-plan-forbade-the-edit-its-commit-hook-demanded): four stages met a ledger refusal the plan's prose forbade them to fix; two waited for a person. Rule: read the repository's commit hooks before writing a stage and put each hook check into acceptance; the hook outranks plan prose.

## Shared main checkout

A bare `git stash` on the main checkout captures other writers' edits, and a scratch-setup `rm -rf` chained with `;` after a failed `cd` deleted its knowledge directory ([stage-practice mistakes](mistakes/review-remediation-stage-practice.md): subdirectory cwd, formatter reach, gate timing, briefs). → [Shared main checkout](mistakes/merge-in-operator-checkout.md#a-whole-tree-git-stash-on-main-swept-up-another-writers-edits)

## Checkout Identity

The persisted main-checkout identity pinned the volume's device number, which changes across a reboot on macOS, so every command reading it failed with `checkout identity directory changed`.

→ [Checkout Identity](mistakes/checkout-identity.md)

## Removal plan relied on signals that cannot fire

A removal plan kept a field unless rustc reported it unread and located callers by an argument's name; rustc never warns on a `pub` field of a `pub` library struct, so test-only state survived until review. List readers with `rg` or `loom map --impact` and search for the function name.

→ [Visibility and Reachability](mistakes/visibility-and-reachability.md)

## Docs Root Delivery

Slips from the docs-root plan: compiler-driven edits on nested calls, `rustfmt <file>` rewriting frozen child modules, git calls wrapped in scripts to dodge a hook, unverified codex reports, a fix worker skipping the maintainability suite, an invalid printed CLI form, an unlisted spawner, `LOOM_BIN` bypassing hook stubs, and three unsafe edges of `loom docs move` found by probes (symlinked summary directory, `bundle:` keys, a non-tree root).

→ [Docs Root Delivery](mistakes/docs-root-delivery.md)

## Web Dashboard Server and Terminal

Dashboard server concurrency bugs, a cross-worker field-semantics bug, a browser-vs-jsdom gotcha and rank-toned chart bands; PTY fd leak, backpressure, the bounded input queue and paged viewer scrolling in the terminal bridge.

→ [Web Dashboard Server](mistakes/web-dashboard-server.md), [Web Terminal](mistakes/web-terminal.md)

## Retrieval Adoption Delivery

A prior test compared scores across corpora of different sizes, a contract passed on a clean tree no stage session has, a "writes nothing" path wrote under `.loom/work`, and the layering contract refused a library call into `commands`. → [Retrieval Adoption Delivery](mistakes/retrieval-adoption-delivery.md); priority-fixes slips (trust anchors, routed env, state writers, parser sweeps) → [Priority-Fixes Delivery](mistakes/priority-fixes-delivery.md)
