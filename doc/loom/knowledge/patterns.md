# Architectural Patterns

> Architectural patterns
>
> **Related files:** [architecture.md](architecture.md) for system overview, [conventions.md](conventions.md) for coding standards.

## Table of Contents

The generated index is the table of contents. Read the files directly, or run
`loom knowledge context --query "..."` for a targeted pull; open
[INDEX.md](INDEX.md) for the current tier-1 / tier-2 map — a hand-maintained
table of contents goes stale the moment a topic is added.

## State Machine Pattern

Stage has 13 states (WaitingForDeps → ... → Completed, terminal); dependents become Queued only once deps are `status == Completed AND merged == true`. All state persists to `.loom/work/` as markdown+YAML, and concurrent writers (orchestrator loop, daemon IPC, CLI) must use the locked `update_stage` transaction rather than raw save. Stage completion, field propagation, and the four-layer goal-backward verification (acceptance criteria, artifacts, wiring, dead-code, plus testing conventions like matched positive/negative controls) live in the same topic.

→ [Stage Lifecycle & Verification](patterns/stage-lifecycle-and-verification.md)

## Daemon IPC Pattern

Unix socket IPC (`.loom/work/orchestrator.sock`, mode 0600) admits bounded requests under a stable-file `flock`; the 5-second polling loop syncs the stage graph, spawns ready stages, and drains monitor events. Signal generation (Manus KV-cache prefix layout), heartbeat/context-health monitoring, tmux session spawn, kill and liveness through `TmuxBackend`, and the memory-spool drain for sandboxed writes are all part of the same daemon loop.

→ [Orchestrator Daemon Loop](patterns/orchestrator-daemon-loop.md)

## Hook Patterns

Hooks read stdin JSON and gate via exit code / `permissionDecision`. Covers input validation (`validate_id`, `safe_filename`), shell/AppleScript escaping, self-update signature verification, sandbox config merging and `permission_mode` resolution, permission-file sync, and the untrusted-value flattening (`inline_safe`) shared across every agent- and operator-facing renderer.

→ [Security, Sandbox & Hooks](patterns/security-sandbox-and-hooks.md)

## Hook Command Matching

Hooks decide what a Bash command INVOKES by scanning argv tokens, not by regexing the command
string — a regex cannot tell an argument's _value_ from its _mention_, so quoted prose was read as
shell. Stripping heredoc and `-m` bodies is now the pre-step; the old regexes survive only as the
unterminated-quote fallback. Path checks key on whitespace, since a real path argument is a
whitespace-free word and a prose payload is not.

→ [Hook Content-Stripping](patterns/hook-content-stripping.md)

## CLI Subcommand Registration Pattern

Registering a CLI command needs Clap (3 files: `cli/types.rs`, `cli/dispatch.rs`, `commands/<newcmd>.rs`) AND the separate hand-maintained completion tables under `completions/dynamic/` — Clap alone leaves a command invisible to shell tab-completion. Also covers TUI rendering modes, the three-tier error-handling convention, the process wrapper/liveness pattern, `toml_edit`-only config writes, the two-tier `loom init`/`plan verify` validation split, the `loom pressure` foreground agent driver, and the confidence-ceiling / best-effort-contract engineering conventions.

→ [CLI, Process & Conventions](patterns/cli-process-and-conventions.md)

## Subagent Hierarchy + Ultracode Guidance

When to fan out flat, when to hand a self-contained sub-system to one `loom-lead-engineer` (opus,
a team of at most 3 typed subagents), when to use a 2-level coordinator→worker hierarchy (leads as
coordinators), and when to reach for agent teams; the model mix for each; and the file-exclusivity
rule that makes parallel subagents safe. Also carries the no-verify doctrine subagents inherit.
Ultracode Workflow fan-out is Claude-only. The main agent starts native Codex workers through
`loom subagents start`. A plan should prefer one ultracode stage over several parallel sibling
stages doing the same operation on disjoint file sets.

