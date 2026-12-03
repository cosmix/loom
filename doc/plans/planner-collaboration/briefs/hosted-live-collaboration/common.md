# Hosted live collaboration: shared decisions and interfaces

Every worker of `plan/hosted-live-collaboration` reads this file first. It pins the decisions and
the interfaces that stages and workers share, so parallel workers can start against them. Where a
name here differs from the landed code of `plan/hosted-foundation`, the `live-spike` stage records
the drift with `loom memory note "interface-drift: ..."` and the landed name wins.

Read before coding: `CONTRIBUTING.md` (gate, code guidelines, writing tests), the project
`CLAUDE.md` (no backwards compatibility, no migrations, fixes hold for every project loom drives),
the plan's `## Decisions` section, and the knowledge sections `architecture/plan-server.md`
(`## WebSocket`, `## Shutdown`, `## File mode`) and `architecture/planner-web-shell.md`
(`## File-mode editor`, `## Diff view`).

## Rules from the project

- Files at most 400 lines, functions at most 50 (`cargo test --test maintainability`, no new
  baseline rows). `anyhow` with `.context(...)`; no `unwrap()` or `expect()` in production code.
- Tests: `test_<action>_<condition>` names (contract tests keep the name the contract gives),
  `TempDir`, `#[serial]` for process-global state, no writes to the real `~/.loom` or `~/.claude`,
  no process that outlives a test, isolated git config (`GIT_CONFIG_GLOBAL=/dev/null`,
  `GIT_CONFIG_NOSYSTEM=1`, `commit.gpgsign=false`) in tests that shell out to git.
- New dependencies with `cargo add` / `bun add` only, never by hand-editing a manifest.
- Hosted mode only: nothing in solo mode changes. Every new server path checks the hosted flag
  (plan 1) and returns early in solo mode; every new web component renders only when the server
  says it is hosted.
- Every fenced block in Markdown names its language. No attribution to any AI system.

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

## Consumed from plan 1 (names agreed with plan 1's author; the landed code wins)

All paths under `loom/src/plan_server/`. live-spike STEP 1 checks each row against the landed
code and records every difference as an "interface-drift:" memory.

