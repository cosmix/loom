# hosted-core / web — signed-in header, not-signed-in screen, open planner, Share removed

Read `../common.md` first, then `web/src/plan/ui/DESIGN.md` (layout, type and colour rules) and
`doc/loom/knowledge/architecture/planner-web-shell.md` "Header and dock". Section 01 "Two modes",
"Hosting without a sign-in provider", "Identity" and "Requests without an identity" are your
contract.

## You own

Rust wire and routes:

- `loom/src/plan_server/wire/server.rs` (`ServerInfo.hosted`, `HostedView`, `You.person`; remove
  `ShareLink`, `BindKind` and their tests), `loom/src/plan_server/wire/hosted.rs` (new:
  `PersonView`), `loom/src/plan_server/wire/mod.rs` (the `pub mod hosted;` line when the
  foundation step has not added it), `loom/src/plan_server/wire/message.rs`
  (`PlanMessage::SignedOut`), `loom/src/plan_server/wire/tests_schema.rs` (the `SignedOut` arms;
  the `BindKind` test goes), `loom/src/plan_server/wire/fixtures/**` (`hello.json` stays valid
  with the new fields absent; add nothing there unless a test needs it)
- `loom/src/plan_server/server_info/mod.rs` and `server_info/tests.rs` (see "Routes")

Web:

- `web/src/plan/api/schema.ts`, `schema.test.ts`, `fixtures/**` (new and changed fixtures;
  `share.json` is deleted), `socket.ts`, `client.ts`
- `web/src/plan/state/atoms.ts` and `atoms.test.ts`
- `web/src/plan/shell.tsx`, `web/src/plan/connection-dialog.tsx` and `connection-dialog.test.tsx`,
  `web/src/plan/plan-shell.contracts.test.tsx` (the Share test and fixture rows only)
- `web/src/plan/header/share.tsx`, `share.test.tsx`, `share.contracts.test.tsx` (all three
  deleted), `header.tsx`, `header.test.tsx` and `overflow.test.tsx` (only the Share
  expectations), `overflow.tsx`, `name-prompt.tsx` and `name-prompt.test.tsx`, `presence.tsx`
  (`NamePrompt` is not drawn when hosted; `initials` is exported for the person menu),
  `banners.tsx` and `banners.test.tsx`, `person-menu.tsx` (new) and `person-menu.test.tsx`
- `web/src/plan/hosted/` (new: `signed-out.tsx`, `nickname-dialog.tsx`, `use-identity-refresh.ts`,
  tests). The frozen `hosted-core.contracts.test.tsx` and `hosted-core-contracts-kit.tsx` in that
  folder belong to the contract phase: do not edit them
- `web/src/plan/editor/drafts.ts` and `drafts.test.ts`
- `web/src/plan/summaries/state.ts` and `state.test.tsx`; `web/src/plan/settings/settings-sections.tsx`
  and `settings-summaries.test.tsx`; `web/src/plan/settings/preferences.ts`, `preferences.test.ts`
  and `settings-reading.test.tsx` (the Summaries switch, Decision 26)

Do not run `bun run build` and do not touch `web/dist/**`: the orchestrator builds the bundle once
after the wave.

## Wire (Rust and zod)

- `ServerInfo` gains `summaries_auto: bool` in both modes, filled in `server_info/mod.rs` from
  `Rebuilds::auto_enabled()` (the access worker adds it; `true` when no summaries service is
  installed), and `hosted: Option<HostedView>`; `HostedView { open: bool, sign_out_url:
  Option<String>, may_create: bool, needs_nickname: bool }` (in `wire/server.rs`). `You` gains
  `person: Option<PersonView>`.
- `PersonView { id: String, display_name: String, email: Option<String>, avatar: Option<String> }`
  in `wire/hosted.rs` is the one person shape for every plan (`id` is the `PersonId` text).
- Every new field uses `#[serde(default, skip_serializing_if = "Option::is_none")]` in Rust and
  `.nullish()` in zod, so the solo fixtures round-trip unchanged and the roughly 20 web files that
  build `ServerInfo` literals need no edit. Keep `deny_unknown_fields` and `z.strictObject`.
- `PlanMessage::SignedOut` is a unit variant (`{"type":"signed_out"}`): add the arm in
  `tests_schema.rs` (the exhaustive match and `all_plan_messages`), the unit-variant tag test in
  `message.rs`, `"signed_out"` in `PLAN_MESSAGE_TYPES` and the discriminated union in `schema.ts`.
- Remove `ShareLink`, `BindKind` / `BIND_KINDS` / `bindKindSchema` and `shareLinkSchema` and their
  tests. Add fixtures `server-info-hosted.json` (with `hosted` and `you.person`),
  `you-hosted.json` (the nickname answer) and `signed-out.json`; each has a round-trip test on the
  Rust side (`assert_fixture`, included from `web/src/plan/api/fixtures/`) and a parse test in
  `schema.test.ts` (including a rejected unknown field).