→ [Subagent Hierarchy](patterns/subagent-hierarchy.md)

## Base Layer Plus Per-Stage Overlay, Shadowing Wholesale

The pattern that lets parallel worktrees share derived state safely: an immutable base keyed
by the revision it was built from, plus a per-stage overlay holding only what that stage
changed, read as `overlay ∪ (base − overlay's files)`. An overlay entry shadows its base
counterpart **wholesale, never merges with it** — a partial merge produces a view describing
no revision that ever existed.

Reusable rules that come with it: the layout module owns layering and serialization only,
never building or write-timing; and the layering cannot express a DELETION without a
tombstone concept, so plan for one if deletions matter.
→ [architecture/context-retrieval.md](architecture/context-retrieval.md)

## One Door for an Irreversible Operation

`MergeLifecycle::cleanup` is the only path by which any caller may reach
`cleanup_after_merge`, and it refuses unless the stage branch is provably contained in the
target. Removing a side effect from a function is only durable if that side effect gains a
single owner — otherwise the next caller re-adds it locally. Pair it with the rule that a
destructive step which cannot verify its own precondition must decline rather than proceed.
→ [mistakes/merge-cleanup-boundary.md](mistakes/merge-cleanup-boundary.md)

## Stage-to-Daemon Channels

Three routes a stage agent uses to change its own stage state, picked by `DaemonReach`: a live daemon's answer (refusals included, never routed around), a local fallback when nothing is listening, and a worktree spool when the sandbox denies AF_UNIX outright. Covers why the socket alone cannot reach a sandboxed stage, why a spooled request carries no stage id, the relay kinds and their hook mapping, the `Host job:` first line with its exit codes, and why every relay call exits 0.

→ [Stage-to-Daemon Channels](patterns/stage-daemon-channels.md)

## Fanning a UI Out by File: Give the Foundation Module the Shared Helpers First

When a plan splits UI work across parallel workers by disjoint file ownership, a width/truncation/
padding helper written by one worker is invisible to a sibling writing a different file at the same
time — the same defect class gets reimplemented independently in each file that needs it. Have the
worker who runs first and alone (the "W0" foundation module in a staged fan-out) own those shared
helpers explicitly, and name them by path in every later worker's brief. Absent that, budget an
orchestrator convergence pass after the fan-out returns rather than assuming disjoint files stayed
consistent. See [Ledger TUI Rendering](mistakes/ledger-tui-rendering.md) for three independent
instances of this in one stage.

## Draining a Stuck `loom-relay` Ticket Backlog

A relay ticket whose `LOOM_RELAY_V1` line never reached `loom-hooks/loom-relay.sh` (stdout redirected or filtered, a script file, a background call, more than 16 lines in one output) stays in `$LOOM_SCRATCH_DIR`. The recovery depends on the kind:

- **`memory` and `telemetry`.** `loom hook relay` sweeps leftover tickets of these kinds on the next foreground call that allows them, so `loom memory note --help` run alone with its output unfiltered drains the memory backlog; it records nothing. Never rerun the original `loom memory` command: deduplication is by request id, so the note would be recorded twice.
- **`check`.** Swept the same way; rerun `loom check` in the foreground.
- **Control kinds** (`block`, `commit`, `dispute`, `file-dispute`, `handoff`, `verdict`, `merge-resolved`, `freeze-contracts`, `complete`, `subagents:control`). Never swept. Run `loom request status <id>` alone; when it reports pending relay or not found the request was not filed, so rerun the command alone, in the foreground, with stdout unfiltered. Any other state means it was received.

