# Skeleton surface of the wait record and the waiting figure (stage `admission`, workers s1 and s2)

What these two workers need in the tree before they start, and what they add that no other stage uses.

## What the skeleton must hold for them

All of it is in the skeleton's list (items SK1 and SK7 of `common.md` and the section `loom/src/units/waits.rs` of `shared-types.md`). Listed here so the skeleton's author can check it.

1. `loom/src/units/waits.rs` with real bodies, not stubs: `Waits`, `ProviderWaits`, `WaitTotal`, `WaitReason`, `ShiftReason`, `load(work_dir, plan_id)` (zeros when the file is absent or names another plan), `note_stage_wait`, `note_worker_wait`, `note_shift`. Worker s1 calls `load` in production and the `note_*` functions in its tests; s2's archive contract calls them too.
2. The four `ceilings.*` keys of SK7 registered in the section `[ceilings]`, between `ceilings.max_parallel` and `ceilings.check_commands`: `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` (default 0; 0 means no ceiling) and `ceilings.shift_percent` (default 75, 1 to 100), each with a project tier. `ceilings.max_parallel` (default 6, minimum 1, project tier) is in the tree already and is the fifth key s2 gives a figure.
3. `web/src/api/fixtures/config.json` regenerated in the same merge, and the assertions of `web/src/components/settings-model.test.ts` that name the sections and rows of `ceilings` updated. Neither worker edits them; s2 only runs `the_config_fixture_matches_a_real_payload` and reports a failure.
4. `crate::tokens::children::unreported_units(work_dir: &Path) -> u64` (module `loom/src/tokens/children.rs`, declared in `loom/src/tokens/mod.rs`), filled by the native-subagents stage. Worker s1 calls it from `plan_stats::build` for `PlanStatsRecord.native_children_unreported`. The skeleton's stub must return 0 and not panic: `build` and `finish_plan` call it in every test that archives a record, so a panicking stub fails tests of unrelated workers.
5. The earlier plan's `plan_stats::waits::figure_line` with the arm for `ceilings.check_commands`, and its statistics export with a closed field list and a scrubber test (not skeleton items). `figure_line` returns `None` for a key without an arm, so no stub of the new arms is needed.

## What no other stage needs

The record fields `PlanStatsRecord.waits` and `PlanStatsRecord.native_children_unreported` and their types are built by worker s1 and read by worker s2 only. The skeleton declares nothing of them, and s2 starts after s1. Pinned shape:

```rust
// loom/src/plan_stats/record.rs, built by s1
pub struct WaitStats { pub stages: WaitSum, pub claude: ProviderWaitStats, pub codex: ProviderWaitStats, pub agy: ProviderWaitStats }
pub struct ProviderWaitStats {
    pub behind_limit: WaitSum, pub behind_ceiling: WaitSum,
    pub shifted_leading: u64, pub shifted_no_room: u64, pub shifted_unavailable: u64,
}
pub struct WaitSum { pub secs: u64, pub count: u64 }
// PlanStatsRecord, after `working`:
// #[serde(default, skip_serializing_if = "Option::is_none")] pub waits: Option<WaitStats>,
// #[serde(default, skip_serializing_if = "Option::is_none")] pub native_children_unreported: Option<u64>,  // absent when 0
```

```ts
// web/src/api/schema-waits.ts, built by s1: waitStatsSchema (strict; stages, claude, codex, agy; a provider holds behind_limit, behind_ceiling, shifted_leading, shifted_no_room, shifted_unavailable)
// web/src/api/schema-waits.ts also exports waitFieldsShape { waits, native_children_unreported: nonnegative int, optional }
// web/src/api/schema.ts: planStatsSchema gains `...waitFieldsShape` (one line; the file ends near 385)
```

## Module lines

None before the workers start. s1 adds `#[cfg(test)] mod tests_waits;` and the `pub use` of the three types to `loom/src/plan_stats/mod.rs`, which only it owns. The stage's main agent adds `#[cfg(test)] mod wait_contract_tests;` there after s1 returns. s2 declares its unit-test module from `waits.rs` and adds the three surface mod lines in files no other worker of the stage owns (`commands/config/mod.rs`, `commands/config/tui/tests.rs`, `commands/status/web/config_api/tests.rs`).
