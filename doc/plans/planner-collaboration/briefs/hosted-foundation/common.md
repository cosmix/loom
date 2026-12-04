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
- Files already close to the cap: `plan_server/context.rs`, `plan_server/router.rs`,
  `plan_server/mod.rs`, `plan_server/shutdown.rs`, `plan_server/chat/drafts.rs`,
  `plan_server/chat/dispatch.rs`, `plan_server/chat/mod.rs`, `plan_server/wire/message.rs`,
  `user_config/keys.rs` (all under `loom/src/`). Hosted additions to them go to the new files
  named below (`context_hosted.rs`, `hosted/admit.rs`, `hosted/run.rs`, `wire/hosted.rs`,
  `user_config/keys_hosted.rs`, `hosted/access/commands.rs`, `operation/stop.rs`); the edit left
  in the capped file is a call or a match arm. When even that does not fit, move an existing
  helper out of the file first, in the same change.
- Tests: names `test_<action>_<condition>` for new tests, `TempDir` isolation, `#[serial]` for
  process-global state (environment, current directory, signal handlers), no process that
  outlives a test, isolated git config (`GIT_CONFIG_GLOBAL=/dev/null`, `commit.gpgsign=false`) in
  tests that run git, and every test able to fail. No test writes the real `~/.loom` or
  `~/.claude`. In-crate tests isolate the user configuration file with
  `user_config::redirect_user_config(<TempDir>/config.toml)` (per thread; `LOOM_HOME` is ignored
  under `cfg(test)`), and under `cfg(test)` the loom user directory is a per-process `TempDir`
  (`planning/runtime.rs::test_loom_user_dir`). Only the binary harness and `loom/tests/e2e`
  set `LOOM_HOME` (as `loom/tests/e2e/daemon_config/mod.rs::isolate_user_config` does).
- Project `CLAUDE.md`: no backwards compatibility and no migration code. The records schema is
  kept part by part (one `SchemaPart` per module); a part whose schema changes is created afresh
  and every other part keeps its rows. A part never references another part's tables. Fixes must
  hold for every project loom drives, so nothing here may assume the repository is loom itself.
- Solo mode stays exactly as it is, apart from losing the Share control and keeping its web
  fetch policy in loom's configuration (`plan.web_fetch_mode`, `plan.web_fetch_hosts`) instead of
  `web-fetch.json` (plan Decision 19) and its automatic summary rebuild switch in
  `plan.summaries_auto` instead of a browser preference (plan Decision 26). Every operator-controlled setting is a `plan.*` key in
  loom's configuration, read and changed with `loom config`; none lives anywhere else. Every hosted
  branch is guarded by `ctx.is_hosted()` (or the `Mode` the launch was given); a solo test that
  passes before your change must pass after it unchanged.
- Hosted mode never falls back to solo's token gate, and never admits a request without a person.
- There is no extension map on `PlanContext`. Per-context state lives in one typed `Slot<T>`
  field per service in `loom/src/plan_server/services.rs`; a later plan adds its own field there
  and lists the file in its stage `files:`.
- Dependencies are added only with `cargo add` / `bun add`, never by editing a manifest.
- Writing: plain words in comments, docs and messages; no AI attribution anywhere.
- Subagent rules: you code and report; you do not stage, commit or run the full suite. Run only
  your own module's tests (`cargo test --lib plan_server::hosted::`, a file filter for vitest).

## Codex workers

Nearly every worker in this plan runs on Codex (`gpt-6.2-astra` or `gpt-6.2-sol`; the plan's lane
decision lists which). These rules bind a Codex worker and override any line above or in a brief
that says otherwise:

- Read this file and your brief from the absolute paths in your prompt. Never use `../` paths and
  never `cd` into a brief directory.
- Your prompt may name the part of the brief this job does, and may list names as they landed
  (`interface-drift:` notes). Do only that part; a landed name wins over the brief's.
- Compile only: `cargo build --manifest-path loom/Cargo.toml`, and for `web/` files
  `cd web && node_modules/.bin/tsc -b --noEmit`. Run no tests, `oxfmt` or `oxlint`; the main
  agent runs them after you return, and a brief's "passes" lines are its checks.
- Leave room under the 400-line and 50-line limits: `cargo fmt` and `oxfmt` run after you and can
  push a file or function over.
- TypeScript: no parameter properties and no `enum` (the project builds with
  `erasableSyntaxOnly`).
- An integration-test submodule is declared with `#[path = "..."]`, never a bare `mod x;`.
- Never wait for a file another worker creates; code against the interface pinned here.
- Finish by reporting the files you changed, the assumptions you made and anything you could not
  resolve.

## Configuration keys

