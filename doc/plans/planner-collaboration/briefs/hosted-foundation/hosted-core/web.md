# hosted-core / web — signed-in header, not-signed-in screen, open planner, Share removed

Read `../common.md` first, then `web/src/plan/ui/DESIGN.md` (layout, type and colour rules) and
`doc/loom/knowledge/architecture/planner-web-shell.md` "Header and dock". Section 01 "Two modes",
"Hosting without a sign-in provider", "Identity" and "Requests without an identity" are your
contract.

## You own

- Rust wire: `loom/src/plan_server/wire/server.rs` (`ServerInfo.hosted`, `HostedView`,
  `You.person`, `PersonView`; remove `ShareLink`), `loom/src/plan_server/wire/message.rs`
  (`PlanMessage::SignedOut`), `loom/src/plan_server/wire/tests_schema.rs` (the new arms)
- `loom/src/plan_server/server_info/` (remove `GET /api/share`; add `GET /api/me` returning
  `You` (Open), `POST /api/nickname` (Open, JSON `{ "nickname": string }`, open planner only, 404
  otherwise; it validates through `hosted::identity::open::nickname_person` and stores through
  `records::people::upsert_person`); set each route's `access`)
- `web/src/plan/api/schema.ts`, `web/src/plan/api/fixtures/` (new and changed fixtures),
  `web/src/plan/api/socket.ts` (a 401 `not_signed_in` or a `signed_out` frame sets a new
  `"signed_out"` phase; no reconnect after it)
- `web/src/plan/header/share.tsx`, `share.test.tsx`, `share.contracts.test.tsx` (deleted),
  `header.tsx`, `overflow.tsx`, `header-buttons.tsx`, `name-prompt.tsx`, `banners.tsx`,
  `shell-contracts-kit.tsx`, `shell.contracts.test.tsx` and `header.test.tsx` (only the Share
  expectations), `web/src/plan/header/person-menu.tsx` (new),
  `web/src/plan/hosted/` (new: `signed-out.tsx`, `nickname-dialog.tsx`, `open-banner.tsx`,
  `use-identity-refresh.ts`, tests), and the shell mount point in `web/src/plan/shell.tsx`
- `web/dist/**` (rebuilt with `bun run build` at the end, never edited by hand)

## Behaviour

- **Share removed, both modes.** The header and the overflow menu lose Share; `GET /api/share` and
  `ShareLink` go. Solo keeps everything else (the printed URL still opens the planner). Update
  every test and frozen contract that expects Share to expect its absence instead
  (`share.contracts.test.tsx` is deleted with the component: record it in your report, since
  removing a frozen contract file raises a test-integrity event the stage disputes once).
- **Hosted header.** In hosted mode (`server.hosted != null`) the header shows the person's avatar
  (the provider picture; otherwise initials on a neutral fill, since identity colours are plan 2's)
  and display name where solo shows its self-chosen name, and no name prompt. The avatar opens the
  person menu (`person-menu.tsx`, Radix dropdown like the existing header popovers): the name and
  email, then "Sign out" (a link to `hosted.sign_out_url`) with a provider, or "Change nickname"
  without one. Solo's header is unchanged apart from Share.
- **Open planner.** `hosted.open` shows `open-banner.tsx`, a banner on every page that cannot be
  dismissed: "Open planner: anyone with this address can join under any name." (exact text), in the
  same banner stack as the read-only banner (`banners.tsx`). `hosted.needs_nickname` opens the
  nickname dialog before anything else is usable (it reuses `name-prompt.tsx`'s field rules and
  32-character limit); "Change nickname" opens the same dialog.
- **Not signed in.** The `signed_out` phase replaces the whole shell with `signed-out.tsx`: "You are
  not signed in." and a link "Open <public URL> to sign in." pointing at `window.location.origin`.
  Nothing about any feature stays on screen (unmount the routed page and dock). Any REST call
  answered 401 `not_signed_in` triggers it too.
- **Identity refresh.** `use-identity-refresh.ts` calls `GET /api/me` every 2 minutes in hosted
  mode (the server closes a person's connections 5 minutes after the provider last vouched for
  them); a 401 or a non-JSON answer (a proxy's sign-in redirect) sets `signed_out`.

## Tests

Vitest beside each component: the hosted header renders the name and menu, solo renders no person
menu and no Share, the open banner text, the signed-out screen hides the shell, the 2-minute
refresh (fake timers) sets `signed_out` on a 401. The Rust fixtures round-trip through
`assert_fixture` and `tests_schema` covers `signed_out`.

## Contracts this worker's code must pass

`share-control-gone-in-solo`, `signed-out-frame-replaces-shell` (see the plan).

## Report

Every frozen contract file and test you changed or deleted, with the reason, and the fixture names.
