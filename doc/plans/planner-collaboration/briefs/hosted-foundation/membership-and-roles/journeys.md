# membership-and-roles / journeys — membership and role journeys on the harness

Read `../common.md` first ("The hosted harness"), then `web/scripts/hosted/harness.mjs` and one
existing journey (`web/scripts/hosted/journey-sign-in.mjs`) from hosted-core. You add journeys
and one harness export only.

## You own

`web/scripts/hosted/journey-membership.mjs`, `web/scripts/hosted/journey-roles.mjs`,
`web/scripts/hosted/journey-non-member.mjs`, `web/scripts/hosted/journey-claude-absent.mjs`, and
one addition to `web/scripts/hosted/harness.mjs`:
`h.invite(feature, personId, role)` as `common.md` describes (plan 3's journeys use it). It posts
`{ feature, who: personId, role }` as JSON to `/api/members/invite` through
`h.fetchAs(<default owner>, ..)` and throws with the answer's body when the status is not 200.

## Setup shared by membership, roles and non-member

Each starts `startHosted({ identity: "headers", claude: "fake", config: { default_owner: "ada" }
})` (keys without the `plan.` prefix) on the harness's fixture repository (features `alpha` and
`beta`, each vision holding a sentinel sentence). Its first step reads `GET /api/server` as ada and
asserts `read_only` is empty; otherwise it fails naming the missing prerequisite from that entry,
since a planner without Claude renders no Edit or chat control to observe.

Every journey runs inside the orphan period: ada's memberships are created at start, and an
owner's age counts from `memberships.added_at` until the first sign-in, so no feature is possibly
orphaned and no orphan shelf appears.

## Journeys

- **membership**: ada (default owner of both) invites `bo@example.com` to `alpha` as editor
  before bo has ever signed in; bo signs in and sees `alpha` on Home and not `beta`; `h.restart()`
  restarts the planner and ada's Members list for `alpha` still lists bo as editor; ada changes bo
  to viewer and bo's open document page loses its Edit control within 5 seconds without a reload;
  ada removes bo and bo's open page goes to Home with "You are no longer a member of alpha."
  within 5 seconds; ada tries to leave `alpha` and sees "Make another member an owner first."; the
  membership log lists each change.
- **roles**: for each of viewer, commenter, editor and owner on `alpha` (set with `h.invite`), a
  person opens a document and the journey checks which controls render (Edit, settle, New chat,
  Stop absent with no turn running, Members' invite field) against section 02's table; then, for
  viewer and commenter, a direct `fetch` from the page to
  `POST /api/save?path=product/alpha/index.md` (content type `text/plain`) returns 403: the server
  refuses it whatever the page renders.
- **non-member**: carol (no membership) opens `/f/alpha` and `/f/does-not-exist` and sees the same
  page text ("No feature here, or you are not a member. Ask an owner to invite you."); her search
  for the sentinel sentence returns nothing; Home and the switcher list no `alpha` or `beta`, and
  no "Possibly orphaned" shelf; her page text never contains the sentinel anywhere while she
  browses Home, file mode and search.

- **claude-absent** (its own setup: `startHosted({ identity: "headers", claude: "none", config:
  { default_owner: "ada" } })`; its first step asserts `read_only` holds the one Claude entry):
  ada invites bo to `alpha` as editor with `h.invite`; bo opens `alpha`'s vision, sees the banner
  "Claude is not available on this planner. Contact your administrator.", no New chat control,
  and an Edit control; bo edits a sentence through the page and saves; the page shows the saved
  text after a reload and the fixture file on disk holds it (Decision 18: the editor's permission
  comes from the role, not from Claude or the solo holder).

Each journey writes a screenshot per step under `HOSTED_OUT` and prints one `PASS <name>` or
`FAIL <name> <why>` line.

## Running them

Build, run and restore `web/dist` exactly as `common.md` "The hosted harness" gives it (the web
build, then `cargo build`, then the script, then the `web/dist` restore), with
`--only membership`, `--only roles`, `--only non-member` and `--only claude-absent` (one `--only`
per name, or all four in one run).

## Report

The outcome of each of the four runs, or why they could not run, and any harness option you
added.
