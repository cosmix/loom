# s2-wait-figure: the waiting and shifting figures beside the five ceiling settings, and the surface contracts

Lane: agy neon, effort high; common.md rule 13 binds you.

Stage `admission`. Items: CS2, second half (the figure) and CS1 (each setting proven on each surface). Read `doc/plans/briefs/native-units-and-admission/common.md` and `doc/plans/briefs/native-units-and-admission/queue-skeleton/shared-types.md` first. Worker s1 of this stage runs before this one: it adds `PlanStatsRecord.waits`. Code facts below were read at commit 62beb743c unless a sentence says it is a condition; read every range again at the stage base and anchor edits by symbol name or sentinel phrase (`rg -F`), never by line number.

## Goal

`loom config --list`, the inspector of the `loom config` screen and the web entry field `ConfigEntry.figure` all print one line of text per key, taken from one function: `plan_stats::waits::figure_line(key: &str, home: &Path, project: Option<&str>) -> Option<String>`. This worker adds five match arms to it. A worker waits only behind a working limit the daemon set after a throttle, or behind a ceiling the user set; a unit may also start on another provider (a shift). The lines say which.

| Key | Reads | Noun |
| --- | --- | --- |
| `ceilings.claude_workers` | `waits.claude` | `ready claude workers` |
| `ceilings.codex_workers` | `waits.codex` | `ready codex workers` |
| `ceilings.agy_workers` | `waits.agy` | `ready agy workers` |
| `ceilings.stages_at_once` | `waits.stages` | `ready stages` |
| `ceilings.shift_percent` | the three shift counts of every provider | none |

No surface gets a row, a component or a line of its own: every surface already lists each registered key and prints whatever `figure_line` returns. If at the stage base a surface does not print the figure for a key that has an arm, stop and report which one; do not edit the surface.

## The texts, pinned

Let `W` be the number of records of the window that carry `waits` (a record without the field says nothing and is not counted). The window and the project rule are those of the existing `ceilings.check_commands` arm. When `W` is 0 every arm returns `None`: that is "no record".

Provider key, with `{noun}` from the table, `ls`/`lc` the summed seconds and count of `behind_limit`, `cs`/`cc` those of `behind_ceiling`:

```text
{noun} did not wait (runs: {W})
{noun} waited {ls} s behind a limit after a throttle (waits: {lc}) and {cs} s behind the ceiling (waits: {cc}), runs: {W}
```

The first when `lc + cc` is 0, the second otherwise. Example: `ready codex workers waited 40 s behind a limit after a throttle (waits: 2) and 0 s behind the ceiling (waits: 0), runs: 1`.

`ceilings.stages_at_once`, with `s` and `c` the summed seconds and count of `waits.stages`:

```text
ready stages did not wait (runs: {W})
ready stages waited {s} s behind the ceiling (waits: {c}), runs: {W}
```

`ceilings.shift_percent`, over the three providers in the order claude, codex, agy and, within one provider, the reasons `shifted_leading`, `shifted_no_room`, `shifted_unavailable`; a part with count 0 is left out:

```text
no unit shifted to another provider (runs: {W})
units shifted (runs: {W}): {part}, {part}
```

where a part is `{n} from {provider} on quota headroom` (leading), `{n} from {provider} for no room` or `{n} from {provider} for an unavailable lane`. Example: `units shifted (runs: 3): 5 from claude on quota headroom, 1 from claude for no room`. The first line when the total is 0.

All sums use `saturating_add`.

## What exists before this stage (conditions; none is a fact at 62beb743c)

An earlier plan of the program (verification core, stage `check-settings`) builds, and this plan's skeleton extends:

- `loom/src/plan_stats/waits.rs` holding `figure_line` with the signature above and one arm, for `ceilings.check_commands`. It reads the 20 newest finished plans of the project in the user's statistics archive (`plan_stats::scan_archive`, records newest first, already sanitized) and returns one line. A key without an arm returns `None`.
- `ConfigEntry.figure` (`loom/src/commands/status/web/config_api/wire.rs`, `entries.rs`; `web/src/api/config.ts`), the inspector of `loom/src/commands/config/tui/render/inspector.rs` and `loom config --list` print that line.
- The skeleton registered `ceilings.claude_workers`, `ceilings.codex_workers`, `ceilings.agy_workers` (default 0, project tier), `ceilings.stages_at_once` (default 4, minimum 1) and `ceilings.shift_percent` (default 75, 1 to 100) in `loom/src/user_config/ceilings.rs`, and regenerated `web/src/api/fixtures/config.json` and the section assertions of `web/src/components/settings-model.test.ts` in the same merge.

## Files owned

