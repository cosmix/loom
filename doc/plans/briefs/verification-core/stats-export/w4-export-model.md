Read doc/plans/briefs/verification-core/common.md first, in full: decision D2.6 and the rules bind you. This brief is otherwise self-contained.

# stats-export / w4-export-model

Statements about the repository were read at 62beb743c, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code and no reader for an older record shape; errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!` outside the one command printer named in w5; comments and test names hold for a project in any language; no names of people, no home or scratch paths in code, tests or fixtures. You write no git and nothing under `.loom/`. Run no whole-suite command; the scoped commands below are yours.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

## Problem

Decision D2.6: the export is built from a type whose every string field is an enum. You write that type, the closed sets and the one conversion from an archive record to it. The command, the file write and the sorting of plans are w5's; w5 calls your functions and compiles against the signatures pinned below. Write the signatures first.

## The export, as settled (read once; every worker of the stage works from it)

`loom stats export --out <file>` writes one JSON file from the user's archive of finished plans (`plan_stats::scan_archive`, every project, no project name). loom sends nothing and has no network code. Every string in the file is a member of a closed set compiled into the binary; a value outside its set is written as that set's member `other`. The export types hold no `String`, no path and no map: every string-valued field is an enum with a fixed list of serialised values, every number is an unsigned integer, every other field is a bool or a struct. Dropped on purpose: plan id, plan name, project, stage ids and names, `gates.slowest`, every absolute time, the stage's own model and effort, the model effort of a worker row.

The tree, in the module `loom/src/plan_stats/export/types.rs` (field order is the JSON order; every struct and enum derives `Debug, Clone, PartialEq, Eq, Serialize`; enums add `Copy, PartialOrd, Ord` and `#[serde(rename_all = "kebab-case")]`):

```rust
pub const FORMAT_VERSION: u32 = 1; // numbers the export's own format; no record's schema version is written (records of version 1 and 2 are read alike)

pub struct StatsExport { pub format_version: u32, pub exporter: Exporter, pub archive: ExportArchive, pub plans: Vec<ExportPlan> }
pub struct Exporter { pub loom_version: LoomVersion, pub os: OsFamily, pub ceilings: Ceilings }
/// Semver core of the binary's `LOOM_VERSION`; `development` is true when a pre-release or build part followed the core.
pub struct LoomVersion { pub major: u32, pub minor: u32, pub patch: u32, pub development: bool }
/// The ceilings in force when the command ran. Only `check_commands` exists at this plan; plan 4 adds the other two here.
pub struct Ceilings { pub check_commands: u64 }
/// What the archive gave: plans written, archive files this build could not read (unreadable, over the size bound or of a schema version the reader does not accept; after plan 1 it accepts 1 and 2), and whether the archive held more files than were read.
pub struct ExportArchive { pub plans: u64, pub skipped: u64, pub truncated: bool }
pub struct ExportPlan {
    pub wall_secs: u64, pub execution_secs: u64, pub stage_counts: StageCounts, pub stages: Vec<ExportStage>, pub workers: Vec<ExportWorker>,
    /// Languages loom detected for the project; absent (`skip_serializing_if = "Option::is_none"`) when the record predates the field, an empty list when none was detected. Sorted, no duplicates.
    pub languages: Option<Vec<ExportLanguage>>,
}
pub struct StageCounts { pub standard: u64, pub knowledge: u64, pub integration_verify: u64, pub knowledge_distill: u64, pub other: u64 }
/// `review_rounds` is absent from the file (`skip_serializing_if = "Option::is_none"`) for a stage whose record did not record it; it is never written as 0 then.
pub struct ExportStage { pub stage_type: ExportStageType, pub status: ExportStageStatus, pub execution_secs: u64, pub phase_secs: PhaseSecs, pub review_rounds: Option<u64>, pub gates: Option<ExportGates> }
pub struct PhaseSecs { pub contract: u64, pub executing: u64, pub adjudication: u64, pub retry: u64, pub waiting: u64 }
/// One row per (lane, tier) of the plan, sorted by lane then tier; `agents` sums the record's distinct agents.
pub struct ExportWorker { pub lane: ExportLane, pub tier: ExportTier, pub agents: u64 }
/// `classes` is absent from the file (`skip_serializing_if = "Option::is_none"`) for a stage whose record holds no run classes (`GateStats::has_run_classes()` is false: the record was written before plan 1 recorded them). Its twelve counters are never written as 0 then.
pub struct ExportGates { pub runs: u64, pub failed: u64, pub wall_secs: u64, pub criteria_run: u64, pub criteria_cached: u64, pub classes: Option<ExportRunClasses> }
pub struct ExportRunClasses {
    pub runs_first: u64, pub runs_continued: u64, pub runs_confirming: u64, pub runs_forced: u64, pub runs_answered: u64,
    pub wait_secs: u64,
    pub criteria_held: u64, pub criteria_answered: u64,
    pub held_pass_secs: u64, pub reruns_by_name: u64, pub tests_by_name: u64, pub reruns_whole: u64,
    /// Reruns by name that rested on an unproven parser; absent (`skip_serializing_if = "Option::is_none"`) for a record written before the counter existed.
    pub reruns_unproven: Option<u64>,
}

pub enum OsFamily { Linux, Macos, Freebsd, Other }
pub enum ExportStageType { Standard, Knowledge, IntegrationVerify, KnowledgeDistill, Other }
pub enum ExportStageStatus { WaitingForDeps, Queued, Executing, WaitingForInput, Blocked, Completed, NeedsHandoff, Skipped, MergeConflict, CompletedWithFailures, MergeBlocked, NeedsHumanReview, NeedsAdjudication, Other }
pub enum ExportLane { Claude, Codex, Agy, Other }
pub enum ExportTier { Haiku, Sonnet, Opus, Fable, Luna, Terra, Sol, Astra, Helium, Neon, Carbon, Other }
/// The `project_kind()` ids of `language::evidence::LanguageEvidence` (Go is `golang`), serialised as written here.
pub enum ExportLanguage { Rust, Typescript, Javascript, Python, Golang, Java, Kotlin, Scala, Csharp, Ruby, Php, Swift, Elixir, Cpp, Dart, Other }
```

