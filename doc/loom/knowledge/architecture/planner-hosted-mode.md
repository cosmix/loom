# Planner Hosted Mode

> loom plan --hosted: identity, records, roles, access checks, stop, harness

## Overview

`loom plan --hosted` serves one project to many people behind a sign-in provider, or openly with
nicknames. The flag alone selects the mode (no config key; every hosted flag `requires = "hosted"`).
Code: `plan_server/hosted/` (config, check, identity, access, membership, oplog, push, run),
`plan_server/records/` (SQLite store), `plan_server/operation/` (health, stop). Product contract:
`doc/product/planner-collaboration/section_01.md`, `section_02.md`, `section_09.md`.

## Configuration and startup

- **Keys.** Every operator setting is a `plan.*` key (`user_config/keys_hosted.rs::HOSTED_KEYS`):
  `[plan]` in the user file, `[planning]` in `.loom/work/config.toml`, project over user key by key,
  and a file beats a flag. `plan.repository` is read from the user file only. Lists are
  comma-separated strings; empty means unset. Defaults are in `user_config/plan_hosted.rs`. The
  dashboard's configuration dialog omits these keys; `loom config --project` writes the project file.
- **Solo reads some of them too:** `plan.web_fetch_mode`/`plan.web_fetch_hosts`,
  `plan.summaries_auto` and `plan.claude_turns`.
- **Check.** `hosted::check` reads both raw files and reports every problem at once, one line each.
- **Launch.** `hosted::run::run_hosted`: check, runtime directory, planner lock,
  `launch::start_hosted`, stop handler, lock record (no token), `OpEvent::Start`, serve. The listener
  binds all interfaces on 7272 and walks up unless the port is set.
- **Runtime directory.** `plan.runtime_dir` stands in for the loom user directory
  (`<dir>/plan/<project key>`), so planning sessions' read denial of `<dir>/plan` covers it
  (`plan_session/sandbox/reads.rs::read_denies`). `check` refuses a repository inside `<dir>/plan`
  and the reverse. `acquire_ownership` holds the default directory's lock as well.

## Identity gate and modes

`identity::IdentityGate::admit` checks in order: `Host` against a pinned `plan.public_url` (trusted
`X-Forwarded-Host` first), `Origin` on POST and WebSocket upgrades, then the identity.

