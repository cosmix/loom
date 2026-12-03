# membership-and-roles / membership — records, API, creation, orphans, push

Read `../common.md` first (hosted-core is merged; check the pinned names and record drift in loom
memory). Section 02 "Creating a feature", "A feature whose owners are all gone", "Inviting people",
"The member list" and "Changing roles and removing members" are your contract.

## You own

- `loom/src/plan_server/hosted/membership/` — `mod.rs` (`install`, `routes`, and `on_change`,
  `MembershipChange`, `MembershipChangeKind` exactly as pinned in `common.md`: plans 2 and 3
  register hooks on them), `store.rs` (`SCHEMA` and queries), `routes.rs`, `creation.rs`,
  `orphan.rs`, and tests
- one line each in `loom/src/plan_server/hosted/mod.rs` (`pub mod membership;`),
  `loom/src/plan_server/records/schema.rs` (`all_parts`), `loom/src/plan_server/routes.rs`
  (`all_routes` and `install_all`, the latter guarded by `ctx.is_hosted()`)
- `loom/src/plan_server/chat/kickoff_cmd.rs` (creation hook at `confirm`)
- Rust wire `loom/src/plan_server/wire/membership.rs` (new), the `MembershipChanged` variant in
  `wire/message.rs`, `wire/tests_schema.rs` arms, `wire/server.rs` (`HostedView.may_create` now
  computed), `web/src/plan/api/schema.ts` and `web/src/plan/api/fixtures/` for these shapes

## Tables (`SCHEMA`, `feature_tables` lists all three by `feature`)

```sql
CREATE TABLE memberships (feature TEXT NOT NULL, person_id TEXT NOT NULL, role TEXT NOT NULL,
  added_by TEXT NOT NULL, added_at TEXT NOT NULL, PRIMARY KEY (feature, person_id));
CREATE TABLE pending_invites (feature TEXT NOT NULL, invitee TEXT NOT NULL, role TEXT NOT NULL,
  invited_by TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY (feature, invitee));
CREATE TABLE membership_log (id INTEGER PRIMARY KEY, feature TEXT NOT NULL, actor_id TEXT NOT NULL,
  subject TEXT NOT NULL, kind TEXT NOT NULL, role TEXT, at TEXT NOT NULL);
CREATE TABLE pending_creations (feature TEXT PRIMARY KEY, person_id TEXT NOT NULL, at TEXT NOT NULL);
```

`kind` is `invited`, `role_changed`, `removed`, `left` or `took_ownership`. `invitee` is a
lowercased email or a stable id. Plan 3 derives inbox items from `membership_log`; keep `subject`
the person id (or the invitee text while pending).

## Routes (all `RouteAccess::Handler`; every handler calls `ctx.access().require`)

| Route | Action | Does |
| --- | --- | --- |
| `GET /api/members?feature=` | `SeeMembers` | members (person view, role, present flag left false; plan 2 fills presence), owners first, then by role, then by name; pending invites; the log newest first, at most 200 entries |
| `GET /api/people?q=` | any signed-in person who owns at least one feature | `records::people::suggest(q, 10)`: display name and email |
| `POST /api/members/invite` | `ManageMembers` | `{ feature, who, role }`: `who` matches a `people` row by id or by email (case-insensitive) -> membership now; otherwise a pending invite. Inviting an existing member is 409 |
| `POST /api/members/role` | `ManageMembers` or own-lowering | `{ feature, person, role }`: never changes an owner unless it is the person lowering their own role; the last owner cannot lower their own role (409 `last_owner`) |
| `POST /api/members/remove` | `ManageMembers` | never an owner (403) |
| `POST /api/members/leave` | `LeaveFeature` | the last owner cannot leave (409 `last_owner`, message "Make another member an owner first.") |
| `POST /api/members/take-ownership` | see below | joins as owner, keeps existing owners |

Every change runs in one `Records::write` transaction with its log row, then notifies:
`hosted::push::to_person(subject, MembershipChanged { feature, role })` (role `None` on removal or
leaving) and `push::to_members(feature, MembershipChanged)` so member lists refresh, then runs
`on_change` hooks. Both pushes happen in the request, well within 5 seconds.

Pending invites become memberships when that person is first seen: register a hook with
`records::people::on_new_person(ctx, hook)` (hosted-core) that, in one transaction, moves every
`pending_invites` row matching the person's id, or their email when they have one, into
`memberships`, logs nothing new (the invitation is already logged), and runs the `on_change` hooks
with `MembershipChangeKind::Invited` for each feature.

## Creation (`creation.rs`)

- `may_create(person)`: `plan.feature_creators` unset -> true; set -> the person's `groups`
  contain it. An open planner -> true. Fill `HostedView.may_create` from it.
- `kickoff_cmd::confirm` with `KickoffSize::Feature` in hosted mode: refuse when `!may_create`
  ("You cannot create features on this planner.") and when the name is already a feature directory
  or a pending creation ("Pick another name.", identical for both, so it reveals nothing beyond
  what the name check already did); otherwise insert `pending_creations(feature, person)`.
- A batch hook (and once at install): a feature directory the project lists that has a pending
  creation is a new feature, even when rows remain under its name from an earlier, missing
  feature of the same name: call `records::clear_feature(ctx, name)` first (it removes the old
  memberships, log and every other module's rows; `pending_creations` is not a `FeatureTable`, so
  the pending row survives the clear), then make the pending creation's person its only owner and
  delete the pending row. Every other feature directory that has no membership gets one owner:
  the pending creation's person (the row is then deleted), else
  `plan.default_owner` (a log row `took_ownership` with actor `system`), else nobody (the feature
  stays invisible to everyone). In an open planner nothing is recorded.

## Orphans (`orphan.rs`)

`possibly_orphaned(feature)`: every owner's `records::people::last_seen` is older than
`plan.orphan_days` (an owner never seen counts as old). Computed per request (no stored mark), so it
clears as soon as an owner is seen. Take ownership is allowed for the feature's editors and, as
non-members, for people who may create features and for the default owner; it is refused when the
feature is not possibly orphaned. `/api/features` lists possibly orphaned features the person may
take (name only) under `orphans` for those non-members; the read-path worker owns
`features.rs`, so expose `pub fn orphans_for(ctx, person) -> Vec<String>` and
`pub fn feature_flags(ctx, person, feature) -> FeatureFlags { role, possibly_orphaned, may_take }`
for it to call (pin these signatures).

## Contracts this worker's code must pass

`last-owner-cannot-leave`, `invite-applies-at-first-sign-in`, `removal-pushed-to-removed-person`,
`unowned-feature-goes-to-default-owner`, `orphan-period-setting-read`,
`new-feature-under-old-name-inherits-nothing` (see the plan).

## Report

The final routes, wire shapes and fixture names.
