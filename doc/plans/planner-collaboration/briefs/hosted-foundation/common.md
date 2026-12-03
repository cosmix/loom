# Hosted foundation — shared context for every worker

Read this first, then your own brief. The plan is
`doc/plans/planner-collaboration/PLAN-hosted-foundation.md`; its `## Decisions` section is binding.
The product contract is `doc/product/planner-collaboration/section_01.md`, `section_02.md` and the
operating parts of `section_09.md`. Knowledge: `doc/loom/knowledge/architecture/plan-server.md`
(module map, gate order, WebSocket, shutdown, runtime directory) and
`doc/loom/knowledge/architecture/planner-web-shell.md` (header, banners, socket). Locate every seam
with `loom map --outline <file>` / `loom map --find-all <symbol>` before reading; line numbers in
the briefs are advisory.

## Rules that bind every worker

- `CONTRIBUTING.md`: production files at most 400 lines, functions at most 50
  (`cargo test --test maintainability`, no new rows in `loom/maintainability-baseline.txt`);
  `anyhow` errors with `.context(..)`; no `unwrap()` or `expect()` in production code.
- Tests: names `test_<action>_<condition>` for new tests, `TempDir` isolation, `#[serial]` for
  process-global state (environment, current directory, signal handlers), no writes to the real
  `~/.loom` or `~/.claude` (use `LOOM_HOME` pointed at a `TempDir`, as
  `loom/tests/e2e/daemon_config/mod.rs::isolate_user_config` does), no process that outlives a
  test, isolated git config (`GIT_CONFIG_GLOBAL=/dev/null`, `commit.gpgsign=false`) in tests that
  run git, and every test able to fail.
- Project `CLAUDE.md`: no backwards compatibility and no migration code. The records schema is
  kept part by part (one `SchemaPart` per module); a part whose schema changes is created afresh
  and every other part keeps its rows. A part never references another part's tables. Fixes must hold for every project
  loom drives, so nothing here may assume the repository is loom itself.
- Solo mode stays exactly as it is, apart from losing the Share control and keeping its web
  fetch policy in loom's configuration (`plan.web_fetch_mode`, `plan.web_fetch_hosts`) instead of
  `web-fetch.json` (plan Decision 19). Every operator-controlled setting is a `plan.*` key in
  loom's configuration, read and changed with `loom config`; none lives anywhere else. Every hosted branch is
  guarded by `ctx.is_hosted()` (or the `Mode` the launch was given); a solo test that passes before
  your change must pass after it unchanged.
- Hosted mode never falls back to solo's token gate, and never admits a request without a person.
- Dependencies are added only with `cargo add` / `bun add`, never by editing a manifest.
- Writing: plain words in comments, docs and messages; no AI attribution anywhere.
- Subagent rules: you code and report; you do not stage, commit or run the full suite. Run only
  your own module's tests (`cargo test --lib plan_server::hosted::`, a file filter for vitest).

## Module layout (created by the stage foundation before workers start)

```text
loom/src/plan_server/hosted/mod.rs        pub mod access; check; config; identity; oplog; push;
                                          (membership is added by stage membership-and-roles)
loom/src/plan_server/hosted/access/       roles, actions, permission table, route access types
loom/src/plan_server/hosted/config.rs     HostedConfig and its resolution from flags and file
loom/src/plan_server/hosted/check.rs      the up-front configuration check
loom/src/plan_server/hosted/identity/     Person, the assertion, header and open-planner modes
loom/src/plan_server/hosted/oplog.rs      the operator log
loom/src/plan_server/hosted/push.rs       server-to-tab push by person
loom/src/plan_server/records/             the SQLite records store
loom/src/plan_server/operation/           (stage hosted-operation) health, stop sequence
```

## Pinned interfaces

Every worker codes against these signatures exactly; the owner named in brackets writes them.

