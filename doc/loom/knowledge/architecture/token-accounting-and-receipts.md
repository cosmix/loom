---
aliases:
- loom usage
- read receipts
- native invocation records
- subagents wait
- worker brief
sources:
- loom/src/commands/usage/mod.rs
- loom/src/commands/usage/provider_types.rs
- loom/src/commands/usage/provider_normalization.rs
- loom/src/commands/usage/transcript_merge.rs
- loom/src/commands/usage/claude_provider.rs
- loom/src/commands/usage/codex_provider.rs
- loom/src/commands/usage/receipt_provider.rs
- loom/src/commands/usage/comparison.rs
- loom/src/commands/usage/comparison_validation.rs
- loom/src/models/execution_receipt.rs
- loom/src/quota/history.rs
- loom/src/verify/criteria/cache_contract.rs
- loom/src/commands/hook/worker_brief.rs
- loom/src/commands/hook/pre_compact.rs
- loom/src/plan/schema/structural_checks/worker_table.rs
- loom/src/orchestrator/signals/tests_size.rs
- loom/src/orchestrator/signals/cache.rs
- loom/src/orchestrator/signals/format/codex.rs
- loom-hooks/post-tool-use.sh
- loom-hooks/read-guard.sh
- loom-hooks/_read_discipline.sh
- loom-hooks/spawn-guard.sh
- loom-hooks/pre-compact.sh
- loom/src/hooks/guard/discipline/poll_guard/mod.rs
- loom-hooks/_read_ledger.sh
- loom-hooks/knowledge-orient.sh
- loom/src/commands/usage/native_threads.rs
- loom/src/commands/usage/codex_scope.rs
- loom/src/native_worker/index.rs
- loom/src/commands/subagents/wait/mod.rs
verified: c8c167bb2dbba1c5ec65b7b9c61130873a249da2
---

# Token Accounting And Receipts

> Ledger

## Scope and Evidence

This page covers the provider ledger behind `loom usage`, offline comparison and run evidence, the certified criterion cache, and worker brief delivery. Stage Codex attribution joins native invocation records to rollout threads. Provider execution receipts are a separate input to `loom usage --receipts-root`.

## Hook Phases

| Event (hook)                                           | Delegate           | Effect                                                                                                                        |
| ------------------------------------------------------ | ------------------ | ----------------------------------------------------------------------------------------------------------------------------- |
| PreToolUse:Read (`read-guard.sh`)                      | none (shell only)  | rule 1 line-count advice and the sibling-read advisory from `_read_ledger.sh`; no Rust delegate runs                          |
| PostToolUse (`post-tool-use.sh`)                       | `context-ceilings` | ceiling pair, cached per session; bound 3 s                                                                                   |
| PreToolUse:Task/Agent (`spawn-guard.sh`)               | `worker-brief`     | files the delivery record and returns the brief, which goes to the brief handoff; Codex-bound types are skipped; bound 5 s    |
| PreCompact (`pre-compact.sh`)                          | `pre-compact`      | stage sessions: deletes the session's prompt delivery record; bound 3 s                                                       |
| SessionStart, source `compact` (`knowledge-orient.sh`) | `pre-compact`      | ordinary sessions, which have no PreCompact hook: same reset; bound 3 s                                                       |