Control tickets older than 60 s stop counting against the 32-ticket quota but stay on disk, up to the 128-ticket scratch limit ([Session Requests Travel Through a Hook-Written Inbox](architecture/security-and-isolation.md#session-requests-travel-through-a-hook-written-inbox)). Manual recovery for sessions on a pre-fix binary, and the root cause: [Status Broadcast Hardening](mistakes/status-broadcast-hardening.md#a-ticket-whose-line-never-reached-the-hook-was-leaked-forever-2026-09-18).

## One Canonical NotFound-Tolerant Delete Helper

`claude::session::remove_if_exists` is the crate's single NotFound-tolerant file delete (added
during `knowledge-bootstrap-command`, replacing the now-removed `pressure::paths::delete_file`).
Callers that want delete-if-present, warn-don't-fail semantics (e.g. `bootstrap::remove_brief`)
wrap it rather than hand-rolling an `fs::remove_file` + `ErrorKind::NotFound` match. Reach for it
before writing a new one.

## Verification v2 Patterns

- **Freeze what an agent authored, re-run it later.** Contract tests are hashed and copied at freeze; completion checks
  the hashes and re-runs each through the certified criteria cache. The freeze runs them in a confined host-job child (`host_verify/freeze.rs`) and the daemon process itself never executes them.
  Detail: [contract-phase](architecture/contract-phase.md).
- **Level-triggered monitor events that carry the session id.** `ContractPhaseFinished` and `ContractSessionEnded` are
  re-raised each tick while the stage still names that session, so a failed handler retries and a stale event cannot
  act on a successor.
- **A daemon handler returns `Response::Error` for a permanent refusal and `Err` only for a retryable failure.** The
  spool drain retries an `Err` each tick without truncating; a permanent refusal returned as `Err` wedges it.
- **A gate anchors on the latest well-formed record** (review round, integrity acceptance), never on `last()`, and its
  failure message quotes the malformed neighbour. Acceptance stores are upserts by event id.
- **Pay for ledgered growth by moving a unit, not raising the ledger.** A new `Stage` field grows the one full
  `Stage::default` literal; group counters in a `#[serde(flatten)]` struct (`stage.tally`), move tests to a sibling
  test module file, or extract a helper. Pin the accepted shape with a test.
- **Git reads inside gates use plumbing** (`diff-index -z`, `ls-files`, `cat-file`, `merge-base`), never porcelain that
  can refresh the index, and take the merge base with the configured target so the base's later commits are not
  counted as stage changes.
- **Degraded modes are reported.** No base graph layer, an unchecked file in definition-site exclusion and a language
  without an extractor each produce a note or stderr warning and never a false gap.

## Optional Status Field From a Daemon-Written File

A field the daemon derives slowly (token flow) gets its own thread that persists a compact file; the collector reads it bounded (`read_bounded`: no-follow, non-blocking, size-capped), keeps it only while fresh, and sanitizes strings and numbers at that boundary. The key is absent when stale, the web schema marks it optional, and a frame whose only defects sit under that key drops the block alone, so ordinary status always wins over the overlay. Shedding rules keep the file under a quarter of the response frame. Instance: [architecture/usage-evidence.md](architecture/usage-evidence.md#collector-boundary).

## Remote Control Capability/Preflight/Resolve Pattern

The three-phase shape for driving an external agent binary: detect capability, preflight the
environment, then resolve the concrete invocation. Keeps unsupported combinations failing
early with an actionable message instead of mid-run.

→ [Remote Control Pattern](patterns/remote-control.md)

## Doctrine Blocks, Fail-Safe Gates, and Shell Matchers

Guidance that must appear byte-identically on several surfaces needs an equality test, not N
greps; privilege lookups from state files must treat ambiguity as refusal; and shell-command
classification in a hook has a specific normalise-then-tokenise shape.

→ [Doctrine & Fail-Safe Patterns](patterns/doctrine-cross-surface.md)

## Tiered Knowledge Hierarchy

The knowledge base is **two-tier**. Tier-1 files (`architecture.md`, `patterns.md`, …) hold
short summaries that link out; tier-2 topics live at `<category>/<slug>.md` and hold the detail.
`INDEX.md` is generated: every knowledge write and `loom knowledge sync` rewrite it.

Reading protocol: index first, then the tier-1 summary for your area, then only the tier-2
topics you actually touch. Writing protocol: a tier-1 section that grows past ~40 lines is spilled
into a topic and replaced by a 2-4 line summary plus a relative link.

A human-readable title pointing to `category/slug.md` in a **tier-1** file is the house convention:
relative, `.md` extension, no `./`, no anchor. No audit enforces it: no link-form check exists in the
tree. See [Knowledge Hierarchy](architecture/knowledge-hierarchy.md) for the mechanics and the
`catalog::build` diagnostics that actually run.

## Offline File Harness for a Visual Review Under a No-Network Sandbox

When a stage sandbox denies loopback TCP (see
[mistakes/sandbox-tooling-and-network.md](mistakes/sandbox-tooling-and-network.md#a-stage-sandbox-can-deny-loopback-tcp-even-while-the-server-reports-listening-but-not-always-2026-09-12))
but a plan step needs a real browser render for review, build the harness as static
files instead of a server: `vite build --base ./` produces a bundle loadable via
`file://`; wire real routes with `createMemoryRouter` at the URL under review (e.g.
`/?settings=1`); stub `fetch` with the plan's own fixture JSON and stub `WebSocket` so
the app never tries the network; screenshot with Playwright's `chrome-headless-shell`
launched with `--allow-file-access-from-files` (required for `file://` fetches of
sibling assets). Keep the harness itself out of the reviewed bundle (e.g.
`web/node_modules/.harness/`) and write any screenshots inside the worktree proper, not
under `node_modules/` — the Read tool's worktree guard opens images by path, and a
`node_modules`-nested directory is easy to exclude by accident from later tooling.

## Progressive Merge and Conflict Recovery

Dependencies merge to main before dependents start; `MergeLock` serializes concurrent merges. Covers the merge-conflict recovery flow (anti-respawn signal, attribution-aware recovery via `attribute_main_repo_merge`, the pure `route_complete_for_conflicts` routing helper), the three-file dispute authority split, and the plan-amendment atomic write.

→ [Merge & Recovery](patterns/merge-and-recovery.md)

## Canonical Helpers

One implementation per cluster: current branch, repo root and HEAD, change listings, status parsing, stage blocking, appends and JSONL reads, atomic writes, bounded reads, frontmatter boundary, lexical paths, text, hash and time helpers, process groups. The table, the kept copies with their reasons, and the git helper properties are in [canonical-helpers](patterns/canonical-helpers.md); the drift bugs the consolidation fixed are in [consolidation-drift](mistakes/consolidation-drift.md).

## Shared Git Test Fixtures

Tests that need a repository or run git use `loom/tests/test_support/git_repo.rs` (`crate::test_git` in the lib): isolation written once, `TestRepo::builder()`, checked runners, and a guard test that rejects local copies unless a file carries a `bespoke-git-fixture` marker. See [canonical-helpers](patterns/canonical-helpers.md#shared-git-test-fixtures).

## One Resolver With a Shell Twin

A value that Rust, hooks and the web all need (the docs root) has one Rust resolver (`fs/docs_root.rs`), one shell copy in `loom-hooks/_bounded.sh` for hooks that run without loom, and a parity test (`fs/docs_root/shell_parity_tests.rs`) that runs both over the same names and the remap line. Sessions export the resolved value (`LOOM_DOCS_ROOT`); static text that cannot carry it stays literal and gets a one-line remap. Details: [Docs Root](architecture/docs-root.md).

## Hooks Deliver the Answer

A hint that names a command was followed about 1% of the time (7 of 680 firings); a hook that carries the result needs no follow-up. `graph-answer`, the worker and reviewer briefs and the quick `loom map` path apply it; `loom usage` (section `retrieval`) re-measures adoption. → [Hooks Deliver the Answer](patterns/hooks-deliver-the-answer.md)
