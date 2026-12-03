# membership-and-roles / members-ui — Roles control, People dialog, Home and role-aware controls

Read `../common.md` first, then `web/src/plan/ui/DESIGN.md` and
`doc/loom/knowledge/architecture/planner-web-shell.md` ("Header and dock", "Home and kickoff").
Section 02 "Superowners and owners" through "What every person sees" is your contract. The
membership worker writes the routes, the Rust wire and the schemas in
`web/src/plan/api/schema.ts` in parallel; code against this pinned surface and import the types
from there once they exist (the orchestrator tells you if a name changed):

- `GET /api/roles?feature=` -> `{ owners: [{ person: PersonView }], grants: [{ person, role }],
  groups: [{ group, role }], pending: [{ invitee, role }], log: [{ actor: PersonView | null,
  subject_kind: "person" | "group", subject: string, subject_person: PersonView | null, kind:
  "granted" | "role_changed", role, at }], may_manage: boolean, groups_known: boolean }`
  (`rolesViewSchema`; `roleSchema` for a role). A subject without a sign-in yet shows its id as
  the display name. The route carries no presence; the dialog draws it from `presentPeopleAtom`
  (below).
- `GET /api/people?q=` -> `{ people: [PersonView] }`
- `POST /api/roles/set { feature, who, role }` or `{ feature, group, role }`, role `viewer`
  (removes the grant or withdraws a pending one), `commenter`, `editor` or `owner` (people only);
  errors carry `{ error, message }` (`owner_protected`, `bad_role`, `forbidden_role`,
  `not_found`)
- `GET /api/levels` -> `{ people: [{ person, level: "superowner" | "owner" | null, configured }],
  log: [{ actor, subject_person, subject, level, at }], may_manage }` (`levelsViewSchema`);
  `POST /api/levels/set { person, level: "superowner" | "owner" | "none" }`; errors
  `forbidden_level`, `unknown_person`, `superowner_protected`, `configured_superowner`,
  `last_superowner`