Keys keep their `plan.*` names. The user file `~/.loom/config.toml` holds them in table `[plan]`;
the project file `.loom/work/config.toml` holds them in table `[planning]` (registry section
`plan` maps to `planning` there, `user_config/workspace.rs::workspace_table`). The project file
wins over the user file key by key, and a file wins over a flag. A checkout without `.loom/work`
has an empty project tier. `plan.repository` is read from the user file only (`PlanServeArgs` has
no repository flag). `loom config -k <key>` prints the bare effective value (project file over
user file); `--list` names the file each value comes from. An
empty string value means unset. The new `KeySpec`s live in `loom/src/user_config/keys_hosted.rs`;
`KEYS` stays a `const` slice.

## Module layout (created by the stage foundation before workers start)

```text
loom/src/plan_server/hosted/mod.rs        pub mod access; admit; check; config; identity; oplog;
                                          push; run; (membership: stage membership-and-roles)
loom/src/plan_server/hosted/access/       roles, actions, permission table, route access types;
                                          enforce.rs, frames.rs, commands.rs (membership-and-roles)
loom/src/plan_server/hosted/admit.rs      the router's hosted branch and the refusal page
loom/src/plan_server/hosted/config.rs     HostedConfig
loom/src/plan_server/hosted/check.rs      the up-front configuration check
loom/src/plan_server/hosted/run.rs        the hosted run: check, runtime directory, lock, launch
loom/src/plan_server/hosted/identity/     Person, the assertion, header and open-planner modes,
                                          leases
loom/src/plan_server/hosted/oplog.rs      the operator log
loom/src/plan_server/hosted/push.rs       server-to-tab push by person
loom/src/plan_server/context_hosted.rs    Hosted, is_hosted, hosted, the hosted PlanContext helpers
loom/src/plan_server/records/             the SQLite records store
loom/src/plan_server/wire/hosted.rs       hosted wire views (PersonView, the membership views);
                                          HostedView stays in wire/server.rs beside ServerInfo
loom/src/plan_server/operation/           (stage hosted-operation) health, stop, deadline
loom/src/user_config/keys_hosted.rs       the hosted KeySpecs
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
    pub avatar: Option<String>,            // an https:// URL from the provider, else None
    pub groups: Vec<String>,
}

// hosted/identity/mod.rs  [identity worker]
pub enum Identified { Person(Person), OpenVisitor { cookie: Option<String> } }
pub enum IdentityDenied { NotSignedIn { reason: &'static str }, ForbiddenOrigin, ForbiddenHost }
pub struct IdentityGate { /* built from HostedConfig + key cache */ }
impl IdentityGate {
    pub fn new(config: &HostedConfig, keys: Option<KeyCache>) -> IdentityGate;
    /// Host, Origin (POST and WebSocket), then identity, in that order.
    pub fn admit(&self, head: &RequestHead, peer: SocketAddr, websocket: bool)
        -> Result<Identified, IdentityDenied>;
    /// The scheme://host the browser used: pinned public URL, else forwarded scheme and host.
    pub fn public_origin(&self, head: &RequestHead, peer: SocketAddr) -> Option<String>;
    pub fn sign_out_url(&self, head: &RequestHead, peer: SocketAddr) -> Option<String>;
}
pub struct KeyCache;                         // JWKS from a URL or a file; refetched on an unknown
                                             // kid (at most once a minute) and reloaded when the
                                             // cached set is older than 10 minutes
impl KeyCache { pub fn load(source: &KeySource) -> anyhow::Result<KeyCache>; }

// hosted/identity/lease.rs  [identity worker]
#[derive(Default)] pub struct IdentityLeases;
impl IdentityLeases {
    pub fn touch(&self, id: &PersonId, browser: &BrowserId, now: Instant);
    /// Pairs whose last touch is older than 5 minutes; the entries returned are dropped.
    pub fn expired(&self, now: Instant) -> Vec<(PersonId, BrowserId)>;
}
// hosted/identity/open.rs  [identity worker]
pub fn mint_cookie(port: u16) -> io::Result<(String, String)>;   // (id, Set-Cookie value)
pub fn nickname_person(id: &PersonId, nickname: &str) -> Result<Person, &'static str>;

// hosted/config.rs  [config worker]
pub enum ProviderKind { Pomerium, EntraAppProxy, Authelia, TraefikForwardAuth, Oauth2Proxy }
// EntraAppProxy: Microsoft Entra application proxy, trusted-headers mode only; its trusted
// proxy is the connector's address and is required (check() refuses an empty list); default
// sign-out is Microsoft's common sign-out address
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
    pub runtime_dir: Option<PathBuf>,       // stands in for the loom user directory: the runtime
                                            // directory is <dir>/plan/<project key>
                                            // (planning::runtime::runtime_paths_under); None =
                                            // the loom user directory, as solo
    pub superowners: Vec<String>,           // plan.superowners: stable ids or emails, as typed;
                                            // empty = the first sign-in raise (Decision 15)
    pub version_pause: Duration,            // 45 s (plan 2 reads it)
    pub inbox_read_period: Duration,        // 30 days (plan 3 reads it)
    pub claude_turns: u32,                  // 4 (plan 3 reads it)
    pub web_fetch: FetchPolicy,             // crate::plan_session::web_fetch::FetchPolicy
    pub summaries_auto: bool,               // plan.summaries_auto, default true (Decision 26; solo reads the key too)
}
impl HostedConfig {
    #[cfg(test)] pub fn for_tests(repository: PathBuf) -> HostedConfig;
    // false for ProviderKind::EntraAppProxy, true otherwise (plan Decision 30): when false, an
    // email never identifies a person: plan.superowners entries, grants and pending grants
    // match the stable id only
    pub fn email_identifies(&self) -> bool;
}
// headers mode, oauth2-proxy names, trusted 127.0.0.1/32, listen 127.0.0.1:0, runtime_dir None,
// defaults elsewhere
// hosted/check.rs  [config worker]: the one entry that reads flags and both files
pub fn check(args: &PlanServeArgs, cwd: &Path) -> Result<HostedConfig, Vec<String>>;
// hosted/run.rs  [config worker]: plan_server::run calls it when --hosted is set
pub fn run_hosted(args: &PlanServeArgs) -> Result<()>;
// order: check, create the runtime directory, acquire the lock, launch::start_hosted,
// install_stop_handler, publish the lock record, OpEvent::Start, serve
// lock.rs  [config worker]
impl Ownership { fn publish(&self, url: &str, token: Option<&str>) -> Result<()>; } // pub(super)
// hosted publishes no token; startup::already_running_lines prints the pid and URL for it

// user_config  [config worker]
pub enum ConfigScope { User, Project }
pub fn set_scoped(base: &Path, scope: ConfigScope, spec: &KeySpec, value: &ConfigValue)
    -> anyhow::Result<()>;                    // set_scoped_all with one entry
/// Every entry into the one file `scope` names, in one atomic replace (temporary file in the
/// same directory, then rename); on any error no entry is written.
pub fn set_scoped_all(base: &Path, scope: ConfigScope, entries: &[(&KeySpec, &ConfigValue)])
    -> anyhow::Result<()>;
pub fn source_of(base: &Path, spec: &KeySpec) -> Option<ConfigScope>;
/// The effective value of one key (project [planning] over user [plan] over the default);
/// an error naming the key and the file for a value that does not parse for its kind.
pub fn load_strict(base: &Path, spec: &KeySpec) -> anyhow::Result<ConfigValue>;
// all three in user_config/scoped.rs, re-exported from user_config; base is the planner root
// (git top level), never the current directory

// hosted/oplog.rs  [config worker]
#[derive(Serialize)] #[serde(tag = "event", rename_all = "snake_case")]
pub enum OpEvent {
    Start { version: String, listen: String, public_url: Option<String>, provider: String,
            records_reset: Vec<String>, records_backup: Option<String> }, // Records::reset_parts,
                                                                           // Records::backup (absolute)
    Warning { message: String },
    Ready,
    Refused { status: u16, reason: String, route: String, person: Option<String> },
    Stopping,
    Stopped,
    Note { message: String },
}
pub fn emit(event: &OpEvent);               // one JSON object per line on stdout, with "ts"
// lifecycle.rs  [config worker]: in hosted mode lifecycle::line and print_lines go through it
pub fn hosted_note(text: &str) -> OpEvent;  // Note with the text before the first ": " only

// records/mod.rs  [records worker]
pub struct Records;
impl Records {
    pub fn open(dir: &Path, parts: &[SchemaPart]) -> anyhow::Result<Records>;
    pub fn of(ctx: &PlanContext) -> Option<Arc<Records>>;     // None in solo
    pub fn read<T, E>(&self, f: impl FnOnce(&rusqlite::Connection) -> Result<T, E>)
        -> anyhow::Result<T> where E: Into<anyhow::Error>;
    /// Rolls back on any Err.
    pub fn write<T, E>(&self, f: impl FnOnce(&rusqlite::Transaction<'_>) -> Result<T, E>)
        -> anyhow::Result<T> where E: Into<anyhow::Error>;
}
pub struct FeatureTable { pub table: &'static str, pub column: &'static str }
pub struct SchemaPart { pub name: &'static str, pub sql: &'static str,
                        pub feature_tables: &'static [FeatureTable] }
// records/schema.rs also re-exports both (`pub use super::{FeatureTable, SchemaPart};`), so
// `records::schema::SchemaPart` and `records::SchemaPart` name the same type.
// Hooks are kept inside Records; registering in solo is a no-op. `name` labels the warning
// logged when a hook panics; registering the same name again replaces the earlier hook.
pub fn on_feature_deleted(ctx: &PlanContext, name: &'static str,
                          hook: Box<dyn Fn(&PlanContext, &str) + Send + Sync>);
// records/deletion.rs
// Deletes every FeatureTable row for `feature` inside the caller's transaction; the row count.
pub(in crate::plan_server) fn clear_feature(tx: &Transaction<'_>, feature: &str) -> anyhow::Result<usize>;
// clear_rows(records, parts, feature) is a test-only helper. Feature creation
// (hosted/membership/creation.rs `finish_added`) calls clear_feature in its settle transaction,
// then runs the on_feature_deleted hooks (`Records::run_feature_deleted`) and logs a note.
// records/people.rs
/// true for a new row and when the update changes the person's email
pub fn upsert_person(records: &Records, person: &Person, now: DateTime<Utc>) -> anyhow::Result<bool>;
pub fn get(records: &Records, id: &PersonId) -> anyhow::Result<Option<Person>>;
pub fn get_many(records: &Records, ids: &[PersonId]) -> anyhow::Result<Vec<Person>>;
pub fn suggest(records: &Records, prefix: &str, limit: usize) -> anyhow::Result<Vec<Person>>;
pub fn last_seen(records: &Records, id: &PersonId) -> anyhow::Result<Option<DateTime<Utc>>>;
pub fn on_new_person(ctx: &PlanContext, hook: Box<dyn Fn(&PlanContext, &Person) + Send + Sync>);
pub fn new_person_seen(ctx: &PlanContext, person: &Person);   // the gate calls it whenever
                                                              // upsert_person returns true

// hosted/access/mod.rs  [access worker]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FeatureRole { Viewer, Commenter, Editor, Owner }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action { SeeFeature, ReadDocuments, SeePresence, SeeRoles, JoinChat, StopTurn,
    ReadComments, ReadHistory, PostToPeople, StartThread, AttachSuggestion, EditOwnComment,
    ResolveThread, Approve, EditDocuments, DecideSuggestion, StartChat, AddressClaude,
    AnswerOwnPrompt, AnswerOrphanPrompt, EndChat, RestoreVersion, TriageFindings, RequestReview,
    MarkSettled, CommitChanges, GrantRoles }
pub fn permits(role: FeatureRole, action: Action, own: bool) -> bool;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target { Feature(String), Standalone, ProjectWide }
impl Target { pub fn of_doc(repo_rel: &Path) -> Target; }   // "doc/..." paths
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TargetFrom {
    Query(&'static str),        // the value is a feature slug
    DocQuery(&'static str),     // the value is relative to doc/ (check_relpath_syntax adds doc/)
    RepoDocQuery(&'static str), // the value is repository relative ("doc/...")
    PathTail(&'static str),     // the path after this prefix is a feature slug
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteAccess { Open, Feature { action: Action, from: TargetFrom }, Handler, SoloOnly }
// access/target.rs
pub fn resolve(from: &TargetFrom, req_path: &str, query: &QueryParams) -> Option<Target>;
// routes.rs: RouteSpec gains `pub access: RouteAccess`.

// plumbing  [gate worker]
// web_server/serve.rs: ConnInfo gains `pub peer: SocketAddr`; ServeConfig gains
//   `pub max_head_bytes: usize` (solo and dashboard http::MAX_HEAD_BYTES, hosted 64 KiB).
// web_server/http.rs: RequestHead gains `pub headers: Vec<(String, String)>` and
//   `pub fn header(&self, name: &str) -> Option<&str>`; read_head takes the head limit.
// gate.rs:    Admitted gains `pub person: Option<Arc<Person>>`, `pub sign_out_url: Option<String>`
//             and `pub set_cookies: Vec<String>` (in place of `set_cookie`; an open visitor's
//             first response sets two); `Admitted::minted()` still means a minted browser id.
// request.rs: ApiRequest gains `pub person: Option<Arc<Person>>` and
//             `pub sign_out_url: Option<String>`; ApiResponse::write and write_response take
//             `set_cookies: &[&str]`.
// ids.rs:     ConnCtx gains `pub person: Option<Arc<Person>>` and `pub sign_out_url: Option<String>`
//             (PlanContext::conn_ctx(browser) leaves both None; the router fills them).
// launch.rs:  pub enum Mode { Solo, Hosted(Arc<HostedConfig>) }
//             pub(crate) fn start_hosted(config: Arc<HostedConfig>, runtime: RuntimePaths,
//                 ownership: Arc<lock::Ownership>, read_only: CheckReadOnly) -> Result<RunningServer>;
//             Launch gains `mode: Mode` and `runtime: RuntimePaths`;
//             PlanContext::unloaded(root, runtime, bind, own_writes) takes the runtime.
// context.rs: PlanContext::server_info(&self, browser: &BrowserId, public_id: &PublicId,
//                 person: Option<&Person>, sign_out_url: Option<&str>) -> ServerInfo
// context_hosted.rs:
//   pub struct Hosted { pub config: Arc<HostedConfig>, pub records: Arc<Records>,
//                       pub gate: IdentityGate, pub leases: IdentityLeases }
//   PlanContext::is_hosted(&self) -> bool; PlanContext::hosted(&self) -> Option<&Hosted>;
//   PlanContext::acts_as_holder(&self, browser: &BrowserId) -> bool
//       (always true in hosted mode; authoring().is_holder(browser) in solo)
//   PlanContext::refuse_if_stopping(&self) -> Result<(), &'static str>
//       (hosted and stopping: Err("The planner is restarting"); else Ok)
//   PlanContext::refuse_claude(&self) -> Result<(), &'static str>
//       (hosted: refuse_if_stopping, then when read_only().is_read_only()
//        Err("Claude is not available on this planner. Contact your administrator."); solo: Ok)
// hosted/admit.rs: pub(crate) fn admit_hosted(..), called from router.rs
// hosted/push.rs: pub fn to_person(ctx: &PlanContext, id: &PersonId, msg: &PlanMessage);
//                 pub fn close_stale(ctx: &PlanContext, now: Instant);  // the 1 s tick calls it
// ws/hub.rs:  PlanHub::close_person_browser(&self, id: &PersonId, browser: &BrowserId)
//             PlanHub::close_person(&self, id: &PersonId)     (for later plans)
//             both send SignedOut, then close the matching connections; close_person_browser
//             matches connections of that browser bound to that person only
// Existing flags later plans read (unchanged names): PlanContext::is_stopping(&self) -> bool
// (true from the first stop signal; hosted refusals use refuse_if_stopping);
// PlanContext::read_only(&self).is_read_only() -> bool (Claude is unavailable; hosted Claude
// paths use refuse_claude). Plan 1 does not change web_server::limits or the Limits::new call
// in launch.rs: start_hosted builds Limits as solo does, and plan 2 changes both.

// prereq.rs  [hosted-operation surfaces worker], called from hosted/run.rs's install step
pub fn emit_hosted_warnings(problems: &[MissingPrereq]);
// operation/deadline.rs  [hosted-operation stop-sequence worker]
pub const HOSTED_DEADLINE: Duration = Duration::from_secs(25);
// Bridge ends caused by the stop carry EndCause::Draining; later plans treat them as
// interrupted by a restart.

// test support  [gate worker], loom/src/plan_server/tests/support.rs, pub(crate)
pub fn serve_hosted(config: HostedConfig) -> RunningServer;
// over real loopback: creates the runtime directory, Arc::default() ownership, a fixed read-only
// check (ReadOnly::from_problems(Vec::new()), never ReadOnly::detect), waits for the load
pub fn get_as(server: &RunningServer, person: &str, path: &str) -> String;
pub fn post_as(server: &RunningServer, person: &str, path: &str, content_type: &str,
               body: &str) -> String;
pub fn connect_ws_as(server: &RunningServer, person: &str) -> Socket;
// get_as/post_as send X-Forwarded-User: <person> and X-Forwarded-Email: <person>@example.com
// from 127.0.0.1 with the matching Host and Origin (HostedConfig::for_tests trusts 127.0.0.1).
// connect_ws_as takes a browser cookie through get_as first, then upgrades with that cookie,
// the identity headers, Host and Origin. Every contract scenario that posts names its content
// type. Stage membership-and-roles adds (its membership worker owns support.rs in that stage):
pub fn serve_hosted_with(superowner: &str, grants: &[(&str, FeatureRole)]) -> RunningServer;
// sets superowners = [superowner], serves, sends one request as the superowner, grants each
// person the role on the fixture features alpha and beta through POST /api/roles/set, then sends
// one request as each grantee so a pending grant applies. The fixture features have no recorded
// roles, so the superowner runs them.
pub fn post_as_in(server: &RunningServer, person: &str, groups: &[&str], path: &str,
                  content_type: &str, body: &str) -> String;
// post_as with X-Forwarded-Groups: <groups joined by ","> (group-role contracts).
// Stage hosted-operation does not edit support.rs.
```

