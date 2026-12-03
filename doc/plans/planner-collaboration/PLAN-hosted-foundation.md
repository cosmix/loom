# PLAN: Hosted Foundation

Implements: section_01, section_02, section_09#what-a-hosted-planner-does, section_09#the-repository, section_09#operating-the-process, section_09#stopping, section_09#restart-and-recovery, section_09#records-and-retention, section_09#security-in-operation, section_09#left-to-the-hosting-environment

Settled: c354c0e98123 stub 7a0e8f4265ec upstream 149734a21006

## Overview

This plan delivers hosted mode of `loom plan`: `loom plan --hosted` behind an organisation's
sign-in provider (or open, with nicknames), a person on every request and WebSocket, the SQLite
records store, per-feature membership and roles enforced on every route, command, frame and read
path, and the operation a container platform expects (health checks, an operator log, an ordered
SIGTERM stop, restart and recovery). It is plan 1 of the
[planner-collaboration metaplan](index.md#1-hosted-foundation-plan-hosted-foundationmd); plans 2
(`plan/hosted-live-collaboration`) and 3 (`plan/hosted-rooms-and-reviews`) build on its identity,
records store, role check, push path, stop sequence and test harness.

Product contract: [section 01](../../product/planner-collaboration/section_01.md),
[section 02](../../product/planner-collaboration/section_02.md) and the operating parts of
[section 09](../../product/planner-collaboration/section_09.md). Solo mode stays as it is apart
from losing its Share control and keeping its web fetch policy (Decision 19) and its automatic
summary rebuild switch (Decision 26) in loom's configuration.

## Scope

In scope: everything the metaplan's entry "1. Hosted foundation" lists: mode and configuration,
identity (signed assertion, trusted headers, open planner, not-signed-in screen, sign-out, closing
live connections within 5 minutes), the records store with people, memberships and the membership
log, membership and roles (creation, feature creators, default owner, Members control, invitations,
role changes, removal, leaving, last owner, possibly orphaned, Take ownership, changes reaching
open views within 5 seconds, the per-feature check on every route and WebSocket command, read paths
filtered by membership), operation (health checks, operator log, SIGTERM sequence, refused
execution, repository rules, runtime directory, read-only banner, reconnect after restart) and the
hosted test harness with its sign-in, open-planner, membership and role journeys.

Not in scope: live co-editing, presence, versions and the write path the SIGTERM step calls (plan
2); chat rooms, concurrent sessions, the turn cap, comments, reviews, settle and commit authorship,
the inbox (plan 3). Section 09's restart rules for live text and chats are completed by plans 2 and
3; this plan gives them the stop step and the reconnect. The presence mark in the members list
is drawn by this plan's dialog from `presentPeopleAtom` and filled by plan 2 (Decision 27).

Intended, not built: a per-session read fence. A hosted chat's Claude session reads the whole
checkout (`SessionScope::Open` names no feature, the session's read denials in
`plan_session/sandbox/reads.rs` name no feature directory, and git objects stay readable), so a
member of one feature can have Claude quote another feature's documents into a chat. The owner
confirmed this is acceptable because features are not secret from each other: membership governs
the planner's screens and addresses, and is not a confidentiality boundary
([section 09](../../product/planner-collaboration/section_09.md#claude-sessions)). No stage limits
what a session reads by feature.

## Decisions

Technical choices this plan makes; each is binding on the stages.

1. **Where hosted code lives.** `loom/src/plan_server/hosted/` (config, check, identity, access,
   oplog, push, and membership from stage 2), `loom/src/plan_server/records/` (the store) and
   `loom/src/plan_server/operation/` (health, stop deadline): the planner server's own module
   tree, since nothing outside `plan_server` needs these.
2. **Mode chosen by the flag only.** `--hosted` selects hosted mode; there is no config key for the
   mode, and every hosted flag `requires = "hosted"`, so a solo command line cannot half-enable it
   (section 01: a mode guessed from the setup could drop sign-in).
3. **Every operator-controlled setting is a `plan.*` key in loom's configuration**, beside all
   other loom configuration. The user file `~/.loom/config.toml` holds them in table `[plan]`;
   the project file `.loom/work/config.toml` holds them in table `[planning]`
   (`user_config/workspace.rs::workspace_table` maps registry section `plan` to `planning`).
   `PlanConfig` (`loom/src/fs/work_dir/config_sections/plan_config.rs`, `deny_unknown_fields`)
   gains one field per new key, so a `[planning]` table holding them stays readable. The project
   file is read key by key over the user file, and a file beats a flag (section 01). A checkout
   without `.loom/work` has an empty project tier (`loom config --project` there fails with one
   clear line), and `plan.repository` is read from the user file only (`PlanServeArgs` has no
   repository flag). Nothing an operator controls lives anywhere else.
   The new `KeySpec`s live in `loom/src/user_config/keys_hosted.rs`; `KEYS` stays a `const` slice
   (the editor reads it in a `const fn`) and `keys.rs` stays under 400 lines. Lists are
   comma-separated string keys, with no new list value kind; an empty string means unset.
   The keys are viewed and changed with `loom config` (its editor and its command line). The
   dashboard's configuration dialog (`commands/status/web/config_api/entries.rs`) leaves out the
   keys of `keys_hosted.rs`: operator keys are set with `loom config` only. The command line
   (`loom config -k`, `--list`, `--print`), which today reads and writes only
   `~/.loom/config.toml`, gains `--project` to read or write the project's file. Its reads
   without it resolve both files: `-k` prints the bare effective value (project file over user
   file; scripts read it, and `config` is one of `main.rs`'s `MACHINE_PROTOCOL_COMMANDS`),
   `--list` names the file each value comes from, and `--print` merges the project tier per key
   through `Workspace::value_of`. Scoped access is
   `user_config::ConfigScope { User, Project }`, `user_config::set_scoped(base, scope, spec,
   value)` and `user_config::source_of(base, spec)`, where `base` is the planner root (the git
   top level), never the current directory; the two existing `Scope { User, Project }` enums
   (the editor's `state/scope.rs`, `config_api.rs`) become `ConfigScope` where their derives
   allow. `check()` reads the raw TOML of both files and validates key by key
   (`ConfigValue::from_toml_value`), so one call reports every problem; it never uses a loader
   that stops at the first error or falls back to defaults.
   Apart from the web fetch keys (Decision 19), the keys apply only in hosted mode; solo's flags
   and defaults do not change.
4. **Signed assertions** are verified with the `jsonwebtoken` crate on its `aws_lc_rs` backend
   (aws-lc-rs is already in `Cargo.lock` through `reqwest`), algorithms `ES256`, `RS256`, `EdDSA`
   only, `exp` required with 60 s leeway, `aud` must contain the public origin's host. For
   `pomerium` (the one assertion provider) `iss` must also equal that host name: Pomerium's
   identity guide requires both claims to match the route's domain, so a token minted for another
   route of the same Pomerium is refused even when its audience list is wide. Keys come
   from a JWKS URL (the existing blocking `reqwest` client) or a file, refetched at most once a
   minute on an unknown `kid`, and the source (URL or file) is also reloaded when the cached set
   is older than 10 minutes (on the next verification, off the request path when a refetch is already
   running), so a key the provider retired stops admitting within 10 minutes. It is the most used Rust JWT crate, MIT-licensed, and brings no new
   crypto stack. The audience is the public origin's host name without a port. One `Validation`
   is built per key family (ES256, RS256, EdDSA), each with an admitting unit test; whether the
   crate accepts mixed families in one `Validation`, the name of its aws-lc feature and EdDSA
   through a JWK were not checked at plan time, so the worker reads the installed crate source
   first.
5. **Trusted headers** are accepted only from `--trusted-proxy` addresses when the list is set,
   and from anyone with section 01's start warning when it is not; forwarded scheme and host
   (`X-Forwarded-Proto`, `X-Forwarded-Host`) follow the same trust rule. Only that pair is read,
   since every named provider sends them; RFC 7239 `Forwarded` is ignored. An IPv4-mapped peer
   (`::ffff:a.b.c.d`, from a dual-stack listener) is normalised before it is matched.
6. **The open planner's identity** is a server-minted 128-bit cookie `loom_plan_person_<port>`
   (`SameSite=Lax`, a year) with person id `nick:<hex>`, its nickname kept on the `people` row so it
   survives restarts.
7. **Closing connections within 5 minutes of the provider's session ending.** The server keeps an
   identity lease per person and browser, renewed by every request the provider vouches for; the
   web app calls `GET /api/me` every 2 minutes; the 1 s tick (`hosted::push::close_stale`) closes
   the WebSocket connections of each browser whose lease is older than 5 minutes, after a
   `signed_out` frame (`IdentityLeases::expired` returns person and browser pairs;
   `PlanHub::close_person_browser` closes only that browser's connections bound to that person).
   A second browser of the same person renewing its own lease never keeps the first alive, and
   when one browser changes account (ada signs out at the provider, bo signs in), bo's requests
   renew (bo, browser) only, so the sockets that opened as ada close within 5 minutes while bo's
   stay. A one-shot minted browser id gets no
   lease. Leases apply only when a provider is configured; the open planner has none. The planner
   cannot ask the provider directly, and a request through the proxy is the provider's own answer.
   Messages on an open WebSocket never pass the provider's check (proxies check a socket only when
   it opens), so the socket cannot renew the lease; reopening it on a timer was rejected because
   every reopen re-syncs open documents and re-announces presence. (Decided with the user.)
8. **Request heads up to 64 KiB in hosted mode** (16 KiB stays for solo and the dashboard), since
   proxies forward their own session cookies, often several 4 KiB chunks. Both the head peek and
   `web_server::http::read_head` take the limit.
9. **One SQLite database, `records.sqlite`, in the runtime directory**, through `rusqlite` with
   its bundled SQLite (metaplan decision), WAL, one connection behind a mutex, file mode 0600, a
   symlinked file refused. Other modules add tables through `records::schema::all_parts()`, one
   line per module. There are no migrations (project `CLAUDE.md`); a schema change resets only the
   part it touches. Each part's hash (of its name and SQL) and the tables its SQL created are
   stored in the database. At start, a part whose hash differs, or a stored part no longer listed,
   has its tables dropped and is created afresh; a new part is created; unchanged parts keep their
   rows, so an upgrade that adds chat tables keeps memberships. The part diff is computed outside
   any transaction; when a drop is needed the store first writes a copy of the whole database
   (`VACUUM INTO` a bound parameter naming `records.sqlite.<UTC timestamp>.old`, a name that does
   not exist yet), sets the copy to mode 0600, then opens the transaction. A copy that fails
   ends the open with an error before any drop: the rows and `meta` stay as they were and the
   planner does not start. All of it runs after `run_hosted` holds the planner lock, so no second
   process opens the store meanwhile. `OpEvent::Start` carries `records_reset` (the reset part
   names) and `records_backup` (the copy's absolute path, or null). Tables whose name starts with `sqlite_` are never listed for a
   part. Parts never reference another part's tables (no cross-part foreign keys), so each can be
   reset alone. Memberships are their own part, since losing them locks people out of every
   feature: the planner's database is the only place they are kept, and the sign-in provider
   cannot rebuild them. `Records::read` and `Records::write` take closures returning
   `Result<T, E>` with `E: Into<anyhow::Error>`; `write` rolls back on any `Err`.
   The runtime directory is solo's `<loom user dir>/plan/<project key>`. `plan.runtime_dir`
   names a directory that stands in for the loom user directory: the runtime directory is then
   `planning::runtime::runtime_paths_under(<dir>, root)`, that is `<dir>/plan/<project key>`, so
   `records.sqlite` and its `.old` copies fall under the planning sessions' read denial of
   `<dir>/plan`. `check()` refuses a repository inside `<dir>/plan`.
10. **A missing feature's records are hidden, and cleared only when its name is reused**
    (section 02, "Deleting a feature"). Nothing is deleted when a feature's directory leaves the
    checkout: `ctx.access()` treats a feature with no directory as one nobody belongs to, so every
    read path, frame and route already hides it, and its rows return with the directory.
    `records::deletion::clear_rows(records, parts, feature)` deletes the rows of every
    `FeatureTable` for that name in one transaction; `records::clear_feature(ctx, name)` calls it,
    then runs the `records::on_feature_deleted` hooks (plan 2's hidden refs) and logs a line. Its
    only caller is feature creation, when a new feature's directory appears with a pending
    creation under a name that still has records (Decision 14). Modules list their feature-keyed
    tables in their `SchemaPart`. The hooks of `on_feature_deleted` and `people::on_new_person`
    are kept inside `Records` (reached through `Records::of(ctx)`; registering in solo mode does
    nothing); the `name` argument labels the warning logged when a hook panics, and registering a
    name again replaces the earlier hook.
11. **Every route declares its access.** `RouteSpec` gains `access: RouteAccess` (`Open`,
    `Feature { action, from }`, `Handler`, `SoloOnly`); a test fails any route without one, and
    `permits(role, action, own)` encodes section 02's table row for row with an exhaustive match.
    `RouteAccess` and `TargetFrom` derive `Clone, Copy, Debug, PartialEq, Eq`. `TargetFrom` has
    `Query`, `DocQuery` (a path relative to `doc/`, joined once by `check_relpath_syntax`),
    `RepoDocQuery` (a repository-relative path, used by `/api/at-commit`) and `PathTail`.
    `GET /api/kickoffs` and `GET /api/kickoffs/<id>` are `Handler` (a person sees their own
    kickoffs); summary `auto` is `SoloOnly`; summary rebuild, `release` and `answer` need
    `EditDocuments` on the summary's feature. `SoloOnly` is refused before the body check. In
    hosted mode `routes::install_all` installs neither `pressure` nor `run`, and assets
    (`/assets/*`, `/fonts/*`, root files) are served without identity after the Host check.
    Solo ignores `access`; hosted ignores the authoring `role` (no holder in hosted mode; the solo
    holder code is left to solo mode, per the vision's planning note). Every direct
    `authoring().is_holder` site a hosted request reaches goes through
    `PlanContext::acts_as_holder(browser)`, true for everyone in hosted mode, or is refused before
    it (the gate brief lists each site).
12. **Frames are filtered at the hub.** In hosted mode every hub send (`broadcast`,
    `send_to_browser`, `send_to_others`, `send_to_holder`, `send_to_conn`) and `open_frames`
    check each recipient against `hosted::access::frames::scope_of(ctx, msg)`, an exhaustive match
    over `PlanMessage` returning `FrameScope::{All, Feature, Doc, Paths, Person, PerConnection,
    Direct}`; lists are rewritten per receiver in `filter_for` and in `hello`, and
    `checklist_of` stays unfiltered. A `Direct` frame is delivered only through `send_to_conn`
    and `hosted::push::to_person`; handed to a broadcast it reaches nobody and logs a note. Chat
    frames take the scope of the session's feature (through the bridge); a session with no
    feature and no plan, or whose feature has a pending creation by its starter, is scoped to the
    starter's `PersonId`, which `ChatState` records. A chat delta carries no session id
    (`ChatDelta::ItemAdded { turn_id, item }`); its scope is the running chat's, read at send
    time. That is exact because the bridge's chat subscriber (`chat/publish.rs::delta`) records
    each `ChatDelta::Session` view and then broadcasts, on the one thread that publishes every
    delta of the stream, so each delta is filtered by the Session delta that preceded it. Plan 3's
    concurrent sessions break that premise: it must give its chat frames a session id and scope
    them by it (blocking note for `PLAN-hosted-rooms-and-reviews.md`, stage `chat-rooms`). The hub never calls `ctx.access()` while
    holding its connection lock: it collects recipients under the lock and filters outside it.
    Membership changes use two frames: `membership_changed` (`Direct`, to the subject only) and
    `members_changed` (`Feature`, to the feature's members); the subject also gets a freshly
    filtered `checklist` and `tree_changed` (`hosted::push::refresh_person`). A new variant cannot
    compile without a scope.
13. **"Not a member" and "no such feature" are one answer**: the same status, body and page.
    Take ownership refused for any reason (missing, hidden, not orphaned, not entitled) gives the
    same answer.
14. **Feature creation** records a pending creation at kickoff confirmation, before the bridge
    send, keyed by the kickoff's session id (`pending_creations.kickoff`); a failed send, or a
    confirmation that rolls back, removes it, and discarding or setting aside that kickoff
    removes the row of that session. A pending row is fulfilled only by a batch that adds the
    kickoff's own document (`scope::kickoff_target(size, name).document`) while no document
    carried that name in the previous project snapshot and the document is not in `HEAD`'s tree
    (`git cat-file -e HEAD:<path>` fails): a kickoff writes a new, uncommitted vision, while a
    feature restored by a checkout or a branch switch arrives committed. A restored feature
    deletes the pending row and keeps its old members and log. When fulfilled, any records left under the name by an
    earlier, missing feature are then cleared (Decision 10) and the pending creator becomes its
    only owner, in one `Records::write` transaction that also deletes the pending row (the
    `on_feature_deleted` hooks run after it commits). Otherwise the row and the existing
    membership rows stay as they are. Rows expire after 1 hour. A name is taken
    when `project.tree.feature_names()` (`DocTree::feature_names`) contains it. A directory that appears with no pending creation
    and no membership goes to the default owner, else nobody (the feature stays invisible). The
    kickoff writes the vision after confirmation, so membership cannot be granted to a directory
    that does not exist yet. Every join fires exactly one `membership::on_change` event
    (`Invited`, or `TookOwnership` for taking ownership), and the default-owner sweep runs once
    after every module's `install` and then on each batch.
15. **Possibly orphaned is computed per request**, never stored, from each owner's age
    `max(people.last_seen, memberships.added_at)`, so it clears the moment an owner is seen and a
    default owner who has not signed in yet is not orphaned on day 0. `last_seen` is updated at
    most once a minute per person; a request whose provider profile (display name, email,
    avatar, groups) differs from the last one written is upserted at once, so a change at the
    provider shows on the next request (section 01). A missing feature is never possibly
    orphaned.
16. **Operator log** is one JSON object per line on stdout (`ts`, `event`, fixed fields). In
    hosted mode `lifecycle::line` and `lifecycle::print_lines` go through
    `lifecycle::hosted_note(text) -> OpEvent`, which keeps only the text before the first `": "`;
    every call site puts a fixed text before its first colon (the config worker reads each site
    and rewrites any whose variable part, such as a chat name, a path or an error, comes first).
    Container log tools parse JSON lines, and no event carries document or chat text.
17. **Stop sequence.** `Shutdown` runs ordered steps (`Announce`, `RefuseNew`, `WritePendingText`,
    `FinishTurns`); existing hooks are `FinishTurns`. `Announce` and `RefuseNew` have 2 s each,
    `WritePendingText` 8 s, `FinishTurns` the rest; a step over budget is abandoned with an
    `OpEvent::Warning` and the next step starts. Every step's hooks count as draining from the
    start, so the join returns only after `FinishTurns`; a hook registered during the stop runs
    with the step it names, or at once when that step is over. Hosted mode exits at most 28 s
    after the first SIGTERM: at `operation::deadline::HOSTED_DEADLINE` (25 s) the timer runs
    `abort_all` on a helper thread, waits at most 3 s, then exits with status 0. The deadline
    is armed when the first SIGTERM arrives and disarmed (its `finished` flag set) only after
    `server.stop()` and the last cleanup have returned, so a worker disposal that hangs after
    the drains still ends at the deadline. Solo arms
    no deadline. A second signal exits at once, as today. Ends caused by the drain carry
    `EndCause::Draining`. Hosted refusals while stopping read "The planner is restarting"
    (`PlanContext::refuse_if_stopping`); the stopping flag does not refuse WebSocket document
    updates, and a component with its own worker thread keeps running until the process exits.
18. **Hosted read-only means Claude is unavailable**; documents stay editable: saves,
    settles, membership and reading continue; Claude-bound commands (starting a chat, sending to
    Claude, confirming or continuing a kickoff) are refused through `PlanContext::refuse_claude`
    with "Claude is not available on this planner. Contact your administrator." The hosted
    `ServerInfo.read_only` stays a list of `MissingPrereq`: when read-only it holds one entry,
    `PrereqKind::Claude` with that message and an empty `fix`, else it is empty; prerequisite
    detail goes to the operator log only. Hosted `require_authoring` refuses only
    `Take::TakeIfFree` while stopping and never for read-only. In the web app `canAuthorAtom` ignores
    `read_only` when `server.hosted` is set; controls that address Claude keep their own
    read-only check.
19. **The web fetch policy and its hosts are `plan.web_fetch_mode` and `plan.web_fetch_hosts` in
    both modes**, per Decision 3. Solo's `web-fetch.json` in the runtime directory is no longer
    read or written, with no migration (project `CLAUDE.md`); a solo planner starts from the keys'
    defaults. In solo mode, Settings (`POST /api/web-fetch`) and chat's "Always allow" save the
    policy as a whole: both keys go to one file in one write,
    `user_config::set_scoped_all(base, scope, &[(mode spec, mode), (hosts spec, hosts)])`, which
    reads that file, sets every entry and replaces the file atomically (a temporary file in the
    same directory, then a rename), so a failed save leaves both keys as they were and the
    policy is not applied. `base` is the served repository's root (`ctx.root()`). The file is the
    project file when either key is set there (`user_config::source_of`) or when
    `.loom/work/config.toml` exists, else `~/.loom/config.toml`; when the user file holds one key
    and the project file is chosen, the project file then holds both, so the effective policy is
    the one saved. The policy is read at start;
    a Settings save reads the file again before writing; an edit made with `loom config` while
    the planner runs applies at restart, and a save made after it writes the whole policy the
    browser sent on the planner's own revision (the in-memory revision guards two browsers, not
    the file). In hosted mode both are refused ("Always allow" with
    "Set by your operator.", checked first) and Settings shows the keys read-only, "Set by your
    operator". Planning sessions still cannot write either configuration file (the sandbox's
    control-surface rules), so a session cannot widen its own fetch rights.
20. **The harness kit is built in the first stage** with its sign-in and open-planner journeys,
    so the membership and operation stages add their journeys in parallel. Membership's journeys
    need the kit merged first, so the kit is in the first stage and the journeys spread over the
    three stages.
    Journeys run in a CI job "Hosted journeys" and from each stage session's shell; they are not
    acceptance criteria, because a stage's confined criteria cannot drive Chrome (precedent:
    `scripts/plan-journeys.sh`).
21. **The parallel stages do not commit `web/dist`**; they build it locally for their journeys and
    restore it before committing, and integration-verify rebuilds and commits it once, since two
    stages committing rebuilt bundles would conflict on merge. A journey run builds in this order:
    `cd web && bun run build`, `cd loom && cargo build` (the binary embeds `web/dist`), the
    journey script, then restore `web/dist` where the stage does not commit it. The orchestrator
    builds `web/dist`, never a worker.
22. **No extension map.** `PlanContext` holds no map of per-plan state: `plan_server/services.rs` holds one
    typed `Slot<T>` field per service. `membership::on_change` keeps its hooks in a `Slot` field
    on `Services`; a later plan keeps its per-context state in its own `Slot<T>` field there.
23. **Hosted launch.** `launch::start_hosted(config: Arc<HostedConfig>, runtime: RuntimePaths,
    ownership: Arc<lock::Ownership>, read_only: CheckReadOnly) -> Result<RunningServer>` is built
    on `start_owned` (`Launch` gains the mode and the runtime paths; `PlanContext::unloaded` takes
    the runtime instead of computing it). `hosted::run::run_hosted(args)`, called from
    `plan_server::run` when `--hosted` is set, runs `check`, creates the runtime directory,
    acquires the lock, calls `start_hosted`, installs the stop handler, publishes the lock record,
    emits `OpEvent::Start`, then serves. A hosted lock record has no token
    (`Ownership::publish(url, token: Option<&str>)`), and `startup::already_running_lines` prints
    the pid and URL for it. The save lock lives under `/tmp` (`fs/locking.rs`), so `check()`
    reports a problem when that directory cannot be created or written. In-crate tests start a
    hosted server with `tests::support::serve_hosted(HostedConfig::for_tests(..))`, which passes
    `Arc::default()` ownership and a fixed read-only check; `for_tests` leaves `runtime_dir`
    `None`, since under `cfg(test)` the loom user directory is a per-process `TempDir`.
    `plan_server::launch` stays a private module (`mod launch;` in `plan_server/mod.rs`):
    `hosted::run` and the in-crate tests are descendants of `plan_server` and call
    `crate::plan_server::launch::start_hosted`; later plans start hosted servers through
    `tests::support::serve_hosted` and never name `launch`.
24. **Avatars and the hosted page policy.** In hosted mode the Content-Security-Policy allows
    `img-src 'self' data: blob: https:` so provider pictures load (the markdown renderer never
    emits an image); solo's header is unchanged. `Person.avatar` keeps only an `https://` URL, and
    the avatar `<img>` carries `referrerpolicy="no-referrer"`. Hosted `ServerInfo.remote` is
    false, so solo's plain-HTTP banner never shows. A hosted connection's presence name is the
    person's `display_name`; `ClientMessage::SetName` is ignored. Hosted editor drafts in the
    browser are keyed by person id first.
25. **WebSocket commands are checked in one place.**
    `hosted::access::commands::check_command(ctx, conn, msg)`, one exhaustive match over every
    client command, runs first in `ws/dispatch.rs` in hosted mode. `Start` takes its target from
    the command's `feature` or `plan`; the `kickoff` offer is checked by
    `membership::creation::may_create`; `kickoff-small` needs no feature role. `Suggest` and
    `SuggestionAnswer` are refused with "Not available on a hosted planner." until plan 3
    replaces the arm (`review/commands.rs::dispatch` gives the same refusal from stage
    hosted-core on), and the web hides suggestion controls in hosted mode. After its role check,
    `check_command` calls `refuse_claude` for `Start`, `Send`, `ConfirmKickoff` and
    `ContinueKickoff`. Refused chat commands
    answer `ChatFrame::Result { ok: false }`; refused review commands answer
    `ReviewMessage::Refused`.
26. **Automatic summary rebuilds are `plan.summaries_auto` in both modes.** The switch controls
    the planner process's scheduler, so it is a planner setting stored in loom's configuration
    (section 01 "Planner settings"; the owner confirmed solo follows the same key): a new key
    `plan.summaries_auto` (bool, default `true`, in `keys_hosted.rs`), applied once at
    `summaries::install` with `Rebuilds::set_auto`. Hosted takes it from
    `HostedConfig.summaries_auto`; `POST /api/summaries/auto` stays `SoloOnly`, and Settings'
    Summaries pane shows the switch disabled under "Set by your operator". Solo reads the key with
    `user_config::load_strict` (project file over user file): `plan_server::run` reads it before the
    solo launch and refuses to start on a bad value, as for the fetch policy, and `install` reads it
    again to apply it. In solo, `POST /api/summaries/auto` (holder only, as today) writes the key with
    `user_config::set_scoped` to the project file when `user_config::source_of` answers `Project`
    or `.loom/work/config.toml` exists, else to `~/.loom/config.toml` (Decision 19's rule), and
    only then calls `set_auto`; a failed write answers 500 `{"error":"config_write",...}` and
    leaves the scheduler as it was. An edit made with `loom config` while the planner runs applies
    at restart. The browser preference goes: `settings/preferences.ts::autoRebuildAtom` and
    `summaries/state.ts::useAutoRebuildSync` are deleted, with no migration (project
    `CLAUDE.md`). `ServerInfo.summaries_auto: bool` carries `Rebuilds::auto_enabled()` in both
    modes; the Summaries switch is checked from it, and in solo it is enabled for the authoring
    browser, posts `{ enabled }` on a click and shows the posted value once the answer is 200 (on
    an error it keeps the old value and shows the error). The other Settings panes are per-person
    reading preferences (font, size, source marks) and the fetch policy (Decision 19); the
    integration-verify spec walk checks that inventory against section 01 "Planner settings".
27. **The Members dialog takes plan 2's presence through one atom.** `members/presence.ts`
    exports `presentPeopleAtom: Atom<ReadonlySet<string>>` (person ids present on the dialog's
    feature now), a writable atom holding an empty set in this plan. Each member row renders the
    "Here now" mark (`aria-label="Here now"`) when its `person.id` is in the set. Plan 2's
    `live-presence` writes the atom from its presence registry, keyed by the stable person id
    (blocking note for `PLAN-hosted-live-collaboration.md`, below).
28. **A claimed invitation keeps its one log row.** `membership_log` has an `invitee` column (the
    typed text of a pending invitation, else null). An invitation to someone not yet signed in
    writes its `invited` row with `subject` = the invitee text and `invitee` = the same text; when
    that person is first seen, the claiming transaction moves the `pending_invites` rows into
    `memberships` and sets `subject` to the person id on those `invited` rows (actor, `invitee`
    and `at` unchanged), writing no second row. Plan 3 derives exactly one invitation per row
    keyed by `subject`, so a pending invitation becomes one inbox item for the stable id and stays
    one after a restart or an email change.

## Deferred points

None of this plan's sections carries a deferred-to-planning item. The vision's planning note
applies: the existing Share control and the authoring-holder code are not reused in hosted mode;
Share is removed in both modes (section 01), and the holder stays for solo mode only.

## Interfaces later plans consume

Agreed with the `live` and `rooms` plan writers; names are pinned in
`doc/plans/planner-collaboration/briefs/hosted-foundation/common.md`.

| Interface | Stage | Consumers |
| --- | --- | --- |
| `Person`, `PersonId`; `ApiRequest.person`, `ConnCtx.person`, `sign_out_url`; `ctx.is_hosted()`, `ctx.hosted()` (`context_hosted.rs`) | hosted-core | plans 2, 3 |
| `PersonView { id, display_name, email, avatar }` in `wire/hosted.rs`, the one person shape on the wire (`id` is the `PersonId` text) | hosted-core | plans 2, 3 |
| `HostedConfig` (`version_pause`, `inbox_read_period`, `claude_turns`, `web_fetch`) | hosted-core | plans 2, 3 |
| No extension map: per-context state is a typed `Slot<T>` field in `plan_server/services.rs`, which the later plan's stage lists in `files:` | hosted-core | plans 2, 3 |
| `records::Records` (`of`, `read<T, E>`, `write<T, E>`), `SchemaPart`/`FeatureTable`, `all_parts()`, `on_feature_deleted`, `people` table, `people::get`, `people::get_many` | hosted-core | plans 2, 3 |
| `RouteAccess`, `Action`, `FeatureRole`, `permits`, `Target`, `TargetFrom` | hosted-core | plans 2, 3 declare their routes |
| `POST /api/save` stays a hosted route with its hash check; plan 2 re-routes its write through its live document and keeps contract `role-table-enforced-on-routes` passing unchanged | hosted-core | plan 2 |
| `PlanContext::refuse_if_stopping`, `refuse_claude`, `acts_as_holder` | hosted-core | plans 2, 3 refuse work while stopping or without Claude |
| `ctx.access()` (`require`, `require_for_id`, `role_of`, `role_of_id`, `visible`), `denied_text`, `frames::scope_of(ctx, msg)` with `FrameScope::Direct` for one-connection frames | membership-and-roles | plans 2, 3 check commands and ids and add a scope per new frame |
| `hosted/access/commands.rs` (`check_command`): later plans add their command arms there and list the file in their stage | membership-and-roles | plans 2, 3 |
| `hosted::push::to_person`, `close_stale` (hosted-core), `to_members`, `refresh_person` (membership-and-roles) | both | plan 3 (chats, prompts, inbox) |
| `memberships`, `pending_invites`, `membership_log` (with `invitee`; a claimed invitation's row carries the person id as `subject`, Decision 28) tables; `membership::on_change` with `MembershipChange` (with `actor`), its hooks run after the change commits, once per change, proven by contract `membership-hooks-see-committed-change` | membership-and-roles | plan 3 (inbox items, withdrawn reviews); plan 2 (editor turns read-only) |
| `user_config::set_scoped_all` (one atomic write of several keys to one file) | hosted-core | hosted-operation's fetch policy save |
| The members dialog (`web/src/plan/members/members-dialog.tsx`) draws "Here now" on each row whose person id is in `presentPeopleAtom` (`web/src/plan/members/presence.ts`, empty here); plan 2 writes the atom (Decision 27) | membership-and-roles | plan 2 |
| `tests/support.rs` `serve_hosted`, `get_as`, `post_as`, `connect_ws_as` (hosted-core), `serve_hosted_with` (membership-and-roles); harness `h.invite` | hosted-core; membership-and-roles | plans 2, 3 tests and journeys |
| `hosted::oplog::emit(&OpEvent)` | hosted-core | plan 3 adds per-turn lines |
| `ShutdownStep::WritePendingText` (8 s budget), `register_step`; drain-caused ends carry `EndCause::Draining`, which later plans treat as interrupted by a restart | hosted-operation | plan 2 connects its write path; plan 3 restores chats |
| `scripts/hosted-journeys.sh` (`--only <name>`), `web/scripts/hosted/harness.mjs` (`startHosted` returning `cookieFor`, `origin`, `plannerUrl`, `fetchAs`); later plans may add exports to `harness.mjs` and name the file in their rows | hosted-core | plans 2, 3 add journeys, load and restart runs |

### Required sibling-plan amendments (blocking)

These are changes the sibling plans must make before they execute; this plan does not edit them.

1. **`PLAN-hosted-live-collaboration.md`, stage `live-presence`:** write
   `presentPeopleAtom` (`web/src/plan/members/presence.ts`, Decision 27) from the presence
   registry for the open Members dialog's feature, keyed by stable person id; list
   `web/src/plan/members/presence.ts` in its `files:`; add an acceptance contract on the real
   dialog: a second person's tab joins (the mark shows), their last tab leaves (the mark stays
   through the presence grace period, then goes).
2. **`PLAN-hosted-rooms-and-reviews.md`, stage `chat-rooms`:** concurrent sessions break
   Decision 12's premise that a chat delta belongs to the running chat; give chat frames a
   session id and scope them by that session's feature in `hosted::access::frames::scope_of`.
3. **`PLAN-hosted-rooms-and-reviews.md`, stage `inbox`:** derive invitation items from
   `membership_log` rows keyed by `subject` (the person id once claimed, Decision 28); the
   `invitee` column holds the typed address and is never matched against the person.
4. **Both siblings' first-step preflights** check this plan's merged consumer surface, not
   files that exist in solo: `loom/src/plan_server/hosted/membership/mod.rs` (`on_change`),
   `loom/src/plan_server/hosted/push.rs` (`to_person`, `to_members`), `tests/support.rs`
   (`serve_hosted_with`, `connect_ws_as`), `web/scripts/hosted/harness.mjs` (`invite`) and the
   passing contract `membership-hooks-see-committed-change`.

## Execution Diagram

```mermaid
graph LR
    hosted-core --> membership-and-roles
    hosted-core --> hosted-operation
    membership-and-roles --> integration-verify
    hosted-operation --> integration-verify
    integration-verify --> knowledge-distill
```

`membership-and-roles & hosted-operation` run concurrently.

No knowledge-bootstrap stage: the planner server is mapped in
`doc/loom/knowledge/architecture/plan-server.md` and `architecture/planner-web-shell.md` (module
map, gate order, WebSocket, shutdown, runtime directory, header), which every brief cites by
heading.

## Stages

### 1. hosted-core — mode, configuration, identity, records store, route access, harness

Implements (stage:hosted-core): section_01, section_09#the-repository, section_09#records-and-retention, section_09#security-in-operation, section_09#left-to-the-hosting-environment

Builds `--hosted` and its settings with the up-front check, the identity gate in all three modes,
the not-signed-in screen, the person menu and sign-out, the open planner's nickname and banner, the
records store with `people` and `clear_feature`, the `RouteAccess` declaration on every
route with `SoloOnly` refused in hosted mode, the operator log, push to a person, the 5-minute
identity lease, Share's removal, the automatic summary rebuild switch kept in `plan.summaries_auto` in both modes (Decision 26), and the harness kit with the sign-in, assertion and open-planner
journeys. It is the first stage because both later stages need its interfaces merged (Q1).

Workers (briefs under `doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/`):
config (sonnet), identity (opus: signature, header-trust and origin decisions), gate (opus: the
request path every refusal crosses), records (sonnet), access (sonnet), web (sonnet), harness
(sonnet). The foundation step (the orchestrator) runs `cargo add` for `rusqlite` and
`jsonwebtoken` and declares the new modules, so no two workers write `Cargo.toml` or a module root.

Risk walk: untrusted input (assertions, headers, nicknames) -> `assertion-rejects-foreign-audience`
(with its admitting case), `assertion-rejects-foreign-issuer`, `assertion-rejects-hmac-algorithm`, `headers-ignored-from-untrusted-peer`,
`origin-must-match-public-origin`, `large-head-admitted-when-hosted`; configuration propagation ->
`config-cli-project-scope`, `hosted-file-setting-beats-flag`, `hosted-project-file-beats-user-file`,
`hosted-check-reports-every-problem`, `hosted-summaries-auto-from-config`,
`solo-summaries-auto-in-config`, `summaries-switch-read-only-when-hosted`; filesystem -> the records store refuses a symlinked file
(unit test) and `records-schema-change-resets-only-its-part`; lifecycle -> `records-kept-until-cleared`,
`stale-lease-closes-connections` (per browser, through an account change); reachability ->
`hosted-never-uses-token-gate`, `hosted-installs-no-run-strip`,
`solo-only-route-refused-when-hosted`, `share-control-gone-in-solo`,
`signed-out-frame-replaces-shell`, `hosted-read-only-keeps-authoring`,
`hosted-hides-plain-http-banner`, the wiring checks on
`run_hosted` and `start_hosted`, and the http-smoke run of the built binary; operator log ->
`operator-note-keeps-no-detail`; browser policy -> `hosted-csp-allows-avatars`; solo unchanged ->
`solo-gate-unchanged`; the permission table -> `permission-table-matches-section-02`. External data
(provider header and claim names) is taken from the providers' documented names in the config
brief and exercised end to end by the harness's identity proxy.

### 2. membership-and-roles — membership records, the role check everywhere, the Members control

Implements (stage:membership-and-roles): section_02, section_09#security-in-operation

Adds the membership tables and routes (invite, including people not yet signed in; role change;
removal; leave; last-owner rule; take ownership; the membership log), feature creation with
"Feature creators" and the default owner, possibly orphaned features, `ctx.access()` with the check
on every route, WebSocket command and broadcast frame, every read path filtered by membership with
"no such feature" and "not a member" indistinguishable, membership changes pushed to open views,
the Members control, role-aware controls, Home's role labels and orphan shelf, the not-a-member
page, and the membership, role and non-member journeys. Separate from hosted-operation because the
two write disjoint files and run in parallel; separate from hosted-core because it needs the
identity gate and the route declarations merged (Q1).

Workers (briefs under `.../membership-and-roles/`): enforce (opus: the guard every plan relies
on), read-paths (sonnet), membership (sonnet), members-ui (sonnet), journeys (sonnet). Its first
step checks hosted-core's merged names against the pinned interfaces and records drift in loom
memory; its foundation step then adds the membership module, the `memberships` schema part and
the two membership frames, so enforce and membership compile against each other from the start.

Risk walk: untrusted input and reachability -> `non-member-reads-nothing` (every GET route as a
non-member, no sentinel text, and an owner answered on each), `missing-and-forbidden-feature-look-alike`,
`role-table-enforced-on-routes`, `chat-commands-checked`, `claude-absent-keeps-saves`,
`creation-needs-creator`; lifecycle and concurrency -> `broadcast-skips-non-members`,
`settle-sends-non-member-nothing`, `chat-snapshot-skips-non-member` (and reaches the member),
`server-stopping-reaches-everyone`, `removal-pushed-to-removed-person`, `last-owner-cannot-leave`,
`invite-applies-at-first-sign-in` (one log row), `pending-invite-claimed-after-install`,
`missing-feature-hidden-then-returns`, `new-feature-under-old-name-inherits-nothing`,
`restored-feature-keeps-its-members`; consumer contract -> `membership-hooks-see-committed-change`,
`member-row-shows-presence`; configuration propagation -> `orphan-period-setting-read`,
`unowned-feature-goes-to-default-owner`; web reachability -> `removed-member-taken-home`,
`viewer-sees-no-edit-controls`.

### 3. hosted-operation — stopping, health, what a hosted planner refuses and shows

Implements (stage:hosted-operation): section_09#what-a-hosted-planner-does, section_09#operating-the-process, section_09#stopping, section_09#restart-and-recovery

Adds the ordered stop steps with the `WritePendingText` hook point and the 25-second deadline, `/healthz`
and `/readyz`, the hosted read-only banner and its operator log lines, the restarting banner,
hidden run, pressure, Abandon, commit and dashboard controls, operator-only settings shown
read-only, the web fetch policy moved into loom's configuration in both modes, chat's "Always
allow" refused in hosted mode, reconnect after restart verified, and the stop and
restart journeys. Parallel with membership-and-roles (disjoint files, Decision 21); after
hosted-core for its operator log, mode and harness (Q1).

Workers (briefs under `.../hosted-operation/`): stop-sequence (opus: ordered concurrent drains and
a forced exit), surfaces (sonnet).

Risk walk: lifecycle -> `stop-steps-run-in-order` (step order, the join after `FinishTurns`, a
hook registered mid-stop), `hosted-stop-exits-by-deadline`,
`readyz-follows-load-and-stop`; configuration propagation -> `solo-fetch-policy-in-config`;
untrusted input -> `always-allow-refused-when-hosted`; reachability
-> `hosted-hides-run-controls`, `operator-settings-read-only-when-hosted`.

### 4. integration-verify

Full suite and gate once, the dist rebuild, a security-focused review of identity and access, the
hosted journeys' outcome from the session shell, and a spec-conformance walk of sections 01, 02 and
09's operating parts.

### 5. knowledge-distill

Curates the stages' memories; records the hosted architecture (identity gate, records store,
access, frames, stop steps) as a knowledge topic for plans 2 and 3; documents operating a hosted
planner in the README (flags, submodules, joint backup, termination grace, settings at restart,
writable `/tmp`, what the hosting environment provides); corrects the knowledge that says the web
fetch policy belongs to the project.

## Environment inventory

| Need | Stages | State |
| --- | --- | --- |
| `cargo add rusqlite`, `cargo add jsonwebtoken` (crates.io) | hosted-core | allowed: `crates.io`, `index.crates.io`, `static.crates.io` |
| `bunx markdownlint-cli2` in the pre-commit hook | every stage | allowed: `registry.npmjs.org` |
| `web/node_modules` for vitest, typecheck and lint | every stage | provisioned (`loom.provision`) |
| C compiler for the bundled SQLite (`libsqlite3-sys`) | hosted-core onward | host tool, present wherever `cargo build` already compiles `aws-lc-sys` |
| `cargo audit` advisory database (`~/.cargo/advisory-db`) | hosted-core, integration-verify | host prerequisite, fetched outside the stage; `cd loom && cargo audit --no-fetch` from the session shell after `cargo add` (plain `cargo audit` fails on the read-only database lock; completion has no network); CI's audit job runs it too |
| `cargo deny` (licenses, bans, sources) | hosted-core, integration-verify | `cargo deny --manifest-path loom/Cargo.toml --offline` (finds `loom/deny.toml`; checked clean at plan time) |
| A writable `/tmp` for the save lock (`/tmp/loom-plan-locks-<uid>`, `loom/src/fs/locking.rs`) | every stage, journeys, a hosted deployment | the stage sandbox and CI runners provide it; a hosted `check()` reports it when missing |
| Chrome for the journeys | session shell, CI | `/usr/bin/google-chrome` or `CHROME_PATH`, launched with `--no-sandbox` (as `web/scripts/theme-preview-test.mjs` does); not an acceptance criterion |
| tmux for `claude: "fake"` journeys | session shell, CI | the membership, roles, non-member and stop journeys use `claude: "fake"` and fail naming the missing prerequisite; the others default to `claude: "none"`; the http-smoke run needs neither Chrome nor tmux |
| Network for a JWKS URL | none | tests use `file:` key sources only |

## Other pending plans

Other plans in `doc/plans/` edit files this plan edits: `loom/src/cli/types_ops.rs`,
`.github/workflows/ci.yml`, `loom/Cargo.toml`, `loom/Cargo.lock`, `web/dist`,
`loom/src/commands/status/web/**` and `README.md`. Whichever plan merges second resolves the
conflict on its own branch: rebuild `web/dist` from the merged `web/src`; re-run this plan's
`cargo add` lines on the merged manifest to regenerate `Cargo.lock`; keep both sides' flags,
CI jobs and README sections.

## Open questions

None.

---

<!-- loom METADATA -->

```yaml
loom:
  version: 2
  ratchet_files:
    - loom/maintainability-baseline.txt
    - doc/loom/knowledge/check-baseline.txt
  provision:
    - working_dir: "web"
      command: "test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile --ignore-scripts --backend=copyfile --config=/dev/null"
  sandbox:
    enabled: true
    auto_allow: true
    filesystem:
      deny_read: ["~/.ssh/**", "~/.aws/**", "~/.config/gcloud/**", "~/.gnupg/**"]
    network:
      allowed_domains: ["crates.io", "index.crates.io", "static.crates.io", "registry.npmjs.org"]
      allow_local_binding: true
      allow_unix_sockets: []
  stages:
    - id: hosted-core
      name: "Hosted core: mode, identity, records, route access, harness"
      summary: "loom plan --hosted starts behind a sign-in provider or as an open planner, knows the person behind every request, keeps people in a SQLite records store, declares who may call every route, removes Share, and ships the hosted test harness."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit", "loom-react", "loom-typescript"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: []
      description: |
        Build stage 1 of doc/plans/planner-collaboration/PLAN-hosted-foundation.md. Read its Decisions and doc/plans/planner-collaboration/briefs/hosted-foundation/common.md first; the product contract is doc/product/planner-collaboration/section_01.md, section_02.md (roles table) and section_09.md.
        Use parallel subagents and skills to maximize performance.
        PATHS: working_dir is the repository root; Rust lives in loom/, the app in web/. Locate every seam with loom map --outline / --find-all before briefing; line numbers in briefs are advisory.
        PUBLIC SURFACE (the contract session writes the contracts from this text and common.md "Pinned interfaces" before any code):
        - loom::plan_server::hosted::config::HostedConfig with #[cfg(test)] HostedConfig::for_tests(repository: PathBuf) (headers mode, oauth2-proxy names: id X-Forwarded-User, email X-Forwarded-Email, name X-Forwarded-Preferred-Username, groups X-Forwarded-Groups; trusted proxy 127.0.0.1/32; listen 127.0.0.1:0; runtime_dir None, since under cfg(test) the loom user directory is a per-process TempDir).
        - loom::plan_server::hosted::check::check(args: &PlanServeArgs, cwd: &Path) -> Result<HostedConfig, Vec<String>>, the one pinned entry: every problem in one call, one line each naming the flag or key (e.g. "plan.key_source: cannot read file:/x/jwks.json"). It reads the raw TOML of both files and validates key by key, so two bad values in one file give two lines. The project file .loom/work/config.toml table [planning] beats ~/.loom/config.toml table [plan] beats the flag; a checkout without .loom/work has an empty project tier; plan.repository is read from the user file only (PlanServeArgs has no repository flag). plan.port is checked 0-65535, plan.web_fetch_hosts through FetchPolicy::validated; a save-lock directory under /tmp that cannot be created or written is a problem. In-crate tests point the user file at a TempDir with user_config::redirect_user_config(<TempDir>/config.toml) (LOOM_HOME is ignored under cfg(test)); only the binary harness uses LOOM_HOME.
        - loom config: the non-interactive path takes --project to read or write the project's .loom/work/config.toml ([planning]) instead of ~/.loom/config.toml ([plan]); reads without --project (-k, --list, --print) resolve both files: `loom config -k plan.claude_turns` prints the bare effective value (6 when the project file sets it, project file over user file), and --list names the file each value comes from. loom::user_config::{ConfigScope::{User, Project}, set_scoped(base: &Path, scope: ConfigScope, spec: &KeySpec, value: &ConfigValue) -> anyhow::Result<()>, source_of(base: &Path, spec: &KeySpec) -> Option<ConfigScope>, load_strict(base: &Path, spec: &KeySpec) -> anyhow::Result<ConfigValue>, set_scoped_all(base: &Path, scope: ConfigScope, entries: &[(&KeySpec, &ConfigValue)]) -> anyhow::Result<()>} back both (base is the planner root, the git top level); set_scoped_all reads the one file, sets every entry and replaces the file atomically (temporary file in the same directory, then rename), so a failure leaves every entry as it was, and set_scoped calls it with one entry; the solo web fetch reads and writes (hosted-operation) call them. plan.summaries_auto (bool, default true) is HostedConfig.summaries_auto when hosted and is read in solo too (Decision 26): plan_server::run reads it with user_config::load_strict before the solo launch and refuses to start on a bad value. The dashboard's config API leaves out the keys of user_config/keys_hosted.rs.
        - loom::plan_server::hosted::identity::{IdentityGate, Identified, IdentityDenied, KeyCache, IdentityLeases, Person, PersonId}: IdentityGate::new(&HostedConfig, Option<KeyCache>) (Some for an assertion provider, None for headers mode and the open planner); admit(&RequestHead, peer: SocketAddr, websocket: bool) -> Result<Identified, IdentityDenied>; IdentityDenied::NotSignedIn { reason } | ForbiddenOrigin | ForbiddenHost. Assertions: ES256/RS256/EdDSA only, exp required, aud must contain the public origin's host name without a port, and for pomerium iss must equal that host name (reason word wrong_issuer); the key source is refetched on an unknown kid at most once a minute and also reloaded (URL or file) when the cached set is older than 10 minutes. Headers from a peer outside a non-empty trusted list are ignored; an IPv4-mapped peer is normalised first. IdentityLeases::touch(&self, id: &PersonId, browser: &BrowserId, now: Instant); IdentityLeases::expired(&self, now: Instant) -> Vec<(PersonId, BrowserId)> (also drops the entries it returns); leases only when a provider is configured, none for a one-shot minted browser id. The gate upserts a person at most once a minute while their provider profile is unchanged, and at once when display name, email, avatar or groups differ from the last profile it wrote.
        - crate::plan_server::launch::start_hosted (launch stays a private module; hosted::run and in-crate tests reach it) (config: Arc<HostedConfig>, runtime: RuntimePaths, ownership: Arc<lock::Ownership>, read_only: CheckReadOnly) -> Result<RunningServer>, built on start_owned; loom::plan_server::hosted::run::run_hosted(args: &PlanServeArgs) -> Result<()>, called from plan_server::run when --hosted is set (check, runtime directory, lock, start_hosted, stop handler, publish the lock record with no token, OpEvent::Start, serve). Requests without identity answer 401 {"error":"not_signed_in",...}; a solo access cookie or ?token= never admits a hosted request; RouteAccess::SoloOnly routes answer 403 {"error":"hosted",...} in hosted mode, before the body check; hosted heads up to 64 KiB pass both the peek and http::read_head; the hosted Content-Security-Policy has img-src 'self' data: blob: https:, solo's is unchanged. hosted::push::close_stale(ctx: &PlanContext, now: Instant), called by the 1 s tick with Instant::now(), sends {"type":"signed_out"} to each expired (person, browser) through PlanHub::close_person_browser(&self, id: &PersonId, browser: &BrowserId), which then closes that browser's connections bound to that person and no other connection. In hosted mode routes::install_all installs neither run nor pressure, so no run strip is published or replayed; summaries::install applies plan.summaries_auto with Rebuilds::set_auto (HostedConfig.summaries_auto when hosted, user_config::load_strict in solo), and Rebuilds::auto_enabled(&self) -> bool reads it back; in solo POST /api/summaries/auto writes plan.summaries_auto with user_config::set_scoped (project file when source_of answers Project or .loom/work/config.toml exists, else the user file) before set_auto, and a failed write answers 500 {"error":"config_write",...} with the scheduler unchanged. PlanContext::{acts_as_holder(&self, browser: &BrowserId) -> bool, refuse_if_stopping(&self) -> Result<(), &'static str>, refuse_claude(&self) -> Result<(), &'static str>} in loom/src/plan_server/context_hosted.rs.
        - Test support in loom/src/plan_server/tests/support.rs: serve_hosted(config: HostedConfig) -> RunningServer (Arc::default() ownership, a fixed read-only check), get_as(server, person: &str, path: &str) -> String, post_as(server, person: &str, path: &str, content_type: &str, body: &str) -> String, connect_ws_as(server, person: &str) -> Socket (takes a browser cookie through get_as first, then sends the identity headers, Host and Origin). Contracts start hosted servers only through serve_hosted(HostedConfig::for_tests(..)).
        - loom::plan_server::records::{Records, SchemaPart, FeatureTable, schema::all_parts, on_feature_deleted, deletion::{clear_rows, clear_feature}, people::{upsert_person, suggest, last_seen, get, get_many, on_new_person, new_person_seen}}; Records::read<T, E> and write<T, E> take closures returning Result<T, E> with E: Into<anyhow::Error>, and write rolls back on any Err. Records::open(dir, parts) resets only the parts whose stored hash differs or that are no longer listed (dropping the tables each created, never a sqlite_ table), creates new parts, keeps every other part's rows, and before any drop writes a mode 0600 copy of the whole database to records.sqlite.<UTC timestamp>.old (VACUUM INTO, outside the transaction); a copy that fails returns Err with every row and meta untouched; Records::reset_parts() and Records::backup() name them for OpEvent::Start's records_reset and records_backup (absolute path) fields; nothing deletes a feature's rows when its directory leaves the checkout; deletion::clear_rows(records: &Records, parts: &[SchemaPart], feature: &str) -> anyhow::Result<usize> deletes every FeatureTable row for the feature in one transaction; clear_feature(ctx, name) calls it, runs the on_feature_deleted hooks (kept inside Records) and logs. people::get(records: &Records, id: &PersonId) -> anyhow::Result<Option<Person>>; people::get_many(records: &Records, ids: &[PersonId]) -> anyhow::Result<Vec<Person>>; people::upsert_person returns true for a new row and when it changes a person's email, and the gate then calls people::new_person_seen; people::on_new_person(ctx, hook) takes no name.
        - loom::plan_server::hosted::access::{FeatureRole, Action, permits, Target, TargetFrom::{Query, DocQuery, RepoDocQuery, PathTail}, RouteAccess}; RouteAccess and TargetFrom derive Clone, Copy, Debug, PartialEq, Eq; RouteSpec.access.
        - loom::plan_server::lifecycle::hosted_note(text: &str) -> OpEvent: in hosted mode lifecycle::line and lifecycle::print_lines go through it, and it keeps only the text before the first ": ".
        - web: ServerInfo.hosted (open, sign_out_url, may_create, needs_nickname), ServerInfo.summaries_auto (bool, Rebuilds::auto_enabled() in both modes), You.person (PersonView), both #[serde(default, skip_serializing_if = "Option::is_none")] and .nullish() in zod; hosted ServerInfo.remote is false and its read_only (still Vec<MissingPrereq>) is one MissingPrereq { what: PrereqKind::Claude, message: "Claude is not available on this planner. Contact your administrator.", fix: "" } when read-only, else empty, and the web draws only its message when hosted; no plain-HTTP banner when hosted, even with remote true; no Share control in either mode; a signed_out frame or a 401 whose body error is not_signed_in sets signedOutAtom and replaces the shell with "You are not signed in." (any other 401 keeps solo's unauthorizedAtom); with server.hosted set canAuthorAtom ignores read_only and a stopping planner reads "The planner is restarting"; POST /api/nickname answers 200 with the new You or 400 {"error":"bad_nickname","message":<reason>}; autoRebuildAtom and useAutoRebuildSync are deleted, and Settings' Summaries switch is checked from ServerInfo.summaries_auto: with server.hosted set it is disabled under "Set by your operator"; in solo it is enabled for the authoring browser, a click posts {enabled} to /api/summaries/auto and the switch shows the posted value after a 200, the old value with the error otherwise.
        CONTRACT FILES: loom/src/commands/config/contract_tests.rs, loom/src/plan_server/hosted/config_contract_tests.rs, loom/src/plan_server/hosted/identity/contract_tests.rs, loom/src/plan_server/tests/hosted_gate_contracts.rs, loom/src/plan_server/records/contract_tests.rs, loom/src/plan_server/hosted/access/contract_tests.rs (loom derives the in-crate scaffold), web/src/plan/hosted/hosted-core.contracts.test.tsx. Tests that set environment variables are #[serial_test::serial] and restore them; nothing writes the real ~/.loom (redirect_user_config in-crate, LOOM_HOME in a TempDir for the binary).
        FOUNDATION (you, before any worker): from loom/: cargo add rusqlite --features bundled; cargo add jsonwebtoken --features aws_lc_rs (if the crate names its aws-lc backend differently, read cargo info jsonwebtoken and take that feature; never the HMAC-only or OpenSSL backends). The contract freeze has scaffolded module declarations for the contract files: keep those lines, and add only the missing ones: `pub mod hosted; pub mod records; mod context_hosted;` in loom/src/plan_server/mod.rs; in loom/src/plan_server/hosted/mod.rs `pub mod access; pub mod admit; pub mod check; pub mod config; pub mod identity; pub mod oplog; pub mod push; pub mod run;` and `#[cfg(test)] mod config_tests; #[cfg(test)] mod check_tests;`. cargo build then fails only on the missing module files the workers create.
        WAVE: one wave, all seven workers in ONE message, each with a short fixed prompt plus "Your brief: <path>. Read it in full before anything else." Interfaces are pinned in common.md, so no worker waits for another. identity and gate are loom-senior-software-engineer (opus, effort medium); the rest loom-software-engineer (sonnet). The access worker's routes.rs test against tests::support::serve_hosted is written in this wave beside the gate worker's test support; you compile and run it after both workers return.

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | config | Flags, plan.* keys (registry in keys_hosted.rs, [planning] fields in PlanConfig, string reader, dashboard exclusion), loom config --project and effective reads (-k bare), ConfigScope/set_scoped/set_scoped_all/source_of/load_strict, plan.summaries_auto (and its solo start check in plan_server::run), OpEvent::Start's records_reset and records_backup, mode and runtime in the two solo Launch literals, up-front check, the hosted run (hosted/run.rs), lock record without a token, operator log and hosted_note (reads every lifecycle::line call site; at plan time each hosted-reachable site puts fixed text before its first colon) | sonnet | loom/src/cli/types_ops.rs; loom/src/cli/types_config.rs; loom/src/commands/config/mod.rs; loom/src/commands/config/tests.rs; loom/src/commands/config/contract_tests.rs; loom/src/commands/config/tui/state/scope.rs (and a test under loom/src/commands/config/tui/ that fails because KEYS grew); loom/src/commands/status/web/config_api.rs; loom/src/commands/status/web/config_api/entries.rs; loom/src/commands/status/web/config_api/tests.rs; loom/src/commands/status/web/tests/config_api.rs; loom/src/user_config/keys.rs; loom/src/user_config/keys_hosted.rs; loom/src/user_config/plan.rs; loom/src/user_config/plan_hosted.rs; loom/src/user_config/scoped.rs; loom/src/user_config/workspace.rs; loom/src/user_config/mod.rs; loom/src/user_config/parse.rs; loom/src/user_config/render.rs; loom/src/user_config/write.rs; loom/src/user_config/tests.rs; loom/src/user_config/tests/value.rs; loom/src/user_config/plan_keys_tests.rs; loom/src/fs/work_dir/config_sections/plan_config.rs; loom/src/fs/work_dir/config_sections/plan_config/tests.rs; loom/src/fs/locking.rs; loom/src/plan_server/hosted/config.rs; loom/src/plan_server/hosted/config_tests.rs; loom/src/plan_server/hosted/check.rs; loom/src/plan_server/hosted/check_tests.rs; loom/src/plan_server/hosted/oplog.rs; loom/src/plan_server/hosted/run.rs; loom/src/plan_server/mod.rs; loom/src/plan_server/lock.rs; loom/src/plan_server/lock_tests.rs; loom/src/plan_server/startup.rs; loom/src/plan_server/startup_tests.rs; loom/src/plan_server/lifecycle.rs; loom/src/plan_server/lifecycle_tests.rs; loom/src/plan_server/pressure/recover.rs; loom/src/plan_server/pressure/tests/duties.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/config.md |
        | identity | Assertion (one Validation per key family; pomerium iss equal to the public host; 10-minute key reload), headers with IPv4-mapped peers normalised, forwarded origin, open-planner cookie and nickname_person, key cache, leases per person and browser | opus | loom/src/plan_server/hosted/identity/mod.rs; loom/src/plan_server/hosted/identity/person.rs; loom/src/plan_server/hosted/identity/assertion.rs; loom/src/plan_server/hosted/identity/keys.rs; loom/src/plan_server/hosted/identity/headers.rs; loom/src/plan_server/hosted/identity/forwarded.rs; loom/src/plan_server/hosted/identity/open.rs; loom/src/plan_server/hosted/identity/lease.rs; loom/src/plan_server/hosted/identity/tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/identity.md |
        | gate | Launch (start_hosted on start_owned), peer address, head size in the peek and read_head, hosted CSP, gate and router branch (hosted/admit.rs, admit_hosted), Hosted and its helpers (context_hosted.rs), person and sign_out_url on requests and connections, the profile-aware upsert throttle, SetName ignored when hosted, is_holder sites through acts_as_holder, refuse_claude in take_authoring, hosted require_authoring and refusal_message texts, Suggest and SuggestionAnswer refused in review/commands.rs, hosted: None and person: None in context.rs's solo ServerInfo and You literals, leases and close_stale on the tick, push, test support, the two share tests in tests/mod.rs retargeted onto /api/server, every struct literal the new fields break (add peer, max_head_bytes, headers: Vec::new(), person: None, sign_out_url: None) | opus | loom/src/web_server/serve.rs; loom/src/web_server/serve_tests.rs; loom/src/web_server/http.rs; loom/src/web_server/head.rs; loom/src/web_server/access.rs; loom/src/web_server/access_tests.rs; loom/src/web_server/access_contract_tests.rs; loom/src/plan_server/launch.rs; loom/src/plan_server/context.rs; loom/src/plan_server/context_hosted.rs; loom/src/plan_server/hosted/admit.rs; loom/src/plan_server/gate.rs; loom/src/plan_server/router.rs; loom/src/plan_server/request.rs; loom/src/plan_server/ids.rs; loom/src/plan_server/ws/conn.rs; loom/src/plan_server/ws/hub.rs; loom/src/plan_server/ws/dispatch.rs; loom/src/plan_server/watch.rs; loom/src/plan_server/hosted/push.rs; loom/src/plan_server/chat/dispatch.rs; loom/src/plan_server/chat/mod.rs; loom/src/plan_server/chat/publish.rs; loom/src/plan_server/review/setup.rs; loom/src/plan_server/review/commands.rs; loom/src/plan_server/tests/hosted_gate.rs; loom/src/plan_server/tests/mod.rs; loom/src/plan_server/tests/support.rs; loom/src/plan_server/tests/loading.rs; loom/src/plan_server/tests/baseline.rs; loom/src/commands/status/web/mod.rs; loom/src/commands/status/web/terminal/tests_upgrade/shutdown.rs; loom/src/commands/status/web/config_api/request_lifecycle_tests.rs; loom/src/commands/status/web/tests/socket.rs; loom/tests/web_server_contracts.rs; loom/src/plan_server/presence_tests.rs; loom/src/plan_server/ws/tests.rs; loom/src/plan_server/files/tests/startup.rs; loom/src/plan_server/commands/tests.rs; loom/src/plan_server/guidance/tests.rs; loom/src/plan_server/run/start/tests_refusal.rs; loom/src/plan_server/run/commit/tests_route.rs; loom/src/plan_server/run/dashboard/tests.rs; loom/src/plan_server/run/state/tests.rs; loom/src/plan_server/run/abandon/tests/route.rs; loom/src/plan_server/pressure/tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/gate.md |
        | records | SQLite store, schema parts and hash, the copy before a drop (a failed copy changes nothing), people (get, get_many), hooks kept inside Records, clear_rows and clear_feature | sonnet | loom/src/plan_server/records/mod.rs; loom/src/plan_server/records/schema.rs; loom/src/plan_server/records/people.rs; loom/src/plan_server/records/deletion.rs; loom/src/plan_server/records/records_tests.rs; loom/src/plan_server/records/people_tests.rs; loom/src/plan_server/records/deletion_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/records.md |
        | access | Roles, actions, permission table, targets (RepoDocQuery), every route's access, pressure and run not installed when hosted, summaries::install applying plan.summaries_auto in both modes and Rebuilds::auto_enabled, the solo POST /api/summaries/auto writing the key before set_auto, the summaries/routes.rs is_holder site through acts_as_holder, headers: Vec::new() in gate_tests.rs | sonnet | loom/src/plan_server/hosted/access/mod.rs; loom/src/plan_server/hosted/access/table.rs; loom/src/plan_server/hosted/access/target.rs; loom/src/plan_server/hosted/access/table_tests.rs; loom/src/plan_server/routes.rs; loom/src/plan_server/files/mod.rs; loom/src/plan_server/search/mod.rs; loom/src/plan_server/features.rs; loom/src/plan_server/concept/routes.rs; loom/src/plan_server/guidance/brief_route.rs; loom/src/plan_server/commands/mod.rs; loom/src/plan_server/review/routes.rs; loom/src/plan_server/summaries/routes.rs; loom/src/plan_server/summaries/mod.rs; loom/src/plan_server/summaries/rebuilds/api.rs; loom/src/plan_server/summaries/routes/tests.rs; loom/src/plan_server/pressure/routes.rs; loom/src/plan_server/run/routes.rs; loom/src/plan_server/run/abandon/route.rs; loom/src/plan_server/uploads/mod.rs; loom/src/plan_server/chat/drafts.rs; loom/src/plan_server/trace/mod.rs; loom/src/plan_server/trace/view_route.rs; loom/src/plan_server/web_fetch/routes.rs; loom/src/plan_server/gate_tests.rs; loom/src/plan_server/tests/shutdown_pending.rs; loom/src/plan_server/commands/contract_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/access.md |
        | web | Wire fields (wire/hosted.rs, PersonView), /api/me, /api/nickname, Share removed, hosted header and person menu (on header/popover.tsx, also in the overflow row), open banner, nickname dialog, signed-out screen and signedOutAtom, canAuthorAtom in hosted mode, name prompt off when hosted, hosted drafts keyed by person, ServerInfo.summaries_auto and the Summaries switch from it (read-only when hosted, saved through /api/summaries/auto in solo), autoRebuildAtom and useAutoRebuildSync deleted | sonnet | loom/src/plan_server/wire/server.rs; loom/src/plan_server/wire/hosted.rs; loom/src/plan_server/wire/mod.rs; loom/src/plan_server/wire/message.rs; loom/src/plan_server/wire/tests_schema.rs; loom/src/plan_server/wire/fixtures/**; loom/src/plan_server/server_info/mod.rs; loom/src/plan_server/server_info/tests.rs; web/src/plan/api/schema.ts; web/src/plan/api/schema.test.ts; web/src/plan/api/client.ts; web/src/plan/api/fixtures/**; web/src/plan/api/socket.ts; web/src/plan/state/atoms.ts; web/src/plan/state/atoms.test.ts; web/src/plan/connection-dialog.tsx; web/src/plan/connection-dialog.test.tsx; web/src/plan/editor/drafts.ts; web/src/plan/editor/drafts.test.ts; web/src/plan/header/share.tsx; web/src/plan/header/share.test.tsx; web/src/plan/header/share.contracts.test.tsx; web/src/plan/header/header.tsx; web/src/plan/header/header.test.tsx; web/src/plan/header/overflow.tsx; web/src/plan/header/overflow.test.tsx; web/src/plan/header/name-prompt.tsx; web/src/plan/header/name-prompt.test.tsx; web/src/plan/header/presence.tsx; web/src/plan/header/banners.tsx; web/src/plan/header/banners.test.tsx; web/src/plan/header/person-menu.tsx; web/src/plan/header/person-menu.test.tsx; web/src/plan/hosted/** (not the frozen hosted-core.contracts.test.tsx and hosted-core-contracts-kit.tsx); web/src/plan/shell.tsx; web/src/plan/plan-shell.contracts.test.tsx; web/src/plan/summaries/state.ts; web/src/plan/summaries/state.test.tsx; web/src/plan/settings/settings-sections.tsx; web/src/plan/settings/settings-summaries.test.tsx; web/src/plan/settings/preferences.ts; web/src/plan/settings/preferences.test.ts; web/src/plan/settings/settings-reading.test.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/web.md |
        | harness | Hosted journeys script (executable, --only <name>), harness kit (cookieFor, origin, plannerUrl, fetchAs; typed config), identity proxy bound before the config is written, Chrome with --no-sandbox, four journeys including the browserless http-smoke, CI job | sonnet | scripts/hosted-journeys.sh; web/scripts/hosted/harness.mjs; web/scripts/hosted/identity-proxy.mjs; web/scripts/hosted/run-journeys.mjs; web/scripts/hosted/journey-sign-in.mjs; web/scripts/hosted/journey-open-planner.mjs; web/scripts/hosted/journey-assertion.mjs; web/scripts/hosted/journey-http-smoke.mjs; web/scripts/hosted/fixtures/**; .github/workflows/ci.yml; scripts/tests/test_workflows.py | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/harness.md |

        A struct literal or pinned count the compiler names in a file no row owns goes to the row whose change caused it; record the file in loom memory.
        INTEGRITY: these test edits are expected, and each event's reason names section 01 "Two modes" or the decision given here: deleted or edited Share assertions in web/src/plan/header/share.contracts.test.tsx, web/src/plan/header/share.test.tsx, web/src/plan/header/header.test.tsx, web/src/plan/header/overflow.test.tsx, web/src/plan/plan-shell.contracts.test.tsx and web/src/plan/api/schema.test.ts; the two share tests in loom/src/plan_server/tests/mod.rs, retargeted onto /api/server; the share-link tests in loom/src/plan_server/server_info/tests.rs (section 01 removes the Share control and GET /api/share); loom/src/user_config/tests.rs (the registry gains string keys, Decision 3); the auto-rebuild preference tests in web/src/plan/summaries/state.test.tsx, web/src/plan/settings/preferences.test.ts, web/src/plan/settings/settings-reading.test.tsx and web/src/plan/settings/settings-summaries.test.tsx, and the auto route tests in loom/src/plan_server/summaries/routes/tests.rs (Decision 26: the switch moves from the browser into plan.summaries_auto). An event on any other file is a defect to revert.
        AFTER THE WAVE: cargo fmt --all (in loom/); one loom check hosted-core; then the review rounds: one reviewer briefed with the loom-security-audit skill on identity and gate (header trust, origin, JWT algorithm and audience, the not-signed-in path never falling back to the token gate, leases, the hosted CSP), one on records and access (SQL built only from constants and bound parameters, schema hash, the copy before a drop, clear_rows and its hooks), one on web. You build web/dist (no worker does): cd web && bun run build after the last code change and before the final review round, then commit web/dist with the stage; a rebuild after that round needs a fresh review. From the session shell after the foundation's cargo add: cd loom && cargo audit --no-fetch (two new crates; completion runs without network, so this is not an acceptance line); a finding is fixed or blocks the stage. FUNCTIONAL from the session shell, in this order: cd web && bun run build; cd loom && cargo build; scripts/hosted-journeys.sh loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys"; report each PASS/FAIL line in loom memory (Chrome or tmux missing in the session is recorded, not disputed).
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), including where the planning-session sandbox derives its runtime-directory read denial; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/Cargo.toml"
        - "loom/Cargo.lock"
        - "loom/src/cli/types_ops.rs"
        - "loom/src/cli/types_config.rs"
        - "loom/src/commands/config/mod.rs"
        - "loom/src/commands/config/tests.rs"
        - "loom/src/commands/config/contract_tests.rs"
        - "loom/src/commands/config/tui/**"
        - "loom/src/user_config/**"
        - "loom/src/fs/work_dir/config_sections/plan_config.rs"
        - "loom/src/fs/work_dir/config_sections/plan_config/tests.rs"
        - "loom/src/fs/locking.rs"
        - "loom/src/web_server/**"
        - "loom/src/commands/status/web/mod.rs"
        - "loom/src/commands/status/web/config_api.rs"
        - "loom/src/commands/status/web/config_api/entries.rs"
        - "loom/src/commands/status/web/config_api/tests.rs"
        - "loom/src/commands/status/web/config_api/request_lifecycle_tests.rs"
        - "loom/src/commands/status/web/tests/config_api.rs"
        - "loom/src/commands/status/web/tests/socket.rs"
        - "loom/src/commands/status/web/terminal/tests_upgrade/shutdown.rs"
        - "loom/tests/web_server_contracts.rs"
        - "loom/src/plan_server/**"
        - "web/src/plan/**"
        - "web/scripts/hosted/**"
        - "web/dist/**"
        - "scripts/hosted-journeys.sh"
        - "scripts/tests/test_workflows.py"
        - ".github/workflows/ci.yml"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::config::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib web_server::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::work_dir::config_sections::plan_config"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib fs::locking"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib planning::tests::runtime_tests"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib completions::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_cli"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test web_server_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - "cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources"
        - "./loom/target/debug/loom plan --help | rg -qF -- '--hosted'"
        - command: "bun --cwd \"$PWD/web\" run typecheck"
          timeout_secs: 900
        - "bun --cwd \"$PWD/web\" run format:check"
        - "bun --cwd \"$PWD/web\" run lint"
        - command: "bun --cwd \"$PWD/web\" run test"
          timeout_secs: 2400
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/hosted-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r "$d" dist'
          timeout_secs: 900
        - "bash -n scripts/hosted-journeys.sh"
        - "test -x scripts/hosted-journeys.sh"
        - "python3 -m unittest discover -s scripts/tests -p test_workflows.py"
        - command: 'cargo build --manifest-path loom/Cargo.toml && d=$(mktemp -d "${TMPDIR:-/tmp}/hosted-smoke.XXXXXX") && scripts/hosted-journeys.sh --only http-smoke loom/target/debug/loom "$d"'
          timeout_secs: 1800
      before_stage:
        - command: "test -f loom/src/plan_server/gate.rs && test -f loom/src/plan_server/shutdown.rs"
          description: "the planner server's gate and shutdown modules are where the plan expects"
        - command: "test -f web/src/plan/header/share.tsx"
          description: "the Share control this stage removes exists"
      after_stage:
        - command: "rg -qF 'rusqlite' loom/Cargo.toml && rg -qF 'jsonwebtoken' loom/Cargo.toml"
          description: "the records store and assertion crates were added with cargo add"
        - command: "test ! -e web/src/plan/header/share.tsx"
          description: "the Share control is gone"
      wiring:
        - source: "loom/src/plan_server/mod.rs"
          pattern: "run_hosted("
          literal: true
          description: "loom plan --hosted reaches the hosted run"
        - source: "loom/src/plan_server/hosted/run.rs"
          pattern: "start_hosted("
          literal: true
          description: "the hosted run starts the hosted launch"
        - source: "loom/src/plan_server/hosted/run.rs"
          pattern: "records_backup"
          literal: true
          description: "the start event names the records copy written before a schema reset"
        - source: "loom/src/plan_server/gate.rs"
          pattern: "RouteAccess::SoloOnly"
          literal: true
          description: "the gate refuses solo-only routes in hosted mode"
        - source: "loom/src/plan_server/router.rs"
          pattern: "admit_hosted("
          literal: true
          description: "the planning router admits hosted requests through the hosted branch"
        - source: "loom/src/plan_server/launch.rs"
          pattern: "Records::open("
          literal: true
          description: "the hosted launch opens the records store"
        - source: ".github/workflows/ci.yml"
          pattern: "scripts/hosted-journeys.sh"
          literal: true
          description: "CI runs the hosted journeys"
      artifacts:
        - "loom/src/plan_server/hosted/config.rs"
        - "loom/src/plan_server/hosted/run.rs"
        - "loom/src/plan_server/hosted/admit.rs"
        - "loom/src/plan_server/context_hosted.rs"
        - "loom/src/user_config/keys_hosted.rs"
        - "loom/src/plan_server/wire/hosted.rs"
        - "loom/src/plan_server/hosted/identity/assertion.rs"
        - "loom/src/plan_server/records/mod.rs"
        - "loom/src/plan_server/hosted/access/table.rs"
        - "web/scripts/hosted/harness.mjs"
        - "web/scripts/hosted/journey-http-smoke.mjs"
      harness: ["web/src/plan/hosted/hosted-core-contracts-kit.tsx"]
      contracts:
        - id: config-cli-project-scope
          file: loom/src/commands/config/contract_tests.rs
          scenario: "the user file redirected with user_config::redirect_user_config(<TempDir>/config.toml) and a TempDir project holding .loom/work/config.toml; set plan.claude_turns = 6 with --project, then run loom config -k plan.claude_turns and loom config --list without --project"
          rejects: "a command line that writes the user file for --project, writes a [plan] table into the project file, prints only the user file's value, or adds a source to the -k output, instead of the project file's [planning] table holding claude_turns = 6, the user file untouched, -k printing exactly 6, and the --list row for plan.claude_turns naming 6 and the project file"
        - id: hosted-file-setting-beats-flag
          file: loom/src/plan_server/hosted/config_contract_tests.rs
          scenario: "the user file redirected with user_config::redirect_user_config(<TempDir>/config.toml) holding [plan] trusted_proxies = \"10.0.0.0/8\"; check() with --hosted --trusted-proxy 192.168.1.1 on a TempDir git repository with no .loom/work; then check() again with a user file that sets no trusted_proxies"
          rejects: "a resolver that lets the flag win, ignores the user file or ignores the flag, instead of trusted_proxies holding only 10.0.0.0/8 the first time and only 192.168.1.1 the second"
        - id: hosted-project-file-beats-user-file
          file: loom/src/plan_server/hosted/config_contract_tests.rs
          scenario: "a TempDir git repository whose .loom/work/config.toml holds [planning] trusted_proxies = \"10.1.0.0/16\"; the redirected user file holds [plan] trusted_proxies = \"10.0.0.0/8\"; check() with --hosted --trusted-proxy 192.168.1.1"
          rejects: "a resolver that ignores the project file or reads a [plan] table there, instead of trusted_proxies holding only 10.1.0.0/16"
        - id: hosted-check-reports-every-problem
          file: loom/src/plan_server/hosted/config_contract_tests.rs
          scenario: "the redirected user file with [plan] colour = \"red\", provider = \"authelia\" and no sign-out URL, public_url = \"ftp://x\", port = 70000 and claude_turns = \"six\"; check() in a directory that is not a git repository"
          rejects: "a check that stops at the first problem or loads the file through a loader that gives up on one bad value, instead of one error line each naming plan.colour, plan.sign_out_url, plan.public_url, plan.port, plan.claude_turns and the repository"
        - id: operator-note-keeps-no-detail
          file: loom/src/plan_server/hosted/config_contract_tests.rs
          scenario: "lifecycle::hosted_note(\"summary engine failed: <sentinel>\") serialised as an operator log line"
          rejects: "a note that carries the whole text, instead of a note event whose JSON holds \"summary engine failed\" and no sentinel"
        - id: assertion-rejects-foreign-audience
          file: loom/src/plan_server/hosted/identity/contract_tests.rs
          scenario: "pomerium assertion mode with a JWKS file key and pinned public URL https://planner.example.com; an ES256 token signed by that key, unexpired, iss \"planner.example.com\", aud \"other.example.com\", Host planner.example.com; then the same key's token with iss and aud \"planner.example.com\" and Host planner.example.com"
          rejects: "a verifier that checks only the signature and expiry, or one that admits no token at all, instead of NotSignedIn for the foreign audience and Person with id from sub ada for the right one"
        - id: assertion-rejects-foreign-issuer
          file: loom/src/plan_server/hosted/identity/contract_tests.rs
          scenario: "pomerium assertion mode with a JWKS file key and pinned public URL https://planner.example.com; ES256 tokens signed by that key, unexpired, aud \"planner.example.com\", Host planner.example.com: one with iss \"other.example.com\", one with no iss, one with iss \"planner.example.com\""
          rejects: "a verifier that checks only audience, signature and expiry, instead of NotSignedIn with reason wrong_issuer for the first two and Person ada for the third"
        - id: assertion-rejects-hmac-algorithm
          file: loom/src/plan_server/hosted/identity/contract_tests.rs
          scenario: "a token with header alg HS256 signed with the JWKS public key's bytes as the HMAC secret, correct iss, aud and exp"
          rejects: "a verifier that takes the algorithm from the token header, instead of NotSignedIn"
        - id: headers-ignored-from-untrusted-peer
          file: loom/src/plan_server/hosted/identity/contract_tests.rs
          scenario: "headers mode with trusted proxies 10.0.0.1/32; a request carrying X-Forwarded-User: ada from peer 192.168.5.5, then the same request from 10.0.0.1, then from the IPv4-mapped peer ::ffff:10.0.0.1"
          rejects: "a gate that reads identity headers from any peer or misses a dual-stack peer, instead of NotSignedIn for 192.168.5.5 and ada for 10.0.0.1 and for ::ffff:10.0.0.1"
        - id: origin-must-match-public-origin
          file: loom/src/plan_server/hosted/identity/contract_tests.rs
          scenario: "public URL https://planner.example.com pinned, trusted proxies 127.0.0.1/32; from peer 127.0.0.1 with Host planner.example.com, a WebSocket upgrade with valid identity headers and Origin https://evil.example.com, then with Origin https://planner.example.com"
          rejects: "a gate that skips the Origin check for identified requests, instead of ForbiddenOrigin then admission"
        - id: hosted-never-uses-token-gate
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "tests::support::serve_hosted(HostedConfig::for_tests(..)); GET /api/server with no identity headers but a loom_plan_<port> cookie and ?token=x, from loopback"
          rejects: "a hosted router that falls back to the solo access cookie or token bootstrap, instead of 401 not_signed_in"
        - id: solo-gate-unchanged
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "plan_server::start in solo mode; GET /api/server with X-Forwarded-User: ada and no access cookie, then after GET /?token=<token>"
          rejects: "a solo gate that admits on identity headers, instead of 401 then 200 after the token bootstrap"
        - id: solo-only-route-refused-when-hosted
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "tests::support::serve_hosted(HostedConfig::for_tests(..)); post_as ada POST /api/run/start with Content-Type application/json and body {} from 127.0.0.1 with a matching Origin"
          rejects: "a hosted gate that admits a run start or checks the body first, instead of 403 with error hosted"
        - id: stale-lease-closes-connections
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "tests::support::serve_hosted(HostedConfig::for_tests(..)); at t0 ada in browser A (get_as, then connect_ws_as), ada in browser B (its own browser cookie) and bo in browser C, each with a WebSocket; at t0 + 200 s requests as ada from B and as bo from C only; at t0 + 250 s browser C changes account: a request as cy from C, then a WebSocket as cy from C; then hosted::push::close_stale(ctx, t0 + 301 s), then close_stale(ctx, t0 + 501 s)"
          rejects: "a lease kept per person (B's renewals keeping A open), one that closes every connection of a browser or of a person, or one that closes without telling the tab, instead of A's socket receiving signed_out and closing at t0 + 301 s while B's, bo's and cy's stay open, and at t0 + 501 s bo's socket on C and ada's on B (both last renewed at t0 + 200 s) receiving signed_out and closing while cy's socket on C (renewed at t0 + 250 s) stays open"
        - id: hosted-installs-no-run-strip
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "a TempDir repository holding a run state the solo run strip publishes (built as loom/src/plan_server/run/state/tests.rs builds one); first plan_server::start in solo mode and a WebSocket after the token bootstrap, then tests::support::serve_hosted(HostedConfig::for_tests(..)) on the same repository and connect_ws_as ada"
          rejects: "a hosted planner that still installs the run module and publishes or replays its strip, or a fixture the solo strip ignores, instead of the solo socket's opening frames holding a run_strip frame and the hosted socket's opening frames, and every frame in the next 2 s, holding none"
        - id: hosted-summaries-auto-from-config
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "tests::support::serve_hosted(HostedConfig::for_tests(..)) with summaries_auto false; after the load, Rebuilds::auto_enabled() from the context's services and the summaries_auto field of GET /api/server as ada; then post_as ada POST /api/summaries/auto {\"enabled\":true} with Content-Type application/json; then the same with summaries_auto true"
          rejects: "a hosted scheduler that keeps solo's default or lets a browser change it, instead of auto_enabled false and summaries_auto false, the POST answered 403 with error hosted and auto_enabled still false, and auto_enabled true for the second server"
        - id: solo-summaries-auto-in-config
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "the user file redirected with user_config::redirect_user_config(<TempDir>/config.toml) and empty; a TempDir git repository whose .loom/work/config.toml holds [planning] summaries_auto = false; plan_server::start in solo mode; after the load, Rebuilds::auto_enabled() from the context's services and the summaries_auto field of GET /api/server after the token bootstrap; then POST /api/summaries/auto {\"enabled\":true} with Content-Type application/json from the authoring browser"
          rejects: "a solo planner that ignores the key, keeps a per-browser setting, writes the user file or applies the change without saving it, instead of auto_enabled false and summaries_auto false at start, the POST answered 200, the project file's [planning] table holding summaries_auto = true, the user file still empty and auto_enabled true"
        - id: large-head-admitted-when-hosted
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "GET /api/server as ada with a 40 KiB Cookie header, once against serve_hosted(HostedConfig::for_tests(..)) and once against a solo plan_server::start after the token bootstrap"
          rejects: "a head limit raised only in the peek, instead of 200 from the hosted server and solo's existing refusal"
        - id: hosted-csp-allows-avatars
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "the Content-Security-Policy header of GET / as ada from serve_hosted(HostedConfig::for_tests(..)), and of the same page from a solo plan_server::start after the token bootstrap"
          rejects: "a policy that blocks provider pictures or widens solo, instead of img-src 'self' data: blob: https: when hosted and solo's header unchanged"
        - id: records-schema-change-resets-only-its-part
          file: loom/src/plan_server/records/contract_tests.rs
          scenario: "Records::open on a TempDir with parts [A, B]; insert a row in each; reopen with [A, B'] where B' changes B's SQL; then reopen with [A, B', C]"
          rejects: "a whole-database reset or a reuse of B's old table, instead of A's row kept, B' empty, a records.sqlite.*.old copy with mode 0600 holding both original rows after the first reopen, and the second reopen adding C with A's row still there and no new copy"
        - id: records-kept-until-cleared
          file: loom/src/plan_server/records/contract_tests.rs
          scenario: "Records::open on a TempDir with two test parts whose FeatureTables key rows by feature; rows for alpha and beta in each part; reopen with the same parts; then records::deletion::clear_rows(records, parts, \"alpha\")"
          rejects: "a reopen that drops rows of unchanged parts, or a clear that misses a part or touches beta, instead of every row kept through the reopen, clear_rows returning the alpha row count, alpha gone from both parts and beta's rows kept"
        - id: permission-table-matches-section-02
          file: loom/src/plan_server/hosted/access/contract_tests.rs
          scenario: "permits() for every Action and FeatureRole, own false and true, compared with section 02's table (Viewer cannot EditDocuments, Commenter ResolveThread only own, Editor TakeOwnership yes, Owner TakeOwnership no, only Owner MarkSettled, CommitChanges, ManageMembers, RequestReview)"
          rejects: "a table that treats roles as a plain order for every row, instead of TakeOwnership refused to Owner and own-only rows refused when own is false"
        - id: share-control-gone-in-solo
          file: web/src/plan/hosted/hosted-core.contracts.test.tsx
          scenario: "renders the plan header with a solo ServerInfo (hosted absent) at desktop width, then at narrow width with the More popover opened"
          rejects: "keeping the Share button in either layout, instead of no control named Share"
        - id: signed-out-frame-replaces-shell
          file: web/src/plan/hosted/hosted-core.contracts.test.tsx
          scenario: "mounts the shell with a hosted ServerInfo on the feature route /f/alpha, then delivers a signed_out socket frame"
          rejects: "a banner over the still-mounted page, or a shell that hides only the page body, instead of \"You are not signed in.\" shown and the rendered container text holding no feature name alpha and no More or Settings button"
        - id: hosted-read-only-keeps-authoring
          file: web/src/plan/hosted/hosted-core.contracts.test.tsx
          scenario: "reads canAuthorAtom from a store with a hosted ServerInfo whose read_only holds the Claude-unavailable line, then from a store with a solo ServerInfo whose read_only is non-empty; neither store has an authoring holder"
          rejects: "an atom that treats hosted read-only as locked documents, instead of true for the hosted store and false for the solo store"
        - id: summaries-switch-read-only-when-hosted
          file: web/src/plan/hosted/hosted-core.contracts.test.tsx
          scenario: "mounts the shell with a hosted ServerInfo whose summaries_auto is false and a mocked fetch, opens Settings on the Summaries pane and clicks the automatic-rebuild switch; then the same with a solo ServerInfo whose summaries_auto is false, where the browser is the authoring holder and the mocked POST answers 200"
          rejects: "a hosted switch that stays editable or posts the browser preference, instead of the hosted switch disabled and unchecked under \"Set by your operator\" with no request to /api/summaries/auto, and the solo switch, unchecked at first whatever localStorage holds under auto-rebuild-summaries, posting {\"enabled\":true} to /api/summaries/auto and then checked"
        - id: hosted-hides-plain-http-banner
          file: web/src/plan/hosted/hosted-core.contracts.test.tsx
          scenario: "renders the banner stack with a hosted ServerInfo whose remote is true and read_only holds the Claude-unavailable entry, then with a solo ServerInfo whose remote is true"
          rejects: "a plain-HTTP warning on a hosted planner, or a hosted read-only banner that adds solo's lead or a fix line, instead of no plain-HTTP banner and exactly \"Claude is not available on this planner. Contact your administrator.\" for the hosted store, and the plain-HTTP banner for the solo store"

    - id: membership-and-roles
      name: "Membership and roles"
      summary: "Features get members with roles; every route, WebSocket command, broadcast and read path checks them, non-members see nothing, and owners manage members from the header's Members control."
      stage_type: standard
      skills: ["loom-rust", "loom-security-audit", "loom-react", "loom-typescript"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: ["hosted-core"]
      description: |
        Build stage 2 of doc/plans/planner-collaboration/PLAN-hosted-foundation.md. Read its Decisions and doc/plans/planner-collaboration/briefs/hosted-foundation/common.md first; the contract is doc/product/planner-collaboration/section_02.md.
        Use parallel subagents and skills to maximize performance.
        FIRST STEP (you): check hosted-core's merged names against common.md "Pinned interfaces" with loom map --find-all (Person, PersonView, RouteAccess, TargetFrom, Records, push::to_person, push::close_stale, upsert_person, people::get, on_new_person, IdentityLeases, acts_as_holder, refuse_claude, refuse_if_stopping, serve_hosted, connect_ws_as, post_as) and record any drift as loom memory note "interface-drift: ..."; correct the briefs' names in the worker prompts.
        FOUNDATION (you, after the first step and before the wave): the contract freeze has scaffolded module declarations for the contract files; keep every line it wrote. Then add `pub mod membership;` to loom/src/plan_server/hosted/mod.rs and write loom/src/plan_server/hosted/membership/mod.rs with the pinned types (MembershipChangeKind, MembershipChange, the on_change signature); add the memberships SchemaPart in loom/src/plan_server/hosted/membership/store.rs (SQL as pinned in the membership brief) and list it in records::schema::all_parts(); add PlanMessage::MembershipChanged(MembershipChangedView) and PlanMessage::MembersChanged { feature: String } with MembershipChangedView in loom/src/plan_server/wire/hosted.rs and their arms in wire/tests_schema.rs, so the enforce and membership workers compile against each other from the start.
        PUBLIC SURFACE (the contract session writes the contracts from this text, common.md and the membership brief's route table):
        - PlanContext::access() -> AccessCheck: require(&Person, &Target, Action, own) -> Result<(), AccessDenied>; role_of(&Person, feature) (delegates to role_of_id); role_of_id(&self, id: &PersonId, feature: &str) -> Option<FeatureRole>; require_for_id(&self, person: &Person, owner: Option<&str>, action: Action, own: bool) -> Result<(), AccessDenied> (None is NotMember); visible(&Person) -> Visible; pub fn denied_text(denied: &AccessDenied) -> &'static str for WebSocket answers. AccessDenied::NotMember answers 404 {"error":"not_found","message":"No feature here, or you are not a member. Ask an owner to invite you."}, byte-identical to an unknown feature; RoleTooLow answers 403 {"error":"forbidden_role","message":"Your role in this feature does not allow this."}; ReadOnlyDocument answers 403 {"error":"read_only_document","message":"Project-wide documents are read-only in the planner."}; denied_text gives the same messages. gate.rs checks declared routes through gate_require(..), which wraps ctx.access().require(..).
        - hosted::access::commands::check_command(ctx: &PlanContext, conn: &ConnCtx, msg: &ClientMessage) -> Result<(), String>, one exhaustive match over every client command, called first by ws/dispatch.rs in hosted mode (Decision 25); after the role check Start, Send, ConfirmKickoff and ContinueKickoff go through refuse_claude (Withdraw, Permission, Interrupt and End do not); Suggest and SuggestionAnswer answer "Not available on a hosted planner.".
        - Membership routes (RouteAccess::Handler): GET /api/members?feature=, GET /api/people?q=, POST /api/members/invite {feature, who, role}, /role {feature, person, role}, /remove {feature, person} or {feature, invitee}, /leave {feature} (409 last_owner for the last owner), /take-ownership {feature} (every refusal is the NotMember 404). In solo mode they answer 404; on an open planner 409 {"error":"open_planner"}. The members route carries no presence (the dialog reads presentPeopleAtom, which plan 2 fills); log entries carry subject_person: Option<PersonView>.
        - GET /api/features in hosted mode adds per feature role, possibly_orphaned and may_take, and a top-level orphans list, from membership::feature_flags(ctx: &PlanContext, person: &Person, feature: &str) -> FeatureFlags and membership::orphans_for(ctx: &PlanContext, person: &Person) -> Vec<String>; HostedView.may_create comes from membership::creation::may_create(ctx, &Person); membership::creation::pending_of(ctx: &PlanContext, feature: &str) -> Option<PersonId> names the person whose unexpired pending creation holds a name (the enforce worker's chat scope reads it). A name is taken when project.tree.feature_names() contains it.
        - Tables memberships, pending_invites, membership_log (with invitee TEXT: the typed text of a pending invitation, else null), pending_creations (with kickoff TEXT NOT NULL, the kickoff's session id) in hosted::membership::store::SCHEMA. Claiming a pending invitation sets subject to the person id on its existing invited log rows and writes no second row (Decision 28); claiming runs in the new-person hook, on an email change, and in after_install over every people row, so an invitation never depends on the first request arriving after install. A pending creation is removed by its kickoff's failed send, rolled-back confirmation, discard or set-aside, and fulfilled only when the kickoff document appears, was absent from the previous snapshot and is not in HEAD's tree; clearing old rows, the owner row and deleting the pending row are one Records::write (Decision 14). plan.default_owner owns an unowned feature directory (the sweep runs after every install and on each batch); plan.orphan_days sets the orphan period, measured from max(people.last_seen, memberships.added_at). MembershipChange carries pub actor: Option<PersonId>; on_change hooks live in a Slot field of plan_server/services.rs and run after the change commits, once per change, so a hook reading the records sees the committed row.
        - Frames: hosted::access::frames::scope_of(ctx: &PlanContext, msg: &PlanMessage) -> FrameScope with FrameScope::{All, Feature(String), Doc(PathBuf), Paths(Vec<PathBuf>), Person(PersonId), PerConnection, Direct}; every hub send and open_frames checks it in hosted mode; ServerStopping is All, SignedOut and MembershipChanged are Direct. PlanMessage::MembershipChanged(MembershipChangedView { feature: String, role: Option<FeatureRole> }) (wire membership_changed) goes only to the subject through push::to_person; PlanMessage::MembersChanged { feature } (wire members_changed) goes to the feature's members through push::to_members; hosted::push::refresh_person(ctx, id) sends the subject a freshly filtered checklist and tree_changed after every committed change.
        - Test support: tests::support::serve_hosted_with(owner: &str, members: &[(&str, FeatureRole)]) -> RunningServer sets default_owner, serves, invites each member to the fixture features as the owner, then sends one request as each invitee.
        - web: Members header control (MembersButton from web/src/plan/members/members-button.tsx; membersViewSchema, roleSchema), the role folded into canAuthorAtom (owner rights when there is no hosted ServerInfo; closed when hosted and the role is unknown), useMembershipEvents mounted in PlanHeader, a membership_changed frame with role null navigates Home with "You are no longer a member of <feature>.", a members_changed frame refetches the members list; /api/features is fetched after the first hello and after each checklist, membership_changed and members_changed frame; an unknown feature shows section 02's line without echoing the name; members/presence.ts exports presentPeopleAtom (a writable atom of a ReadonlySet<string> of person ids, empty here) and each member row whose person.id it holds shows "Here now" (Decision 27).
        CONTRACT FILES: loom/src/plan_server/tests/hosted_access_contracts.rs, loom/src/plan_server/hosted/membership/contract_tests.rs, web/src/plan/members/members.contracts.test.tsx. Contract tests start the server with tests::support::serve_hosted(HostedConfig::for_tests(..)) or serve_hosted_with(..) on a TempDir repository holding features alpha and beta whose visions carry a sentinel sentence, act as people through get_as, post_as (naming the content type) and connect_ws_as from 127.0.0.1.
        WAVE: one wave, all five workers in ONE message, each with "Your brief: <path>. Read it in full before anything else." enforce is loom-senior-software-engineer (opus, effort medium); the rest loom-software-engineer (sonnet).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | enforce | AccessCheck (role_of_id, require_for_id, denied_text), gate_require in gate.rs, check_command in hosted/access/commands.rs with refuse_claude on Claude-bound commands, frame scopes checked in every hub send and open_frames (recipients collected under the lock, filtered outside it), Hello and filter_for, ServerStopping All, the may_create call in server_info, ChatState's starter PersonId, push::to_members and refresh_person | opus | loom/src/plan_server/hosted/access/enforce.rs; loom/src/plan_server/hosted/access/enforce_tests.rs; loom/src/plan_server/hosted/access/frames.rs; loom/src/plan_server/hosted/access/frames_tests.rs; loom/src/plan_server/hosted/access/commands.rs; loom/src/plan_server/hosted/access/commands_tests.rs; loom/src/plan_server/hosted/access/mod.rs; loom/src/plan_server/hosted/push.rs; loom/src/plan_server/context.rs; loom/src/plan_server/context_hosted.rs; loom/src/plan_server/gate.rs; loom/src/plan_server/ws/hub.rs; loom/src/plan_server/ws/dispatch.rs; loom/src/plan_server/chat/access.rs; loom/src/plan_server/chat/dispatch.rs; loom/src/plan_server/chat/mod.rs; loom/src/plan_server/chat/publish.rs; loom/src/plan_server/review/commands.rs; loom/src/plan_server/review/setup.rs; loom/src/plan_server/trace/settle_queue.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/enforce.md |
        | read-paths | Handler checks and list filtering on every read path (search ranking, concept pages), kickoffs listed per starter (the draft store keeps the starter), summary targets, the feature_flags and orphans_for call in features.rs, the missing-versus-forbidden comparison sending one browser cookie | sonnet | loom/src/plan_server/features.rs; loom/src/plan_server/files/tree.rs; loom/src/plan_server/files/mod.rs; loom/src/plan_server/search/mod.rs; loom/src/plan_server/search/index.rs; loom/src/plan_server/concept/routes.rs; loom/src/plan_server/concept/links.rs; loom/src/plan_server/concept/body.rs; loom/src/plan_server/concept/page.rs; loom/src/plan_server/review/routes.rs; loom/src/plan_server/review/turn_routes.rs; loom/src/plan_server/review/compare.rs; loom/src/plan_server/trace/mod.rs; loom/src/plan_server/trace/status_route.rs; loom/src/plan_server/summaries/routes.rs; loom/src/plan_server/guidance/brief_route.rs; loom/src/plan_server/commands/mod.rs; loom/src/plan_server/uploads/mod.rs; loom/src/plan_server/chat/drafts.rs; loom/src/plan_server/chat/drafts/store.rs; loom/src/plan_server/chat/drafts/encode.rs; loom/src/plan_server/chat/drafts/handlers.rs; loom/src/plan_server/tests/hosted_reads.rs; loom/src/plan_server/tests/mod.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/read-paths.md |
        | membership | Tables, membership routes (404 solo, 409 open, last-owner check inside the write, re-invite updates, withdraw by invitee), creation (may_create, record_pending with the kickoff session id before the bridge send, take_pending on a failed send, drop_kickoff on discard and set-aside; fulfilment only for a document absent from HEAD, in one transaction with the clear and the owner row; 1-hour expiry), orphans and feature_flags, on_change hooks in a services.rs Slot run after commit with one event per change, the batch hook registered before files::install, pending invites claimed in the new-person hook, on email change and in after_install, the claimed invitation's log row updated in place (invitee column), serve_hosted_with, membership wire in wire/hosted.rs, the /api/features zod schema and fixture | sonnet | loom/src/plan_server/hosted/membership/mod.rs; loom/src/plan_server/hosted/membership/store.rs; loom/src/plan_server/hosted/membership/routes.rs; loom/src/plan_server/hosted/membership/creation.rs; loom/src/plan_server/hosted/membership/orphan.rs; loom/src/plan_server/hosted/membership/tests.rs; loom/src/plan_server/records/schema.rs; loom/src/plan_server/routes.rs; loom/src/plan_server/services.rs; loom/src/plan_server/tests/support.rs; loom/src/plan_server/chat/kickoff_cmd.rs; loom/src/plan_server/chat/draft_cmd.rs; loom/src/plan_server/chat/draft_continue.rs; loom/src/plan_server/chat/tests.rs; loom/src/plan_server/wire/hosted.rs; loom/src/plan_server/wire/mod.rs; loom/src/plan_server/wire/message.rs; loom/src/plan_server/wire/tests_schema.rs; loom/src/plan_server/wire/fixtures/**; web/src/plan/api/schema.ts; web/src/plan/api/fixtures/** | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/membership.md |
        | members-ui | Members control (MembersButton) with the presentPeopleAtom mark (members/presence.ts), role folded into canAuthorAtom, useMembershipEvents in PlanHeader, /api/features fetches, Home roles, orphan shelf and the removal notice (members/role-atoms.ts, home/home.tsx), the Possibly orphaned label in the header's feature switcher, UnknownFeature in feature-layout.tsx with section 02's line (not-member.tsx), suggestion controls hidden when hosted | sonnet | web/src/plan/members/**; web/src/plan/header/header.tsx; web/src/plan/header/overflow.tsx; web/src/plan/header/feature-switcher.tsx; web/src/plan/home/**; web/src/plan/not-member.tsx; web/src/plan/feature/feature-layout.tsx; web/src/plan/state/atoms.ts; web/src/plan/state/atoms.test.ts; web/src/plan/trace/**; web/src/plan/files/doc-heading-view.tsx; web/src/plan/offers/offer-button.tsx; web/src/plan/chat/start-chat.tsx; web/src/plan/attachments/add-to-chat.tsx; web/src/plan/chat/stop-control.tsx; web/src/plan/chat/suggestion-cards.tsx; web/src/plan/review/send-to-author.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/members-ui.md |
        | journeys | Membership (including the member list after a restart), role and non-member journeys on claude: "fake" (each asserts server.read_only is empty first), the claude-absent journey on claude: "none" (an editor opens, edits and saves a document through the page), the harness invite helper | sonnet | web/scripts/hosted/harness.mjs; web/scripts/hosted/journey-membership.mjs; web/scripts/hosted/journey-roles.mjs; web/scripts/hosted/journey-non-member.mjs; web/scripts/hosted/journey-claude-absent.mjs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/journeys.md |

        A struct literal or exhaustive match the compiler names in a file no row owns goes to the row whose change caused it; record the file in loom memory.
        WEB DIST: do not commit web/dist (hosted-operation runs in parallel; integration-verify rebuilds it). Build it locally for the journeys, then restore it: git restore --source=HEAD --worktree web/dist and remove untracked files under web/dist before committing.
        AFTER THE WAVE: cargo fmt --all (in loom/); one loom check membership-and-roles; review rounds: one reviewer with the loom-security-audit skill on enforce and read-paths (a route, command or frame that can carry feature text to a non-member; differences between "missing" and "not a member" in status, body, headers or timing-independent counts), one on membership and members-ui (last-owner rule, owner protection, invitation matching by email case-insensitively). FUNCTIONAL from the session shell, in this order: cd web && bun run build; cd loom && cargo build; scripts/hosted-journeys.sh --only membership --only roles --only non-member --only claude-absent loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys"; restore web/dist; record each outcome in loom memory.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/src/plan_server/hosted/access/**"
        - "loom/src/plan_server/hosted/membership/**"
        - "loom/src/plan_server/hosted/mod.rs"
        - "loom/src/plan_server/hosted/push.rs"
        - "loom/src/plan_server/context.rs"
        - "loom/src/plan_server/context_hosted.rs"
        - "loom/src/plan_server/gate.rs"
        - "loom/src/plan_server/services.rs"
        - "loom/src/plan_server/ws/hub.rs"
        - "loom/src/plan_server/ws/dispatch.rs"
        - "loom/src/plan_server/chat/access.rs"
        - "loom/src/plan_server/chat/dispatch.rs"
        - "loom/src/plan_server/chat/mod.rs"
        - "loom/src/plan_server/chat/publish.rs"
        - "loom/src/plan_server/chat/kickoff_cmd.rs"
        - "loom/src/plan_server/chat/draft_cmd.rs"
        - "loom/src/plan_server/chat/draft_continue.rs"
        - "loom/src/plan_server/chat/tests.rs"
        - "loom/src/plan_server/chat/drafts.rs"
        - "loom/src/plan_server/chat/drafts/store.rs"
        - "loom/src/plan_server/chat/drafts/encode.rs"
        - "loom/src/plan_server/chat/drafts/handlers.rs"
        - "loom/src/plan_server/review/**"
        - "loom/src/plan_server/features.rs"
        - "loom/src/plan_server/files/**"
        - "loom/src/plan_server/search/**"
        - "loom/src/plan_server/concept/**"
        - "loom/src/plan_server/trace/**"
        - "loom/src/plan_server/summaries/**"
        - "loom/src/plan_server/guidance/**"
        - "loom/src/plan_server/commands/**"
        - "loom/src/plan_server/uploads/**"
        - "loom/src/plan_server/records/schema.rs"
        - "loom/src/plan_server/routes.rs"
        - "loom/src/plan_server/wire/**"
        - "loom/src/plan_server/tests/hosted_reads.rs"
        - "loom/src/plan_server/tests/hosted_access_contracts.rs"
        - "loom/src/plan_server/tests/mod.rs"
        - "loom/src/plan_server/tests/support.rs"
        - "web/src/plan/api/**"
        - "web/src/plan/members/**"
        - "web/src/plan/home/**"
        - "web/src/plan/header/header.tsx"
        - "web/src/plan/header/overflow.tsx"
        - "web/src/plan/header/feature-switcher.tsx"
        - "web/src/plan/not-member.tsx"
        - "web/src/plan/feature/feature-layout.tsx"
        - "web/src/plan/state/atoms.ts"
        - "web/src/plan/state/atoms.test.ts"
        - "web/src/plan/trace/**"
        - "web/src/plan/files/**"
        - "web/src/plan/offers/offer-button.tsx"
        - "web/src/plan/chat/start-chat.tsx"
        - "web/src/plan/attachments/add-to-chat.tsx"
        - "web/src/plan/chat/stop-control.tsx"
        - "web/src/plan/chat/suggestion-cards.tsx"
        - "web/src/plan/review/send-to-author.tsx"
        - "web/scripts/hosted/harness.mjs"
        - "web/scripts/hosted/journey-membership.mjs"
        - "web/scripts/hosted/journey-roles.mjs"
        - "web/scripts/hosted/journey-non-member.mjs"
        - "web/scripts/hosted/journey-claude-absent.mjs"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_cli"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "bun --cwd \"$PWD/web\" run typecheck"
          timeout_secs: 900
        - "bun --cwd \"$PWD/web\" run format:check"
        - "bun --cwd \"$PWD/web\" run lint"
        - command: "bun --cwd \"$PWD/web\" run test"
          timeout_secs: 2400
      before_stage:
        - command: "test -f loom/src/plan_server/hosted/access/table.rs && test -f loom/src/plan_server/records/people.rs"
          description: "hosted-core is merged"
      after_stage:
        - command: "rg -qF 'CREATE TABLE memberships' loom/src/plan_server/hosted/membership/store.rs"
          description: "the membership table is part of the records schema"
      wiring:
        - source: "loom/src/plan_server/routes.rs"
          pattern: "hosted::membership::routes()"
          literal: true
          description: "the membership routes are registered"
        - source: "loom/src/plan_server/gate.rs"
          pattern: "gate_require("
          literal: true
          description: "the gate checks declared feature routes against the person's role"
        - source: "loom/src/plan_server/ws/hub.rs"
          pattern: "scope_of("
          literal: true
          description: "hosted hub sends are filtered by frame scope"
        - source: "loom/src/plan_server/ws/dispatch.rs"
          pattern: "check_command("
          literal: true
          description: "hosted WebSocket commands pass the one command check"
        - source: "web/src/plan/header/header.tsx"
          pattern: "MembersButton"
          literal: true
          description: "the header mounts the Members control"
        - source: "web/src/plan/members/members-dialog.tsx"
          pattern: "presentPeopleAtom"
          literal: true
          description: "the member rows read the presence atom plan 2 fills"
        - source: "web/scripts/hosted/harness.mjs"
          pattern: "invite("
          literal: true
          description: "the harness offers the invite helper later plans' journeys use"
      artifacts:
        - "loom/src/plan_server/hosted/access/enforce.rs"
        - "loom/src/plan_server/hosted/access/frames.rs"
        - "loom/src/plan_server/hosted/access/commands.rs"
        - "loom/src/plan_server/hosted/membership/routes.rs"
        - "loom/src/plan_server/hosted/membership/mod.rs"
        - "loom/src/plan_server/hosted/push.rs"
        - "loom/src/plan_server/tests/support.rs"
        - "web/src/plan/members/members-dialog.tsx"
        - "web/src/plan/members/presence.ts"
        - "web/scripts/hosted/journey-membership.mjs"
      contracts:
        - id: non-member-reads-nothing
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "serve_hosted_with(\"ada\", &[]): ada owns alpha, carol belongs to nothing; carol calls every GET route of all_routes() with feature=alpha, path=product/alpha/index.md, the trace and concept keys of alpha, q=<alpha sentinel>, and each route's own parameters (commit=<HEAD> for /api/compare and /api/at-commit, at-commit with path=doc/product/alpha/index.md, name= for /api/ref, section= an alpha section for /api/built, and for /api/diff/turn and /api/turn-sections a session id of alpha and then a session id that does not exist); ada then calls each route except /api/diff/turn and /api/turn-sections with the same parameters (the tests run without Claude, so no real turn exists)"
          rejects: "filtering only /api/features and /api/tree, or a route that answers 400 for a missing parameter before any check, instead of no response body for carol containing the alpha sentinel or the name alpha in a list, carol's answers from /api/diff/turn and /api/turn-sections for alpha's session byte-identical to those for the unknown session, and a non-error answer for ada from every other route"
        - id: missing-and-forbidden-feature-look-alike
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "carol, sending the same browser cookie on every request, requests GET /api/trace/alpha (exists, not a member) and GET /api/trace/nosuch (does not exist); plan.feature_creators unset, she then posts take-ownership for alpha and for nosuch with Content-Type application/json"
          rejects: "a 403 for the existing feature, a different body, or a take-ownership answer that tells an existing feature from a missing one, instead of byte-identical 404 responses for each pair"
        - id: role-table-enforced-on-routes
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "bo is a viewer of alpha then an editor; POST /api/save?path=product/alpha/index.md with Content-Type text/plain and the current hash each time; then POST /api/settle on it (no body) as the editor"
          rejects: "a gate that checks membership but not role, instead of 403 forbidden_role for the viewer's save, the editor's save accepted, and 403 for the editor's settle"
        - id: chat-commands-checked
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "a hosted server whose chat install records every start_session call; bo is a viewer of alpha and cy an editor; over connect_ws_as sockets bo, then cy, send a chat Start for feature alpha"
          rejects: "WebSocket commands that bypass the role check or fail only because Claude is absent, instead of bo's refusal text equal to \"Your role in this feature does not allow this.\", cy's Start failing with a different reason, and start_session never called for bo"
        - id: claude-absent-keeps-saves
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "a hosted server whose read-only check reports Claude missing; cy is an editor of alpha; cy sends a chat Send over connect_ws_as, then POST /api/save?path=product/alpha/index.md with Content-Type text/plain and the current hash"
          rejects: "a planner that locks documents when Claude is missing, or lets Claude-bound commands through, instead of the Send refused with \"Claude is not available on this planner. Contact your administrator.\" and the save accepted"
        - id: creation-needs-creator
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "plan.feature_creators = \"ada\"; GET /api/server as ada and as bo; then membership::creation::record_pending for ada, the name alpha (which doc/product/alpha already carries) and kickoff session k1"
          rejects: "a may_create that is always true or a creation that takes an existing name, instead of hosted.may_create true for ada and false for bo, and alpha refused with no pending row written"
        - id: broadcast-skips-non-members
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "ada (owner of alpha) and carol (no membership) hold connect_ws_as sockets; a file under doc/product/alpha changes on disk"
          rejects: "an unfiltered broadcast, instead of ada receiving doc_changed for the path and carol receiving no frame naming alpha"
        - id: settle-sends-non-member-nothing
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "ada (owner of alpha) and carol (no membership) hold connect_ws_as sockets; ada settles doc/product/alpha/index.md through POST /api/settle"
          rejects: "a filter on broadcast only, letting send_to_others carry settle_commit, instead of carol receiving no frame naming alpha or its path"
        - id: chat-snapshot-skips-non-member
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "a chat session for feature alpha exists (its ChatDelta::Session published through the chat module's publish path); ada (owner of alpha) and carol (no membership) then open connect_ws_as sockets; then an ItemAdded delta for that session is published through the same path"
          rejects: "unfiltered on-open frames, or a filter that drops chat frames for everyone, instead of ada's opening frames holding the chat snapshot and ada receiving the ItemAdded delta, and carol's opening and later frames holding no chat frame and no text naming alpha"
        - id: server-stopping-reaches-everyone
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "carol (no membership) holds a connect_ws_as socket; begin_shutdown runs"
          rejects: "a scope that drops frames without a feature for people with no membership, instead of carol's socket receiving server_stopping"
        - id: last-owner-cannot-leave
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "ada is the only owner of alpha; POST /api/members/leave {feature: alpha} as ada; then ada makes bo an owner and leaves"
          rejects: "a leave that empties the owners, instead of 409 last_owner first and success after bo is an owner"
        - id: invite-applies-at-first-sign-in
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "ada invites Bo@Example.com to alpha as editor before any request from bo; bo's first request carries X-Forwarded-User: bo and X-Forwarded-Email: bo@example.com"
          rejects: "matching invitations by id only or case-sensitively, or logging the claim as a second row, instead of bo seeing alpha with role editor and alpha's membership_log holding exactly one invited row, with subject bo, actor ada, invitee bo@example.com and the invitation's original at"
        - id: removal-pushed-to-removed-person
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "serve_hosted_with(\"ada\", &[(\"bo\", Editor)]); ada and bo hold connect_ws_as sockets; ada removes bo through POST /api/members/remove with Content-Type application/json"
          rejects: "a removal that only changes the table, or one membership frame sent to everyone, instead of bo's socket receiving membership_changed {feature: alpha, role: null} and a checklist frame without alpha within 5 s, ada's socket receiving members_changed {feature: alpha} and no membership_changed, and bo's next GET /api/doc on alpha answering 404"
        - id: missing-feature-hidden-then-returns
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "bo is an editor of alpha; alpha's directories are removed and a watcher batch runs; bo calls GET /api/features and GET /api/doc on alpha; the directories are restored and a batch runs; bo calls both again"
          rejects: "a feature that stays listed while missing, or loses its members when it leaves the checkout, instead of alpha absent and 404 not_found while missing and bo an editor of alpha again after the restore"
        - id: new-feature-under-old-name-inherits-nothing
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "bo is an editor of alpha and alpha has a membership log; alpha's directories are removed and a watcher batch runs; membership::creation::record_pending records cy's pending creation of alpha (no kickoff is confirmed through a bridge); then the kickoff's document doc/product/alpha/index.md is written and a batch runs"
          rejects: "a new feature that keeps bo or the old log, instead of cy as alpha's only member and owner, bo answered 404 on alpha, and the old rows gone through clear_feature"
        - id: restored-feature-keeps-its-members
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "bo is an editor of alpha and alpha has a membership log, all committed in the TempDir repository; alpha's directories are removed from the worktree (not committed) and a watcher batch runs; membership::creation::record_pending records cy's pending creation of alpha for kickoff session k1; then git checkout HEAD -- doc restores alpha and a batch runs"
          rejects: "a fulfilment that trusts the name alone, instead of bo still an editor of alpha, the membership log unchanged, cy no member, and no pending_creations row left"
        - id: pending-invite-claimed-after-install
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "a records store holding a people row for bo (email bo@example.com) and a pending_invites row for Bo@Example.com on alpha, written before the planner starts (as a first request during the load, or a restart between the people insert and the claim, would leave it); serve_hosted on that store; get_as bo GET /api/features"
          rejects: "claiming only in the new-person hook, instead of bo an editor of alpha after the load with no further sign-in and the pending row gone"
        - id: membership-hooks-see-committed-change
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "a hook registered with membership::on_change before serve_hosted (as a later plan registers it) records each MembershipChange and, inside the callback, reads the subject's memberships row through Records::read; ada invites bo (known) as editor, changes bo's role to commenter, then to viewer, then removes bo; cy, pending, signs in and claims an invitation"
          rejects: "hooks fired before the commit, more than once per change, or not at all for a SQL write or a claimed invitation, instead of exactly five events in order (Invited actor ada, RoleChanged commenter, RoleChanged viewer, Removed, Invited actor None) and each callback reading the row as committed (editor, commenter, viewer, absent, cy's row present)"
        - id: unowned-feature-goes-to-default-owner
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "plan.default_owner = ada; the repository already holds feature beta with no membership when the hosted planner starts; then a run with no default owner on a fresh records store"
          rejects: "showing an unowned feature to everyone, instead of ada as beta's only owner in the first run and beta invisible to every person in the second"
        - id: orphan-period-setting-read
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "plan.orphan_days = 7; alpha's only owner last seen 10 days ago and made owner 10 days ago (people.last_seen and memberships.added_at set directly); an editor of alpha calls POST /api/members/take-ownership with Content-Type application/json"
          rejects: "a check hard-wired to 90 days, instead of the take-ownership succeeding and the editor becoming an owner"
        - id: removed-member-taken-home
          file: web/src/plan/members/members.contracts.test.tsx
          scenario: "mounts the shell on /f/alpha with a hosted ServerInfo, delivers members_changed {feature: alpha}, then membership_changed {feature: alpha, role: null}"
          rejects: "navigating on any membership frame, or leaving the page mounted, instead of the page staying on /f/alpha after members_changed, then the Home route and \"You are no longer a member of alpha.\""
        - id: viewer-sees-no-edit-controls
          file: web/src/plan/members/members.contracts.test.tsx
          scenario: "renders a document page of alpha whose /api/features answer gives role viewer"
          rejects: "hiding only the Members invite field, instead of no Edit and no settle control"
        - id: member-row-shows-presence
          file: web/src/plan/members/members.contracts.test.tsx
          scenario: "opens the Members dialog of alpha with members ada and bo, then sets presentPeopleAtom to a set holding bo, then to an empty set"
          rejects: "a presence mark plan 2 has nowhere to put, or one keyed by display name, instead of no \"Here now\" mark at first, one on bo's row only after the set holds bo, and none after it empties"

    - id: hosted-operation
      name: "Hosted operation"
      summary: "A hosted planner stops in order within 28 seconds of SIGTERM, answers health and readiness checks, shows the restarting and Claude-unavailable banners, hides execution controls, shows operator settings read-only, and comes back after a restart."
      stage_type: standard
      skills: ["loom-rust", "loom-react", "loom-typescript"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: ["hosted-core"]
      description: |
        Build stage 3 of doc/plans/planner-collaboration/PLAN-hosted-foundation.md. Read its Decisions 16-28 and doc/plans/planner-collaboration/briefs/hosted-foundation/common.md first; the contract is doc/product/planner-collaboration/section_09.md and section_01.md "Planner settings".
        Use parallel subagents and skills to maximize performance.
        FIRST STEP (you): check hosted-core's merged names (OpEvent, oplog::emit, lifecycle::hosted_note, Mode, start_hosted, hosted::run::run_hosted, ServerInfo.hosted, Shutdown, refuse_if_stopping, user_config::set_scoped, user_config::set_scoped_all, user_config::source_of, user_config::load_strict, serve_hosted, connect_ws_as) against common.md and record drift as loom memory note "interface-drift: ...".
        PUBLIC SURFACE (the contract session writes the contracts from this text):
        - loom::plan_server::shutdown::{ShutdownStep::{Announce, RefuseNew, WritePendingText, FinishTurns}, Shutdown::register_step(step, ShutdownHook)}; Shutdown::register(hook) means FinishTurns; steps drain in order, hooks within a step concurrently; budgets Announce 2 s, RefuseNew 2 s, WritePendingText 8 s, FinishTurns the rest; a step over budget is abandoned with an OpEvent::Warning and the next step starts; every step's hooks count as draining from the start, so the join returns only after FinishTurns; a hook registered during the stop runs with the step it names, or at once when that step is over.
        - loom::plan_server::operation::stop holds begin_shutdown, install_stop_handler and serve_until_stopped, moved there from plan_server/mod.rs first.
        - loom::plan_server::operation::deadline::{HOSTED_DEADLINE: Duration (25 s), arm(after: Duration, finished: Arc<AtomicBool>, exit: Box<dyn FnOnce(i32) + Send>) -> JoinHandle<()>}: calls exit(0) once `after` passes unless finished is set first; at the hosted deadline the timer runs abort_all on a helper thread and waits at most 3 s before exit(0), so a hosted planner exits at most 28 s after the first SIGTERM; solo arms nothing. The hosted deadline is armed in the signal path on the first SIGTERM, before begin_shutdown's drains, and finished is set only after server.stop() and the last cleanup return.
        - Ends caused by the drain carry plan_session::bridge::EndCause::Draining; hosted refusals while stopping use PlanContext::refuse_if_stopping, and router.rs answers "The planner is restarting" in hosted mode where solo says the server is stopping; the stopping flag does not refuse WebSocket document updates.
        - Hosted only: GET /healthz 200 "ok" without identity; GET /readyz 200 "ready" after load, 503 before load and from the first stop signal; OpEvent::Ready is emitted where the load finishes (loading.rs); prereq::emit_hosted_warnings(problems: &[MissingPrereq]) is called from hosted/run.rs.
        - Both modes read the web fetch policy from plan.web_fetch_mode and plan.web_fetch_hosts at start; web-fetch.json in the runtime directory is no longer read or written. Solo reads it with web_fetch::read_configured(root: &Path) -> anyhow::Result<FetchPolicy> (through user_config::load_strict), which plan_server::run calls before the solo launch, refusing to start on a bad value. In solo, POST /api/web-fetch and chat's AllowFetchHost write both keys in one user_config::set_scoped_all call to one file: the project file when user_config::source_of names it for either key or when .loom/work/config.toml exists, else the user file; a failed write leaves both keys and the applied policy unchanged; a Settings save reads the file again before writing. In-crate tests redirect the user file with user_config::redirect_user_config.
        - Hosted chat AllowFetchHost refused with "Set by your operator." as the first check in allow_host; POST /api/web-fetch refused (hosted-core's SoloOnly).
        - web: in hosted mode no run, pressure, Abandon, commit-under-doc or dashboard control renders (the metaplan's Run row and the start_run and pressure_test offers included), and Settings shows the fetch policy read-only under "Set by your operator".
        CONTRACT FILES: loom/src/plan_server/operation/contract_tests.rs, loom/src/plan_server/operation/server_contract_tests.rs, loom/src/plan_server/web_fetch/contract_tests.rs, web/src/plan/run/hosted.contracts.test.tsx.
        WAVE: one wave, both workers in ONE message, each with "Your brief: <path>. Read it in full before anything else." stop-sequence is loom-senior-software-engineer (opus, effort medium); surfaces is loom-software-engineer (sonnet).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | stop-sequence | First moves begin_shutdown, install_stop_handler and serve_until_stopped into operation/stop.rs; ordered stop steps with budgets, HOSTED_DEADLINE armed on the first signal and disarmed after the last cleanup, the bounded abort, health and readiness, OpEvent::Ready in loading.rs, "The planner is restarting" in router.rs, bridge refusal while stopping, the solo read_configured call in plan_server::run | opus | loom/src/plan_server/shutdown.rs; loom/src/plan_server/shutdown/steps.rs; loom/src/plan_server/shutdown_tests.rs; loom/src/plan_server/mod.rs; loom/src/plan_server/operation/mod.rs; loom/src/plan_server/operation/stop.rs; loom/src/plan_server/operation/health.rs; loom/src/plan_server/operation/deadline.rs; loom/src/plan_server/operation/tests.rs; loom/src/plan_server/router.rs; loom/src/plan_server/lifecycle.rs; loom/src/plan_server/loading.rs; loom/src/plan_session/bridge/** | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-operation/stop-sequence.md |
        | surfaces | Fetch policy in loom's configuration in both modes (read_configured at start, both keys in one set_scoped_all on save), Always allow refused first when hosted, the chat fetch tests isolated with redirect_user_config, prerequisite log lines (emit_hosted_warnings called from hosted/run.rs), banners, hidden execution controls (Run row; run and pressure offers through hideExecutionOffers in use-feature.ts), read-only settings, stop and restart journeys (restart asserts the open-planner nickname and the page marker) | sonnet | loom/src/plan_server/web_fetch/mod.rs; loom/src/plan_server/web_fetch/store.rs; loom/src/plan_server/web_fetch/routes.rs; loom/src/plan_server/web_fetch/tests.rs; loom/src/plan_server/web_fetch/contract_tests.rs; loom/src/plan_server/chat/fetch_cmd.rs; loom/src/plan_server/chat/tests_dispatch/fetches.rs; loom/src/plan_server/prereq.rs; loom/src/plan_server/prereq_tests.rs; loom/src/plan_server/hosted/run.rs; web/src/plan/header/banners.tsx; web/src/plan/header/banners.test.tsx; web/src/plan/run/**; web/src/plan/feature/run-panel.tsx; web/src/plan/feature/run-panel.test.tsx; web/src/plan/feature/run-start-control.test.tsx; web/src/plan/feature/run-scope.ts; web/src/plan/feature/checklist-offers.ts; web/src/plan/feature/checklist-offers.test.ts; web/src/plan/feature/use-feature.ts; web/src/plan/chat/pressure/use-pressure.ts; web/src/plan/settings/**; web/scripts/hosted/journey-restart.mjs; web/scripts/hosted/journey-stop.mjs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-operation/surfaces.md |

        A struct literal or exhaustive match the compiler names in a file no row owns goes to the row whose change caused it; record the file in loom memory.
        INTEGRITY: these test edits are expected, and each event's reason names Decision 19 (the web fetch policy moves into loom's configuration): loom/src/plan_server/chat/tests_dispatch/fetches.rs and loom/src/plan_server/web_fetch/tests.rs. An event on any other file is a defect to revert.
        WEB DIST: do not commit web/dist (membership-and-roles runs in parallel; integration-verify rebuilds it). Build it locally for the journeys, then restore it as that stage does.
        AFTER THE WAVE: cargo fmt --all (in loom/); one loom check hosted-operation; review rounds (one on the stop sequence: lost wake-ups, a hook that never returns, a step over budget, the forced exit racing the normal stop, solo's drain unchanged; one on surfaces). FUNCTIONAL from the session shell, in this order: cd web && bun run build; cd loom && cargo build; scripts/hosted-journeys.sh --only stop --only restart loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys"; restore web/dist; record each outcome in loom memory. The stop journey runs claude: "fake" holding a turn for its 503, 200 and banner steps, and a never-finishing case that must exit within 25 to 28 s with status 0 and stopped in the log.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/src/plan_server/shutdown.rs"
        - "loom/src/plan_server/shutdown/steps.rs"
        - "loom/src/plan_server/shutdown_tests.rs"
        - "loom/src/plan_server/mod.rs"
        - "loom/src/plan_server/operation/**"
        - "loom/src/plan_server/router.rs"
        - "loom/src/plan_server/lifecycle.rs"
        - "loom/src/plan_server/loading.rs"
        - "loom/src/plan_server/hosted/run.rs"
        - "loom/src/plan_server/web_fetch/**"
        - "loom/src/plan_server/chat/fetch_cmd.rs"
        - "loom/src/plan_server/chat/tests_dispatch/fetches.rs"
        - "loom/src/plan_server/prereq.rs"
        - "loom/src/plan_server/prereq_tests.rs"
        - "loom/src/plan_session/bridge/**"
        - "web/src/plan/header/banners.tsx"
        - "web/src/plan/header/banners.test.tsx"
        - "web/src/plan/run/**"
        - "web/src/plan/feature/run-panel.tsx"
        - "web/src/plan/feature/run-panel.test.tsx"
        - "web/src/plan/feature/run-start-control.test.tsx"
        - "web/src/plan/feature/run-scope.ts"
        - "web/src/plan/feature/checklist-offers.ts"
        - "web/src/plan/feature/checklist-offers.test.ts"
        - "web/src/plan/feature/use-feature.ts"
        - "web/src/plan/chat/pressure/use-pressure.ts"
        - "web/src/plan/settings/**"
        - "web/scripts/hosted/journey-restart.mjs"
        - "web/scripts/hosted/journey-stop.mjs"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_cli"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "bun --cwd \"$PWD/web\" run typecheck"
          timeout_secs: 900
        - "bun --cwd \"$PWD/web\" run format:check"
        - "bun --cwd \"$PWD/web\" run lint"
        - command: "bun --cwd \"$PWD/web\" run test"
          timeout_secs: 2400
      before_stage:
        - command: "test -f loom/src/plan_server/hosted/oplog.rs && test -f web/scripts/hosted/harness.mjs"
          description: "hosted-core is merged"
      after_stage:
        - command: "rg -qF 'WritePendingText' loom/src/plan_server/shutdown.rs"
          description: "the stop sequence has the step plan 2 connects to"
      wiring:
        - source: "loom/src/plan_server/router.rs"
          pattern: "/healthz"
          literal: true
          description: "the router answers health checks before the gate"
        - source: "loom/src/plan_server/operation/stop.rs"
          pattern: "deadline::arm("
          literal: true
          description: "the first hosted SIGTERM arms the exit"
        - source: "loom/src/plan_server/operation/stop.rs"
          pattern: "HOSTED_DEADLINE"
          literal: true
          description: "the armed exit uses the pinned 25-second deadline"
        - source: "loom/src/plan_server/hosted/run.rs"
          pattern: "emit_hosted_warnings("
          literal: true
          description: "the hosted launch writes one operator warning per missing prerequisite"
        - source: "loom/src/plan_server/loading.rs"
          pattern: "OpEvent::Ready"
          literal: true
          description: "the operator log says ready where the load finishes"
        - source: "loom/src/plan_server/mod.rs"
          pattern: "read_configured("
          literal: true
          description: "solo reads the web fetch policy from loom's configuration at start"
        - source: "loom/src/plan_server/chat/fetch_cmd.rs"
          pattern: "is_hosted()"
          literal: true
          description: "Always allow is refused in hosted mode"
      artifacts:
        - "loom/src/plan_server/operation/stop.rs"
        - "loom/src/plan_server/operation/deadline.rs"
        - "loom/src/plan_server/operation/health.rs"
      contracts:
        - id: solo-fetch-policy-in-config
          file: loom/src/plan_server/web_fetch/contract_tests.rs
          scenario: "a solo planner on a TempDir git repository with no .loom/work and the user file redirected with user_config::redirect_user_config(<TempDir>/config.toml); after the token bootstrap (the holder's cookies), GET /api/web-fetch for the revision, then POST /api/web-fetch {mode: listed, domains: [example.com], revision: <it>} with Content-Type application/json; then GET /api/web-fetch; then a second planner on a repository whose .loom/work/config.toml exists and whose user file holds plan.web_fetch_mode = never, the same GET and POST; then a third save on the second planner after the project file is made read-only"
          rejects: "a policy saved to web-fetch.json in the runtime directory, always written to the user file, split across the two files, or applied after a failed write, instead of the user file holding plan.web_fetch_mode = listed and plan.web_fetch_hosts = example.com in [plan] and the GET answering the same with no web-fetch.json written; the second planner writing both keys to the project file's [planning] table with GET answering listed; and the third save answering an error with both files and the GET's policy unchanged"
        - id: stop-steps-run-in-order
          file: loom/src/plan_server/operation/contract_tests.rs
          scenario: "a Shutdown with one hook in each of FinishTurns, WritePendingText and Announce registered in that order, each recording its start and end instants, the Announce hook sleeping longest (150 ms) and the others 20 ms; begin() and join; a further hook for Announce registered after the Announce step has finished"
          rejects: "draining every hook concurrently, or a join that returns between steps, instead of each step starting after the previous step's hooks ended, the join returning only after the FinishTurns hook ended, and the late Announce hook run at once"
        - id: hosted-stop-exits-by-deadline
          file: loom/src/plan_server/operation/contract_tests.rs
          scenario: "deadline::arm(200 ms, finished false, exit sending its code on a channel); then a second arm with finished set to true at 50 ms; and the value of deadline::HOSTED_DEADLINE"
          rejects: "a deadline that waits for the drains or an unpinned cap, instead of exit(0) received within 1 s for the first, no exit for the second, and HOSTED_DEADLINE equal to 25 s"
        - id: readyz-follows-load-and-stop
          file: loom/src/plan_server/operation/server_contract_tests.rs
          scenario: "crate::plan_server::launch::start_hosted(Arc::new(HostedConfig::for_tests(..)), runtime, Arc::default(), a read-only check that blocks on a channel until the test releases it, then reports no missing prerequisite); GET /readyz and /healthz with no identity headers; release the check and wait for the load; GET both again; register a WritePendingText hook that blocks on a second channel, run begin_shutdown, then GET both again and send a chat Start for feature alpha over a connect_ws_as socket opened before the stop; release the hook"
          rejects: "readiness behind the identity gate, 200 during the load, or readiness unchanged by a stop, instead of 503 and 200 ok before the release, 200 ready and 200 ok after the load, 503 and 200 ok during the held drain, and the chat Start answered with ok false and the text \"The planner is restarting\""
        - id: always-allow-refused-when-hosted
          file: loom/src/plan_server/operation/server_contract_tests.rs
          scenario: "tests::support::serve_hosted(HostedConfig::for_tests(..)) with no chat session; ada's connect_ws_as socket sends the chat AllowFetchHost command for example.com"
          rejects: "a refusal that comes only from a missing chat or a role check, or a hosted planner that writes the host into the fetch policy, instead of the answer text exactly \"Set by your operator.\" and the stored policy unchanged"
        - id: hosted-hides-run-controls
          file: web/src/plan/run/hosted.contracts.test.tsx
          scenario: "renders the metaplan page's Run row and its checklist offers (start_run, pressure_test) and a written plan's pressure-test action with a hosted ServerInfo"
          rejects: "hiding only the run dialog button, instead of no run, pressure-test, Abandon, commit or dashboard control, no text \"Run\" or \"Start a run\", and no fetch of /api/run/state"
        - id: operator-settings-read-only-when-hosted
          file: web/src/plan/run/hosted.contracts.test.tsx
          scenario: "opens Settings with a hosted ServerInfo and a fetch policy of listed hosts"
          rejects: "an editable host list, instead of the hosts shown under \"Set by your operator\" with no input or save control"

    - id: integration-verify
      name: "Integration verification"
      summary: "Runs the whole gate once, rebuilds the web bundle, reviews identity and access for security, checks the hosted journeys and confirms sections 01, 02 and 09's operating parts are met."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-security-audit"]
      working_dir: "."
      dependencies: ["membership-and-roles", "hosted-operation"]
      description: |
        Final verification of doc/plans/planner-collaboration/PLAN-hosted-foundation.md. Verify FUNCTIONAL INTEGRATION, not just tests passing. NEVER Claude Code auto-memory.
        CONTEXT: read the plan's Overview, Decisions and Interfaces sections by line range, loom memory show --all (interface-drift and journey notes first), doc/loom/knowledge/INDEX.md and only the relevant sections.
        WEB DIST: you build it (no subagent does): cd web && bun run build after the last code change and before the final review round, then commit web/dist with the stage (the parallel stages did not); a rebuild after that round needs a fresh review.
        BUILD AND TEST (zero tolerance, nothing is pre-existing): run loom check integration-verify once beside the final review round; fix every failure through an engineer agent and re-check only failed criteria with --criterion <n>.
        CODE REVIEW: parallel loom-code-reviewer subagents: (1) security, with the loom-security-audit skill: identity (assertion algorithm and audience, header trust, forwarded origin, open-planner cookie), the not-signed-in path, access on every route, command and frame, read paths as a non-member, records file permissions and SQL parameters, the operator log never carrying document or chat text; (2) architecture: solo unchanged (diff every solo path), interfaces match common.md for plans 2 and 3, maintainability; (3) tests: each contract fails on its named wrong implementation. Every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL from the session shell, in this order: cd web && bun run build; cd loom && cargo build; cd loom && cargo audit --no-fetch; scripts/hosted-journeys.sh loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys" (all journeys); a manual hosted start with an unreachable key source (exits non-zero naming plan.key_source); loom plan --hosted --help. Record outcomes and the commit SHA reviewed in loom memory; the CI job "Hosted journeys" must be green on that SHA before the plan branch merges (say so in memory if this session cannot run Chrome).
        SPEC CONFORMANCE: walk section_01, section_02 and the section_09 headings on the Implements line, every Settings pane against section_01 "Planner settings" (Decision 26: planner-wide settings read-only in hosted mode, per-person reading preferences kept in the browser), and doc/product/feat-planner/section_12.md where it says the web fetch policy belongs to the project (Decision 19 moves it into loom's configuration); fix the code for each gap or record a spec-conformance question.
        Record discoveries to loom memory for knowledge-distill, including stale knowledge: loom memory note "stale-knowledge: ...".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - "cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources"
        - command: "./scripts/flake-check.sh --runs 10 plan_server::hosted:: plan_server::operation:: plan_server::shutdown"
          timeout_secs: 3600
        - command: "bun --cwd \"$PWD/web\" run check"
          timeout_secs: 2400
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/hosted-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r "$d" dist'
          timeout_secs: 900
        - command: "cargo build --manifest-path loom/Cargo.toml && ./loom/target/debug/loom plan --help | rg -qF -- '--public-url'"
          timeout_secs: 1800
      wiring_tests:
        - name: "hosted flags are registered"
          command: "./loom/target/debug/loom plan --help"
          success_criteria:
            exit_code: 0
            stdout_contains: ["--hosted", "--trusted-proxy", "--sign-out-url"]

    - id: knowledge-distill
      name: "Knowledge distillation"
      summary: "Records how hosted mode works (identity, records store, access, frame filtering, stop steps) for the next two plans, and documents running a hosted planner."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; lean on the memories and keep code spot-reads narrow.
        START with loom memory pending --group; read the plan's Overview, Decisions and Interfaces by line range and the knowledge sections it touches.
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>"; plan-server.md "Gate order", "Shutdown" and "Presence and authoring", and planner-web-shell.md "Header and dock" (Share is gone) are expected to need it, and architecture/planning-session-bridge.md, which says the web fetch policy lives in web-fetch.json and belongs to the project (Decision 19 moves it into loom's configuration).
        Then a tier-2 topic architecture/planner-hosted-mode (identity gate and modes, records store and schema parts, missing features and clear_feature, RouteAccess and permits, AccessCheck, command check and frame scopes, push, operator log, stop steps, harness), with a blurb and a 2-4 line summary in architecture.md; mistakes as ## headings with What happened, Why, Prevention, Fix; interface drift recorded by the later stages' first steps belongs in the topic as current truth.
        README.md: a "Hosted planner" section covering loom plan --hosted and its flags --public-url, --provider, --trusted-proxy and --sign-out-url; the plan.* keys (plan.provider and the rest) and where they live; providers and trusted proxies; the open planner warning; health checks; the operator log; SIGTERM, with the sentence "Set terminationGracePeriodSeconds: 30 or more, since the planner exits at most 28 seconds after SIGTERM."; the runtime directory on a persistent volume; the sentence "Back up the runtime directory and the repository together."; a recommendation that nested codebases be git submodules of the top repository, since only submodules record which version of each codebase the project holds (section 09 "The repository"); the sentence "Settings apply at restart."; the sentence "/tmp must be writable: the planner keeps its save lock there."; a list headed "Left to the hosting environment" naming the checkout, TLS and the Claude credentials; and that git push --mirror publishes refs/loom/ (metaplan "Versions in git"). CONTRIBUTING.md: how to run scripts/hosted-journeys.sh.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> right after the write; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "test -f doc/loom/knowledge/architecture/planner-hosted-mode.md"
        - "rg -qF 'loom plan --hosted' README.md"
        - "rg -qF -- '--public-url' README.md"
        - "rg -qF 'plan.provider' README.md"
        - "rg -qF -- '--trusted-proxy' README.md"
        - "rg -qF -- '--sign-out-url' README.md"
        - "rg -qi 'submodule' README.md"
        - "rg -qF 'Back up the runtime directory and the repository together' README.md"
        - "rg -qF 'terminationGracePeriodSeconds' README.md"
        - "rg -qF 'Settings apply at restart' README.md"
        - "rg -qF '/tmp must be writable' README.md"
        - "rg -qF 'Left to the hosting environment' README.md"
        - "rg -qF 'scripts/hosted-journeys.sh' CONTRIBUTING.md"
        - "! rg -qF 'web-fetch.json' doc/loom/knowledge/architecture/planning-session-bridge.md"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-03: Claude fable, Codex gpt-6.2-astra; 1 round, review addressed
