Read doc/plans/briefs/verification-core/common.md first, in full: decision D2.6 and the rules bind you. This brief is otherwise self-contained.

# stats-export / w5-export-command

Statements about the repository were read at 62beb743c, before plan 1 (`PLAN-tail-and-shape`) and this plan's `verification-skeleton` stage ran. Both rewrite files named here. Before you edit, run `loom map --outline <file>` on every file you own and read the ranges again; anchor every edit by symbol or sentinel, never by line number. A name this brief takes from plan 1 or from the skeleton that you do not find at the stage base: stop and report the name you found; change no decision on your own.

Rules that bind every worker of this stage: production files at most 400 lines and functions at most 50 (`loom/tests/maintainability.rs`); no compatibility code and no reader for an older record shape; errors are `anyhow::Result` with `.context(..)`; log through `tracing`, never `println!` outside the one command printer named in w5; comments and test names hold for a project in any language; no names of people, no home or scratch paths in code, tests or fixtures. You write no git and nothing under `.loom/`. Run no whole-suite command; the scoped commands below are yours.

Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you.

## Problem

Decision D2.6: `loom stats export --out <file>` reads the user's archive, converts each record through the closed types of w4, sorts the plans by content, writes the file with the tree's create-new helper (never over an existing entry, never through a link), and prints what it wrote. The proof that no record string leaves the machine is here: a test seeds sentinels into every string of the archive and asserts the written bytes hold none. w4 writes the types and the conversion; you call them.

## The export, as settled (read once; every worker of the stage works from it)

`loom stats export --out <file>` writes one JSON file from the user's archive of finished plans (`plan_stats::scan_archive`, every project, no project name). loom sends nothing and has no network code. Every string in the file is a member of a closed set compiled into the binary; a value outside its set is written as that set's member `other`. The export types hold no `String`, no path and no map: every string-valued field is an enum with a fixed list of serialised values, every number is an unsigned integer, every other field is a bool or a struct. Dropped on purpose: plan id, plan name, project, stage ids and names, `gates.slowest`, every absolute time, the stage's own model and effort, the model effort of a worker row.

The tree, in the module `loom/src/plan_stats/export/types.rs` (field order is the JSON order; every struct and enum derives `Debug, Clone, PartialEq, Eq, Serialize`; enums add `Copy, PartialOrd, Ord` and `#[serde(rename_all = "kebab-case")]`):

```rust
pub const FORMAT_VERSION: u32 = 1;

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

Where loom already holds each value (read at 62beb743c): `ExportStageType` from `models::stage::StageType` (`models/stage/kinds.rs`, serde kebab-case); `ExportStageStatus` from `models::stage::StageStatus` (`models/stage/status.rs`, serde names); `ExportLane` from the lane consts `CLAUDE_LANE`, `CODEX_LANE`, `AGY_LANE` (`tokens/plan_totals.rs`); `ExportTier` from the three ladders `crate::claude::CLAUDE_MODELS` (haiku, sonnet, opus, fable), `crate::codex::CODEX_MODELS` (ids `gpt-<version>-<family>` with the families luna, terra, sol, astra) and `crate::agy::AGY_MODELS` (helium, neon, carbon); `OsFamily` from `std::env::consts::OS`; `ExportLanguage` from the record's `languages` ids (see w1: the `project_kind()` values of the 15 `LanguageEvidence` variants, `language/evidence.rs` and `language/registry.rs`); the phase kinds from `models::stage::phases::Phase`; the gate counters from `plan_stats::GateStats` (plan 1 renames and adds fields; `ExportGates` names are the `GateStats` names after plan 1, without `slowest`).

Order and identity: the record's stage order is kept (start order, no date). The plans are sorted by content, not by date: `(wall_secs, execution_secs, stages.len(), serde_json text of the plan)` ascending, so the order carries no chronology and no file name. The plan count and each plan's durations remain; they carry no identifier. Two new record fields, both additive and optional on read (`#[serde(default, skip_serializing_if = "Option::is_none")]`, the repository convention for an added field): `StageStats.review_rounds: Option<u32>` and `PlanStatsRecord.languages: Option<Vec<String>>` (see w1). `SCHEMA_VERSION` does not change. `None` means not recorded (a run before the change); the export leaves such a field out of the file and never writes 0 or an empty list for it.

Workers are exported per plan (M, a consequence the authors drew): the record keeps its model rows per plan, and the per-stage form would cost a second record field per stage. A language id outside the closed set (a planted record) is written as `other`, once.


## What the skeleton stage left (verify first)