| Need | Plan 1 name | Used by |
| --- | --- | --- |
| Hosted flag and config | `ctx.is_hosted() -> bool`, `ctx.hosted() -> Option<&Hosted>`, `Hosted { config: HostedConfig, records: Arc<Records>, .. }`; solo has neither | every stage |
| Person | `hosted::identity::Person { id: PersonId, display_name, email: Option<String>, avatar: Option<String>, groups }`; `ApiRequest.person` and `ConnCtx.person` (`ws/ids.rs`), both `Option<Arc<Person>>`, `None` only in solo | every stage |
| Role check | `ctx.access() -> AccessCheck`: `require(&person, &Target, Action, own: bool) -> Result<(), AccessDenied>` (`NotFound` answers 404 "No feature here." and only for a missing or unknown feature, `RoleTooLow` 403), `role_of(&person, feature) -> Option<FeatureRole>` (`None` only for a missing feature; `Some(Viewer)` when nothing is granted, since every signed-in person views every existing feature; `Owner` for a superowner; group grants included), `role_of_id(&PersonId, feature)`; `hosted::access::{FeatureRole { Viewer, Commenter, Editor, Owner }, Action, Target { Feature(String), Standalone, ProjectWide }, Target::of_doc(rel)}` | documents, presence, versions |
| Actions this plan uses | `Action::ReadDocuments` (open a live document), `EditDocuments` (apply an update), `SeePresence` (presence, pointers, follow), `ReadHistory`, `RestoreVersion` | documents, presence, versions |
| Route access | `RouteSpec.access: RouteAccess { Open, Feature { action, from: TargetFrom }, Handler, SoloOnly }`, `TargetFrom { Query(&str), DocQuery(&str), PathTail(&str) }`; a test fails a route with none | writing, versions |
| Read filter | `ctx.access().visible(&person) -> Visible` with `feature(&str)`, `doc(&Path)`, `target(&Target)`; it hides only missing features and other people's kickoff drafts, never an existing feature by role | versions |
| Broadcast scope | in hosted mode every `PlanMessage` goes through `hosted::access::frames::scope_of(&PlanMessage) -> FrameScope`, an exhaustive match: every variant this plan adds needs an arm there, added by the stage that adds the variant. Binary frames bypass it: the role is checked on open (`ReadDocuments`, which every signed-in person holds on an existing feature) and on every update (`EditDocuments`); a role change never closes a subscription, since a lowered person still reads | documents, writing, presence |
| Push | `hosted::push::to_person(ctx, &PersonId, &PlanMessage)`, `hosted::push::to_members(ctx, feature, &PlanMessage)` | documents, writing, presence |
| Role change | `hosted::membership::on_change(ctx, Box<dyn Fn(&PlanContext, &MembershipChange) + Send + Sync>)`, `MembershipChange { feature: String, subject: RoleSubject { Person(PersonId), Group(String) }, kind: MembershipChangeKind { Granted, RoleChanged }, role: FeatureRole, actor: Option<PersonId> }` (`role` is the subject's grant now, `Viewer` when lowered), run once after the commit under `catch_unwind`. A group's change fires one event with `RoleSubject::Group` and none per person, so code reacting per person also rechecks `ctx.access().role_of(..)` on the person's next action | documents (role drop), presence |
| Records store | `records::Records`, `Records::of(ctx) -> Option<Arc<Records>>`, `read(|conn| ..)`, `write(|tx| ..)` (rusqlite); `records::schema::all_parts()` gets one line per module returning its `pub const SCHEMA: SchemaPart { name, sql, feature_tables: &[FeatureTable { table, column }] }`; a changed schema hash starts a fresh file (no migrations) | versions |
| Clearing a feature's records | run only when a new feature takes a missing feature's name: rows of every `feature_tables` entry go in one transaction, then `records::on_feature_deleted(ctx, name, Box<dyn Fn(&PlanContext, &str) + Send + Sync>)` hooks run | versions (hidden refs) |
| Version pause setting | `plan.version_pause_secs` (default 45), read as `HostedConfig.version_pause: Duration` | versions |
| SIGTERM | `ctx.shutdown().register_step(ShutdownStep::WritePendingText, ShutdownHook { name, drain, abort })`; steps run Announce, RefuseNew, WritePendingText, FinishTurns; exit at 25 s | writing |
| Harness | `scripts/hosted-journeys.sh [--only <journey>] <loom-binary> <out-dir>` runs every `web/scripts/hosted/journey-*.mjs` (`export default async function (h)`); `web/scripts/hosted/harness.mjs` `startHosted({ identity: "headers" / "assertion" / "open", claude: "none" / "fake", config })` returns `{ url, repo, as(personId, { name, email, groups }) -> Promise<BrowserContext>, kill(signal), restart(), stop(), log() }`; a scripted file change writes into `h.repo`; CI job "Hosted journeys" in `ci.yml` runs them | quality runs |
| Request test helpers | `plan_server/tests/support.rs`: `serve_hosted(HostedConfig) -> RunningServer`, `get_as(server, person, path)`, `post_as(server, person, path, body)` (they send `X-Forwarded-User` from 127.0.0.1), with `HostedConfig::for_tests(repo)`; `serve_hosted_with(superowner: &str, grants: &[(&str, FeatureRole)]) -> RunningServer` (sets `superowners`, grants each person the role on fixture features `alpha` and `beta`; a person not listed is a viewer), `post_as_in(server, person, groups: &[&str], path, content_type, body) -> String` (sends `X-Forwarded-Groups`) | writing, versions (route tests) |
| Roles in journeys | `h.grant(feature, personId, role)` signs in as the first person in `config.superowners` and calls `POST /api/roles/set`; it throws when `config` sets no `superowners`. A person with no grant is a viewer | quality runs |
| Stopping | `ctx.is_stopping()`; `start_hosted` in `plan_server/launch.rs` builds `Limits` as solo does, and live-documents changes that call | documents, writing |
| Operator log | `hosted::oplog::emit(&OpEvent)`; never document or chat text | writing (write failures) |

## Module layout

Rust: `loom/src/plan_server/live/` (declared once in `loom/src/plan_server/mod.rs`), installed
from `routes::install_all` into one `Slot<Live>` field of `Services`
(`loom/src/plan_server/services.rs`), read with `ctx.services().live()`. Web: `web/src/plan/live/`.

```text
live/text/        pure text: diff hunks, three-way merge, position mapping (no yrs)
live/merge/       yrs documents: build from text, base capture, disk merge as a concurrent branch
live/frame.rs     binary frame codec
live/docs/        LiveDocs registry, sync handling, apply_as, authorship, events, disk_io
live/presence/    presence registry, colours, pointers, follow
live/write/       write scheduler, status, pre-turn write, shutdown step
live/disk/        watcher merge, attribution, notices, removed files, offline merge
live/versions/    hidden refs, records, timeline, comparisons, restore
```

## Pinned Rust interfaces

```rust
// live::author
pub enum Author {
    Person(PersonId),
    Claude { chat: String, turn: String, asker: Option<PersonId> }, // turn = "{session}/{turn}"
    Suggestion { suggester: PersonId, accepted_by: PersonId, thread: String }, // plan 3's Accept
    Repository,
}

// live::text (byte offsets into UTF-8; every range is on a char boundary)
pub struct Hunk { pub old: Range<usize>, pub new: Range<usize> }
pub fn diff::hunks(old: &str, new: &str) -> Vec<Hunk>;
pub struct Merge3 { pub text: String, pub overlaps: Vec<Range<usize>> } // ranges in `text`
pub fn merge3::merge3(base: &str, ours: &str, theirs: &str) -> Merge3;
pub enum Bias { Before, After }
pub enum Mapped { At(usize), Removed }
pub enum MappedRange { Kept(Range<usize>), Moved(Range<usize>), Removed }
pub fn position::map_offset(old: &str, new: &str, offset: usize, bias: Bias) -> Mapped;
pub fn position::map_range(old: &str, new: &str, range: Range<usize>) -> MappedRange;
pub fn position::rematch_quote(text: &str, quote: &str, hint: usize) -> Option<Range<usize>>;

// live::merge (yrs)
pub fn new_doc(text: &str) -> yrs::Doc;          // OffsetKind::Utf16, skip_gc: true
pub struct Base { /* snapshot + text at the last disk sync */ }
pub fn Base::capture(doc: &yrs::Doc) -> Base;
pub struct DiskMerge { pub update: Vec<u8>, pub collisions: Vec<Range<usize>> }
pub fn merge_disk(doc: &yrs::Doc, base: &Base, disk: &str, client: u64) -> Result<DiskMerge>;

// live::docs
pub enum WriteReason { Pause, Interval, CtrlS, LastClose, BeforeTurn, BeforeSettle, BeforeCommit, Shutdown }
pub enum WriteOutcome { Written { hash: String }, Unchanged, NotOpen, Failed { reason: String } }
pub struct EditBatch { pub path: PathBuf, pub author: Author, pub hunks: Vec<Hunk>, pub before_len: usize, pub after_len: usize }
pub struct AuthorSpan { pub len: usize, pub author: Author }       // run-length over the text
impl LiveDocs {
    pub fn write_now(&self, path: &Path, reason: WriteReason) -> Result<WriteOutcome>;
    pub fn write_feature(&self, feature: &str, reason: WriteReason) -> Vec<(PathBuf, WriteOutcome)>;
    pub fn apply_as(&self, path: &Path, author: Author, new_text: &str) -> Result<EditBatch>;
    pub fn subscribe_edits(&self, path: &Path, f: Box<dyn Fn(&EditBatch) + Send + Sync>) -> SubId;
    pub fn open_paths(&self, feature: &str) -> Vec<PathBuf>;
    pub fn viewers(&self, path: &Path) -> Vec<PersonId>;
}

// live::docs::events: emitted by documents, writing and the bridge hooks, consumed by versions,
// presence (TurnStarted/TurnEnded for Claude's presence) and plan 3
pub enum LiveEvent {
    Written { path: PathBuf, text: Arc<str>, spans: Vec<AuthorSpan>, reason: WriteReason },
    BeforeMerge { path: PathBuf, text: Arc<str>, spans: Vec<AuthorSpan> }, // live text before a merge
    Merged { path: PathBuf, author: Author, text: Arc<str>, spans: Vec<AuthorSpan> },
    Removed { path: PathBuf, last_text: Arc<str>, spans: Vec<AuthorSpan> },
    Moved { from: PathBuf, to: PathBuf },               // a watcher rename; open entries follow
    TurnStarted { turn: String, feature: Option<String> },
    TurnEnded { turn: String, chat: String, asker: Option<PersonId>, paths: Vec<PathBuf> },
}
impl LiveEvents { pub fn subscribe(&self, f: Box<dyn Fn(&LiveEvent) + Send + Sync>); pub fn emit(&self, e: LiveEvent); }
```

```rust
// live::versions
pub struct VersionId(pub String);                   // 40-hex commit id (hidden ref or branch)
pub enum EditCause { Pause, LastClose, TurnStart { turn: String }, BeforeMerge, Removed }
pub enum VersionKind {                              // shown as section 07's "Kind shown"
    Edit { cause: EditCause },
    ClaudeTurn { turn: String, chat: String, asker: Option<PersonId> },
    Settle { by: PersonId, settled: bool },         // made by plan 3's Mark settled
    Restore { by: PersonId, from: VersionId, block: Option<Range<usize>> },
    RepositoryChange,
}                                                   // Commit versions are read from the branch
impl Versions {
    pub fn make(&self, path: &Path, kind: VersionKind) -> Result<Option<VersionId>>; // None: text unchanged
    pub fn pin_current(&self, path: &Path, by: Author) -> Result<VersionId>;
    pub fn turn_range(&self, turn: &str, path: &Path) -> Option<(VersionId, VersionId)>;
    pub fn text_at(&self, path: &Path, id: &VersionId) -> Result<String>;
    pub fn latest(&self, path: &Path) -> Result<Option<VersionId>>;  // newest of hidden ref and branch
    pub fn changed_since(&self, path: &Path, id: &VersionId) -> Result<bool>; // any version after id
    pub fn compare(&self, path: &Path, from: &VersionId, to: Side) -> Result<Comparison>;
}
pub enum Side { Version(VersionId), Current }
pub struct Comparison { pub before: String, pub after: String, pub passages: Vec<Passage> }
pub struct Passage { pub range: Range<usize>, pub author: Author }  // range in `after`

// live::presence
impl PresenceRegistry {
    // the colour the person shows while present, else their hashed palette entry
    pub fn colour_of(&self, feature: &str, person: &PersonId) -> Colour;
}
```

Every document the planner discovers in a feature gets versions, brief-bundle files included.
A change on disk to a document nobody has open still makes a version: the disk merger emits
`Merged` for it with one span naming the author (Claude's at the turn's end as `ClaudeTurn`, a
repository change as `RepositoryChange`).

Web: `personColour(feature, personId): string` from `web/src/plan/live/presence-atoms.ts`
gives plan 3's avatars the same colour.

`LiveEvents` subscribers (plan 3 included: `Removed` marks threads "document removed", `Moved`
carries them to the new path) run on the emitting thread and must return quickly; long work goes
to the subscriber's own thread. A panicking subscriber is caught (`catch_unwind`) and logged, so it
cannot freeze the watcher thread (see `## Open points` of `architecture/plan-server.md`).

## Binary frames on the tab's WebSocket

Binary frames carry Yjs sync and awareness, multiplexed by document. JSON control frames stay on
text frames as `PlanMessage::Live(LiveMessage)` / `ClientMessage::Live(LiveCommand)`, defined in
`loom/src/plan_server/wire/live.rs` and mirrored in `web/src/plan/api/schema.ts` with fixtures.

```text
byte 0      kind: 0 sync, 1 doc awareness (editor cursors), 2 pointer, 3 view (follow)
byte 1..3   channel: u16 little-endian, a per-connection number the server assigns to an open
            document in its `live_opened { path, channel, incarnation }` reply
rest        payload: y-sync message (kind 0), y-protocols awareness update (kind 1),
            pointer record (kind 2, see live-presence brief), view record (kind 3)
```

A client opens a document with `LiveCommand::Open { path }` and closes it with `Close { channel }`.
The server refuses a path that is not a discovered Markdown document under `doc/` the person may
read (plan 1's filter), answers `Refused`, and never opens a file by a client-supplied path that
`check_relpath_syntax` rejects. Every inbound binary frame is checked against the connection's own
channel table; an unknown channel is dropped. Sync updates from a person whose role in the feature
is below editor, or on a locked document, are refused with `LiveMessage::EditRefused` and the
server sends that tab a fresh sync step 2. The server stamps identity into every awareness and
pointer record it relays; nothing a client sends names a person.

`incarnation` is a random id per live document build. A tab that reconnects to the same
incarnation resumes with y-sync; a different incarnation (a restart, or the document was dropped
and rebuilt) means the tab sends its unsynced text through the offline merge (live-writing).

## Transport limits (live-documents owns them)

- The planning WebSocket loop polls its socket every 20 ms instead of 250 ms, so an outbound frame
  waits at most about 20 ms (`web_server/ws.rs` `accept` takes the read timeout as a parameter; the
  dashboard keeps 250 ms).
- The hub queue holds `Frame::{Text(Arc<String>), Binary(Arc<[u8]>)}` and is 256 frames deep.
- `web_server::limits::Limits` takes its lane capacities per server: the dashboard keeps 64
  connections and 48 WebSockets; the planner in hosted mode takes 256 connections and 200
  WebSockets (20 people with several tabs each, plus the request reserve). Solo mode keeps 64/48.

## Web interfaces

```ts
// web/src/plan/live/provider.ts
export interface LiveDocHandle {
  readonly path: string;
  readonly ydoc: Y.Doc;
  readonly ytext: Y.Text;            // name "text"
  readonly awareness: Awareness;      // per-document, editor cursors only
  readonly incarnation: string;
  readonly synced: Promise<void>;
  readonly status: Atom<LiveStatus>;  // "saved" | "saving" | "offline" | "cant-write"
  close(): void;
}
export function openLiveDoc(store: Store, path: string): LiveDocHandle; // ref-counted per path
export const ORIGIN_LOCAL: unique symbol;  // origin of this tab's own transactions
```

## Colours

`live::presence::Colour { index: u8 }` over the palette in `web/src/plan/live/palette.ts`
(`PALETTE`, at least 12 entries, each with light and dark values, `colourOf(index, theme)`).
Index 0 is Claude's orange.
