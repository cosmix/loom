# Worker w1-waits: the figure function

Read `doc/plans/briefs/verification-core/common.md` in full first (decision D2.4 and the rules). Statements here were read at commit 3d7d3271f, a pointer only: before editing, read every file you own again at the stage base (`loom map --outline <file>`, then the range) and anchor by symbol, never by line number. The stage base also holds the skeleton stage's work (the key `ceilings.check_commands`, a stub `loom/src/plan_stats/waits.rs`); a name this brief lists as built by it that is missing at your base means stop and report what you found instead.

You own the one function every setting surface calls. Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. About 15 minutes.

## Files you own

- `loom/src/plan_stats/waits.rs` (replace the stub body; keep the stub's visibility on `figure_line`)
- `loom/src/plan_stats/waits/tests.rs` (new; declare it in `waits.rs` as `#[cfg(test)] mod tests;`)

You do not touch `loom/src/plan_stats/mod.rs`, `record.rs`, `publish.rs`, `build.rs` or `export.rs`. `waits/contract_tests.rs` is frozen by the contract session (its declaration `#[cfg(test)] pub(crate) mod contract_tests;` is already in `waits.rs`; keep it `pub(crate)` when you replace the stub's body, because the tests of w2 and w3 call `seed_plan` through it from `commands::`): never edit it. It holds the seeding helper your tests call (`seed_plan`; read its signature at the base).

## Pinned surface (the other three workers compile against it)

```rust
/// Newest plans of the project the figure sums.
pub(crate) const RECENT_PLANS: usize = 20;

/// The text printed beside `key`; `None` when the key has no figure or `project` is `None`.
pub(crate) fn figure_line(key: &str, home: &Path, project: Option<&str>) -> Option<String>;

/// What the three surfaces call: resolves the loom home and the project name, then `figure_line`.
pub(crate) fn figure_for(key: &str, workspace: Option<&Workspace>) -> Option<String>;

/// The project name of the repository a `<repo>/.loom/work` directory belongs to.
pub(crate) fn project_of_workspace(work_root: &Path) -> Option<String>;
```

`Workspace` is `crate::user_config::workspace::Workspace`; `Workspace::root()` is the `.loom/work` directory. The module is declared `pub(crate) mod waits;` in `plan_stats/mod.rs` by the skeleton stage; callers use `crate::plan_stats::waits::...`.

## Decisions (settled; do not reopen)

1. **The figure** is the sum of `GateStats.wait_secs` and of `GateStats.runs` over every stage that recorded its run classes (decision 4) of the newest 20 archived plans whose `PlanStatsRecord.project` equals the project name. The archive holds finished plans only (`plan_stats/publish.rs`, `scan_archive`, read at 3d7d3271f).
2. **This project** is told by name. The record holds only `project`, the sanitized directory name of the repository root (`planning::runtime::project_name`, written by `plan_stats/build.rs::project_of`); nothing else identifies a project in the archive, and two repositories in directories of one name share a figure. The line says so by naming the project.
3. **Reading the archive:** `super::scan_archive(home, SCAN_LIMIT)` with `SCAN_LIMIT = 200`, because it returns the newest files of every project and the filter runs after it. A project whose newest plans lie beyond 200 archive files shows fewer than 20 plans, and the line states how many it counted. Comment the constant: revisit it when one installation archives far more plans than 200 per project mix, by adding a project filter to the archive reader.
4. **Records from before plan 1** parse (operator's decision of 2026-12-20; plan 1 reads the retired key `criteria_kept` and gives its twelve new counters a serde default). In such a record `wait_secs` is 0 because nothing recorded it. `GateStats::has_run_classes(&self) -> bool` (plan 1, `record.rs`) tells the two apart per stage: it is false when `runs > 0` and the five `runs_*` counters sum to zero. A stage whose gate statistics have no run classes adds nothing to the wait or to the jobs, and its plan is counted in `unrecorded`. A wait of 0 from such a record is never shown as a measured zero. If `has_run_classes` is not at the stage base, stop and report.
5. **A plan without gate stats** (`StageStats.gates == None`) counts as a plan that waited zero seconds over zero jobs.
6. **Hostile or odd values:** the archive is a user-writable directory. Clamp each `wait_secs` to `0..=MAX_SAFE_INTEGER` (`super::sanitize::MAX_SAFE_INTEGER`), add with `saturating_add`, clamp the sum to `MAX_SAFE_INTEGER` again. `runs` is a `u32`; sum in `u64` with `saturating_add`. Read the type of `wait_secs` at the base (expected `i64`; `u64::try_from(x).unwrap_or(0)`).
7. **Only `ceilings.check_commands` has an arm.** Plan 4 adds two more arms and its own counters through the same function; keep `recent` returning a small struct so an arm can read other fields.

## The text, exactly

```text
gate jobs waited 312 s for a slot over 41 jobs in the last 20 plans of project loom
gate jobs waited 0 s for a slot over 1 job in the last plan of project loom
gate jobs waited 312 s for a slot over 41 jobs in the last 20 plans of project loom (3 of them recorded no waits)
the last 20 plans of project loom recorded no waits for a slot
no finished plan of this project in the statistics archive yet
```

The third form is for plans of which some hold a stage without run classes (decision 4); the count is of plans. The fourth is for the case where every counted plan is such a plan (`unrecorded == plans`); with one plan it reads `the last plan of project loom recorded no waits for a slot`. The last form has no project name on purpose: the web fixture test builds a payload in a temporary directory whose name changes per run. It is the result when no plan of the project is in the archive (also when the archive directory is absent or holds only records the reader refuses).

## Code to write (shape; complete it)

```rust
const SCAN_LIMIT: usize = 200;
const CHECK_COMMANDS: &str = "ceilings.check_commands";
const NO_PLAN: &str = "no finished plan of this project in the statistics archive yet";

#[derive(Debug, Default, PartialEq, Eq)]
struct Waits { plans: usize, unrecorded: usize, jobs: u64, wait_secs: u64 }

pub(crate) fn figure_line(key: &str, home: &Path, project: Option<&str>) -> Option<String> {
    match key {
        CHECK_COMMANDS => {
            let project = project?;
            Some(check_commands_line(&recent(home, project), project))
        }
        _ => None,
    }
}

fn recent(home: &Path, project: &str) -> Waits {
    let scan = super::scan_archive(home, SCAN_LIMIT);
    let mut waits = Waits::default();
    let mine = scan.records.iter().filter(|r| r.project.as_deref() == Some(project));
    for record in mine.take(RECENT_PLANS) {
        waits.plans += 1;
        let gates = || record.stages.iter().filter_map(|stage| stage.gates.as_ref());
        if gates().any(|g| !g.has_run_classes()) {
            waits.unrecorded += 1;
        }
        for gates in gates().filter(|g| g.has_run_classes()) {
            waits.jobs = waits.jobs.saturating_add(u64::from(gates.runs));
            let secs = u64::try_from(gates.wait_secs).unwrap_or(0).min(MAX_SAFE_INTEGER);
            waits.wait_secs = waits.wait_secs.saturating_add(secs);
        }
    }
    waits.wait_secs = waits.wait_secs.min(MAX_SAFE_INTEGER);
    waits
}
```

`check_commands_line`: `NO_PLAN` when `plans == 0`; the fourth text when `unrecorded == plans`; else, with ` ({unrecorded} of them recorded no waits)` appended when `unrecorded > 0`, `format!("gate jobs waited {secs} s for a slot over {jobs} in {span} of project {project}")` with `jobs` = "1 job" or "N jobs" and `span` = "the last plan" or "the last N plans". `scan.records` is already newest file name first (a plan id begins with its init UTC timestamp), so the first 20 matches are the newest 20.

`project_of_workspace(work_root)`: `let root = work_root.parent()?.parent()?;` use `Path::new(".")` when `root` is empty, then `crate::planning::runtime::project_name(root).ok().filter(|name| !name.is_empty())`. This is the same rule as `plan_stats/build.rs::project_of`, which is private and owned by the `stats-export` stage: do not edit it; list in your report that it could call this function.

`figure_for(key, workspace)`: `let project = workspace.and_then(|w| project_of_workspace(w.root())); let home = super::loom_home().ok()?; figure_line(key, &home, project.as_deref())`. `loom_home()` is `user_config::loom_user_dir()`, the directory `LOOM_HOME` and the test redirect (`redirect_user_config`) move; the web statistics route resolves it the same way (`commands/status/web/statistics_api.rs`, `resolve`).

## Tests you write (`waits/tests.rs`; each name is run by the stage's acceptance)

Seed with the contract session's `seed_plan` helper; each test uses its own `tempfile::tempdir()` as home. Preconditions to honour: `scan_archive` keeps a record only when its file stem equals its `plan_id` and its `schema_version` is one the reader accepts (1 or 2 after plan 1; a seeded record carries the current one), so seed through `publish`, never by copying a file under another name.

- `a_key_without_a_figure_gives_none`: `figure_line("update.check", home, Some("p"))` is `None` though plans exist.
- `no_project_gives_none`: `figure_line("ceilings.check_commands", home, None)` is `None`.
- `no_finished_plan_of_the_project_says_so`: empty home and a home holding only another project's plan both return the third text above.
- `the_line_states_the_wait_the_jobs_and_the_plans_counted`: two plans of the project (waits 100 and 212, jobs 5 and 36) read `gate jobs waited 312 s for a slot over 41 jobs in the last 2 plans of project <name>`.
- `one_plan_and_one_job_read_in_the_singular`.
- `a_plan_without_gate_stats_counts_as_a_plan_with_zero_waits`: no gate job ran, which is a measured zero; it is not counted in `unrecorded`.
- `an_archived_record_from_before_plan_1_counts_as_unrecorded`: write one archive file as JSON text of a version 1 record, which is what archives from before plan 1 hold (`"schema_version": 1`; a `working` block with the series `main`, `subagent` and `codex` and no `agy`; a stage whose gate statistics have `runs` 4 and `"criteria_kept": 3` and none of the twelve counters; file stem equal to its `plan_id`). Plan 1's readers accept version 1; if the file is refused at your stage base, stop and report. The keys such a file must hold, and no other, are listed in common.md ("A version 1 record file, for a fixture"); after the read the record carries the current version, so assert on its shape and never on a version of 1.: `recent` gives `plans` 1, `unrecorded` 1, `jobs` 0, `wait_secs` 0. This is the one test that pushes a whole old record through `scan_archive`; the others build `GateStats` in code.
- `a_stage_without_run_classes_adds_no_jobs_and_no_wait`: one plan with two stages, one seeded with run classes (wait 40, 4 jobs) and one without (runs 9): the line reads `40 s` over `4 jobs` and ends `(1 of them recorded no waits)`.
- `a_file_the_reader_refuses_is_left_out`: a `*.json` file of garbage in the archive directory leaves the sums unchanged.
- `project_of_workspace_names_the_repository_directory`: for `<tmp>/repo/.loom/work` (create it) the result is `repo`; for `/` it is `None`.
- `figure_for_gives_none_without_a_workspace`.

The frozen contracts `figure_counts_the_newest_twenty_plans_of_the_project`, `a_planted_wait_cannot_overflow_the_sum` and `a_record_without_run_classes_is_not_a_measured_zero` run beside yours.

### Design brief (quoted verbatim in every brief of this stage)

- What is shown: one line of measured fact beside the key `ceilings.check_commands` (later also two more ceilings): how long gate jobs waited for a slot in recent plans of this project. It informs. It is no warning and no error.
- One text, three surfaces: `loom config --list`, the `loom config` screen's inspector and the web dialog print the string `plan_stats::waits::figure_line` returns, unchanged. No surface rewords, abbreviates or truncates it.
- Web: reuse the existing look of help text. Class `settings-help` (11px, `--muted-foreground`, `text-wrap: pretty`, defined in `web/src/components/settings.css`) plus the hook class `settings-figure` and the Tailwind utilities `m-0 tabular-nums`. No new CSS rule, no new color or token. The figure sits under the help text and above the note (the note keeps `text-(--tone-warning)`, reserved for problems). Same markup in the lanes table (`td.settings-key`) and in the phone card header. The text wraps. Tokens live in `web/src/index.css` (aurora-ui tokens imported at its top); reference components are `SingleRowTr` in `settings-lanes.tsx` and `SettingsCardHeader` in `settings-cards.tsx`.
- Screen: the screen's own palette in `loom/src/commands/config/tui/theme.rs`: the figure uses `theme::secondary()` like the type lines of the inspector (`meta_line`). The tall panel shows it after the kind line, behind one blank line, wrapped. The narrow strip grows by exactly the rows the wrapped figure needs, and only for a key that has one; a key without a figure keeps the four-row strip. The figure never vanishes at a narrow width.
- Rendered check: jsdom tests at the table width and at the phone width (`(max-width: 699px)`, forced the way `settings-note.contract.test.tsx` does) and ratatui `TestBackend` frames at 160x30 and at 100x24. No browser run: the confined runner has none.

## Commands (scoped to your files)

```text
cargo test --manifest-path loom/Cargo.toml --lib plan_stats::waits
rustfmt --edition 2021 loom/src/plan_stats/waits.rs loom/src/plan_stats/waits/tests.rs
```

Run no other test and no linter over the project. Keep `waits.rs` under 400 lines and each function under 50.

## Report

Files changed; production and test lines added and deleted (counts from `git diff --numstat`); the names of the tests you ran and their result; every assumption; anything the brief left open; any sentence of README.md, a skill or a template that your change makes false (file and sentinel text, for the doctrine stage). Do not run `git add`, `git commit` or any `loom stage` command.
