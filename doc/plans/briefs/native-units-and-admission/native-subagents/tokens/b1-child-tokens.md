Read `doc/plans/briefs/native-units-and-admission/common.md` (section "Stage `native-subagents`", NS1 to NS9, SK7, DP6) and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first, then `doc/plans/briefs/native-units-and-admission/native-subagents/skeleton-surface.md`.

# native-subagent-tokens / b1-child-tokens

Lane: opus (agent loom-senior-software-engineer), about 30 minutes. Starts first in stage `native-subagent-tokens` (proposed beside `native-subagents`, disjoint files); b2 waits for it. Why: an accounting reader across the shared Codex sessions tree; a wrong join counts another worker's or the user's own rollout, and a fork that replays the parent's history counts it twice.

Statements about the repository were read at 62beb743c. Read each file again at the stage base and anchor every edit by symbol name or an `rg -F` sentinel, never by line number. Every provider form below is a claim from the provider's documentation, read on 2026-12-20 and never observed: every fixture you build from it carries the comment `// constructed from <source>, 2026-12-20; not observed`, and carries each field's real forms where the reader meets them: present, explicit `null` and absent (an explicit `null` reads as absent; `doc/loom/knowledge/mistakes/refactor-stragglers.md`, "Shared parsers need real source and provider forms"). The first real capture is the probe's (`loom subagents probe`, which the daemon starts by itself, NS3); where it differs, the gate fails closed (NS4). Nothing you write caps, delays or waits for work.

## Goal

NS7 for the live flow and for the gate's figures. Grounded fact at 62beb743c: on Linux the boundary binds the host `~/.codex/sessions` into the worker's private Codex home (`native_worker/boundary/mounts.rs::codex_home`), so every worker's and the user's own rollouts share one tree; on macOS the private root's rollouts are moved into that same tree at reclaim (`boundary/private_root_rollouts.rs::move_rollouts`). So "every rollout under the worker's private root" does not hold, and the join for a child is its thread id as the worker's own journal names it (`NativeEvent::Child`, folded into `NativeUnitState.children`): a rollout counts for a unit only when its file name's thread id is the unit's thread or one of its journaled children. A child's rows stamped before its `first_seen` are history it replays (a fork) and never count.

## Files you own

- `loom/src/tokens/children.rs` (created by the skeleton: `child_threads_in`, `child_tokens`)
- `loom/src/tokens/children_tests.rs` (new; declared in `children.rs`)
- `loom/src/tokens/discover.rs` (child sources; `Source.not_before`)
- `loom/src/tokens/discover_children_tests.rs` (new; declared in `discover.rs`)
- `loom/src/tokens/discover_agy.rs` (the one `Source` literal)
- `loom/src/tokens/accumulate.rs` (the Codex baseline before `not_before`)
- `loom/src/tokens/accumulate_children_tests.rs` (new; declared in `accumulate.rs`)

Read only: `native_worker/index.rs` (`NativeThread`, `StageRecords`, `threads_in`, `load_stage`), `tokens/codex_line.rs` (`parse_line`, `CodexTotals::delta_since`), `tokens/tests_fixture.rs` (`Fixture`, `add_session`, `add_rollout`, `codex_sessions`), `native_worker/testkit/seed.rs` (`seed_invocation`), the contract file `tokens/discover_children_contract_tests.rs`.

## Read first

- `discover.rs::all_stage_threads`: per stage, `index::threads_in(&records)` gives the parent threads, deduplicated by thread id; `resolve_threads` walks the sessions root once for every thread without a rollout and matches `rollout_thread_id` (`rollout-<19-char timestamp>-<id>.jsonl`) to the thread id; `codex_source` builds `Source { key: "codex-<thread>", kind: Codex, unit: Some(NativeUnit) }`. Stages come only from Claude session records with a safe stage id.
- `accumulate.rs::AgentState::ingest_codex`: counts the growth of `total_token_usage` over the last total; a total with any field below the last is a new baseline counted in full. A fork's replayed rows carry the parent's totals, so a child's first rows would count the parent's whole history.
- `agy`: the flow reads every `Usage` event of an agy invocation's journal (`discover_agy.rs`, `agy_line.rs`), child rows included (`Usage.child`, added by the skeleton): they already count for the unit, with nothing to change.

## The change

