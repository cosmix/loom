# membership-and-roles / members-ui — Members control, Home and role-aware controls

Read `../common.md` first, then `web/src/plan/ui/DESIGN.md` and
`doc/loom/knowledge/architecture/planner-web-shell.md` ("Header and dock", "Home and kickoff").
Section 02 "Role permissions" through "Who sees which features" is your contract. The membership
worker writes the routes, the Rust wire and the schemas in `web/src/plan/api/schema.ts` in
parallel; code
against this pinned surface and import the types from there once they exist (the orchestrator
tells you if a name changed):

- `GET /api/members?feature=` -> `{ members: [{ person: PersonView, role }], pending: [{ invitee,
  role }], log: [{ actor: PersonView | null, subject: string, subject_person: PersonView | null,
  kind, role: string | null, at }] }` (`membersViewSchema`; `roleSchema` for a role). A member
  without a sign-in yet shows its id as the display name. The route carries no presence; the
  dialog draws it from `presentPeopleAtom` (below).
- `GET /api/people?q=` -> `{ people: [PersonView] }`
- `POST /api/members/invite {feature, who, role}`, `/role {feature, person, role}`,
  `/remove {feature, person}` or `/remove {feature, invitee}` (withdraw a pending invitation),
  `/leave {feature}`, `/take-ownership {feature}`; errors carry `{ error, message }`
  (`last_owner`, `forbidden_role`, `already_member`, `not_found`)
- `GET /api/features` (`featuresViewSchema`): in hosted mode each feature carries `role`,
  `possibly_orphaned` and `may_take`, and the answer carries `orphans: string[]`; all absent in
  solo
- socket frames `membership_changed { feature, role: Role | null }` (only ever about the viewer)
  and `members_changed { feature }` (someone's membership in a feature the viewer belongs to
  changed)
- `server.hosted.may_create`

## You own

- `web/src/plan/members/` (new): `members-button.tsx` (exports `MembersButton`),
  `members-dialog.tsx`, `invite-field.tsx`, `member-row.tsx`, `membership-log.tsx`,
  `role-atoms.ts`, `use-membership-events.ts`, `orphan-actions.tsx` (Take ownership), tests and
  CSS
- `web/src/plan/state/atoms.ts` and `state/atoms.test.ts` (the role fold, below). Stage
  hosted-operation does not edit this file; hosted-core already made `canAuthorAtom` ignore
  `read_only` in hosted mode.