Returned input on a hosted planner: the input a restart returns is persisted to
`returned-input.json` in the runtime directory (`plan_server/chat/returned.rs`, `RETURNED_FILE`);
delivering it after a hosted restart belongs to plan 3's hosted recovery.

## Levels and roles interfaces (stage membership-and-roles)

Section 02's model: every signed-in person sees every feature that exists and holds at least
the viewer role on it; a feature's owners and the superowners grant commenter, editor or owner
to a person and commenter or editor to a provider group; a person's role is the highest of their
own grant and their groups' grants. Superowners act as owners of every feature. Planner-wide
levels (superowner, owner) decide who creates features and who edits standalone plans. Nothing is
hidden from a signed-in person except a missing feature (Decision 10) and other people's kickoff
drafts.

```rust
// hosted/access/enforce.rs  [enforce worker]
impl PlanContext { pub fn access(&self) -> AccessCheck<'_>; }
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccessDenied { NotFound, RoleTooLow { needed: FeatureRole }, ReadOnlyDocument }
impl AccessCheck<'_> {
    /// None only for a feature that does not exist (never created, or missing from the
    /// checkout); else the effective role, Viewer when nothing is granted.
    pub fn role_of(&self, person: &Person, feature: &str) -> Option<FeatureRole>; // groups from
                                                                                // the request
    pub fn role_of_id(&self, id: &PersonId, feature: &str) -> Option<FeatureRole>; // groups from
                                                                  // the person's people row
    pub fn require(&self, person: &Person, target: &Target, action: Action, own: bool)
        -> Result<(), AccessDenied>;
    /// `owner` is the feature an id belongs to; None (an unknown id) is NotFound.
    pub fn require_for_id(&self, person: &Person, owner: Option<&str>, action: Action, own: bool)
        -> Result<(), AccessDenied>;
    pub fn visible(&self, person: &Person) -> Visible;   // feature(&str), doc(&Path), target(&Target)
}
pub fn denied_response(denied: &AccessDenied) -> ApiResponse;
pub fn denied_text(denied: &AccessDenied) -> &'static str;   // the WebSocket form of the answer
// Fixed refusal texts (HTTP message and WebSocket text alike):
//   NotFound         "No feature here."
//   RoleTooLow       "Your role in this feature does not allow this."
//   ReadOnlyDocument "Project-wide documents are read-only in the planner."
// gate.rs: check_route calls a helper gate_require(..) that wraps ctx.access().require(..)
// Target::Standalone: Owner for a superowner or owner (level), except GrantRoles, which is
// RoleTooLow (standalone plans have no grants); Viewer for everyone else.
// Target::ProjectWide: Viewer for everyone. Open planner: Owner of everything.

// hosted/access/frames.rs  [enforce worker]
pub enum FrameScope { All, Feature(String), Doc(PathBuf), Paths(Vec<PathBuf>), Person(PersonId),
                      PerConnection, Direct }
pub fn scope_of(ctx: &PlanContext, msg: &PlanMessage) -> FrameScope;
// exhaustive match; a plan adding a PlanMessage variant adds its arm in the same stage

// hosted/access/commands.rs  [enforce worker]
pub fn check_command(ctx: &PlanContext, conn: &ConnCtx, msg: &ClientMessage) -> Result<(), String>;
// one exhaustive match over every client command; ws/dispatch.rs calls it first in hosted mode;
// after the role check, Start, Send, ConfirmKickoff and ContinueKickoff call refuse_claude;
// a later plan adds its arms here and lists the file in its stage

// hosted/push.rs  [enforce worker adds]
/// Every open connection whose person can see `feature` (every signed-in connection while the
/// feature exists; nobody while it is missing).
pub fn to_members(ctx: &PlanContext, feature: &str, msg: &PlanMessage);

// hosted/membership/mod.rs  [membership worker]
pub enum RoleSubject { Person(PersonId), Group(String) }
pub enum MembershipChangeKind { Granted, RoleChanged }
// Granted: a subject that held no grant on the feature gets one (a route grant, a pending grant
// claimed at first sign-in, the creator at feature creation). RoleChanged: an existing grant is
// raised or lowered, lowering to viewer included (the grant row is then deleted).
pub struct MembershipChange { pub feature: String, pub subject: RoleSubject,
                              pub kind: MembershipChangeKind, pub role: FeatureRole,
                              pub actor: Option<PersonId> }   // role: the grant now (Viewer when
                                                              // lowered); actor None at a claim
pub fn on_change(ctx: &PlanContext,
                 hook: Box<dyn Fn(&PlanContext, &MembershipChange) + Send + Sync>);
// hooks are kept in a Slot field on Services (plan_server/services.rs)
pub struct FeatureFlags { pub role: FeatureRole }
pub fn feature_flags(ctx: &PlanContext, person: &Person, feature: &str) -> FeatureFlags;

// hosted/membership/levels.rs  [membership worker]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlannerLevel { Owner, Superowner }
/// The acting person's level. While the first sign-in raise is open (Decision 15) it raises this
/// person to superowner first, inside one Records::write that re-checks the rule.
pub fn level_of(ctx: &PlanContext, person: &Person) -> Option<PlannerLevel>;
/// Another person's level, read only (people row email for the plan.superowners match).
pub fn level_of_id(ctx: &PlanContext, id: &PersonId) -> Option<PlannerLevel>;
pub struct LevelChange { pub person: PersonId, pub level: Option<PlannerLevel>,
                         pub actor: Option<PersonId> }   // actor None for the first sign-in raise
pub fn on_level_change(ctx: &PlanContext,
                       hook: Box<dyn Fn(&PlanContext, &LevelChange) + Send + Sync>);

// hosted/membership/creation.rs
pub fn may_create(ctx: &PlanContext, person: &Person) -> bool;  // level_of is Some; open: true
/// The person whose unexpired pending creation names `feature`; the enforce worker's chat
/// scope reads it.
pub fn pending_of(ctx: &PlanContext, feature: &str) -> Option<PersonId>;
// record_pending and take_pending as pinned in membership.md. A name is taken when
// project.tree.feature_names() (DocTree::feature_names) contains it.
```