1. `children.rs::child_threads_in(records)`: for each Codex unit and each of its `children` whose id passes `native_worker::machine::children::child_id`: `NativeThread { thread_id: child.id, unit_id, invocation_id, requested_model, requested_effort: the parent's, started_at: child.first_seen }`.
2. `Source` gains `pub(super) not_before: Option<i64>` (unix seconds): `None` everywhere except a child source. Every `Source` literal (`main_source`, `subagent_source`, `codex_source`, `discover_agy::agy_source`, tests) sets it.
3. `discover.rs::all_stage_threads`: after the parent threads of a stage, add `child_threads_in(&records)` with the same dedup set, carrying `not_before = Some(started_at.timestamp())`; `resolve_threads` and `codex_source` treat them like parent threads; `codex_source` copies `not_before` into the `Source`.
4. `accumulate.rs`: `AgentState` keeps the source's `not_before` (set where the state is created from a `Source`; find the creator with `loom map --impact AgentState::new`). In `ingest_codex`, a `TokenCount` row whose `timestamp < not_before` sets `file.codex_total` and counts nothing; a later row counts its growth over that baseline. Strictly before: the child's journaled start is written after the provider announced the thread, and its own first model call ends after that.
5. `children.rs::child_tokens(work_root, codex_sessions_root, stage_id)`: for Codex children, find each child's rollout as `resolve_threads` does (one walk) and read it through the same parse and baseline rule (call the code of steps 3 and 4; never copy it): `reported` = the rollout exists and holds at least one counted row; `total` = input + cache read + cache write + output of the counted growth; `replayed_rows` = rows before `not_before`. For agy children: the journal's `Usage` events with `child == Some(id)`: `reported` = at least one; `total` their sum; `replayed_rows` 0. Every journaled child of the stage gets one entry, `reported: false` when nothing was found: never a silent zero (NS7).
6. `children.rs::unreported_units(work_dir)`: over `native_worker::index::stages(work_dir)`, the count of distinct (stage, unit) pairs with at least one `child_tokens(work_dir, None, stage)` entry whose `reported` is false. Stage `admission`'s statistics record reads it once at run end.
7. `children.rs::foreign_rollouts(codex_sessions_root, cwd, since, known)` (NS2, completeness; the probe calls it): walk the sessions root once, as `resolve_threads` does; keep the rollouts whose file-name timestamp is at or after `since` and whose first rows carry a working directory equal to `cwd` (the field `loom usage` reads at 62beb743c: `/payload/cwd`, `commands/usage/codex_provider.rs`; reuse that reader or move the lookup into `tokens/codex_line.rs`, never copy it). When none of them is a thread of `known`, return `None` (the join cannot be trusted); else `Some` of the thread ids not in `known`. Remove its `Inert:` doc line.

## Tests

- `children_tests.rs` also: `a_rollout_of_the_run_that_no_child_names_is_foreign` (rollouts of thread-a, child thread-a-c and thread-x, all in the probe's directory after `since`; `known` a and a-c → `Some(["thread-x"])`); `foreign_rollouts_cannot_tell_without_the_parent` (no rollout of `known` in that directory → `None`); `a_rollout_of_another_directory_or_an_earlier_time_is_ignored`.

- `children_tests.rs`: `child_threads_carry_the_parent_unit_and_start`; `an_invalid_child_id_is_skipped`; `agy_child_usage_is_the_childs`; `a_child_without_figures_is_not_reported` (agy child with no `Usage`, Codex child with no rollout: `reported: false`, `total: 0`); `unreported_units_counts_units_once` (two stages; one unit with two unreported children, one unit fully reported, one unit without children → 1).
- `discover_children_tests.rs`: `a_childs_rollout_is_the_units` (unit with thread-a and child thread-a-c; rollouts of both; two sources, both with unit-1; the child's `not_before` set); `an_unnamed_rollout_is_never_counted` (a rollout of thread-x beside them gives no source).
- `accumulate_children_tests.rs`: `replayed_rows_set_the_baseline` (rows at t-60 with totals 1000, t-30 with 1500, then t+5 with 1600 and t+10 with 1700, `not_before` t → 200 counted); `without_not_before_nothing_changes` (the same rows count 1700, as at 62beb743c).

Rollout fixtures carry `token_count` rows built with `tests_fixture::codex_count`; mark the child forms constructed (whether a Codex child's rollout replays history is one of the four unknowns).

## Check before reporting

```bash
cargo test --manifest-path loom/Cargo.toml --lib tokens::
rustfmt --edition 2021 --check loom/src/tokens/children.rs loom/src/tokens/children_tests.rs loom/src/tokens/discover.rs loom/src/tokens/discover_children_tests.rs loom/src/tokens/discover_agy.rs loom/src/tokens/accumulate.rs loom/src/tokens/accumulate_children_tests.rs
wc -l loom/src/tokens/discover.rs loom/src/tokens/accumulate.rs
```

## Traps

- `discover.rs` holds 351 lines at 30ecfcef1 (read again there: `CODEX_PREFIX` became `pub(crate)` and is re-exported from `tokens/mod.rs` with `AGY_PREFIX`; the functions named above are unchanged): put helpers in `children.rs`.
- The checkpoint (`ThreadLookup` by thread id) works for child ids unchanged.
- A thread id two stages claim keeps the first claim, as today.

## Report

Files and line counts; checks and results; lines added and deleted outside tests (about +120, -5); sentences made false: `doc/loom/knowledge/concerns/token-accounting-and-proof-defects.md` items "Codex child threads are uncounted" (sentinel `Codex child threads are uncounted`) and "Codex fork rollouts would double count" (sentinel `Codex fork rollouts would double count`).
