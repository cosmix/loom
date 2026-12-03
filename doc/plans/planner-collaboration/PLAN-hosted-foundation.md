# PLAN: Hosted Foundation

Implements: section_01, section_02, section_09#what-a-hosted-planner-does, section_09#the-repository, section_09#operating-the-process, section_09#stopping, section_09#restart-and-recovery, section_09#records-and-retention, section_09#security-in-operation, section_09#left-to-the-hosting-environment

Settled: b44022d7fcc1 stub 7a0e8f4265ec upstream e6123c0ba12a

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
from losing its Share control and keeping its web fetch policy in loom's configuration
(Decision 19).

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
3; this plan gives them the stop step and the reconnect.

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
   other loom configuration: the project's `.loom/work/config.toml` read key by key over
   `~/.loom/config.toml`, the file winning over a flag (section 01). Nothing an operator controls
   lives anywhere else. They are viewed and changed with `loom config` (its editor and its command
   line) and, in solo mode, the web UI's Settings; hosted mode's Settings show them read-only. The
   editor (`commands/config/tui/state/scope.rs`) and the dashboard's configuration dialog
   (`commands/status/web/config_api/`) already set both levels and stay as they are. The command
   line (`loom config -k`, `--list`, `--print`), which today reads and writes only
   `~/.loom/config.toml`, gains `--project` to read or write the project's file, and its reads
   without it resolve both files and name the file each value comes from.
   Lists are comma-separated string keys, with no new list value kind in `user_config/keys.rs`.
   Apart from the web fetch keys (Decision 19), the keys apply only in hosted mode; solo's flags
   and defaults do not change.
4. **Signed assertions** are verified with the `jsonwebtoken` crate on its `aws_lc_rs` backend
   (aws-lc-rs is already in `Cargo.lock` through `reqwest`), algorithms `ES256`, `RS256`, `EdDSA`
   only, `exp` required with 60 s leeway, `aud` must contain the public origin's host. Keys come
   from a JWKS URL (the existing blocking `reqwest` client) or a file, refetched at most once a
   minute on an unknown `kid`. It is the most used Rust JWT crate, MIT-licensed, and brings no new
   crypto stack.
5. **Trusted headers** are accepted only from `--trusted-proxy` addresses when the list is set,
   and from anyone with section 01's start warning when it is not; forwarded scheme and host
   (`X-Forwarded-Proto`, `X-Forwarded-Host`) follow the same trust rule. Only that pair is read,
   not RFC 7239 `Forwarded`, since every named provider sends them.
6. **The open planner's identity** is a server-minted 128-bit cookie `loom_plan_person_<port>`
   (`SameSite=Lax`, a year) with person id `nick:<hex>`, its nickname kept on the `people` row so it
   survives restarts.
7. **Closing connections within 5 minutes of the provider's session ending.** The server keeps an
   identity lease per person and browser, renewed by every request the provider vouches for; the
   web app calls `GET /api/me` every 2 minutes; the 1 s tick closes the WebSocket connections of a
   person whose newest lease is older than 5 minutes, after a `signed_out` frame. The planner
   cannot ask the provider directly, and a request through the proxy is the provider's own answer.
   Messages on an open WebSocket never pass the provider's check (proxies check a socket only when
   it opens), so the socket cannot renew the lease; reopening it on a timer was rejected because
   every reopen re-syncs open documents and re-announces presence. (Decided with the user.)
8. **Request heads up to 64 KiB in hosted mode** (16 KiB stays for solo and the dashboard), since
   proxies forward their own session cookies, often several 4 KiB chunks.
9. **One SQLite database, `records.sqlite`, in the runtime directory**, through `rusqlite` with
   its bundled SQLite (metaplan decision), WAL, one connection behind a mutex, file mode 0600, a
   symlinked file refused. Other modules add tables through `records::schema::all_parts()`, one
   line per module. There are no migrations (project `CLAUDE.md`); a schema change resets only the
   part it touches. Each part's hash (of its name and SQL) and the tables its SQL created are
   stored in the database. At start, a part whose hash differs, or a stored part no longer listed,
   has its tables dropped and is created afresh; a new part is created; unchanged parts keep their
   rows, so an upgrade that adds chat tables keeps memberships. Before dropping anything the store
   writes a copy of the whole database (`VACUUM INTO records.sqlite.<UTC timestamp>.old`), and the
   start line names the reset parts and the copy. Parts never reference another part's tables
   (no cross-part foreign keys), so each can be reset alone. Memberships are their own part,
   since losing them locks people out of every feature: the planner's database is the only place
   they are kept, and the sign-in provider cannot rebuild them.
