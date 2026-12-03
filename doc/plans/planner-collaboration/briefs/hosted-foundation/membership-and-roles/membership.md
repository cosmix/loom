# membership-and-roles / membership — levels, roles, creation, push

Read `../common.md` first (hosted-core is merged; check the pinned names and record drift in loom
memory). Section 02 "What a feature is in hosted mode", "Superowners and owners", "Creating a
feature", "Granting roles", "The roles list", "Changing roles" and "Deleting a feature", and
section 01 "Identity" and "Operators inside the planner", are your contract.

## What exists before you start

The stage's FOUNDATION step (the orchestrator) has added `pub mod membership;` in
`hosted/mod.rs`, `hosted/membership/mod.rs` and `hosted/membership/levels.rs` with the types
pinned in `common.md` "Levels and roles interfaces", the `roles` `SchemaPart` in
`hosted/membership/store.rs` and the `levels` `SchemaPart` in `hosted/membership/level_store.rs`
(the SQL below), both listed in `records::schema::all_parts()`, `MembershipChangedView` and
`LevelChangedView` in `wire/hosted.rs`, and the `PlanMessage::MembershipChanged`,
`PlanMessage::MembersChanged` and `PlanMessage::LevelChanged` variants with their
`wire/tests_schema.rs` arms. Keep every line the contract freeze scaffolded. You own these files
from there; the enforce worker reads `role_grants`, `group_grants` and `levels` directly and
calls the functions pinned below.

## You own

- `loom/src/plan_server/hosted/membership/`: `mod.rs` (`install`, `after_install`, `routes`,
  `on_change`, `RoleSubject`, `MembershipChange`, `MembershipChangeKind`, `FeatureFlags`,
  `feature_flags`, exactly as pinned in `common.md`: plans 2 and 3 register hooks on them),
  `store.rs` (the `roles` part and its queries), `level_store.rs` (the `levels` part and its
  queries), `levels.rs` (`PlannerLevel`, `level_of`, `level_of_id`, `on_level_change`,
  `LevelChange`, the first sign-in raise), `routes.rs`, `level_routes.rs`, `creation.rs`,
  `tests.rs`, `level_tests.rs`
- `loom/src/plan_server/services.rs`: one `Slot` field holding the `on_change` and
  `on_level_change` hooks, with its accessor
- `loom/src/plan_server/records/schema.rs` (the two `all_parts()` lines, already present)
- `loom/src/plan_server/routes.rs`: `all_routes()` gains `hosted::membership::routes()`;
  `install_all` calls `hosted::membership::install(ctx)` right after
  `PlanContext::install_hub_hooks(ctx)` and before `files::install`, and
  `hosted::membership::after_install(ctx)` as its last line, both guarded by `ctx.is_hosted()`.
  Batch hooks run in registration order (`watch.rs::apply_batch`), so the membership hook runs
  before the hooks that broadcast and the frames of a just-created feature go out with its
  owner already recorded.
