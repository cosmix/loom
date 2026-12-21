# Worker w2-config-screens: `loom config --list` and the settings screen

Read `doc/plans/briefs/verification-core/common.md` in full first (decision D2.4 and the rules). Statements here were read at commit 3d7d3271f, a pointer only: before editing, read every file you own again at the stage base (`loom map --outline <file>`, then the range) and anchor by symbol, never by line number. The stage base also holds the skeleton stage's work (the key `ceilings.check_commands`, a stub `loom/src/plan_stats/waits.rs`); a name this brief lists as built by it that is missing at your base means stop and report what you found instead.

You wire the figure into the two terminal surfaces. Lane: codex sol (gpt-6.2-sol), effort high; common.md rule 14 binds you. About 25 minutes. The function you call, `crate::plan_stats::waits::figure_for(key, workspace)`, is written by worker w1-waits beside you; at your base it is the skeleton stub, so your tests pass once w1 returns. Compile against the signature below.

## Files you own

- `loom/src/commands/config/mod.rs`
- `loom/src/commands/config/tests.rs`
- `loom/src/commands/config/tui/state/mod.rs`
- `loom/src/commands/config/tui/state/row.rs`
- `loom/src/commands/config/tui/render/inspector.rs`
- `loom/src/commands/config/tui/render/mod.rs`
- `loom/src/commands/config/tui/tests/rendering.rs`

Frozen by the contract session, never edit: `loom/src/commands/config/figure_contract_tests.rs` and `loom/src/commands/config/tui/figure_contract_tests.rs`. Their declarations (`#[cfg(test)] mod figure_contract_tests;` in `config/mod.rs` and in `config/tui/mod.rs`) are scaffold the contract session adds; keep them when you edit `config/mod.rs`.

## Pinned surface you call

```rust
// loom/src/plan_stats/waits.rs (worker w1-waits)
pub(crate) fn figure_for(key: &str, workspace: Option<&Workspace>) -> Option<String>;
```

It returns the same text on every surface, or `None` when the key has no figure, the tree has no workspace, or the loom home cannot be resolved. You never compute, cut or reword the text.

## Decisions (settled)

- **B. `loom config --list`:** the figure is a trailing column. Only a row that has a figure gets it: that row's origin is padded to the widest origin and followed by two spaces and the figure; every other row prints exactly as before (no trailing padding), so `line.ends_with("default")` style checks and the split-on-whitespace readers of the routing contracts keep working. `loom config -k <key>` stays the bare value; `--print` is unchanged.
- **C. The settings screen:** the figure is computed once, when `ConfigState::load_from` builds the rows (screen start), never per frame. A row stores it; the inspector prints it. The tall panel adds, after the kind and variants lines, one blank line and the figure in `theme::secondary()`, wrapped. The narrow strip gains rows for the wrapped figure and only for a key that has one.
- The project is the one the screen's workspace belongs to (`Workspace::open(base)`, `base` = current directory in `ConfigState::load`); `loom config --list` uses the workspace of the git top level (`workspace_for_report`). A tree with no `.loom/work` has no workspace and shows no figure.

## Edits

### `config/mod.rs`

In `list()` (symbol anchor): each row tuple gains `figure: Option<String>` = `crate::plan_stats::waits::figure_for(spec.name, workspace.as_ref())`. Move the printing into `fn render_list(rows: &[(&str, String, &str, Option<String>)]) -> String` (a pure function, so a unit test drives it):

```rust
let origin_width = rows.iter().map(|(_, _, origin, _)| origin.len()).max().unwrap_or(0);
for (key, value, origin, figure) in rows {
    match figure {
        Some(figure) => out.push_str(&format!(
            "{key:key_width$}  {value:value_width$}  {origin:origin_width$}  {figure}\n"
        )),
        None => out.push_str(&format!("{key:key_width$}  {value:value_width$}  {origin}\n")),
    }
}
```

`print_key`, `print_key_with_workspace`, `print_resolved` stay as they are. Update the doc comment of `list`: "every key, its resolved value and origin, column-aligned, and a waiting figure after the origin of a key that has one".

### `config/tui/state/row.rs`

Add a field `figure: Option<String>` to `ConfigRow` (initialised `None` in `new`; `reload` leaves it alone), `pub(crate) fn with_figure(mut self, figure: Option<String>) -> Self` and `pub(crate) fn figure(&self) -> Option<&str>` (`self.figure.as_deref()`). `ConfigRow::new` keeps its signature (`render/table.rs` tests call it).

### `config/tui/state/mod.rs`

In `load_from`, where rows are built from `KEYS`: `ConfigRow::new(spec, config, workspace.as_ref()).map(|row| row.with_figure(crate::plan_stats::waits::figure_for(spec.name, workspace.as_ref())))`.

### `config/tui/render/inspector.rs`

- `summary_lines`: after the variants block, `if let Some(figure) = row.figure() { lines.push(Line::default()); lines.push(Line::from(Span::styled(figure.to_owned(), theme::secondary()))); }`. The panel's summary paragraph already wraps (`Wrap { trim: true }`).
- `render_strip`: when the row has a figure, render it as a third paragraph line (a `Paragraph` with `Wrap { trim: true }`) under the two existing lines; the existing two lines keep their positions.
- Add `pub(super) fn strip_height(row: &ConfigRow, width: u16) -> u16`: `INSPECTOR_HEIGHT` (4) for a row without a figure; with one, 4 plus the number of lines the figure takes when word-wrapped to `width - 4` (two borders, two padding columns, see `key_block`). Write `fn wrapped_rows(text: &str, width: usize) -> u16` as a greedy word wrap using `text_width` from `commands::status::ui::tui::ledger::text` (already imported there); a word longer than the width takes its own rows (`div_ceil`). Keep every function under 50 lines and the file under 400 (it is 281 at 3d7d3271f).

