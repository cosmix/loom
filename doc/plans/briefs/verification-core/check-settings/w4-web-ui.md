# Worker w4-web-ui: the figure in the settings dialog

Read `doc/plans/briefs/verification-core/common.md` in full first (decision D2.4 and the rules). Statements here were read at commit 3d7d3271f, a pointer only: before editing, read every file you own again at the stage base (`loom map --outline <file>`, then the range) and anchor by symbol, never by line number. The stage base also holds the skeleton stage's work (the key `ceilings.check_commands`, a stub `loom/src/plan_stats/waits.rs`); a name this brief lists as built by it that is missing at your base means stop and report what you found instead.

You keep the field through the zod schema and render it in the lanes table and the phone cards, and you title the new section. Lane: agy neon (gemini-4-neon), effort high; common.md rule 14 binds you. About 20 minutes. UI WORK: follow the design brief in your prompt file; match the existing lanes table and phone cards (same components, classes, spacing and type scale) and add no new colour, font or decoration.

## Files you own

- `web/src/api/config.ts`
- `web/src/components/settings-lanes.tsx`
- `web/src/components/settings-cards.tsx`
- `web/src/components/settings-model.ts`
- `web/src/components/settings-model.test.ts`
- `web/src/components/settings-figure.test.tsx` (new)

Frozen by the contract session, never edit: `web/src/components/settings-figure.contract.test.tsx`, and the earlier `settings-note.contract.test.tsx`.

## Decisions (settled)

- **The schema strips unknown keys** (`settings-note.contract.test.tsx:11` says so). Add `figure: z.string().optional(),` to `configEntrySchema` in `config.ts`, after `note`. `ConfigEntry` is inferred, so the type follows.
- **Where it renders:** under the help text and above the note, in both places the note renders:
  - `SingleRowTr` in `settings-lanes.tsx`, inside `td.settings-key`, after the `settings-help` span and before the note.
  - `SettingsCardHeader` in `settings-cards.tsx`: add a prop `figure: string | undefined` (`row.kind === "pair" ? undefined : row.entry.figure`, as `note` is passed from `SettingsCard`) and render it in the same `<div>`, before the note.
  - Markup, identical in both: `{entry.figure && <p className="settings-figure settings-help m-0 tabular-nums">{entry.figure}</p>}`. No CSS file changes: `.settings-help` is `display: block`, 11px, `--muted-foreground`. A pair row has no figure.
- **Section title and caption** in `settings-model.ts`: `SECTION_TITLES.ceilings = "run ceilings"`, `SECTION_CAPTIONS.ceilings = "limits on what runs at once, and how long jobs waited for a slot"` (the section later holds two more ceilings; the caption fits all three). Section order follows the fixture's `KEYS` order; the skeleton stage places `ceilings` after `docs`.
- **Row-count pins:** the section is new, so `pressure` 6, `models` 11, `plan` 8 rows (`settings-model.test.ts`, `settings-plan-section.test.ts`) stay. The one pin that moves is the section list of the test "groups the fixture into six sections in registry order" at the top of `settings-model.test.ts`: it becomes seven with `"ceilings"` last. The skeleton stage regenerates the fixture and may already have edited it; read it at your base and edit only if it still lists six. Rename that test's title to match.

## Tests you write

`settings-model.test.ts` (add): the `ceilings` section has title `run ceilings` and the caption above, one single row (`ceilings.check_commands`), `projectAllowed` true.

`settings-figure.test.tsx` (new; copy the harness of `settings-note.contract.test.tsx`: `entry`, `fakeClient`, `renderAt`, `snapshot` from `@/test/settings-kit`, the `matchMedia` override for the phone width, `configResponseSchema.parse` on the snapshot):

- `renders the figure under the help in the lanes table`: an entry `ceilings.check_commands` (kind number, scopes user and project, default 4) with `figure`; `.settings-figure` text equals it and sits inside `td.settings-key` after the `.settings-help` node.
- `renders the figure in the phone cards`: same entry at `(max-width: 699px)`; `.settings-figure` is inside `.settings-card-h`.
- `renders figure and note in that order when both exist`.
- `renders no figure element for an entry without one`.

### Design brief (quoted verbatim in every brief of this stage)

- What is shown: one line of measured fact beside the key `ceilings.check_commands` (later also two more ceilings): how long gate jobs waited for a slot in recent plans of this project. It informs. It is no warning and no error.
- One text, three surfaces: `loom config --list`, the `loom config` screen's inspector and the web dialog print the string `plan_stats::waits::figure_line` returns, unchanged. No surface rewords, abbreviates or truncates it.
- Web: reuse the existing look of help text. Class `settings-help` (11px, `--muted-foreground`, `text-wrap: pretty`, defined in `web/src/components/settings.css`) plus the hook class `settings-figure` and the Tailwind utilities `m-0 tabular-nums`. No new CSS rule, no new color or token. The figure sits under the help text and above the note (the note keeps `text-(--tone-warning)`, reserved for problems). Same markup in the lanes table (`td.settings-key`) and in the phone card header. The text wraps. Tokens live in `web/src/index.css` (aurora-ui tokens imported at its top); reference components are `SingleRowTr` in `settings-lanes.tsx` and `SettingsCardHeader` in `settings-cards.tsx`.
- Screen: the screen's own palette in `loom/src/commands/config/tui/theme.rs`: the figure uses `theme::secondary()` like the type lines of the inspector (`meta_line`). The tall panel shows it after the kind line, behind one blank line, wrapped. The narrow strip grows by exactly the rows the wrapped figure needs, and only for a key that has one; a key without a figure keeps the four-row strip. The figure never vanishes at a narrow width.
- Rendered check: jsdom tests at the table width and at the phone width (`(max-width: 699px)`, forced the way `settings-note.contract.test.tsx` does) and ratatui `TestBackend` frames at 160x30 and at 100x24. No browser run: the confined runner has none.

## Commands (scoped to your files; run from the repository root)

```text
bun run --cwd web test src/components/settings-figure.test.tsx src/components/settings-figure.contract.test.tsx src/components/settings-model.test.ts src/components/settings-note.contract.test.tsx src/components/settings-dialog.test.tsx src/components/settings-cards.test.tsx
bun run --cwd web typecheck
bun run --cwd web lint
bun run --cwd web format:check
```

`web/node_modules` is provisioned before your session (a frozen-lockfile `bun install`); run no install. The contract `dialog-renders-the-figure` passes once your edits are in. Do not run the whole web suite.

## Report

Files changed; production and test lines added and deleted (counts from `git diff --numstat`); the names of the tests you ran and their result; every assumption; anything the brief left open; any sentence of README.md, a skill or a template that your change makes false (file and sentinel text, for the doctrine stage). Do not run `git add`, `git commit` or any `loom stage` command.