- `loom/src/plan_stats/waits.rs` (built by the earlier plan; you add arms)
- `loom/src/plan_stats/waits/figure_tests.rs` (new)
- `loom/src/plan_stats/wait_contract_tests.rs` (new), plus its `#[cfg(test)] mod wait_contract_tests;` line in `loom/src/plan_stats/mod.rs`: worker s1 owns that file, so this line is written by the stage's main agent after s1 returns; report the need, do not edit `mod.rs`.
- `loom/src/commands/config/ceilings_contract_tests.rs` (new) and its `#[cfg(test)] mod ceilings_contract_tests;` line in `loom/src/commands/config/mod.rs`
- `loom/src/commands/config/tui/tests/ceilings.rs` (new) and its `mod ceilings;` line in `loom/src/commands/config/tui/tests.rs`
- `loom/src/commands/status/web/config_api/ceilings_contract_tests.rs` (new) and its `#[cfg(test)] mod ceilings_contract_tests;` line in `loom/src/commands/status/web/config_api/tests.rs`

## Change

1. **Read `waits.rs` at the stage base.** Find how the `ceilings.check_commands` arm selects its records (project filter, window, `None` when the project has none) and how it formats its line.
2. **One record selection.** If the selection is already a private function returning the window's records, call it from the new arms. If the existing arm inlines the scan, move the selection into `fn recent(home: &Path, project: Option<&str>) -> Vec<PlanStatsRecord>` and point the existing arm at it without changing what it returns. Do not change the window, the project rule or the existing arm's text.
3. **The lines.** Add private functions in `waits.rs` (or in `waits/figure.rs` declared from `waits.rs` if the file would pass 400 lines): `provider_line(noun, records, pick)`, `stages_line(records)`, `shift_line(records)`, each returning `Option<String>` in the texts above, and the five arms in the `match key` of `figure_line`.
4. **Tests.** At the end of `waits.rs` add `#[cfg(test)] mod figure_tests;` (file `loom/src/plan_stats/waits/figure_tests.rs`). If the earlier plan already declares a test module in `waits.rs`, add yours beside it under another name.
5. **Surface contracts.** Four contract files; scenarios under Tests.
6. **Fixture check.** Run `cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api::tests::the_config_fixture_matches_a_real_payload`. It passes when the skeleton regenerated the fixture. If it fails, report; do not regenerate it here.

## Tests

In `loom/src/plan_stats/waits/figure_tests.rs` (publish records with `crate::plan_stats::publish`; build them with `tests_fixture::{run, finished, two_lane_tokens}` and `build::assemble`, then set `record.project` and `record.waits`; give each record its own plan id with `RunIdentity::new(at(offset), slug, Uuid)` so file names sort by time; redirect the home with `redirect_user_config` as `contract_tests.rs` does):

- `each_key_reads_its_own_entry`: one record (project `demo`) with stages `{90, 2}`; claude limit `{10, 1}`; codex limit `{40, 2}` and ceiling `{5, 1}`; agy ceiling `{7, 4}`. The four keys return exactly `ready stages waited 90 s behind the ceiling (waits: 2), runs: 1`, `ready claude workers waited 10 s behind a limit after a throttle (waits: 1) and 0 s behind the ceiling (waits: 0), runs: 1`, `ready codex workers waited 40 s behind a limit after a throttle (waits: 2) and 5 s behind the ceiling (waits: 1), runs: 1`, `ready agy workers waited 0 s behind a limit after a throttle (waits: 0) and 7 s behind the ceiling (waits: 4), runs: 1`. Rejects: an arm that reads another provider; limit and ceiling merged.
- `a_quiet_run_reads_differently_from_no_record`: a record whose `waits` is all zeros gives `ready codex workers did not wait (runs: 1)`, `ready stages did not wait (runs: 1)` and `no unit shifted to another provider (runs: 1)`; a record with `waits: None` alone, or an empty archive, gives `None` for all five keys. Rejects: one text for "nothing waited" and "nothing recorded".
- `shifts_are_listed_per_provider_and_reason`: claude shifted `5` leading and `1` no room, agy `2` unavailable, in one record: the `ceilings.shift_percent` line is `units shifted (runs: 1): 5 from claude on quota headroom, 1 from claude for no room, 2 from agy for an unavailable lane`. Rejects: a total without reasons; a wrong order; a zero part printed.
- `totals_add_over_the_window_and_skip_other_projects`: three records of project `demo` (codex limit `{10, 1}`, `{20, 2}`, and one with `waits: None`) and one of project `other` (codex limit `{500, 9}`). The `demo` codex line reads `ready codex workers waited 30 s behind a limit after a throttle (waits: 3) and 0 s behind the ceiling (waits: 0), runs: 2`. Rejects: a sum over every project; a record without the field counted in `runs`.
- `only_the_newest_records_of_the_window_count`: one project, one record more than the window of the existing `check_commands` arm (read the number at the stage base), the oldest carrying codex limit `{1000, 5}`, the others `{1, 1}`. The line does not contain `1000`. Rejects: a sum over the whole archive.
- `a_summed_overflow_saturates`: three records whose codex limit `secs` are `MAX_SAFE_INTEGER` each; no panic and the line holds `27021597764222973`. Rejects: unchecked addition.

