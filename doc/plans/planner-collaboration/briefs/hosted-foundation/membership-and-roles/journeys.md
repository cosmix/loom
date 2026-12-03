# membership-and-roles / journeys — membership and role journeys on the harness

Read `../common.md` first, then `web/scripts/hosted/harness.mjs` and one existing journey
(`web/scripts/hosted/journey-sign-in.mjs`) from hosted-core. You add journeys only; you never edit
`harness.mjs` except to add an option, and you say so in your report if you do.

## You own

`web/scripts/hosted/journey-membership.mjs`, `web/scripts/hosted/journey-roles.mjs`,
`web/scripts/hosted/journey-non-member.mjs`, and one addition to `web/scripts/hosted/harness.mjs`:
`h.invite(feature, personId, role)` as `common.md` describes (plan 3's journeys use it).

## Journeys

All use headers identity on the harness's fixture repository (features `alpha` and `beta`, each
vision holding a sentinel sentence); `config` sets `plan.default_owner` to `ada`.

- **membership**: ada (default owner of both) invites `bo@example.com` to `alpha` as editor before
  bo has ever signed in; bo signs in and sees `alpha` on Home and not `beta`; ada changes bo to
  viewer and bo's open document page loses its Edit control within 5 seconds without a reload; ada
  removes bo and bo's open page goes to Home with "You are no longer a member of alpha." within 5
  seconds; ada tries to leave `alpha` and sees "Make another member an owner first."; the
  membership log lists each change.
- **roles**: for each of viewer, commenter, editor and owner on `alpha`, a person opens a document
  and the journey checks which controls render (Edit, settle, New chat, Members' invite field)
  against section 02's table; then, for viewer and commenter, a direct `fetch` from the page to
  `POST /api/save?path=product/alpha/index.md` returns 403 (the guard is the server, not the hidden
  control).
- **non-member**: carol (no membership) opens `/f/alpha` and `/f/does-not-exist` and sees the same
  page text; her search for the sentinel sentence returns nothing; Home and the switcher list no
  `alpha` or `beta`; her page text never contains the sentinel anywhere while she browses Home,
  file mode and search.

Each journey writes a screenshot per step under `HOSTED_OUT` and prints one `PASS`/`FAIL` line.

## Report

The outcome of `scripts/hosted-journeys.sh --only membership`, `--only roles` and
`--only non-member` after `cargo build` and `bun run build`, or why they could not run.