```rust
// hosted/identity/person.rs  [hosted-core identity worker]
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PersonId(pub String);           // provider subject; open planner: "nick:<32 hex>"
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Person {
    pub id: PersonId,
    pub display_name: String,              // name, else email, else id
    pub email: Option<String>,
    pub avatar: Option<String>,            // an http(s) URL from the provider, else None
    pub groups: Vec<String>,
}

// hosted/identity/mod.rs  [identity worker]
pub enum Identified { Person(Person), OpenVisitor { cookie: Option<String> } }
pub enum IdentityDenied { NotSignedIn { reason: &'static str }, ForbiddenOrigin, ForbiddenHost }
pub struct IdentityGate { /* built from HostedConfig + key cache */ }
impl IdentityGate {
    pub fn new(config: &HostedConfig, keys: KeyCache) -> IdentityGate;
    /// Host, Origin (POST and WebSocket), then identity, in that order.
    pub fn admit(&self, head: &RequestHead, peer: SocketAddr, websocket: bool)
        -> Result<Identified, IdentityDenied>;
    /// The scheme://host the browser used: pinned public URL, else forwarded scheme and host.
    pub fn public_origin(&self, head: &RequestHead, peer: SocketAddr) -> Option<String>;
    pub fn sign_out_url(&self, head: &RequestHead, peer: SocketAddr) -> Option<String>;
}
pub struct KeyCache;                         // JWKS from a URL or a file, refetched on unknown kid
impl KeyCache { pub fn load(source: &KeySource) -> anyhow::Result<KeyCache>; }

// hosted/config.rs  [config worker]
pub enum ProviderKind { Pomerium, Authelia, TraefikForwardAuth, Oauth2Proxy }
pub enum IdentityMode { Assertion, Headers }
pub enum KeySource { Url(String), File(PathBuf) }
pub struct ProviderConfig {
    pub kind: ProviderKind, pub mode: IdentityMode,
    pub assertion_header: String, pub key_source: Option<KeySource>,
    pub id_field: String, pub name_field: Option<String>, pub email_field: Option<String>,
    pub avatar_field: Option<String>, pub groups_field: Option<String>,
}
pub struct HostedConfig {
    pub listen: SocketAddr,                 // default 0.0.0.0:7272, walking forward when unset
    pub port_fixed: bool,
    pub public_url: Option<url::Url>,
    pub provider: Option<ProviderConfig>,   // None = open planner
    pub trusted_proxies: Vec<IpNet>,        // hosted/config.rs defines IpNet (address + prefix)
    pub sign_out_url: Option<String>,
    pub repository: PathBuf,
    pub runtime_dir: Option<PathBuf>,       // None = solo's <loom user dir>/plan/<project key>
    pub feature_creators: Option<String>,
    pub default_owner: Option<PersonId>,
    pub orphan_period: Duration,            // 90 days
    pub version_pause: Duration,            // 45 s (plan 2 reads it)
    pub inbox_read_period: Duration,        // 30 days (plan 3 reads it)
    pub claude_turns: u32,                  // 4 (plan 3 reads it)
    pub web_fetch: FetchPolicy,             // crate::plan_session::web_fetch::FetchPolicy
}
pub fn resolve(args: &PlanServeArgs, file: &HostedFileConfig) -> Result<HostedConfig, Vec<String>>;
impl HostedConfig { #[cfg(test)] pub fn for_tests(repository: PathBuf) -> HostedConfig; }
// headers mode, oauth2-proxy names, trusted 127.0.0.1/32, listen 127.0.0.1:0, defaults elsewhere

// hosted/oplog.rs  [config worker]
#[derive(Serialize)] #[serde(tag = "event", rename_all = "snake_case")]
pub enum OpEvent {
    Start { version: String, listen: String, public_url: Option<String>, provider: String },
    Warning { message: String },
    Ready,
    Refused { status: u16, reason: String, route: String, person: Option<String> },
    Stopping,
    Stopped,
    Note { message: String },
}
pub fn emit(event: &OpEvent);               // one JSON object per line on stdout, with "ts"

// records/mod.rs  [records worker]
pub struct Records;
impl Records {
    pub fn open(dir: &Path, parts: &[SchemaPart]) -> anyhow::Result<Records>;
    pub fn of(ctx: &PlanContext) -> Option<Arc<Records>>;     // None in solo
    pub fn read<T>(&self, f: impl FnOnce(&rusqlite::Connection) -> rusqlite::Result<T>)
        -> anyhow::Result<T>;
    pub fn write<T>(&self, f: impl FnOnce(&rusqlite::Transaction<'_>) -> rusqlite::Result<T>)
        -> anyhow::Result<T>;
}
pub struct FeatureTable { pub table: &'static str, pub column: &'static str }
pub struct SchemaPart { pub name: &'static str, pub sql: &'static str,
                        pub feature_tables: &'static [FeatureTable] }
// records/schema.rs also re-exports both (`pub use super::{FeatureTable, SchemaPart};`), so
// `records::schema::SchemaPart` and `records::SchemaPart` name the same type.
pub fn on_feature_deleted(ctx: &PlanContext, name: &'static str,
                          hook: Box<dyn Fn(&PlanContext, &str) + Send + Sync>);
// records/people.rs
pub fn upsert_person(records: &Records, person: &Person, now: DateTime<Utc>) -> anyhow::Result<bool>;
pub fn suggest(records: &Records, prefix: &str, limit: usize) -> anyhow::Result<Vec<Person>>;
pub fn last_seen(records: &Records, id: &PersonId) -> anyhow::Result<Option<DateTime<Utc>>>;
pub fn on_new_person(ctx: &PlanContext, hook: Box<dyn Fn(&PlanContext, &Person) + Send + Sync>);
pub fn new_person_seen(ctx: &PlanContext, person: &Person);   // the gate calls it on a new row

// hosted/access/mod.rs  [access worker]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureRole { Viewer, Commenter, Editor, Owner }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { SeeFeature, ReadDocuments, SeePresence, SeeMembers, JoinChat, StopTurn,
    ReadComments, ReadHistory, PostToPeople, StartThread, AttachSuggestion, EditOwnComment,
    ResolveThread, Approve, EditDocuments, DecideSuggestion, StartChat, AddressClaude,
    AnswerOwnPrompt, AnswerOrphanPrompt, EndChat, RestoreVersion, TriageFindings, RequestReview,
    MarkSettled, CommitChanges, ManageMembers, TakeOwnership, LeaveFeature }
pub fn permits(role: FeatureRole, action: Action, own: bool) -> bool;
pub enum Target { Feature(String), Standalone, ProjectWide }
impl Target { pub fn of_doc(repo_rel: &Path) -> Target; }   // "doc/..." paths
pub enum TargetFrom { Query(&'static str), DocQuery(&'static str), PathTail(&'static str) }
pub enum RouteAccess { Open, Feature { action: Action, from: TargetFrom }, Handler, SoloOnly }
// routes.rs: RouteSpec gains `pub access: RouteAccess`.

// plumbing  [gate worker]
// request.rs: ApiRequest gains `pub person: Option<Arc<Person>>`.
// ids.rs:     ConnCtx gains `pub person: Option<Arc<Person>>`.
// context.rs: PlanContext::is_hosted(&self) -> bool; PlanContext::hosted(&self) -> Option<&Hosted>;
//             pub struct Hosted { pub config: HostedConfig, pub records: Arc<Records>,
//                                 pub gate: IdentityGate, pub leases: IdentityLeases }
// hosted/push.rs: pub fn to_person(ctx: &PlanContext, id: &PersonId, msg: &PlanMessage);
// ws/hub.rs:  PlanHub::close_person(&self, id: &PersonId)  (sends SignedOut, then closes)
// Existing flags later plans read (unchanged names): PlanContext::is_stopping(&self) -> bool
// (true from the first stop signal; hosted refusals then read "The planner is restarting");
// PlanContext::read_only(&self).is_read_only() -> bool (Claude is unavailable: refuse starting a
// chat and addressing Claude). Plan 1 does not change web_server::limits or the Limits::new call
// in launch.rs: start_hosted builds Limits as solo does, and plan 2 changes both.

// test support  [gate worker], loom/src/plan_server/tests/support.rs, pub(crate)
pub fn serve_hosted(config: HostedConfig) -> RunningServer;          // over real loopback
pub fn get_as(server: &RunningServer, person: &str, path: &str) -> String;
pub fn post_as(server: &RunningServer, person: &str, path: &str, body: &str) -> String;
// get_as/post_as send X-Forwarded-User: <person> and X-Forwarded-Email: <person>@example.com
// from 127.0.0.1 with the matching Host and Origin (HostedConfig::for_tests trusts 127.0.0.1).
```

