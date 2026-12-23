# s1-wait-record: the run's wait and shift totals enter the statistics record

Lane: agy neon, effort high; common.md rule 13 binds you.

Stage `admission`. Items: DP8 (what is recorded, who writes `waits.json`), the no-silent-zero rule of NS7 (one count on the record) and CS2, first half (the totals enter the run's statistics record when the run ends, and the statistics export's closed field list learns them). Read `doc/plans/briefs/native-units-and-admission/common.md` and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` (section `loom/src/units/waits.rs`) first. Code facts below were read at commit 62beb743c; read each range again at the stage base and anchor every edit by symbol name or sentinel phrase (`rg -F`), never by line number.

## Goal

When a run ends, `plan_stats::build` reads the run's `<work_dir>/units/waits.json` through `units::waits::load(work_dir, plan_id)`, with the plan id the daemon writes with (step 3), and stores the totals in the run's statistics record as one optional field, `waits`. The web schema, the web fixtures, the Rust fixtures that mirror the record and the closed field list of the statistics export change with it. Nothing displays the field; worker s2 reads it from the archive to print the waiting and shifting figures beside the settings.

The daemon is the only writer of `waits.json` (DP8). This worker only reads it. The file names its plan and `load` returns zeros for a file of another plan, so totals never carry from one run into the next.

## What the record says

A worker waits only behind a working limit the daemon set after a throttle, or behind a ceiling the user set. The record keeps the two apart. A unit may also start on another provider than its lane's (a shift); the record counts the units that left each provider, by reason. Every record this build writes carries `waits`, zeros included: a run in which nothing waited is a run with `waits` of zeros, and a record without the field is a run that says nothing. The figure reads that difference.

## The second field: native units whose children reported no tokens

Children's tokens reach the record through the token flow it already reads; another stage adds their sources. A native unit whose provider reported no children's token figures must say so: no silent zero. The record gains one optional number, `native_children_unreported`, the count of native units of the run whose children reported no figures. It is read at run end, in `loom/src/plan_stats/build/waits.rs`, from `crate::tokens::children::unreported_units(work_dir: &Path) -> u64`, which the skeleton pins and the other stage fills. The field is absent when the count is 0.

```rust
/// Native units of the run whose children's token figures the provider did not report;
/// absent when there are none, and optional on read.
#[serde(default, skip_serializing_if = "Option::is_none")]
pub native_children_unreported: Option<u64>,
```

It follows `waits` in `PlanStatsRecord`. `SCHEMA_VERSION` stays 2.

## The field `waits`, pinned

`PlanStatsRecord` gains, after `working`:

```rust
/// What ready stages and ready workers waited for room, and the units that started on
/// another provider; absent only in a record written before the field existed, and
/// optional on read.
#[serde(default, skip_serializing_if = "Option::is_none")]
pub waits: Option<WaitStats>,
```

New types in `loom/src/plan_stats/record.rs`, each `#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]` and `#[serde(deny_unknown_fields)]`, every field public:

```rust
pub struct WaitStats {
    /// Stages that were ready and waited for the stages-at-once ceiling.
    pub stages: WaitSum,
    pub claude: ProviderWaitStats,
    pub codex: ProviderWaitStats,
    pub agy: ProviderWaitStats,
}

pub struct ProviderWaitStats {
    /// Ready workers of this provider held by a working limit set after a throttle.
    pub behind_limit: WaitSum,
    /// Ready workers of this provider held by a ceiling the user set.
    pub behind_ceiling: WaitSum,
    /// Units that left this provider for another one: its quota showed a leading signal,
    /// it had no room, its lane was unavailable.
    pub shifted_leading: u64,
    pub shifted_no_room: u64,
    pub shifted_unavailable: u64,
}

pub struct WaitSum {
    pub secs: u64,
    pub count: u64,
}
```

JSON form: `"waits": {"stages": {"secs": 0, "count": 0}, "claude": {"behind_limit": {"secs": 0, "count": 0}, "behind_ceiling": {"secs": 0, "count": 0}, "shifted_leading": 0, "shifted_no_room": 0, "shifted_unavailable": 0}, "codex": {...}, "agy": {...}}`. Every entry is always present when `waits` is; every number is a nonnegative integer; no string. `SCHEMA_VERSION` stays 2: the field is optional on both sides, as `working` and `gates` are. Add no reader for an older shape.