- `loom/src/plan_stats/mod.rs` declares `mod export;` and re-exports `pub use export::export_stats;`; the CLI (`loom/src/cli/types*.rs`, `cli/dispatch.rs`) has `loom stats export --out <path>` calling `crate::plan_stats::export_stats(&out)`. Run `rg -n "export_stats" loom/src`: if the call or the re-export is missing, report it and stop.
- `loom/src/plan_stats/export.rs` holds the stub `pub fn export_stats(_out: &Path) -> anyhow::Result<()> { todo!("replaced by stage stats-export") }`. You replace the whole file.
- `UserConfig::ceiling_check_commands()` exists (`loom/src/user_config/ceilings.rs`, key `ceilings.check_commands`, integer, default 4); read its return type at the stage base.

## Files you own

- loom/src/plan_stats/export.rs (replace the stub; keep the line `#[cfg(test)] mod contract_tests;` if the contract session added it)
- loom/src/plan_stats/export/write.rs (new)
- loom/src/plan_stats/export/tests.rs (new; declared in export.rs as `#[cfg(test)] mod tests;`)

Read-only: w4's `export/types.rs` and `export/convert.rs` (signatures pinned in w4's brief and repeated below), `export/contract_tests.rs` and `loom/tests/stats_export_contracts.rs` (frozen by the contract session), `publish.rs` (`scan_archive`, `ArchiveScan`, `publish`, `loom_home`).

## Pinned signatures

From w4 (`pub(super)` in `export/convert.rs`): `plan(&PlanStatsRecord) -> ExportPlan`, `exporter(u64) -> Exporter`. Yours, in `export.rs`:

```rust
/// The command: reads the user's archive, writes `out`, prints the summary.
pub fn export_stats(out: &Path) -> anyhow::Result<()>;
/// Everything but the printing, with the home and the exporter block given. The contract tests call this.
fn export_from(home: &Path, out: &Path, exporter: Exporter) -> anyhow::Result<ExportArchive>;
fn build_export(home: &Path, exporter: Exporter, limit: usize) -> StatsExport;
fn sort_plans(plans: &mut [ExportPlan]);
fn summary_lines(archive: &ExportArchive, out: &Path) -> Vec<String>;
```

In `export/write.rs`: `pub(super) fn write_export(out: &Path, export: &StatsExport) -> anyhow::Result<()>`.

## Design