## Membership interfaces (stage membership-and-roles)

```rust
// hosted/access/enforce.rs  [enforce worker]
impl PlanContext { pub fn access(&self) -> AccessCheck<'_>; }
pub enum AccessDenied { NotMember, RoleTooLow { needed: FeatureRole }, ReadOnlyDocument }
impl AccessCheck<'_> {
    pub fn role_of(&self, person: &Person, feature: &str) -> Option<FeatureRole>;
    pub fn require(&self, person: &Person, target: &Target, action: Action, own: bool)
        -> Result<(), AccessDenied>;
    pub fn visible(&self, person: &Person) -> Visible;   // feature(&str), doc(&Path), target(&Target)
}
pub fn denied_response(denied: &AccessDenied) -> ApiResponse;
// hosted/access/frames.rs: pub fn scope_of(msg: &PlanMessage) -> FrameScope (exhaustive match;
// a plan adding a PlanMessage variant adds its arm in the same stage)
// hosted/push.rs: pub fn to_members(ctx: &PlanContext, feature: &str, msg: &PlanMessage);

// hosted/membership/mod.rs  [membership worker]
pub enum MembershipChangeKind { Invited, RoleChanged, Removed, Left, TookOwnership }
pub struct MembershipChange { pub feature: String, pub person: PersonId,
                              pub kind: MembershipChangeKind, pub role: Option<FeatureRole> }
pub fn on_change(ctx: &PlanContext,
                 hook: Box<dyn Fn(&PlanContext, &MembershipChange) + Send + Sync>);
// Hooks run after the change commits, once per change, under catch_unwind. `Invited` fires when
// a membership row is created (at once for a known person, at first sign-in for a pending
// invitation); `role` is the new role, None for Removed and Left.
```

