# W1 — Rollout discovery retry, native-unit attribution, final scan on a stopped run

Tier: sonnet (`loom-software-engineer`). You are a leaf worker: spawn no subagents, run no git,
touch only the files you own. The frozen contract files listed below are read-only.

## Files you own

- `loom/src/tokens/discover.rs`
- `loom/src/tokens/discover_tests.rs`
- `loom/src/tokens/discover_native_tests.rs`
- `loom/src/tokens/accumulate.rs`
- `loom/src/tokens/accumulate_tests_models.rs`
- `loom/src/tokens/flow_build_tests.rs`
- `loom/src/tokens/checkpoint_tests.rs`
- `loom/src/daemon/server/orchestrator.rs`
- `loom/src/daemon/server/orchestrator_tests.rs`

Read-only (frozen contracts): `loom/src/tokens/discover/contract_tests.rs`,
`loom/src/tokens/accumulate/contract_tests.rs`,
`loom/src/daemon/server/orchestrator/contract_tests.rs`.

No other worker touches these files. W3 owns `loom/src/tokens/model.rs`; do not edit it.

## 1. Miss retry with backoff (`loom/src/tokens/discover.rs`)

Today `MISS_RETRY_SECS = 600` (`discover.rs:23`): a Codex thread whose rollout is absent on the
first pass that sees it is not looked up again for ten minutes, while the tracker ticks every 5 s.

Change:

- `ThreadLookup` (`discover.rs:44-48`) gains `#[serde(default)] pub(super) misses: u32`: how many
  lookups in a row found no rollout. `#[serde(default)]` keeps a checkpoint written before this
  change readable; do not bump `CHECKPOINT_VERSION`.
- Remove `MISS_RETRY_SECS`. Add `pub(super) const MISS_RETRY_BASE_SECS: i64 = 5;` and
  `pub(super) const MISS_RETRY_MAX_SECS: i64 = 60;` and a private
  `fn miss_retry_secs(misses: u32) -> i64` returning `min(BASE * 2^(misses-1), MAX)` for
  `misses >= 1` (5, 10, 20, 40, 60, 60, ...) and `BASE` for 0. Use a checked or saturating shift;
  a `misses` value planted in the checkpoint file must not overflow or panic.
- In `resolve_threads` (`discover.rs:199-227`) a recorded miss is due when
  `now.saturating_sub(lookup.checked_at) >= miss_retry_secs(lookup.misses)`. When a due thread is
  looked up and missed again, store `misses = previous + 1` (saturating) with `checked_at: now`;
  a first miss stores `misses: 1`; a found rollout stores `misses: 0`.
- The sessions tree is still walked at most once per pass, and only when a thread is due.
- Rewrite the doc comments on `discover` and `resolve_threads` to the new rule. Keep the sentence
  about macOS private roots: a running macOS worker's rollout is still a miss until the boundary's
  reclaim moves it to the host sessions tree; with the backoff it is found within 60 s of that.
- `final_scan`'s clearing of misses (`tracker.rs:171-179`) stays as it is; you do not own
  `tracker.rs` and need no change there.

Tests:

- `discover_tests.rs:101-127` (`missed_rollout_is_looked_for_again_only_after_the_retry_delay`)
  and `:130-160` (`a_planted_checked_at_cannot_overflow_the_retry_age`) pin the 600 s rule and
  import `MISS_RETRY_SECS`. Rewrite them for the backoff: not due before the delay, due at it, the
  delay doubling to the 60 s cap, and a planted `checked_at` or `misses` (`i64::MIN`, `u32::MAX`)
  neither panicking nor disabling the retry.
- `checkpoint_tests.rs:43` builds a `ThreadLookup` literal: add the field. Add one assertion that
  a checkpoint JSON without `misses` still loads.
- `discover_native_tests.rs:65-101`
  (`a_macos_workers_rollout_is_found_once_its_private_root_is_reclaimed`) calls `discover` through
  `discover_fixture` (`:41-43`), which builds a fresh thread map per call and so never meets the
  miss cache. Add a helper that takes the map, and make this test use ONE map for the call before
  the reclaim and the call after it, with the second `now` 5 s later. Leave the other tests on
  `discover_fixture`.