Registrations: `loom/src/fs/permissions/hooks/config.rs` (global guards) and the session
`HookEvent` set. Every delegate runs through `loom_run_bounded` and every failure is a silent
no-op: `post-tool-use.sh` discards the delegates' stderr, so a delegate that never writes looks
exactly like one that has nothing to write (see
[Worker Briefs Vanished Under a Fixed Hook Bound](../mistakes/hooks-shell-portability.md#worker-briefs-vanished-under-a-fixed-hook-bound-2026-10-20)).

## Provider Ledger (`loom usage`)

`loom usage` normalizes each provider's telemetry into `NormalizedEvent` rows and a
`ProviderLedger` (`loom/src/commands/usage/provider_types.rs`, schema 1). The neutral
`provider_data` module owns shared session/Codex inventory and Claude normalization;
CLI, status and live token discovery consume it without core-to-command dependencies. The
clap surface is `UsageArgs` in `commands/usage/args.rs`. Rules:

- **Providers stay separate.** `Provider` is Claude, Codex or agy; `--provider` defaults to claude, and `--provider all` lists the three.
  Provider vectors are never added together or translated into each other's accounting.
- **Unknown is not zero.** Every `ProviderTokenVector` field is an `Option`; a missing dimension
  stays missing through totals (`MeasuredTotal`).
- **Provenance.** Only `MeasuredCanonical` counts as measured (`ProvenanceStatus::is_measured`).
  Rows sharing a request/response id with identical timestamp and tokens keep the first as
  canonical and mark the rest `DuplicateExact`; any disagreement marks the whole group
  `AmbiguousConflict` (`provider_normalization.rs::classify_by_id`). Other states: `Synthetic`,
  `ZeroUsage`, `UnknownUsage`, `FallbackCoverage`.
- **Claude streams.** Duplicate rows of one streamed message merge to the latest whole usage
  vector by `(timestamp, line_ordinal)` (`provider_data::supersedes`, consumed by
  `transcript_merge.rs` and the live tracker). Nested cache-write counters supply an absent
  flat total through the shared `provider_data::claude` parser. When the 5m/1h cache-write
  split contradicts the cache-creation total, the split is nulled rather than guessed; the legacy
  `TokenUsage` keeps the reconciled value (`claude_provider.rs::claude_tokens`).
- **Codex.** `CodexDirect` rows normalize `token_usage_record` `payload.usage`. `CodexFallback` rows
  normalize `token_count` `last_token_usage` and use the last/total pair only to suppress consecutive duplicate
  snapshots (`loom/src/commands/usage/codex_provider.rs::direct_row`). Fallback rows remain coverage evidence, tagged
  `FallbackCoverage` and reported as `fallback_coverage_totals`; they are not derived cumulative deltas.
  Project, stage and plan scope filter eligible threads and rows before response-ID classification, so foreign copies cannot change selected-row provenance.
- **Agy.** Rows come from the project's native-worker journals (source kind `agy-native`, `agy_provider.rs`): one row per answered prompt from the supervisor's `Usage` events, with direct stage attribution. A journal whose session id fails `is_safe_id` is still counted by `loom usage` though it gives the live tracker no source ([agy quota and accounting](agy-quota-and-accounting.md)). Receipts stay Claude and Codex.
- **Execution receipts** (`--receipts-root`, `loom/src/models/execution_receipt.rs`, schema 1) are
  a protocol for an external producer; nothing in the tree writes them. A 5m/1h split mismatch
  marks the split unknown instead of rejecting the receipt (`receipt_provider.rs`).
- **Attribution.** `Attribution.stage_state` is `Known`, `Unknown` or `NotApplicable`. New
  attribution never infers a stage from a project slug. The requested model of a subagent row
  comes from `spawn_join.rs`, which pairs hook spawn requests to Claude lifecycle starts by
  agent type and second-resolution timestamps; `ambiguous` marks a pair it cannot decide.
- **Spawn tree.** The transcript report reads each subagent's spawning agent from the
  `agent-<id>.meta.json` sidecar and prints a **Teams** block; `parent_model` compares a member with
  its spawning agent, the main session for a top-level subagent. `loom subagents list` shows the same
  parent in its `PARENT` column and `--json` rows, read in `commands/subagents/render.rs` only, because
  the watch's classifier runs on every poll. Neither the hook ledgers nor `spawn_join.rs` record a
  caller ([usage-evidence.md](usage-evidence.md#attribution-without-a-hook-ledger)).
- **Project transcripts.** `--project` (default: this repository) reads the repository's slug,
  its live `.worktrees/*` slugs and the slugs of worktrees loom has since removed
  (`<slug>--worktrees-<stage>` under the Claude root; the separator keeps a sibling project
  `<slug>-other` out, `discovery.rs`).
- **Completeness and Codex scope.** Project, stage and plan selection use native invocation records to resolve eligible Codex threads. Reports mark unavailable scope, ambiguous thread ownership and missing expected threads. See [Usage Evidence](usage-evidence.md#codex-scope).
- **State root.** `--forward-receipts-root` names the selected project's Loom state root and conflicts with `--all`.
- **Time.** `--since` takes a duration (`7d`), an ISO date or an RFC3339 instant; `--until` is an
  inclusive RFC3339 instant (`time_range.rs`). Both bound event timestamps, not file mtimes.
- **Run evidence** (`--run-evidence <declaration.json> --project <dir> --since <rfc3339> --until
<rfc3339>`) writes the `RunEvidence` that `--compare` pairs, measuring only the stages that
  started inside the window, refusing in-scope usage from an undeclared provider and mapping
  review severities to critical, high, medium and low
  ([details](usage-evidence.md#run-evidence)).
- **Quota history** (`loom/src/quota/history.rs`). The poller appends a point after each successful
  poll (`record_successful_observation`, best effort); `read_history` never mutates the cache and
  reports `malformed`, `unsupported_schema` and `nonmonotonic` row counts plus a source state.
  Continuity between two points compares both windows: a `resets_at` more than
  `RESET_TOLERANCE_SECS` (300) apart is `Reset`; a missing window on one side, a missing reset
  time, or a lower `used_percent` under the same reset is `Unknown`, and `Unknown` wins over
  `Reset` ([usage-evidence.md](usage-evidence.md#history-consumers)).

## Offline Comparison (`loom usage --compare`)

`loom usage --compare <artifact.json> [--json]` evaluates a version-1 paired experiment offline. It
discovers no transcripts, polls no provider, and changes no model, cache policy or stage; it never
rolls anything back.

**Artifact contract** (`commands/usage/comparison_schema.rs`, `deny_unknown_fields`):
`schema_version: 1`, an `intervention` manifest and `pairs`. The manifest names the intervention,
the baseline and candidate implementation revisions, the changed dimensions
(`implementation-revision`, `provider-assignment`, `model-assignment`, `effort-assignment`), and
optionally `token_rule` and `latency_tolerance_ms`; any unlisted workload, input, environment,
contract, model or effort difference makes a pair incomparable. Each pair holds an opaque
`work_unit_id` plus `baseline` and `candidate` runs. A run
records workload and fixture ids, source-input revision and digest, environment and
acceptance-contract ids, implementation revision, provider/model/effort assignments, acceptance and
semantic-completion evidence, required checks, independent review dimensions, unresolved findings,
omissions, retry/fix counts, both latency measures, accounting provenance, provider-native token
vectors and optional quota intervals. Identifiers are bounded and may not contain path separators,
so prompts, output, paths, secrets, prices and account identity stay out of the artifact.
Artifacts over 16 MiB are refused.

**Token-proxy verdict** (`comparison_token.rs`): raw normalized dimensions compared within each
provider. Claude and Codex vectors stay separate, composite totals are not added to their
components, Codex reasoning is not added to output, and Codex tokens never pass through Claude
S1/S2/S3 weights. With no `token_rule`, an improvement needs no increase in any comparable
dimension and a strict decrease in at least one; a provider transfer, a cache-category trade-off,
a missing dimension or an unchanged vector is inconclusive.

**Declared net-total rule** (`"token_rule": "net-total"`, `comparison_net.rs`): per provider, a
pair's net is `resident_input_tokens + output_tokens`, and the rule judges the mean
baseline-minus-candidate difference over all usable pairs against 2 standard errors (sample
variance, `n - 1`): `reduction`, `regression` or `within-noise`. A provider with fewer than 3
pairs is `insufficient-pairs`, one with an absent dimension is `missing-dimension`
(`missing-token-dimension`), and any pair whose two runs name different providers is
`cross-provider-transfer`; all are inconclusive. A regression rejects (`net-total-regression`),
noise is inconclusive (`net-total-within-noise`). The rule replaces dominance for tokens only;
report-level reason codes still list pair-level dominance reasons next to a supported verdict.
Quality and the quota check keep their per-pair veto: any rejected pair quality or rejected
subscription verdict rejects the report, while an inconclusive subscription verdict does not
hold back net-total support (quota resolves whole percents only).

**Latency.** Without `latency_tolerance_ms`, each pair compares critical-path and notification
latency strictly (any increase rejects, an absent value is `missing-latency-evidence`). With it,
`comparison_latency.rs` judges the mean increase across pairs against the tolerance for each
measure: over it rejects (`critical-path-regression`, `notification-latency-regression`). A
measure absent from every pair is unmeasured: critical path is `missing-latency-evidence`
(inconclusive); notification is reported as `notification-latency-unmeasured` and does not
block support. A measure present in some pairs only is `missing-latency-evidence`. Produced
run evidence always carries `notification_latency_ms: null`, so it needs the declared tolerance
to reach `supported-candidate`.

**Subscription verdict**: quota observations only, never token weights or API prices. Support
needs matching provider/window sets and reset identities, same-reset continuity, known precision,
no unrelated concurrent use, no worse consumption in any interval, and a reduction larger than the
combined measurement uncertainty in at least one. Two `resets_at` values within
`RESET_TOLERANCE_SECS` (300 s) are one reset, and interval lengths match when they differ by at
most one poll interval (`POLL_INTERVAL`, 180 s; `comparison_quota.rs`). A token-proxy improvement
never becomes a subscription verdict on its own; the overall verdict also needs complete quality
and latency evidence. With no declared rule, one regression in any pair rejects the candidate (no
averaging); "no averaging" holds only for an artifact that declares neither `token_rule` nor
`latency_tolerance_ms`.

**Exit codes**: 0 supported, 1 rejected (an observed quality, latency or consumption regression), 2
inconclusive, including malformed or oversized artifacts (reason code in `--json`).

Implementation choices behind it:

- A duplicate run id is a data-integrity failure, so it is inconclusive, never a rejection
  (`comparison_validation.rs`).
- Comparison mode rejects explicit selection flags (transcript selection, provider, root, project,
  stage, plan, window); `--json` stays allowed. `UsageArgs` keeps them as `Option` and applies
  defaults at the use site, so `has_explicit_selection` (`usage/args.rs`) is a pure function
  of what clap parsed; an argv rescan against a hand-kept flag list would drift silently.
- The artifact reader is local to `comparison.rs` (`take(limit + 1)` plus a post-read recheck,
  16 MiB). `fs/safe_read.rs::read_bounded` cannot serve it: it takes a root plus a relative path
  and opens every component no-follow, so an operator path through a symlinked `/tmp` would be
  refused.

The evidence that feeds it is produced by `--run-evidence` ([Live Paired Trials](usage-evidence.md#live-paired-trials)).

## Criterion Cache Contract

`loom/src/verify/criteria/cache_contract.rs` defines `CriterionContract`, a lossless description
of everything that changes a verdict (command, simple or extended kind, expected exit, output
predicates, empty-stderr flag, timeout, confinement, input fingerprint). Only a certified, fully
evaluated pass is stored (`CACHE_RECORD_VERSION` 4, 4 KiB diagnostic tails); unknown eligibility
misses. The key hashes `PATH` and the resolved executable identity, so any test that asserts a hit,
a miss or key stability must be `#[serial]` against tests that rewrite `PATH`.

## Worker Brief Lifecycle

`loom/src/commands/hook/worker_brief.rs` gives each typed Task/Agent worker a scoped retrieval
brief. `spawn-guard.sh` runs `loom hook worker-brief` only inside a live stage session (the `GATE_PASSED` gate), and
skips it for Codex-bound types (`codex:*`): Codex units read the brief from
loom's Codex `UserPromptSubmit` hook (`fs/permissions/codex_hooks.rs::desired_hooks`). The delegate builds
a query from the stage, the worker description and paths the prompt declares (plus
`StageQuery::dependency_paths`), caps the query text at `WORKER_QUERY_MAX_BYTES` (2,048, cut with
`floor_char_boundary`), calls `retrieve_for_stage` once per spawn, drops plan documents from the
pack (required items removed that way are reported as unmet), and returns `{nonce, brief}`.
`issue` returns nothing when the pack is empty with no declared skills, when the encoded envelope
exceeds `max_payload_bytes` (16,384), or when `store_record` fails. On success `store_record` files
`<key>.json` at issue under a directory lock, keyed by
`worker_recipient_id(stage, parent session, nonce)`; no `.pending` file and no bind step exist, and
`subagent-start.sh` does not call the delegate. `spawn-guard.sh` bounds the delegate at 5 s, accepts
only an object with exactly `brief` and a 32-hex `nonce`, and leaves the brief in the brief handoff;
`subagent-start.sh` claims it and delivers it as SubagentStart `additionalContext`, cut to fit the
10,000-character limit ([Brief Handoff](hook-system.md#brief-handoff-spawn-guardsh-to-subagent-startsh)).
A delegate killed after `store_record`, an entry no start claims, or a cut brief leaves a record for
bytes the worker never got; that is accepted because a delivery record is an optimisation.

Worker records are loaded by `load_deliveries` (`context/delivery.rs::load_deliveries`), so a dependent
stage's `dependency_chunk_ids` sees what its dependencies' workers were given. They suppress
nothing for the worker's own prompt hook: `delivered_to_session` matches only the session's prompt
recipient and the `LOOM_SESSION_ID` spawn record (`context/delivery/session.rs::delivered_to_session`), so a
suppression consumer for them is future work (see
[concerns](../concerns/token-accounting-and-proof-defects.md)).

**Why the bounds are what they are.** Retrieval time grows with query length, and
`spawn-guard.sh` kills the delegate at its bound with no brief and no record. Measured on the
recorded token-core spawn: a 2,048-byte query takes 1.66 s, about 15.6 KB takes 13 s, and a
12.1 KB envelope replay takes 7.8-9.6 s. The 2,048-byte cap and the 5 s bound keep the replay at
2.06 s on the release binary. A debug build runs retrieval about 4x slower (11.9 s), so time hook
delegates with a release build; see
[Worker Briefs Vanished Under a Fixed Hook Bound](../mistakes/hooks-shell-portability.md#worker-briefs-vanished-under-a-fixed-hook-bound-2026-10-20).

A Rust hook writer must resolve the state root through `WorkDir` the way `context::delivery` does:
inside a worktree `.loom/work` is a symlink, and loom's safe writers open roots `O_NOFOLLOW`, so a
writer that joins the raw env path silently writes nothing.

`plan/schema/structural_checks/worker_table.rs` adds advisory warnings for an optional worker table
in a stage description (a path claimed twice, a path outside the stage's `files`). Real plan tables
are YAML-indented and have no Markdown divider row; the parser accepts that shape.

## Read Advisories and Reread Measurement

The read gate (rule 1 of `loom_read_discipline_check`) is deny-once inside a live stage: an agent's first whole read of a large file that has an outline is denied with `loom map --outline` and its repeat passes; a file with no outline only warns, and `[hooks] read_gate = false` turns the denial into a warning. Rereads are measured after the fact by the `reads` section of `loom usage`, where `same_transcript_rereads` counts a denied attempt plus its retry. Full rules, ledgers and measurement: [Read Gate](read-gate.md).

## Signal Caps and the IV Gate

`loom/src/orchestrator/signals/tests_size.rs` pins `CLAUDE_MD_TEMPLATE_MAX_BYTES` at 20,131 bytes, `ORCHESTRATION_SKILL_MAX_BYTES` at 20,530 (`skills/loom-orchestration/SKILL.md`, loaded by every stage main session), `STABLE_PREFIX_MAX_BYTES` at 8,192, `STANDARD_SIGNAL_BOILERPLATE_FLOOR_MAX_BYTES` at 10,240 and `PLAN_OVERVIEW_MAX_BYTES` at 4,096. The overview cap mirrors `MAX_PLAN_OVERVIEW_BYTES` in `orchestrator/signals/generate/context.rs::MAX_PLAN_OVERVIEW_BYTES`. Trim doctrine before raising a cap.

The IV stable prefix (`INTEGRATION_VERIFY_OVERRIDE`, `orchestrator/signals/cache.rs`) permits the orchestrator and reviewers to run full checks through `loom check integration-verify [--criterion <n>]`. Matching requests join or reuse cached passes; after a review fix the orchestrator re-evaluates invalidated checks.