- **Open** (no provider): cookie `loom_plan_visitor_<port>` (a year, `Secure` when the pinned URL is
  https; 32 hex digits). The person id is `nick:` plus 64 hex digits of HMAC-SHA256(cookie) under a
  per-server key (`hosted/identity/open.rs` `person_id`; key in the records part `open_identity`,
  table `open_identity_key`, minted once with `INSERT OR IGNORE`), so a public id never reveals or
  passes as the bearer cookie ([mistake](../mistakes/hosted-foundation-delivery.md#the-open-planners-public-person-id-embedded-the-session-cookie)).
  Nickname on the `people` row. Everyone is an owner of every feature. `/api/people` serves every
  mode: an empty list in solo, 401 with a provider and no signed-in person, else the `people` table.
- **Assertion** (`pomerium` by default): a JWT in the assertion header, ES256, RS256 or EdDSA,
  `exp` required, `aud` the public origin's host (Pomerium: `iss` too); keys from a JWKS URL or file,
  refetched on an unknown `kid` and reloaded after 10 minutes. With neither a pin nor trusted
  proxies the audience comes from the client's `Host`, so start warns.
- **Headers**: accepted only from `plan.trusted_proxies` when set (an empty list trusts every peer
  and start warns); a configured identity header sent twice refuses (`duplicate_header`).
  `X-Forwarded-Proto`/`Host` follow the same trust rule; RFC 7239 `Forwarded` is ignored.
- **`entra-app-proxy`**: headers mode only, trusted proxies required, and an email never identifies
  a person (`HostedConfig::email_identifies()`), because a header Entra is not configured to set may
  arrive from the client.

Default field names per kind: `hosted/check/provider.rs::identity_fields`. Sign-out defaults:
`IdentityGate::sign_out_url`; Authelia has none and needs `plan.sign_out_url`.

**Open nicknames on live sockets.** A socket's `ConnCtx.person` is the profile read at the upgrade, which on an open planner is stale: a first visit's socket opens before its nickname is picked, and a socket outlives every rename. `with_current_profile` (`hosted/admit.rs`) gives each WebSocket text message the stored profile (`ws/dispatch.rs`); a provider's profile comes from the upgrade's headers and stays as admitted. A presence `here` re-reads the stored profile under the delivery lock (`live/presence/service.rs`), and the nickname route calls presence's and the rooms' `profile_changed`. Lock order: the delivery lock, then the records mutex; the nickname save drops the records mutex before `profile_changed` takes the delivery lock, so the two never invert. An unnamed person is labelled `Unnamed` ([presence](planner-presence-and-people.md#people-ui)).

**Unique open nicknames.** Among open visitors (`nick:` person rows) a nickname is unique (`records/nicknames.rs`): a saved name whose `name_key` (the roster's case and padding folding, `live::name_key`) another row holds is stored with the next free number ("Dana 2"), a number typed onto a held name counts on from it, and the base is shortened, never the number, to keep 32 characters. The visitor's own row is excluded, so a rename to the name already held changes nothing and frees the old name. The check and the write are one records transaction (`save_nickname`), so two simultaneous saves of one name get different names. `POST /api/nickname` answers with the stored name and calls both `profile_changed` paths with it. `GET /api/nickname?name=` (open planners only, any visitor) answers `{ name }`, what a save would store now, so the dialog can preview it; a provider planner answers 404 for both. Names from a provider are never numbered.

**Admission** (`hosted/admit.rs`): assets pass the Host check only; a refused page `GET` gets an HTML
"You are not signed in." and `/api/*` or `/ws` get 401 JSON `not_signed_in`. The person row is
upserted at most once a minute unless the profile changed. Request heads may be 64 KiB (16 KiB in
solo), the page policy allows `https:` images for avatars, and `/api/me` is polled every 2 minutes.

**Leases** (providers only): each admitted request renews (person, browser); the 1 s tick closes the
sockets of a lease older than 5 minutes (`push::close_stale`). Open sockets cannot renew, since a
proxy checks a socket only when it opens.

## Records store

`records.sqlite` in the runtime directory: bundled SQLite, WAL, mode 0600, symlinks refused
(`SQLITE_OPEN_NOFOLLOW` plus an `lstat`), one connection behind a mutex. `Records::read`/`write`
take closures; `write` rolls back on `Err`.

- **Parts.** `records::schema::all_parts()` lists `people`, `roles`, `levels`, `live_offline_receipts`, `live_versions` and the four [collaboration parts](planner-rooms-and-reviews.md#module-map-and-records) (rooms, comments, reviews, inbox). No migrations: a part
  whose hash (name and SQL) changed, or that is no longer listed, is dropped and recreated, others
  keep their rows. Before any drop the whole database is copied to `records.sqlite.<UTC>.old`; a
  failed copy stops the start. Parts never reference each other's tables. `OpEvent::Start` names the
  reset parts and the copy.
- **Solo store.** A solo planner opens the same schema, every part, at `<runtime directory>/solo/records.sqlite` ([rooms on a solo planner](planner-rooms-and-reviews.md#rooms-on-a-solo-planner)); `Records::of(ctx)` stays hosted-only.
- **Missing features.** Nothing is deleted when a feature's directory leaves the checkout:
  `ctx.access()` treats it as never having existed (one answer, "No feature here."). Rows are cleared
  only when a new feature takes the name (`records::deletion::clear_feature`, called from creation),
  over each part's `FeatureTable`s; `on_feature_deleted` hooks run after commit.

## Levels and roles

- **Levels** (planner-wide, `membership/levels.rs`): superowner, owner or none. `plan.superowners`
  names ids or emails (ids only under Entra; an entry that cannot match is warned at start). While
  the first raise is open, the first admitted request raises that person (`level_of`); setting
  `plan.superowners` closes it for good. A superowner steps down only while another exists, nobody
  lowers another, and a configured one cannot step down in the app (409). Only people who have signed
  in can be given a level.
- **Roles** (per feature): `Viewer < Commenter < Editor < Owner`. Only grants are stored
  (`role_grants`, `group_grants` for commenter and editor, `pending_grants` for people not yet seen);
  viewer is the absence of a grant, so lowering to viewer deletes the row. Effective role is the
  highest of the person's and their groups' grants; superowners are owners everywhere.
  `POST /api/roles/set` grants, changes and lowers; nobody lowers another owner. There is no
  removal or last-owner rule: superowners run an ownerless feature.
- **Log.** A claimed pending grant keeps its one `role_log` row, whose `subject` becomes the person
  id (`invitee` keeps the typed text).
- **Creation** (`membership/creation.rs`): only a superowner or owner (`may_create`). Confirming a
  kickoff records a pending creation (1 hour). It is fulfilled when the kickoff's own document
  appears uncommitted (absent from `HEAD`), making the creator sole owner and clearing old records;
  a committed arrival counts as a restore and keeps the old roles.
- **Standalone plans**: superowners and owners act as `Owner` there, others as viewers, and
  `GrantRoles` is refused. On an open planner everyone is `Owner` of them, grants included.
- **Hooks.** `membership::on_change` and `levels::on_level_change` run once per committed change.

## Access checks

- **Routes.** `RouteSpec.access: RouteAccess` is `Open`, `Feature { action, from }`, `Handler` or
  `SoloOnly`. `SoloOnly` (for example `POST /api/summaries/auto`) is refused before
  the body check, and `install_all` installs neither `pressure` nor `run`. `permits(role, action, own)` (`access/table.rs`) is section 02's table as an
  exhaustive match.
- **`ctx.access()`** (`access/enforce.rs::AccessCheck`): `require`, `require_id` (stored groups),
  `role_of`, `visible`. In solo everything passes. One `AccessCheck` caches one person's grants.
- **Commands.** `access/commands.rs::check_command` runs first in `ws/dispatch.rs` when hosted, one
  match over every client command. `Suggest` and `SuggestionAnswer` are refused. A room command takes its target from the `chats` row of its chat id, never from a running chat; comment, review and inbox write routes are `RouteAccess::Handler`, which loads the row and takes the feature and authorship from it. Confirming a
  kickoff of either size needs `may_create`; an idle upload needs `may_create` or editor on some
  feature.
- **Chat sessions.** The pending-and-starter rule lives once in `chat/access.rs::SessionAccess`.
  What a session may write is a separate layer: [write grant](planning-session-sandbox.md#hosted-write-grant).
  What it may read is not limited by feature.
- **Frames.** Every hub send filters per recipient by `access/frames.rs::scope_of`, an exhaustive
  match over `PlanMessage`; a new variant does not compile without a scope. `Direct` frames go only
  through `send_to_conn`/`push::to_person`. Chat, session, background and command-list frames delegate to
  `plan_server/chat/scope.rs`, which scopes a room frame by its chat row and a non-room session
  frame by that session's record. The hub never calls `ctx.access()`
  under its connection lock.
- **Push.** `push::to_person` and `to_members` (every signed-in connection, while the feature
  exists). Role changes send `membership_changed` to the person and `members_changed` to open views
  of the feature; level changes send `level_changed`.

## What hosted mode refuses and changes

- No authoring holder: `acts_as_holder` is true for everyone.
- Read-only means Claude is unavailable: documents stay editable, `refuse_claude` blocks chat starts,
  sends and kickoff confirm or continue with a fixed message; prerequisite detail goes to the
  operator log only.
- `plan.sandbox` off refuses hosted authoring sessions.
- Run and pressure-test offers are hidden; web fetch settings and the summary switch are read-only.
- Input a bridge restart returns is ignored: queued room messages are records.
- No limit on live sessions that are no room (a solo planner holds one).
- No Save button: documents are edited live and written by the server
  ([live collaboration](planner-live-collaboration.md)); `POST /api/save` remains and goes through
  `LiveDocs::save_as`.

## Operator log

One JSON object per line on stdout (`hosted/oplog.rs::OpEvent`: `start`, `warning`, `ready`,
`refused`, `stopping`, `stopped`, `note`, `turn_started`, `turn_ended`). `lifecycle` lines keep only the text before the first
`": "`, so a call site puts fixed text before its first colon and no document or chat text reaches
the log. The turn events carry person id, feature, chat id,
times and outcome (`collab/rooms/oplog.rs`).

## Stop sequence and health

- `GET /healthz` is 200 while the process serves; `/readyz` is 200 once loaded, 503 while loading,
  failed or stopping. Both answer before admission.
- The steps are in [Shutdown](plan-server.md#shutdown). On the first signal hosted mode arms
  `operation::deadline` (25 s), then runs `abort_all` for at most 3 s and exits 0; it is disarmed only
  after `server.stop()` and cleanup return. It is armed by the signal handler, never by
  `begin_shutdown`, because a test calling that would have its process exit green.
- Production hooks use `register`, so they sit in `FinishTurns`, except the live writer, which
  `live/mod.rs` registers under the budgeted `WritePendingText` step.
- `chat/dispatch.rs::start` calls `refuse_if_stopping` first, so a stopping planner answers a start
  with the restart message.
- A turn ended by the drain carries `EndCause::Draining`.

## Web app

`web/src/plan/hosted/` (signed-out screen, nickname dialog, identity refresh) and
`web/src/plan/members/` (Roles dialog, People dialog); header placement in
[Header and dock](planner-web-shell.md#header-and-dock). When hosted, `canAuthorAtom` comes from the person's role and the
stopping state, never from `read_only`. Editor drafts are keyed by person id first. `members/presence.ts::presentPeopleAtom` is an
empty set that draws "Here now" once something writes it.

## Testing

- In-crate: `plan_server/tests/support.rs` (`serve_hosted`, `serve_hosted_with(superowner, grants)`,
  `get_as`, `post_as`, `post_as_in`, `connect_ws_as`). The save route requires
  `text/plain; charset=utf-8`.
- A WebSocket upgrade answers before the hub registers the tab: read `hello` before committing a
  change whose push the test expects.
- To see chat role checks, call `chat::install_with(ctx, host, guidance, overrides)` before
  `routes::install_all` inside the `Launch.install` closure (slots are first-wins); the default chat
  install has no `claude` binary and refuses before guidance.
- `user_config::redirect_user_config` is thread-local, so a user-file write is not visible to a
  request served over HTTP on a worker thread; call the handler in process.
- `prereq::ReadOnly::detect(sandbox)` takes the sandbox switch. `oplog` has no test capture.
- Journeys: `scripts/hosted-journeys.sh [--only <name>]... <loom-binary> <out-dir>`,
  `web/scripts/hosted/harness.mjs` (`startHosted({ identity, claude, config })`), CI job
  "Hosted journeys". A built `loom plan --hosted` cannot start where `/tmp` is read-only (agent
  sandboxes): the save lock directory is fixed under `/tmp`. Probe hosted HTTP through the lib tests
  there.