## 2. Archived rollouts (`loom/src/tokens/discover.rs`)

`rollout_files` (`discover.rs:265-274`) walks `<codex root>/sessions` only. When no explicit
`sessions_root` is given, also collect `<codex root>/archived_sessions` into the same
`CodexDiscovery` when that directory exists, sessions first (so `rollouts_by_thread`, which keeps
the first path per thread, prefers a live rollout). `provider_data/codex_discovery.rs:25-34` is
the pattern. An explicit `sessions_root` is walked alone, as today. No new test: the default root
comes from `HOME`, which tests must not depend on.

## 3. Native-unit model and effort fallback (`accumulate.rs`, `discover.rs`)

`AgentFlow.effort` falls back to the unit's requested effort (`flow_build.rs:110-113`), but
`add_model_usage` (`accumulate.rs:237-239`) books usage under `self.model` or `unknown` and
`self.effort` with no fallback, so the by-model totals and `plan-stats.json` can disagree with the
agent row.

Change:

- `NativeUnit` (`accumulate.rs:25-30`) gains `#[serde(default)] pub(super) model: String`: the
  model the unit was admitted with. Update its doc comment.
- `all_stage_threads` (`discover.rs:175-190`) fills it from `thread.requested_model`
  (`native_worker/index.rs:51-58`).
- `add_model_usage`: model is `self.model`, else the unit's `model` when the agent has a unit and
  that string is not empty, else `UNKNOWN_MODEL`; effort is `self.effort`, else the unit's
  `effort` when the agent has a unit. An agent without a unit behaves exactly as today
  (`accumulate_tests_models.rs:108-125` must keep passing unchanged).
- Every `NativeUnit { .. }` literal needs the field: `discover_native_tests.rs:21`,
  `flow_build_tests.rs:314`.
- Add a unit test in `accumulate_tests_models.rs`: a Codex agent with a unit whose rollout sends a
  `turn_context` without `effort` books the following usage under the unit's effort.

## 4. Final scan on a run that did not succeed (`daemon/server/orchestrator.rs`)

`finish_orchestration` (`orchestrator.rs:177-193`) returns `TerminalOutcome::Incomplete` and
`TerminalOutcome::FinalizationFailure` without a final token scan, so usage written after the
tracker's last tick, and every thread still in the miss cache, stays out of `checkpoint.json` and
`flow.json`.

Change: add a private `fn refresh_token_flow(work_root: &Path)` that calls
`crate::tokens::final_scan(work_root, None, chrono::Utc::now().timestamp())` and logs an
`Incomplete` scan or an error with `tracing::error!`, changing no outcome. Call it before the
`Incomplete` return and before the `FinalizationFailure` return. It never calls `finish_plan`:
plan statistics are still published only by `publish_plan_stats` on success. `final_scan`
registers in-memory totals with `plan_totals::register`, which replaces the entry for that work
root (`plan_totals.rs:99-115`), so a later successful run's scan overwrites it. Update the doc
comment of `finish_orchestration`. Add or adjust tests in `orchestrator_tests.rs` (the fixtures
near `:137`, `:210-230` and `:291` show how a work dir and a transcript are seeded): a failed
result still leaves `plan-stats` unpublished.

## Invariants

- No usage is counted twice: a rollout found on a later retry is read from offset 0 once.
- A thread that never writes a rollout costs at most one sessions-tree walk per 60 s.
- A run that did not succeed publishes no plan statistics.

## Checks

```bash
cargo fmt --manifest-path loom/Cargo.toml
cargo test --manifest-path loom/Cargo.toml --lib tokens::discover
cargo test --manifest-path loom/Cargo.toml --lib tokens::accumulate
cargo test --manifest-path loom/Cargo.toml --lib tokens::checkpoint
cargo test --manifest-path loom/Cargo.toml --lib tokens::flow_build
cargo test --manifest-path loom/Cargo.toml --lib daemon::server::orchestrator
cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
```

Never run the full suite. Record mistakes and surprises with `loom memory note` at once. Report:
files changed, each check with its result, anything unresolved.
