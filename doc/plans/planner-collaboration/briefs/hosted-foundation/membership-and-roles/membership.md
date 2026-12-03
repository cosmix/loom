# membership-and-roles / membership — records, API, creation, orphans, push

Read `../common.md` first (hosted-core is merged; check the pinned names and record drift in loom
memory). Section 02 "Creating a feature", "A feature whose owners are all gone", "Inviting people",
"The member list" and "Changing roles and removing members" are your contract.

## What exists before you start

The stage's FOUNDATION step (the orchestrator) has added `pub mod membership;` in
`hosted/mod.rs`, `hosted/membership/mod.rs` with the types pinned in `common.md` "Membership
interfaces", the `memberships` `SchemaPart` in `hosted/membership/store.rs` (the SQL below) listed
in `records::schema::all_parts()`, `MembershipChangedView` in `wire/hosted.rs`, and the
`PlanMessage::MembershipChanged` and `PlanMessage::MembersChanged` variants with their
`wire/tests_schema.rs` arms. Keep every line the contract freeze scaffolded. You own these files
from there; the enforce worker reads `memberships` directly and calls the functions pinned below.

## You own

- `loom/src/plan_server/hosted/membership/`: `mod.rs` (`install`, `after_install`, `routes`,
  `on_change`, `MembershipChange`, `MembershipChangeKind`, `FeatureFlags`, `feature_flags`,
  `orphans_for`, exactly as pinned in `common.md`: plans 2 and 3 register hooks on them),
  `store.rs` (`SCHEMA` and queries), `routes.rs`, `creation.rs`, `orphan.rs`, `tests.rs`
- `loom/src/plan_server/services.rs`: one `Slot` field holding the `on_change` hooks, with its
  accessor
- `loom/src/plan_server/records/schema.rs` (the `all_parts()` line, already present)
- `loom/src/plan_server/routes.rs`: `all_routes()` gains `hosted::membership::routes()`;
  `install_all` calls `hosted::membership::install(ctx)` right after
  `PlanContext::install_hub_hooks(ctx)` and before `files::install`, and
  `hosted::membership::after_install(ctx)` as its last line, both guarded by `ctx.is_hosted()`.
  Batch hooks run in registration order (`watch.rs::apply_batch`), so the membership hook runs
  before the hooks that broadcast and the frames of a just-created feature are filtered with its
  owner already recorded.
