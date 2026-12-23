Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagent-tokens / b2-usage-scope

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Starts when b1 returned (it calls `tokens::children::{child_threads_in, child_tokens, replayed}`). Why: the scoped `loom usage` join decides which rows of the shared Codex store are a stage's; a wrong rule counts the user's own sessions or another worker's as this plan's.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed, unless its section names the program version it was read at: every fixture you build from a claim carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the probe's (`loom subagents probe`, which the daemon starts by itself, NS3); where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS7 for `loom usage` (and through it plan 2's export, which reads the same rows): a Codex child's rollout rows count for its stage when the unit's journal names the child, its replayed rows (stamped before the child's start) never count, and a stage whose children's tokens were not reported says so in the report's completeness lines. agy child rows (`Usage` events with `child`) are already the unit's through `index::usage_in`; they gain nothing but the not-reported line.

## Files you own

- `loom/src/commands/usage/native_threads.rs` (children join the thread index)
- `loom/src/commands/usage/native_threads_children_tests.rs` (new; declared in `native_threads.rs`)
- `loom/src/commands/usage/codex_scope.rs` (per-thread `not_before`)
- `loom/src/commands/usage/codex_scope_children_tests.rs` (new; declared in `codex_scope.rs`)
- `loom/src/commands/usage/codex_provider.rs` (a forked child's second `session_meta`)
- `loom/src/commands/usage/provider.rs`, `provider_types.rs`, `completeness.rs` (the diagnostics: field, copy, reason and note)
- `loom/src/commands/usage/provider_report.rs` (`render` prints the notes)
- `loom/src/commands/usage/agy_provider.rs` (the agy children without figures)
- `loom/src/commands/usage/codex_scope_tests.rs`, `loom/src/commands/usage/codex_provider_tests.rs` (the new fields, with their empty value, in each literal of `StageThread`, `CodexScope::Threads` and `ScopeOutcome`; no other change but the tests named below)

Read only: `tokens/children.rs` (b1), `completeness_tests.rs`, the contract file `commands/usage/codex_scope_children_contract_tests.rs`.

## Read first

- `native_threads.rs::NativeThreads::load`: per stage, `index::threads_in(&records)` → `StageThread { thread_id, observed_at: started_at, stage_id }`; `agy_usage` from `index::usage_in`.
- `codex_scope.rs`: `CodexScope::Threads { threads, in_window, ambiguous }`; `apply` drops a Codex rollout row whose `codex_thread_id` is not in `threads` (counted as `foreign_rows`) or that has `codex_thread_conflict`; `missing_threads` counts in-window threads with no row. `NormalizedEvent.event_timestamp` is each row's time.
- `codex_provider.rs`: `fallback_row` takes a row's figure from `last_token_usage` and `direct_row` from the row's own `usage`, never from the running total, so dropping a row changes no other row's figure. `update_thread_id` marks a file with two different `session_meta` ids as conflicting; its rows then lose their thread id and every scope drops them.
- The brief of b1, "What a Codex child's rollout holds": a child that inherits its parent's history has the parent's `session_meta` as its second row.
- `provider.rs` copies `ScopeOutcome` into the diagnostics; `completeness.rs::reason_counts` turns a non-zero count into a fixed reason code (an array of 13), and `provider_report.rs::render` prints the codes after `partial:`. No count reaches the printed report; the JSON report carries every diagnostic.

## The change

1. `StageThread` gains `pub(super) not_before: Option<DateTime<Utc>>`; `NativeThreads::load` adds `crate::tokens::children::child_threads_in(&records)` after `threads_in`, each with `not_before: Some(started_at)` (parents `None`), and fills `unreported_children`: per stage id, the counts of `child_tokens(root, None, &stage_id)` entries with `!reported`, Codex and agy apart (a child is Codex's when `child_threads_in` names it): `BTreeMap<String, UnreportedChildren>` with `UnreportedChildren { codex: usize, agy: usize }`. A stage whose records name no child is skipped, so a run without children walks nothing more. `CodexScope::for_selection` sums the Codex counts of the selected stages into a new field `unreported_children: usize` of `CodexScope::Threads`, and `apply` copies it into `ScopeOutcome.unreported_children`; `agy_provider.rs::normalize` sums the agy counts of the selected stages into its own diagnostics, so the report of `--provider agy` names them.
2. `CodexScope::Threads` gains `not_before: BTreeMap<String, DateTime<Utc>>`, filled from the selected threads. `apply`: a row of a thread with `not_before` for which `crate::tokens::children::replayed(event_timestamp, Some(not_before))` holds (b1's rule, the one the live flow and the probe use) is removed and counted in a new `ScopeOutcome.replayed_rows` (never in `foreign_rows`). With Codex 0.163 to 0.179 no such row exists (a replay holds no figures); the rule guards a version that replays them.
   `codex_provider.rs::update_thread_id`: the first `session_meta` names the file, and its `/payload/forked_from_id` (a string; `null` or absent is none) is kept in `FileState`. A later `session_meta` whose id equals that value is replayed history: no conflict, and the file keeps its first id. Any other differing id is a conflict as at the stage base.
3. Diagnostics: `unreported_child_tokens: usize` and `replayed_child_rows: usize`, copied from the `ScopeOutcome` in `provider.rs` (fields of the `provider_diagnostics!` list, which also merges them). `reason_counts` gains `("subagent-tokens-unreported", unreported_child_tokens)`, so such a report reads partial; replayed and unattributed rows add no reason. A new `completeness.rs::notes(&ProviderDiagnostics) -> Vec<String>` gives the lines of this item and of item 4, each only when its count is not zero, and `provider_report.rs::render` prints each as `row("<provider> note", <line>)` under the completeness row. The lines: `<n> subagent(s) of native workers reported no token figures of their own; their tokens are not in these totals` and `<n> rollout row(s) a subagent replayed from its parent's history were not counted`.
4. Unattributed figures are shown, never dropped (NS2 on real units). Among the rows `apply` removes as foreign, count apart those whose project (the base name of the rollout's working directory, which `codex_provider.rs` keeps per rollout at 62beb743c) is the id of a selected stage, with their token sum: `ScopeOutcome.unattributed_rows` and `unattributed_tokens`, copied to the diagnostics; its note is `<n> row(s), <t> tokens, of Codex rollouts written in a stage worktree belong to no unit or reported subagent; they are in no unit's total`. A stage worktree's directory is named by its stage id, so the join costs no extra read; it is a hint for the reader and attributes nothing.

## Tests

- `codex_scope_children_tests.rs` also: `a_foreign_row_in_a_stage_worktree_is_shown_as_unattributed` (a row of thread-x with project `orders-api` while stage `orders-api` is selected: removed, counted in `unattributed_rows` with its tokens; the same row with another project: only in `foreign_rows`).

- `codex_provider_tests.rs`: `a_forked_childs_rows_keep_its_thread` (first row with `forked_from_id` thread-a, second row the `session_meta` of thread-a, then a figure: the row carries the child's id and no conflict); `a_second_session_meta_that_is_no_fork_origin_still_conflicts` (`forked_from_id` null, absent, and naming a third thread). `differing_session_meta_thread_ids_mark_file_rows_conflicting` passes unchanged.
- `native_threads_children_tests.rs`: `a_journaled_child_joins_the_index` (record with thread-a and child thread-a-c: two `StageThread`s, the child's `not_before` its `first_seen`); `an_unreported_child_is_counted`.
- `codex_scope_children_tests.rs`: `a_childs_rows_are_kept`; `a_childs_replayed_rows_are_dropped_and_counted` (one replayed row 800 ms before the start, in the same second); `a_rollout_of_an_unnamed_thread_stays_foreign`.
- `codex_scope_children_tests.rs`: `the_report_names_unreported_children_and_replay`: the outcome of a scope with one unreported child, two replayed rows and one unattributed row, copied as `provider.rs` does: `notes` gives the three lines with their numbers, `assess` is partial with `subagent-tokens-unreported`; all zero → no note and measured. `an_agy_child_without_figures_is_in_the_agy_report`: a seeded agy invocation with a child and no `Usage` of it → the diagnostics of `agy_provider::normalize` count 1, and 0 when its stage is not selected.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib commands::usage
rustfmt --edition 2021 --check loom/src/commands/usage/native_threads.rs loom/src/commands/usage/native_threads_children_tests.rs loom/src/commands/usage/codex_scope.rs loom/src/commands/usage/codex_scope_children_tests.rs loom/src/commands/usage/codex_scope_tests.rs loom/src/commands/usage/codex_provider.rs loom/src/commands/usage/codex_provider_tests.rs loom/src/commands/usage/provider.rs loom/src/commands/usage/provider_types.rs loom/src/commands/usage/completeness.rs loom/src/commands/usage/provider_report.rs loom/src/commands/usage/agy_provider.rs
```

## Report

Files and line counts (`codex_provider.rs` holds 364 lines at 39d8f92d8 against the limit of 400); checks and results; lines added and deleted outside tests (about +110).