- `loom/src/plan_server/chat/kickoff_cmd.rs` (the creation check at `confirm`),
  `chat/draft_cmd.rs` (`set_aside` and `discard` delete that kickoff's pending creation),
  `chat/draft_continue.rs` (a continued feature-size kickoff whose document does not exist yet
  records its pending creation again, with the same refusals as `confirm`)
- Rust wire: the role and level views in `loom/src/plan_server/wire/hosted.rs` (where
  `MembershipChangedView`, `LevelChangedView` and `PersonView` already are), `HostedView.level`
  in `wire/server.rs`, the doc comments of the three variants in `wire/message.rs`,
  `wire/tests_schema.rs`, `wire/mod.rs` and `wire/fixtures/**` where a round-trip test needs
  them; web: `web/src/plan/api/schema.ts` (the role and level schemas, the three frame types in
  `PLAN_MESSAGE_TYPES` and the message union, `hosted.level`; the file is at 261 lines) and
  `web/src/plan/api/fixtures/` for these shapes
- `loom/src/plan_server/chat/tests.rs` (the creation tests, beside the existing fake-bridge
  `Fixture`)
- `loom/src/plan_server/tests/support.rs`: `serve_hosted_with` and `post_as_in` (below). Stage
  hosted-operation does not edit this file.

Never edit `router.rs`, `plan_server/mod.rs`, `shutdown.rs`, `operation/**` or
`chat/fetch_cmd.rs`: stage hosted-operation owns them in parallel.

## Tables

The `roles` part (`store::SCHEMA`; `feature_tables` lists the first four by `feature`):

```sql
CREATE TABLE role_grants (feature TEXT NOT NULL, person_id TEXT NOT NULL, role TEXT NOT NULL,
  granted_by TEXT NOT NULL, granted_at TEXT NOT NULL, PRIMARY KEY (feature, person_id));
CREATE TABLE group_grants (feature TEXT NOT NULL, group_name TEXT NOT NULL, role TEXT NOT NULL,
  granted_by TEXT NOT NULL, granted_at TEXT NOT NULL, PRIMARY KEY (feature, group_name));
CREATE TABLE pending_grants (feature TEXT NOT NULL, invitee TEXT NOT NULL, role TEXT NOT NULL,
  granted_by TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY (feature, invitee));
CREATE TABLE role_log (id INTEGER PRIMARY KEY, feature TEXT NOT NULL, actor_id TEXT NOT NULL,
  subject_kind TEXT NOT NULL, subject TEXT NOT NULL, kind TEXT NOT NULL, role TEXT NOT NULL,
  at TEXT NOT NULL, invitee TEXT);
CREATE TABLE pending_creations (feature TEXT PRIMARY KEY, person_id TEXT NOT NULL,
  kickoff TEXT NOT NULL, at TEXT NOT NULL);
```

`role_grants.role` is `commenter`, `editor` or `owner`; `group_grants.role` is `commenter` or
`editor`. Viewer is never stored: lowering a subject to viewer deletes its row, and a person with
no row is a viewer. `role_log.subject_kind` is `person` or `group`; `kind` is `granted` or
`role_changed`; `role` is the role after the change (`viewer` when lowered). `invitee` is a
lowercased email or a stable id. `subject` is the person id, the group name, or the invitee text
while a person's grant is pending; `invitee` is that typed text on a grant written for someone
not yet signed in, else null. Claiming the grant updates `subject` to the person id on those
`granted` rows (same `id`, `actor_id`, `invitee` and `at`) and writes no new row, so plan 3,
which derives inbox items from `role_log` by `subject`, finds exactly one grant for the stable
id, after a restart or an email change too (Decision 28). `pending_creations.kickoff` is the
kickoff's session id.

The `levels` part (`level_store::SCHEMA`; no feature tables):

```sql
CREATE TABLE levels (person_id TEXT PRIMARY KEY, level TEXT NOT NULL, set_by TEXT NOT NULL,
  set_at TEXT NOT NULL);
CREATE TABLE level_log (id INTEGER PRIMARY KEY, subject TEXT NOT NULL, level TEXT,
  actor_id TEXT NOT NULL, at TEXT NOT NULL);
CREATE TABLE level_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
INSERT INTO level_meta (key, value) VALUES ('first_raise', 'open');
```

`levels.level` is `owner` or `superowner`; a person with no row has no level. `level_log.level`
is the level after the change, null when lowered to none; `actor_id` is `system` for the first
sign-in raise. Read how hosted-core's `Records::open` runs a part's SQL before relying on the
`INSERT`: when it runs the whole text with `execute_batch` on creation, the row exists exactly
when the part was created or reset; otherwise insert it in `install` when the part was just
created (`Records::reset_parts()` or an empty `level_meta`) and say so in your report.

## Levels (`levels.rs`, `level_store.rs`, `level_routes.rs`)

A person's level (plan Decision 15):

- **Configured.** `HostedConfig.superowners` names stable ids or emails. A person whose id equals
  an entry, or whose email equals one ignoring case, is a superowner whatever `levels` holds.
  When `HostedConfig::email_identifies()` is false (`entra-app-proxy`, plan Decision 30) only the
  id is matched, here and in every grant and pending-grant match below.
  `level_of_id` reads the email from the person's `people` row. Configured superowners count for
  the last-superowner rule whether or not they have signed in.
- **Stored.** Otherwise the `levels` row, if any.
- **First sign-in raise.** `install` closes the raise (`first_raise` = `closed`) when
  `superowners` is non-empty, so the setting stops anyone becoming superowner by signing in first.
  While it is `open`, `level_of(ctx, person)` raises the acting person: one `Records::write` that
  re-reads `first_raise` and the superowner count inside the transaction, inserts the `levels`
  row (`set_by` `system`), writes a `level_log` row, sets `first_raise` to `closed`, then after
  the commit pushes `LevelChanged` and runs the level hooks with `actor` `None`. Every path that
  serves an identified person reaches `level_of` (`server_info`'s `HostedView.level`, the access
  check), so the first person whose request is admitted is raised, a returning person included
  after an upgrade cleared the levels part (section 09 "Records and retention"). The raise rides
  on the first admitted request rather than on `on_new_person`, because after a levels reset the
  next person to sign in is usually not a new person. `level_of_id` never
  raises.
- **Operator warning.** When `install` finds `first_raise` `open` and no superowner (stored or
  configured), it emits `OpEvent::Warning { message: "no superowner yet: the next person to sign in becomes superowner; set plan.superowners to choose" }`.
  This is the "operator log says so at that start" of section 09 after an upgrade that cleared
  the levels.
- An open planner has no levels: `level_of` answers `None` and never raises; `may_create` is true
  for everyone there.

`POST /api/levels/set { person, level }` (`level` is `superowner`, `owner` or `none`), refusals
in this order, each `{ error, message }`:

| Condition | Answer |
| --- | --- |
| The actor is not a superowner | 403 `forbidden_level`, "Only a superowner can change levels." |
| `person` has no `people` row | 404 `unknown_person`, "Nobody by that name has signed in." |
| `person` is another superowner and `level` is not `superowner` | 403 `superowner_protected`, "Nobody can lower another superowner." |
| `person` is the actor, a configured superowner, lowering | 409 `configured_superowner`, "Your operator named you a superowner. Only the operator can change that." |
| `person` is the actor, lowering, and no other superowner exists (stored or configured) | 409 `last_superowner`, "Make someone else a superowner first." |
| `level` is the person's level now (a configured superowner raised included) | 200, nothing written |

Otherwise one `Records::write` sets or deletes the `levels` row and writes a `level_log` row;
after it returns, `push::to_person(subject, LevelChanged { level })`, then the level hooks. A
superowner who steps down picks `owner` or `none` like any other change. Lowering an owner level
leaves every `role_grants` row as it is: they keep the features they own.

`GET /api/levels` (any signed-in person):

```json
{ "people": [{ "person": "PersonView", "level": "superowner | owner | null",
               "configured": false }],
  "log": [{ "actor": "PersonView | null", "subject_person": "PersonView | null",
            "subject": "text", "level": "superowner | owner | null", "at": "RFC 3339" }],
  "may_manage": true }
```

`people` lists every `people` row, superowners first, then owners, then everyone else, each by
display name; configured superowners who have not signed in show as `PersonView { id: <entry>,
display_name: <entry>, email: None, avatar: None }` with `configured: true`. The People
dialog lists everyone who has signed in, not only those with a level, since a superowner raises
people from it (section 02 "Superowners and owners"). `log` is newest first, at most 200 entries; `may_manage` is the
viewer's own superowner level.

## Roles (`routes.rs`, `store.rs`)

Every role and level route is `RouteAccess::Handler`, answers 404 `not_found` in solo mode and
409 `{"error":"open_planner","message":"Everyone owns every feature on an open planner."}` on an
open planner, so neither writes rows. Every handler checks through `ctx.access().require(..)` and
answers refusals with `denied_response`.

| Route | Who | Does |
| --- | --- | --- |
| `GET /api/roles?feature=` | `SeeRoles` (everyone) | the roles list below |
| `GET /api/people?q=` | any signed-in person | `records::people::suggest(records, q, 10)`: display name and email (the grant field and plan 3's mention list) |
| `POST /api/roles/set` | `GrantRoles`, or a person lowering their own grant | `{ feature, who, role }` or `{ feature, group, role }` |
| `GET /api/levels`, `POST /api/levels/set` | above | the People dialog |

`POST /api/roles/set` takes exactly one of `who` and `group` (400 `bad_subject` otherwise) and a
`role` of `viewer`, `commenter`, `editor` or `owner`:

- `who` matches a `people` row by id, or by email ignoring case (id only when
  `email_identifies()` is false): the person's `role_grants` row
  is set (`viewer` deletes it). No match: a `pending_grants` row keyed by the lowercased text
  (`viewer` deletes it, which withdraws the grant). A pending grant is listed in the roles list
  and applies when that person first signs in.
- `group` with `owner` is 400 `bad_role`, "A group cannot be made owner."; otherwise the
  `group_grants` row is set (`viewer` deletes it).
- A subject that holds an `owner` grant and is not the actor: 403 `owner_protected`, "Nobody can
  lower another owner.", superowners included (section 02 "Changing roles"). Setting `owner` on
  an owner writes nothing and answers 200.
- A person without `GrantRoles` may only lower their own grant (`who` is themself, the new role
  below their current grant): any other request is `RoleTooLow`. An owner stops being one only
  this way; a feature may then have no owner, and superowners still run it. A role a person holds
  through a group stays when they lower their own grant (the roles list shows the group row).
- Setting a role a subject already holds writes nothing and answers 200.

Every change runs in one `Records::write` transaction with its `role_log` row; the owner check
runs inside that closure. After `write` has returned, in this order:

1. for a person's grant, `hosted::push::to_person(ctx, subject, MembershipChanged(
   MembershipChangedView { feature, role }))` with the person's effective role after the change
   (`ctx.access().role_of_id`), the subject's tabs only;
2. `hosted::push::to_members(ctx, feature, MembersChanged { feature })`, so every open roles list
   refetches and every tab refetches `/api/features` (a group's change reaches the people it
   covers this way);
3. the `on_change` hooks.

All of it happens in the request, well within 5 seconds.

The answer of `GET /api/roles`:

```json
{ "owners": [{ "person": "PersonView" }],
  "grants": [{ "person": "PersonView", "role": "editor" }],
  "groups": [{ "group": "design", "role": "commenter" }],
  "pending": [{ "invitee": "bo@example.com", "role": "editor" }],
  "log": [{ "actor": "PersonView | null", "subject_kind": "person | group", "subject": "text",
            "subject_person": "PersonView | null", "kind": "granted", "role": "editor",
            "at": "RFC 3339" }],
  "may_manage": true, "groups_known": false }