Later plans map their actions onto section 02's rows and never add variants for a row that
exists: reply and mention -> `StartThread`; reopen -> `ResolveThread`; accept or reject a
suggestion -> `DecideSuggestion`; read a chat -> `JoinChat`; answer a review, asked or not ->
`Approve`; withdraw a review request -> `RequestReview`; unsettle and settle all -> `MarkSettled`;
withdraw one's own queued message -> `AddressClaude` with `own`; open a live document ->
`ReadDocuments`; apply an edit -> `EditDocuments`; presence and follow -> `SeePresence`; history
and compare -> `ReadHistory`; restore and undo a turn's edit -> `RestoreVersion`.

## Wire additions (hosted-core web worker owns Rust wire, `schema.ts` and fixtures)

- `ServerInfo` gains `hosted: Option<HostedView>`; `HostedView { open: bool, sign_out_url:
  Option<String>, may_create: bool, needs_nickname: bool }` (`may_create` is filled `true` in
  hosted-core and computed from "Feature creators" in membership-and-roles; `needs_nickname` is
  true for an open-planner visitor who has not picked one).
- `You` gains `person: Option<PersonView>`; `PersonView { id, display_name, email, avatar }`.
- `PlanMessage::SignedOut` (no fields): sent before the server closes a person's connections.
- Refusal body for a request without identity: status 401, `{"error":"not_signed_in","message":
  "You are not signed in. Open <public URL> to sign in."}`.

## The hosted harness

`scripts/hosted-journeys.sh [--only <journey>] <loom-binary> <out-dir>` prepares a scratch
directory and runs every `web/scripts/hosted/journey-*.mjs` through
`web/scripts/hosted/run-journeys.mjs`. `web/scripts/hosted/harness.mjs` exports
`startHosted({ identity, claude, config })`, which builds a fixture repository (features `alpha`
and `beta` with sentinel sentences, a standalone plan, a knowledge document), starts the binary
and the identity proxy, and returns `{ url, repo, sentinel(feature), as(personId, profile), kill,
restart, stop, log }`. Journeys export `default async function (h)` and print one `PASS <name>` or
`FAIL <name> <why>` line. Later stages and plans add journeys; none edits `harness.mjs` except to
add an option. Stage membership-and-roles adds `h.invite(feature, personId, role)`, which signs in
as the default owner (`config` must set `plan.default_owner`) and calls
`POST /api/members/invite`, so a journey sets roles up in one line.