- `export_stats`: `let home = crate::plan_stats::loom_home()?`; the ceiling is `u64::try_from(crate::user_config::UserConfig::load().ceiling_check_commands()).unwrap_or(u64::MAX)` (valid for a `u32` or `usize` return); `export_from(&home, out, convert::exporter(ceiling))?`; print `summary_lines` with `println!` (the one place this stage prints); return `Ok(())`. The user value is what the command exports; a project override of the ceiling is not read (the export spans projects).
- `build_export(home, exporter, limit)`: `scan_archive(home, limit)` (`limit` is `EXPORT_MAX_PLANS: usize = 1000` from `export_from`, the bound `global_stats::MAX_PLANS` also uses; a comment says the two stay equal and that a change of one asks whether the other follows; do not import `global_stats`, which imports this module); `archive`: `plans` the number of records, `skipped` = `unreadable + oversize + unsupported` as `u64`, `truncated` = `scan.truncated`; `plans` = `convert::plan` of each record, then `sort_plans`. A record the archive reader refused is never converted. `format_version: FORMAT_VERSION`.
- `sort_plans`: `sort_by_cached_key` on `(wall_secs, execution_secs, stages.len(), serde_json::to_string(plan).unwrap_or_default())`. The order follows content only: the archive lists newest first by file name, and that order must not reach the file. Comment this.
- `export_from`: build, `write::write_export(out, &export)?`, return the `ExportArchive`. An absent archive is zero plans and still writes a valid file.
- `summary_lines`: line 1 `Wrote <n> plan(s) to <out>` (use `plan` when n is 1); a line `Skipped <k> archive file(s) this build cannot read` only when `skipped > 0`; a line `Read only the newest <EXPORT_MAX_PLANS> plans; older ones are not in the file` only when `truncated`; last line, one line: `The file holds counts, durations and labels from fixed lists and nothing else; loom sends nothing, send it yourself if you choose.`
- `write_export`: bytes = `serde_json::to_vec_pretty(export)` plus a trailing newline. Split `out` into a parent (empty parent means `.`) and a file name; a path with no file name (`/`, `..`) is an error. Open the parent with `std::fs::File::open` and require a directory (the parent may be a link, as the loom home may be in `publish.rs`; `publish.rs`'s own helper is private and that file is not yours, so write these few lines here), convert to an `OwnedFd`, and call `crate::fs::safe_replace::create_new::publish_new_in_dir(&dir, name, &bytes, 0o600)`. `Ok(false)` (an entry of any kind exists, a dangling link included) gives `bail!("{} already exists; loom stats export never replaces a file, choose another --out", ..)` and leaves the entry untouched. Add `.context` naming `out` to every other error. No temporary file remains (the helper removes it).
- No network code, no `std::net`, no HTTP client, no environment read beyond `loom_home` and the user configuration.

## Tests in `export/tests.rs` (names are pinned; the stage's acceptance names them)

Build the home with `tempfile::TempDir`, archive records with `crate::plan_stats::publish` into it (`PlanStatsRecord` literals at the current `SCHEMA_VERSION`; read the struct at the stage base) and an `Exporter` literal, never the real user config.

- `no_sentinel_string_reaches_the_export_bytes`: two archived plans whose every free-form string is a unique sentinel with a common prefix: plan id (letters, digits, `-`), plan name (include the text `cargo test /work/sntl/path`), project, two stage ids and names, the stages' `model` and `effort`, a model row's `model` and `effort` (`SNTL-model-sonnet` under lane `claude`), and a gate `slowest` label `acceptance-9137`. Seed a plan record's `languages` with `Some(vec!["SNTL-language-/work/sntl".to_string(), "rust".to_string()])` and one stage with `review_rounds: None` (another with `Some(2)`). Call `export_from`, read the file, assert none of the sentinels (nor `acceptance-9137` nor the plan id) occurs in the bytes, and that `"sonnet"`, `"claude"`, `"rust"` and `"other"` do, that the planted language left as `"other"` and the stage with `None` has no `review_rounds` key.
- `every_string_in_the_written_file_is_a_closed_set_member`: parse the file from the previous scenario's shape and assert every string value is in the union of the six lists (`other`, `sonnet`, `claude`, `linux`, `standard`, `completed` and the rest, written out in the test), every key is a known field name, and `format_version` is 1.
- `plans_are_ordered_by_content_not_by_date`: three records whose file names order newest-first one way and whose durations order the other way; the exported order is by `wall_secs` ascending; ties break on stage count then text.
- `a_record_without_the_optional_fields_still_exports`: a current-version record whose JSON lacks `review_rounds` and `languages` is exported (`plans` 1) with both keys absent.
- `the_export_of_one_archive_is_byte_identical_twice` (two output paths, same exporter).
- `an_archived_record_from_before_plan_1_is_exported_without_classes`: one archive file written as JSON text of a version 1 record, which is what archives from before plan 1 hold (`"schema_version": 1`; a `working` block with the series `main`, `subagent` and `codex` and no `agy`; gate statistics with `runs` 3, `criteria_run` 7, `"criteria_kept": 3`, none of the twelve counters; no `review_rounds`, no `languages`). Plan 1's readers accept version 1; if the file is refused at your stage base, stop and report. The keys such a file must hold, and no other, are listed in common.md ("A version 1 record file, for a fixture"); after the read the record carries the current version, so assert on its shape and never on a version of 1. Expected: `plans` 1, `skipped` 0; the stage's `gates` has `runs` 3, `criteria_run` 7 and no `classes`. A second file as plan 1's binary writes it (the twelve counters present, `runs_first` 2, `wait_secs` 7) exports `classes` with `wait_secs` 7. These two push whole records through `scan_archive`; the frozen contract `export-leaves-unrecorded-fields-absent` asks the same.
- `unreadable_oversize_and_unsupported_files_are_counted_as_skipped`: one good record, one `{not json` file, one file over `MAX_RECORD_BYTES`, one record of `SCHEMA_VERSION + 1` (a version this build does not know; the reader counts it as unsupported): `plans` 1, `skipped` 3.
- `an_archive_over_the_limit_is_marked_truncated`: `build_export` with limit 2 over 3 records: two plans, `truncated` true.
- `a_missing_archive_exports_zero_plans`.
- `write_refuses_an_existing_file_and_leaves_it_alone` (content unchanged, error text names the path); `write_refuses_a_dangling_symlink_at_the_name` (the link target is not created); `write_creates_a_private_file_ending_in_a_newline` (mode `0o600`); `write_refuses_a_missing_parent_directory`; `write_refuses_a_path_without_a_file_name`.
- `the_summary_reports_counts_and_that_nothing_is_sent`: the first line and the last line (contains `fixed lists` and `sends nothing`); the skipped and truncated lines appear only when they apply.

## Commands

```text
cargo check --manifest-path loom/Cargo.toml --lib
rustfmt --edition 2021 loom/src/plan_stats/export.rs loom/src/plan_stats/export/write.rs loom/src/plan_stats/export/tests.rs
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::export
```

You compile after w4's files exist; the test build needs w1 and w2 to have returned. If either is missing, check with `cargo check --lib` only; finish your edits, then report the first error and the commands still to run; the orchestrator runs them.

## Report

Files changed, test names, command output, the return type of `ceiling_check_commands` you found, lines added outside tests.