- `GET /api/features` (`featuresViewSchema`): in hosted mode each feature carries `role` (the
  person's effective role); absent in solo
- socket frames `membership_changed { feature, role }` (only ever about the viewer's own grant),
  `members_changed { feature }` (a grant on that feature changed, a group's included) and
  `level_changed { level }` (the viewer's own level changed)
- `server.hosted.may_create` and `server.hosted.level`

## You own

- `web/src/plan/members/` (new): `roles-button.tsx` (exports `RolesButton`),
  `roles-dialog.tsx`, `grant-field.tsx`, `role-row.tsx`, `role-log.tsx`, `people-dialog.tsx`,
  `level-row.tsx`, `role-atoms.ts`, `use-membership-events.ts`, `presence.ts`, tests and CSS
- `web/src/plan/state/atoms.ts` and `state/atoms.test.ts` (the role fold, below). Stage
  hosted-operation does not edit this file; hosted-core already made `canAuthorAtom` ignore
  `read_only` in hosted mode.
- `web/src/plan/header/header.tsx` and `header/overflow.tsx` (the Roles control in the place
  section 02 gives it, the Share control's, on feature routes in hosted mode with a provider;
  `useMembershipEvents()` mounted in `PlanHeader`), `web/src/plan/header/person-menu.tsx` (a
  "People" item that opens the People dialog, with a provider only)
- `web/src/plan/home/`: `home.tsx`, `feature-card.tsx`, their tests
- `web/src/plan/feature/feature-layout.tsx` (`UnknownFeature`, and the role feature, below)
- the role-gated controls, each hidden inside its own component: `trace/**` (`settle-control.tsx`,
  `settle-all.tsx`, `findings-controls.tsx`), `files/doc-heading-view.tsx`,
  `offers/offer-button.tsx`, `chat/start-chat.tsx`, `attachments/add-to-chat.tsx`,
  `chat/stop-control.tsx`, `chat/suggestion-cards.tsx`, `review/send-to-author.tsx`

Never edit `run/**`, `chat/pressure/**`, `settings/**`, `header/banners.tsx`,
`feature/run-panel.tsx`, `feature/run-scope.ts`, `feature/checklist-offers.ts` or
`feature/use-feature.ts`: stage hosted-operation owns them in parallel. Never edit
`concept/page-heading.tsx` or `router.tsx`. Never commit `web/dist`; build and restore it as
`common.md` "The hosted harness" says.

## Roles in the web app (`members/role-atoms.ts`, `state/atoms.ts`)

- `featureRolesAtom`: the per-feature `role` from the last `/api/features` answer.
  `useMembershipEvents` fetches it after the first `hello` and after each `checklist`,
  `membership_changed`, `members_changed` and `level_changed` frame (subscribe through the
  socket's `subscribe(type, handler)`); on `level_changed` it also refetches `/api/server` so
  `hosted.level` and `hosted.may_create` follow.
- `roleFeatureAtom`: the feature of the current feature route. `FeatureLayout` sets it on mount
  (next to its `activeFeatureAtom` write) and clears it on unmount, so Home and standalone plan
  pages never read a feature's role.
- `roleAtom`: `"owner"` when `serverInfoAtom` is null or has no `hosted` (solo, and the frozen
  tests that leave the server unset) and on an open planner; in hosted mode with a provider, the
  role of `roleFeatureAtom` from `featureRolesAtom`, `null` while unknown (closed); when no
  feature route is open, `"editor"` when `hosted.level` is set (superowners and owners edit
  standalone plans) and `"viewer"` otherwise.
- `canAuthorAtom` (in `state/atoms.ts`) also requires, in hosted mode, `roleAtom` to be `editor`
  or `owner`; `authorBlockReasonAtom` then answers "Your role in this feature does not allow
  this." (the server's text) before its other reasons. Every control that reads these atoms and is
  not named below shows that reason disabled.
- Contract case in `state/atoms.test.ts`: a hosted `ServerInfo` with an editor role and non-empty
  `read_only` keeps `canAuthorAtom` true; a viewer role makes it false with the role reason; a
  null `serverInfoAtom` keeps it as solo computes it; on a standalone plan page a hosted
  `ServerInfo` without a level makes it false and one with `level: "owner"` true.

## Controls by section 02 row

A control the role does not allow is not rendered (`null`), so a role change makes it disappear.

| Control | File | Section 02 row | Rendered for |
| --- | --- | --- | --- |
| Edit | `files/doc-heading-view.tsx` | Edit documents | editor, owner |
| Discuss | `files/doc-heading-view.tsx` | Start a chat, from an offer or New chat | editor, owner |
| New chat | `chat/start-chat.tsx` (`NewChatButton`) | Start a chat | editor, owner |
| Offers | `offers/offer-button.tsx` (`OfferButton`) | Start a chat, from an offer | editor, owner |
| Add to chat | `attachments/add-to-chat.tsx` (`AddToChat`, `SelectionAttach`) | Address Claude | editor, owner |
| Findings triage | `trace/findings-controls.tsx` | Triage findings | editor, owner |
| Settle, Settle all | `trace/settle-control.tsx`, `trace/settle-all.tsx` | Mark a document settled | owner |
| Stop | `chat/stop-control.tsx` | Stop a running Claude turn | every role: in hosted mode Stop ignores the role reason and keeps only the stopping block |
| Roles list | `members/roles-dialog.tsx` | See the feature's roles list | every role |
| Grant field, role menu | `members/roles-dialog.tsx`, `grant-field.tsx`, `role-row.tsx` | Grant or change roles on the feature | `may_manage` (owners and superowners); a person's own row also offers the roles below their own grant |
| Level menu | `members/people-dialog.tsx`, `level-row.tsx` | Superowners and owners | `may_manage` of `/api/levels` (superowners) |
| Suggest, accept or reject a suggestion | `review/send-to-author.tsx`, `chat/suggestion-cards.tsx` | Attach a suggested edit; Accept or reject | nobody in hosted mode (plan 3 brings them back) |
| Start a conversation | `home/home.tsx` (`InvitationCard`) | Creating a feature | `server.hosted.may_create` |

In solo mode and on an open planner `roleAtom` is `owner`, so nothing changes there; an open
planner shows neither the Roles control nor the People item (section 01 "Hosting without a
sign-in provider").

## Behaviour

- **Roles control.** `RolesButton` ("Roles") opens a dialog listing the feature's owners, then
  the people granted editor, then commenter, then the groups, then pending grants ("Not signed in
  yet"), each person with avatar, display name, email (when present) and role; two people with the
  same display name are told apart by email. Everyone else is a viewer and is not listed; a line
  under the list says "Everyone else who signs in can view this feature." With `may_manage` the
  dialog shows a role menu on every row that is not an owner's and the grant field; other people
  see the list read-only, except that a person with a grant sees, on their own row, a menu of the
  roles below it (lowering their own role, owners included). The role log is at the foot, newest
  first ("Ada made `bo@example.com` an editor", "Bo lowered their role to viewer", "Ada gave
  design commenter"), naming people by `subject_person.display_name` when present, else the
  `subject` text. The open dialog refetches `/api/roles` on `members_changed` for its feature.
  An `owner_protected` answer shows its message beside the row.
- **Presence in the list (Decision 27).** `members/presence.ts` exports
  `export const presentPeopleAtom = atom<ReadonlySet<string>>(new Set())`, the person ids present
  on the dialog's feature now. Nothing in this plan writes it; plan 2's `live-presence` stage
  does, from its presence registry, keyed by the stable person id. Each roles-list row whose
  `person.id` the set holds shows a small "Here now" mark (`aria-label="Here now"`) beside the
  name; no other row does. Keep the read in `roles-dialog.tsx` (the stage's wiring check looks
  for `presentPeopleAtom` there).
- **Grant field.** A combobox that suggests people from `/api/people?q=` by display name and email
  as the owner types, and accepts any typed email or identifier; when
  `server.hosted.email_identifies` is false (Entra application proxy) its label and placeholder ask
  for the person's Entra object id instead, and a typed email is taken as an identifier and so
  matches nobody (section 02 "Granting roles"); a role select (commenter, editor,
  owner); Grant. When `groups_known` is true a second field takes a group name with a role select
  of commenter and editor only; when it is false no group field renders (section 02 "Granting
  roles").
- **People dialog.** The person menu's "People" item (provider only) opens a dialog listing
  `/api/levels` people: avatar, display name, email and level ("Superowner", "Owner" or nothing),
  configured superowners marked "Set by your operator". With `may_manage` each row that is not
  another superowner's has a level menu (Superowner, Owner, None); the viewer's own row offers
  stepping down to Owner or None unless it is configured. Refusals show their message beside the
  row ("Make someone else a superowner first."). The level log is at the foot, newest first. The
  dialog refetches after its own change and on `level_changed`.
- **Changes reach open views within 5 seconds.** On `membership_changed`, `members_changed` or
  `level_changed` the role atoms refetch, so the controls follow without a reload; nothing
  navigates, since a role change never hides a feature. The server pushes at once; no polling.
- **Home.** Every feature's card shows the person's role as a small label
  (`home/feature-card.tsx`). With `hosted.may_create` false the `InvitationCard` ("Start a
  conversation") is not rendered; section 02 gives no wording for a Home with no feature and no
  create right, so it shows the existing empty line "No features yet." alone, without the card or
  its create control.
- **No such feature.** In hosted mode `UnknownFeature` (`feature/feature-layout.tsx`, shown when
  the project has loaded without the route's feature) shows "No feature here." with a "Back to
  home" link, and never the name, so a missing feature and one that never existed look alike. No
  route is added to `router.tsx`. Solo keeps "No such feature" with the name.

## Tests

Vitest with the existing kits (`header/shell-contracts-kit.tsx`, `home/features-contracts-kit.tsx`):
`may_manage` shows role menus and the grant field, and its absence does not; an owner row has no
menu for another owner; a person's own row offers only lower roles; `members_changed` refetches
the open list; a viewer sees no Edit, Discuss, New chat, offer or settle control and does see
Stop; Start a conversation hidden when `may_create` is false; the empty Home line; "No feature
here." for an unknown route; the People item absent on an open planner; suggestion controls
absent in hosted mode. Run your directories and the frozen solo suites of every directory you edit
(`src/plan/members`, `src/plan/home`, `src/plan/header`, `src/plan/state`, `src/plan/feature`,
`src/plan/trace`, `src/plan/files`, `src/plan/chat`, `src/plan/offers`, `src/plan/attachments`,
`src/plan/review`).

## Contracts this worker's code must pass

`lowered-role-hides-controls`, `viewer-sees-no-edit-controls`, `role-row-shows-presence`,
`start-card-needs-owner-level`, `group-field-only-when-groups-reported`,
`people-dialog-controls-for-superowners` (see the plan).

## Report

Every component mounted and where, every control hidden and its file, and any wire name that
differed from this brief.