Where loom already holds each value (read at 62beb743c): `ExportStageType` from `models::stage::StageType` (`models/stage/kinds.rs`, serde kebab-case); `ExportStageStatus` from `models::stage::StageStatus` (`models/stage/status.rs`, serde names); `ExportLane` from the lane consts `CLAUDE_LANE`, `CODEX_LANE`, `AGY_LANE` (`tokens/plan_totals.rs`); `ExportTier` from the three ladders `crate::claude::CLAUDE_MODELS` (haiku, sonnet, opus, fable), `crate::codex::CODEX_MODELS` (ids `gpt-<version>-<family>` with the families luna, terra, sol, astra) and `crate::agy::AGY_MODELS` (helium, neon, carbon); `OsFamily` from `std::env::consts::OS`; `ExportLanguage` from the record's `languages` ids (see w1: the `project_kind()` values of the 15 `LanguageEvidence` variants, `language/evidence.rs` and `language/registry.rs`); the phase kinds from `models::stage::phases::Phase`; the gate counters from `GateStats` (import it from `crate::plan_stats::record`; `plan_stats/mod.rs` re-exports it only under `#[cfg(test)]`, so `plan_stats::GateStats` does not compile outside tests; plan 1 renames and adds fields; `ExportGates` names are the `GateStats` names after plan 1, without `slowest`).

Order and identity: the record's stage order is kept (start order, no date). The plans are sorted by content, not by date: `(wall_secs, execution_secs, stages.len(), serde_json text of the plan)` ascending, so the order carries no chronology and no file name. The plan count and each plan's durations remain; they carry no identifier. Two new record fields, both additive and optional on read (`#[serde(default, skip_serializing_if = "Option::is_none")]`, the repository convention for an added field): `StageStats.review_rounds: Option<u32>` and `PlanStatsRecord.languages: Option<Vec<String>>` (see w1). `SCHEMA_VERSION` does not change. `None` means not recorded (a run before the change); the export leaves such a field out of the file and never writes 0 or an empty list for it.

Workers are exported per plan (M, a consequence the authors drew): the record keeps its model rows per plan, and the per-stage form would cost a second record field per stage. A language id outside the closed set (a planted record) is written as `other`, once.


## Files you own

- loom/src/plan_stats/export/types.rs (new)
- loom/src/plan_stats/export/types_tests.rs (new; declared at the end of types.rs as `#[cfg(test)] #[path = "types_tests.rs"] mod tests;`)
- loom/src/plan_stats/export/convert.rs (new)
- loom/src/plan_stats/export/convert_tests.rs (new; declared at the end of convert.rs the same way)

w5 owns `loom/src/plan_stats/export.rs` and declares `mod types; mod convert; mod write;` there; until it does, add nothing to `plan_stats/mod.rs` and do not edit `export.rs`. To compile alone, check with `cargo check --manifest-path loom/Cargo.toml --lib` after w5's declaration lines exist; if they do not yet, finish your edits, then report the first error and the commands still to run; the orchestrator runs them. Read-only: `record.rs`, `gates.rs`, everything under `loom/src/models`, `tokens`, `claude.rs`, `codex.rs`, `agy/mod.rs`.