```

`owners` holds the people with an `owner` grant (superowners act as owners without the grant and
are not listed). `grants` is ordered editor then commenter, then by display name. `may_manage` is
`GrantRoles` for the viewer. `groups_known` is true when any `people` row has a non-empty
`groups_json` (the provider has reported at least one group), which shows the group field. People
come from `records::people::get_many`; a subject without a `people` row shows `PersonView { id,
display_name: id, email: None, avatar: None }`. The route carries no presence: the dialog draws it
from `presentPeopleAtom`, which plan 2 fills (Decision 27).

## Hooks (`on_change`, `on_level_change`)

Both keep their hooks in the `Slot` field on `Services`, filling the slot when it is empty, so a
plan that registers before `install` keeps its hook. Hooks run after the change commits, once per
change, under `catch_unwind`:

- `Granted`: a route grant to a subject with no grant (`actor` the granter); the claim of a
  pending grant at first sign-in (`actor` `None`); the creator's owner grant at feature creation
  (`actor` the creator).
- `RoleChanged`: a route change of an existing grant, lowering to viewer included (`role`
  `Viewer`).
- `LevelChange`: every level change, the first sign-in raise included (`actor` `None`).

Pending grants become grants when that person is first seen: `install` registers a hook with
`records::people::on_new_person(ctx, hook)` that, in one transaction, moves every `pending_grants`
row matching the person's id, or their email when they have one and `email_identifies()` is
true, into `role_grants` (keeping the
higher role when a row exists), sets `subject` to the person id on each matching `granted` log row
whose `subject` is the invitee text (no new row), then pushes as above and fires `Granted`.
Claiming is idempotent (a person with no pending row claims nothing), so it is safe to run again.
The same hook runs when an upsert changes a person's email. `after_install` also matches pending
grants against every existing `people` row: a first request admitted while the load still held
the routes (the gate admits before the load hold, so `new_person_seen` can run before `install`
registers the hook), and a restart between the `people` insert and the claim, both leave a person
row with an unclaimed grant that `after_install` claims. Contract
`pending-grant-claimed-after-install` proves it.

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

- `may_create`: `levels::level_of(ctx, person).is_some()` (superowner or owner); an open planner
  -> true. The enforce worker calls it from `server_info` (`HostedView.may_create`) and from
  `check_command` for a `kickoff` start.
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
  row and leaves the restored feature's grants and log as they are. When fulfilled, one
  `Records::write` transaction runs `records::deletion::clear_rows` for the name when rows remain
  (the old grants, log and every other module's rows; `pending_creations` is not a
  `FeatureTable`), inserts the pending person's `owner` grant (log `granted`, actor the creator) and deletes the pending row; after it
  commits, the `on_feature_deleted` hooks and the operator line of `records::clear_feature` run
  (call its hook half, or split `clear_feature` so the transaction can be shared, in your own
  files; `records/deletion.rs` is hosted-core's and stays as merged, so add a `clear_rows_in(tx,
  ..)` variant beside your store code if needed), then the pushes and the `Granted` hook.
  Otherwise the pending row and any existing grant rows stay as they are: a feature that returns
  through git keeps its roles.
- A feature directory with no recorded roles (there before the hosted planner first started,
  arrived through git, or renamed through git) needs no step: it has no owner grant, everyone
  views it and superowners run it (section 02 "Creating a feature"). Nothing sweeps it.

## Wire and web schema

`web/src/plan/api/schema.ts` exports `roleSchema`, `levelSchema`, `personViewSchema` (when
hosted-core did not export one), `rolesViewSchema`, `peopleViewSchema`, `levelsViewSchema`,
`membershipChangedSchema`, `membersChangedSchema`, `levelChangedSchema` and
`featuresViewSchema`; `hosted.level` (nullish) on the server schema; frames `membership_changed {
feature, role }`, `members_changed { feature }` and `level_changed { level: Level | null }`.
Fixtures: `roles.json`, `levels.json`, `membership-changed.json`, `members-changed.json`,
`level-changed.json`, `features-hosted.json`, each read by a Rust round-trip test and a zod test.

`/api/features` in hosted mode carries `role` per feature from `feature_flags(ctx, person,
&name)` (`FeatureFlags { role }`); write the zod schema (`featuresViewSchema`, the solo shape plus
the nullish `role`) and the fixture `features-hosted.json`; the read-path worker tests its Rust
answer against that fixture.

## Test support (`tests/support.rs`)

```rust
pub fn serve_hosted_with(superowner: &str, grants: &[(&str, FeatureRole)]) -> RunningServer;
pub fn post_as_in(server: &RunningServer, person: &str, groups: &[&str], path: &str,
                  content_type: &str, body: &str) -> String;