Role and level hooks run after the change commits, once per change, under `catch_unwind`. A
person's change fires one `MembershipChange` with `RoleSubject::Person`; a group's change fires
one with `RoleSubject::Group` and no per-person event (the people a group covers are known only
from their own requests). `actor` is `None` for a pending grant claimed at first sign-in and for
the first sign-in raise. Contract `membership-hooks-see-committed-change` registers both hooks the
way a later plan does and proves each sees the committed row, once per change.

Roles dialog presence (Decision 27): `web/src/plan/members/presence.ts` exports
`presentPeopleAtom` (a writable jotai atom of `ReadonlySet<string>`, person ids present on the
dialog's feature, empty in this plan); each roles-list row whose `person.id` it holds shows "Here
now". Plan 2's `live-presence` writes it.

`role_log.invitee` holds the typed text of a grant to someone not yet signed in (else null);
claiming that grant sets the row's `subject` to the person id and writes no second row
(Decision 28).

Frames in hosted mode: every hub send (`broadcast`, `send_to_browser`, `send_to_others`,
`send_to_holder`, `send_to_conn`) and the `on_open` frames check the recipient against
`scope_of`. A `Direct` frame is delivered only through `send_to_conn` and `push::to_person`; a
`Direct` frame handed to a broadcast reaches nobody and logs an `OpEvent::Note`. The hub never
calls `ctx.access()` while holding its connection lock: it collects recipients under the lock and
computes each person's view outside it. `PlanContext::checklist_of` stays unfiltered. Role and
level code calls `to_person` and `to_members` after `Records::write` has returned.

Later plans map their actions onto section 02's rows and never add variants for a row that
exists: reply and mention -> `StartThread`; reopen -> `ResolveThread`; attach a suggestion ->
`AttachSuggestion`; accept or reject a suggestion -> `DecideSuggestion`; read a chat ->
`JoinChat`; answer a review, asked or not -> `Approve`; withdraw a review request ->
`RequestReview`; unsettle and settle all -> `MarkSettled`; withdraw one's own queued message ->
`AddressClaude` with `own`; open a live document -> `ReadDocuments`; apply an edit ->
`EditDocuments`; presence and follow -> `SeePresence`; history and compare -> `ReadHistory`;
restore and undo a turn's edit -> `RestoreVersion`. Starting a chat for a feature or a plan is
`StartChat` on that target; a feature-size kickoff is decided by `creation::may_create`; a small
kickoff needs no feature role. A route or command addressed by an id (thread, comment, version,
chat) checks `require_for_id` with the id's feature, so an unknown id answers as a missing
feature.
Suggestions (`Suggest`, `SuggestionAnswer`) are refused in hosted mode with "Not available on a
hosted planner." until plan 3 replaces that arm of `check_command`.

## Wire additions

Owners: the hosted-core web worker owns the Rust wire files, `schema.ts` and fixtures in stage
hosted-core; the membership worker adds the role and level frames and `HostedView.level` in stage
membership-and-roles. New
view structs go in `loom/src/plan_server/wire/hosted.rs`. Every new optional field carries
`#[serde(default, skip_serializing_if = "Option::is_none")]` and is `.nullish()` in zod.

- `ServerInfo` gains `summaries_auto: bool` in both modes (`Rebuilds::auto_enabled()`, the
  Summaries switch's state, Decision 26) and `hosted: Option<HostedView>`; `HostedView { open: bool,
  sign_out_url: Option<String>, may_create: bool, needs_nickname: bool }` (`may_create` is `true` in
  hosted-core and comes from `creation::may_create` in membership-and-roles; `needs_nickname` is
  true for an open-planner visitor who has not picked one). Stage membership-and-roles adds
  `level: Option<PlannerLevel>` (`"superowner"`, `"owner"` or absent; always absent on an open
  planner), which the People dialog and Home read, and `email_identifies: bool`
  (`HostedConfig::email_identifies()`, Decision 30), which the grant field reads. In hosted mode `remote` is `false`
  and `read_only` holds at most one entry, `PrereqKind::Claude` with the message "Claude is not
  available on this planner. Contact your administrator." and an empty `fix`; the prerequisite
  detail goes to the operator log only.
- `You` gains `person: Option<PersonView>`. One `PersonView` serves every plan:
  `PersonView { id: String, display_name: String, email: Option<String>, avatar: Option<String> }`
  (`id` is the `PersonId` text).
- `PlanMessage::SignedOut` (no fields, scope `Direct`): sent before the server closes a
  person's connections.
- `PlanMessage::MembershipChanged(MembershipChangedView { feature: String, role: FeatureRole
  })`, wire name `membership_changed`, scope `Direct`, sent only to the person whose own grant
  changed, through `to_person`; `role` is their effective role after the change.
  `PlanMessage::MembersChanged { feature: String }`, wire name `members_changed`, scope
  `Feature(feature)`, sent through `to_members` after any grant change on the feature, a group's
  included, so every open view refetches its roles. `PlanMessage::LevelChanged(LevelChangedView
  { level: Option<PlannerLevel> })`, wire name `level_changed`, scope `Direct`, sent only to the
  person whose level changed. The wire names `membership_changed` and `members_changed` stay,
  since every signed-in person is still a member of every feature and plans 2 and 3 already name
  them.
- Refusal body for a request without identity: status 401, `{"error":"not_signed_in","message":
  "You are not signed in. Open <public URL> to sign in."}`.
- `POST /api/nickname` answers 200 with the new `You`, or 400
  `{"error":"bad_nickname","message":<reason>}` with the reason `open::nickname_person` gave.

## The hosted harness

`scripts/hosted-journeys.sh [--only <name>]... <loom-binary> <out-dir>` prepares a scratch
directory and runs the journeys through `web/scripts/hosted/run-journeys.mjs`. `--only <name>`
runs `web/scripts/hosted/journey-<name>.mjs`; several are allowed; a name that matches no file
exits non-zero and lists the known names. `web/scripts/hosted/harness.mjs` exports
`startHosted({ identity, claude, config })`, which builds a fixture repository (features `alpha`
and `beta` with sentinel sentences, a standalone plan, a knowledge document), starts the
identity proxy first (port 0), then the binary, and returns `{ url, origin, plannerUrl, repo,
sentinel(feature), as(personId, profile), cookieFor(personId, { name, email, groups }),
fetchAs(personId, path, init), kill, restart, stop, log }`. `origin` is the proxy's
scheme://host:port the gate must see; `plannerUrl` is the binary's own address; `cookieFor`
gives the `Cookie` header value the proxy maps to a person. The proxy keeps WebSocket frame kinds
(binary stays binary) and relays `Origin` unchanged. Chrome launches with `--no-sandbox`.

`config` is an object whose keys are written without the `plan.` prefix and whose values are
written as typed TOML (a JS number as an integer, a boolean as `true`/`false`, a string as a
string); an unknown key throws before the binary starts. Journeys export
`default async function (h)` and print one `PASS <name>` or `FAIL <name> <why>` line. Later stages
and plans add journeys and may add exports to `harness.mjs`, naming the file in their rows. Stage
membership-and-roles adds `h.grant(feature, personId, role)`, which signs in as the first person
named in `config.superowners` (it throws when `config` sets no `superowners`) and calls
`POST /api/roles/set`, so a journey sets roles up in one line; its journeys start with
`claude: "fake"` and first assert that `server.read_only` is empty, failing with the missing
prerequisite's name otherwise.

Parallel stages never commit `web/dist`. To run journeys from a stage session, build, run, then
restore the bundle:

```bash
(cd web && bun run build) && cargo build --manifest-path loom/Cargo.toml
scripts/hosted-journeys.sh --only <name> loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys"
git restore --source=HEAD --worktree web/dist && git clean -fdq web/dist
```