## Pinned signatures (w5 calls these; all `pub(super)` in `convert.rs`, the types `pub` in `types.rs`)

```rust
pub(super) fn plan(record: &PlanStatsRecord) -> ExportPlan;
pub(super) fn exporter(ceiling_check_commands: u64) -> Exporter;
pub(super) fn version_of(text: &str) -> LoomVersion;
pub(super) fn os_family(os: &str) -> OsFamily;
pub(super) fn stage_type(name: &str) -> ExportStageType;
pub(super) fn stage_status(name: &str) -> ExportStageStatus;
pub(super) fn lane(name: &str) -> ExportLane;
pub(super) fn tier(lane: ExportLane, model: &str) -> ExportTier;
pub(super) fn language(id: &str) -> ExportLanguage;
```

## Design

- `types.rs` holds exactly the tree above, with a doc comment on every struct, enum and field saying what it counts or names, and a module comment stating the rule: no `String`, path or map; a new string-valued field is a new enum with an `Other` member. Serialised struct keys are the field names. Enum values are the kebab-case names above. No `Deserialize` (nothing reads the file back in loom).
- `exporter(c)`: `loom_version: version_of(env!("LOOM_VERSION"))`, `os: os_family(std::env::consts::OS)`, `ceilings: Ceilings { check_commands: c }`.
- `version_of`: optional leading `v`; three `.`-separated unsigned integers form the core; anything after the core (`-` or `+`) sets `development` true; a text without a parsable core gives `0.0.0` with `development` true. A numeric part that does not fit `u32` is unparsable.
- `os_family`: `"linux"`, `"macos"`, `"freebsd"`, everything else `Other`.
- `language(id)`: the 15 ids `rust typescript javascript python golang java kotlin scala csharp ruby php swift elixir cpp dart` map to their members by an exact string `match`; anything else is `Other`.
- `stage_type` and `stage_status`: parse the name with `serde_json::from_value::<StageType>(Value::String(..))` (the enum's own serde names, aliases included), then an EXHAUSTIVE `match` with no wildcard arm onto the export enum, so a variant added to `StageType` or `StageStatus` breaks the build here. A name that does not parse is `Other`.
- `lane`: the three lane consts of `tokens/plan_totals.rs`; anything else `Other`.
- `tier(lane, model)`: lowercase the name, split it on every character that is not an ASCII letter or digit, and take the first segment equal to a tier word of THAT lane: claude `haiku sonnet opus fable`; codex `luna terra sol astra`; agy `helium neon carbon`; lane `Other` gives `Other`. A whole-segment match only (`solar` is not `sol`; `gpt-6.2-sol` is `Sol`; `claude-sonnet-5-5` and `sonnet[1m]` are `Sonnet`). No segment matches: `Other`. The model name is never copied into any output.
- `plan(record)`: `wall_secs` and `execution_secs` through one private `secs(i64) -> u64` (negative gives 0); `stages` in record order; `stage_counts` from the stage types; `workers` from `record.models`: key `(lane(&m.lane), tier(lane, &m.model))`, `agents` summed with `saturating_add`, a `BTreeMap` so the rows come out sorted by lane then tier (enum declaration order); effort and tokens are not exported.
- A stage: `stage_type`, `status`, `execution_secs` through `secs`, `phase_secs`, `review_rounds: stage.review_rounds.map(u64::from)` (`None` stays `None`), `gates`.
- `languages` of the plan: `record.languages.as_ref().map(..)` mapping each id through `language`, then sorted and deduplicated (`Other` appears at most once); `None` stays `None`, `Some(vec![])` stays an empty list.
- `phase_secs`: for each span with an `ended_at`, whole seconds `(end - start)` floored at 0, summed (saturating) into the field of its `Phase` (an exhaustive `match` on `Phase`, no wildcard); a span without `ended_at` adds nothing.
- `gates`: `ExportGates` and `ExportRunClasses` from `GateStats` field by field; `u32` with `u64::from`, the `i64` fields (`wall_secs`, `wait_secs`, `held_pass_secs` at plan 1's shape) through `secs`; `slowest` and `retired_kept` (the retired key `criteria_kept`, read and never written) are not read. `classes` is `Some` only when `gates.has_run_classes()` (plan 1, `record.rs`: false when `runs > 0` and the five `runs_*` counters sum to zero). A record from before plan 1 parses, by the operator's decision of 2026-12-20, with those twelve counters at their serde default 0; nothing recorded them, so the export leaves them out. Read `record.rs` at the stage base: every `GateStats` field except `slowest` and `retired_kept` must have a field of the same name in `ExportGates` or `ExportRunClasses`, and the reverse. A field you do not find, or no `has_run_classes`: stop and report.

## Tests (names are pinned; the stage's acceptance names them)

`types_tests.rs`:
- `the_serialised_lists_are_pinned`: for each of the six enums a table of `(variant, "text")` pairs written out in full in the test, compared with `serde_json::to_value`; each table's last text is `"other"`; an exhaustive `match` helper per enum so a new variant stops the test build until it is listed.
- `every_string_of_a_maximal_export_is_in_the_closed_sets`: build a `StatsExport` holding every variant of every enum (several `ExportPlan` and `ExportStage` values, `gates: Some` and `None`), walk `serde_json::to_value` recursively, and assert every JSON string value is in the union of the six pinned lists; also assert no JSON object key is outside a pinned list of struct field names written out in the test (a free map key would fail it).
- `the_export_types_hold_no_free_text`: `include_str!("types.rs")`, drop comment lines and the test module, assert the text contains none of `String`, `PathBuf`, `Path`, `HashMap`, `BTreeMap`, `Cow`, `&str`, `Box<str>`.

`convert_tests.rs` (build `PlanStatsRecord` and `StageStats` values by literal; a helper per file is fine):
- `every_listed_model_maps_to_its_lane_and_a_tier`: each id of `CLAUDE_MODELS` under `ExportLane::Claude`, `CODEX_MODELS` under `Codex`, `AGY_MODELS` under `Agy` gives a tier other than `Other` (a model added to a ladder without a tier word fails here).
- `a_model_name_maps_by_whole_segment_and_is_never_copied`: the cases above plus `"unknown"`, `"other"`, `""`, `"SENTINEL-model-sonnet"` (Sonnet), `"solar"` under codex (Other).
- `a_tier_word_of_another_lane_is_other`: `"sonnet"` under `Codex`, `"terra"` under `Claude`, any name under `ExportLane::Other`.
- `unknown_names_map_to_other`: `stage_type("x")`, `stage_status("x")`, `lane("x")`, `os_family("plan9")`; plus `stage_type("integration-verify")` and `stage_status("needs-adjudication")` map to their members.
- `version_core_is_parsed_and_the_rest_marks_development`: `"1.2.3"`, `"v1.2.3"`, `"0.4.1-dev.3+abc1234"`, `"1.2"`, `"x"`, `"4294967296.0.0"`.
- `phase_secs_sum_closed_spans_and_ignore_open_ones`.
- `gates_drop_slowest_and_clamp_negative_figures`: a `GateStats` with a nonempty `slowest` and a negative `held_pass_secs` gives zero there and the other counters unchanged.
- `an_unrecorded_unproven_counter_stays_absent`: `reruns_unproven: None` gives no key `reruns_unproven` in the JSON of `classes`; `Some(0)` gives `0`; `Some(3)` gives `3`.
- `gates_without_run_classes_leave_the_class_counters_out`: a `GateStats` with `runs` 3, `criteria_run` 7 and every `runs_*` counter 0 gives `classes: None`, `runs` 3 and `criteria_run` 7, and its JSON has no key `classes` and no key `wait_secs`; with `runs_first` 3 it gives `Some` with `wait_secs` as recorded; with `runs` 0 (no gate job ran) it gives `Some` of zeros, which is a measured zero.
- `workers_are_summed_by_lane_and_tier_and_sorted`: two claude sonnet rows with different efforts (agents 1 and 2) give one row with 3; a codex row; an agy row; a claude row named `"unknown"` gives `Claude/Other`; the order is claude, codex, agy, then by tier.
- `every_project_kind_maps_to_a_language`: the `project_kind()` of each of the 15 `LanguageEvidence` variants (listed in the test) is a member other than `Other`.
- `a_stored_language_outside_the_set_is_other_once` (two planted ids and one real: sorted, one `Other`), `unrecorded_review_rounds_and_languages_stay_absent` (`None` gives `None`, `Some(0)` gives `Some(0)`, `Some(vec![])` gives an empty list).
- `stage_counts_match_the_stage_rows` and `a_plan_serialises_only_closed_strings` (record with a sentinel in every string field, every JSON string of `plan(&record)` in the closed sets, no sentinel in the text).

## Commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
rustfmt --edition 2021 loom/src/plan_stats/export/types.rs loom/src/plan_stats/export/types_tests.rs loom/src/plan_stats/export/convert.rs loom/src/plan_stats/export/convert_tests.rs
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::export
```

The test command needs w1 and w2 to have returned (the test crate must build) and w5's declaration lines; if it does not build because of a file you do not own, finish your edits, then report the first error and the commands still to run; the orchestrator runs them.

## Report

Files changed, test names, command output, the `GateStats` field names you mapped (so the main agent can compare with plan 1), lines added outside tests.