- `loom/src/plan_server/chat/kickoff_cmd.rs` (the creation check at `confirm`),
  `chat/draft_cmd.rs` (`set_aside` and `discard` delete that kickoff's pending creation),
  `chat/draft_continue.rs` (a continued feature-size kickoff whose document does not exist yet
  records its pending creation again, with the same refusals as `confirm`)
- Rust wire: the membership views in `loom/src/plan_server/wire/hosted.rs` (where
  `MembershipChangedView` and `PersonView` already are), the doc comments of the two variants in
  `wire/message.rs`, `wire/tests_schema.rs`, `wire/mod.rs` and `wire/fixtures/**` where a
  round-trip test needs them; web: `web/src/plan/api/schema.ts` (the membership schemas, the two
  frame types in `PLAN_MESSAGE_TYPES` and the message union; the file is at 261 lines) and
  `web/src/plan/api/fixtures/` for these shapes
- `loom/src/plan_server/chat/tests.rs` (the creation tests, beside the existing fake-bridge
  `Fixture`)
- `loom/src/plan_server/tests/support.rs`: `serve_hosted_with` (below). Stage hosted-operation does
  not edit this file.

Never edit `router.rs`, `plan_server/mod.rs`, `shutdown.rs`, `operation/**` or
`chat/fetch_cmd.rs`: stage hosted-operation owns them in parallel.

## Tables (`SCHEMA`; `feature_tables` lists the first three by `feature`)

```sql
CREATE TABLE memberships (feature TEXT NOT NULL, person_id TEXT NOT NULL, role TEXT NOT NULL,
  added_by TEXT NOT NULL, added_at TEXT NOT NULL, PRIMARY KEY (feature, person_id));
CREATE TABLE pending_invites (feature TEXT NOT NULL, invitee TEXT NOT NULL, role TEXT NOT NULL,
  invited_by TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY (feature, invitee));
CREATE TABLE membership_log (id INTEGER PRIMARY KEY, feature TEXT NOT NULL, actor_id TEXT NOT NULL,
  subject TEXT NOT NULL, kind TEXT NOT NULL, role TEXT, at TEXT NOT NULL, invitee TEXT);
CREATE TABLE pending_creations (feature TEXT PRIMARY KEY, person_id TEXT NOT NULL,
  kickoff TEXT NOT NULL, at TEXT NOT NULL);
```

`kind` is `invited`, `role_changed`, `removed`, `left` or `took_ownership`. `invitee` is a
lowercased email or a stable id. `subject` is the person id, or the invitee text while the
invitation is pending; `invitee` is that typed text on an invitation written for someone not yet
signed in, else null. Claiming the invitation updates `subject` to the person id on those
`invited` rows (same `id`, `actor_id`, `invitee` and `at`) and writes no new row, so plan 3,
which derives inbox items from `membership_log` by `subject`, finds exactly one invitation for the
stable id, after a restart or an email change too (Decision 28). `pending_creations.kickoff` is
the kickoff's session id.

## Routes (all `RouteAccess::Handler`)

Every membership route answers 404 `not_found` in solo mode and 409
`{"error":"open_planner","message":"Everyone owns every feature on an open planner."}` on an open
planner, so neither writes rows. Every handler checks through `ctx.access().require(..)` and
answers refusals with `denied_response`.

| Route | Action | Does |
| --- | --- | --- |
| `GET /api/members?feature=` | `SeeMembers` | members (`PersonView`, role), owners first, then by role, then by name; pending invitations; the log newest first, at most 200 entries |
| `GET /api/people?q=` | any signed-in person who owns at least one feature | `records::people::suggest(records, q, 10)`: display name and email |
| `POST /api/members/invite` | `ManageMembers` | `{ feature, who, role }`: `who` matches a `people` row by id or by email (case-insensitive) -> membership at once; otherwise a pending invitation. Inviting an existing member is 409 `already_member`; inviting a pending invitee again updates the row |
| `POST /api/members/role` | `ManageMembers`, or a person lowering their own role | `{ feature, person, role }`: never changes an owner unless it is that owner lowering their own role; the last owner cannot lower their own role (409 `last_owner`) |
| `POST /api/members/remove` | `ManageMembers` | `{ feature, person }`: never an owner (403 `forbidden_role`); `{ feature, invitee }` withdraws a pending invitation |
| `POST /api/members/leave` | `LeaveFeature` | the last owner cannot leave (409 `last_owner`, message "Make another member an owner first.") |
| `POST /api/members/take-ownership` | see "Orphans" | joins as owner, keeps existing owners |

The answer of `GET /api/members`:

```json
{ "members": [{ "person": "PersonView", "role": "owner" }],
  "pending": [{ "invitee": "bo@example.com", "role": "editor" }],
  "log": [{ "actor": "PersonView | null", "subject": "text", "subject_person": "PersonView | null",
            "kind": "invited", "role": "editor | null", "at": "RFC 3339" }] }
```

A member or log subject without a `people` row (a default owner before first sign-in) shows
`PersonView { id, display_name: id, email: None, avatar: None }`. People come from
`records::people::get_many`. The route carries no presence: the dialog draws it from
`presentPeopleAtom`, which plan 2 fills (Decision 27).

Every change runs in one `Records::write` transaction with its log row; the last-owner check runs
inside that closure. After `write` has returned, in this order:

1. `hosted::push::to_person(ctx, subject, MembershipChanged(MembershipChangedView { feature, role }))`
   (role `None` on removal or leaving), the subject's tabs only;
2. `hosted::push::to_members(ctx, feature, MembersChanged { feature })`, so open member lists
   refetch (a removed person is no longer a member and gets none);
3. `hosted::push::refresh_person(ctx, subject)` (the enforce worker's): the subject's tabs get a
   freshly filtered `Checklist` and `TreeChanged`, so Home gains or loses the feature at once;
4. the `on_change` hooks.

All of it happens in the request, well within 5 seconds.

## Hooks (`on_change`)

`on_change` keeps its hooks in the `Slot` field on `Services`, filling the slot when it is empty,
so a plan that registers before `install` keeps its hook. Hooks run after the change commits,
once per change, under `catch_unwind`. Every join fires exactly one event:

- `Invited`: a route invitation of a known person (`actor` the inviter); the first sign-in of a
  pending invitee (`actor` `None`); the pending-creation owner (`actor` the creator); the
  default-owner sweep (`actor` `None`);
- `TookOwnership`: taking ownership (`actor` the person).

`RoleChanged`, `Removed` and `Left` fire for those routes; `role` is the new role, `None` for
`Removed` and `Left`.

Pending invitations become memberships when that person is first seen: `install` registers a hook
with `records::people::on_new_person(ctx, hook)` that, in one transaction, moves every
`pending_invites` row matching the person's id, or their email when they have one, into
`memberships`, sets `subject` to the person id on each matching `invited` log row whose
`subject` is the invitee text (no new row), then pushes as above and fires `Invited`. Claiming is
idempotent (a person with no pending row claims nothing), so it is safe to run again. The
same hook runs when an upsert changes a person's email. `after_install` also matches pending
invitations against every existing `people` row: a first request admitted while the load still
held the routes (the gate admits before the load hold, so `new_person_seen` can run before
`install` registers the hook), and a restart between the `people` insert and the claim, both
leave a person row with an unclaimed invitation that `after_install` claims. Contract
`pending-invite-claimed-after-install` proves it.

## Creation (`creation.rs`)

```rust
pub fn may_create(ctx: &PlanContext, person: &Person) -> bool;
pub fn record_pending(ctx: &PlanContext, person: &PersonId, feature: &str, kickoff: &str)
    -> anyhow::Result<()>;
pub fn take_pending(ctx: &PlanContext, feature: &str) -> anyhow::Result<Option<PersonId>>;
/// Deletes the pending creation of that kickoff session, if any (discard, set aside).
pub fn drop_kickoff(ctx: &PlanContext, kickoff: &str) -> anyhow::Result<()>;
/// The person whose unexpired pending creation names `feature`; the enforce worker reads it.
pub fn pending_of(ctx: &PlanContext, feature: &str) -> Option<PersonId>;
```

- `may_create`: `plan.feature_creators` unset -> true; set -> the person's `groups` contain it. An
  open planner -> true. The enforce worker calls it from `server_info` (`HostedView.may_create`)
  and from `check_command` for a `kickoff` start.
- `kickoff_cmd::confirm` with `KickoffSize::Feature` in hosted mode: refuse when `!may_create`
  ("You cannot create features on this planner.") and when the name is already a feature
  (`project.tree.feature_names().contains(name)`) or has another person's pending creation ("Pick
  another name.", identical for both). Otherwise call `record_pending(.., &id)` (the kickoff's
  session id) before `arm_and_send`, so the row exists before the bridge send; when
  `arm_and_send` returns `Err` (a failed send, which rolls the confirmation back), `take_pending`
  removes it.
- A pending row expires after 1 hour (`pending_of` ignores it; the batch hook deletes it) and is
  deleted with `drop_kickoff(ctx, session)` when that kickoff is discarded or set aside, before
  any document of the draft is deleted.
- The batch hook fulfils a pending row only when the batch's `added` list holds the kickoff's own
  document (`scope::kickoff_target(KickoffSize::Feature, name).document`) and no document carried
  the name in the previous project snapshot (keep the feature names seen at the previous batch in
  the module's state), and the document is not in `HEAD`'s tree (`git cat-file -e
  HEAD:<path>` through the crate's git helpers fails). A kickoff writes a new, uncommitted
  vision; a feature restored by `git checkout`, a branch switch or a reset arrives with its
  document committed, so it never fulfils a pending row: the batch hook then deletes the pending
  row and leaves the restored feature's memberships and log as they are. When fulfilled, one
  `Records::write` transaction runs `records::deletion::clear_rows` for the name when rows remain
  (the old memberships, log and every other module's rows; `pending_creations` is not a
  `FeatureTable`), inserts the pending person as the only owner (log `invited`, actor the
  creator) and deletes the pending row; after it commits, the `on_feature_deleted` hooks and the
  operator line of `records::clear_feature` run (call its hook half, or split `clear_feature` so
  the transaction can be shared, in your own files; `records/deletion.rs` is hosted-core's and
  stays as merged, so add a `clear_rows_in(tx, ..)` variant beside your store code if needed),
  then the pushes and the `Invited` hook. Otherwise the pending row and any existing membership
  rows stay as they are: a feature that returns through git keeps its members.
- The default-owner sweep (in the batch hook, and once in `after_install`, after every module's
  `install` has run): every name in `project.tree.feature_names()` with no membership row and no
  pending row gets `plan.default_owner` as its only owner (log `invited` with actor `system`,
  `Invited` with `actor` `None`), else nobody (the feature stays invisible to everyone). An open
  planner records nothing.

## Orphans (`orphan.rs`)

An owner's age is `max(people.last_seen, memberships.added_at)`; an owner with no `people` row
counts from `added_at`, so a default owner's fresh features are not orphaned. A feature is
possibly orphaned when every owner's age is older than `plan.orphan_days`
(`HostedConfig.orphan_period`), computed per request with no stored mark; a feature missing from
`project.tree.feature_names()` is never possibly orphaned.

`may_take` is true for the feature's editors and, as non-members, for people who may create
features and for the default owner. `POST /api/members/take-ownership` needs the feature in
`project.tree.feature_names()`, possibly orphaned, and the person entitled; every refusal (missing,
hidden, not orphaned, not entitled) answers `denied_response(&AccessDenied::NotMember)`, the same
404 as a missing feature. It fires `TookOwnership`.

`feature_flags(ctx, person, feature)` and `orphans_for(ctx, person)` (pinned in `common.md`) are
what the read-path worker's `features.rs` calls for `/api/features`. Write the zod schema
(`featuresViewSchema` in `schema.ts`, the solo shape plus the nullish hosted fields) and
the fixture `web/src/plan/api/fixtures/features-hosted.json`; the read-path worker tests its Rust
answer against that fixture.

## Wire and web schema

`web/src/plan/api/schema.ts` exports `roleSchema`, `personViewSchema` (when hosted-core did not
export one), `membersViewSchema`, `peopleViewSchema`, `membershipChangedSchema`,
`membersChangedSchema` and `featuresViewSchema`; frames `membership_changed { feature, role:
Role | null }` and `members_changed { feature }`. Fixtures: `members.json`,
`membership-changed.json`, `members-changed.json`, `features-hosted.json`, each read by a Rust
round-trip test and a zod test.

## Test support (`tests/support.rs`)

```rust
pub fn serve_hosted_with(owner: &str, members: &[(&str, FeatureRole)]) -> RunningServer;
```

Sets `default_owner` to `owner` on `HostedConfig::for_tests(..)`, serves through `serve_hosted`,
invites each member to the fixture features `alpha` and `beta` as the owner through `post_as(..,
"/api/members/invite", "application/json", ..)`, then sends one `get_as` request as each invitee
so the invitation applies.

## Contracts this worker's code must pass

From the plan: `creation-needs-creator`, `last-owner-cannot-leave`, `invite-applies-at-first-sign-in`
(exactly one `invited` log row, its `subject` now bo), `pending-invite-claimed-after-install`,
`restored-feature-keeps-its-members`, `membership-hooks-see-committed-change`,
`removal-pushed-to-removed-person`, `unowned-feature-goes-to-default-owner`,
`orphan-period-setting-read` (both `people.last_seen` and `memberships.added_at` are back-dated),
`new-feature-under-old-name-inherits-nothing` (it records the pending creation with
`record_pending`, then writes the kickoff's document and runs a batch; no kickoff is confirmed
through a bridge), and the stage's added cases: after bo's removal
ada receives `members_changed` and no `membership_changed`, and bo receives a `checklist` frame
without alpha. Your own tests also cover: `confirm` refused for a person who may not create
features; a taken name refused with "Pick another name."; the pending row exists before the
bridge send; a failed send removes it (`chat::` tests in `chat/tests.rs` with its existing
fake-bridge `Fixture`); discarding a confirmed kickoff before its vision is written deletes its
pending row; a confirmation whose send fails leaves no pending row.

## Report

The final routes, wire shapes and fixture names, and every hook registration point.