```

`serve_hosted_with` sets `superowners` to `[superowner]` on `HostedConfig::for_tests(..)`, serves
through `serve_hosted`, sends one `get_as` as the superowner, grants each person the role on the
fixture features `alpha` and `beta` through `post_as(.., "/api/roles/set", "application/json",
..)` as the superowner, then sends one `get_as` request as each grantee so the pending grant
applies. `post_as_in` is `post_as` with `X-Forwarded-Groups` set to the groups joined by `,`.

## Contracts this worker's code must pass

From the plan: `creation-needs-owner-level`, `first-sign-in-becomes-superowner`,
`superowners-setting-read`, `last-superowner-cannot-step-down`, `nobody-lowers-another-owner`,
`grant-applies-at-first-sign-in` (exactly one `granted` log row, its `subject` now bo),
`pending-grant-claimed-after-install`, `restored-feature-keeps-its-roles`,
`membership-hooks-see-committed-change`, `lowering-pushed-to-person`,
`unowned-feature-run-by-superowners`, `group-role-applies-to-members`,
`new-feature-under-old-name-inherits-nothing` (it records the pending creation with
`record_pending`, then writes the kickoff's document and runs a batch; no kickoff is confirmed
through a bridge). Your own tests also cover: `confirm` refused for a person with no level; a
taken name refused with "Pick another name."; the pending row exists before the bridge send; a
failed send removes it (`chat::` tests in `chat/tests.rs` with its existing fake-bridge
`Fixture`); discarding a confirmed kickoff before its vision is written deletes its pending row;
a confirmation whose send fails leaves no pending row; with `email_identifies()` false, a
`plan.superowners` email entry, a grant typed as a signed-in person's email and a pending grant
keyed by an email each match nobody while id entries still match; two people admitted at once on a fresh
store raise exactly one superowner; the operator warning at install with an open raise and none
when `superowners` is set; a levels part reset (reopen with changed SQL) reopens the raise while
`role_grants` rows stay.

## Report

The final routes, wire shapes and fixture names, every hook registration point, and how
`Records::open` ran the `levels` part's `INSERT`.
