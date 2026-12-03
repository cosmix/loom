# membership-and-roles / journeys — level and role journeys on the harness

Read `../common.md` first ("The hosted harness"), then `web/scripts/hosted/harness.mjs` and one
existing journey (`web/scripts/hosted/journey-sign-in.mjs`) from hosted-core. You add journeys
and one harness export only.

## You own

`web/scripts/hosted/journey-levels.mjs`, `web/scripts/hosted/journey-roles.mjs`,
`web/scripts/hosted/journey-viewer.mjs`, `web/scripts/hosted/journey-claude-absent.mjs`, and one
addition to `web/scripts/hosted/harness.mjs`: `h.grant(feature, personId, role)` as `common.md`
describes (plans 2 and 3's journeys use it). It posts `{ feature, who: personId, role }` as JSON
to `/api/roles/set` through `h.fetchAs(<first entry of config.superowners>, ..)`, throws before
any request when `config` sets no `superowners`, and throws with the answer's body when the
status is not 200.

## Setup shared by roles and viewer

Each starts `startHosted({ identity: "headers", claude: "fake", config: { superowners: "ada" } })`
(keys without the `plan.` prefix) on the harness's fixture repository (features `alpha` and
`beta`, each vision holding a sentinel sentence, with no recorded roles, so ada runs them as
superowner). Its first step reads `GET /api/server` as ada and asserts `read_only` is empty;
otherwise it fails naming the missing prerequisite from that entry, since a planner without Claude
renders no Edit or chat control to observe.

## Journeys

- **levels** (its own setup: `startHosted({ identity: "headers", claude: "fake" })`, no
  `superowners`): ada signs in first and the person menu's People dialog shows her as
  Superowner, with "Start a conversation" on Home; bo signs in, has no level and no "Start a
  conversation" card, and reads `alpha` without an Edit control; ada raises bo to Owner in the
  People dialog and bo's Home shows "Start a conversation" within 5 seconds without a reload;
  ada tries to step down and sees "Make someone else a superowner first."; ada raises bo to
  Superowner, then bo's People dialog shows no level menu on ada's row; `h.restart()` restarts
  the planner and the People dialog still lists ada and bo as Superowners; the level log lists
  each change.
- **roles**: for each of viewer (no grant), commenter, editor and owner on `alpha` (set with
  `h.grant`), a person opens a document and the journey checks which controls render (Edit,
  settle, New chat, Stop absent with no turn running, the Roles dialog's grant field) against
  section 02's table; then, for viewer and commenter, a direct `fetch` from the page to
  `POST /api/save?path=product/alpha/index.md` (content type `text/plain`) returns 403: the
  server refuses it whatever the page renders. Then ada grants `bo@example.com` editor on `alpha`
  before bo has ever signed in; bo signs in and edits `alpha`; ada lowers bo to viewer and bo's
  open document page loses its Edit control within 5 seconds without a reload, staying on the
  page; with bo and cy both made owners of `beta` by `h.grant`, bo cannot lower cy in the Roles
  dialog (no menu on cy's row, and a direct `POST /api/roles/set` from the page answers 403
  `owner_protected`); the role log lists each change.
- **viewer**: carol (no grant, no level) opens Home and sees `alpha` and `beta`, each marked
  Viewer, and no "Start a conversation" card; she opens `alpha`'s vision and reads its sentinel,
  with no Edit, New chat or settle control; her search for `beta`'s sentinel finds it; the Roles
  dialog shows the list read-only; `/f/does-not-exist` shows "No feature here."; she opens the
  standalone plan `PLAN-shelf` and sees no Edit control.
- **claude-absent** (its own setup: `startHosted({ identity: "headers", claude: "none", config:
  { superowners: "ada" } })`; its first step asserts `read_only` holds the one Claude entry):
  ada grants bo editor on `alpha` with `h.grant`; bo opens `alpha`'s vision, sees the banner
  "Claude is not available on this planner. Contact your administrator.", no New chat control,
  and an Edit control; bo edits a sentence through the page and saves; the page shows the saved
  text after a reload and the fixture file on disk holds it (Decision 18: the editor's permission
  comes from the role, not from Claude or the solo holder).

Each journey writes a screenshot per step under `HOSTED_OUT` and prints one `PASS <name>` or
`FAIL <name> <why>` line.

## Running them

Build, run and restore `web/dist` exactly as `common.md` "The hosted harness" gives it (the web
build, then `cargo build`, then the script, then the `web/dist` restore), with `--only levels`,
`--only roles`, `--only viewer` and `--only claude-absent` (one `--only` per name, or all four in
one run).

## Report

The outcome of each of the four runs, or why they could not run, and any harness option you
added.