## Routes (`server_info/mod.rs`)

- `GET /api/server`: the handler calls the pinned
  `ctx.server_info(req.browser, req.public_id, req.person.as_deref(), req.sign_out_url.as_deref())`.
- `GET /api/share` and its handler go. `GET /api/me` (`RouteAccess::Open`) returns the `You` of
  the same call, so the browser can ask "who am I" without a socket.
- `POST /api/nickname` (`Open`, JSON `{ "nickname": string }`): open planner only, 404
  otherwise. It validates through `hosted::identity::open::nickname_person(id, nickname) ->
  Result<Person, &'static str>`, stores the returned person through
  `records::people::upsert_person`, and answers 200 with the new `You`
  (`server_info(.., Some(&person), ..).you`) or 400 `{"error":"bad_nickname","message":<reason>}`
  (`ApiResponse::error(400, "bad_nickname", reason)`).
- Set each route's `access` field (`RouteSpec.access`); all three are `Open`.
- `server_info/tests.rs`: delete the share-link test; add tests for `/api/me`, for
  `/api/nickname` (200, 400, and 404 outside the open planner) and for a hosted `/api/server`.

## Behaviour

- **Share removed, both modes.** The header and the overflow menu lose Share. Solo keeps
  everything else (the printed URL still opens the planner). The removed or edited test files and
  their reasons (all: section 01 "Two modes" removes the Share control and `GET /api/share`):
  `share.test.tsx` and `share.contracts.test.tsx` are deleted with the component;
  `header.test.tsx` loses its `vi.mock` of `@/plan/header/share`; `overflow.test.tsx` expects no
  Share button; `plan-shell.contracts.test.tsx` loses the "share popover fetches the link on every
  open" test, its `Share` import and `shareFixture`, and the `share` row of its fixture table;
  `schema.test.ts` loses its share row; `server_info/tests.rs` loses the share test. The gate
  worker retargets the two share tests in `plan_server/tests/mod.rs` onto `/api/server`. Removing
  these assertions raises test-integrity events; the orchestrator files them in ONE dispute. An
  event on any other file is a defect: revert it.
- **Banners.** The plain-HTTP banner in `banners.tsx` renders only when `server.remote` is true
  and `server.hosted` is null (the hosted listen address is a wildcard, so `remote` can be true,
  and section 01 forbids a plain-HTTP warning there). In hosted mode the read-only banner draws
  each problem's `message` and no "loom plan is read-only." lead (the server's entry is "Claude is
  not available on this planner. Contact your administrator." with an empty `fix`).
