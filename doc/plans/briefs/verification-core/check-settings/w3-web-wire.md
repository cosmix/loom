# Worker w3-web-wire: the figure on the `/api/config` entry

Read `doc/plans/briefs/verification-core/common.md` in full first (decision D2.4 and the rules). Statements here were read at commit 3d7d3271f, a pointer only: before editing, read every file you own again at the stage base (`loom map --outline <file>`, then the range) and anchor by symbol, never by line number. The stage base also holds the skeleton stage's work (the key `ceilings.check_commands`, a stub `loom/src/plan_stats/waits.rs`); a name this brief lists as built by it that is missing at your base means stop and report what you found instead.

You add the field to the Rust wire type, fill it, keep the fixture and its pinning test true, and repair the two tests the new key breaks. Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. About 15 minutes. `crate::plan_stats::waits::figure_for` is written by worker w1-waits beside you; at your base it is the skeleton stub, so your tests pass once w1 returns.

## Files you own

- `loom/src/commands/status/web/config_api/wire.rs`
- `loom/src/commands/status/web/config_api/entries.rs`
- `loom/src/commands/status/web/config_api/tests.rs`
- `web/src/api/fixtures/config.json`

Frozen by the contract session, never edit: `loom/src/commands/status/web/config_api/figure_contract_tests.rs` (its declaration in `config_api.rs` is scaffold the contract session adds) and `docs_root_contract_tests.rs`.

## Pinned surface

```rust
// wire.rs, struct ConfigEntry, after `note`
#[serde(default, skip_serializing_if = "Option::is_none")]
pub figure: Option<String>,

// called from entries.rs (worker w1-waits)
crate::plan_stats::waits::figure_for(key: &str, workspace: Option<&Workspace>) -> Option<String>
```

## Decisions (settled)

- **D. Wire:** `ConfigEntry.figure: Option<String>` beside `note`, same serde attributes, so an entry without a figure serialises exactly as before. Doc comment: "The measured line shown beside the entry, computed by `plan_stats::waits::figure_for`: how long jobs waited for a slot in recent plans of this project. Absent for a key without one and for a tree with no workspace."
- **E. Who computes it:** `entries::entry` calls `waits::figure_for(spec.name, workspace)` with the workspace passed in (the `Option<&Workspace>` parameter, before the line that shadows it with `workspace.filter(|_| project_scoped(spec))`), once per entry per request; only a key with an arm scans the archive. The home is `user_config::loom_user_dir()`, resolved inside `figure_for` (the same call `statistics_api.rs` makes in `resolve`); the project name comes from the served tree's workspace root. `base` is not used for it. The write route re-projects through the same `entry`, so a `POST` reply carries the figure too.
- **The fixture:** the entry `ceilings.check_commands` (registered by the skeleton stage) gains `"figure": "no finished plan of this project in the statistics archive yet"`, because `the_config_fixture_matches_a_real_payload` builds its payload in a fresh workspace with an empty archive, where `figure_for` returns exactly that text (no project name, so it is the same on every run). No other entry changes. Insert the line by hand after the entry's `effective` object, then run `node_modules/.bin/oxfmt src/api/fixtures/config.json` from `web/` if the formatter check complains. The test compares parsed JSON, so field order is free. If you prefer the regeneration path, `REGEN_FIXTURE=<absolute path of web/src/api/fixtures/config.json>` with that test writes it (test comment at `the_config_fixture_matches_a_real_payload`).
- **Frozen tests:** none of the five contract files that mention config entries has a literal this change alters (searched at 3d7d3271f: `ConfigEntry {` is built only in `entries.rs`).

## Two tests the skeleton's key breaks (read both at your base; edit only what is red or stale)

