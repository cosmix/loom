Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagent-tokens / b2-usage-scope

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Starts when b1 returned (it calls `tokens::children::{child_threads_in, child_tokens}`). Why: the scoped `loom usage` join decides which rows of the shared Codex store are a stage's; a wrong rule counts the user's own sessions or another worker's as this plan's.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed: every fixture you build from it carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the probe's (`loom subagents probe`, which the daemon starts by itself, NS3); where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS7 for `loom usage` (and through it plan 2's export, which reads the same rows): a Codex child's rollout rows count for its stage when the unit's journal names the child, its replayed rows (stamped before the child's start) never count, and a stage whose children's tokens were not reported says so in the report's completeness lines. agy child rows (`Usage` events with `child`) are already the unit's through `index::usage_in`; they gain nothing but the not-reported line.

## Files you own

- `loom/src/commands/usage/native_threads.rs` (children join the thread index)
- `loom/src/commands/usage/native_threads_children_tests.rs` (new; declared in `native_threads.rs`)
- `loom/src/commands/usage/codex_scope.rs` (per-thread `not_before`; the main agent wrote its contract module line)
- `loom/src/commands/usage/codex_scope_children_tests.rs` (new; declared in `codex_scope.rs`)
- `loom/src/commands/usage/provider.rs`, `provider_types.rs`, `completeness.rs` (one diagnostic: field, copy, line)

Read only: `tokens/children.rs` (b1), `codex_scope_tests.rs` (row helpers to copy), `completeness.rs` tests, the contract file `commands/usage/codex_scope_children_contract_tests.rs`.

## Read first

- `native_threads.rs::NativeThreads::load`: per stage, `index::threads_in(&records)` → `StageThread { thread_id, observed_at: started_at, stage_id }`; `agy_usage` from `index::usage_in`.
- `codex_scope.rs`: `CodexScope::Threads { threads, in_window, ambiguous }`; `apply` drops a Codex rollout row whose `codex_thread_id` is not in `threads` (counted as `foreign_rows`) or that has `codex_thread_conflict`; `missing_threads` counts in-window threads with no row. `NormalizedEvent.event_timestamp` is each row's time.
- `provider.rs` copies `ScopeOutcome` into the diagnostics; `completeness.rs` renders `missing_forward_threads`.

## The change

1. `StageThread` gains `pub(super) not_before: Option<DateTime<Utc>>`; `NativeThreads::load` adds `crate::tokens::children::child_threads_in(&records)` after `threads_in`, each with `not_before: Some(started_at)` (parents `None`), and computes `unreported_children`: the count of `child_tokens(root, None, &stage_id)` entries with `!reported`, over the selected stages (store it on `NativeThreads`; compute only when `scope_available`).
2. `CodexScope::Threads` gains `not_before: BTreeMap<String, DateTime<Utc>>`, filled from the selected threads. `apply`: a row of a thread with `not_before` whose `event_timestamp < not_before` is removed and counted in a new `ScopeOutcome.replayed_rows` (never in `foreign_rows`). Rows are filtered after their figures were computed, so a counted row's figure is its own growth (read `codex_provider.rs` to confirm how a row's figure is derived from the running total; if a dropped replay row would make the next row's figure include the replayed total, report it and stop: the fix belongs in the shared parser and needs the owner).
3. Diagnostics: `unreported_child_tokens: usize` and `replayed_child_rows: usize` copied in `provider.rs`; `completeness.rs` prints, when non-zero, `<n> subagent(s) of native workers reported no token figures of their own; their tokens are not in these totals` and `<n> rollout row(s) a subagent replayed from its parent's history were not counted`.
4. Unattributed figures are shown, never dropped (NS2 on real units). Among the rows `apply` removes as foreign, count apart those whose project (the base name of the rollout's working directory, which `codex_provider.rs` keeps per rollout at 62beb743c) is the id of a selected stage, with their token sum: `ScopeOutcome.unattributed_rows` and `unattributed_tokens`, copied to the diagnostics; `completeness.rs` prints, when non-zero, `<n> row(s), <t> tokens, of Codex rollouts written in a stage worktree belong to no unit or reported subagent; they are in no unit's total`. A stage worktree's directory is named by its stage id, so the join costs no extra read; it is a hint for the reader and attributes nothing.

## Tests

- `codex_scope_children_tests.rs` also: `a_foreign_row_in_a_stage_worktree_is_shown_as_unattributed` (a row of thread-x with project `orders-api` while stage `orders-api` is selected: removed, counted in `unattributed_rows` with its tokens; the same row with another project: only in `foreign_rows`).

- `native_threads_children_tests.rs`: `a_journaled_child_joins_the_index` (record with thread-a and child thread-a-c: two `StageThread`s, the child's `not_before` its `first_seen`); `an_unreported_child_is_counted`.
- `codex_scope_children_tests.rs`: `a_childs_rows_are_kept`; `a_childs_replayed_rows_are_dropped_and_counted`; `a_rollout_of_an_unnamed_thread_stays_foreign`.
- `completeness`: `unreported_children_are_named` beside the existing completeness tests (in `codex_scope_children_tests.rs` if `completeness.rs` has no test file you own: call its renderer).

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::usage
rustfmt --edition 2021 --check loom/src/commands/usage/native_threads.rs loom/src/commands/usage/native_threads_children_tests.rs loom/src/commands/usage/codex_scope.rs loom/src/commands/usage/codex_scope_children_tests.rs loom/src/commands/usage/provider.rs loom/src/commands/usage/provider_types.rs loom/src/commands/usage/completeness.rs
```

## Report

Files and line counts; checks and results; what `codex_provider.rs` does with a running total (step 2); lines added and deleted outside tests (about +70).
