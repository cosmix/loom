Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagent-tokens / b1-child-tokens

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Starts first in stage `native-subagent-tokens` (proposed beside `native-subagents`, disjoint files); b2 waits for it. Why: an accounting reader across the shared Codex sessions tree; a wrong join counts another worker's or the user's own rollout, and a fork that replays the parent's history counts it twice.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed, unless its section names the program version it was read at: every fixture you build from a claim carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the probe's (`loom subagents probe`, which the daemon starts by itself, NS3); where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS7 for the live flow and for the gate's figures. Grounded fact at 62beb743c: on Linux the boundary binds the host `~/.codex/sessions` into the worker's private Codex home (`native_worker/boundary/mounts.rs::codex_home`), so every worker's and the user's own rollouts share one tree; on macOS the private root's rollouts are moved into that same tree at reclaim (`boundary/private_root_rollouts.rs::move_rollouts`). So "every rollout under the worker's private root" does not hold, and the join for a child is its thread id as the worker's own journal names it (`NativeEvent::Child`, folded into `NativeUnitState.children`): a rollout counts for a unit only when its file name's thread id is the unit's thread or one of its journaled children. A child's rows stamped before its `first_seen` are history it replays (a fork) and never count.

## Files you own

- `loom/src/tokens/children.rs` (created by the skeleton: `child_threads_in`, `child_tokens`)
- `loom/src/tokens/children_tests.rs` (new; declared in `children.rs`)
- `loom/src/tokens/discover.rs` (child sources; `Source.not_before`)
- `loom/src/tokens/discover_children_tests.rs` (new; declared in `discover.rs`)
- `loom/src/tokens/discover_agy.rs` (the one `Source` literal)
- `loom/src/tokens/accumulate.rs` (the Codex baseline before `not_before`)
- `loom/src/tokens/codex_line.rs`, `loom/src/tokens/codex_line_tests.rs` (`TokenCount.timestamp` keeps the row's full time; three expected values change their type)
- `loom/src/tokens/source_read.rs` (one line: the agent takes the source's `not_before`)
- `loom/src/tokens/accumulate_children_tests.rs` (new; declared in `accumulate.rs`)
- `loom/src/tokens/checkpoint_tests.rs`, `loom/src/tokens/tracker_tests.rs`, `loom/src/tokens/pass_memo_tests.rs` (only `not_before: None,` in each `Source` literal)

Read only: `native_worker/index.rs` (`NativeThread`, `StageRecords`, `threads_in`, `load_stage`), `tokens/checkpoint.rs` (`Checkpoint::agent` creates an agent from kind and path alone; `read_source`, its one caller outside tests, then copies the source's fields on every pass, so `not_before` needs no edit there), `tokens/tail.rs` (`next_line`, `MAX_LINE_BYTES`), `tokens/tests_fixture.rs` (`Fixture`, `add_session`, `add_rollout`, `codex_sessions`), `native_worker/testkit/seed.rs` (`seed_invocation`), the contract file `tokens/discover_children_contract_tests.rs`.

## What a Codex child's rollout holds

Read on 2026-12-23 in rollouts that Codex 0.163 to 0.179 wrote for spawned subagents (children with inherited history: 0.163 to 0.177.4):

- The file is named `rollout-<local time, no offset>-<child thread id>.jsonl`, in the day directory of the local date. The first row is `session_meta`; its `payload` has `id` (the child), `session_id` (the thread id of the root of the tree, for a nested child too), `parent_thread_id`, and `cwd` (the parent's). A worker's own first row has `session_id` equal to `id`.
- A child that inherits the parent's history (the default of Codex's spawn tool) also has `forked_from_id` (the parent) in the first row; the second row is the **parent's** `session_meta`; then follow the parent's rows, every one stamped with the time of the fork. The first row's `subagent_history_start_ordinal` names the `ordinal` of the first row that is the child's own.
- That replayed history holds no `token_count` and no `token_usage_record` row, and the child's first `total_token_usage` equals its first `last_token_usage`: the child's totals start at zero. The first such row comes seconds after the child started.

So with these versions the baseline of step 4 drops nothing and costs nothing. It stays as the guard for a version that replays totals; its fixture is constructed.

## Read first

- `discover.rs::all_stage_threads`: per stage, `index::threads_in(&records)` gives the parent threads, deduplicated by thread id; `resolve_threads` walks the sessions root once for every thread without a rollout and matches `rollout_thread_id` (`rollout-<19-char timestamp>-<id>.jsonl`) to the thread id; `codex_source` builds `Source { key: "codex-<thread>", kind: Codex, unit: Some(NativeUnit) }`. Stages come only from Claude session records with a safe stage id.
- `accumulate.rs::AgentState::ingest_codex`: counts the growth of `total_token_usage` over the last total; a total with any field below the last is a new baseline counted in full. A fork whose replayed rows carried the parent's totals would count the parent's whole history.
- `agy`: the flow reads every `Usage` event of an agy invocation's journal (`discover_agy.rs`, `agy_line.rs`), child rows included (`Usage.child`, added by the skeleton): they already count for the unit, with nothing to change. The counts of a `Usage` event are disjoint (the reducer takes the protocol's inclusive counts apart, stage `native-subagents`), so their sum is the call's total.

## The change

1. `children.rs::child_threads_in(records)`: for each Codex unit and each of its `children` whose id passes `native_worker::machine::children::child_id`: `NativeThread { thread_id: child.id, unit_id, invocation_id, requested_model, requested_effort: the parent's, started_at: child.first_seen }`.
2. The cutoff is one rule for the live flow, the probe and `loom usage`: `children.rs::replayed(at: DateTime<Utc>, not_before: Option<DateTime<Utc>>) -> bool` (`pub(crate)`), true when `not_before` is some and `at` is before it, compared at full precision: a rollout stamps milliseconds, and a replayed row and the child's start often share a second. `codex_line.rs`: `CodexLine::TokenCount.timestamp` becomes `DateTime<Utc>` (`parse_token_count` drops its `.timestamp()`; `accumulate.rs` calls it where it adds to a bucket). `Source` gains `pub(super) not_before: Option<DateTime<Utc>>`: `None` everywhere except a child source. Every `Source` literal (`main_source`, `subagent_source`, `codex_source`, `discover_agy::agy_source`, and the test literals of `checkpoint_tests.rs` (one), `tracker_tests.rs` (two) and `pass_memo_tests.rs` (one)) sets it; `rg -n "Source \{" loom/src/tokens` lists them at the stage base, and a literal in a file not named above goes in your report.
3. `discover.rs::all_stage_threads`: after the parent threads of a stage, add `child_threads_in(&records)` with the same dedup set, carrying `not_before = Some(started_at)`; `resolve_threads` and `codex_source` treat them like parent threads; `codex_source` copies `not_before` into the `Source`.
4. `accumulate.rs`: `AgentState` gains `not_before: Option<DateTime<Utc>>`. `source_read.rs::read_source` sets `agent.not_before = source.not_before;` beside the copy of `unit`, before the restart check, and `AgentState::restart` carries it over as it does `unit` (it rebuilds the state from nothing else). `AgentState::new` sets `None`. In `ingest_codex`, a `TokenCount` row that is `replayed(timestamp, self.not_before)` sets `file.codex_total` and counts nothing; a later row counts its growth over that baseline. Strictly before: the child's journaled start is written after the provider announced the thread, and its own first model call ends after that.
5. `children.rs::child_tokens(work_root, codex_sessions_root, stage_id)`: for Codex children, find each child's rollout as `resolve_threads` does (one walk) and read it through the same parse and baseline rule (call the code of steps 3 and 4; never copy it): `reported` = the rollout exists and holds at least one counted row; `total` = input + cache read + cache write + output of the counted growth; `replayed_rows` = the rows `replayed` names. A child whose only figures are replayed is `reported: false`, so a replay alone never passes the probe. For agy children: the journal's `Usage` events with `child == Some(id)`: `reported` = at least one; `total` their sum; `replayed_rows` 0. Every journaled child of the stage gets one entry, `reported: false` when nothing was found: never a silent zero (NS7).
6. `children.rs::unreported_units(work_dir)`: over `native_worker::index::stages(work_dir)`, the count of distinct (stage, unit) pairs with at least one `child_tokens(work_dir, None, stage)` entry whose `reported` is false. Stage `admission`'s statistics record reads it once at run end.
7. `children.rs::foreign_rollouts(codex_sessions_root, since, thread, children)` (NS2, completeness; the probe and the audit of a real unit call it): walk the sessions root once, as `resolve_threads` does. Read the first row of each candidate (one `tail::next_line` bounded by `MAX_LINE_BYTES`, parsed in this file; `/payload/session_id` is no field of `CodexLine`). A rollout belongs to the worker's tree when its first row is `session_meta` and `/payload/session_id` equals `thread`. Return the ids (from the file names) of that tree that are neither `thread` nor in `children`. Return `None` (it cannot tell) when the rollout of `thread` itself is not found, or its first row has no `session_id`. `since` only bounds the walk: skip a file whose name's date is before `since` minus 24 hours. The name carries local time without an offset, so never compare it with `since` more closely than that. The working directory is not used: siblings, earlier runs and the user's own sessions share it. Remove its `Inert:` doc line.

## Tests

- `children_tests.rs` also: `a_rollout_of_the_tree_that_no_child_names_is_foreign` (rollouts of thread-a, child thread-a-c and thread-x, each with `session_id` thread-a; `thread` a, `children` [a-c] → `Some(["thread-x"])`); `foreign_rollouts_cannot_tell_without_the_workers_own` (no rollout of thread-a, and one whose first row has `session_id` absent or `null` → `None`); `another_session_in_the_same_directory_is_not_foreign` (same `cwd`, `session_id` thread-b); `a_file_name_in_local_time_is_not_compared_with_since` (names stamped 11 hours before and 14 hours after `since` both count; one three days before is skipped).

- `children_tests.rs`: `child_threads_carry_the_parent_unit_and_start`; `an_invalid_child_id_is_skipped`; `agy_child_usage_is_the_childs` (a `Usage` event with input 6000, cache read 12000, cache write 0, output 3000, thought 500 and the child's id → total 21000: the thoughts are part of the output); `a_child_without_figures_is_not_reported` (agy child with no `Usage`, Codex child with no rollout: `reported: false`, `total: 0`); `unreported_units_counts_units_once` (two stages; one unit with two unreported children, one unit fully reported, one unit without children → 1).
- `discover_children_tests.rs`: `a_childs_rollout_is_the_units` (unit with thread-a and child thread-a-c; rollouts of both; two sources, both with unit-1; the child's `not_before` set); `an_unnamed_rollout_is_never_counted` (a rollout of thread-x beside them gives no source); `a_resumed_checkpoint_keeps_the_cutoff` (`Fixture::scan` twice, which loads the checkpoint again: the first pass sees only the child's replay with totals 1500, the second also a real row with 1600; the child's agent holds 0, then 100, and `child_tokens` over the same files gives `reported: false`, then 100).
- `accumulate_children_tests.rs`: `a_restart_keeps_the_baseline` (`restart` leaves `not_before`; the rows read again give the same total); `a_forked_child_starts_at_zero` (the observed form: two `session_meta` rows, replayed rows without figures stamped at the start, then `token_count` rows: their full growth counts); `replayed_rows_set_the_baseline` (rows at t-60 with totals 1000, t-30 with 1500, then t+5 with 1600 and t+10 with 1700, `not_before` t → 200 counted); `without_not_before_nothing_changes` (the same rows count 1700, as at 62beb743c); `a_replay_in_the_same_second_is_not_counted` (`not_before` 12:00:00.900, rows at 12:00:00.100 with totals 1500 and at 12:00:05 with 1600 → 100).

Rollout fixtures carry `token_count` rows built with `tests_fixture::codex_count`; the replay with totals is marked constructed; the observed form above carries the comment `// shape of Codex 0.179.0, values constructed`. No fixture holds an id or a path from a real rollout.

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib tokens::
rustfmt --edition 2021 --check loom/src/tokens/children.rs loom/src/tokens/children_tests.rs loom/src/tokens/discover.rs loom/src/tokens/discover_children_tests.rs loom/src/tokens/discover_agy.rs loom/src/tokens/accumulate.rs loom/src/tokens/codex_line.rs loom/src/tokens/codex_line_tests.rs loom/src/tokens/source_read.rs loom/src/tokens/accumulate_children_tests.rs loom/src/tokens/checkpoint_tests.rs loom/src/tokens/tracker_tests.rs loom/src/tokens/pass_memo_tests.rs
wc -l loom/src/tokens/discover.rs loom/src/tokens/accumulate.rs
```

## Traps

- `discover.rs` holds 351 lines at 30ecfcef1 (read again there: `CODEX_PREFIX` became `pub(crate)` and is re-exported from `tokens/mod.rs` with `AGY_PREFIX`; the functions named above are unchanged): put helpers in `children.rs`.
- The checkpoint (`ThreadLookup` by thread id) works for child ids unchanged. Its version stays: a missing `not_before` reads as `None`, and the next pass sets it from the source.
- A thread id two stages claim keeps the first claim, as today.

## Report

Files and line counts; checks and results; lines added and deleted outside tests (about +130, -6); sentences made false: `doc/loom/knowledge/concerns/token-accounting-and-proof-defects.md` items "Codex child threads are uncounted" (sentinel `Codex child threads are uncounted`) and "Codex fork rollouts would double count" (sentinel `Codex fork rollouts would double count`).
