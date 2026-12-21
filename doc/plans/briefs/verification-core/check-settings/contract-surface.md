# check-settings: the public surface the contracts call

Read `doc/plans/briefs/verification-core/common.md` (D2.4) first. Read at commit 3d7d3271f; read each function again at the stage base. The contract session writes tests only; it implements nothing.

## The figure text (exact)

```text
gate jobs waited 312 s for a slot over 41 jobs in the last 20 plans of project loom
gate jobs waited 0 s for a slot over 1 job in the last plan of project loom
no finished plan of this project in the statistics archive yet
```

Only the key `ceilings.check_commands` has a figure. `figure_line` returns `None` for any other key and when the project is `None`. The third text is the result when no plan of the project is archived.

## Functions and entry points

| Surface | Entry the test calls | Preconditions read from its early returns |
| --- | --- | --- |
| The function | `crate::plan_stats::waits::figure_line(key: &str, home: &Path, project: Option<&str>) -> Option<String>` | `project == None` returns `None`. A key without an arm returns `None`. The archive is `<home>/stats/plans/*.json`; `scan_archive` keeps a record only when the file stem equals its `plan_id` and its `schema_version` is one the reader accepts (1 or 2 after plan 1), so seed with `plan_stats::publish` (re-exported under `cfg(test)`), never by copying a file under another name. A record matches when `PlanStatsRecord.project == Some(project)`. Reads the 200 newest archive files, then the 20 newest matching records. |
| `loom config --list` | `commands::config::list()` (private; the contract sits in a child module of `commands::config`, so it reaches it with `super::list`) | Needs the user config redirected (`redirect_user_config`; the loom home is the redirect file's directory), the working directory inside a git repository whose `.loom/work` exists (`project_root()` is the git top level; `Workspace::open` returns `None` without `.loom/work`, and no workspace means no figure), a serial test (it changes the working directory). Pattern: `config/contract_tests.rs` (`project_with_workspace`, `CwdGuard`, `#[serial_test::serial]`). |
| The settings screen | `ConfigState::load_from(base)` then `render::draw` over a `ratatui::backend::TestBackend` | `Workspace::open(base)` needs `<base>/.loom/work` (`WorkDir::new(base).initialize()`); the loom home is the redirect directory (`redirect_user_config(base/user-config.toml)` makes it `base`). Pattern: `config/tui/tests.rs` (`scratch`) and `tests/rendering.rs` (`screen_sized`). The panel form needs width at least 112; the strip form below it. |
| The web entry | `commands::status::web::config_api::payload(base: &Path) -> Result<String>` (JSON) | Same workspace and redirect needs as the screen: `Workspace::open(base)`. Pattern: `config_api/tests.rs` (`scratch`, `parse`). Parse as `serde_json::Value` to see whether the key `figure` is present. |
| The dialog | `renderAt("?settings=1", client)` from `web/src/test/settings-kit.tsx` with a snapshot passed through `configResponseSchema.parse` | The zod schema strips unknown keys, so the snapshot must pass through it, as `settings-note.contract.test.tsx` does. Phone width: the `matchMedia` override `(max-width: 699px)` of that file. |

The project name a test passes is `crate::planning::runtime::project_name(<repo or tree root>)`: the canonical directory name with every character outside `[A-Za-z0-9._-]` as `_`.

## Shared seeding helper (the contract session writes it first)

The contracts of all four Rust files seed the archive through one helper that lives in the frozen file `loom/src/plan_stats/waits/contract_tests.rs` and is visible crate-wide under `cfg(test)`:

```rust
pub(crate) fn seed_plan(home: &Path, project: &str, ordinal: u32, wait_secs: i64, gate_jobs: u32);
```

It publishes one finished-plan record (`plan_stats::publish`) whose `project` is `project`, whose file name sorts by `ordinal` (newest = highest; the plan id must begin with a UTC timestamp `YYYYMMDDTHHMMSSZ` increasing with `ordinal`, then `-seed-<ordinal>`), and whose one stage carries `GateStats` with `wait_secs`, `runs = gate_jobs` and `runs_first = gate_jobs`, so `GateStats::has_run_classes()` is true for it. A second helper in the same file, `pub(crate) fn seed_plan_without_run_classes(home: &Path, project: &str, ordinal: u32, gate_jobs: u32)`, publishes the same record with `runs = gate_jobs`, every `runs_*` counter 0 and `wait_secs` 0: what a record written before plan 1 reads as (plan 1 keeps such a record readable, by the operator's decision of 2026-12-20). Build the record from `plan_stats::build::assemble` as `plan_stats/tests_files.rs::record_with` does, then set `record.project` and the stage's `gates`. Build the `GateStats` value without naming every counter: take it from `gates::gate_stats(&[one GateRun])` (read `GateRun` at the stage base) and assign `wait_secs` and `runs`, or deserialize a record template and edit it; a literal of every counter breaks when a sibling stage adds one. The declaration `#[cfg(test)] pub(crate) mod contract_tests;` in `waits.rs` is a plain `mod` item.

## Where each contract's file and module declaration go

| Contract | File | Declared in (scaffold, owned by this stage) | Runner |
| --- | --- | --- | --- |
| `figure-counts-the-newest-twenty-plans-of-the-project`, `a-planted-wait-cannot-overflow-the-sum`, `a-record-without-run-classes-is-not-a-measured-zero` | `loom/src/plan_stats/waits/contract_tests.rs` | `loom/src/plan_stats/waits.rs` | cargo-test, package `loom` |
| `list-shows-the-waiting-figure` | `loom/src/commands/config/figure_contract_tests.rs` | `loom/src/commands/config/mod.rs` | cargo-test |
| `inspector-shows-the-waiting-figure` | `loom/src/commands/config/tui/figure_contract_tests.rs` | `loom/src/commands/config/tui/mod.rs` | cargo-test |
| `web-entry-carries-the-waiting-figure` | `loom/src/commands/status/web/config_api/figure_contract_tests.rs` | `loom/src/commands/status/web/config_api.rs` | cargo-test |
| `dialog-renders-the-figure` | `web/src/components/settings-figure.contract.test.tsx` | none | vitest, cwd `web` |

Test paths: `plan_stats::waits::contract_tests::<fn>`, `commands::config::figure_contract_tests::<fn>`, `commands::config::tui::figure_contract_tests::<fn>`, `commands::status::web::config_api::figure_contract_tests::<fn>`. Test names: `figure_counts_the_newest_twenty_plans_of_the_project`, `a_planted_wait_cannot_overflow_the_sum`, `a_record_without_run_classes_is_not_a_measured_zero`, `list_shows_the_waiting_figure`, `inspector_shows_the_waiting_figure`, `web_entry_carries_the_waiting_figure`; the web test is one `it` named `keeps the figure through the schema and renders it at both widths`.

## Contracts without a stage symbol that is not yet built

Every contract calls only names that exist at the stage base after the skeleton merges (`figure_line`, `list`, `load_from`, `payload`, the key `ceilings.check_commands`, its default 4) or that this stage's contracts define (`seed_plan`). The function bodies are the red part: the stub `figure_line` panics, and every contract fails on that panic or on a missing `figure`. Of the names plan 1 adds to `GateStats`, the contracts use `runs`, `wait_secs`, `runs_first` and `has_run_classes()` and no other.

## Walk through another language

The figure reads one archive of one installation; nothing in it depends on Rust. A single-package Python or Go project run under loom has the same record (`project` is its directory name) and the same line.