`only_the_workspace_backed_keys_carry_a_project_scope` and `project_scoped_covers_the_workspace_backed_keys` in `tests.rs` hard-code the project-scoped sections as `"pressure" | "models" | "plan" | "docs"` (at 3d7d3271f lines 170 and 324). The skeleton gives `ceilings.check_commands` a project override, so `workspace::backs` is true for it: add `"ceilings"` to both `matches!`. If the skeleton already did, change nothing. Update the doc comment above the second test.

## Tests you write (`tests.rs`; helpers `scratch`, `scratch_without_workspace`, `parse`, `entry` exist; the redirect makes the loom home the scratch directory, so archived plans go to `<scratch.base>/stats/plans`)

- `the_waiting_figure_rides_on_its_key_only`: in a workspace tree with an empty archive, `entry(&payload, "ceilings.check_commands").figure` is `Some("no finished plan of this project in the statistics archive yet")` and every other entry's `figure` is `None`.
- `a_seeded_plan_reaches_the_entry`: seed one plan of the project with `crate::plan_stats::waits::contract_tests::seed_plan` (written by the contract session; read its signature at your base; the project name is `crate::planning::runtime::project_name(&scratch.base)`): the entry's figure starts with `gate jobs waited`.
- `a_tree_without_a_workspace_carries_no_figure`: `scratch_without_workspace()`: every entry's `figure` is `None`.
- A `POST` reply: after `update` of `ceilings.check_commands` at user scope (use the file's own helper for updates, see `tests/updates.rs`), the returned entry carries the figure.

### Design brief (quoted verbatim in every brief of this stage)

- What is shown: one line of measured fact beside the key `ceilings.check_commands` (later also two more ceilings): how long gate jobs waited for a slot in recent plans of this project. It informs. It is no warning and no error.
- One text, three surfaces: `loom config --list`, the `loom config` screen's inspector and the web dialog print the string `plan_stats::waits::figure_line` returns, unchanged. No surface rewords, abbreviates or truncates it.
- Web: reuse the existing look of help text. Class `settings-help` (11px, `--muted-foreground`, `text-wrap: pretty`, defined in `web/src/components/settings.css`) plus the hook class `settings-figure` and the Tailwind utilities `m-0 tabular-nums`. No new CSS rule, no new color or token. The figure sits under the help text and above the note (the note keeps `text-(--tone-warning)`, reserved for problems). Same markup in the lanes table (`td.settings-key`) and in the phone card header. The text wraps. Tokens live in `web/src/index.css` (aurora-ui tokens imported at its top); reference components are `SingleRowTr` in `settings-lanes.tsx` and `SettingsCardHeader` in `settings-cards.tsx`.
- Screen: the screen's own palette in `loom/src/commands/config/tui/theme.rs`: the figure uses `theme::secondary()` like the type lines of the inspector (`meta_line`). The tall panel shows it after the kind line, behind one blank line, wrapped. The narrow strip grows by exactly the rows the wrapped figure needs, and only for a key that has one; a key without a figure keeps the four-row strip. The figure never vanishes at a narrow width.
- Rendered check: jsdom tests at the table width and at the phone width (`(max-width: 699px)`, forced the way `settings-note.contract.test.tsx` does) and ratatui `TestBackend` frames at 160x30 and at 100x24. No browser run: the confined runner has none.

## Commands (scoped to your files)

```text
cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::config_api
rustfmt --edition 2021 loom/src/commands/status/web/config_api/wire.rs loom/src/commands/status/web/config_api/entries.rs loom/src/commands/status/web/config_api/tests.rs
```

The first command also runs the frozen `web_entry_carries_the_waiting_figure` contract and the fixture test; all must pass once w1-waits's edits are in. When they are not, finish your edits, then report the first error and the commands still to run; the orchestrator runs them. Do not run the whole suite.

## Report

Files changed; production and test lines added and deleted (counts from `git diff --numstat`); the names of the tests you ran and their result; every assumption; anything the brief left open; any sentence of README.md, a skill or a template that your change makes false (file and sentinel text, for the doctrine stage). Do not run `git add`, `git commit` or any `loom stage` command.