- **Hosted header.** In hosted mode (`server.hosted != null`) the header shows the person's avatar
  and display name where solo shows its self-chosen name, and no name prompt. The avatar is an
  `<img src={person.avatar} referrerpolicy="no-referrer" alt="">` when `person.avatar` is set,
  falling back to the initials (`initials` from `header/presence.tsx`, on a neutral fill, since
  identity colours are plan 2's) when it is absent or fails to load. The server keeps only
  `https://` avatar URLs and the hosted CSP allows `https:` images.
- **Person menu.** `header/person-menu.tsx` is built on `header/popover.tsx` (Radix Popover, as
  the other header popovers; no dropdown component exists in `web/src` and a dropdown opens on
  pointer down, which the click-based tests cannot trigger). Trigger `aria-label="Account menu"`,
  content `aria-label="Account"`: the name and email, then "Sign out" (a link to
  `hosted.sign_out_url`) with a provider, or "Change nickname" (opens the nickname dialog) in the
  open planner. It mounts in the wide header where Share was and also in the narrow overflow row
  (`overflow.tsx`, `plan-overflow-row`). Solo's header shows no person menu. Stage
  membership-and-roles adds a "People" item to it, and the Roles control in the feature header,
  so keep the menu's items in one list that a later edit extends.
- **Open planner.** `hosted.open` shows, in the banner stack of `banners.tsx`, a banner that
  cannot be dismissed: "Open planner: anyone with this address can join under any name." (exact
  text). `hosted.needs_nickname` opens `hosted/nickname-dialog.tsx` before anything else is usable
  (no close control); it reuses `name-prompt.tsx`'s field rules (trim, 32-character limit).
  "Change nickname" opens the same dialog. The dialog sends `POST /api/nickname` through
  `apiPost`; a 200 body (parsed with `youSchema`) goes to `youAtom` and sets
  `hosted.needs_nickname` to false in `serverInfoAtom`; a `bad_nickname` answer shows its
  `message` in the dialog.
- **Presence name.** The server ignores `set_name` in hosted mode and uses the person's display
  name. `NamePrompt` returns null and `useResendStoredName` sends nothing when `server.hosted` is
  set, and neither reads or writes the stored `loom-plan-name` then. `presence.tsx` does not draw
  `NamePrompt` in hosted mode.
- **Not signed in.** The `signed_out` state replaces the whole shell: `shell.tsx` checks
  `signedOutAtom` before `unauthorizedAtom` and renders only `hosted/signed-out.tsx`: "You are not
  signed in." and a link "Open <public URL> to sign in." pointing at `window.location.origin`. No
  header, tabs, feature name, More or Settings control stays mounted (the routed page, dock and
  header are unmounted). `connection-dialog.tsx` also stays closed while `signedOutAtom` is set.
- **Two 401 paths, one rule.** A 401 whose body error is `not_signed_in` sets `signedOutAtom`;
  any other 401 keeps solo's `unauthorizedAtom` and its screen unchanged. Apply it in both places
  that see a 401: `api/client.ts::request` (read the body, then choose the atom) and
  `api/socket.ts::probe` (branch on `result.error === "not_signed_in"`). A `signed_out` frame, or
  that 401, sets a new `"signed_out"` connection phase (added to `ConnectionPhase` in
  `state/atoms.ts` and to the socket's own `Phase`), stops the reconnect timer and closes the
  socket, as the `unauthorized` path does. No reconnect happens after it.
- **Identity refresh.** `hosted/use-identity-refresh.ts` runs every 2 minutes, only when
  `server.hosted` is set and `hosted.open` is false (the server closes a person's connections 5
  minutes after the provider last vouched for them; the open planner has no such lease). It calls
  `fetch("/api/me", { redirect: "manual" })` directly and sets `signedOutAtom` only for status 401
  or a response of type `opaqueredirect` (a proxy's sign-in redirect). A thrown fetch, a 5xx
  answer or a non-JSON body is ignored until the next tick, so a restarting planner behind a proxy
  does not sign the person out. Mount it in `shell.tsx`.
- **Author controls.** In `state/atoms.ts`, `canAuthorAtom` has a hosted branch (a small separate
  function, so stage membership-and-roles can fold the role into it): when `server.hosted` is set
  it ignores `read_only` (hosted read-only means Claude is unavailable, and saves continue) and is
  false only while the planner is stopping; `authorBlockReasonAtom` then reads "The planner is
  restarting" while stopping. Solo's rules stay as they are. Controls that address Claude keep the
  read-only checks they already carry; the server refuses the rest with the banner text.
- **Automatic summary rebuilds (Decision 26).** The switch is `plan.summaries_auto` in loom's
  configuration in both modes; the browser preference goes, with no migration. Delete
  `settings/preferences.ts::autoRebuildAtom` and `summaries/state.ts::useAutoRebuildSync` (and its
  call in `shell.tsx`) with their tests. In `settings/settings-sections.tsx` the Summaries pane's
  "Rebuild summaries automatically" row is checked from `server.summaries_auto`. When hosted it is
  disabled and labelled "Set by your operator". In solo it is enabled where `canAuthorAtom` is
  true; a click posts `{ enabled }` to `/api/summaries/auto` and the row shows the posted value once
  the answer is 200 (keep it in a local atom seeded from `server.summaries_auto` on every hello);
  on an error the row keeps its old value and shows the error. Tests: no request to
  `/api/summaries/auto` when hosted, the disabled row's state and label, the solo row ignoring a
  stale `auto-rebuild-summaries` localStorage value, posting `{ enabled }` and following the
  answer.
- **Drafts.** In hosted mode the project component of the key in `editor/drafts.ts` is
  `<person id>:<project_key>` (person id from `youAtom`'s `person.id`), so the next person on a
  shared browser is not offered a previous person's unsaved text. Solo keys are unchanged. Add
  `drafts.test.ts` cases for both.

## Tests

Vitest beside each component: the hosted header renders the name, avatar `<img>` (with
`referrerpolicy="no-referrer"`) and menu; solo renders no person menu and no Share; the same at
narrow width (open "More" first); the open banner text; the plain-HTTP banner absent for a hosted
`ServerInfo` with `remote: true`; the signed-out screen hides the shell; a 401 `not_signed_in`
sets `signedOutAtom` while another 401 sets `unauthorizedAtom`; the 2-minute refresh with fake
timers signs out on a 401 and an `opaqueredirect` and leaves the shell mounted on a 502 HTML
answer and on a thrown fetch; `canAuthorAtom` is true for a hosted `ServerInfo` with non-empty
`read_only` and false while stopping; the nickname dialog's 200 and 400 paths; `useResendStoredName`
sends nothing when hosted. The Rust fixtures round-trip through `assert_fixture` and
`tests_schema` covers `signed_out`.

## Contracts this worker's code must pass

`share-control-gone-in-solo` (opens "More" before asserting at narrow width) and
`signed-out-frame-replaces-shell` (the rendered container text holds no feature name and no More
or Settings button), `hosted-read-only-keeps-authoring` (`canAuthorAtom`) and
`hosted-hides-plain-http-banner` and `summaries-switch-read-only-when-hosted`, all in
`hosted-core.contracts.test.tsx` (see the plan).

## Report

Every frozen contract file and test you changed or deleted, with the reason, and the fixture names.