`units::waits` has its own `WaitTotal`, `ProviderWaits` and `Waits` (skeleton). The record keeps its own types so the wire contract does not move when the daemon's file does. Do not import them into `record.rs`; convert in `build/waits.rs`.

## Files owned

- `loom/src/plan_stats/record.rs`, `build.rs`, `sanitize.rs`, `mod.rs`
- `loom/src/plan_stats/build/waits.rs` (new; step 3: `build.rs` holds 353 lines and gets the module line, one import, the two calls and the literal's two fields only)
- `loom/src/plan_stats/tests_waits.rs` (new)
- The statistics export and its contract test: `loom/src/plan_stats/export/types.rs`, `export/convert.rs`, `export/contract_tests.rs` (files of an earlier plan; step 6), `export/tests.rs` and `export/convert_tests.rs` (one literal each, step 5; `export/tests.rs` also holds the list `FIELDS`, step 6)
- `loom/src/plan_stats/contract_tests.rs`, `loom/src/plan_stats/agy_contract_tests.rs` (one line each, step 5)
- `loom/src/commands/status/ui/tui/plan_overview_tests.rs`, `loom/src/daemon/wire_plan_stats_tests.rs`, `loom/src/commands/status/web/model_tests_plan_stats.rs` (step 5, and step 8 for the last)
- `web/src/api/schema-waits.ts` (new), `web/src/api/schema.ts`
- `web/src/api/fixtures/plan-stats-snapshot.json`
- `web/src/components/plan-overview/sample-record.ts`, `web/src/components/plan-overview/plan-stats-schema.test.ts`

## Read first (at 62beb743c)

- `loom/src/plan_stats/record.rs`: `PlanStatsRecord` (deny_unknown_fields; `working` is the model for an optional field), `GateStats` (a small counted type), `SCHEMA_VERSION = 2`.
- `loom/src/plan_stats/build.rs`: `build` takes `let run = identity::ensure(work_dir)?`, calls `assemble`, applies the review round counts, assigns `record.project = project_of_workspace(work_dir)` and `record.languages`, then `sanitize`, then `fit_to_limit`. `assemble` has no file access and its five-argument call is used by many tests: do not change its signature. `gate_histories` is the model for an input read from the work directory whose failure is logged and left out. `run.plan_id()` is the plan id.
- `loom/src/plan_stats/sanitize.rs`: `sanitize` flattens strings and clamps counts to `MAX_SAFE_INTEGER` (2^53 - 1) because the archive and the current copy are plain files an agent could edit.
- `loom/src/plan_stats/mod.rs`: the `pub use record::{...}` line and the `#[cfg(test)] mod` list.
- `loom/src/plan_stats/tests_working.rs` and `loom/src/plan_stats/contract_tests.rs` (`work_dir_fixture`): patterns for a test over `assemble` and over `finish_plan` with a redirected home.
- `loom/src/units/waits.rs` (skeleton, real): `load`, `note_stage_wait`, `note_worker_wait`, `note_shift`, `Waits`, `ProviderWaits`, `WaitReason`, `ShiftReason`.
- `web/src/api/schema.ts` (`planStatsSchema`, strict, 383 lines after plans 1 to 3), `web/src/api/schema-gates.ts` (model for a small schema file).
- `loom/src/commands/status/web/model_tests_plan_stats.rs`: `fixture_record`, and the tests `plan_stats_fixture_matches_serde_output` and `plan_stats_fixture_deserializes_and_reserializes_unchanged`, which compare the record with `web/src/api/fixtures/plan-stats-snapshot.json` as parsed JSON.

## Change

1. **Types.** Add the three types and the `waits` field to `record.rs` as pinned above.
2. **Re-export.** In `mod.rs` extend `pub use record::{...}` with `ProviderWaitStats, WaitStats, WaitSum`, and add `#[cfg(test)] mod tests_waits;` to the test module list.
3. **Build.** In a new child module `loom/src/plan_stats/build/waits.rs` (`pub(super) mod waits;` in `build.rs`; the directory exists) add:

```rust
/// The run's wait and shift totals from `units/waits.json`, always present (zeros when
/// nothing waited). An unreadable file is logged and left out: the record is still worth
/// publishing.
pub(super) fn wait_stats(work_dir: &Path) -> Option<WaitStats>
```

   Body: the plan id is the `[plan] plan_id` of `<work_dir>/config.toml`, which is the id the daemon writes the file under: `crate::fs::work_dir::load_config(work_dir)?.and_then(|c| c.plan_id().map(str::to_owned)).unwrap_or_default()`. It is not `run.plan_id()`, which names the statistics archive (`<time>-<slug>-<uuid>`) and matches no `waits.json`. Then `crate::units::waits::load(work_dir, &plan_id)`. On an `Err` of either call, `tracing::warn!` with the error (same shape as `gate_histories`) and return `None`; otherwise `Some(WaitStats { .. })`: `stages` from `waits.stages`; each provider from its `ProviderWaits` (`behind_limit` and `behind_ceiling` as `WaitSum`, the three shift counts copied). In `build`, assign `record.waits = wait_stats(work_dir);` on the line after `record.project = project_of_workspace(work_dir);`, before `sanitize`. Do not touch `assemble`: it initializes both new fields to `None` in its literal. Add to `build/waits.rs` two functions: `pub(in crate::plan_stats) fn unreported_field(count: u64) -> Option<u64>` (`None` for 0, else `Some(count)`) and `pub(super) fn children_unreported(work_dir: &Path) -> Option<u64>`, whose body is `unreported_field(crate::tokens::children::unreported_units(work_dir))`. In `build` assign `record.native_children_unreported = children_unreported(work_dir);` on the line after the `waits` assignment, before `sanitize`.

   Condition on the skeleton: `unreported_units` must return 0 in the worktree's stub, because every test that reaches `build` or `finish_plan` calls it. If at the stage base it is a `todo!` that panics, stop and report; do not work around it.
4. **Sanitize.** In `sanitize` add `record.waits.iter_mut().for_each(sanitize_waits);` and a private `fn sanitize_waits(waits: &mut WaitStats)` that clamps every `u64` of `stages` and of the three providers (both sums' `secs` and `count`, the three shift counts) to `MAX_SAFE_INTEGER` with `.min(MAX_SAFE_INTEGER)`, as `clamp_usage` does. In `sanitize` also clamp `record.native_children_unreported` the same way. `fit_to_limit` needs no change.
5. **Literal construction sites.** `PlanStatsRecord` is built as a struct literal in exactly these places; each gets `waits: None,` and `native_children_unreported: None,` after its `working` line, except the fixture record in step 8:
   - `build.rs`, `assemble`
   - `contract_tests.rs`, fn `record`
   - `agy_contract_tests.rs`, fn `record`
   - `plan_overview_tests.rs`, fn `record`
   - `wire_plan_stats_tests.rs`, fn `record`
   - `model_tests_plan_stats.rs`, fn `fixture_record`
   - `export/tests.rs`, fn `record`; `export/convert_tests.rs`, fn `record`; `export/contract_tests.rs`, fn `record`

   Run `rg -n "PlanStatsRecord \{" loom/src loom/tests` at the stage base: a site not listed (another stage or the export may have added one) also gets both and goes in your report. `..record` update-syntax sites belong to other structs; leave them.
6. **The statistics export.** Condition: an earlier plan (verification core) builds a statistics export under `loom/src/plan_stats/` with a closed list of the record fields it writes and a test that scrubs it (fields outside the list are refused or dropped). As the earlier plan's author named them on 2026-12-20: the types in `loom/src/plan_stats/export/types.rs` (`ExportPlan`, `ExportStage`, `ExportGates`, `Ceilings`, and one enum per closed set), the conversion in `loom/src/plan_stats/export/convert.rs`, and the contracts `export-holds-no-record-string` and `export-strings-are-closed-set-members` in `loom/src/plan_stats/export/contract_tests.rs`. The rule your fields keep: no `String`, path or map key in `types.rs` (an acceptance search of that plan enforces it); every number is an unsigned integer. The contract file is frozen by that plan, so your case and any pinned member list you extend there are planned edits of a frozen test: the stage's integrity paragraph names them. Confirm the names at the stage base with `rg -n -i "scrub|allow|closed|export" loom/src/plan_stats`. `export/tests.rs` keeps the closed list a second time, as the constant `FIELDS` its `assert_closed_values` checks: extend it with the same names. Add the fields `waits` and `native_children_unreported` (a number only) and the sub-fields of `waits` (`stages`, `claude`, `codex`, `agy`, `behind_limit`, `behind_ceiling`, `shifted_leading`, `shifted_no_room`, `shifted_unavailable`, `secs`, `count`) to that list in the form the list uses, and extend the scrubber test so a record carrying `waits` is exported with the numbers intact and still refuses a string planted in any `waits` position. The fields are numbers only: nothing in them is a path, an id or a name. If the list is not found, or has another form than a closed list, stop and report; do not invent one. No other unit of the plan edits the export; touch only the `waits` and `native_children_unreported` entries.
7. **Web schema.** New `web/src/api/schema-waits.ts`:

```ts
import { z } from "@/api/zod";

// A run's wait and shift totals (`WaitStats` in loom/src/plan_stats/record.rs) and the
// count of native units whose children reported no tokens.
const count = z.number().int().nonnegative();
const waitSumSchema = z.object({ secs: count, count }).strict();
const providerWaitsSchema = z
  .object({
    behind_limit: waitSumSchema,
    behind_ceiling: waitSumSchema,
    shifted_leading: count,
    shifted_no_room: count,
    shifted_unavailable: count,
  })
  .strict();

export const waitStatsSchema = z
  .object({
    stages: waitSumSchema,
    claude: providerWaitsSchema,
    codex: providerWaitsSchema,
    agy: providerWaitsSchema,
  })
  .strict();

// The two optional record fields as one shape, so `schema.ts` takes one line for both.
export const waitFieldsShape = {
  waits: waitStatsSchema.optional(),
  native_children_unreported: count.optional(),
};
```

   In `schema.ts` add `import { waitFieldsShape } from "@/api/schema-waits";` beside the `schema-gates` import and `...waitFieldsShape,` after `working` in `planStatsSchema` (two lines: the file ends near 385). If `schema.ts` passes 400 lines with those two lines, stop and report; do not move code.
8. **Fixtures.** Use these values everywhere: stages `{90, 2}`; claude `behind_limit {0,0}`, `behind_ceiling {0,0}`, shifts 5, 1, 0; codex `behind_limit {40, 2}`, `behind_ceiling {5, 1}`, shifts 0, 0, 0; agy all zero; `native_children_unreported` 3.
   - `model_tests_plan_stats.rs`: `fixture_record` gets `waits: Some(WaitStats { .. })` with them and `native_children_unreported: Some(3)`, and the file imports `ProviderWaitStats, WaitStats, WaitSum` from `crate::plan_stats`.
   - `plan-stats-snapshot.json`: inside `status.plan_stats`, after `working`, add the same values as `waits` in the JSON form above and `"native_children_unreported": 3`. The Rust test compares parsed JSON, so key order is free. Then from `web/` run `bunx oxfmt src/api/fixtures/plan-stats-snapshot.json`.
   - `sample-record.ts`: add the same `waits` object and `native_children_unreported: 3` to `sampleRecordJson` after `models`.

## Tests

In `loom/src/plan_stats/tests_waits.rs` (use `super::tests_fixture::*`, `super::build::build`, `super::sanitize::sanitize`, `crate::units::waits`; the work directory is `tests_fixture::work_dir(root, PLAN_TABLE, &[finished("build", 0, 600, 500)])`, whose `PLAN_TABLE` holds `plan_id = "demo"` while the run's archive id is `tests_fixture::PLAN_ID`; totals are written under `"demo"`):

- `the_record_carries_the_run_wait_and_shift_totals`: under plan id `"demo"`, `note_stage_wait` 30 and 60, `note_worker_wait(Codex, WorkingLimit, 20)`, `note_worker_wait(Codex, Ceiling, 5)`, `note_shift(Claude, LeadingSignal)` twice, `note_shift(Claude, NoRoom)`; `build` returns `stages {90, 2}`, codex `behind_limit {20, 1}` and `behind_ceiling {5, 1}`, claude `shifted_leading 2`, `shifted_no_room 1`, every other entry 0. Rejects: a build that never reads the file; a read under the run's archive id; limit and ceiling merged into one sum; a shift counted against the wrong provider or reason.
- `a_run_that_never_waited_carries_zero_totals`: no `units/waits.json`; `build` returns `Some` with every number 0, and the encoded JSON has a `"waits"` key. Rejects: omitting the field for a quiet run, which would read as "no record" in the figure.
- `totals_of_another_plan_are_not_recorded`: write totals under plan id `other-plan` and under `PLAN_ID`, and build; `waits` is all zeros. Rejects: carrying one run's totals into the next.
- `an_unreadable_wait_file_leaves_the_field_out_and_the_record_whole`: write `<work_dir>/units/waits.json` as `not json` (create the directory); `build` is `Ok`, `waits == None`, the stages intact. Rejects: `build` failing, so no statistics are archived, because of a side file.
- `planted_wait_counts_are_clamped_to_what_a_browser_holds`: a record whose codex `behind_limit`, `stages` and `shifted_no_room` hold `u64::MAX`; after `sanitize` each equals `MAX_SAFE_INTEGER`. Rejects: an unclamped planted archive file reaching the web schema, which refuses integers above 2^53 - 1.
- `a_record_with_waits_round_trips_and_an_unknown_wait_key_is_refused`: `PlanStatsRecord::from_json` returns the serialized record equal; the same JSON with `"extra": 1` inside `waits.claude` fails. Rejects: a lenient record type.

- `an_unreported_count_is_recorded_only_when_not_zero`: (`super::build::waits::unreported_field`, so `build.rs` declares `pub(super) mod waits;`) `unreported_field(0)` is `None` and `unreported_field(4)` is `Some(4)`; a record with `Some(4)` encodes a `native_children_unreported` key and one with `None` encodes none; a planted `u64::MAX` is `MAX_SAFE_INTEGER` after `sanitize`. The count itself comes from the other stage's function, which returns 0 in this worktree, so the test sets the field on the record `assemble` returns and feeds `unreported_field` directly; no test of this stage can show that `build` makes the call, and the wiring check of `integration-verify` does. Rejects: a silent zero written for every run; an unclamped planted count.

In the export's scrubber test file (step 6): one case named `the_export_keeps_the_wait_numbers_and_refuses_a_planted_string`, which also carries `native_children_unreported` as a number and refuses a string in its place.

In `web/src/components/plan-overview/plan-stats-schema.test.ts` add `parses the wait totals and rejects a missing provider, an unknown key and a negative figure`: parse `sampleRecordJson` and read `data.native_children_unreported` as 3 (a string or `-1` there fails), and read `data.waits.codex.behind_limit.secs` as 40 and `data.waits.claude.shifted_leading` as 5; `{ ...waits, claude: undefined }`, a `behind_ceiling` with `extra: 1`, and `secs: -1` each fail; a record without `waits` still parses. Rejects: a schema that makes entries optional or lax.

Existing tests that must stay green unchanged: `plan_stats_fixture_matches_serde_output` and `plan_stats_fixture_deserializes_and_reserializes_unchanged`, `web/src/api/plan-stats-fixture.test.ts`, `web/src/api/schema.test.ts`.

## Check commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::model::tests::plan_stats
cargo test --manifest-path loom/Cargo.toml --lib daemon::wire::plan_stats_tests
cargo test --manifest-path loom/Cargo.toml --lib commands::status::ui::tui::plan_overview
cargo clippy --manifest-path loom/Cargo.toml --lib -- -D warnings
cd web && bunx vitest run src/api src/components/plan-overview && bunx tsc -b --noEmit && bunx oxfmt --check src/api src/components/plan-overview
```

A filter that selects zero tests is a failure of the filter: the second and third files are mounted under other module names (`#[path]` in `commands/status/web/model.rs`, `model_tests.rs` and `daemon/wire.rs`). Read the printed test names and confirm `plan_stats_fixture_matches_serde_output` is among them.

## Traps

- The global statistics digest (`loom/src/global_stats/digest.rs`, `plan_digest`) moves named fields out of the record without destructuring it: it compiles and stays as it is. Do not add the field to `PlanDigest` or to `web/src/api/fixtures/statistics.json`; the figure reads archived records.
- `scan_archive` sanitizes every record it reads (`read_record` calls `sanitize`). The clamp in step 4 keeps a planted file out of the web schema.
- `finish_plan` reuses an existing archive, so `waits` is the value at the first build. That is intended.
- `units::waits::load` returns zeros for an absent file and for another plan's file. Step 3 records zeros as `Some`; only a read error gives `None`.
- Keep `assemble` free of file access. A test that needs `waits` goes through `build` or sets the field on the returned record.
- Nothing prints `waits`: neither the plan overview nor the TUI does. Adding a row to either is out of scope.

## Report

Files changed (with the paths of the export and its scrubber test); every struct-literal site you gave `waits: None` (list); sentences you made false (the knowledge section `Record` of the plan-stats topic lists the fields without `waits`; do not edit knowledge files); lines added and deleted outside tests; any check you could not run and why.

## Recorded and not recorded

`waits` is absent only when `waits.json` or the config that names the plan cannot be read, or in a record written without the field; an absent `waits.json` records zeros. The export members for the new fields (`loom/src/plan_stats/export/types.rs`) are `Option`, absent when the record has none, never a 0 that nobody measured.
