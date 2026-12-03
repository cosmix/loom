# membership-and-roles / members-ui — Members control, Home and role-aware controls

Read `../common.md` first, then `web/src/plan/ui/DESIGN.md` and
`doc/loom/knowledge/architecture/planner-web-shell.md` ("Header and dock", "Home and kickoff").
Section 02 "Creating a feature" through "Who sees which features" is your contract. The membership
worker writes the routes and wire shapes in parallel; code against this pinned surface and import
the types from `web/src/plan/api/schema.ts` once they exist (the orchestrator tells you if a name
changed):

- `GET /api/members?feature=` -> `{ members: [{ person: PersonView, role }], pending: [{ invitee,
  role }], log: [{ actor: PersonView | null, subject: string, kind, role: string | null, at }] }`
- `GET /api/people?q=` -> `{ people: [PersonView] }`
- `POST /api/members/invite {feature, who, role}`, `/role {feature, person, role}`,
  `/remove {feature, person}`, `/leave {feature}`, `/take-ownership {feature}`; errors carry
  `{ error, message }` (`last_owner`, `forbidden_role`, `not_found`)
- `/api/features` features carry `role` and `possibly_orphaned`; a top-level `orphans: string[]`
- socket frame `membership_changed { feature, role: Role | null }`
- `server.hosted.may_create`

## You own

`web/src/plan/members/` (new: `members-button.tsx`, `members-dialog.tsx`, `invite-field.tsx`,
`member-row.tsx`, `membership-log.tsx`, `role-atoms.ts`, `use-membership-events.ts`, tests and CSS),
the role-gated controls inside their own components (`web/src/plan/trace/settle-control.tsx` and
the Settle all controls in `trace/`, the Edit action in `files/doc-heading-view.tsx`, findings
triage in `trace/`, `chat/start-chat.tsx` and `OfferButton`; each returns `null` when
`roleAtom` does not allow it; never edit `run/`, `chat/pressure/`, `settings/` or
`header/banners.tsx`, which stage hosted-operation owns in parallel),
`web/src/plan/header/header.tsx` and `overflow.tsx` (mount the Members control where Share was, on
feature routes in hosted mode with a provider), `web/src/plan/home/` (`home.tsx`,
`feature-card.tsx`, a new `orphan-shelf.tsx`, their tests), `web/src/plan/not-member.tsx` (new) and
its route in `web/src/plan/router.tsx`, and `web/src/plan/offers/offer-button.tsx`. Never commit `web/dist`: build it locally for the journeys, then restore it (`git restore --source=HEAD --worktree web/dist` and remove untracked files under it); integration-verify rebuilds it once.

## Behaviour

- **Members control.** A header button "Members" opens a dialog listing avatar, display name,
  email (when present) and role, owners first, then by role, then by name; two people with the same
  display name are told apart by email. Owners see a role menu and Remove on every row that is not
  an owner's, and the invite field; other roles see the list read-only. Every member sees "Leave".
  The last owner sees no Leave and no self-lowering; instead the line "Make another member an owner
  first." The membership log is at the foot, newest first ("Ada invited `bo@example.com` as editor",
  "Bo left").
- **Invite field.** A combobox that suggests people from `/api/people?q=` by display name and email
  as the owner types, and accepts any typed email or identifier; a role select (viewer,
  commenter, editor, owner); Invite. Pending invitations show in the list as "Invited, not signed
  in yet".
- **Role-aware controls.** `roleAtom(feature)` holds the person's role from `/api/features` and is
  updated by `membership_changed`. Controls the role does not allow are not rendered: Edit (editor),
  settle and Settle all (owner), findings triage (editor), New chat and offers (editor). In solo
  mode and in an open planner the atoms report owner, so nothing changes there.
- **Changes reach open views within 5 seconds.** On `membership_changed` for the current feature:
  role `null` navigates to Home and shows "You are no longer a member of <feature>." in the existing
  notice area; another role updates the atom and refetches the feature list. The server pushes at
  once; no polling.
- **Home.** Cards show the person's role as a small label. `possibly_orphaned` shows "Possibly
  orphaned" on the card and in the feature header, with **Take ownership** for editors. A
  **Possibly orphaned** shelf lists `orphans` by name with Take ownership, for people who may take
  them. "Start a conversation" is not rendered when `hosted.may_create` is false.
- **Not a member.** A 404 `not_found` from a feature route's first fetch renders `not-member.tsx`:
  "No feature here, or you are not a member. Ask an owner to invite you." — the same component for a
  missing feature, so the two look alike.

## Tests

Vitest with the existing kits (`header/shell-contracts-kit.tsx`, `home/features-contracts-kit.tsx`):
the owner sees role menus and the viewer does not; the last owner sees the line instead of Leave;
`membership_changed` with `null` navigates Home with the line; Start a conversation hidden when
`may_create` is false; the not-member page for a 404.

## Contracts this worker's code must pass

`removed-member-taken-home`, `viewer-sees-no-edit-controls` (see the plan).

## Report

Every component mounted and where, and any wire name that differed from this brief.
