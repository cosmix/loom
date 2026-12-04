# PLAN: Hosted Foundation

Implements: section_01, section_02, section_09#what-a-hosted-planner-does, section_09#the-repository, section_09#operating-the-process, section_09#stopping, section_09#restart-and-recovery, section_09#records-and-retention, section_09#security-in-operation, section_09#left-to-the-hosting-environment

Settled: e72b4eb58e89 stub f131431e6edc upstream acfca3a60c78

## Overview

This plan delivers hosted mode of `loom plan`: `loom plan --hosted` behind an organisation's
sign-in provider (or open, with nicknames), a person on every request and WebSocket, the SQLite
records store, the planner-wide superowner and owner levels and per-feature roles enforced on
every route, command and frame, and the operation a container platform expects (health checks, an operator log, an ordered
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

In scope: everything the metaplan's entry "1. Hosted foundation" lists: mode and configuration
(the "Superowners" setting included), identity (signed assertion, trusted headers for every named
provider kind including Microsoft Entra application proxy, open planner, not-signed-in screen,
sign-out, closing live connections within 5 minutes), the records store with people, levels,
roles and their logs, levels and roles (the first sign-in raise, the People dialog, creation by
superowners and owners, the Roles control with grants to people and groups, role changes and
lowering one's own role, owner and superowner protection, features without owners run by
superowners, changes reaching open views within 5 seconds, the per-feature check on every route,
WebSocket command and frame, every signed-in person reading every feature, a missing feature
answering like one that never existed), operation (health checks, operator log, SIGTERM sequence,
refused execution, repository rules, runtime directory, read-only banner, reconnect after
restart) and the hosted test harness with its sign-in, open-planner, level, role and viewer
journeys.

Not in scope: live co-editing, presence, versions and the write path the SIGTERM step calls (plan
2); chat rooms, concurrent sessions, the turn cap, comments, reviews, settle and commit authorship,
the inbox (plan 3). Section 09's restart rules for live text and chats are completed by plans 2 and
3; this plan gives them the stop step and the reconnect. The presence mark in the roles list is
drawn by this plan's dialog from `presentPeopleAtom` and filled by plan 2 (Decision 27).

Intended, not built: a per-session read fence. A hosted chat's Claude session reads the whole
checkout (`SessionScope::Open` names no feature, the session's read denials in
`plan_session/sandbox/reads.rs` name no feature directory, and git objects stay readable), so a
chat in one feature can have Claude quote another feature's documents. Features are not secret
from each other: every signed-in person reads every feature
([section 02](../../product/planner-collaboration/section_02.md#what-every-person-sees),
[section 09](../../product/planner-collaboration/section_09.md#claude-sessions)). No stage limits
what a session reads by feature.

## Decisions

Technical choices this plan makes; each is binding on the stages.

1. **Where hosted code lives.** `loom/src/plan_server/hosted/` (config, check, identity, access,
   oplog, push, and membership (levels and roles) from stage 2), `loom/src/plan_server/records/` (the store) and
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
   rows, so an upgrade that adds chat tables keeps levels and roles. The part diff is computed outside
   any transaction; when a drop is needed the store first writes a copy of the whole database
   (`VACUUM INTO` a bound parameter naming `records.sqlite.<UTC timestamp>.old`, a name that does
   not exist yet), sets the copy to mode 0600, then opens the transaction. A copy that fails
   ends the open with an error before any drop: the rows and `meta` stay as they were and the
   planner does not start. All of it runs after `run_hosted` holds the planner lock, so no second
   process opens the store meanwhile. `OpEvent::Start` carries `records_reset` (the reset part
   names) and `records_backup` (the copy's absolute path, or null). Tables whose name starts with `sqlite_` are never listed for a
   part. Parts never reference another part's tables (no cross-part foreign keys), so each can be
   reset alone. Levels and roles are two parts of their own (`levels`, `roles`): the planner's
   database is the only place they are kept and the sign-in provider cannot rebuild them, so an
   upgrade that changes chats or reviews never clears who runs the planner or who may edit a
   feature. An upgrade that resets `levels` reopens the first sign-in raise and the operator log
   warns at that start (Decision 15); one that resets `roles` leaves every feature without owners,
   which superowners then run (section 09 "Records and retention"). `Records::read` and `Records::write` take closures returning
   `Result<T, E>` with `E: Into<anyhow::Error>`; `write` rolls back on any `Err`.
   The runtime directory is solo's `<loom user dir>/plan/<project key>`. `plan.runtime_dir`
   names a directory that stands in for the loom user directory: the runtime directory is then
   `planning::runtime::runtime_paths_under(<dir>, root)`, that is `<dir>/plan/<project key>`, so
   `records.sqlite` and its `.old` copies fall under the planning sessions' read denial of
   `<dir>/plan`. `check()` refuses a repository inside `<dir>/plan`.
10. **A missing feature's records are hidden, and cleared only when its name is reused**
    (section 02, "Deleting a feature"). Nothing is deleted when a feature's directory leaves the
    checkout: `ctx.access()` treats a feature with no directory as one that does not exist, for
    every person, so every read path, frame and route already hides it, and its rows return with
    the directory.
    `records::deletion::clear_feature(tx, feature)` deletes the rows of every `FeatureTable` for
    that name inside the caller's transaction and returns the count; feature creation then runs
    the `records::on_feature_deleted` hooks (plan 2's hidden refs) and logs a line. Its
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
    Visibility is narrow in this model: every signed-in person sees every existing feature, so the
    scopes hide only a missing feature's frames and the kickoff chats and drafts other people
    started. Role changes use two frames: `membership_changed` (`Direct`, to the person whose own
    grant changed) and `members_changed` (`Feature`, to every open view of the feature); a level
    change sends `level_changed` (`Direct`) to its subject. No checklist or tree refresh follows a
    role or level change, since neither changes what a person sees. A new variant cannot compile
    without a scope.
13. **A missing feature and one that never existed are one answer**: the same status, body and
    page, "No feature here." (section 02 "What every person sees", "Deleting a feature"). Nobody is
    refused a feature that exists for want of a grant: a person with none is its viewer.
14. **Feature creation** records a pending creation at kickoff confirmation, before the bridge
    send, keyed by the kickoff's session id (`pending_creations.kickoff`); a failed send, or a
    confirmation that rolls back, removes it, and discarding or setting aside that kickoff
    removes the row of that session. A pending row is fulfilled only by a batch that adds the
    kickoff's own document (`scope::kickoff_target(size, name).document`) while no document
    carried that name in the previous project snapshot and the document is not in `HEAD`'s tree
    (`git cat-file -e HEAD:<path>` fails): a kickoff writes a new, uncommitted vision, while a
    feature restored by a checkout or a branch switch arrives committed. A restored feature
    deletes the pending row and keeps its old roles and log. When fulfilled, any records left under the name by an
    earlier, missing feature are then cleared (Decision 10) and the pending creator becomes its
    only owner, in one `Records::write` transaction that also deletes the pending row (the
    `on_feature_deleted` hooks run after it commits). Otherwise the row and the existing
    grant rows stay as they are. Rows expire after 1 hour. A name is taken
    when `project.tree.feature_names()` (`DocTree::feature_names`) contains it. A directory that
    appears with no pending creation and no recorded roles (there before the hosted planner first
    started, arrived or renamed through git) has no owner: everyone views it and superowners run
    it (section 02 "Creating a feature"); nothing sweeps it. The kickoff writes the vision after
    confirmation, so the creator's owner grant cannot be written for a directory that does not
    exist yet. The creator's grant fires one `membership::on_change` event (`Granted`). Only a
    superowner or owner may create (`creation::may_create`).
15. **Levels.** A person is a superowner when `plan.superowners` names their stable id, or their
    email ignoring case (stable id only with `entra-app-proxy`, Decision 30); else their `levels` row decides (superowner, owner or none). The `levels`
    part starts with its first sign-in raise open; `install` closes it when `plan.superowners` is
    set, so the setting stops anyone being raised by signing in first. While it is open, the first
    admitted request of any person raises that person to superowner, in one `Records::write` that
    re-checks the rule, then closes it; the raise rides on `levels::level_of`, which every
    identified request reaches through `server_info` and the access check, so after an upgrade
    reset the levels the next person to sign in is raised even though they are known already.
    The raise is lazy, in `level_of`, instead of in the new-person hook, because a returning
    person never fires that hook. At start, an open raise with no superowner writes an
    `OpEvent::Warning` saying the next person to sign in becomes superowner and naming
    `plan.superowners`. Superowners act as `Owner` of every feature and edit standalone plans,
    and only they change levels; nobody lowers another superowner; a superowner steps down to
    owner or none only while another superowner exists (configured ones count, signed in or not),
    and a configured superowner cannot step down in the app (409 `configured_superowner`): the
    operator edits the setting and restarts, which is also how a planner whose superowners have
    all gone gets one back. Owners (the level) create features and edit standalone plans;
    lowering an owner leaves their feature grants as they are. Levels are given only to people who
    have signed in (`people` rows), apart from the configured ones. The People dialog lists
    everyone who has signed in, so a superowner raises people from it, and an unknown name there
    is refused (section 02 "Superowners and owners"). `last_seen` is updated at most once a minute per person; a request whose
    provider profile (display name, email, avatar, groups) differs from the last one written is
    upserted at once, so a change at the provider shows on the next request (section 01), and
    `role_of_id` reads a person's groups from that row.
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
    settles, role and level changes and reading continue; Claude-bound commands (starting a chat, sending to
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
    so the membership-and-roles and operation stages add their journeys in parallel. Their journeys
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
    typed `Slot<T>` field per service. `membership::on_change` and `levels::on_level_change` keep
    their hooks in a `Slot` field on `Services`; a later plan keeps its per-context state in its own `Slot<T>` field there.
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
27. **The Roles dialog takes plan 2's presence through one atom.** `members/presence.ts`
    exports `presentPeopleAtom: Atom<ReadonlySet<string>>` (person ids present on the dialog's
    feature now), a writable atom holding an empty set in this plan. Each roles-list row renders
    the "Here now" mark (`aria-label="Here now"`) when its `person.id` is in the set. Plan 2's
    `live-presence` writes the atom from its presence registry, keyed by the stable person id
    (blocking note for `PLAN-hosted-live-collaboration.md`, below).
28. **A claimed grant keeps its one log row.** `role_log` has an `invitee` column (the typed
    text of a pending grant, else null). A grant to someone not yet signed in writes its `granted`
    row with `subject` = the invitee text and `invitee` = the same text; when that person is first
    seen, the claiming transaction moves the `pending_grants` rows into `role_grants` and sets
    `subject` to the person id on those `granted` rows (actor, `invitee` and `at` unchanged),
    writing no second row. Plan 3 derives exactly one item per row keyed by `subject`, so a
    pending grant becomes one inbox item for the stable id and stays one after a restart or an
    email change.
29. **Grants, not memberships.** Every signed-in person is a member and viewer of every feature
    that exists, so nothing is stored for a viewer: `role_grants` holds commenter, editor and
    owner grants to people, `group_grants` commenter and editor grants to provider groups, and
    lowering a subject to viewer deletes its row. A person's role is the highest of their grant
    and their groups' grants (groups from the request in `role_of`, from the `people` row in
    `role_of_id`); a superowner is `Owner` everywhere. One route, `POST /api/roles/set`, grants,
    changes and lowers; its owner check (nobody lowers another owner, superowners included) runs
    inside the write. A person may lower their own grant whatever their role; a role held through
    a group stays. Grant and change share the one route: a grant to someone who already holds a
    role changes it, with no second grant and no error. There is no removal, leaving, last-owner rule,
    orphan period, default owner or Take ownership: a feature that loses its owners is run by
    superowners (section 02 "Changing roles").
30. **Microsoft Entra application proxy** is provider kind `entra-app-proxy`, trusted-headers mode
    only, with loom's documented header names (`X-Entra-User-Id` from `user.objectid`,
    `X-Entra-User-Name`, `X-Entra-User-Email`; no avatar or groups header by default) that the
    operator configures in Entra's header-based single sign-on and may rename with the field keys.
    Its trusted proxy is the connector's address; its default sign-out URL is
    `https://login.microsoftonline.com/common/oauth2/v2.0/logout` whatever host the request
    reached, and `--sign-out-url` overrides it (section 01 "Requests without an identity"). Azure
    App Service and Container Apps "Easy Auth" is not a provider kind (section 01 "Sign-in
    providers"). Documented default names instead of a required id-field setting, so a common
    Entra deployment needs no loom configuration beyond `--provider`; Entra lets the operator name
    each header freely, so the defaults are entered there. Microsoft's header-based single sign-on
    documentation (checked 2026-12-03) is silent on whether the connector replaces, strips or
    passes through a header of the same name sent by the client, and on a sign-out address for
    application proxy apps. Against a forged header loom therefore relies on its own rules:
    with `entra-app-proxy` the up-front check refuses to start without `--trusted-proxy` (the
    connector's address); with it an email never identifies a person
    (`HostedConfig::email_identifies()` is false): `plan.superowners` entries, grants and pending
    grants match the Entra object id only, so an email header left unconfigured in Entra cannot
    make anyone a superowner or give them a role (section 01 "Sign-in providers", section 02
    "Granting roles"); every identity header
    loom reads must be configured in Entra's header single sign-on (a header loom reads that Entra
    does not set may arrive from the client); and in headers mode, for every provider kind, a
    request carrying any configured identity header more than once is refused as not signed in
    (reason word `duplicate_header`), so a connector that adds its header beside the client's copy
    cannot be confused. Entra can send groups as a "Group Header" (group object ids, or display
    names for "Groups assigned to the application"); above 150 to 200 groups it sends none. There is
    still no default groups header: the operator names one with `plan.groups_field`, and the
    operator guide recommends "Groups assigned to the application" and warns that a person over the
    limit loses every role held through a group. The README (knowledge-distill) documents all of
    this and gives the forgery check an operator runs on each Entra deployment: send forged id,
    name and email headers through the public URL and confirm `/api/me` still names the signed-in
    person. Loom relies on the connector replacing a header it injects that the client also sent,
    as every identity-header proxy does; the check is the operator's confirmation of that on their
    deployment, and no release waits on a tenant test.
31. **Workers run on Codex; Claude orchestrates, reviews and verifies.** The operator chose to put
    as much of the implementation as possible on Codex `gpt-6.2-astra` and `gpt-6.2-sol`, at
    effort `xhigh`. Every stage except knowledge-distill lists `implementers: ["claude", "codex"]`,
    and each stage description carries the rules as its `LANES` line.
    - Units where a wrong design is expensive and tests may not catch it run on `gpt-6.2-astra`:
      identity and gate (signatures, header trust, origin, the request path every refusal crosses),
      enforce (the guard every plan relies on) and stop-sequence (ordered concurrent drains and a
      forced exit). Every other unit runs on `gpt-6.2-sol`.
    - The stage's main agent (Claude) keeps the foundation steps, `cargo add` and module roots,
      splits each unit into Codex jobs, and runs every test, `cargo fmt`, `oxfmt`, the `web/dist`
      build and the journeys, because Codex workers compile only.
    - A job is one concern of about four file changes, taken from the brief in its order, with the
      brief and `common.md` passed by absolute path. A unit's next job starts when its previous one
      returns, and at most six Codex jobs run at once (the measured fan-out limit). A job that times
      out is re-split against the partial tree, never sent again as it was.
    - Before each job the main agent adds every `interface-drift:` memory that touches its brief
      to the job prompt; the landed name wins over the brief's.
    - Fix chain for a failing test or a review finding: a `gpt-6.2-sol` job with the output
      (`gpt-6.2-astra` first for a security, concurrency or data-loss finding); a second failure,
      or a finding still open after one fix, goes to `gpt-6.2-astra` with both attempts; then
      `loom-senior-software-engineer` at effort high; then `loom-advisor`.
    - Claude keeps judgement: the contract session writes the contract tests, every review round is
      `loom-code-reviewer` on opus (security rounds with `loom-security-audit`), integration-verify
      is a Claude session, and knowledge-distill stays a single Claude agent.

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
| `HostedConfig` (`version_pause`, `inbox_read_period`, `claude_turns`, `web_fetch`, `superowners`) | hosted-core | plans 2, 3 |
| No extension map: per-context state is a typed `Slot<T>` field in `plan_server/services.rs`, which the later plan's stage lists in `files:` | hosted-core | plans 2, 3 |
| `records::Records` (`of`, `read<T, E>`, `write<T, E>`), `SchemaPart`/`FeatureTable`, `all_parts()`, `on_feature_deleted`, `people` table, `people::get`, `people::get_many` | hosted-core | plans 2, 3 |
| `RouteAccess`, `Action`, `FeatureRole`, `permits`, `Target`, `TargetFrom` | hosted-core | plans 2, 3 declare their routes |
| `POST /api/save` stays a hosted route with its hash check; plan 2 re-routes its write through its live document and keeps contract `role-table-enforced-on-routes` passing unchanged | hosted-core | plan 2 |
| `PlanContext::refuse_if_stopping`, `refuse_claude`, `acts_as_holder` | hosted-core | plans 2, 3 refuse work while stopping or without Claude |
| `ctx.access()` (`require`, `require_for_id`, `role_of`, `role_of_id`, `visible`), `AccessDenied::{NotFound, RoleTooLow, ReadOnlyDocument}`, `denied_text`, `frames::scope_of(ctx, msg)` with `FrameScope::Direct` for one-connection frames | membership-and-roles | plans 2, 3 check commands and ids and add a scope per new frame |
| `hosted/access/commands.rs` (`check_command`): later plans add their command arms there and list the file in their stage | membership-and-roles | plans 2, 3 |
| `hosted::push::to_person`, `close_stale` (hosted-core), `to_members` (membership-and-roles; every open view of an existing feature) | both | plan 3 (chats, prompts, inbox) |
| `role_grants`, `group_grants`, `pending_grants`, `role_log` (with `subject_kind` and `invitee`; a claimed grant's row carries the person id as `subject`, Decision 28) tables; `membership::on_change` with `MembershipChange { feature, subject: RoleSubject::{Person, Group}, kind: Granted \| RoleChanged, role: FeatureRole, actor }`, its hooks run after the change commits, once per change, proven by contract `membership-hooks-see-committed-change` | membership-and-roles | plan 3 (inbox items, reviews withdrawn when a person drops to viewer); plan 2 (editor turns read-only) |
| `levels`, `level_log` tables; `membership::levels::{PlannerLevel, level_of, level_of_id, on_level_change}` with `LevelChange { person, level, actor }`; `HostedView.level`; frame `level_changed` | membership-and-roles | plan 3 (inbox items for level changes) |
| `user_config::set_scoped_all` (one atomic write of several keys to one file) | hosted-core | hosted-operation's fetch policy save |
| The Roles dialog (`web/src/plan/members/roles-dialog.tsx`) draws "Here now" on each row whose person id is in `presentPeopleAtom` (`web/src/plan/members/presence.ts`, empty here); plan 2 writes the atom (Decision 27) | membership-and-roles | plan 2 |
| `GET /api/people?q=` (every signed-in person; display name and email) | membership-and-roles | plan 3 (the mention list offers everyone who has signed in) |
| `tests/support.rs` `serve_hosted`, `get_as`, `post_as`, `connect_ws_as` (hosted-core), `serve_hosted_with(superowner, grants)`, `post_as_in` (membership-and-roles); harness `h.grant` (needs `config.superowners`) | hosted-core; membership-and-roles | plans 2, 3 tests and journeys |
| `hosted::oplog::emit(&OpEvent)` | hosted-core | plan 3 adds per-turn lines |
| `ShutdownStep::WritePendingText` (8 s budget), `register_step`; drain-caused ends carry `EndCause::Draining`, which later plans treat as interrupted by a restart | hosted-operation | plan 2 connects its write path; plan 3 restores chats |
| `scripts/hosted-journeys.sh` (`--only <name>`), `web/scripts/hosted/harness.mjs` (`startHosted` returning `cookieFor`, `origin`, `plannerUrl`, `fetchAs`); later plans may add exports to `harness.mjs` and name the file in their rows | hosted-core | plans 2, 3 add journeys, load and restart runs |

### Required sibling-plan amendments (blocking)

These are changes the sibling plans must make before they execute; this plan does not edit them.

1. **`PLAN-hosted-live-collaboration.md`, stage `live-presence`:** write
   `presentPeopleAtom` (`web/src/plan/members/presence.ts`, Decision 27) from the presence
   registry for the open Roles dialog's feature, keyed by stable person id; list
   `web/src/plan/members/presence.ts` in its `files:`; add an acceptance contract on the real
   dialog (`roles-dialog.tsx`): a second person's tab joins (the mark shows), their last tab
   leaves (the mark stays through the presence grace period, then goes).
2. **`PLAN-hosted-rooms-and-reviews.md`, stage `chat-rooms`:** concurrent sessions break
   Decision 12's premise that a chat delta belongs to the running chat; give chat frames a
   session id and scope them by that session's feature in `hosted::access::frames::scope_of`.
3. **`PLAN-hosted-rooms-and-reviews.md`, stage `inbox`:** derive "role granted or changed"
   items from `role_log` rows whose `subject_kind` is `person`, keyed by `subject` (the person id
   once claimed, Decision 28), and "level changed" items from `level_log`; the `invitee` column
   holds the typed address and is never matched against the person. There is no removal item,
   and every item stays readable to its person, since nobody loses sight of a feature.
4. **Both siblings' first-step preflights** check this plan's merged consumer surface, not
   files that exist in solo: `loom/src/plan_server/hosted/membership/mod.rs` (`on_change`),
   `loom/src/plan_server/hosted/membership/levels.rs` (`on_level_change`),
   `loom/src/plan_server/hosted/push.rs` (`to_person`, `to_members`), `tests/support.rs`
   (`serve_hosted_with`, `connect_ws_as`), `web/scripts/hosted/harness.mjs` (`grant`) and the
   passing contract `membership-hooks-see-committed-change`.
5. **Both siblings:** the role model is section 02's grants (Decision 29). Replace every check of
   "member or not" with the role: a signed-in person with no grant is a viewer of every existing
   feature, `AccessDenied::NotFound` (was `NotMember`) answers only for a missing or unknown
   feature, and a role drop is a `MembershipChange` with `kind: RoleChanged` and `role` below
   the old one (there is no `Removed`, `Left`, `Invited` or `TookOwnership`, and `role` is never
   null). A group's change arrives as one event with `RoleSubject::Group`; code that must react
   per person (plan 2's editor turning read-only, plan 3's review withdrawal) also rechecks
   `ctx.access().role_of(..)` on the person's next action. Journeys set roles with
   `h.grant(feature, personId, role)` and `config: { superowners: "<id>" }`, never
   `default_owner`.
6. **`PLAN-hosted-rooms-and-reviews.md`, stage `comments-reviews`:** withdraw a pending review
   request when its reviewer's grant drops to viewer (`RoleChanged` with `role` `Viewer`), shown
   as "withdrawn: can no longer comment" (section 02 "Changing roles"). Stage `inbox` and the
   comment composer: the mention list offers everyone who has signed in (`GET /api/people`,
   section 08 "What reaches the inbox"); a review is still requested only from people who can
   comment.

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
config (Codex sol), identity (Codex astra: signature, header-trust and origin decisions), gate
(Codex astra: the request path every refusal crosses), records, access, web and harness (Codex
sol), as Decision 31 sets out. The foundation step (the orchestrator) runs `cargo add` for `rusqlite` and
`jsonwebtoken` and declares the new modules, so no two workers write `Cargo.toml` or a module root.

Risk walk: untrusted input (assertions, headers, nicknames) -> `assertion-rejects-foreign-audience`
(with its admitting case), `assertion-rejects-foreign-issuer`, `assertion-rejects-hmac-algorithm`, `headers-ignored-from-untrusted-peer`,
`origin-must-match-public-origin`, `large-head-admitted-when-hosted`; configuration propagation ->
`entra-app-proxy-defaults`, `config-cli-project-scope`, `hosted-file-setting-beats-flag`, `hosted-project-file-beats-user-file`,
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

### 2. membership-and-roles — superowner and owner levels, roles per feature, the role check everywhere, the Roles control

Implements (stage:membership-and-roles): section_02, section_09#security-in-operation

Adds the levels (the first sign-in raise, `plan.superowners`, the People dialog with its level
log, stepping down, superowner protection) and the roles (grants to people, including people not
yet signed in, and to provider groups; changes and lowering one's own role; owner protection;
the role log), feature creation by superowners and owners, features without owners run by
superowners, `ctx.access()` with the check on every route, WebSocket command and broadcast frame,
every signed-in person reading every existing feature, a missing feature answering exactly like
one that never existed, role and level changes pushed to open views, the Roles control,
role-aware controls, Home's role labels and the "Start a conversation" card for superowners and
owners only, the "No feature here." page, and the level, role, viewer and Claude-absent journeys.
Separate from hosted-operation because the two write disjoint files and run in parallel;
separate from hosted-core because it needs the identity gate and the route declarations merged
(Q1).

Workers (briefs under `.../membership-and-roles/`): enforce (Codex astra: the guard every plan
relies on), read-paths, membership, members-ui and journeys (Codex sol). Its first
step checks hosted-core's merged names against the pinned interfaces and records drift in loom
memory; its foundation step then adds the membership module, the `roles` and `levels` schema
parts and the three frames, so enforce and membership compile against each other from the start.

Risk walk: untrusted input and reachability -> `viewer-reads-every-feature` (every GET route as a
person with no grant, each answered), `missing-and-unknown-feature-look-alike`,
`role-table-enforced-on-routes`, `standalone-plans-need-owner-level`, `chat-commands-checked`,
`claude-absent-keeps-saves`, `creation-needs-owner-level`, `group-role-applies-to-members`;
privilege -> `nobody-lowers-another-owner`, `last-superowner-cannot-step-down`,
`first-sign-in-becomes-superowner`; lifecycle and concurrency -> `doc-change-reaches-viewers`,
`kickoff-chat-reaches-starter-only` (and reaches the starter), `server-stopping-reaches-everyone`,
`lowering-pushed-to-person`, `grant-applies-at-first-sign-in` (one log row),
`pending-grant-claimed-after-install`, `missing-feature-hidden-then-returns`,
`new-feature-under-old-name-inherits-nothing`, `restored-feature-keeps-its-roles`; consumer
contract -> `membership-hooks-see-committed-change`, `role-row-shows-presence`; configuration
propagation -> `superowners-setting-read`, `unowned-feature-run-by-superowners`; web reachability
-> `lowered-role-hides-controls`, `viewer-sees-no-edit-controls`, `start-card-needs-owner-level`,
`group-field-only-when-groups-reported`, `people-dialog-controls-for-superowners`.

### 3. hosted-operation — stopping, health, what a hosted planner refuses and shows

Implements (stage:hosted-operation): section_09#what-a-hosted-planner-does, section_09#operating-the-process, section_09#stopping, section_09#restart-and-recovery

Adds the ordered stop steps with the `WritePendingText` hook point and the 25-second deadline, `/healthz`
and `/readyz`, the hosted read-only banner and its operator log lines, the restarting banner,
hidden run, pressure, Abandon, commit and dashboard controls, operator-only settings shown
read-only, the web fetch policy moved into loom's configuration in both modes, chat's "Always
allow" refused in hosted mode, reconnect after restart verified, and the stop and
restart journeys. Parallel with membership-and-roles (disjoint files, Decision 21); after
hosted-core for its operator log, mode and harness (Q1).

Workers (briefs under `.../hosted-operation/`): stop-sequence (Codex astra: ordered concurrent drains
and a forced exit), surfaces (Codex sol).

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
writable `/tmp`, what the hosting environment provides, and the Entra rules and forgery check of
Decision 30); corrects the knowledge that says the web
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
| tmux for `claude: "fake"` journeys | session shell, CI | the levels, roles, viewer and stop journeys use `claude: "fake"` and fail naming the missing prerequisite; the others default to `claude: "none"`; the http-smoke run needs neither Chrome nor tmux |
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
  auto_merge: null
  sandbox:
    enabled: true
    auto_allow: true
    allow_unsandboxed_escape: false
    excluded_commands: []
    filesystem:
      deny_read:
      - ~/.ssh/**
      - ~/.aws/**
      - ~/.config/gcloud/**
      - ~/.gnupg/**
      deny_write:
      - ../../**
      allow_write: []
    network:
      allowed_domains:
      - crates.io
      - index.crates.io
      - static.crates.io
      - registry.npmjs.org
      additional_domains: []
      allow_local_binding: true
      allow_unix_sockets: []
      allow_all_unix_sockets: false
    linux:
      enable_weaker_nested: false
    command_confinement: confined
  ratchet_files:
  - loom/maintainability-baseline.txt
  - doc/loom/knowledge/check-baseline.txt
  provision:
  - working_dir: web
    command: >-
      test ! -e .npmrc && test ! -L .npmrc && bun install --frozen-lockfile
      --ignore-scripts --backend=copyfile --config=/dev/null
  stages:
  - id: hosted-core
    name: "Hosted core: mode, identity, records, route access, harness"
    description: |
      Build stage 1 of doc/plans/planner-collaboration/PLAN-hosted-foundation.md. Read its Decisions and doc/plans/planner-collaboration/briefs/hosted-foundation/common.md first; the product contract is doc/product/planner-collaboration/section_01.md, section_02.md (roles table) and section_09.md.
      Use parallel subagents and skills to maximize performance.
      LANES (plan Decision 31): every worker row runs on Codex with the model its Tier names (codex astra = gpt-6.2-astra, codex sol = gpt-6.2-sol) at effort xhigh, started through loom's Codex lane with its brief and common.md passed by absolute path. Split each unit into jobs of one concern, about four file changes each, in the brief's order; a unit's next job starts when its previous one returns; at most six Codex jobs run at once. Put every interface-drift memory that touches a brief into its job prompt; the landed name wins over the brief's. Codex compiles only: you run every test, cargo fmt and oxfmt after the jobs, and a brief's "passes" lines are your checks. A timed-out job is re-split against the partial tree, never sent again as it was. FIX CHAIN for a failing test or a review finding: a codex sol job with the output (codex astra first for a security, concurrency or data-loss finding); a second failure of the same test, or a finding still open after one fix, a codex astra job with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Every review round stays on loom-code-reviewer (opus).
      PATHS: working_dir is the repository root; Rust lives in loom/, the app in web/. Locate every seam with loom map --outline / --find-all before briefing; line numbers in briefs are advisory.
      PUBLIC SURFACE (the contract session writes the contracts from this text and common.md "Pinned interfaces" before any code):
      - loom::plan_server::hosted::config::HostedConfig with #[cfg(test)] HostedConfig::for_tests(repository: PathBuf) (headers mode, oauth2-proxy names: id X-Forwarded-User, email X-Forwarded-Email, name X-Forwarded-Preferred-Username, groups X-Forwarded-Groups; trusted proxy 127.0.0.1/32; listen 127.0.0.1:0; runtime_dir None, since under cfg(test) the loom user directory is a per-process TempDir).
      - loom::plan_server::hosted::check::check(args: &PlanServeArgs, cwd: &Path) -> Result<HostedConfig, Vec<String>>, the one pinned entry: every problem in one call, one line each naming the flag or key (e.g. "plan.key_source: cannot read file:/x/jwks.json"). It reads the raw TOML of both files and validates key by key, so two bad values in one file give two lines. The project file .loom/work/config.toml table [planning] beats ~/.loom/config.toml table [plan] beats the flag; a checkout without .loom/work has an empty project tier; plan.repository is read from the user file only (PlanServeArgs has no repository flag). plan.port is checked 0-65535, plan.web_fetch_hosts through FetchPolicy::validated; a save-lock directory under /tmp that cannot be created or written is a problem. plan.superowners (comma-separated stable ids or emails, trimmed, empties dropped) becomes HostedConfig.superowners: Vec<String>; there are no feature-creator, default-owner or orphan keys. plan.provider entra-app-proxy (ProviderKind::EntraAppProxy) gives headers mode with id field X-Entra-User-Id, name X-Entra-User-Name, email X-Entra-User-Email and no avatar or groups field unless the field keys name them; plan.identity = "assertion" with it is a problem, and so is an empty trusted-proxy list; HostedConfig::email_identifies(&self) -> bool is false for it, true for every other kind; IdentityGate::sign_out_url answers https://login.microsoftonline.com/common/oauth2/v2.0/logout for it on any host unless plan.sign_out_url is set. In-crate tests point the user file at a TempDir with user_config::redirect_user_config(<TempDir>/config.toml) (LOOM_HOME is ignored under cfg(test)); only the binary harness uses LOOM_HOME.
      - loom config: the non-interactive path takes --project to read or write the project's .loom/work/config.toml ([planning]) instead of ~/.loom/config.toml ([plan]); reads without --project (-k, --list, --print) resolve both files: `loom config -k plan.claude_turns` prints the bare effective value (6 when the project file sets it, project file over user file), and --list names the file each value comes from. loom::user_config::{ConfigScope::{User, Project}, set_scoped(base: &Path, scope: ConfigScope, spec: &KeySpec, value: &ConfigValue) -> anyhow::Result<()>, source_of(base: &Path, spec: &KeySpec) -> Option<ConfigScope>, load_strict(base: &Path, spec: &KeySpec) -> anyhow::Result<ConfigValue>, set_scoped_all(base: &Path, scope: ConfigScope, entries: &[(&KeySpec, &ConfigValue)]) -> anyhow::Result<()>} back both (base is the planner root, the git top level); set_scoped_all reads the one file, sets every entry and replaces the file atomically (temporary file in the same directory, then rename), so a failure leaves every entry as it was, and set_scoped calls it with one entry; the solo web fetch reads and writes (hosted-operation) call them. plan.summaries_auto (bool, default true) is HostedConfig.summaries_auto when hosted and is read in solo too (Decision 26): plan_server::run reads it with user_config::load_strict before the solo launch and refuses to start on a bad value. The dashboard's config API leaves out the keys of user_config/keys_hosted.rs.
      - loom::plan_server::hosted::identity::{IdentityGate, Identified, IdentityDenied, KeyCache, IdentityLeases, Person, PersonId}: IdentityGate::new(&HostedConfig, Option<KeyCache>) (Some for an assertion provider, None for headers mode and the open planner); admit(&RequestHead, peer: SocketAddr, websocket: bool) -> Result<Identified, IdentityDenied>; IdentityDenied::NotSignedIn { reason } | ForbiddenOrigin | ForbiddenHost. Assertions: ES256/RS256/EdDSA only, exp required, aud must contain the public origin's host name without a port, and for pomerium iss must equal that host name (reason word wrong_issuer); the key source is refetched on an unknown kid at most once a minute and also reloaded (URL or file) when the cached set is older than 10 minutes. Headers from a peer outside a non-empty trusted list are ignored; an IPv4-mapped peer is normalised first. IdentityLeases::touch(&self, id: &PersonId, browser: &BrowserId, now: Instant); IdentityLeases::expired(&self, now: Instant) -> Vec<(PersonId, BrowserId)> (also drops the entries it returns); leases only when a provider is configured, none for a one-shot minted browser id. The gate upserts a person at most once a minute while their provider profile is unchanged, and at once when display name, email, avatar or groups differ from the last profile it wrote.
      - crate::plan_server::launch::start_hosted (launch stays a private module; hosted::run and in-crate tests reach it) (config: Arc<HostedConfig>, runtime: RuntimePaths, ownership: Arc<lock::Ownership>, read_only: CheckReadOnly) -> Result<RunningServer>, built on start_owned; loom::plan_server::hosted::run::run_hosted(args: &PlanServeArgs) -> Result<()>, called from plan_server::run when --hosted is set (check, runtime directory, lock, start_hosted, stop handler, publish the lock record with no token, OpEvent::Start, serve). Requests without identity answer 401 {"error":"not_signed_in",...}; a solo access cookie or ?token= never admits a hosted request; RouteAccess::SoloOnly routes answer 403 {"error":"hosted",...} in hosted mode, before the body check; hosted heads up to 64 KiB pass both the peek and http::read_head; the hosted Content-Security-Policy has img-src 'self' data: blob: https:, solo's is unchanged. hosted::push::close_stale(ctx: &PlanContext, now: Instant), called by the 1 s tick with Instant::now(), sends {"type":"signed_out"} to each expired (person, browser) through PlanHub::close_person_browser(&self, id: &PersonId, browser: &BrowserId), which then closes that browser's connections bound to that person and no other connection. In hosted mode routes::install_all installs neither run nor pressure, so no run strip is published or replayed; summaries::install applies plan.summaries_auto with Rebuilds::set_auto (HostedConfig.summaries_auto when hosted, user_config::load_strict in solo), and Rebuilds::auto_enabled(&self) -> bool reads it back; in solo POST /api/summaries/auto writes plan.summaries_auto with user_config::set_scoped (project file when source_of answers Project or .loom/work/config.toml exists, else the user file) before set_auto, and a failed write answers 500 {"error":"config_write",...} with the scheduler unchanged. PlanContext::{acts_as_holder(&self, browser: &BrowserId) -> bool, refuse_if_stopping(&self) -> Result<(), &'static str>, refuse_claude(&self) -> Result<(), &'static str>} in loom/src/plan_server/context_hosted.rs.
      - Test support in loom/src/plan_server/tests/support.rs: serve_hosted(config: HostedConfig) -> RunningServer (Arc::default() ownership, a fixed read-only check), get_as(server, person: &str, path: &str) -> String, post_as(server, person: &str, path: &str, content_type: &str, body: &str) -> String, connect_ws_as(server, person: &str) -> Socket (takes a browser cookie through get_as first, then sends the identity headers, Host and Origin). Contracts start hosted servers only through serve_hosted(HostedConfig::for_tests(..)).
      - loom::plan_server::records::{Records, SchemaPart, FeatureTable, schema::all_parts, on_feature_deleted, deletion::clear_feature, people::{upsert_person, suggest, last_seen, get, get_many, on_new_person, new_person_seen}}; Records::read<T, E> and write<T, E> take closures returning Result<T, E> with E: Into<anyhow::Error>, and write rolls back on any Err. Records::open(dir, parts) resets only the parts whose stored hash differs or that are no longer listed (dropping the tables each created, never a sqlite_ table), creates new parts, keeps every other part's rows, and before any drop writes a mode 0600 copy of the whole database to records.sqlite.<UTC timestamp>.old (VACUUM INTO, outside the transaction); a copy that fails returns Err with every row and meta untouched; Records::reset_parts() and Records::backup() name them for OpEvent::Start's records_reset and records_backup (absolute path) fields; nothing deletes a feature's rows when its directory leaves the checkout; deletion::clear_feature(tx: &Transaction<'_>, feature: &str) -> anyhow::Result<usize> deletes every FeatureTable row for the feature inside the caller's transaction (deletion::clear_rows(records, parts, feature) is test-only); feature creation then runs the on_feature_deleted hooks (kept inside Records) and logs. people::get(records: &Records, id: &PersonId) -> anyhow::Result<Option<Person>>; people::get_many(records: &Records, ids: &[PersonId]) -> anyhow::Result<Vec<Person>>; people::upsert_person returns true for a new row and when it changes a person's email, and the gate then calls people::new_person_seen; people::on_new_person(ctx, hook) takes no name.
      - loom::plan_server::hosted::access::{FeatureRole, Action, permits, Target, TargetFrom::{Query, DocQuery, RepoDocQuery, PathTail}, RouteAccess}; RouteAccess and TargetFrom derive Clone, Copy, Debug, PartialEq, Eq; RouteSpec.access.
      - loom::plan_server::lifecycle::hosted_note(text: &str) -> OpEvent: in hosted mode lifecycle::line and lifecycle::print_lines go through it, and it keeps only the text before the first ": ".
      - web: ServerInfo.hosted (open, sign_out_url, may_create, needs_nickname), ServerInfo.summaries_auto (bool, Rebuilds::auto_enabled() in both modes), You.person (PersonView), both #[serde(default, skip_serializing_if = "Option::is_none")] and .nullish() in zod; hosted ServerInfo.remote is false and its read_only (still Vec<MissingPrereq>) is one MissingPrereq { what: PrereqKind::Claude, message: "Claude is not available on this planner. Contact your administrator.", fix: "" } when read-only, else empty, and the web draws only its message when hosted; no plain-HTTP banner when hosted, even with remote true; no Share control in either mode; a signed_out frame or a 401 whose body error is not_signed_in sets signedOutAtom and replaces the shell with "You are not signed in." (any other 401 keeps solo's unauthorizedAtom); with server.hosted set canAuthorAtom ignores read_only and a stopping planner reads "The planner is restarting"; POST /api/nickname answers 200 with the new You or 400 {"error":"bad_nickname","message":<reason>}; autoRebuildAtom and useAutoRebuildSync are deleted, and Settings' Summaries switch is checked from ServerInfo.summaries_auto: with server.hosted set it is disabled under "Set by your operator"; in solo it is enabled for the authoring browser, a click posts {enabled} to /api/summaries/auto and the switch shows the posted value after a 200, the old value with the error otherwise.
      CONTRACT FILES: loom/src/commands/config/contract_tests.rs, loom/src/plan_server/hosted/config_contract_tests.rs, loom/src/plan_server/hosted/identity/contract_tests.rs, loom/src/plan_server/tests/hosted_gate_contracts.rs, loom/src/plan_server/records/contract_tests.rs, loom/src/plan_server/hosted/access/contract_tests.rs (loom derives the in-crate scaffold), web/src/plan/hosted/hosted-core.contracts.test.tsx. Tests that set environment variables are #[serial_test::serial] and restore them; nothing writes the real ~/.loom (redirect_user_config in-crate, LOOM_HOME in a TempDir for the binary).
      FOUNDATION (you, before any worker): from loom/: cargo add rusqlite --features bundled; cargo add jsonwebtoken --features aws_lc_rs (if the crate names its aws-lc backend differently, read cargo info jsonwebtoken and take that feature; never the HMAC-only or OpenSSL backends). The contract freeze has scaffolded module declarations for the contract files: keep those lines, and add only the missing ones: `pub mod hosted; pub mod records; mod context_hosted;` in loom/src/plan_server/mod.rs; in loom/src/plan_server/hosted/mod.rs `pub mod access; pub mod admit; pub mod check; pub mod config; pub mod identity; pub mod oplog; pub mod push; pub mod run;` and `#[cfg(test)] mod config_tests; #[cfg(test)] mod check_tests;`. cargo build then fails only on the missing module files the workers create.
      WAVE: one wave: start the first job of six units at once and the seventh unit's first job as soon as any job returns (six Codex jobs at most), each with a short fixed prompt plus "Your brief: <absolute path>. Read it in full before anything else." Interfaces are pinned in common.md, so no unit waits for another. identity and gate run on codex astra, the rest on codex sol (LANES). The access worker's routes.rs test against tests::support::serve_hosted is written in this wave beside the gate worker's test support; you compile and run it after both workers return.

      | Worker | Role | Tier | Files owned | Shared context | Brief path |
      | ------ | ---- | ---- | ----------- | -------------- | ---------- |
      | config | Flags, plan.* keys (registry in keys_hosted.rs, [planning] fields in PlanConfig, string reader, dashboard exclusion), loom config --project and effective reads (-k bare), ConfigScope/set_scoped/set_scoped_all/source_of/load_strict, plan.summaries_auto (and its solo start check in plan_server::run), OpEvent::Start's records_reset and records_backup, mode and runtime in the two solo Launch literals, up-front check, the hosted run (hosted/run.rs), lock record without a token, operator log and hosted_note (reads every lifecycle::line call site; at plan time each hosted-reachable site puts fixed text before its first colon) | codex sol | loom/src/cli/types_ops.rs; loom/src/cli/types_config.rs; loom/src/commands/config/mod.rs; loom/src/commands/config/tests.rs; loom/src/commands/config/contract_tests.rs; loom/src/commands/config/tui/state/scope.rs (and a test under loom/src/commands/config/tui/ that fails because KEYS grew); loom/src/commands/status/web/config_api.rs; loom/src/commands/status/web/config_api/entries.rs; loom/src/commands/status/web/config_api/tests.rs; loom/src/commands/status/web/tests/config_api.rs; loom/src/user_config/keys.rs; loom/src/user_config/keys_hosted.rs; loom/src/user_config/plan.rs; loom/src/user_config/plan_hosted.rs; loom/src/user_config/scoped.rs; loom/src/user_config/workspace.rs; loom/src/user_config/mod.rs; loom/src/user_config/parse.rs; loom/src/user_config/render.rs; loom/src/user_config/write.rs; loom/src/user_config/tests.rs; loom/src/user_config/tests/value.rs; loom/src/user_config/plan_keys_tests.rs; loom/src/fs/work_dir/config_sections/plan_config.rs; loom/src/fs/work_dir/config_sections/plan_config/tests.rs; loom/src/fs/locking.rs; loom/src/plan_server/hosted/config.rs; loom/src/plan_server/hosted/config_tests.rs; loom/src/plan_server/hosted/check.rs; loom/src/plan_server/hosted/check_tests.rs; loom/src/plan_server/hosted/oplog.rs; loom/src/plan_server/hosted/run.rs; loom/src/plan_server/mod.rs; loom/src/plan_server/lock.rs; loom/src/plan_server/lock_tests.rs; loom/src/plan_server/startup.rs; loom/src/plan_server/startup_tests.rs; loom/src/plan_server/lifecycle.rs; loom/src/plan_server/lifecycle_tests.rs; loom/src/plan_server/pressure/recover.rs; loom/src/plan_server/pressure/tests/duties.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/config.md |
      | identity | Assertion (one Validation per key family; pomerium iss equal to the public host; 10-minute key reload), headers with IPv4-mapped peers normalised, forwarded origin, open-planner cookie and nickname_person, key cache, leases per person and browser | codex astra | loom/src/plan_server/hosted/identity/mod.rs; loom/src/plan_server/hosted/identity/person.rs; loom/src/plan_server/hosted/identity/assertion.rs; loom/src/plan_server/hosted/identity/keys.rs; loom/src/plan_server/hosted/identity/headers.rs; loom/src/plan_server/hosted/identity/forwarded.rs; loom/src/plan_server/hosted/identity/open.rs; loom/src/plan_server/hosted/identity/lease.rs; loom/src/plan_server/hosted/identity/tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/identity.md |
      | gate | Launch (start_hosted on start_owned), peer address, head size in the peek and read_head, hosted CSP, gate and router branch (hosted/admit.rs, admit_hosted), Hosted and its helpers (context_hosted.rs), person and sign_out_url on requests and connections, the profile-aware upsert throttle, SetName ignored when hosted, is_holder sites through acts_as_holder, refuse_claude in take_authoring, hosted require_authoring and refusal_message texts, Suggest and SuggestionAnswer refused in review/commands.rs, hosted: None and person: None in context.rs's solo ServerInfo and You literals, leases and close_stale on the tick, push, test support, the two share tests in tests/mod.rs retargeted onto /api/server, every struct literal the new fields break (add peer, max_head_bytes, headers: Vec::new(), person: None, sign_out_url: None) | codex astra | loom/src/web_server/serve.rs; loom/src/web_server/serve_tests.rs; loom/src/web_server/http.rs; loom/src/web_server/head.rs; loom/src/web_server/access.rs; loom/src/web_server/access_tests.rs; loom/src/web_server/access_contract_tests.rs; loom/src/plan_server/launch.rs; loom/src/plan_server/context.rs; loom/src/plan_server/context_hosted.rs; loom/src/plan_server/hosted/admit.rs; loom/src/plan_server/gate.rs; loom/src/plan_server/router.rs; loom/src/plan_server/request.rs; loom/src/plan_server/ids.rs; loom/src/plan_server/ws/conn.rs; loom/src/plan_server/ws/hub.rs; loom/src/plan_server/ws/dispatch.rs; loom/src/plan_server/watch.rs; loom/src/plan_server/hosted/push.rs; loom/src/plan_server/chat/dispatch.rs; loom/src/plan_server/chat/mod.rs; loom/src/plan_server/chat/publish.rs; loom/src/plan_server/review/setup.rs; loom/src/plan_server/review/commands.rs; loom/src/plan_server/tests/hosted_gate.rs; loom/src/plan_server/tests/mod.rs; loom/src/plan_server/tests/support.rs; loom/src/plan_server/tests/loading.rs; loom/src/plan_server/tests/baseline.rs; loom/src/commands/status/web/mod.rs; loom/src/commands/status/web/terminal/tests_upgrade/shutdown.rs; loom/src/commands/status/web/config_api/request_lifecycle_tests.rs; loom/src/commands/status/web/tests/socket.rs; loom/tests/web_server_contracts.rs; loom/src/plan_server/presence_tests.rs; loom/src/plan_server/ws/tests.rs; loom/src/plan_server/files/tests/startup.rs; loom/src/plan_server/commands/tests.rs; loom/src/plan_server/guidance/tests.rs; loom/src/plan_server/run/start/tests_refusal.rs; loom/src/plan_server/run/commit/tests_route.rs; loom/src/plan_server/run/dashboard/tests.rs; loom/src/plan_server/run/state/tests.rs; loom/src/plan_server/run/abandon/tests/route.rs; loom/src/plan_server/pressure/tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/gate.md |
      | records | SQLite store, schema parts and hash, the copy before a drop (a failed copy changes nothing), people (get, get_many), hooks kept inside Records, clear_rows and clear_feature | codex sol | loom/src/plan_server/records/mod.rs; loom/src/plan_server/records/schema.rs; loom/src/plan_server/records/people.rs; loom/src/plan_server/records/deletion.rs; loom/src/plan_server/records/records_tests.rs; loom/src/plan_server/records/people_tests.rs; loom/src/plan_server/records/deletion_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/records.md |
      | access | Roles, actions, permission table, targets (RepoDocQuery), every route's access, pressure and run not installed when hosted, summaries::install applying plan.summaries_auto in both modes and Rebuilds::auto_enabled, the solo POST /api/summaries/auto writing the key before set_auto, the summaries/routes.rs is_holder site through acts_as_holder, headers: Vec::new() in gate_tests.rs | codex sol | loom/src/plan_server/hosted/access/mod.rs; loom/src/plan_server/hosted/access/table.rs; loom/src/plan_server/hosted/access/target.rs; loom/src/plan_server/hosted/access/table_tests.rs; loom/src/plan_server/routes.rs; loom/src/plan_server/files/mod.rs; loom/src/plan_server/search/mod.rs; loom/src/plan_server/features.rs; loom/src/plan_server/concept/routes.rs; loom/src/plan_server/guidance/brief_route.rs; loom/src/plan_server/commands/mod.rs; loom/src/plan_server/review/routes.rs; loom/src/plan_server/summaries/routes.rs; loom/src/plan_server/summaries/mod.rs; loom/src/plan_server/summaries/rebuilds/api.rs; loom/src/plan_server/summaries/routes/tests.rs; loom/src/plan_server/pressure/routes.rs; loom/src/plan_server/run/routes.rs; loom/src/plan_server/run/abandon/route.rs; loom/src/plan_server/uploads/mod.rs; loom/src/plan_server/chat/drafts.rs; loom/src/plan_server/trace/mod.rs; loom/src/plan_server/trace/view_route.rs; loom/src/plan_server/web_fetch/routes.rs; loom/src/plan_server/gate_tests.rs; loom/src/plan_server/tests/shutdown_pending.rs; loom/src/plan_server/commands/contract_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/access.md |
      | web | Wire fields (wire/hosted.rs, PersonView), /api/me, /api/nickname, Share removed, hosted header and person menu (on header/popover.tsx, also in the overflow row), open banner, nickname dialog, signed-out screen and signedOutAtom, canAuthorAtom in hosted mode, name prompt off when hosted, hosted drafts keyed by person, ServerInfo.summaries_auto and the Summaries switch from it (read-only when hosted, saved through /api/summaries/auto in solo), autoRebuildAtom and useAutoRebuildSync deleted | codex sol | loom/src/plan_server/wire/server.rs; loom/src/plan_server/wire/hosted.rs; loom/src/plan_server/wire/mod.rs; loom/src/plan_server/wire/message.rs; loom/src/plan_server/wire/tests_schema.rs; loom/src/plan_server/wire/fixtures/**; loom/src/plan_server/server_info/mod.rs; loom/src/plan_server/server_info/tests.rs; web/src/plan/api/schema.ts; web/src/plan/api/schema.test.ts; web/src/plan/api/client.ts; web/src/plan/api/fixtures/**; web/src/plan/api/socket.ts; web/src/plan/state/atoms.ts; web/src/plan/state/atoms.test.ts; web/src/plan/connection-dialog.tsx; web/src/plan/connection-dialog.test.tsx; web/src/plan/editor/drafts.ts; web/src/plan/editor/drafts.test.ts; web/src/plan/header/share.tsx; web/src/plan/header/share.test.tsx; web/src/plan/header/share.contracts.test.tsx; web/src/plan/header/header.tsx; web/src/plan/header/header.test.tsx; web/src/plan/header/overflow.tsx; web/src/plan/header/overflow.test.tsx; web/src/plan/header/name-prompt.tsx; web/src/plan/header/name-prompt.test.tsx; web/src/plan/header/presence.tsx; web/src/plan/header/banners.tsx; web/src/plan/header/banners.test.tsx; web/src/plan/header/person-menu.tsx; web/src/plan/header/person-menu.test.tsx; web/src/plan/hosted/** (not the frozen hosted-core.contracts.test.tsx and hosted-core-contracts-kit.tsx); web/src/plan/shell.tsx; web/src/plan/plan-shell.contracts.test.tsx; web/src/plan/summaries/state.ts; web/src/plan/summaries/state.test.tsx; web/src/plan/settings/settings-sections.tsx; web/src/plan/settings/settings-summaries.test.tsx; web/src/plan/settings/preferences.ts; web/src/plan/settings/preferences.test.ts; web/src/plan/settings/settings-reading.test.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/web.md |
      | harness | Hosted journeys script (executable, --only <name>), harness kit (cookieFor, origin, plannerUrl, fetchAs; typed config), identity proxy bound before the config is written, Chrome with --no-sandbox, four journeys including the browserless http-smoke, CI job | codex sol | scripts/hosted-journeys.sh; web/scripts/hosted/harness.mjs; web/scripts/hosted/identity-proxy.mjs; web/scripts/hosted/run-journeys.mjs; web/scripts/hosted/journey-sign-in.mjs; web/scripts/hosted/journey-open-planner.mjs; web/scripts/hosted/journey-assertion.mjs; web/scripts/hosted/journey-http-smoke.mjs; web/scripts/hosted/fixtures/**; .github/workflows/ci.yml; scripts/tests/test_workflows.py | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/harness.md |

      A struct literal or pinned count the compiler names in a file no row owns goes to the row whose change caused it; record the file in loom memory.
      INTEGRITY: these test edits are expected, and each event's reason names section 01 "Two modes" or the decision given here: deleted or edited Share assertions in web/src/plan/header/share.contracts.test.tsx, web/src/plan/header/share.test.tsx, web/src/plan/header/header.test.tsx, web/src/plan/header/overflow.test.tsx, web/src/plan/plan-shell.contracts.test.tsx and web/src/plan/api/schema.test.ts; the two share tests in loom/src/plan_server/tests/mod.rs, retargeted onto /api/server; the share-link tests in loom/src/plan_server/server_info/tests.rs (section 01 removes the Share control and GET /api/share); loom/src/user_config/tests.rs (the registry gains string keys, Decision 3); the auto-rebuild preference tests in web/src/plan/summaries/state.test.tsx, web/src/plan/settings/preferences.test.ts, web/src/plan/settings/settings-reading.test.tsx and web/src/plan/settings/settings-summaries.test.tsx, and the auto route tests in loom/src/plan_server/summaries/routes/tests.rs (Decision 26: the switch moves from the browser into plan.summaries_auto). An event on any other file is a defect to revert.
      AFTER THE WAVE: cargo fmt --all (in loom/); one loom check hosted-core; then the review rounds: one reviewer briefed with the loom-security-audit skill on identity and gate (header trust, origin, JWT algorithm and audience, the not-signed-in path never falling back to the token gate, leases, the hosted CSP), one on records and access (SQL built only from constants and bound parameters, schema hash, the copy before a drop, clear_rows and its hooks), one on web. You build web/dist (no worker does): cd web && bun run build after the last code change and before the final review round, then commit web/dist with the stage; a rebuild after that round needs a fresh review. From the session shell after the foundation's cargo add: cd loom && cargo audit --no-fetch (two new crates; completion runs without network, so this is not an acceptance line); a finding is fixed or blocks the stage. FUNCTIONAL from the session shell, in this order: cd web && bun run build; cd loom && cargo build; scripts/hosted-journeys.sh loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys"; report each PASS/FAIL line in loom memory (Chrome or tmux missing in the session is recorded, not disputed).
      MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), including where the planning-session sandbox derives its runtime-directory read denial; NEVER loom knowledge; NEVER Claude Code auto-memory.
    summary: >-
      loom plan --hosted starts behind a sign-in provider or as an open planner,
      knows the person behind every request, keeps people in a SQLite records store,
      declares who may call every route, removes Share, and ships the hosted test harness.
    dependencies: []
    parallel_group: null
    acceptance:
    - command: cargo build --manifest-path loom/Cargo.toml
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
    - command: >-
        cargo test --manifest-path loom/Cargo.toml --lib
        fs::work_dir::config_sections::plan_config
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib fs::locking
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --lib planning::tests::runtime_tests
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib completions::"
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test plan_server_cli
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test web_server_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: >-
        RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml
        --workspace --all-features --no-deps
      timeout_secs: 1800
    - cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources
    - ./loom/target/debug/loom plan --help | rg -qF -- '--hosted'
    - command: bun --cwd "$PWD/web" run typecheck
      timeout_secs: 900
    - bun --cwd "$PWD/web" run format:check
    - bun --cwd "$PWD/web" run lint
    - command: bun --cwd "$PWD/web" run test
      timeout_secs: 2400
    - command: >-
        cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/hosted-dist.XXXXXX") &&
        node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r "$d" dist
      timeout_secs: 900
    - bash -n scripts/hosted-journeys.sh
    - test -x scripts/hosted-journeys.sh
    - python3 -m unittest discover -s scripts/tests -p test_workflows.py
    - command: >-
        cargo build --manifest-path loom/Cargo.toml && d=$(mktemp -d
        "${TMPDIR:-/tmp}/hosted-smoke.XXXXXX") && scripts/hosted-journeys.sh --only http-smoke
        loom/target/debug/loom "$d"
      timeout_secs: 1800
    setup: []
    files:
    - loom/Cargo.toml
    - loom/Cargo.lock
    - loom/src/cli/types_ops.rs
    - loom/src/cli/types_config.rs
    - loom/src/commands/config/mod.rs
    - loom/src/commands/config/tests.rs
    - loom/src/commands/config/contract_tests.rs
    - loom/src/commands/config/tui/**
    - loom/src/user_config/**
    - loom/src/fs/work_dir/config_sections/plan_config.rs
    - loom/src/fs/work_dir/config_sections/plan_config/tests.rs
    - loom/src/fs/locking.rs
    - loom/src/web_server/**
    - loom/src/commands/status/web/mod.rs
    - loom/src/commands/status/web/config_api.rs
    - loom/src/commands/status/web/config_api/entries.rs
    - loom/src/commands/status/web/config_api/tests.rs
    - loom/src/commands/status/web/config_api/request_lifecycle_tests.rs
    - loom/src/commands/status/web/tests/config_api.rs
    - loom/src/commands/status/web/tests/socket.rs
    - loom/src/commands/status/web/terminal/tests_upgrade/shutdown.rs
    - loom/tests/web_server_contracts.rs
    - loom/src/plan_server/**
    - web/src/plan/**
    - web/scripts/hosted/**
    - web/dist/**
    - scripts/hosted-journeys.sh
    - scripts/tests/test_workflows.py
    - .github/workflows/ci.yml
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/plan_server/hosted/config.rs
    - loom/src/plan_server/hosted/run.rs
    - loom/src/plan_server/hosted/admit.rs
    - loom/src/plan_server/context_hosted.rs
    - loom/src/user_config/keys_hosted.rs
    - loom/src/plan_server/wire/hosted.rs
    - loom/src/plan_server/hosted/identity/assertion.rs
    - loom/src/plan_server/records/mod.rs
    - loom/src/plan_server/hosted/access/table.rs
    - web/scripts/hosted/harness.mjs
    - web/scripts/hosted/journey-http-smoke.mjs
    wiring:
    - source: loom/src/plan_server/mod.rs
      pattern: run_hosted(
      description: loom plan --hosted reaches the hosted run
      literal: true
    - source: loom/src/plan_server/hosted/run.rs
      pattern: start_hosted(
      description: the hosted run starts the hosted launch
      literal: true
    - source: loom/src/plan_server/hosted/run.rs
      pattern: records_backup
      description: the start event names the records copy written before a schema reset
      literal: true
    - source: loom/src/plan_server/gate.rs
      pattern: RouteAccess::SoloOnly
      description: the gate refuses solo-only routes in hosted mode
      literal: true
    - source: loom/src/plan_server/router.rs
      pattern: admit_hosted(
      description: the planning router admits hosted requests through the hosted branch
      literal: true
    - source: loom/src/plan_server/launch.rs
      pattern: Records::open(
      description: the hosted launch opens the records store
      literal: true
    - source: .github/workflows/ci.yml
      pattern: scripts/hosted-journeys.sh
      description: CI runs the hosted journeys
      literal: true
    before_stage:
    - command: test -f loom/src/plan_server/gate.rs && test -f loom/src/plan_server/shutdown.rs
      description: the planner server's gate and shutdown modules are where the plan expects
    - command: test -f web/src/plan/header/share.tsx
      description: the Share control this stage removes exists
    after_stage:
    - command: rg -qF 'rusqlite' loom/Cargo.toml && rg -qF 'jsonwebtoken' loom/Cargo.toml
      description: the records store and assertion crates were added with cargo add
    - command: test ! -e web/src/plan/header/share.tsx
      description: the Share control is gone
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    - codex
    subagent_timeout_secs: 1800
    skills:
    - loom-rust
    - loom-security-audit
    - loom-react
    - loom-typescript
    contracts:
    - id: config-cli-project-scope
      file: loom/src/commands/config/contract_tests.rs
      scenario: >-
        the user file redirected with
        user_config::redirect_user_config(<TempDir>/config.toml) and a TempDir project holding .loom/work/config.toml; set
        plan.claude_turns = 6 with --project, then run loom config -k plan.claude_turns and loom config
        --list without --project
      rejects: >-
        a command line that writes the user file for --project, writes a [plan] table
        into the project file, prints only the user file's value, or adds a source to the
        -k output, instead of the project file's [planning] table holding claude_turns =
        6, the user file untouched, -k printing exactly 6, and the --list row for
        plan.claude_turns naming 6 and the project file
    - id: hosted-file-setting-beats-flag
      file: loom/src/plan_server/hosted/config_contract_tests.rs
      scenario: >-
        the user file redirected with
        user_config::redirect_user_config(<TempDir>/config.toml) holding [plan] trusted_proxies = "10.0.0.0/8"; check() with --hosted
        --trusted-proxy 192.168.1.1 on a TempDir git repository with no .loom/work; then
        check() again with a user file that sets no trusted_proxies
      rejects: >-
        a resolver that lets the flag win, ignores the user file or ignores the flag,
        instead of trusted_proxies holding only 10.0.0.0/8 the first time and only
        192.168.1.1 the second
    - id: hosted-project-file-beats-user-file
      file: loom/src/plan_server/hosted/config_contract_tests.rs
      scenario: >-
        a TempDir git repository whose .loom/work/config.toml holds [planning]
        trusted_proxies = "10.1.0.0/16"; the redirected user file holds [plan] trusted_proxies =
        "10.0.0.0/8"; check() with --hosted --trusted-proxy 192.168.1.1
      rejects: >-
        a resolver that ignores the project file or reads a [plan] table there, instead
        of trusted_proxies holding only 10.1.0.0/16
    - id: hosted-check-reports-every-problem
      file: loom/src/plan_server/hosted/config_contract_tests.rs
      scenario: >-
        the redirected user file with [plan] colour = "red", provider = "authelia" and
        no sign-out URL, public_url = "ftp://x", port = 70000 and claude_turns = "six";
        check() in a directory that is not a git repository
      rejects: >-
        a check that stops at the first problem or loads the file through a loader that
        gives up on one bad value, instead of one error line each naming plan.colour,
        plan.sign_out_url, plan.public_url, plan.port, plan.claude_turns and the repository
    - id: entra-app-proxy-defaults
      file: loom/src/plan_server/hosted/config_contract_tests.rs
      scenario: "the user file redirected with user_config::redirect_user_config(<TempDir>/config.toml) holding [plan] superowners = \" ada , bo@example.com,\"; check() with --hosted --provider entra-app-proxy --trusted-proxy 10.0.0.5 on a TempDir git repository; IdentityGate::new(&config, None).sign_out_url for a request with Host planner.example.com; then admit a request from peer 10.0.0.5 carrying X-Entra-User-Id: 1f2e, X-Entra-User-Name: Ada and X-Entra-User-Email: ada@example.com; then check() again with plan.sign_out_url = \"https://login.example.com/out\", and once more with plan.identity = \"assertion\""
      rejects: >-
        an entra kind mapped onto another provider's header names, an assertion mode,
        or a sign-out address built on the request host, instead of headers mode,
        superowners exactly [ada, bo@example.com], sign_out_url
        https://login.microsoftonline.com/common/oauth2/v2.0/logout, a Person with id 1f2e, display name Ada and email
        ada@example.com, https://login.example.com/out once the key is set, and one problem
        line naming plan.identity for the assertion
    - id: operator-note-keeps-no-detail
      file: loom/src/plan_server/hosted/config_contract_tests.rs
      scenario: "lifecycle::hosted_note(\"summary engine failed: <sentinel>\") serialised as an operator log line"
      rejects: >-
        a note that carries the whole text, instead of a note event whose JSON holds
        "summary engine failed" and no sentinel
    - id: assertion-rejects-foreign-audience
      file: loom/src/plan_server/hosted/identity/contract_tests.rs
      scenario: >-
        pomerium assertion mode with a JWKS file key and pinned public URL
        https://planner.example.com; an ES256 token signed by that key, unexpired, iss
        "planner.example.com", aud "other.example.com", Host planner.example.com; then the same key's
        token with iss and aud "planner.example.com" and Host planner.example.com
      rejects: >-
        a verifier that checks only the signature and expiry, or one that admits no
        token at all, instead of NotSignedIn for the foreign audience and Person with id
        from sub ada for the right one
    - id: assertion-rejects-foreign-issuer
      file: loom/src/plan_server/hosted/identity/contract_tests.rs
      scenario: "pomerium assertion mode with a JWKS file key and pinned public URL https://planner.example.com; ES256 tokens signed by that key, unexpired, aud \"planner.example.com\", Host planner.example.com: one with iss \"other.example.com\", one with no iss, one with iss \"planner.example.com\""
      rejects: >-
        a verifier that checks only audience, signature and expiry, instead of
        NotSignedIn with reason wrong_issuer for the first two and Person ada for the third
    - id: assertion-rejects-hmac-algorithm
      file: loom/src/plan_server/hosted/identity/contract_tests.rs
      scenario: >-
        a token with header alg HS256 signed with the JWKS public key's bytes as the
        HMAC secret, correct iss, aud and exp
      rejects: >-
        a verifier that takes the algorithm from the token header, instead of
        NotSignedIn
    - id: headers-ignored-from-untrusted-peer
      file: loom/src/plan_server/hosted/identity/contract_tests.rs
      scenario: "headers mode with trusted proxies 10.0.0.1/32; a request carrying X-Forwarded-User: ada from peer 192.168.5.5, then the same request from 10.0.0.1, then from the IPv4-mapped peer ::ffff:10.0.0.1"
      rejects: >-
        a gate that reads identity headers from any peer or misses a dual-stack peer,
        instead of NotSignedIn for 192.168.5.5 and ada for 10.0.0.1 and for ::ffff:10.0.0.1
    - id: origin-must-match-public-origin
      file: loom/src/plan_server/hosted/identity/contract_tests.rs
      scenario: >-
        public URL https://planner.example.com pinned, trusted proxies 127.0.0.1/32;
        from peer 127.0.0.1 with Host planner.example.com, a WebSocket upgrade with valid
        identity headers and Origin https://evil.example.com, then with Origin
        https://planner.example.com
      rejects: >-
        a gate that skips the Origin check for identified requests, instead of
        ForbiddenOrigin then admission
    - id: hosted-never-uses-token-gate
      file: loom/src/plan_server/tests/hosted_gate_contracts.rs
      scenario: >-
        tests::support::serve_hosted(HostedConfig::for_tests(..)); GET /api/server with
        no identity headers but a loom_plan_<port> cookie and ?token=x, from loopback
      rejects: >-
        a hosted router that falls back to the solo access cookie or token bootstrap,
        instead of 401 not_signed_in
    - id: solo-gate-unchanged
      file: loom/src/plan_server/tests/hosted_gate_contracts.rs
      scenario: "plan_server::start in solo mode; GET /api/server with X-Forwarded-User: ada and no access cookie, then after GET /?token=<token>"
      rejects: >-
        a solo gate that admits on identity headers, instead of 401 then 200 after the
        token bootstrap
    - id: solo-only-route-refused-when-hosted
      file: loom/src/plan_server/tests/hosted_gate_contracts.rs
      scenario: >-
        tests::support::serve_hosted(HostedConfig::for_tests(..)); post_as ada POST
        /api/run/start with Content-Type application/json and body {} from 127.0.0.1 with a
        matching Origin
      rejects: >-
        a hosted gate that admits a run start or checks the body first, instead of 403
        with error hosted
    - id: stale-lease-closes-connections
      file: loom/src/plan_server/tests/hosted_gate_contracts.rs
      scenario: "tests::support::serve_hosted(HostedConfig::for_tests(..)); at t0 ada in browser A (get_as, then connect_ws_as), ada in browser B (its own browser cookie) and bo in browser C, each with a WebSocket; at t0 + 200 s requests as ada from B and as bo from C only; at t0 + 250 s browser C changes account: a request as cy from C, then a WebSocket as cy from C; then hosted::push::close_stale(ctx, t0 + 301 s), then close_stale(ctx, t0 + 501 s)"
      rejects: >-
        a lease kept per person (B's renewals keeping A open), one that closes every
        connection of a browser or of a person, or one that closes without telling the tab,
        instead of A's socket receiving signed_out and closing at t0 + 301 s while B's,
        bo's and cy's stay open, and at t0 + 501 s bo's socket on C and ada's on B (both
        last renewed at t0 + 200 s) receiving signed_out and closing while cy's socket on
        C (renewed at t0 + 250 s) stays open
    - id: hosted-installs-no-run-strip
      file: loom/src/plan_server/tests/hosted_gate_contracts.rs
      scenario: >-
        a TempDir repository holding a run state the solo run strip publishes (built as
        loom/src/plan_server/run/state/tests.rs builds one); first plan_server::start in
        solo mode and a WebSocket after the token bootstrap, then
        tests::support::serve_hosted(HostedConfig::for_tests(..)) on the same repository and connect_ws_as ada
      rejects: >-
        a hosted planner that still installs the run module and publishes or replays
        its strip, or a fixture the solo strip ignores, instead of the solo socket's
        opening frames holding a run_strip frame and the hosted socket's opening frames, and
        every frame in the next 2 s, holding none
    - id: hosted-summaries-auto-from-config
      file: loom/src/plan_server/tests/hosted_gate_contracts.rs
      scenario: >-
        tests::support::serve_hosted(HostedConfig::for_tests(..)) with summaries_auto
        false; after the load, Rebuilds::auto_enabled() from the context's services and
        the summaries_auto field of GET /api/server as ada; then post_as ada POST
        /api/summaries/auto {"enabled":true} with Content-Type application/json; then the same
        with summaries_auto true
      rejects: >-
        a hosted scheduler that keeps solo's default or lets a browser change it,
        instead of auto_enabled false and summaries_auto false, the POST answered 403 with
        error hosted and auto_enabled still false, and auto_enabled true for the second
        server
    - id: solo-summaries-auto-in-config
      file: loom/src/plan_server/tests/hosted_gate_contracts.rs
      scenario: >-
        the user file redirected with
        user_config::redirect_user_config(<TempDir>/config.toml) and empty; a TempDir git repository whose .loom/work/config.toml holds
        [planning] summaries_auto = false; plan_server::start in solo mode; after the load,
        Rebuilds::auto_enabled() from the context's services and the summaries_auto
        field of GET /api/server after the token bootstrap; then POST /api/summaries/auto
        {"enabled":true} with Content-Type application/json from the authoring browser
      rejects: >-
        a solo planner that ignores the key, keeps a per-browser setting, writes the
        user file or applies the change without saving it, instead of auto_enabled false
        and summaries_auto false at start, the POST answered 200, the project file's
        [planning] table holding summaries_auto = true, the user file still empty and
        auto_enabled true
    - id: large-head-admitted-when-hosted
      file: loom/src/plan_server/tests/hosted_gate_contracts.rs
      scenario: >-
        GET /api/server as ada with a 40 KiB Cookie header, once against
        serve_hosted(HostedConfig::for_tests(..)) and once against a solo plan_server::start after the
        token bootstrap
      rejects: >-
        a head limit raised only in the peek, instead of 200 from the hosted server and
        solo's existing refusal
    - id: hosted-csp-allows-avatars
      file: loom/src/plan_server/tests/hosted_gate_contracts.rs
      scenario: >-
        the Content-Security-Policy header of GET / as ada from
        serve_hosted(HostedConfig::for_tests(..)), and of the same page from a solo plan_server::start after the
        token bootstrap
      rejects: "a policy that blocks provider pictures or widens solo, instead of img-src 'self' data: blob: https: when hosted and solo's header unchanged"
    - id: records-schema-change-resets-only-its-part
      file: loom/src/plan_server/records/contract_tests.rs
      scenario: >-
        Records::open on a TempDir with parts [A, B]; insert a row in each; reopen with
        [A, B'] where B' changes B's SQL; then reopen with [A, B', C]
      rejects: >-
        a whole-database reset or a reuse of B's old table, instead of A's row kept, B'
        empty, a records.sqlite.*.old copy with mode 0600 holding both original rows
        after the first reopen, and the second reopen adding C with A's row still there and
        no new copy
    - id: records-kept-until-cleared
      file: loom/src/plan_server/records/contract_tests.rs
      scenario: >-
        Records::open on a TempDir with two test parts whose FeatureTables key rows by
        feature; rows for alpha and beta in each part; reopen with the same parts; then
        records::deletion::clear_rows(records, parts, "alpha")
      rejects: >-
        a reopen that drops rows of unchanged parts, or a clear that misses a part or
        touches beta, instead of every row kept through the reopen, clear_rows returning
        the alpha row count, alpha gone from both parts and beta's rows kept
    - id: permission-table-matches-section-02
      file: loom/src/plan_server/hosted/access/contract_tests.rs
      scenario: >-
        permits() for every Action and FeatureRole, own false and true, compared with
        section 02's table (Viewer cannot EditDocuments or PostToPeople, Commenter
        ResolveThread only own, EditOwnComment only own for every role from Commenter up,
        StopTurn and SeeRoles for every role, only Owner MarkSettled, CommitChanges,
        GrantRoles, RequestReview)
      rejects: >-
        a table that treats roles as a plain order for every row, instead of own-only
        rows refused when own is false for every role (EditOwnComment refused to Owner
        with own false) and ResolveThread refused to Commenter with own false
    - id: share-control-gone-in-solo
      file: web/src/plan/hosted/hosted-core.contracts.test.tsx
      test: hosted planner contracts > share-control-gone-in-solo
      cwd: web
      scenario: >-
        renders the plan header with a solo ServerInfo (hosted absent) at desktop
        width, then at narrow width with the More popover opened
      rejects: keeping the Share button in either layout, instead of no control named Share
    - id: signed-out-frame-replaces-shell
      file: web/src/plan/hosted/hosted-core.contracts.test.tsx
      test: hosted planner contracts > signed-out-frame-replaces-shell
      cwd: web
      scenario: >-
        mounts the shell with a hosted ServerInfo on the feature route /f/alpha, then
        delivers a signed_out socket frame
      rejects: >-
        a banner over the still-mounted page, or a shell that hides only the page body,
        instead of "You are not signed in." shown and the rendered container text
        holding no feature name alpha and no More or Settings button
    - id: hosted-read-only-keeps-authoring
      file: web/src/plan/hosted/hosted-core.contracts.test.tsx
      test: hosted planner contracts > hosted-read-only-keeps-authoring
      cwd: web
      scenario: >-
        reads canAuthorAtom from a store with a hosted ServerInfo whose read_only holds
        the Claude-unavailable line, then from a store with a solo ServerInfo whose
        read_only is non-empty; neither store has an authoring holder
      rejects: >-
        an atom that treats hosted read-only as locked documents, instead of true for
        the hosted store and false for the solo store
    - id: summaries-switch-read-only-when-hosted
      file: web/src/plan/hosted/hosted-core.contracts.test.tsx
      test: hosted planner contracts > summaries-switch-read-only-when-hosted
      cwd: web
      scenario: >-
        mounts the shell with a hosted ServerInfo whose summaries_auto is false and a
        mocked fetch, opens Settings on the Summaries pane and clicks the
        automatic-rebuild switch; then the same with a solo ServerInfo whose summaries_auto is false,
        where the browser is the authoring holder and the mocked POST answers 200
      rejects: >-
        a hosted switch that stays editable or posts the browser preference, instead of
        the hosted switch disabled and unchecked under "Set by your operator" with no
        request to /api/summaries/auto, and the solo switch, unchecked at first whatever
        localStorage holds under auto-rebuild-summaries, posting {"enabled":true} to
        /api/summaries/auto and then checked
    - id: hosted-hides-plain-http-banner
      file: web/src/plan/hosted/hosted-core.contracts.test.tsx
      test: hosted planner contracts > hosted-hides-plain-http-banner
      cwd: web
      scenario: >-
        renders the banner stack with a hosted ServerInfo whose remote is true and
        read_only holds the Claude-unavailable entry, then with a solo ServerInfo whose
        remote is true
      rejects: >-
        a plain-HTTP warning on a hosted planner, or a hosted read-only banner that
        adds solo's lead or a fix line, instead of no plain-HTTP banner and exactly "Claude
        is not available on this planner. Contact your administrator." for the hosted
        store, and the plain-HTTP banner for the solo store
    harness:
    - web/src/plan/hosted/hosted-core-contracts-kit.tsx
  - id: membership-and-roles
    name: Levels and roles
    description: |
      Build stage 2 of doc/plans/planner-collaboration/PLAN-hosted-foundation.md. Read its Decisions (13, 14, 15 and 29 above all) and doc/plans/planner-collaboration/briefs/hosted-foundation/common.md first; the contract is doc/product/planner-collaboration/section_02.md, with section_01.md "Identity" and "Operators inside the planner".
      Use parallel subagents and skills to maximize performance.
      LANES (plan Decision 31): every worker row runs on Codex with the model its Tier names (codex astra = gpt-6.2-astra, codex sol = gpt-6.2-sol) at effort xhigh, started through loom's Codex lane with its brief and common.md passed by absolute path. Split each unit into jobs of one concern, about four file changes each, in the brief's order; a unit's next job starts when its previous one returns; at most six Codex jobs run at once. Put every interface-drift memory that touches a brief into its job prompt; the landed name wins over the brief's. Codex compiles only: you run every test, cargo fmt and oxfmt after the jobs, and a brief's "passes" lines are your checks. A timed-out job is re-split against the partial tree, never sent again as it was. FIX CHAIN for a failing test or a review finding: a codex sol job with the output (codex astra first for a security, concurrency or data-loss finding); a second failure of the same test, or a finding still open after one fix, a codex astra job with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Every review round stays on loom-code-reviewer (opus).
      FIRST STEP (you): check hosted-core's merged names against common.md "Pinned interfaces" with loom map --find-all (Person, PersonView, RouteAccess, TargetFrom, Records, push::to_person, push::close_stale, upsert_person, people::get, on_new_person, IdentityLeases, acts_as_holder, refuse_claude, refuse_if_stopping, serve_hosted, connect_ws_as, post_as, HostedConfig.superowners) and record any drift as loom memory note "interface-drift: ..."; correct the briefs' names in the worker prompts.
      FOUNDATION (you, after the first step and before the wave): the contract freeze has scaffolded module declarations for the contract files; keep every line it wrote. Then add `pub mod membership;` to loom/src/plan_server/hosted/mod.rs and write loom/src/plan_server/hosted/membership/mod.rs with the pinned types (RoleSubject, MembershipChangeKind, MembershipChange, FeatureFlags, the on_change signature) and loom/src/plan_server/hosted/membership/levels.rs with PlannerLevel, LevelChange and the level_of, level_of_id and on_level_change signatures; add the roles SchemaPart in loom/src/plan_server/hosted/membership/store.rs and the levels SchemaPart in loom/src/plan_server/hosted/membership/level_store.rs (SQL as pinned in the membership brief) and list both in records::schema::all_parts(); add PlanMessage::MembershipChanged(MembershipChangedView), PlanMessage::MembersChanged { feature: String } and PlanMessage::LevelChanged(LevelChangedView) with the views in loom/src/plan_server/wire/hosted.rs and their arms in wire/tests_schema.rs, so the enforce and membership workers compile against each other from the start.
      PUBLIC SURFACE (the contract session writes the contracts from this text, common.md and the membership brief's route tables):
      - PlanContext::access() -> AccessCheck: require(&Person, &Target, Action, own) -> Result<(), AccessDenied>; role_of(&Person, feature) -> Option<FeatureRole> (None only for a feature that does not exist or is missing from the checkout; Viewer when nothing is granted; Owner for a superowner; else the highest of the person's grant and the grants of the groups the request carries); role_of_id(&self, id: &PersonId, feature: &str) -> Option<FeatureRole> (groups from the people row); require_for_id(&self, person: &Person, owner: Option<&str>, action: Action, own: bool) -> Result<(), AccessDenied> (None is NotFound); visible(&Person) -> Visible (every existing feature, standalone plan and project-wide document); pub fn denied_text(denied: &AccessDenied) -> &'static str for WebSocket answers. AccessDenied::NotFound answers 404 {"error":"not_found","message":"No feature here."}, byte-identical for a missing feature and one that never existed; RoleTooLow answers 403 {"error":"forbidden_role","message":"Your role in this feature does not allow this."}; ReadOnlyDocument answers 403 {"error":"read_only_document","message":"Project-wide documents are read-only in the planner."}; denied_text gives the same messages. Target::Standalone is Owner for a superowner or owner level, with GrantRoles refused as RoleTooLow, and Viewer for everyone else. gate.rs checks declared routes through gate_require(..), which wraps ctx.access().require(..).
      - hosted::access::commands::check_command(ctx: &PlanContext, conn: &ConnCtx, msg: &ClientMessage) -> Result<(), String>, one exhaustive match over every client command, called first by ws/dispatch.rs in hosted mode (Decision 25); after the role check Start, Send, ConfirmKickoff and ContinueKickoff go through refuse_claude (Withdraw, Permission, Interrupt and End do not); Suggest and SuggestionAnswer answer "Not available on a hosted planner.".
      - Role and level routes (RouteAccess::Handler): GET /api/roles?feature= ({owners, grants, groups, pending, log, may_manage, groups_known}); GET /api/people?q= (every signed-in person); POST /api/roles/set {feature, who, role} or {feature, group, role} with role viewer, commenter, editor or owner (viewer deletes the grant or withdraws a pending one; a group's owner is 400 bad_role; a subject holding an owner grant other than the actor is 403 owner_protected for everyone, superowners included; without GrantRoles a person may only lower their own grant); GET /api/levels ({people, log, may_manage}, everyone who has signed in plus configured superowners); POST /api/levels/set {person, level: superowner|owner|none}: 403 forbidden_level for a non-superowner, 404 unknown_person, 403 superowner_protected when lowering another superowner, 409 configured_superowner when a superowner named by plan.superowners lowers themself, 409 last_superowner when no other superowner (stored or configured) exists. In solo mode they answer 404; on an open planner 409 {"error":"open_planner"}. The roles route carries no presence (the dialog reads presentPeopleAtom, which plan 2 fills); log entries carry subject_person: Option<PersonView>.
      - Levels (Decision 15): membership::levels::level_of(ctx, &Person) -> Option<PlannerLevel> raises the acting person to superowner while the first sign-in raise is open (level_meta first_raise = open, set when the levels part is created; closed at install when plan.superowners is set, and after the first raise), in one Records::write; server_info's HostedView.level and the access check reach it for every identified person; level_of_id never raises; a plan.superowners entry matches a stable id, or an email ignoring case when HostedConfig::email_identifies() is true (grants and pending grants likewise; HostedView gains email_identifies: bool for the grant field); install emits one OpEvent::Warning naming plan.superowners when the raise is open and no superowner exists. may_create is level_of(..).is_some(), true for everyone on an open planner.
      - GET /api/features in hosted mode adds per feature role, from membership::feature_flags(ctx: &PlanContext, person: &Person, feature: &str) -> FeatureFlags { role: FeatureRole }; HostedView.may_create comes from membership::creation::may_create(ctx, &Person) and HostedView.level from levels::level_of; membership::creation::pending_of(ctx: &PlanContext, feature: &str) -> Option<PersonId> names the person whose unexpired pending creation holds a name (the enforce worker's chat scope reads it). A name is taken when project.tree.feature_names() contains it.
      - Tables role_grants, group_grants, pending_grants, role_log (with subject_kind TEXT and invitee TEXT: the typed text of a pending grant, else null), pending_creations (with kickoff TEXT NOT NULL, the kickoff's session id) in hosted::membership::store::SCHEMA; levels, level_log, level_meta in hosted::membership::level_store::SCHEMA. Claiming a pending grant sets subject to the person id on its existing granted log rows and writes no second row (Decision 28); claiming runs in the new-person hook, on an email change, and in after_install over every people row, so a grant never depends on the first request arriving after install. A pending creation is removed by its kickoff's failed send, rolled-back confirmation, discard or set-aside, and fulfilled only when the kickoff document appears, was absent from the previous snapshot and is not in HEAD's tree; clearing old rows, the creator's owner grant and deleting the pending row are one Records::write (Decision 14). A feature directory with no recorded roles has no owner, everyone views it and superowners run it; nothing sweeps it. MembershipChange { feature, subject: RoleSubject::{Person(PersonId), Group(String)}, kind: MembershipChangeKind::{Granted, RoleChanged}, role: FeatureRole, actor: Option<PersonId> }; LevelChange { person, level: Option<PlannerLevel>, actor: Option<PersonId> }; on_change and on_level_change hooks live in a Slot field of plan_server/services.rs and run after the change commits, once per change, so a hook reading the records sees the committed row.
      - Frames: hosted::access::frames::scope_of(ctx: &PlanContext, msg: &PlanMessage) -> FrameScope with FrameScope::{All, Feature(String), Doc(PathBuf), Paths(Vec<PathBuf>), Person(PersonId), PerConnection, Direct}; every hub send and open_frames checks it in hosted mode; Feature and Doc reach every signed-in connection while the feature exists and nobody while it is missing; a chat with no feature and no plan, or whose feature has a pending creation by its starter, is Person(starter); ServerStopping is All, SignedOut, MembershipChanged and LevelChanged are Direct. PlanMessage::MembershipChanged(MembershipChangedView { feature: String, role: FeatureRole }) (wire membership_changed) goes only to the person whose own grant changed, through push::to_person, with their effective role after it; PlanMessage::MembersChanged { feature } (wire members_changed) goes through push::to_members after any grant change on the feature, a group's included; PlanMessage::LevelChanged(LevelChangedView { level: Option<PlannerLevel> }) (wire level_changed) goes only to its subject.
      - Test support: tests::support::serve_hosted_with(superowner: &str, grants: &[(&str, FeatureRole)]) -> RunningServer sets superowners = [superowner], serves, sends one request as the superowner, grants each person the role on the fixture features alpha and beta through POST /api/roles/set, then sends one request as each grantee; post_as_in(server, person, groups: &[&str], path, content_type, body) is post_as with X-Forwarded-Groups.
      - web: Roles header control (RolesButton from web/src/plan/members/roles-button.tsx; rolesViewSchema, roleSchema, levelsViewSchema, levelSchema), the People item in the person menu opening the People dialog (members/people-dialog.tsx) with level menus only for superowners and none on another superowner's row, the role folded into canAuthorAtom (owner rights when there is no hosted ServerInfo; closed when hosted and the role is unknown; on standalone plan pages editor only with hosted.level set), useMembershipEvents mounted in PlanHeader refetching /api/features after the first hello and after each checklist, membership_changed, members_changed and level_changed frame (and /api/server after level_changed); no frame navigates; Home cards show the role and "Start a conversation" renders only when hosted.may_create; the grant field's group input renders only when groups_known; an unknown or missing feature route shows "No feature here." without echoing the name; members/presence.ts exports presentPeopleAtom (a writable atom of a ReadonlySet<string> of person ids, empty here) and each roles-list row whose person.id it holds shows "Here now" (Decision 27).
      CONTRACT FILES: loom/src/plan_server/tests/hosted_access_contracts.rs, loom/src/plan_server/hosted/membership/contract_tests.rs, web/src/plan/members/members.contracts.test.tsx. Contract tests start the server with tests::support::serve_hosted(HostedConfig::for_tests(..)) or serve_hosted_with(..) on a TempDir repository holding features alpha and beta (no recorded roles) whose visions carry a sentinel sentence and a standalone plan, act as people through get_as, post_as (naming the content type), post_as_in and connect_ws_as from 127.0.0.1.
      WAVE: one wave, the first job of all five units at once, each with "Your brief: <absolute path>. Read it in full before anything else." enforce runs on codex astra, the rest on codex sol (LANES).

      | Worker | Role | Tier | Files owned | Shared context | Brief path |
      | ------ | ---- | ---- | ----------- | -------------- | ---------- |
      | enforce | AccessCheck (role_of with request groups, role_of_id with stored groups, superowners as Owner, standalone by level, require_for_id, denied_text), gate_require in gate.rs, check_command in hosted/access/commands.rs with refuse_claude on Claude-bound commands, frame scopes checked in every hub send and open_frames (recipients collected under the lock, filtered outside it), Hello and filter_for, ServerStopping All, the may_create and level_of calls in server_info, ChatState's starter PersonId, push::to_members | codex astra | loom/src/plan_server/hosted/access/enforce.rs; loom/src/plan_server/hosted/access/enforce_tests.rs; loom/src/plan_server/hosted/access/frames.rs; loom/src/plan_server/hosted/access/frames_tests.rs; loom/src/plan_server/hosted/access/commands.rs; loom/src/plan_server/hosted/access/commands_tests.rs; loom/src/plan_server/hosted/access/mod.rs; loom/src/plan_server/hosted/push.rs; loom/src/plan_server/context.rs; loom/src/plan_server/context_hosted.rs; loom/src/plan_server/gate.rs; loom/src/plan_server/ws/hub.rs; loom/src/plan_server/ws/dispatch.rs; loom/src/plan_server/chat/access.rs; loom/src/plan_server/chat/dispatch.rs; loom/src/plan_server/chat/mod.rs; loom/src/plan_server/chat/publish.rs; loom/src/plan_server/review/commands.rs; loom/src/plan_server/review/setup.rs; loom/src/plan_server/trace/settle_queue.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/enforce.md |
      | read-paths | Handler checks on every Handler route (a missing feature's paths dropped from project-wide lists, turn sections of a missing feature or another person's kickoff answered as unknown, restore, findings status, summary targets, session brief and commands, attachments), kickoffs listed per starter (the draft store keeps the starter), the feature_flags call in features.rs, the missing-versus-unknown comparison sending one browser cookie | codex sol | loom/src/plan_server/features.rs; loom/src/plan_server/review/routes.rs; loom/src/plan_server/review/turn_routes.rs; loom/src/plan_server/review/compare.rs; loom/src/plan_server/trace/mod.rs; loom/src/plan_server/trace/status_route.rs; loom/src/plan_server/summaries/routes.rs; loom/src/plan_server/guidance/brief_route.rs; loom/src/plan_server/commands/mod.rs; loom/src/plan_server/uploads/mod.rs; loom/src/plan_server/chat/drafts.rs; loom/src/plan_server/chat/drafts/store.rs; loom/src/plan_server/chat/drafts/encode.rs; loom/src/plan_server/chat/drafts/handlers.rs; loom/src/plan_server/tests/hosted_reads.rs; loom/src/plan_server/tests/mod.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/read-paths.md |
      | membership | Tables (roles and levels parts), role and level routes (404 solo, 409 open, the owner and superowner checks inside the write, pending grants by id or email, group grants without owner), levels (configured superowners, the first sign-in raise in level_of, the install warning, stepping down), creation (may_create from the level, record_pending with the kickoff session id before the bridge send, take_pending on a failed send, drop_kickoff on discard and set-aside; fulfilment only for a document absent from HEAD, in one transaction with the clear and the creator's owner grant; 1-hour expiry), feature_flags, on_change and on_level_change hooks in a services.rs Slot run after commit with one event per change, the batch hook registered before files::install, pending grants claimed in the new-person hook, on email change and in after_install, the claimed grant's log row updated in place (invitee column), serve_hosted_with and post_as_in, role and level wire in wire/hosted.rs and HostedView.level in wire/server.rs, the zod schemas and fixtures | codex sol | loom/src/plan_server/hosted/membership/mod.rs; loom/src/plan_server/hosted/membership/store.rs; loom/src/plan_server/hosted/membership/level_store.rs; loom/src/plan_server/hosted/membership/levels.rs; loom/src/plan_server/hosted/membership/routes.rs; loom/src/plan_server/hosted/membership/level_routes.rs; loom/src/plan_server/hosted/membership/creation.rs; loom/src/plan_server/hosted/membership/tests.rs; loom/src/plan_server/hosted/membership/level_tests.rs; loom/src/plan_server/records/schema.rs; loom/src/plan_server/routes.rs; loom/src/plan_server/services.rs; loom/src/plan_server/tests/support.rs; loom/src/plan_server/chat/kickoff_cmd.rs; loom/src/plan_server/chat/draft_cmd.rs; loom/src/plan_server/chat/draft_continue.rs; loom/src/plan_server/chat/tests.rs; loom/src/plan_server/wire/hosted.rs; loom/src/plan_server/wire/server.rs; loom/src/plan_server/wire/mod.rs; loom/src/plan_server/wire/message.rs; loom/src/plan_server/wire/tests_schema.rs; loom/src/plan_server/wire/fixtures/**; web/src/plan/api/schema.ts; web/src/plan/api/fixtures/** | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/membership.md |
      | members-ui | Roles control (RolesButton) with the presentPeopleAtom mark (members/presence.ts), grant field with the group input only when groups_known, own-row lowering, People dialog from the person menu with superowner level menus, role folded into canAuthorAtom (standalone pages by level), useMembershipEvents in PlanHeader, /api/features and /api/server fetches, Home role labels and the Start a conversation card by may_create (members/role-atoms.ts, home/home.tsx), UnknownFeature in feature-layout.tsx with "No feature here.", suggestion controls hidden when hosted | codex sol | web/src/plan/members/**; web/src/plan/header/header.tsx; web/src/plan/header/overflow.tsx; web/src/plan/header/person-menu.tsx; web/src/plan/header/person-menu.test.tsx; web/src/plan/home/**; web/src/plan/feature/feature-layout.tsx; web/src/plan/state/atoms.ts; web/src/plan/state/atoms.test.ts; web/src/plan/trace/**; web/src/plan/files/doc-heading-view.tsx; web/src/plan/offers/offer-button.tsx; web/src/plan/chat/start-chat.tsx; web/src/plan/attachments/add-to-chat.tsx; web/src/plan/chat/stop-control.tsx; web/src/plan/chat/suggestion-cards.tsx; web/src/plan/review/send-to-author.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/members-ui.md |
      | journeys | Levels (including the levels after a restart), roles and viewer journeys on claude: "fake" (each asserts server.read_only is empty first), the claude-absent journey on claude: "none" (an editor opens, edits and saves a document through the page), the harness grant helper | codex sol | web/scripts/hosted/harness.mjs; web/scripts/hosted/journey-levels.mjs; web/scripts/hosted/journey-roles.mjs; web/scripts/hosted/journey-viewer.mjs; web/scripts/hosted/journey-claude-absent.mjs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/journeys.md |

      A struct literal or exhaustive match the compiler names in a file no row owns goes to the row whose change caused it; record the file in loom memory.
      WEB DIST: do not commit web/dist (hosted-operation runs in parallel; integration-verify rebuilds it). Build it locally for the journeys, then restore it: git restore --source=HEAD --worktree web/dist and remove untracked files under web/dist before committing.
      AFTER THE WAVE: cargo fmt --all (in loom/); one loom check membership-and-roles; review rounds: one reviewer with the loom-security-audit skill on enforce, read-paths and the level and role routes (a write a role or level does not allow, a way to lower another owner or superowner, a configured superowner stepping down in the app, a group made owner, the first sign-in raise firing twice or after plan.superowners is set, a missing feature's records reachable by status, body, headers or count), one on membership and members-ui (pending grants matched by email case-insensitively, owner and superowner protection, the group field rule, controls following a role change without navigation). FUNCTIONAL from the session shell, in this order: cd web && bun run build; cd loom && cargo build; scripts/hosted-journeys.sh --only levels --only roles --only viewer --only claude-absent loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys"; restore web/dist; record each outcome in loom memory.
      MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too); NEVER loom knowledge; NEVER Claude Code auto-memory.
    summary: >-
      The first person in becomes superowner, superowners make owners, owners create
      features and grant roles to people and groups; every signed-in person reads every
      feature with the role they hold, and every route, WebSocket command and
      broadcast checks it.
    dependencies:
    - hosted-core
    parallel_group: null
    acceptance:
    - command: cargo build --manifest-path loom/Cargo.toml
      timeout_secs: 1800
    - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
      timeout_secs: 1800
    - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::"
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test plan_server_cli
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: >-
        RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml
        --workspace --all-features --no-deps
      timeout_secs: 1800
    - command: bun --cwd "$PWD/web" run typecheck
      timeout_secs: 900
    - bun --cwd "$PWD/web" run format:check
    - bun --cwd "$PWD/web" run lint
    - command: bun --cwd "$PWD/web" run test
      timeout_secs: 2400
    setup: []
    files:
    - loom/src/plan_server/hosted/access/**
    - loom/src/plan_server/hosted/membership/**
    - loom/src/plan_server/hosted/mod.rs
    - loom/src/plan_server/hosted/push.rs
    - loom/src/plan_server/context.rs
    - loom/src/plan_server/context_hosted.rs
    - loom/src/plan_server/gate.rs
    - loom/src/plan_server/services.rs
    - loom/src/plan_server/ws/hub.rs
    - loom/src/plan_server/ws/dispatch.rs
    - loom/src/plan_server/chat/access.rs
    - loom/src/plan_server/chat/dispatch.rs
    - loom/src/plan_server/chat/mod.rs
    - loom/src/plan_server/chat/publish.rs
    - loom/src/plan_server/chat/kickoff_cmd.rs
    - loom/src/plan_server/chat/draft_cmd.rs
    - loom/src/plan_server/chat/draft_continue.rs
    - loom/src/plan_server/chat/tests.rs
    - loom/src/plan_server/chat/drafts.rs
    - loom/src/plan_server/chat/drafts/store.rs
    - loom/src/plan_server/chat/drafts/encode.rs
    - loom/src/plan_server/chat/drafts/handlers.rs
    - loom/src/plan_server/review/**
    - loom/src/plan_server/features.rs
    - loom/src/plan_server/files/**
    - loom/src/plan_server/search/**
    - loom/src/plan_server/concept/**
    - loom/src/plan_server/trace/**
    - loom/src/plan_server/summaries/**
    - loom/src/plan_server/guidance/**
    - loom/src/plan_server/commands/**
    - loom/src/plan_server/uploads/**
    - loom/src/plan_server/records/schema.rs
    - loom/src/plan_server/routes.rs
    - loom/src/plan_server/wire/**
    - loom/src/plan_server/tests/hosted_reads.rs
    - loom/src/plan_server/tests/hosted_access_contracts.rs
    - loom/src/plan_server/tests/mod.rs
    - loom/src/plan_server/tests/support.rs
    - web/src/plan/api/**
    - web/src/plan/members/**
    - web/src/plan/home/**
    - web/src/plan/header/header.tsx
    - web/src/plan/header/overflow.tsx
    - web/src/plan/header/person-menu.tsx
    - web/src/plan/header/person-menu.test.tsx
    - web/src/plan/feature/feature-layout.tsx
    - web/src/plan/state/atoms.ts
    - web/src/plan/state/atoms.test.ts
    - web/src/plan/trace/**
    - web/src/plan/files/**
    - web/src/plan/offers/offer-button.tsx
    - web/src/plan/chat/start-chat.tsx
    - web/src/plan/attachments/add-to-chat.tsx
    - web/src/plan/chat/stop-control.tsx
    - web/src/plan/chat/suggestion-cards.tsx
    - web/src/plan/review/send-to-author.tsx
    - web/scripts/hosted/harness.mjs
    - web/scripts/hosted/journey-levels.mjs
    - web/scripts/hosted/journey-roles.mjs
    - web/scripts/hosted/journey-viewer.mjs
    - web/scripts/hosted/journey-claude-absent.mjs
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/plan_server/hosted/access/enforce.rs
    - loom/src/plan_server/hosted/access/frames.rs
    - loom/src/plan_server/hosted/access/commands.rs
    - loom/src/plan_server/hosted/membership/routes.rs
    - loom/src/plan_server/hosted/membership/level_routes.rs
    - loom/src/plan_server/hosted/membership/levels.rs
    - loom/src/plan_server/hosted/membership/mod.rs
    - loom/src/plan_server/hosted/push.rs
    - loom/src/plan_server/tests/support.rs
    - web/src/plan/members/roles-dialog.tsx
    - web/src/plan/members/people-dialog.tsx
    - web/src/plan/members/presence.ts
    - web/scripts/hosted/journey-levels.mjs
    wiring:
    - source: loom/src/plan_server/routes.rs
      pattern: hosted::membership::routes()
      description: the role and level routes are registered
      literal: true
    - source: loom/src/plan_server/gate.rs
      pattern: gate_require(
      description: the gate checks declared feature routes against the person's role
      literal: true
    - source: loom/src/plan_server/ws/hub.rs
      pattern: scope_of(
      description: hosted hub sends are filtered by frame scope
      literal: true
    - source: loom/src/plan_server/ws/dispatch.rs
      pattern: check_command(
      description: hosted WebSocket commands pass the one command check
      literal: true
    - source: loom/src/plan_server/context_hosted.rs
      pattern: level_of(
      description: >-
        server_info reads the person's level, which raises the first person on a fresh
        planner
      literal: true
    - source: web/src/plan/header/header.tsx
      pattern: RolesButton
      description: the header mounts the Roles control
      literal: true
    - source: web/src/plan/header/person-menu.tsx
      pattern: PeopleDialog
      description: the person menu opens the People dialog
      literal: true
    - source: web/src/plan/members/roles-dialog.tsx
      pattern: presentPeopleAtom
      description: the roles-list rows read the presence atom plan 2 fills
      literal: true
    - source: web/scripts/hosted/journey-roles.mjs
      pattern: h.grant(
      description: the journeys call the harness's grant helper
      literal: true
    before_stage:
    - command: >-
        test -f loom/src/plan_server/hosted/access/table.rs && test -f
        loom/src/plan_server/records/people.rs
      description: hosted-core is merged
    after_stage:
    - command: >-
        rg -qF 'CREATE TABLE role_grants'
        loom/src/plan_server/hosted/membership/store.rs && rg -qF 'CREATE TABLE levels'
        loom/src/plan_server/hosted/membership/level_store.rs
      description: the roles and levels tables are parts of the records schema
    - command: "! rg -q 'default_owner|feature_creators|orphan_days|take-ownership' loom/src/plan_server web/src/plan"
      description: no default owner, feature creators, orphan period or Take ownership remains
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    - codex
    subagent_timeout_secs: 1800
    skills:
    - loom-rust
    - loom-security-audit
    - loom-react
    - loom-typescript
    contracts:
    - id: viewer-reads-every-feature
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: "serve_hosted_with(\"ada\", &[]): ada is a superowner, carol has no grant and no level; carol calls every GET route of all_routes() except /api/diff/turn and /api/turn-sections with feature=alpha, path=product/alpha/index.md, the trace and concept keys of alpha, q=<alpha sentinel>, and each route's own parameters (commit=<HEAD> for /api/compare and /api/at-commit, at-commit with path=doc/product/alpha/index.md, name= for /api/ref, section= an alpha section for /api/built)"
      rejects: >-
        a read path that still filters by grant, or a route that answers 400 for a
        missing parameter before any check, instead of a non-error answer for carol from
        every route, alpha's sentinel in her /api/doc and /api/search answers, and
        /api/features listing alpha and beta with role viewer
    - id: missing-and-unknown-feature-look-alike
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: "serve_hosted_with(\"ada\", &[(\"bo\", Editor)]); alpha's directories are removed and a watcher batch runs; carol, sending the same browser cookie on every request, requests GET /api/trace/alpha and GET /api/trace/nosuch; then ada posts POST /api/roles/set {feature: alpha, who: carol, role: editor} and the same for nosuch with Content-Type application/json"
      rejects: >-
        a 403 or a different body for the missing feature, or a role route that tells a
        missing feature from one that never existed, instead of byte-identical 404
        responses with message "No feature here." for each pair and no role_grants row written
    - id: role-table-enforced-on-routes
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: >-
        bo has no grant on alpha (a viewer), then ada grants him editor; POST
        /api/save?path=product/alpha/index.md with Content-Type text/plain and the current hash
        each time; then POST /api/settle on it (no body) as the editor
      rejects: >-
        a gate that checks existence but not role, instead of 403 forbidden_role for
        the viewer's save, the editor's save accepted, and 403 for the editor's settle
    - id: standalone-plans-need-owner-level
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: >-
        serve_hosted_with("ada", &[]); bo (no level) posts POST /api/save for the
        fixture's standalone plan with Content-Type text/plain and the current hash; ada
        raises bo to owner through POST /api/levels/set; bo saves again; carol (no level) GETs
        the plan through /api/doc
      rejects: >-
        standalone plans open to every editor of a feature or to everyone, instead of
        403 forbidden_role for bo's first save, his second save accepted, and carol's read
        answered 200
    - id: chat-commands-checked
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: >-
        a hosted server whose chat install records every start_session call; bo has no
        grant on alpha and cy is an editor; over connect_ws_as sockets bo, then cy, send
        a chat Start for feature alpha
      rejects: >-
        WebSocket commands that bypass the role check or fail only because Claude is
        absent, instead of bo's refusal text equal to "Your role in this feature does not
        allow this.", cy's Start failing with a different reason, and start_session never
        called for bo
    - id: claude-absent-keeps-saves
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: >-
        a hosted server whose read-only check reports Claude missing; cy is an editor
        of alpha; cy sends a chat Send over connect_ws_as, then POST
        /api/save?path=product/alpha/index.md with Content-Type text/plain and the current hash
      rejects: >-
        a planner that locks documents when Claude is missing, or lets Claude-bound
        commands through, instead of the Send refused with "Claude is not available on this
        planner. Contact your administrator." and the save accepted
    - id: group-role-applies-to-members
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: "serve_hosted_with(\"ada\", &[]); ada posts POST /api/roles/set {feature: alpha, group: design, role: editor}, then {feature: alpha, group: design, role: owner}; bo saves product/alpha/index.md through post_as_in with groups [design], cy through post_as_in with groups [ops]; then ada grants bo commenter in person and bo saves again with groups [design]"
      rejects: >-
        group grants ignored, groups read only from a stored profile, a group made
        owner, or a person's own lower grant overriding the group's, instead of 400 bad_role
        for the owner grant, bo's saves accepted both times, and cy's refused with 403
        forbidden_role
    - id: doc-change-reaches-viewers
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: >-
        ada (superowner) and carol (no grant) hold connect_ws_as sockets; a file under
        doc/product/alpha changes on disk; then alpha's directories are removed and a
        batch runs, and a trace_changed frame for alpha is broadcast
      rejects: >-
        a filter that still drops a feature's frames for people without a grant, or one
        that leaks a missing feature's frames, instead of ada and carol both receiving
        doc_changed for the path, and neither receiving the trace_changed frame for
        missing alpha
    - id: kickoff-chat-reaches-starter-only
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: >-
        a chat session with no feature and no plan, started by bo (ChatState records bo
        as starter; its ChatDelta::Session published through the chat module's publish
        path); ada (superowner), bo and carol then open connect_ws_as sockets; then an
        ItemAdded delta for that session is published through the same path
      rejects: >-
        unfiltered on-open frames, or a filter that drops chat frames for everyone,
        instead of bo's opening frames holding the chat snapshot and bo receiving the
        ItemAdded delta, and ada's and carol's opening and later frames holding no frame of
        that chat
    - id: server-stopping-reaches-everyone
      file: loom/src/plan_server/tests/hosted_access_contracts.rs
      scenario: carol (no grant, no level) holds a connect_ws_as socket; begin_shutdown runs
      rejects: >-
        a scope that drops frames without a feature for people without a grant, instead
        of carol's socket receiving server_stopping
    - id: creation-needs-owner-level
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: >-
        plan.superowners = "ada"; GET /api/server as ada and as bo; ada raises bo to
        owner through POST /api/levels/set with Content-Type application/json; GET
        /api/server as bo again; then membership::creation::record_pending for bo, the name alpha
        (which doc/product/alpha already carries) and kickoff session k1
      rejects: >-
        a may_create that is always true or reads groups, or a creation that takes an
        existing name, instead of hosted.may_create true for ada and false for bo, then
        true for bo, and alpha refused with no pending row written
    - id: first-sign-in-becomes-superowner
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: >-
        serve_hosted(HostedConfig::for_tests(..)) with no superowners on a fresh
        runtime directory; GET /api/server as ada, then as bo; the server stops and
        serve_hosted starts again on the same runtime directory; GET /api/server as cy, then as ada
      rejects: >-
        a raise that fires for every new person, for a later first-time person after a
        restart, or never, instead of hosted.level superowner for ada both times, and no
        level for bo and cy
    - id: superowners-setting-read
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: "plan.superowners = \"Bo@Example.com\" on a fresh runtime directory; ada sends the first request (GET /api/server), then bo (email bo@example.com); then bo posts POST /api/levels/set {person: bo, level: none} with Content-Type application/json"
      rejects: >-
        a first sign-in raise that ignores the setting, or a match that is
        case-sensitive or by id only, instead of no level for ada, superowner for bo, and 409
        configured_superowner with bo still a superowner
    - id: last-superowner-cannot-step-down
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: "no superowners setting; ada signs in first, then bo; ada posts POST /api/levels/set {person: ada, level: owner}; ada raises bo to superowner; bo posts {person: ada, level: owner}; ada posts {person: ada, level: owner} again"
      rejects: >-
        a planner left without a superowner, or one superowner able to lower another,
        instead of 409 last_superowner first, 403 superowner_protected for bo, then 200
        with ada an owner and bo the superowner
    - id: nobody-lowers-another-owner
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: "serve_hosted_with(\"ada\", &[(\"bo\", Owner), (\"cy\", Owner)]); bo posts POST /api/roles/set {feature: alpha, who: cy, role: viewer}; ada (superowner) posts the same; cy lowers her own role to viewer; bo lowers his own role to viewer; ada saves product/alpha/index.md and grants dee owner of alpha"
      rejects: >-
        an owner or superowner able to lower another owner, or a last-owner rule that
        keeps the last owner in place, instead of 403 owner_protected for bo and for ada,
        200 for both self-lowerings leaving alpha with no owner grant, and ada's save and
        grant accepted
    - id: grant-applies-at-first-sign-in
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: "ada (superowner) grants Bo@Example.com editor on alpha before any request from bo; bo's first request carries X-Forwarded-User: bo and X-Forwarded-Email: bo@example.com"
      rejects: >-
        matching pending grants by id only or case-sensitively, or logging the claim as
        a second row, instead of bo holding role editor on alpha and alpha's role_log
        holding exactly one granted row, with subject bo, actor ada, invitee bo@example.com
        and the grant's original at
    - id: lowering-pushed-to-person
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: "serve_hosted_with(\"ada\", &[(\"bo\", Editor)]); ada and bo hold connect_ws_as sockets; ada posts POST /api/roles/set {feature: alpha, who: bo, role: viewer} with Content-Type application/json"
      rejects: "a change that only writes the table, or one role frame sent to everyone, instead of bo's socket receiving membership_changed {feature: alpha, role: viewer} within 5 s, ada's socket receiving members_changed {feature: alpha} and no membership_changed, bo's next save on alpha answering 403 forbidden_role and his GET /api/doc on alpha answering 200"
    - id: missing-feature-hidden-then-returns
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: >-
        bo is an editor of alpha; alpha's directories are removed and a watcher batch
        runs; bo calls GET /api/features, GET /api/doc and GET /api/roles on alpha; the
        directories are restored and a batch runs; bo calls them again
      rejects: >-
        a feature that stays listed while missing, or loses its roles when it leaves
        the checkout, instead of alpha absent and 404 not_found while missing and bo an
        editor of alpha again after the restore
    - id: new-feature-under-old-name-inherits-nothing
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: >-
        bo is an editor of alpha and alpha has a role log; alpha's directories are
        removed and a watcher batch runs; membership::creation::record_pending records cy's
        pending creation of alpha (no kickoff is confirmed through a bridge); then the
        kickoff's document doc/product/alpha/index.md is written and a batch runs
      rejects: >-
        a new feature that keeps bo's grant or the old log, instead of cy as alpha's
        only owner grant, bo a viewer of alpha, and the old rows gone through clear_feature
    - id: restored-feature-keeps-its-roles
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: >-
        bo is an editor of alpha and alpha has a role log, all committed in the TempDir
        repository; alpha's directories are removed from the worktree (not committed)
        and a watcher batch runs; membership::creation::record_pending records cy's pending
        creation of alpha for kickoff session k1; then git checkout HEAD -- doc restores
        alpha and a batch runs
      rejects: >-
        a fulfilment that trusts the name alone, instead of bo still an editor of
        alpha, the role log unchanged, cy with no grant, and no pending_creations row left
    - id: pending-grant-claimed-after-install
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: >-
        a records store holding a people row for bo (email bo@example.com) and a
        pending_grants row for Bo@Example.com on alpha, written before the planner starts (as a
        first request during the load, or a restart between the people insert and the
        claim, would leave it); serve_hosted on that store; get_as bo GET /api/features
      rejects: >-
        claiming only in the new-person hook, instead of bo an editor of alpha after
        the load with no further sign-in and the pending row gone
    - id: membership-hooks-see-committed-change
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: >-
        hooks registered with membership::on_change and
        membership::levels::on_level_change before serve_hosted (as a later plan registers them) record each change and,
        inside the callback, read the subject's row through Records::read; no
        superowners setting; ada signs in first; ada grants bo (known) editor on alpha, changes bo
        to commenter, then to viewer, grants the group design commenter, raises bo to
        owner; cy, pending, signs in and claims an editor grant
      rejects: >-
        hooks fired before the commit, more than once per change, or not at all for a
        SQL write, a group grant, a claimed grant or the first sign-in raise, instead of
        level events in order (ada Superowner actor None, bo Owner actor ada) and role
        events in order (Granted Person bo editor actor ada, RoleChanged commenter,
        RoleChanged viewer, Granted Group design commenter, Granted Person cy editor actor None),
        each callback reading the row as committed (ada's levels row, editor, commenter,
        absent, design's row, bo's levels row, cy's row)
    - id: unowned-feature-run-by-superowners
      file: loom/src/plan_server/hosted/membership/contract_tests.rs
      scenario: >-
        plan.superowners = ada; the repository already holds feature beta with no
        recorded roles when the hosted planner starts; ada and bo call GET
        /api/roles?feature=beta and save beta's vision; ada grants bo owner of beta; bo saves again
      rejects: >-
        an unowned feature hidden, handed to someone automatically, or open to every
        editor, instead of beta listed for both with no owners, ada's save accepted, bo's
        first save refused with 403 forbidden_role and his second accepted
    - id: lowered-role-hides-controls
      file: web/src/plan/members/members.contracts.test.tsx
      test: lowered-role-hides-controls
      cwd: web
      scenario: "mounts the shell on a document page of /f/alpha with a hosted ServerInfo and an /api/features answer giving role editor; delivers members_changed {feature: alpha} with the refetch still answering editor, then membership_changed {feature: alpha, role: viewer} with the refetch answering viewer"
      rejects: >-
        navigating on a role frame, or keeping the controls of the old role, instead of
        the page staying on /f/alpha throughout, the Edit control present after
        members_changed and gone after membership_changed
    - id: viewer-sees-no-edit-controls
      file: web/src/plan/members/members.contracts.test.tsx
      test: viewer-sees-no-edit-controls
      cwd: web
      scenario: renders a document page of alpha whose /api/features answer gives role viewer
      rejects: >-
        hiding only the Roles dialog's grant field, instead of no Edit and no settle
        control
    - id: role-row-shows-presence
      file: web/src/plan/members/members.contracts.test.tsx
      test: role-row-shows-presence
      cwd: web
      scenario: >-
        opens the Roles dialog of alpha with owner ada and editor bo, then sets
        presentPeopleAtom to a set holding bo, then to an empty set
      rejects: >-
        a presence mark plan 2 has nowhere to put, or one keyed by display name,
        instead of no "Here now" mark at first, one on bo's row only after the set holds bo,
        and none after it empties
    - id: start-card-needs-owner-level
      file: web/src/plan/members/members.contracts.test.tsx
      test: start-card-needs-owner-level
      cwd: web
      scenario: >-
        renders Home with a hosted ServerInfo whose may_create is false and level
        absent, then with may_create true and level owner
      rejects: >-
        a Start a conversation card shown to everyone, instead of no "Start a
        conversation" control the first time and one the second
    - id: group-field-only-when-groups-reported
      file: web/src/plan/members/members.contracts.test.tsx
      test: group-field-only-when-groups-reported
      cwd: web
      scenario: >-
        opens the Roles dialog of alpha as a person with may_manage true and
        groups_known false, then with groups_known true, and opens the group field's role select
      rejects: >-
        a group field shown when the provider reports no groups, or one offering owner,
        instead of no group field the first time, and a group field whose role select
        offers exactly commenter and editor the second
    - id: people-dialog-controls-for-superowners
      file: web/src/plan/members/members.contracts.test.tsx
      test: people-dialog-controls-for-superowners
      cwd: web
      scenario: >-
        opens the People dialog from the person menu with /api/levels answering
        may_manage true and rows for ada (superowner, the viewer), cy (superowner) and bo (no
        level); then with may_manage false; then with a ServerInfo whose hosted.open is true
      rejects: >-
        level controls for everyone, a control on another superowner's row, or a People
        item on an open planner, instead of a level menu on bo's row and a step-down
        menu on ada's row and none on cy's the first time, no level menu the second, and no
        People item in the person menu the third
  - id: hosted-operation
    name: Hosted operation
    description: |
      Build stage 3 of doc/plans/planner-collaboration/PLAN-hosted-foundation.md. Read its Decisions 16-28 and doc/plans/planner-collaboration/briefs/hosted-foundation/common.md first; the contract is doc/product/planner-collaboration/section_09.md and section_01.md "Planner settings".
      Use parallel subagents and skills to maximize performance.
      LANES (plan Decision 31): every worker row runs on Codex with the model its Tier names (codex astra = gpt-6.2-astra, codex sol = gpt-6.2-sol) at effort xhigh, started through loom's Codex lane with its brief and common.md passed by absolute path. Split each unit into jobs of one concern, about four file changes each, in the brief's order; a unit's next job starts when its previous one returns; at most six Codex jobs run at once. Put every interface-drift memory that touches a brief into its job prompt; the landed name wins over the brief's. Codex compiles only: you run every test, cargo fmt and oxfmt after the jobs, and a brief's "passes" lines are your checks. A timed-out job is re-split against the partial tree, never sent again as it was. FIX CHAIN for a failing test or a review finding: a codex sol job with the output (codex astra first for a security, concurrency or data-loss finding); a second failure of the same test, or a finding still open after one fix, a codex astra job with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Every review round stays on loom-code-reviewer (opus).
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
      WAVE: one wave, the first job of both units at once, each with "Your brief: <absolute path>. Read it in full before anything else." stop-sequence runs on codex astra, surfaces on codex sol (LANES).

      | Worker | Role | Tier | Files owned | Shared context | Brief path |
      | ------ | ---- | ---- | ----------- | -------------- | ---------- |
      | stop-sequence | First moves begin_shutdown, install_stop_handler and serve_until_stopped into operation/stop.rs; ordered stop steps with budgets, HOSTED_DEADLINE armed on the first signal and disarmed after the last cleanup, the bounded abort, health and readiness, OpEvent::Ready in loading.rs, "The planner is restarting" in router.rs, bridge refusal while stopping, the solo read_configured call in plan_server::run | codex astra | loom/src/plan_server/shutdown.rs; loom/src/plan_server/shutdown/steps.rs; loom/src/plan_server/shutdown_tests.rs; loom/src/plan_server/mod.rs; loom/src/plan_server/operation/mod.rs; loom/src/plan_server/operation/stop.rs; loom/src/plan_server/operation/health.rs; loom/src/plan_server/operation/deadline.rs; loom/src/plan_server/operation/tests.rs; loom/src/plan_server/router.rs; loom/src/plan_server/lifecycle.rs; loom/src/plan_server/loading.rs; loom/src/plan_session/bridge/** | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-operation/stop-sequence.md |
      | surfaces | Fetch policy in loom's configuration in both modes (read_configured at start, both keys in one set_scoped_all on save), Always allow refused first when hosted, the chat fetch tests isolated with redirect_user_config, prerequisite log lines (emit_hosted_warnings called from hosted/run.rs), banners, hidden execution controls (Run row; run and pressure offers through hideExecutionOffers in use-feature.ts), read-only settings, stop and restart journeys (restart asserts the open-planner nickname and the page marker) | codex sol | loom/src/plan_server/web_fetch/mod.rs; loom/src/plan_server/web_fetch/store.rs; loom/src/plan_server/web_fetch/routes.rs; loom/src/plan_server/web_fetch/tests.rs; loom/src/plan_server/web_fetch/contract_tests.rs; loom/src/plan_server/chat/fetch_cmd.rs; loom/src/plan_server/chat/tests_dispatch/fetches.rs; loom/src/plan_server/prereq.rs; loom/src/plan_server/prereq_tests.rs; loom/src/plan_server/hosted/run.rs; web/src/plan/header/banners.tsx; web/src/plan/header/banners.test.tsx; web/src/plan/run/**; web/src/plan/feature/run-panel.tsx; web/src/plan/feature/run-panel.test.tsx; web/src/plan/feature/run-start-control.test.tsx; web/src/plan/feature/run-scope.ts; web/src/plan/feature/checklist-offers.ts; web/src/plan/feature/checklist-offers.test.ts; web/src/plan/feature/use-feature.ts; web/src/plan/chat/pressure/use-pressure.ts; web/src/plan/settings/**; web/scripts/hosted/journey-restart.mjs; web/scripts/hosted/journey-stop.mjs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-operation/surfaces.md |

      A struct literal or exhaustive match the compiler names in a file no row owns goes to the row whose change caused it; record the file in loom memory.
      INTEGRITY: these test edits are expected, and each event's reason names Decision 19 (the web fetch policy moves into loom's configuration): loom/src/plan_server/chat/tests_dispatch/fetches.rs and loom/src/plan_server/web_fetch/tests.rs. An event on any other file is a defect to revert.
      WEB DIST: do not commit web/dist (membership-and-roles runs in parallel; integration-verify rebuilds it). Build it locally for the journeys, then restore it as that stage does.
      AFTER THE WAVE: cargo fmt --all (in loom/); one loom check hosted-operation; review rounds (one on the stop sequence: lost wake-ups, a hook that never returns, a step over budget, the forced exit racing the normal stop, solo's drain unchanged; one on surfaces). FUNCTIONAL from the session shell, in this order: cd web && bun run build; cd loom && cargo build; scripts/hosted-journeys.sh --only stop --only restart loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys"; restore web/dist; record each outcome in loom memory. The stop journey runs claude: "fake" holding a turn for its 503, 200 and banner steps, and a never-finishing case that must exit within 25 to 28 s with status 0 and stopped in the log.
      MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too); NEVER loom knowledge; NEVER Claude Code auto-memory.
    summary: >-
      A hosted planner stops in order within 28 seconds of SIGTERM, answers health
      and readiness checks, shows the restarting and Claude-unavailable banners, hides
      execution controls, shows operator settings read-only, and comes back after a
      restart.
    dependencies:
    - hosted-core
    parallel_group: null
    acceptance:
    - command: cargo build --manifest-path loom/Cargo.toml
      timeout_secs: 1800
    - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
      timeout_secs: 1800
    - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::"
      timeout_secs: 1200
    - command: "cargo test --manifest-path loom/Cargo.toml --lib user_config::"
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test plan_server_cli
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts
      timeout_secs: 1200
    - command: cargo test --manifest-path loom/Cargo.toml --test maintainability
      timeout_secs: 1200
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: >-
        RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml
        --workspace --all-features --no-deps
      timeout_secs: 1800
    - command: bun --cwd "$PWD/web" run typecheck
      timeout_secs: 900
    - bun --cwd "$PWD/web" run format:check
    - bun --cwd "$PWD/web" run lint
    - command: bun --cwd "$PWD/web" run test
      timeout_secs: 2400
    setup: []
    files:
    - loom/src/plan_server/shutdown.rs
    - loom/src/plan_server/shutdown/steps.rs
    - loom/src/plan_server/shutdown_tests.rs
    - loom/src/plan_server/mod.rs
    - loom/src/plan_server/operation/**
    - loom/src/plan_server/router.rs
    - loom/src/plan_server/lifecycle.rs
    - loom/src/plan_server/loading.rs
    - loom/src/plan_server/hosted/run.rs
    - loom/src/plan_server/web_fetch/**
    - loom/src/plan_server/chat/fetch_cmd.rs
    - loom/src/plan_server/chat/tests_dispatch/fetches.rs
    - loom/src/plan_server/prereq.rs
    - loom/src/plan_server/prereq_tests.rs
    - loom/src/plan_session/bridge/**
    - web/src/plan/header/banners.tsx
    - web/src/plan/header/banners.test.tsx
    - web/src/plan/run/**
    - web/src/plan/feature/run-panel.tsx
    - web/src/plan/feature/run-panel.test.tsx
    - web/src/plan/feature/run-start-control.test.tsx
    - web/src/plan/feature/run-scope.ts
    - web/src/plan/feature/checklist-offers.ts
    - web/src/plan/feature/checklist-offers.test.ts
    - web/src/plan/feature/use-feature.ts
    - web/src/plan/chat/pressure/use-pressure.ts
    - web/src/plan/settings/**
    - web/scripts/hosted/journey-restart.mjs
    - web/scripts/hosted/journey-stop.mjs
    auto_merge: null
    working_dir: '.'
    stage_type: standard
    artifacts:
    - loom/src/plan_server/operation/stop.rs
    - loom/src/plan_server/operation/deadline.rs
    - loom/src/plan_server/operation/health.rs
    wiring:
    - source: loom/src/plan_server/router.rs
      pattern: /healthz
      description: the router answers health checks before the gate
      literal: true
    - source: loom/src/plan_server/operation/stop.rs
      pattern: deadline::arm(
      description: the first hosted SIGTERM arms the exit
      literal: true
    - source: loom/src/plan_server/operation/stop.rs
      pattern: HOSTED_DEADLINE
      description: the armed exit uses the pinned 25-second deadline
      literal: true
    - source: loom/src/plan_server/hosted/run.rs
      pattern: emit_hosted_warnings(
      description: the hosted launch writes one operator warning per missing prerequisite
      literal: true
    - source: loom/src/plan_server/loading.rs
      pattern: OpEvent::Ready
      description: the operator log says ready where the load finishes
      literal: true
    - source: loom/src/plan_server/mod.rs
      pattern: read_configured(
      description: solo reads the web fetch policy from loom's configuration at start
      literal: true
    - source: loom/src/plan_server/chat/fetch_cmd.rs
      pattern: is_hosted()
      description: Always allow is refused in hosted mode
      literal: true
    before_stage:
    - command: >-
        test -f loom/src/plan_server/hosted/oplog.rs && test -f
        web/scripts/hosted/harness.mjs
      description: hosted-core is merged
    after_stage:
    - command: rg -qF 'WritePendingText' loom/src/plan_server/shutdown.rs
      description: the stop sequence has the step plan 2 connects to
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    - codex
    subagent_timeout_secs: 1800
    skills:
    - loom-rust
    - loom-react
    - loom-typescript
    contracts:
    - id: solo-fetch-policy-in-config
      file: loom/src/plan_server/web_fetch/contract_tests.rs
      scenario: "a solo planner on a TempDir git repository with no .loom/work and the user file redirected with user_config::redirect_user_config(<TempDir>/config.toml); after the token bootstrap (the holder's cookies), GET /api/web-fetch for the revision, then POST /api/web-fetch {mode: listed, domains: [example.com], revision: <it>} with Content-Type application/json; then GET /api/web-fetch; then a second planner on a repository whose .loom/work/config.toml exists and whose user file holds plan.web_fetch_mode = never, the same GET and POST; then a third save on the second planner after the project file is made read-only"
      rejects: >-
        a policy saved to web-fetch.json in the runtime directory, always written to
        the user file, split across the two files, or applied after a failed write, instead
        of the user file holding plan.web_fetch_mode = listed and plan.web_fetch_hosts =
        example.com in [plan] and the GET answering the same with no web-fetch.json
        written; the second planner writing both keys to the project file's [planning] table
        with GET answering listed; and the third save answering an error with both files
        and the GET's policy unchanged
    - id: stop-steps-run-in-order
      file: loom/src/plan_server/operation/contract_tests.rs
      scenario: >-
        a Shutdown with one hook in each of FinishTurns, WritePendingText and Announce
        registered in that order, each recording its start and end instants, the Announce
        hook sleeping longest (150 ms) and the others 20 ms; begin() and join; a further
        hook for Announce registered after the Announce step has finished
      rejects: >-
        draining every hook concurrently, or a join that returns between steps, instead
        of each step starting after the previous step's hooks ended, the join returning
        only after the FinishTurns hook ended, and the late Announce hook run at once
    - id: hosted-stop-exits-by-deadline
      file: loom/src/plan_server/operation/contract_tests.rs
      scenario: >-
        deadline::arm(200 ms, finished false, exit sending its code on a channel); then
        a second arm with finished set to true at 50 ms; and the value of
        deadline::HOSTED_DEADLINE
      rejects: >-
        a deadline that waits for the drains or an unpinned cap, instead of exit(0)
        received within 1 s for the first, no exit for the second, and HOSTED_DEADLINE equal
        to 25 s
    - id: readyz-follows-load-and-stop
      file: loom/src/plan_server/operation/server_contract_tests.rs
      scenario: >-
        crate::plan_server::launch::start_hosted(Arc::new(HostedConfig::for_tests(..)),
        runtime, Arc::default(), a read-only check that blocks on a channel until the
        test releases it, then reports no missing prerequisite); GET /readyz and /healthz
        with no identity headers; release the check and wait for the load; GET both again;
        register a WritePendingText hook that blocks on a second channel, run
        begin_shutdown, then GET both again and send a chat Start for feature alpha over a
        connect_ws_as socket opened before the stop; release the hook
      rejects: >-
        readiness behind the identity gate, 200 during the load, or readiness unchanged
        by a stop, instead of 503 and 200 ok before the release, 200 ready and 200 ok
        after the load, 503 and 200 ok during the held drain, and the chat Start answered
        with ok false and the text "The planner is restarting"
    - id: always-allow-refused-when-hosted
      file: loom/src/plan_server/operation/server_contract_tests.rs
      scenario: >-
        tests::support::serve_hosted(HostedConfig::for_tests(..)) with no chat session;
        ada's connect_ws_as socket sends the chat AllowFetchHost command for example.com
      rejects: >-
        a refusal that comes only from a missing chat or a role check, or a hosted
        planner that writes the host into the fetch policy, instead of the answer text
        exactly "Set by your operator." and the stored policy unchanged
    - id: hosted-hides-run-controls
      file: web/src/plan/run/hosted.contracts.test.tsx
      test: hosted operation contracts > hosted-hides-run-controls
      cwd: web
      scenario: >-
        renders the metaplan page's Run row and its checklist offers (start_run,
        pressure_test) and a written plan's pressure-test action with a hosted ServerInfo
      rejects: >-
        hiding only the run dialog button, instead of no run, pressure-test, Abandon,
        commit or dashboard control, no text "Run" or "Start a run", and no fetch of
        /api/run/state
    - id: operator-settings-read-only-when-hosted
      file: web/src/plan/run/hosted.contracts.test.tsx
      test: hosted operation contracts > operator-settings-read-only-when-hosted
      cwd: web
      scenario: opens Settings with a hosted ServerInfo and a fetch policy of listed hosts
      rejects: >-
        an editable host list, instead of the hosts shown under "Set by your operator"
        with no input or save control
  - id: integration-verify
    name: Integration verification
    description: |
      Final verification of doc/plans/planner-collaboration/PLAN-hosted-foundation.md. Verify FUNCTIONAL INTEGRATION, not just tests passing. NEVER Claude Code auto-memory.
      LANES (plan Decision 31): fixes go through the FIX CHAIN: a codex sol job (gpt-6.2-sol, effort xhigh, brief by absolute path) with the failure or finding; codex astra (gpt-6.2-astra) first for a security, concurrency or data-loss finding and for a second attempt with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Codex compiles only; you run every check. Every reviewer is loom-code-reviewer on opus, and each fix is re-reviewed.
      CONTEXT: read the plan's Overview, Decisions and Interfaces sections by line range, loom memory show --all (interface-drift and journey notes first), doc/loom/knowledge/INDEX.md and only the relevant sections.
      WEB DIST: you build it (no subagent does): cd web && bun run build after the last code change and before the final review round, then commit web/dist with the stage (the parallel stages did not); a rebuild after that round needs a fresh review.
      BUILD AND TEST (zero tolerance, nothing is pre-existing): run loom check integration-verify once beside the final review round; fix every failure through the FIX CHAIN in LANES and re-check only failed criteria with --criterion <n>.
      CODE REVIEW: parallel loom-code-reviewer subagents (opus): (1) security, with the loom-security-audit skill: identity (assertion algorithm and audience, header trust, forwarded origin, open-planner cookie), the not-signed-in path, access on every route, command and frame, a missing feature's records on every read path, role and level changes (owner and superowner protection, the first sign-in raise, configured superowners), records file permissions and SQL parameters, the operator log never carrying document or chat text; (2) architecture: solo unchanged (diff every solo path), interfaces match common.md for plans 2 and 3, maintainability; (3) tests: each contract fails on its named wrong implementation. Every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>.
      FUNCTIONAL from the session shell, in this order: cd web && bun run build; cd loom && cargo build; cd loom && cargo audit --no-fetch; scripts/hosted-journeys.sh loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys" (all journeys); a manual hosted start with an unreachable key source (exits non-zero naming plan.key_source); loom plan --hosted --help. Record outcomes and the commit SHA reviewed in loom memory; the CI job "Hosted journeys" must be green on that SHA before the plan branch merges (say so in memory if this session cannot run Chrome).
      SPEC CONFORMANCE: walk section_01, section_02 and the section_09 headings on the Implements line, every Settings pane against section_01 "Planner settings" (Decision 26: planner-wide settings read-only in hosted mode, per-person reading preferences kept in the browser), and doc/product/feat-planner/section_12.md where it says the web fetch policy belongs to the project (Decision 19 moves it into loom's configuration); fix the code for each gap or record a spec-conformance question.
      Record discoveries to loom memory for knowledge-distill, including stale knowledge: loom memory note "stale-knowledge: ...".
    summary: >-
      Runs the whole gate once, rebuilds the web bundle, reviews identity and access
      for security, checks the hosted journeys and confirms sections 01, 02 and 09's
      operating parts are met.
    dependencies:
    - membership-and-roles
    - hosted-operation
    parallel_group: null
    acceptance:
    - command: cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast
      timeout_secs: 3600
    - command: cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings
      timeout_secs: 1800
    - cargo fmt --manifest-path loom/Cargo.toml --check
    - command: >-
        RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml
        --workspace --all-features --no-deps
      timeout_secs: 1800
    - cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources
    - command: "./scripts/flake-check.sh --runs 10 plan_server::hosted:: plan_server::operation:: plan_server::shutdown"
      timeout_secs: 3600
    - command: bun --cwd "$PWD/web" run check
      timeout_secs: 2400
    - command: >-
        cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/hosted-dist.XXXXXX") &&
        node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r "$d" dist
      timeout_secs: 900
    - command: >-
        cargo build --manifest-path loom/Cargo.toml && ./loom/target/debug/loom plan
        --help | rg -qF -- '--public-url'
      timeout_secs: 1800
    setup: []
    files: []
    auto_merge: null
    working_dir: '.'
    stage_type: integration-verify
    artifacts: []
    wiring: []
    wiring_tests:
    - name: hosted flags are registered
      command: ./loom/target/debug/loom plan --help
      success_criteria:
        exit_code: 0
        stdout_contains:
        - --hosted
        - --trusted-proxy
        - --sign-out-url
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
    - codex
    skills:
    - loom-rust
    - loom-security-audit
  - id: knowledge-distill
    name: Knowledge distillation
    description: |
      Curate all stage memories into permanent knowledge; update user docs. NEVER Claude Code auto-memory.
      SINGLE-AGENT: do NOT spawn subagents; lean on the memories and keep code spot-reads narrow.
      START with loom memory pending --group; read the plan's Overview, Decisions and Interfaces by line range and the knowledge sections it touches.
      CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>"; plan-server.md "Gate order", "Shutdown" and "Presence and authoring", and planner-web-shell.md "Header and dock" (Share is gone) are expected to need it, and architecture/planning-session-bridge.md, which says the web fetch policy lives in web-fetch.json and belongs to the project (Decision 19 moves it into loom's configuration).
      Then a tier-2 topic architecture/planner-hosted-mode (identity gate and modes, records store and schema parts, missing features and clear_feature, RouteAccess and permits, levels and roles (the first sign-in raise, plan.superowners, person and group grants, owner and superowner protection), AccessCheck, command check and frame scopes, push, operator log, stop steps, harness), with a blurb and a 2-4 line summary in architecture.md; mistakes as ## headings with What happened, Why, Prevention, Fix; interface drift recorded by the later stages' first steps belongs in the topic as current truth.
      README.md: a "Hosted planner" section covering loom plan --hosted and its flags --public-url, --provider, --trusted-proxy and --sign-out-url; the plan.* keys (plan.provider, plan.superowners and the rest) and where they live; providers and trusted proxies, with every provider kind (pomerium, entra-app-proxy, authelia, traefik-forward-auth, oauth2-proxy), the entra-app-proxy header names to configure in Entra's header-based single sign-on (X-Entra-User-Id from user.objectid, X-Entra-User-Name, X-Entra-User-Email), its connector's address as the trusted proxy (required: the planner refuses to start without it), that every header loom reads must be configured in Entra, that with Entra superowners and grants name the Entra object id and never an email, the optional groups header ("Groups assigned to the application" recommended; a person in more than 150 to 200 groups gets none and loses every role held through a group), a subsection headed "Entra forgery check" telling the operator to send forged X-Entra-User-Id, X-Entra-User-Name and X-Entra-User-Email headers through the public URL and confirm /api/me still names the signed-in person, and to stop using the planner if it does not, its default sign-out URL, and that Azure "Easy Auth" is not supported; that any request carrying an identity header twice is refused as not signed in; superowners (the first person to sign in, or plan.superowners, which is also how an operator restores superowners; set it before an upgrade that clears levels); the open planner warning; health checks; the operator log; SIGTERM, with the sentence "Set terminationGracePeriodSeconds: 30 or more, since the planner exits at most 28 seconds after SIGTERM."; the runtime directory on a persistent volume; the sentence "Back up the runtime directory and the repository together."; a recommendation that nested codebases be git submodules of the top repository, since only submodules record which version of each codebase the project holds (section 09 "The repository"); the sentence "Settings apply at restart."; the sentence "/tmp must be writable: the planner keeps its save lock there."; a list headed "Left to the hosting environment" naming the checkout, TLS and the Claude credentials; and that git push --mirror publishes refs/loom/ (metaplan "Versions in git"). CONTRIBUTING.md: how to run scripts/hosted-journeys.sh.
      SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
      RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> right after the write; finish with loom memory pending --strict.
      LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
    summary: >-
      Records how hosted mode works (identity, records store, access, frame
      filtering, stop steps) for the next two plans, and documents running a hosted planner.
    dependencies:
    - integration-verify
    parallel_group: null
    acceptance:
    - loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt
    - loom memory pending --strict
    - test -f doc/loom/knowledge/architecture/planner-hosted-mode.md
    - rg -qF 'loom plan --hosted' README.md
    - rg -qF -- '--public-url' README.md
    - rg -qF 'plan.provider' README.md
    - rg -qF 'plan.superowners' README.md
    - rg -qF 'entra-app-proxy' README.md
    - rg -qF -- '--trusted-proxy' README.md
    - rg -qF -- '--sign-out-url' README.md
    - rg -qF 'Entra forgery check' README.md
    - rg -qF 'X-Entra-User-Id' README.md
    - rg -qi 'submodule' README.md
    - rg -qF 'Back up the runtime directory and the repository together' README.md
    - rg -qF 'terminationGracePeriodSeconds' README.md
    - rg -qF 'Settings apply at restart' README.md
    - rg -qF '/tmp must be writable' README.md
    - rg -qF 'Left to the hosting environment' README.md
    - rg -qF 'scripts/hosted-journeys.sh' CONTRIBUTING.md
    - "! rg -qF 'web-fetch.json' doc/loom/knowledge/architecture/planning-session-bridge.md"
    setup: []
    files:
    - doc/loom/knowledge/**
    - README.md
    - CONTRIBUTING.md
    auto_merge: null
    working_dir: '.'
    stage_type: knowledge-distill
    artifacts: []
    wiring: []
    context_ceiling_tokens: null
    sandbox: {}
    ultracode: false
    implementers:
    - claude
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-03: Claude fable, Codex gpt-6.2-astra; 1 round, review addressed
- Note (after section 02's roles rewrite): findings of that round about invitations, the default
  owner, "Feature creators", possibly orphaned features, Take ownership and non-member filtering
  no longer apply; Decisions 13, 14, 15, 28 and 29 state the levels-and-roles model that replaced
  them, and the plan has not been pressure-tested since.