### `config/tui/render/mod.rs`

`render_body`: replace `Constraint::Length(INSPECTOR_HEIGHT)` by `Constraint::Length(inspector::strip_height(state.selected_row(), area.width))`; make `INSPECTOR_HEIGHT` `pub(super)` (or move the constant into `inspector.rs`) so `inspector.rs` reads it once. Update its doc comment.

## Tests you write

`config/tests.rs` (use the file's own `redirect()` helper):

- `list_pads_the_origin_only_on_a_figure_row`: `render_list` over two rows, one with a figure: the figure row ends with the figure text and its origin is padded to the widest origin; the other row ends with its origin and carries no trailing space.
- `print_key_stays_the_bare_value_for_a_figure_key`: `print_key_with_workspace("ceilings.check_commands", || Ok(None))` equals `"4\n"` (the skeleton's default).

`config/tui/tests/rendering.rs` (helpers `scratch`, `state`, `focus_by_name`, `screen`, `screen_sized`, `contains` exist; `scratch()` has a workspace, its `base` is also the loom home because `redirect_user_config(base/user-config.toml)`; seed archived plans there with `crate::plan_stats::waits::contract_tests::seed_plan`, written by the contract session; read its signature at your base, and name the project with `crate::planning::runtime::project_name(&scratch.base)`):

- `the_panel_shows_a_keys_waiting_figure`: seed two plans, load, focus `ceilings.check_commands`, draw 160x30: a row contains `waited 312 s` (the panel wraps the line at about 34 columns, so assert fragments, not the whole line); focus `update.check`: no row contains `waited`.
- `the_strip_grows_for_a_figure_and_shows_it_whole`: same state at 100x24 (strip form, 96 inner columns): one row contains the whole line; for `update.check` no row contains `waited` and the strip is four rows tall.
- `a_key_without_a_figure_keeps_the_four_row_strip`: `strip_height` of a row without a figure is 4 (unit test on the function through a loaded state).
- With no archive at all, focusing `ceilings.check_commands` shows `no finished plan of this project`.

### Design brief (quoted verbatim in every brief of this stage)

- What is shown: one line of measured fact beside the key `ceilings.check_commands` (later also two more ceilings): how long gate jobs waited for a slot in recent plans of this project. It informs. It is no warning and no error.
- One text, three surfaces: `loom config --list`, the `loom config` screen's inspector and the web dialog print the string `plan_stats::waits::figure_line` returns, unchanged. No surface rewords, abbreviates or truncates it.
- Web: reuse the existing look of help text. Class `settings-help` (11px, `--muted-foreground`, `text-wrap: pretty`, defined in `web/src/components/settings.css`) plus the hook class `settings-figure` and the Tailwind utilities `m-0 tabular-nums`. No new CSS rule, no new color or token. The figure sits under the help text and above the note (the note keeps `text-(--tone-warning)`, reserved for problems). Same markup in the lanes table (`td.settings-key`) and in the phone card header. The text wraps. Tokens live in `web/src/index.css` (aurora-ui tokens imported at its top); reference components are `SingleRowTr` in `settings-lanes.tsx` and `SettingsCardHeader` in `settings-cards.tsx`.
- Screen: the screen's own palette in `loom/src/commands/config/tui/theme.rs`: the figure uses `theme::secondary()` like the type lines of the inspector (`meta_line`). The tall panel shows it after the kind line, behind one blank line, wrapped. The narrow strip grows by exactly the rows the wrapped figure needs, and only for a key that has one; a key without a figure keeps the four-row strip. The figure never vanishes at a narrow width.
- Rendered check: jsdom tests at the table width and at the phone width (`(max-width: 699px)`, forced the way `settings-note.contract.test.tsx` does) and ratatui `TestBackend` frames at 160x30 and at 100x24. No browser run: the confined runner has none.

## Commands (scoped to your files)

```text
cargo test --manifest-path loom/Cargo.toml --lib commands::config::
rustfmt --edition 2021 loom/src/commands/config/mod.rs loom/src/commands/config/tests.rs loom/src/commands/config/tui/state/mod.rs loom/src/commands/config/tui/state/row.rs loom/src/commands/config/tui/render/inspector.rs loom/src/commands/config/tui/render/mod.rs loom/src/commands/config/tui/tests/rendering.rs
```

The first command also runs the frozen `list_shows_the_waiting_figure` and `inspector_shows_the_waiting_figure` contracts and every existing config test: all must pass once w1-waits's edits are in. When they are not, finish your edits, then report the first error and the commands still to run; the orchestrator runs them. Do not run the whole suite.

## Report

Files changed; production and test lines added and deleted (counts from `git diff --numstat`); the names of the tests you ran and their result; every assumption; anything the brief left open; any sentence of README.md, a skill or a template that your change makes false (file and sentinel text, for the doctrine stage). Do not run `git add`, `git commit` or any `loom stage` command.