10. **A missing feature's records are hidden, and cleared only when its name is reused**
    (section 02, "Deleting a feature"). Nothing is deleted when a feature's directory leaves the
    checkout: `ctx.access()` treats a feature with no directory as one nobody belongs to, so every
    read path, frame and route already hides it, and its rows return with the directory.
    `records::clear_feature(ctx, name)` deletes the rows of every `FeatureTable` for that name in
    one transaction, then runs the `records::on_feature_deleted` hooks (plan 2's hidden refs) and
    logs a line; its only caller is feature creation, when a new feature's directory appears with
    a pending creation under a name that still has records (Decision 14). Modules list their
    feature-keyed tables in their `SchemaPart`.
11. **Route access is declared, not inferred.** `RouteSpec` gains `access: RouteAccess` (`Open`,
    `Feature { action, from }`, `Handler`, `SoloOnly`); a test fails any route without one, and
    `permits(role, action, own)` encodes section 02's table row for row with an exhaustive match.
    Solo ignores `access`; hosted ignores the authoring `role` (no holder in hosted mode; the solo
    holder code is left to solo mode, per the vision's planning note).
12. **Broadcast frames are filtered in one place.** In hosted mode `PlanHub::broadcast` passes every
    frame through `hosted::access::frames::scope_of`, an exhaustive match over `PlanMessage`, and
    sends each connection only what its person may see (lists rewritten per receiver). A new
    variant cannot compile without a scope.
13. **"Not a member" and "no such feature" are one answer**: the same status, body and page.
14. **Feature creation** records a pending creation at kickoff confirmation; when the feature's
    directory appears with a pending creation, any records left under that name by an earlier,
    missing feature are cleared (Decision 10) and the pending creator becomes its only owner; a
    directory that appears with no pending creation and no membership goes to the default owner,
    else nobody (the feature stays invisible). The kickoff writes the vision after
    confirmation, so membership cannot be granted to a directory that does not exist yet.
15. **Possibly orphaned is computed per request** from the owners' `people.last_seen`, never
    stored, so it clears the moment an owner is seen. `last_seen` is updated at most once a minute
    per person.
16. **Operator log** is one JSON object per line on stdout (`ts`, `event`, fixed fields), and in
    hosted mode every existing `lifecycle::line` goes through it as a `note`. Container log tools
    parse JSON lines, and the event enum has no field that can carry document or chat text.
17. **Stop sequence.** `Shutdown` runs ordered steps (`Announce`, `RefuseNew`, `WritePendingText`,
    `FinishTurns`); existing hooks are `FinishTurns`; hosted mode exits 25 s after the first
    SIGTERM at the latest; a second signal exits at once, as today.
18. **Hosted read-only means Claude is unavailable**, not that documents are locked: saves,
    membership and reading continue; Claude actions are refused with the banner section 09 gives.
19. **The web fetch policy and its hosts are `plan.web_fetch_mode` and `plan.web_fetch_hosts` in
    both modes**, per Decision 3. Solo's `web-fetch.json` in the runtime directory is no longer
    read or written, with no migration (project `CLAUDE.md`); a solo planner starts from the keys'
    defaults. In solo mode, Settings (`POST /api/web-fetch`) and chat's "Always allow" write the
    keys to the file that currently sets them, else `~/.loom/config.toml`. In hosted mode both are
    refused and Settings shows the keys read-only, "Set by your operator". Planning sessions still
    cannot write either configuration file (the sandbox's control-surface rules), so a session
    cannot widen its own fetch rights.
20. **The harness kit is built in the first stage** with its sign-in and open-planner journeys,
    so the membership and operation stages add their journeys in parallel. Membership's journeys
    need the kit merged first, so the kit is in the first stage and the journeys spread over the
    three stages.
    Journeys run in a CI job "Hosted journeys" and from each stage session's shell; they are not
    acceptance criteria, because a stage's confined criteria cannot drive Chrome (precedent:
    `scripts/plan-journeys.sh`).
21. **The parallel stages do not commit `web/dist`**; they build it locally for their journeys and
    restore it before committing, and integration-verify rebuilds and commits it once, since two
    stages committing rebuilt bundles would conflict on merge.

## Deferred points

None of this plan's sections carries a deferred-to-planning item. The vision's planning note
applies: the existing Share control and the authoring-holder code are not reused in hosted mode;
Share is removed in both modes (section 01), and the holder stays for solo mode only.

## Interfaces later plans consume

Agreed with the `live` and `rooms` plan writers; names are pinned in
`doc/plans/planner-collaboration/briefs/hosted-foundation/common.md`.

| Interface | Stage | Consumers |
| --- | --- | --- |
| `Person`, `PersonId`; `ApiRequest.person`, `ConnCtx.person`; `ctx.is_hosted()`, `ctx.hosted()` | hosted-core | plans 2, 3 |
| `HostedConfig` (`version_pause`, `inbox_read_period`, `claude_turns`, `web_fetch`) | hosted-core | plans 2, 3 |
| `records::Records` (`of`, `read`, `write`), `SchemaPart`/`FeatureTable`, `all_parts()`, `on_feature_deleted`, `people` table | hosted-core | plans 2, 3 |
| `RouteAccess`, `Action`, `FeatureRole`, `permits`, `Target` | hosted-core | plans 2, 3 declare their routes |
| `ctx.access()` (`require`, `role_of`, `visible`), `frames::scope_of` | membership-and-roles | plans 2, 3 check commands and add a scope per new frame |
| `hosted::push::to_person` (hosted-core), `to_members` (membership-and-roles) | both | plan 3 (chats, prompts, inbox) |
| `memberships`, `pending_invites`, `membership_log` tables; `membership::on_change` with `MembershipChange` | membership-and-roles | plan 3 (inbox items, withdrawn reviews); plan 2 (editor turns read-only) |
| `tests/support.rs` `serve_hosted`, `get_as`, `post_as`; harness `h.invite` | hosted-core; membership-and-roles | plans 2, 3 tests and journeys |
| `hosted::oplog::emit(&OpEvent)` | hosted-core | plan 3 adds per-turn lines |
| `ShutdownStep::WritePendingText`, `register_step` | hosted-operation | plan 2 connects its write path |
| `scripts/hosted-journeys.sh`, `web/scripts/hosted/harness.mjs` (`startHosted`) | hosted-core | plans 2, 3 add journeys, load and restart runs |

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
identity lease, Share's removal, and the harness kit with the sign-in, assertion and open-planner
journeys. It is the first stage because both later stages need its interfaces merged (Q1).

Workers (briefs under `doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/`):
config (sonnet), identity (opus: signature, header-trust and origin decisions), gate (opus: the
request path every refusal crosses), records (sonnet), access (sonnet), web (sonnet), harness
(sonnet). The foundation step (the orchestrator) runs `cargo add` for `rusqlite` and
`jsonwebtoken` and declares the new modules, so no two workers write `Cargo.toml` or a module root.

Risk walk: untrusted input (assertions, headers, nicknames) -> `assertion-rejects-foreign-audience`,
`assertion-rejects-hmac-algorithm`, `headers-ignored-from-untrusted-peer`,
`origin-must-match-public-origin`; configuration propagation -> `config-cli-project-scope`, `hosted-file-setting-beats-flag`,
`hosted-check-reports-every-problem`; filesystem -> the records store refuses a symlinked file
(unit test) and `records-schema-change-resets-only-its-part`; lifecycle -> `records-kept-until-cleared`,
`stale-lease-closes-connections`; reachability -> `hosted-never-uses-token-gate`,
`solo-only-route-refused-when-hosted`, `share-control-gone-in-solo`,
`signed-out-frame-replaces-shell`, plus the `reachable` check on `start_hosted`; solo unchanged ->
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
step checks hosted-core's landed names against the pinned interfaces and records drift in loom
memory.

Risk walk: untrusted input and reachability -> `non-member-reads-nothing` (every GET route as a
non-member, no sentinel text), `missing-and-forbidden-feature-look-alike`,
`role-table-enforced-on-routes`, `chat-commands-checked`; lifecycle and concurrency ->
`broadcast-skips-non-members`, `removal-pushed-to-removed-person`, `last-owner-cannot-leave`,
`invite-applies-at-first-sign-in`, `missing-feature-hidden-then-returns`,
`new-feature-under-old-name-inherits-nothing`; configuration propagation -> `orphan-period-setting-read`,
`unowned-feature-goes-to-default-owner`; web reachability -> `removed-member-taken-home`,
`viewer-sees-no-edit-controls`.

### 3. hosted-operation — stopping, health, what a hosted planner refuses and shows

Implements (stage:hosted-operation): section_09#what-a-hosted-planner-does, section_09#operating-the-process, section_09#stopping, section_09#restart-and-recovery

Adds the ordered stop steps with the `WritePendingText` hook point and the 25-second cap, `/healthz`
and `/readyz`, the hosted read-only banner and its operator log lines, the restarting banner,
hidden run, pressure, Abandon, commit and dashboard controls, operator-only settings shown
read-only, the web fetch policy moved into loom's configuration in both modes, chat's "Always
allow" refused in hosted mode, reconnect after restart verified, and the stop and
restart journeys. Parallel with membership-and-roles (disjoint files, Decision 21); after
hosted-core for its operator log, mode and harness (Q1).

Workers (briefs under `.../hosted-operation/`): stop-sequence (opus: ordered concurrent drains and
a forced exit), surfaces (sonnet).

Risk walk: lifecycle -> `stop-steps-run-in-order`, `hosted-stop-exits-by-deadline`,
`readyz-follows-load-and-stop`; configuration propagation -> `solo-fetch-policy-in-config`;
untrusted input -> `always-allow-refused-when-hosted`; reachability
-> `hosted-hides-run-controls`, `operator-settings-read-only-when-hosted`.

### 4. integration-verify

Full suite and gate once, the dist rebuild, a security-focused review of identity and access, the
three journeys' outcome from the session shell, and a spec-conformance walk of sections 01, 02 and
09's operating parts.

### 5. knowledge-distill

Curates the stages' memories; records the hosted architecture (identity gate, records store,
access, frames, stop steps) as a knowledge topic for plans 2 and 3; documents operating a hosted
planner in the README.

## Environment inventory

| Need | Stages | State |
| --- | --- | --- |
| `cargo add rusqlite`, `cargo add jsonwebtoken` (crates.io) | hosted-core | allowed: `crates.io`, `index.crates.io`, `static.crates.io` |
| `bunx markdownlint-cli2` in the pre-commit hook | every stage | allowed: `registry.npmjs.org` |
| `web/node_modules` for vitest, typecheck and lint | every stage | provisioned (`loom.provision`) |
| C compiler for the bundled SQLite (`libsqlite3-sys`) | hosted-core onward | host tool, present wherever `cargo build` already compiles `aws-lc-sys` |
| `cargo audit` advisory database | hosted-core, integration-verify | run from the session shell after `cargo add` (completion has no network); CI's audit job runs it too |
| `cargo deny` (licenses, bans, sources) | hosted-core, integration-verify | `cargo deny --manifest-path loom/Cargo.toml --offline` (finds `loom/deny.toml`; checked clean at plan time) |
| Chrome for the journeys | session shell, CI | `/usr/bin/google-chrome` or `CHROME_PATH`; not an acceptance criterion |
| tmux for `claude: "fake"` journeys | session shell, CI | journeys default to `claude: "none"` |
| Network for a JWKS URL | none | tests use `file:` key sources only |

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
        - loom::plan_server::hosted::config::HostedConfig with #[cfg(test)] HostedConfig::for_tests(repository: PathBuf) (headers mode, oauth2-proxy names: id X-Forwarded-User, email X-Forwarded-Email, name X-Forwarded-Preferred-Username, groups X-Forwarded-Groups; trusted proxy 127.0.0.1/32; listen 127.0.0.1:0).
        - loom::plan_server::hosted::check::check(args: &PlanServeArgs, cwd: &Path) -> Result<HostedConfig, Vec<String>>: every problem in one call, one line each naming the flag or key (e.g. "plan.key_source: cannot read file:/x/jwks.json"). The project file .loom/work/config.toml [plan] beats ~/.loom/config.toml (LOOM_HOME) beats the flag.
        - loom config: the non-interactive path takes --project to read or write the project's .loom/work/config.toml instead of ~/.loom/config.toml; reads without --project (-k, --list, --print) resolve both files and name the file each value comes from, e.g. `loom config -k K` ("plan.claude_turns = 6  (project: .loom/work/config.toml)"). loom::user_config::{ConfigScope::{User, Project}, set_in(scope, key, value), source_of(key) -> Option<ConfigScope>} back both, and the solo web fetch writes (hosted-operation) call them.
        - loom::plan_server::hosted::identity::{IdentityGate, Identified, IdentityDenied, KeyCache, Person, PersonId}: IdentityGate::new(&HostedConfig, KeyCache); admit(&RequestHead, peer: SocketAddr, websocket: bool) -> Result<Identified, IdentityDenied>; IdentityDenied::NotSignedIn { reason } | ForbiddenOrigin | ForbiddenHost. Assertions: ES256/RS256/EdDSA only, exp required, aud must contain the public origin's host. Headers from a peer outside a non-empty trusted list are ignored.
        - loom::plan_server::launch::start_hosted(config: Arc<HostedConfig>, runtime: RuntimePaths) -> Result<RunningServer>; requests without identity answer 401 {"error":"not_signed_in",...}; a solo access cookie or ?token= never admits a hosted request; RouteAccess::SoloOnly routes answer 403 {"error":"hosted",...} in hosted mode; IdentityLeases older than 5 minutes close the person's WebSockets after a {"type":"signed_out"} frame.
        - loom::plan_server::records::{Records, SchemaPart, FeatureTable, schema::all_parts, on_feature_deleted, deletion::clear_feature, people::{upsert_person, suggest, last_seen, on_new_person, new_person_seen}}; Records::open(dir, parts) resets only the parts whose stored hash differs or that are no longer listed (dropping the tables each created), creates new parts, keeps every other part's rows, and before any drop writes a copy of the whole database to records.sqlite.<UTC timestamp>.old; Records::reset_parts() and Records::backup() name them for the start line; nothing deletes a feature's rows when its directory leaves the checkout; clear_feature(ctx, name) deletes every FeatureTable row for name in one transaction, runs the on_feature_deleted hooks and logs.
        - loom::plan_server::hosted::access::{FeatureRole, Action, permits, Target, TargetFrom, RouteAccess}; RouteSpec.access.
        - web: ServerInfo.hosted (open, sign_out_url, may_create, needs_nickname), You.person; no Share control in either mode; a signed_out frame or a 401 not_signed_in replaces the shell with "You are not signed in."
        CONTRACT FILES: loom/src/commands/config/contract_tests.rs, loom/src/plan_server/hosted/config_contract_tests.rs, loom/src/plan_server/hosted/identity/contract_tests.rs, loom/src/plan_server/tests/hosted_gate_contracts.rs, loom/src/plan_server/records/contract_tests.rs, loom/src/plan_server/hosted/access/contract_tests.rs (loom derives the in-crate scaffold), web/src/plan/hosted/hosted-core.contracts.test.tsx. Tests that set environment variables are #[serial_test::serial] and restore them; nothing writes the real ~/.loom (LOOM_HOME in a TempDir).
        FOUNDATION (you, before any worker): from loom/: cargo add rusqlite --features bundled; cargo add jsonwebtoken --features aws_lc_rs (if the crate names its aws-lc backend differently, read cargo info jsonwebtoken and take that feature; never the HMAC-only or OpenSSL backends). Then add `pub mod hosted; pub mod records;` to loom/src/plan_server/mod.rs and write loom/src/plan_server/hosted/mod.rs with `pub mod access; pub mod check; pub mod config; pub mod identity; pub mod oplog; pub mod push;`. cargo build then fails only on the missing module files the workers create.
        WAVE: one wave, all seven workers in ONE message, each with a short fixed prompt plus "Your brief: <path>. Read it in full before anything else." Interfaces are pinned in common.md, so no worker waits for another. identity and gate are loom-senior-software-engineer (opus, effort medium); the rest loom-software-engineer (sonnet).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | config | Flags, plan.* keys, loom config --project and effective reads, up-front check, hosted run branch, lock, operator log | sonnet | loom/src/cli/types_ops.rs; loom/src/cli/types_config.rs; loom/src/commands/config/mod.rs; loom/src/commands/config/tests.rs; loom/src/commands/config/contract_tests.rs; loom/src/user_config/keys.rs; loom/src/user_config/plan.rs; loom/src/user_config/plan_hosted.rs; loom/src/user_config/workspace.rs; loom/src/user_config/mod.rs; loom/src/plan_server/hosted/config.rs; loom/src/plan_server/hosted/config_tests.rs; loom/src/plan_server/hosted/check.rs; loom/src/plan_server/hosted/check_tests.rs; loom/src/plan_server/hosted/oplog.rs; loom/src/plan_server/mod.rs; loom/src/plan_server/lock.rs; loom/src/plan_server/startup.rs; loom/src/plan_server/root.rs; loom/src/plan_server/lifecycle.rs; loom/src/planning/runtime.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/config.md |
        | identity | Assertion, headers, forwarded origin, open-planner cookie, key cache, leases | opus | loom/src/plan_server/hosted/identity/mod.rs; loom/src/plan_server/hosted/identity/person.rs; loom/src/plan_server/hosted/identity/assertion.rs; loom/src/plan_server/hosted/identity/keys.rs; loom/src/plan_server/hosted/identity/headers.rs; loom/src/plan_server/hosted/identity/forwarded.rs; loom/src/plan_server/hosted/identity/open.rs; loom/src/plan_server/hosted/identity/lease.rs; loom/src/plan_server/hosted/identity/tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/identity.md |
        | gate | Launch, peer address, head size, gate and router branch, person on requests and connections, leases on the tick, push | opus | loom/src/web_server/serve.rs; loom/src/web_server/http.rs; loom/src/web_server/head.rs; loom/src/web_server/access.rs; loom/src/web_server/unserved.rs; loom/src/plan_server/launch.rs; loom/src/plan_server/context.rs; loom/src/plan_server/gate.rs; loom/src/plan_server/router.rs; loom/src/plan_server/request.rs; loom/src/plan_server/ids.rs; loom/src/plan_server/ws/conn.rs; loom/src/plan_server/ws/hub.rs; loom/src/plan_server/watch.rs; loom/src/plan_server/hosted/push.rs; loom/src/plan_server/tests/hosted_gate.rs; loom/src/plan_server/tests/mod.rs; loom/src/plan_server/tests/support.rs; loom/src/commands/status/web/mod.rs; loom/src/commands/status/web/config_api/request_lifecycle_tests.rs; loom/tests/web_server_contracts.rs; loom/src/plan_server/presence_tests.rs; loom/src/plan_server/ws/tests.rs; loom/src/plan_server/files/tests/startup.rs; loom/src/plan_server/commands/tests.rs; loom/src/plan_server/guidance/tests.rs; loom/src/plan_server/run/start/tests_refusal.rs; loom/src/plan_server/run/commit/tests_route.rs; loom/src/plan_server/run/dashboard/tests.rs; loom/src/plan_server/run/state/tests.rs; loom/src/plan_server/run/abandon/tests/route.rs; loom/src/plan_server/pressure/tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/gate.md |
        | records | SQLite store, schema parts and hash, people, clearing a feature's records | sonnet | loom/src/plan_server/records/mod.rs; loom/src/plan_server/records/schema.rs; loom/src/plan_server/records/people.rs; loom/src/plan_server/records/deletion.rs; loom/src/plan_server/records/tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/records.md |
        | access | Roles, actions, permission table, targets, every route's access | sonnet | loom/src/plan_server/hosted/access/mod.rs; loom/src/plan_server/hosted/access/table.rs; loom/src/plan_server/hosted/access/target.rs; loom/src/plan_server/hosted/access/table_tests.rs; loom/src/plan_server/routes.rs; loom/src/plan_server/files/mod.rs; loom/src/plan_server/search/mod.rs; loom/src/plan_server/features.rs; loom/src/plan_server/concept/routes.rs; loom/src/plan_server/guidance/brief_route.rs; loom/src/plan_server/commands/mod.rs; loom/src/plan_server/review/routes.rs; loom/src/plan_server/summaries/routes.rs; loom/src/plan_server/pressure/routes.rs; loom/src/plan_server/run/routes.rs; loom/src/plan_server/run/abandon/route.rs; loom/src/plan_server/uploads/mod.rs; loom/src/plan_server/chat/drafts.rs; loom/src/plan_server/trace/mod.rs; loom/src/plan_server/trace/view_route.rs; loom/src/plan_server/web_fetch/routes.rs; loom/src/plan_server/gate_tests.rs; loom/src/plan_server/tests/shutdown_pending.rs; loom/src/plan_server/commands/contract_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/access.md |
        | web | Wire fields, /api/me, /api/nickname, Share removed, hosted header and person menu, open banner, nickname dialog, signed-out screen | sonnet | loom/src/plan_server/wire/server.rs; loom/src/plan_server/wire/message.rs; loom/src/plan_server/wire/tests_schema.rs; loom/src/plan_server/server_info/mod.rs; loom/src/plan_server/server_info/tests.rs; web/src/plan/api/schema.ts; web/src/plan/api/fixtures/**; web/src/plan/api/socket.ts; web/src/plan/header/share.tsx; web/src/plan/header/share.test.tsx; web/src/plan/header/share.contracts.test.tsx; web/src/plan/header/header.tsx; web/src/plan/header/overflow.tsx; web/src/plan/header/header-buttons.tsx; web/src/plan/header/name-prompt.tsx; web/src/plan/header/banners.tsx; web/src/plan/header/shell-contracts-kit.tsx; web/src/plan/header/shell.contracts.test.tsx; web/src/plan/header/header.test.tsx; web/src/plan/header/person-menu.tsx; web/src/plan/hosted/**; web/src/plan/shell.tsx; web/dist/** | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/web.md |
        | harness | Hosted journeys script, harness kit, identity proxy, three journeys, CI job | sonnet | scripts/hosted-journeys.sh; web/scripts/hosted/harness.mjs; web/scripts/hosted/identity-proxy.mjs; web/scripts/hosted/run-journeys.mjs; web/scripts/hosted/journey-sign-in.mjs; web/scripts/hosted/journey-open-planner.mjs; web/scripts/hosted/journey-assertion.mjs; web/scripts/hosted/fixtures/**; .github/workflows/ci.yml | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-core/harness.md |

        A struct literal or pinned count the compiler names in a file no row owns goes to the row whose change caused it; record the file in loom memory.
        INTEGRITY: expected events, filed together in ONE loom stage dispute-integrity hosted-core after the final review: TI-edit / TI-decl on web/src/plan/header/share.contracts.test.tsx, share.test.tsx and the Share expectations in shell.contracts.test.tsx and header.test.tsx (section 01 removes the Share control); loom/src/plan_server/server_info/tests.rs share-link tests (GET /api/share is removed). Each reason names section 01 "Two modes".
        AFTER THE WAVE: cargo fmt --all (in loom/); cd web && bun run build (commit web/dist); one loom check hosted-core; then the review rounds: one reviewer briefed with the loom-security-audit skill on identity and gate (header trust, origin, JWT algorithm and audience, the not-signed-in path never falling back to the token gate, leases), one on records and access (SQL built only from constants and bound parameters, schema hash, clear_feature and its hooks), one on web. From the session shell after the foundation's cargo add: cd loom && cargo audit (two new crates; completion runs without network, so this is not an acceptance line); a finding is fixed or blocks the stage. FUNCTIONAL from the session shell after cargo build and bun run build: scripts/hosted-journeys.sh loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys" and report each PASS/FAIL line in loom memory (Chrome or tmux missing in the session is recorded, not disputed).
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too), including where the planning-session sandbox derives its runtime-directory read denial; NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/Cargo.toml"
        - "loom/Cargo.lock"
        - "loom/src/cli/types_ops.rs"
        - "loom/src/cli/types_config.rs"
        - "loom/src/commands/config/mod.rs"
        - "loom/src/commands/config/tests.rs"
        - "loom/src/commands/config/contract_tests.rs"
        - "loom/src/user_config/**"
        - "loom/src/planning/runtime.rs"
        - "loom/src/web_server/**"
        - "loom/src/commands/status/web/mod.rs"
        - "loom/src/commands/status/web/config_api/request_lifecycle_tests.rs"
        - "loom/tests/web_server_contracts.rs"
        - "loom/src/plan_server/**"
        - "web/src/plan/**"
        - "web/scripts/hosted/**"
        - "web/dist/**"
        - "scripts/hosted-journeys.sh"
        - ".github/workflows/ci.yml"
      acceptance:
        - "cargo build --manifest-path loom/Cargo.toml"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::hosted::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::records::"
        - "cargo test --manifest-path loom/Cargo.toml --lib commands::config::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::tests::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::routes::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::server_info::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::"
        - "cargo test --manifest-path loom/Cargo.toml --lib web_server::"
        - "cargo test --manifest-path loom/Cargo.toml --lib user_config::"
        - "cargo test --manifest-path loom/Cargo.toml --test web_server_contracts"
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
        - "cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources"
        - "./loom/target/debug/loom plan --help | rg -qF -- '--hosted'"
        - "bun --cwd \"$PWD/web\" run typecheck"
        - "bun --cwd \"$PWD/web\" run format:check"
        - "bun --cwd \"$PWD/web\" run lint"
        - "bun --cwd \"$PWD/web\" run test src/plan/hosted src/plan/header src/plan/api"
        - "bash -n scripts/hosted-journeys.sh"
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
      reachable:
        - symbol: start_hosted
          from: main
          description: "loom plan --hosted reaches the hosted launch"
      wiring:
        - source: "loom/src/plan_server/gate.rs"
          pattern: "RouteAccess::SoloOnly"
          literal: true
          description: "the gate refuses solo-only routes in hosted mode"
        - source: "loom/src/plan_server/router.rs"
          pattern: "IdentityGate"
          literal: true
          description: "the planning router admits hosted requests through the identity gate"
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
        - "loom/src/plan_server/hosted/identity/assertion.rs"
        - "loom/src/plan_server/records/mod.rs"
        - "loom/src/plan_server/hosted/access/table.rs"
        - "web/scripts/hosted/harness.mjs"
      harness: ["web/src/plan/hosted/hosted-core-contracts-kit.tsx"]
      contracts:
        - id: config-cli-project-scope
          file: loom/src/commands/config/contract_tests.rs
          scenario: "LOOM_HOME in a TempDir and a TempDir project with .loom/work/; set plan.claude_turns = 6 with --project, then read plan.claude_turns without --project"
          rejects: "a command line that writes ~/.loom/config.toml for --project or prints only the user file's value, instead of the project file holding claude_turns = 6, the user file untouched, and the read naming 6 and the project file"
        - id: hosted-file-setting-beats-flag
          file: loom/src/plan_server/hosted/config_contract_tests.rs
          scenario: "LOOM_HOME in a TempDir holding config.toml with [plan] trusted_proxies = \"10.0.0.0/8\"; check() with --hosted --trusted-proxy 192.168.1.1 on a TempDir git repository"
          rejects: "a resolver that lets the flag win or ignores the file, instead of trusted_proxies holding only 10.0.0.0/8"
        - id: hosted-check-reports-every-problem
          file: loom/src/plan_server/hosted/config_contract_tests.rs
          scenario: "config.toml with an unknown key plan.colour, plan.provider = \"authelia\" and no sign-out URL, plan.public_url = \"ftp://x\"; check() in a directory that is not a git repository"
          rejects: "a check that stops at the first problem, instead of one error line each naming plan.colour, plan.sign_out_url, plan.public_url and the repository"
        - id: assertion-rejects-foreign-audience
          file: loom/src/plan_server/hosted/identity/contract_tests.rs
          scenario: "pomerium assertion mode with a JWKS file key; an ES256 token signed by that key, unexpired, aud \"other.example.com\", on a request whose pinned public URL host is planner.example.com"
          rejects: "a verifier that checks only the signature and expiry, instead of NotSignedIn for the wrong audience"
        - id: assertion-rejects-hmac-algorithm
          file: loom/src/plan_server/hosted/identity/contract_tests.rs
          scenario: "a token with header alg HS256 signed with the JWKS public key's bytes as the HMAC secret, correct aud and exp"
          rejects: "a verifier that takes the algorithm from the token header, instead of NotSignedIn"
        - id: headers-ignored-from-untrusted-peer
          file: loom/src/plan_server/hosted/identity/contract_tests.rs
          scenario: "headers mode with trusted proxies 10.0.0.1/32; a request carrying X-Forwarded-User: ada from peer 192.168.5.5, then the same request from 10.0.0.1"
          rejects: "a gate that reads identity headers from any peer, instead of NotSignedIn for 192.168.5.5 and ada for 10.0.0.1"
        - id: origin-must-match-public-origin
          file: loom/src/plan_server/hosted/identity/contract_tests.rs
          scenario: "public URL https://planner.example.com pinned; a WebSocket upgrade with valid identity headers and Origin https://evil.example.com, then with Origin https://planner.example.com"
          rejects: "a gate that skips the Origin check for identified requests, instead of ForbiddenOrigin then admission"
        - id: hosted-never-uses-token-gate
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "start_hosted with HostedConfig::for_tests; GET /api/server with no identity headers but a loom_plan_<port> cookie and ?token=x, from loopback"
          rejects: "a hosted router that falls back to the solo access cookie or token bootstrap, instead of 401 not_signed_in"
        - id: solo-gate-unchanged
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "plan_server::start in solo mode; GET /api/server with X-Forwarded-User: ada and no access cookie, then after GET /?token=<token>"
          rejects: "a solo gate that admits on identity headers, instead of 401 then 200 after the token bootstrap"
        - id: solo-only-route-refused-when-hosted
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "start_hosted; POST /api/run/start with valid identity headers from 127.0.0.1 and a matching Origin"
          rejects: "a hosted gate that admits a run start, instead of 403 with error hosted"
        - id: stale-lease-closes-connections
          file: loom/src/plan_server/tests/hosted_gate_contracts.rs
          scenario: "IdentityLeases with a lease touched at t0 for ada and an open hosted WebSocket for ada; the tick at t0 + 5 min + 1 s"
          rejects: "a lease that never expires or closes without telling the tab, instead of a signed_out frame followed by the connection closing"
        - id: records-schema-change-resets-only-its-part
          file: loom/src/plan_server/records/contract_tests.rs
          scenario: "Records::open on a TempDir with parts [A, B]; insert a row in each; reopen with [A, B'] where B' changes B's SQL; then reopen with [A, B', C]"
          rejects: "a whole-database reset or a reuse of B's old table, instead of A's row kept, B' empty, a records.sqlite.*.old copy holding both original rows after the first reopen, and the second reopen adding C with A's row still there and no new copy"
        - id: records-kept-until-cleared
          file: loom/src/plan_server/records/contract_tests.rs
          scenario: "a TempDir git repository with doc/product/alpha committed, records for alpha in two parts and one on_feature_deleted hook; remove and commit the directory's removal, run a watcher batch and reopen Records; then clear_feature(alpha)"
          rejects: "rows deleted when the directory leaves the working tree or HEAD, instead of every alpha row kept through the removal and the reopen, and gone from both parts with the hook run once after clear_feature"
        - id: permission-table-matches-section-02
          file: loom/src/plan_server/hosted/access/contract_tests.rs
          scenario: "permits() for every Action and FeatureRole, own false and true, compared with section 02's table (Viewer cannot EditDocuments, Commenter ResolveThread only own, Editor TakeOwnership yes, Owner TakeOwnership no, only Owner MarkSettled, CommitChanges, ManageMembers, RequestReview)"
          rejects: "a table that treats roles as a plain order for every row, instead of TakeOwnership refused to Owner and own-only rows refused when own is false"
        - id: share-control-gone-in-solo
          file: web/src/plan/hosted/hosted-core.contracts.test.tsx
          scenario: "renders the plan header with a solo ServerInfo (hosted null) at desktop and narrow widths"
          rejects: "keeping the Share button in either layout, instead of no control named Share"
        - id: signed-out-frame-replaces-shell
          file: web/src/plan/hosted/hosted-core.contracts.test.tsx
          scenario: "mounts the shell with a hosted ServerInfo on a feature route, then delivers a signed_out socket frame"
          rejects: "a banner over the still-mounted page, instead of the page text gone and \"You are not signed in.\" shown"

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
        FIRST STEP (you): check hosted-core's landed names against common.md "Pinned interfaces" with loom map --find-all (Person, RouteAccess, Records, push::to_person, upsert_person, on_new_person, IdentityLeases) and record any drift as loom memory note "interface-drift: ..."; correct the briefs' names in the worker prompts.
        PUBLIC SURFACE (the contract session writes the contracts from this text, common.md and the membership brief's route table):
        - PlanContext::access() -> AccessCheck: require(&Person, &Target, Action, own) -> Result<(), AccessDenied>; role_of; visible(&Person) -> Visible. AccessDenied::NotMember answers 404 {"error":"not_found","message":"No feature here, or you are not a member. Ask an owner to invite you."}, byte-identical to an unknown feature.
        - Membership routes (RouteAccess::Handler): GET /api/members?feature=, GET /api/people?q=, POST /api/members/invite {feature, who, role}, /role {feature, person, role}, /remove {feature, person}, /leave {feature} (409 last_owner for the last owner), /take-ownership {feature}.
        - Tables memberships, pending_invites, membership_log, pending_creations in hosted::membership::store::SCHEMA. plan.default_owner owns an unowned feature directory; plan.orphan_days sets the orphan period.
        - PlanMessage::MembershipChanged { feature, role } pushed to the subject person's tabs and the feature's members at once.
        - hosted::access::frames::scope_of: in hosted mode a broadcast reaches only connections whose person may see its feature or path.
        - web: Members header control, role-gated controls, a membership_changed frame with role null navigates Home with "You are no longer a member of <feature>."
        CONTRACT FILES: loom/src/plan_server/tests/hosted_access_contracts.rs, loom/src/plan_server/hosted/membership/contract_tests.rs, web/src/plan/members/members.contracts.test.tsx. Contract tests start the server with start_hosted(HostedConfig::for_tests(..)) on a TempDir repository holding features alpha and beta whose visions carry a sentinel sentence, and act as people through X-Forwarded-User headers from 127.0.0.1.
        WAVE: one wave, all five workers in ONE message, each with "Your brief: <path>. Read it in full before anything else." enforce is loom-senior-software-engineer (opus, effort medium); the rest loom-software-engineer (sonnet).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | enforce | AccessCheck, gate arms, WebSocket command checks, frame scopes and filtered broadcast, Hello filtering, push to members | opus | loom/src/plan_server/hosted/access/enforce.rs; loom/src/plan_server/hosted/access/frames.rs; loom/src/plan_server/hosted/access/mod.rs; loom/src/plan_server/hosted/access/enforce_tests.rs; loom/src/plan_server/context.rs; loom/src/plan_server/gate.rs; loom/src/plan_server/ws/hub.rs; loom/src/plan_server/ws/dispatch.rs; loom/src/plan_server/chat/dispatch.rs; loom/src/plan_server/review/commands.rs; loom/src/plan_server/hosted/push.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/enforce.md |
        | read-paths | Handler checks and list filtering on every read path | sonnet | loom/src/plan_server/features.rs; loom/src/plan_server/files/tree.rs; loom/src/plan_server/files/mod.rs; loom/src/plan_server/files/diff.rs; loom/src/plan_server/search/mod.rs; loom/src/plan_server/concept/routes.rs; loom/src/plan_server/concept/links.rs; loom/src/plan_server/concept/body.rs; loom/src/plan_server/review/routes.rs; loom/src/plan_server/review/turn_routes.rs; loom/src/plan_server/review/compare.rs; loom/src/plan_server/trace/mod.rs; loom/src/plan_server/trace/status_route.rs; loom/src/plan_server/summaries/routes.rs; loom/src/plan_server/guidance/brief_route.rs; loom/src/plan_server/commands/mod.rs; loom/src/plan_server/uploads/mod.rs; loom/src/plan_server/chat/drafts.rs; loom/src/plan_server/tests/hosted_reads.rs; loom/src/plan_server/tests/mod.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/read-paths.md |
        | membership | Tables, membership routes, creation, orphans, membership wire | sonnet | loom/src/plan_server/hosted/membership/mod.rs; loom/src/plan_server/hosted/membership/store.rs; loom/src/plan_server/hosted/membership/routes.rs; loom/src/plan_server/hosted/membership/creation.rs; loom/src/plan_server/hosted/membership/orphan.rs; loom/src/plan_server/hosted/membership/tests.rs; loom/src/plan_server/hosted/mod.rs; loom/src/plan_server/records/schema.rs; loom/src/plan_server/routes.rs; loom/src/plan_server/chat/kickoff_cmd.rs; loom/src/plan_server/wire/membership.rs; loom/src/plan_server/wire/mod.rs; loom/src/plan_server/wire/message.rs; loom/src/plan_server/wire/server.rs; loom/src/plan_server/wire/tests_schema.rs; web/src/plan/api/schema.ts; web/src/plan/api/fixtures/** | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/membership.md |
        | members-ui | Members control, role-gated controls, Home roles and orphan shelf, not-a-member page | sonnet | web/src/plan/members/**; web/src/plan/header/header.tsx; web/src/plan/header/overflow.tsx; web/src/plan/home/**; web/src/plan/not-member.tsx; web/src/plan/router.tsx; web/src/plan/trace/**; web/src/plan/files/doc-heading-view.tsx; web/src/plan/offers/offer-button.tsx; web/src/plan/chat/start-chat.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/members-ui.md |
        | journeys | Membership, role and non-member journeys, the harness invite helper | sonnet | web/scripts/hosted/harness.mjs; web/scripts/hosted/journey-membership.mjs; web/scripts/hosted/journey-roles.mjs; web/scripts/hosted/journey-non-member.mjs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/membership-and-roles/journeys.md |

        A struct literal or exhaustive match the compiler names in a file no row owns goes to the row whose change caused it; record the file in loom memory.
        WEB DIST: do not commit web/dist (hosted-operation runs in parallel; integration-verify rebuilds it). Build it locally for the journeys, then restore it: git restore --source=HEAD --worktree web/dist and remove untracked files under web/dist before committing.
        AFTER THE WAVE: cargo fmt --all (in loom/); one loom check membership-and-roles; review rounds: one reviewer with the loom-security-audit skill on enforce and read-paths (a route, command or frame that can carry feature text to a non-member; differences between "missing" and "not a member" in status, body, headers or timing-independent counts), one on membership and members-ui (last-owner rule, owner protection, invitation matching by email case-insensitively). FUNCTIONAL from the session shell after cargo build and a local bun run build: scripts/hosted-journeys.sh --only membership, --only roles, --only non-member; record each outcome in loom memory.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/src/plan_server/hosted/access/**"
        - "loom/src/plan_server/hosted/membership/**"
        - "loom/src/plan_server/hosted/mod.rs"
        - "loom/src/plan_server/hosted/push.rs"
        - "loom/src/plan_server/context.rs"
        - "loom/src/plan_server/gate.rs"
        - "loom/src/plan_server/ws/hub.rs"
        - "loom/src/plan_server/ws/dispatch.rs"
        - "loom/src/plan_server/chat/dispatch.rs"
        - "loom/src/plan_server/chat/kickoff_cmd.rs"
        - "loom/src/plan_server/chat/drafts.rs"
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
        - "web/src/plan/api/**"
        - "web/src/plan/members/**"
        - "web/src/plan/home/**"
        - "web/src/plan/header/header.tsx"
        - "web/src/plan/header/overflow.tsx"
        - "web/src/plan/not-member.tsx"
        - "web/src/plan/router.tsx"
        - "web/src/plan/trace/**"
        - "web/src/plan/files/**"
        - "web/src/plan/chat/start-chat.tsx"
        - "web/src/plan/offers/offer-button.tsx"
        - "web/scripts/hosted/harness.mjs"
        - "web/scripts/hosted/journey-membership.mjs"
        - "web/scripts/hosted/journey-roles.mjs"
        - "web/scripts/hosted/journey-non-member.mjs"
      acceptance:
        - "cargo build --manifest-path loom/Cargo.toml"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::hosted::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::tests::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::files::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::search::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::concept::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::review::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::"
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
        - "bun --cwd \"$PWD/web\" run typecheck"
        - "bun --cwd \"$PWD/web\" run format:check"
        - "bun --cwd \"$PWD/web\" run lint"
        - "bun --cwd \"$PWD/web\" run test src/plan/members src/plan/home src/plan/header src/plan/api"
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
          pattern: ".access().require("
          literal: true
          description: "the gate checks declared feature routes against the person's role"
        - source: "loom/src/plan_server/ws/hub.rs"
          pattern: "scope_of("
          literal: true
          description: "hosted broadcasts are filtered by frame scope"
        - source: "web/src/plan/header/header.tsx"
          pattern: "MembersButton"
          literal: true
          description: "the header mounts the Members control"
      artifacts:
        - "loom/src/plan_server/hosted/access/enforce.rs"
        - "loom/src/plan_server/hosted/access/frames.rs"
        - "loom/src/plan_server/hosted/membership/routes.rs"
        - "web/src/plan/members/members-dialog.tsx"
      contracts:
        - id: non-member-reads-nothing
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "ada owns alpha, carol belongs to nothing; carol calls every GET route of all_routes() with feature=alpha, path=product/alpha/index.md, the trace and concept keys of alpha, and q=<alpha sentinel>"
          rejects: "filtering only /api/features and /api/tree, instead of no response body containing the alpha sentinel or the name alpha in a list"
        - id: missing-and-forbidden-feature-look-alike
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "carol requests GET /api/trace/alpha (exists, not a member) and GET /api/trace/nosuch (does not exist)"
          rejects: "a 403 for the existing feature or a different body, instead of byte-identical 404 responses"
        - id: role-table-enforced-on-routes
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "bo is a viewer of alpha then an editor; POST /api/save?path=product/alpha/index.md with the current hash each time; then POST /api/settle on it as the editor"
          rejects: "a gate that checks membership but not role, instead of 403 forbidden_role for the viewer's save, the editor's save accepted, and 403 for the editor's settle"
        - id: chat-commands-checked
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "bo is a viewer of alpha; over a hosted WebSocket bo sends a chat start command for alpha"
          rejects: "WebSocket commands that bypass the role check, instead of a refused frame and no session started"
        - id: broadcast-skips-non-members
          file: loom/src/plan_server/tests/hosted_access_contracts.rs
          scenario: "ada (owner of alpha) and carol (no membership) hold hosted WebSockets; a file under doc/product/alpha changes on disk"
          rejects: "an unfiltered broadcast, instead of ada receiving doc_changed for the path and carol receiving no frame naming alpha"
        - id: last-owner-cannot-leave
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "ada is the only owner of alpha; POST /api/members/leave {feature: alpha} as ada; then ada makes bo an owner and leaves"
          rejects: "a leave that empties the owners, instead of 409 last_owner first and success after bo is an owner"
        - id: invite-applies-at-first-sign-in
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "ada invites Bo@Example.com to alpha as editor before any request from bo; bo's first request carries X-Forwarded-User: bo and X-Forwarded-Email: bo@example.com"
          rejects: "matching invitations by id only or case-sensitively, instead of bo seeing alpha with role editor"
        - id: removal-pushed-to-removed-person
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "bo (editor of alpha) holds a hosted WebSocket; ada removes bo"
          rejects: "a removal that only changes the table, instead of bo's socket receiving membership_changed {feature: alpha, role: null} within 5 s and bo's next GET /api/doc on alpha answering 404"
        - id: missing-feature-hidden-then-returns
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "bo is an editor of alpha; alpha's directories are removed and a watcher batch runs; bo calls GET /api/features and GET /api/doc on alpha; the directories are restored and a batch runs; bo calls both again"
          rejects: "a feature that stays listed while missing, or loses its members when it leaves the checkout, instead of alpha absent and 404 not_found while missing and bo an editor of alpha again after the restore"
        - id: new-feature-under-old-name-inherits-nothing
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "bo is an editor of alpha and alpha has a membership log; alpha's directories are removed; cy confirms a kickoff named alpha and its vision is written"
          rejects: "a new feature that keeps bo or the old log, instead of cy as alpha's only member and owner, bo answered 404 on alpha, and the old rows gone through clear_feature"
        - id: unowned-feature-goes-to-default-owner
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "plan.default_owner = ada; the repository already holds feature beta with no membership when the hosted planner starts; then a run with no default owner on a fresh records store"
          rejects: "showing an unowned feature to everyone, instead of ada as beta's only owner in the first run and beta invisible to every person in the second"
        - id: orphan-period-setting-read
          file: loom/src/plan_server/hosted/membership/contract_tests.rs
          scenario: "plan.orphan_days = 7; alpha's only owner last seen 10 days ago (people.last_seen set directly); an editor of alpha calls POST /api/members/take-ownership"
          rejects: "a check hard-wired to 90 days, instead of the take-ownership succeeding and the editor becoming an owner"
        - id: removed-member-taken-home
          file: web/src/plan/members/members.contracts.test.tsx
          scenario: "mounts the shell on /f/alpha with a hosted ServerInfo, then delivers membership_changed {feature: alpha, role: null}"
          rejects: "leaving the page mounted, instead of the Home route and \"You are no longer a member of alpha.\""
        - id: viewer-sees-no-edit-controls
          file: web/src/plan/members/members.contracts.test.tsx
          scenario: "renders a document page of alpha whose /api/features answer gives role viewer"
          rejects: "hiding only the Members invite field, instead of no Edit and no settle control"

    - id: hosted-operation
      name: "Hosted operation"
      summary: "A hosted planner stops in order within 25 seconds on SIGTERM, answers health and readiness checks, shows the restarting and Claude-unavailable banners, hides execution controls, shows operator settings read-only, and comes back after a restart."
      stage_type: standard
      skills: ["loom-rust", "loom-react", "loom-typescript"]
      subagent_timeout_secs: 1200
      working_dir: "."
      dependencies: ["hosted-core"]
      description: |
        Build stage 3 of doc/plans/planner-collaboration/PLAN-hosted-foundation.md. Read its Decisions 16-21 and doc/plans/planner-collaboration/briefs/hosted-foundation/common.md first; the contract is doc/product/planner-collaboration/section_09.md and section_01.md "Planner settings".
        Use parallel subagents and skills to maximize performance.
        FIRST STEP (you): check hosted-core's landed names (OpEvent, oplog::emit, Mode, start_hosted, ServerInfo.hosted, Shutdown) against common.md and record drift as loom memory note "interface-drift: ...".
        PUBLIC SURFACE (the contract session writes the contracts from this text):
        - loom::plan_server::shutdown::{ShutdownStep::{Announce, RefuseNew, WritePendingText, FinishTurns}, Shutdown::register_step(step, ShutdownHook)}; Shutdown::register(hook) means FinishTurns; steps drain in order, hooks within a step concurrently.
        - loom::plan_server::operation::deadline::arm(after: Duration, finished: Arc<AtomicBool>, exit: Box<dyn FnOnce(i32) + Send>) -> JoinHandle<()>: calls exit(0) once `after` passes unless finished is set first.
        - Hosted only: GET /healthz 200 "ok" without identity; GET /readyz 200 "ready" after load, 503 before load and from the first stop signal.
        - Both modes read the web fetch policy from plan.web_fetch_mode and plan.web_fetch_hosts; web-fetch.json in the runtime directory is no longer read or written. In solo, POST /api/web-fetch and chat's AllowFetchHost write those keys through user_config::set_in to the file source_of names, else the user file.
        - Hosted chat AllowFetchHost refused with "Set by your operator."; POST /api/web-fetch refused (hosted-core's SoloOnly).
        - web: in hosted mode no run, pressure, Abandon, commit-under-doc or dashboard control renders, and Settings shows the fetch policy read-only under "Set by your operator".
        CONTRACT FILES: loom/src/plan_server/operation/contract_tests.rs, loom/src/plan_server/operation/server_contract_tests.rs, loom/src/plan_server/web_fetch/contract_tests.rs, web/src/plan/run/hosted.contracts.test.tsx.
        WAVE: one wave, both workers in ONE message, each with "Your brief: <path>. Read it in full before anything else." stop-sequence is loom-senior-software-engineer (opus, effort medium); surfaces is loom-software-engineer (sonnet).

        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | stop-sequence | Ordered stop steps, 25 s deadline, health and readiness, bridge refusal while stopping | opus | loom/src/plan_server/shutdown.rs; loom/src/plan_server/shutdown_tests.rs; loom/src/plan_server/mod.rs; loom/src/plan_server/operation/mod.rs; loom/src/plan_server/operation/health.rs; loom/src/plan_server/operation/deadline.rs; loom/src/plan_server/operation/tests.rs; loom/src/plan_server/router.rs; loom/src/plan_server/lifecycle.rs; loom/src/plan_session/bridge/** | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-operation/stop-sequence.md |
        | surfaces | Fetch policy in loom's configuration in both modes, Always allow refused when hosted, prerequisite log lines, banners, hidden execution controls, read-only settings, stop and restart journeys | sonnet | loom/src/plan_server/web_fetch/mod.rs; loom/src/plan_server/web_fetch/store.rs; loom/src/plan_server/web_fetch/tests.rs; loom/src/plan_server/web_fetch/contract_tests.rs; loom/src/plan_server/chat/fetch_cmd.rs; loom/src/plan_server/prereq.rs; loom/src/plan_server/prereq_tests.rs; web/src/plan/header/banners.tsx; web/src/plan/header/banners.test.tsx; web/src/plan/run/**; web/src/plan/chat/pressure/use-pressure.ts; web/src/plan/settings/settings-dialog.tsx; web/src/plan/settings/allowlist-panel.tsx; web/scripts/hosted/journey-restart.mjs; web/scripts/hosted/journey-stop.mjs | common.md | doc/plans/planner-collaboration/briefs/hosted-foundation/hosted-operation/surfaces.md |

        A struct literal or exhaustive match the compiler names in a file no row owns goes to the row whose change caused it; record the file in loom memory.
        WEB DIST: do not commit web/dist (membership-and-roles runs in parallel; integration-verify rebuilds it). Build it locally for the journeys, then restore it as that stage does.
        AFTER THE WAVE: cargo fmt --all (in loom/); one loom check hosted-operation; review rounds (one on the stop sequence: lost wake-ups, a hook that never returns, the forced exit racing the normal stop, solo's drain unchanged; one on surfaces). FUNCTIONAL from the session shell: scripts/hosted-journeys.sh --only stop and --only restart; record each outcome in loom memory.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately (subagents too); NEVER loom knowledge; NEVER Claude Code auto-memory.
      files:
        - "loom/src/plan_server/shutdown.rs"
        - "loom/src/plan_server/shutdown_tests.rs"
        - "loom/src/plan_server/mod.rs"
        - "loom/src/plan_server/operation/**"
        - "loom/src/plan_server/router.rs"
        - "loom/src/plan_server/lifecycle.rs"
        - "loom/src/plan_server/web_fetch/**"
        - "loom/src/plan_server/chat/fetch_cmd.rs"
        - "loom/src/plan_server/prereq.rs"
        - "loom/src/plan_server/prereq_tests.rs"
        - "loom/src/plan_session/bridge/**"
        - "web/src/plan/header/banners.tsx"
        - "web/src/plan/header/banners.test.tsx"
        - "web/src/plan/run/**"
        - "web/src/plan/chat/pressure/use-pressure.ts"
        - "web/src/plan/settings/**"
        - "web/scripts/hosted/journey-restart.mjs"
        - "web/scripts/hosted/journey-stop.mjs"
      acceptance:
        - "cargo build --manifest-path loom/Cargo.toml"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::operation::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::shutdown"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::web_fetch::"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_server::prereq"
        - "cargo test --manifest-path loom/Cargo.toml --lib plan_session::bridge::"
        - "cargo test --manifest-path loom/Cargo.toml --test maintainability"
        - "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
        - "bun --cwd \"$PWD/web\" run typecheck"
        - "bun --cwd \"$PWD/web\" run format:check"
        - "bun --cwd \"$PWD/web\" run lint"
        - "bun --cwd \"$PWD/web\" run test src/plan/run src/plan/settings src/plan/header"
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
        - source: "loom/src/plan_server/mod.rs"
          pattern: "deadline::arm("
          literal: true
          description: "the first hosted SIGTERM arms the 25-second exit"
        - source: "loom/src/plan_server/chat/fetch_cmd.rs"
          pattern: "is_hosted()"
          literal: true
          description: "Always allow is refused in hosted mode"
      artifacts:
        - "loom/src/plan_server/operation/deadline.rs"
        - "loom/src/plan_server/operation/health.rs"
      contracts:
        - id: solo-fetch-policy-in-config
          file: loom/src/plan_server/web_fetch/contract_tests.rs
          scenario: "solo planner with LOOM_HOME in a TempDir and no project config; POST /api/web-fetch with mode listed and hosts [example.com]; then GET /api/web-fetch"
          rejects: "a policy saved to web-fetch.json in the runtime directory, instead of ~/.loom/config.toml holding plan.web_fetch_mode = listed and plan.web_fetch_hosts = example.com, the GET answering the same, and no web-fetch.json written"
        - id: stop-steps-run-in-order
          file: loom/src/plan_server/operation/contract_tests.rs
          scenario: "a Shutdown with one hook in each of FinishTurns, WritePendingText and Announce registered in that order, each appending its step name to a shared Vec after a 50 ms sleep; begin() and join"
          rejects: "draining every hook concurrently as before, instead of the Vec reading Announce, WritePendingText, FinishTurns"
        - id: hosted-stop-exits-by-deadline
          file: loom/src/plan_server/operation/contract_tests.rs
          scenario: "deadline::arm(200 ms, finished false, exit sending its code on a channel); then a second arm with finished set to true at 50 ms"
          rejects: "a deadline that waits for the drains, instead of exit(0) received within 1 s for the first and no exit for the second"
        - id: readyz-follows-load-and-stop
          file: loom/src/plan_server/operation/server_contract_tests.rs
          scenario: "start_hosted with HostedConfig::for_tests; GET /readyz and /healthz with no identity headers; then begin_shutdown and GET /readyz again"
          rejects: "readiness behind the identity gate or unchanged by a stop, instead of 200 ready, 200 ok, then 503"
        - id: always-allow-refused-when-hosted
          file: loom/src/plan_server/operation/server_contract_tests.rs
          scenario: "start_hosted; an editor's WebSocket sends the chat AllowFetchHost command for example.com"
          rejects: "a hosted planner that writes the host into the planner-wide fetch store, instead of a refused frame and the stored policy unchanged"
        - id: hosted-hides-run-controls
          file: web/src/plan/run/hosted.contracts.test.tsx
          scenario: "renders the metaplan page's run panel and a written plan's pressure-test action with a hosted ServerInfo"
          rejects: "hiding only the run dialog button, instead of no run, pressure-test, Abandon, commit or dashboard control and no fetch of /api/run/state"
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
        WEB DIST: cd web && bun run build, then commit web/dist (the parallel stages did not).
        BUILD AND TEST (zero tolerance, nothing is pre-existing): run loom check integration-verify once beside the final review round; fix every failure through an engineer agent and re-check only failed criteria with --criterion <n>.
        CODE REVIEW: parallel loom-code-reviewer subagents: (1) security, with the loom-security-audit skill: identity (assertion algorithm and audience, header trust, forwarded origin, open-planner cookie), the not-signed-in path, access on every route, command and frame, read paths as a non-member, records file permissions and SQL parameters, the operator log never carrying document or chat text; (2) architecture: solo unchanged (diff every solo path), interfaces match common.md for plans 2 and 3, maintainability; (3) tests: each contract fails on its named wrong implementation. Every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each one implemented with loom memory resolve <id> --outcome implemented --reason <what changed>.
        FUNCTIONAL from the session shell after cargo build and bun run build: cd loom && cargo audit; scripts/hosted-journeys.sh loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys" (all journeys); a manual hosted start with an unreachable key source (exits non-zero naming plan.key_source); loom plan --hosted --help. Record outcomes and the commit SHA reviewed in loom memory; the CI job "Hosted journeys" must be green on that SHA before the plan branch merges (say so in memory if this session cannot run Chrome).
        SPEC CONFORMANCE: walk section_01, section_02 and the section_09 headings on the Implements line; fix the code for each gap or record a spec-conformance question.
        Record discoveries to loom memory for knowledge-distill, including stale knowledge: loom memory note "stale-knowledge: ...".
      acceptance:
        - "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
        - "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
        - "cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources"
        - "./scripts/flake-check.sh"
        - "bun --cwd \"$PWD/web\" run check"
        - "./loom/target/debug/loom plan --help | rg -qF -- '--public-url'"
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
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>"; plan-server.md "Gate order", "Shutdown" and "Presence and authoring", and planner-web-shell.md "Header and dock" (Share is gone) are expected to need it.
        Then a tier-2 topic architecture/planner-hosted-mode (identity gate and modes, records store and schema parts, missing features and clear_feature, RouteAccess and permits, AccessCheck and frame scopes, push, operator log, stop steps, harness), with a blurb and a 2-4 line summary in architecture.md; mistakes as ## headings with What happened, Why, Prevention, Fix; interface drift recorded by the later stages' first steps belongs in the topic as current truth.
        README.md: a "Hosted planner" section covering loom plan --hosted, the plan.* keys, providers and trusted proxies, the open planner warning, health checks, the operator log, SIGTERM, the runtime directory on a persistent volume, and that git push --mirror publishes refs/loom/ (metaplan "Versions in git"); CONTRIBUTING.md: how to run scripts/hosted-journeys.sh.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> right after the write; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->
