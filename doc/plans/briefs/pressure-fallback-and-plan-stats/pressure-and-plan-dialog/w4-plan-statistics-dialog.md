# W4: a plan's statistics in a dialog on the statistics view

Read `common.md` in this directory first, its Design brief included. Load `loom-frontend-design`, `loom-react` and
`loom-typescript` before starting.

## Problem

On `/statistics`, selecting a plan's name in the Plans table opens an inline "Plan breakdown" panel below the table
(`web/src/components/statistics/plan-detail.tsx`, mounted by `plans-table.tsx`). Only the name is a click target,
the panel opens far below the row, and it lacks the stage-count pill, the archive file name and "Copy summary" that
the end-of-plan overview (`web/src/components/plan-overview/plan-overview-dialog.tsx`) shows. The operator wants a
click on a plan to open that plan's statistics as the end-of-plan overview shows them.

The data path exists and does not change: `client.plan(id)` reads `GET /api/statistics/plans/<id>` and returns the
full `PlanStats` record; the URL parameter `plan` holds the open plan, so Back closes it
(`web/src/routes/statistics.tsx`, `web/src/lib/statistics/params.ts`).

## Files you own

- `web/src/components/statistics/plan-dialog.tsx` (new)
- `web/src/components/statistics/plan-dialog.test.tsx` (new)
- `web/src/components/statistics/plan-detail.tsx` and `plan-detail.test.tsx` (deleted)
- `web/src/components/statistics/plans-table.tsx` and `plans-table.test.tsx`
- `web/src/components/statistics/statistics-lower.css`
- `web/src/components/plan-overview/plan-overview-dialog.tsx`
- `web/src/components/plan-overview/plan-overview-sections.tsx` (new)
- `web/src/routes/statistics.test.tsx` (only where a test names the inline breakdown)
- `web/scripts/bundle-rules.json` (only the `forbidModules` list of `plan.html`)

Never edit the frozen `web/src/components/statistics/plan-dialog.contract.test.tsx`.

## What to build

1. `PlanOverviewSections({ record })` in `plan-overview-sections.tsx`: the `po-body` region
   (`role="region"`, `aria-label="Plan statistics"`, `tabIndex={0}`) with `PlanKpis`, `TokenMix`, `PlanTimeline`,
   `ModelsTable`, then `PlanFooter`. `PlanOverviewDialog` renders it in place of its own copy; nothing else about
   the end-of-plan overview changes (it stays locked, `role="alertdialog"`, no close control), and every test under
   `web/src/components/plan-overview/` and `web/src/routes/shell-overview.test.tsx` passes unedited.
2. `PlanDialog({ id, client, onClose })` in `plan-dialog.tsx`:
   - a closable dialog built on `web/src/components/ui/dialog.tsx` (`role="dialog"`), named by the plan name once
     the record is read and by "Plan statistics" before that;
   - `DialogContent` takes `showCloseButton={false}`: it adds its own button named "Close" by default, and the
     header's "Close" button must be the only one (a frozen contract counts them). Give the content a
     `DialogDescription` or `aria-describedby={undefined}`, or Radix logs a warning in every test;
   - Escape, the "Close" button and a click outside call `onClose`;
   - focus returns through `onCloseAutoFocus` on the content: prevent the default and focus the plan's name
     button, as `web/src/components/help-dialog.tsx` does. Radix restores focus on unmount after any `focus()` you
     call earlier, and after a click on a row cell the element it would restore is the body. Radix calls it on every
     unmount, Back included. When the name button is not in the document (the plan's row is past `FIRST_ROWS` or not
     in the selection), focus the Plans heading `#st-plans-title`, which gains `tabIndex={-1}`. Delete the present
     `close` that focuses the button before clearing the URL;
   - the frame, header and words of the Design brief; the header's pill is `countsText(record)` with the
     `data-tone="dimmed"` rule the overview uses;
   - the record loading, 404 and other-error states of the deleted `plan-detail.tsx` (move `usePlanRecord` and
     `failureText` here), shown inside the dialog, with "Retry";
   - on ready, `PlanOverviewSections`.
   Read the comment at the top of `plan-overview-dialog.tsx` about Radix modal dialogs and `aria-live` regions
   before choosing `modal`; follow how the dashboard's other closable dialogs do it
   (`rg -n 'DialogContent' web/src/components web/src/routes`) and say in your report which you chose and why.
3. `plans-table.tsx`:
   - mount `<PlanDialog key={params.plan} .../>` where `PlanDetail` was;
   - a click anywhere on a body row opens that plan: the `<tr>` carries the one handler,
     `onParams({ ...params, plan: row.id })`, which sets and never toggles (today's `toggle` would close the plan
     again). The name stays a `<button>` for keyboard use, with `aria-haspopup="dialog"`, without `aria-expanded` or
     `aria-controls` and WITHOUT a click handler of its own: its click bubbles to the row, and Enter or Space on it
     makes a click, so one activation calls `onParams` once. The row shows a pointer cursor and the hover style of
     the table;
   - closing sets `plan: null`; focus returns to the row's name button through the dialog's `onCloseAutoFocus`
     (item 2), which needs the button's id or a ref;
   - the hint reads "Select a plan for its statistics.".
4. Remove the CSS of the inline panel that nothing uses any more (`.st-detail*` and the
   `.st-plan-name[aria-expanded="true"]` rule in `statistics-lower.css`, and any comment there that names
   `plan-detail`), keeping what the dialog reuses. The stage's acceptance finds no `plan-detail` and no word
   `PlanDetail` anywhere in `web/src`.
5. Tests: move the assertions of `plan-detail.test.tsx` (sections render, the 404 message, retry) to
   `plan-dialog.test.tsx` against the dialog; update `plans-table.test.tsx` for the row click and the hint (its
   assertions on `aria-expanded` become assertions that the dialog is or is not in the document); keep
   "opening a plan adds a history entry that Back closes" in `web/src/routes/statistics.test.tsx` passing. Add to
   `plan-dialog.test.tsx`, with a wrapper that keeps `params` in state: open a plan by a click on a row cell away
   from the name, press Escape, and `document.activeElement` is that plan's name button; open again, and a pointer
   down outside the dialog closes it. Name that test `focus returns to the plan after the dialog closes` (the
   stage's acceptance looks for the title) and cover in it Close, Escape, an outside pointer-down and a rerender with
   `plan` null (Back), each leaving focus on the name button, and a plan whose row is not shown (more than
   `FIRST_ROWS` rows, the plan sorted last) leaving focus on the Plans heading. `web/src/routes/statistics.tsx` needs
   no edit and is not yours.
6. Bundle rule (plan invariant 9): add `"src/components/statistics/**"` and `"src/components/plan-overview/**"` to
   the `forbidModules` of `plan.html` in `web/scripts/bundle-rules.json`, and nothing else there. The planner entry
   imports neither today; the rule keeps it so. Run `node_modules/.bin/vitest run scripts/bundle-check.test.mjs`
   from `web/` if its config includes that file; integration-verify runs `bundle-check` on a fresh build.

## Check before reporting

```bash
cd web && node_modules/.bin/tsc -b --noEmit
cd web && node_modules/.bin/oxlint --deny-warnings
cd web && node_modules/.bin/oxfmt
cd web && node_modules/.bin/vitest run src/components/statistics src/components/plan-overview src/routes
```

## Report

Files changed, tests moved (old name to new name), the modal choice and its reason, and what you could not verify
in a browser.