- `web/src/plan/header/header.tsx` and `header/overflow.tsx` (the Members control in the place
  section 02 gives it, the Share control's, on feature routes in hosted mode with a provider;
  `useMembershipEvents()` mounted in
  `PlanHeader`), `web/src/plan/header/feature-switcher.tsx` (the feature's header: the "Possibly
  orphaned" mark beside the feature name in the identity cell, with Take ownership for editors)
- `web/src/plan/home/`: `home.tsx`, `feature-card.tsx`, a new `orphan-shelf.tsx`, their tests
- `web/src/plan/feature/feature-layout.tsx` (`UnknownFeature`, and the role feature, below) and
  `web/src/plan/not-member.tsx` (new: `NotMember`, the hosted not-a-member page it renders)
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

- `featureFlagsAtom`: the per-feature `role`, `possibly_orphaned` and `may_take`, and `orphans`,
  from the last `/api/features` answer. `useMembershipEvents` fetches it after the first `hello`
  and after each `checklist`, `membership_changed` and `members_changed` frame (subscribe through
  the socket's `subscribe(type, handler)`).
- `roleFeatureAtom`: the feature of the current feature route. `FeatureLayout` sets it on mount
  (next to its `activeFeatureAtom` write) and clears it on unmount, so Home and standalone plan
  pages never read a feature's role.
- `roleAtom`: `"owner"` when `serverInfoAtom` is null or has no `hosted` (solo, and the frozen
  tests that leave the server unset) and on an open planner; in hosted mode with a provider, the
  role of `roleFeatureAtom` from `featureFlagsAtom`, `null` while unknown (closed); `"editor"` when
  no feature route is open (standalone plans grant editor to everyone; the feature-size kickoff is
  gated by `may_create`).
- `canAuthorAtom` (in `state/atoms.ts`) also requires, in hosted mode, `roleAtom` to be `editor`
  or `owner`; `authorBlockReasonAtom` then answers "Your role in this feature does not allow
  this." (the server's text) before its other reasons. Every control that reads these atoms and is
  not named below shows that reason disabled.
- Contract case in `state/atoms.test.ts`: a hosted `ServerInfo` with an editor role and non-empty
  `read_only` keeps `canAuthorAtom` true; a viewer role makes it false with the role reason; a
  null `serverInfoAtom` keeps it as solo computes it.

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
| Members list, Leave | `members/members-dialog.tsx` | See the member list | every role |
| Invite field, role menu, Remove | `members/members-dialog.tsx`, `invite-field.tsx`, `member-row.tsx` | Invite people, change roles, remove members | owner |
| Take ownership | `home/feature-card.tsx`, `header/feature-switcher.tsx`, `home/orphan-shelf.tsx` | Take ownership of a possibly orphaned feature | `may_take` (editors; non-member creators and the default owner on the shelf) |
| Suggest, accept or reject a suggestion | `review/send-to-author.tsx`, `chat/suggestion-cards.tsx` | Attach a suggested edit; Accept or reject | nobody in hosted mode (plan 3 brings them back) |
| Start a conversation | `home/home.tsx` (`InvitationCard`) | Creating a feature | `server.hosted.may_create` |

In solo mode and on an open planner `roleAtom` is `owner`, so nothing changes there.

## Behaviour

- **Members control.** `MembersButton` ("Members") opens a dialog listing avatar, display name,
  email (when present) and role, owners first, then by role, then by name; two people with the
  same display name are told apart by email. Owners see a role menu and Remove on every row that
  is not an owner's, Withdraw on each pending invitation, and the invite field; other roles see the
  list read-only. Every member sees "Leave". The last owner sees no Leave and no self-lowering;
  instead the line "Make another member an owner first." The membership log is at the foot, newest
  first ("Ada invited `bo@example.com` as editor", "Bo left"), naming people by
  `subject_person.display_name` when present, else the `subject` text. The open dialog refetches
  `/api/members` on `members_changed` for its feature.
- **Presence in the list (Decision 27).** `members/presence.ts` exports
  `export const presentPeopleAtom = atom<ReadonlySet<string>>(new Set())`, the person ids present
  on the dialog's feature now. Nothing in this plan writes it; plan 2's `live-presence` stage
  does, from its presence registry, keyed by the stable person id. Each member row whose
  `person.id` the set holds shows a small "Here now" mark (`aria-label="Here now"`) beside the
  name; no other row does. Keep the read in `members-dialog.tsx` (the stage's wiring check looks
  for `presentPeopleAtom` there).
- **Invite field.** A combobox that suggests people from `/api/people?q=` by display name and email
  as the owner types, and accepts any typed email or identifier; a role select (viewer,
  commenter, editor, owner); Invite. Pending invitations show in the list as "Invited, not signed
  in yet".
- **Changes reach open views within 5 seconds.** On `membership_changed` for the current route's
  feature: role `null` navigates to Home and sets `removedFromAtom` (in `members/role-atoms.ts`),
  which `home/home.tsx` renders as "You are no longer a member of <feature>." until the person
  leaves Home; another role refetches `/api/features`, so the controls follow. The server pushes
  at once and also sends a filtered `checklist`, so Home gains or loses the card; no polling.
- **Home.** Cards show the person's role as a small label (`home/feature-card.tsx`).
  `possibly_orphaned` shows "Possibly orphaned" on the card and in the feature header
  (`header/feature-switcher.tsx`), with **Take ownership** where `may_take`. A **Possibly
  orphaned** shelf (`home/orphan-shelf.tsx`) lists `orphans` by name with Take ownership. With
  `hosted.may_create` false the `InvitationCard` ("Start a conversation") is not rendered;
  section 02 gives no wording for a Home with no feature and no create right, so it shows the
  existing empty line "No features yet." alone, without the card or its create control.
- **Not a member.** In hosted mode `UnknownFeature` (`feature/feature-layout.tsx`, shown when the
  project has loaded without the route's feature) renders `NotMember` (`not-member.tsx`): the
  title "No feature here, or you are not a member." and the message "Ask an owner to invite you."
  with a "Back to home" link, and never the name, so `/f/alpha` for a non-member and
  `/f/does-not-exist` render the same text. No route is added to `router.tsx`. Solo keeps "No such feature" with the name. The document-level not-found
  renderers (`files/reading-column.tsx` "This document no longer exists",
  `concept/empty-states.tsx` "No such document", `diff/diff-page.tsx`) stay as they are: the
  server answers a hidden document exactly as a missing one, so they already look alike.

## Tests

Vitest with the existing kits (`header/shell-contracts-kit.tsx`, `home/features-contracts-kit.tsx`):
the owner sees role menus and the viewer does not; the last owner sees the line instead of Leave;
`membership_changed` with `null` navigates Home with the line; `members_changed` refetches the
open list; a viewer sees no Edit, Discuss, New chat, offer or settle control and does see Stop;
Start a conversation hidden when `may_create` is false; the empty Home line; the not-a-member
text for `/f/alpha` and `/f/nosuch` equal; suggestion controls absent in hosted mode. Run your
directories and the frozen solo suites of every directory you edit (`src/plan/members`,
`src/plan/home`, `src/plan/header`, `src/plan/state`, `src/plan/feature`, `src/plan/trace`,
`src/plan/files`, `src/plan/chat`, `src/plan/offers`, `src/plan/attachments`,
`src/plan/review`).

## Contracts this worker's code must pass

`removed-member-taken-home`, `viewer-sees-no-edit-controls`, `member-row-shows-presence` (see
the plan).

## Report

Every component mounted and where, every control hidden and its file, and any wire name that
differed from this brief.