Surface contracts. Each runs in a scratch tree with a redirected user config (`redirect_user_config`) and a workspace, as the neighbouring tests do. Values: claude 1, codex 2, agy 3, stages_at_once 5, shift_percent 60, each distinct so a swapped key shows.

- `ceilings-keys-on-the-cli` (`ceilings_contract_tests.rs` of `commands::config`): `list()` has a row for each of the five keys, with defaults 0, 0, 0, 4 and 75. `execute(ConfigArgs { key, value, list: false, print: false, project: false })` sets each; `print_key` returns each value back; with `project: true` the project file holds the value and the user file is untouched. After a record with `waits` is published under the redirected home with its project set to the scratch repository's `project_name`, the `list()` rows of the codex key and of `ceilings.shift_percent` carry the pinned lines. Rejects: a key missing from `--list`; a setter or getter wired to a neighbouring key; no figure on the CLI.
- `ceilings-keys-on-the-screen` (`tui/tests/ceilings.rs`): `scratch()` with workspace; for each key `focus_by_name`, `retype_focused_row`, `commit_edit`, `save`; reload with `scratch.state()` and read the value back for the five keys. The inspector text for the focused codex row contains the pinned line after the same publish (read `render/inspector.rs` at the stage base for the function that builds that text and call it). Rejects: a key without a screen row; an edit saved under another key; no inspector figure.
- `ceilings-keys-on-the-web` (`config_api/ceilings_contract_tests.rs`): `payload(base)` has the five entries, none operator-only, `scopes` holding user and project. `update(base, body)` answers 200 for a user write and a project write of each key, `effective.value` and `effective.source` follow, and a value outside the key's range (`ceilings.shift_percent` 0 and 101, `ceilings.stages_at_once` 0) is refused with a non-200 status. After the publish, the codex and shift_percent entries' `figure` equal the pinned lines. Rejects: a key filtered out as operator-only; user-only scopes; a range not enforced; no `figure` on the wire.
- `wait-totals-reach-the-archive-and-the-figure` (`plan_stats/wait_contract_tests.rs`): work directory fixture (`tests_fixture::work_dir`), redirected home, plan id `PLAN_ID`. `note_worker_wait(Codex, WorkingLimit, 20)` twice, `note_stage_wait(7)`, `note_shift(Claude, LeadingSignal)`; `finish_plan` archives; `scan_archive` shows codex `behind_limit {40, 2}`, stages `{7, 1}`, claude `shifted_leading 1`; `figure_line("ceilings.codex_workers", home, Some(project))` returns the pinned line with `runs: 1`. A second run (another plan id, no `waits.json`) archives `waits` of zeros and its line reads `did not wait`. Totals written under another plan id are not in the first run's record. Preconditions: `finish_plan` uses an existing archive as it is; `figure_line` returns `None` for an unknown key and for a project with no record carrying `waits`. Rejects: totals read before the daemon wrote them; totals carried across runs; a zero block missing for a quiet run.

## Check commands

```bash
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::waits
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::wait_contract_tests
cargo test --manifest-path loom/Cargo.toml --lib commands::config
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api
cargo clippy --manifest-path loom/Cargo.toml --lib -- -D warnings
```

Read the printed test names; a filter that selects zero tests is a failure of the filter.

## Traps

- The lines and the arms are the only new surface text. Do not add a key, a column, a component or a string to a surface.
- `figure_line` is called with the user's loom home and the project name. The fixture test builds its payload in a scratch tree whose project has no archived record, so the arms return `None` there. If the fixture shows a figure for one of the five keys, the home is not redirected: report it.
- A record published before this field existed has no `waits`; it is outside `W` and adds nothing.
- Do not read `waits.json` here. The archive is the source.
- No count cap, delay or default is introduced by this worker.

## Report

Files changed; the module lines that need the main agent (`plan_stats/mod.rs`); whether the fixture check passed; the line count of `waits.rs`; whether you moved the selection (step 2); sentences you made false; lines added and deleted outside tests; any check you could not run and why.

## A rule of the earlier plan's export and figure that binds you

A number this stage adds to the record, to the export or to a figure has a way to say it was not recorded: an `Option` on the Rust side, absent in the file, never a 0 that nobody measured. A record of a run with no `waits.json` has no `waits` field; the export types of the earlier plan (`loom/src/plan_stats/export/types.rs`, where `ExportGates` now carries its run classes as an optional member) take your fields as optional members; and the struct the figure function reads recent runs into has a field for runs that recorded nothing, which your arms set as the existing arm does.
