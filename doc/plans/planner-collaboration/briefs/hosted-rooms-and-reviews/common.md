# Hosted rooms and reviews: shared decisions and interfaces

Every worker of `plan/hosted-rooms-and-reviews` reads this file first, then its own brief. The
plan is `doc/plans/planner-collaboration/PLAN-hosted-rooms-and-reviews.md` (an `IN_PROGRESS-`
prefix once `loom run` starts); its `## Decisions` section is binding. The product contract is
`doc/product/planner-collaboration/section_05.md`, `section_06.md`, `section_08.md` and the
`## Claude sessions`, `## Commits` and `## Restart and recovery` headings of `section_09.md`.

Plans 1 and 2 were drafted alongside this one. Every name below that they own is the name agreed
with their authors; the `rooms-groundwork` stage checked it against the landed code and recorded
each difference as a `loom memory note "interface-drift: ..."`, which your stage signal lists.
**Where a drift note and this file disagree, the drift note (the landed code) wins.** Locate every
seam with `loom map --outline <file>` / `loom map --find-all <symbol>` before reading; line
numbers in briefs are advisory.

## Rules that bind every worker

- `CONTRIBUTING.md`: production files at most 400 lines, functions at most 50
  (`cargo test --manifest-path loom/Cargo.toml --test maintainability`, no new rows in
  `loom/maintainability-baseline.txt`); `anyhow` with `.context(..)`; no `unwrap()` or `expect()`
  in production code.
- Tests: `test_<action>_<condition>` names for new tests (contract tests keep the name their
  contract gives), `TempDir` isolation, `#[serial]` for process-global state, no writes to the real
  `~/.loom` or `~/.claude`, no process that outlives a test, isolated git config
  (`GIT_CONFIG_GLOBAL=/dev/null`, `GIT_CONFIG_NOSYSTEM=1`, `commit.gpgsign=false`) in tests that run
  git, and every test able to fail.
- Project `CLAUDE.md`: no backwards compatibility and no migration code. The records schema is
  kept part by part by plan 1's store; a part whose schema changes is created afresh and every
  other part keeps its rows, so no part references another part's tables. Fixes hold for
  every project loom drives: nothing assumes the repository is loom itself.
- **Hosted mode only.** Every new server path checks `ctx.is_hosted()` and leaves solo mode on
  today's path; every new web component renders only when plan 1's hosted flag says so. A solo test
  that passes before your change passes after it unchanged. Solo keeps one chat, the authoring
  holder, "Send to author", the per-browser "changed since" and the run dialog's commit.
- **Records, never Yjs.** Chats, messages, prompts, comments, suggestions, review requests and
  answers, settle snapshots, inbox read state and last-seen versions are rows in plan 1's records
  store. Nothing of this plan is kept in a live document, a Markdown file or browser storage.
- **Every action is checked on the server** with plan 1's role check, and every list is filtered
  with plan 1's read filter. Hiding a control is never the guard.
- **Operator log:** lifecycle only. No message, comment, prompt input or document text in it.
- Dependencies only with `cargo add` / `bun add`. This plan adds none (My call: SQLite, Yjs and
  JWT arrive with plans 1 and 2; everything here is built on them and the existing stack).
- Writing: plain words; every fenced block names its language; no AI attribution anywhere.
- Subagent rules: you code and report; you do not stage, commit or run the full suite. Run your
  own module's tests only (a `--lib` module filter, a `--test` target, a vitest path).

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

## Consumed from plan 1 (`plan/hosted-foundation`)

| Need | Name | Where |
| --- | --- | --- |
| Hosted flag and config | `ctx.is_hosted()`, `ctx.hosted() -> Option<&Hosted>`, `Hosted { config: HostedConfig, records: Arc<Records>, .. }`; `HostedConfig.claude_turns: u32` (`plan.claude_turns`, default 4), `HostedConfig.inbox_read_period: Duration` (`plan.inbox_read_days`, default 30) | `plan_server/hosted/` |
| Person | `hosted::identity::Person { id: PersonId, display_name, email: Option<String>, avatar: Option<String>, groups }`; `ApiRequest.person: Option<Arc<Person>>`; `ConnCtx.person: Option<Arc<Person>>`; table `people (id, display_name, email, avatar, groups_json, first_seen, last_seen)` | `hosted/identity/`, `ids.rs` |
| Records store | `records::Records`, `Records::of(ctx) -> Option<Arc<Records>>`, `read(\|conn\| ..)`, `write(\|tx\| ..)`; `records::schema::all_parts()`; `SchemaPart { name, sql, feature_tables: &'static [FeatureTable { table, column }] }` | `plan_server/records/` |
| Roles (section 02) | Every signed-in person is at least a viewer of every existing feature; nothing is stored for a viewer. Tables `role_grants (feature, person_id, role, granted_by, granted_at)` (role `commenter`, `editor` or `owner`), `group_grants (feature, group_name, role, granted_by, granted_at)` (`commenter` or `editor`), `pending_grants (feature, invitee, role, granted_by, at)`, `role_log (id, feature, actor_id, subject_kind, subject, kind, role, at, invitee)` with `subject_kind` `person` or `group`, `kind` `granted` or `role_changed`, `role` the role after the change (`viewer` when lowered), `subject` the person id once claimed (never match `invitee` against a person), `actor_id` `system` for a claim. Hook `hosted::membership::on_change(ctx, Box<dyn Fn(&PlanContext, &MembershipChange) + Send + Sync>)`, `MembershipChange { feature, subject: RoleSubject::{Person(PersonId), Group(String)}, kind: MembershipChangeKind::{Granted, RoleChanged}, role: FeatureRole, actor: Option<PersonId> }`, run once after the commit; a group's change is one event with `RoleSubject::Group` and none per person, so per-person reactions also recheck `role_of_id` on the person's next action. There is no removal, leaving, invitation or ownership-taking | `hosted/membership/` |
| Levels | Tables `levels (person_id, level, set_by, set_at)` (`owner` or `superowner`), `level_log (id, subject, level, actor_id, at)` (`level` null when lowered to none, `actor_id` `system` for the first sign-in raise); `hosted::membership::levels::{PlannerLevel::{Owner, Superowner}, level_of(ctx, &Person), level_of_id(ctx, &PersonId), on_level_change(ctx, hook)}` with `LevelChange { person, level: Option<PlannerLevel>, actor: Option<PersonId> }`. A superowner acts as an owner of every feature without holding the role (`role_of` answers `Owner`) | `hosted/membership/levels.rs` |
| People | `records::people::{get, get_many, suggest}`; `GET /api/people?q=` (every signed-in person, display name and email) for mention lists | `records/people.rs` |
| Clearing a feature's records | rows of every `feature_tables` entry deleted in one transaction by `records::deletion::clear_feature`, run only when a new feature takes a missing feature's name (a feature whose directory is missing keeps its rows, hidden by the access check); then hooks from `records::on_feature_deleted(ctx, name, hook)` | `records/` |
| Role check | `hosted::access::{FeatureRole, Action, Target, permits}`; `ctx.access().require(&person, &Target, action, own) -> Result<(), AccessDenied>`; `ctx.access().visible(&person)` (hides only missing features and other people's kickoff drafts); `ctx.access().role_of(&person, feature)` and `role_of_id(&PersonId, feature)` (`None` only for a missing feature, `Some(Viewer)` when nothing is granted, `Owner` for a superowner, group grants included); `AccessDenied::{NotFound, RoleTooLow, ReadOnlyDocument}` (`NotFound` answers "No feature here." for a missing or unknown feature or id); `RouteSpec.access: RouteAccess::{Open, Feature { action, from: TargetFrom::{Query, DocQuery, PathTail} }, Handler, SoloOnly}` | `hosted/access/` |
| Actions this plan uses | Mapping from plan 1, never a new variant: read a chat, open, typing → `JoinChat`; post to people → `PostToPeople`; reply, mention → `StartThread`; reopen → `ResolveThread` (`own` for a commenter's own thread); accept, reject → `DecideSuggestion`; answer a review, requested or not → `Approve`; withdraw a review → `RequestReview`; unsettle, settle all → `MarkSettled`; withdraw or take back an own queued message → `AddressClaude` with `own = true` (the handler also checks authorship); reading threads, reviews and snapshots → `ReadComments`. All used: `JoinChat`, `StopTurn`, `ReadComments`, `PostToPeople`, `StartThread`, `AttachSuggestion`, `EditOwnComment`, `ResolveThread`, `Approve`, `DecideSuggestion`, `StartChat`, `AddressClaude`, `AnswerOwnPrompt`, `AnswerOrphanPrompt`, `EndChat`, `RequestReview`, `MarkSettled`, `CommitChanges`, `ReadHistory`, `SeeFeature` | plan 1 defines them all |
| Frame scoping | `hosted::access::frames::scope_of(ctx, msg) -> FrameScope`, an exhaustive match: every `PlanMessage` variant this plan adds gets an arm; the chat and session arms delegate to `chat/scope.rs` (moved there by rooms-groundwork, D24) | `hosted/access/frames.rs` |
| Push | `hosted::push::to_person(ctx, &PersonId, &PlanMessage)`, `hosted::push::to_members(ctx, feature, &PlanMessage)` | `hosted/push.rs` |
| Stopping | `ctx.is_stopping()`; `ShutdownStep::{Announce, RefuseNew, WritePendingText, FinishTurns}`; `ctx.shutdown().register_step(step, hook)` (today's chat-bridge hook is already in `FinishTurns`); refusal text "The planner is restarting" | `operation/` |
| Read-only planner | `ctx.read_only().is_read_only()`; in hosted mode it blocks only chat starts and addressing Claude, and shows the banner | `hosted/` |
| Operator log | `hosted::oplog::emit(&OpEvent)`; this plan adds `OpEvent::TurnStarted { person, feature, chat }` and `OpEvent::TurnEnded { person, feature, chat, outcome }` | `hosted/oplog.rs` |
| Harness | `scripts/hosted-journeys.sh [--only <journey>] <loom-binary> <out-dir>` runs every `web/scripts/hosted/journey-*.mjs` (`export default async function (h)`); `web/scripts/hosted/harness.mjs` `startHosted({ identity, claude: "none" \| "fake", config })` returns `{ url, origin, plannerUrl, repo, sentinel(feature), as(personId, { name, email, groups }), cookieFor, fetchAs(personId, path, init), grant(feature, personId, role), kill(signal), restart(), stop(), log() }`; `config` keys drop the `plan.` prefix (`{ superowners: "ada" }`); `grant` signs in as the first person in `config.superowners` and calls `POST /api/roles/set` (it throws when `superowners` is unset); a person with no grant is a viewer. Rust test helpers `serve_hosted`, `get_as`, `post_as`, `connect_ws_as`, `serve_hosted_with(superowner: &str, grants: &[(&str, FeatureRole)])` (grants on fixture features `alpha` and `beta`) and `post_as_in(server, person, groups, path, content_type, body)` in `plan_server/tests/support.rs` | `scripts/`, `web/scripts/hosted/` |

## Consumed from plan 2 (`plan/hosted-live-collaboration`)

Pinned in `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`; read its
`## Pinned Rust interfaces` before using any of these.

| Need | Name |
| --- | --- |
| Edit author | `live::author::Author::{Person(PersonId), Claude { chat, turn, asker: Option<PersonId> }, Suggestion { suggester: PersonId, accepted_by: PersonId, thread: String }, Repository}`; turn key `"{session}/{turn}"` |
| Live documents | reached through `ctx.services().live()`, plan 2's `Slot<live::Live>` field in `Services`: `live::Live { docs: Arc<LiveDocs>, events: Arc<LiveEvents> }`; `live::docs::LiveDocs::{write_now(path, WriteReason) -> Result<WriteOutcome>, write_feature(feature, WriteReason), apply_as(path, Author, new_text) -> Result<EditBatch>, replace_as(path, Author, range, expected, replacement) -> Result<Option<EditBatch>>, subscribe_edits(f) -> SubId (every path), unsubscribe(SubId)}`; `EditBatch { path, seq, before_len, hunks }`; `WriteReason::{BeforeTurn, BeforeSettle, BeforeCommit, ..}`; `WriteOutcome::{Written { hash }, Unchanged, NotOpen, Failed { reason }}`. `Live.versions` is a `OnceLock` read at call time; `live::install` is the last line of `install_all`. `replace_as`, `seq`, `changed_since`, `latest`, `WriteOutcome` and versions of unopened documents are required sibling amendments (plan's Interfaces section) |
| Live events | `LiveEvents::subscribe(f)`, `LiveEvent::{Written, BeforeMerge, Merged, Removed { path, last_text, spans }, Moved { from, to }, TurnStarted { turn, chat, asker, feature }, TurnEnded { turn, chat, asker, paths }}`; chat and asker come from the closure this plan installs with `TextPins::set_turn_context` (D9); nothing fills `asker` at `TurnEnded`; a disk merge into an open document emits `BeforeMerge`/`Merged`, never an `EditBatch` |
| Pre-turn write | `TurnPins::before_turn(session_id, feature)` called in `Bridge::deliver_step` before `host.deliver` (`plan_session/bridge/flow.rs`), after the turn gate's `try_take` |
| Claude-edit attribution | `live::disk::attribution::TurnFiles::{begin(turn_key, chat, asker), named(turn_key, path), end(turn_key), author_for(path) -> Author}`; keyed by turn key, built for one running turn; the version's people rows record the asker with role "asker" |
| Position mapping | `live::text::position::{map_range(old, new, Range) -> MappedRange::{Kept, Moved, Removed}, map_range_hunks(hunks, Range) -> MappedRange, rematch_quote(text, quote, hint) -> Option<Range>}`; byte offsets on char boundaries of LF-normalised text |
| Versions | `live::versions::{Versions, VersionId(String), VersionKind::Settle { by, settled }}`; `Versions::{make(path, kind) -> Option<VersionId>, pin_current(path, by: Author) -> VersionId, turn_range(turn, path), text_at(path, &VersionId), latest(path) -> Result<Option<VersionId>>, compare(path, &from, Side::Current) -> Result<Comparison>}`; `VersionId` is a 40-hex commit id; every discovered document gets versions, brief-bundle files and unopened documents changed on disk included |
| Staleness reader | `Versions::changed_since(path, &VersionId) -> Result<bool>`: true when any version of `path` (hidden-ref or branch commit) is newer than the given one (D15) |
| History routes | `GET /api/history/compare?path=&from=&to=`, `from` a version id, `turn:<key>` or `settled`, `to` a version id or `current` |
| Timeline web | `web/src/plan/history/timeline.tsx` (settle marks), `web/src/plan/diff/open-diff.ts` |
| Presence colours | Rust `PresenceRegistry::colour_of(feature, &PersonId) -> Colour`; web `personColour(feature, personId): string` in `web/src/plan/live/presence-atoms.ts`; `PresenceAvatar` in `web/src/plan/live/presence-bar.tsx` |
| Load statistics and lane | `web/scripts/live-load/client.mjs` (a protocol-level participant), `web/scripts/live-load/stats.mjs` `verdict({ samples, threshold_ms }) -> { p95, pass }`; nightly job `live-load` in `.github/workflows/nightly.yml` (it must install tmux for the room run); this plan adds `web/scripts/live-load/room-run.mjs` and one step |

## Module layout (created by `rooms-groundwork`)

```text
loom/src/plan_server/collab/mod.rs          pub mod doc_key; events; rooms; comments; reviews; inbox
                                            (comments-reviews adds `pub mod commits;`)
loom/src/plan_server/collab/doc_key.rs      stable document key (D10)
loom/src/plan_server/collab/events.rs       CollabEvents bus (D18)
loom/src/plan_server/collab/rooms/          records.rs here; chat-rooms adds the room server
loom/src/plan_server/collab/comments/       records.rs here; comments-reviews adds threads and anchors
loom/src/plan_server/collab/reviews/        records.rs here; comments-reviews adds requests, answers, settle
loom/src/plan_server/collab/inbox/          records.rs here; inbox adds derivation and routes
loom/src/plan_server/collab/commits.rs      (comments-reviews) author identity and Commit changes
web/src/plan/chat/                          (chat-rooms) the room UI inside today's chat panel
web/src/plan/comments/, web/src/plan/reviews/, web/src/plan/inbox/   new web modules
```

`collab` is declared once in `loom/src/plan_server/mod.rs`. Each later stage adds `mod` lines
only to its own submodule's `mod.rs`.

## Records (D2)

Each submodule's `records.rs` defines `pub const SCHEMA: SchemaPart` and typed functions over
`rusqlite::Connection` / `Transaction`; `records::schema::all_parts()` gets one line per part.
Times are RFC 3339 UTC text; ids are UUID v4 text unless stated; every table has a `feature`
column listed in `feature_tables`, so `records::deletion::clear_feature` removes all of it.

```sql
-- rooms
CREATE TABLE chats (id TEXT PRIMARY KEY, feature TEXT NOT NULL, plan TEXT, name TEXT NOT NULL,
  offer TEXT, started_by TEXT NOT NULL, started_at TEXT NOT NULL,
  state TEXT NOT NULL,            -- starting|idle|working|needs_answer|wrapping_up|ended|stopped
  session TEXT,                   -- the bridge session serving the room now, NULL when none runs
  ended_by TEXT, ended_at TEXT, end_cause TEXT, last_message_at TEXT);
CREATE TABLE chat_messages (id TEXT PRIMARY KEY, chat TEXT NOT NULL, feature TEXT NOT NULL,
  seq INTEGER NOT NULL, author TEXT NOT NULL, client_id TEXT NOT NULL, text TEXT NOT NULL,
  attachments_json TEXT NOT NULL, to_claude INTEGER NOT NULL, mentions_json TEXT NOT NULL,
  note TEXT,                      -- "Only editors and owners can address Claude."
  state TEXT NOT NULL,            -- posted|queued|waiting_for_claude|delivered|withdrawn|returned
  turn TEXT, at TEXT NOT NULL, UNIQUE (chat, author, client_id), UNIQUE (chat, seq));
CREATE TABLE chat_turns (id TEXT PRIMARY KEY, chat TEXT NOT NULL, feature TEXT NOT NULL,
  asker TEXT NOT NULL, message TEXT NOT NULL, started_at TEXT NOT NULL, ended_at TEXT,
  outcome TEXT NOT NULL,          -- running|finished|stopped|interrupted_by_restart|failed
  stopped_by TEXT, items_json TEXT NOT NULL);
CREATE TABLE chat_prompts (id TEXT PRIMARY KEY, chat TEXT NOT NULL, feature TEXT NOT NULL,
  turn TEXT NOT NULL, asker TEXT NOT NULL, tool TEXT NOT NULL, card_json TEXT NOT NULL,
  opened_at TEXT NOT NULL, answer TEXT, answered_by TEXT, note TEXT, answered_at TEXT);
  -- answer: allowed|denied|stopped|withdrawn|timeout|turn_ended
CREATE TABLE chat_returned (chat TEXT NOT NULL, feature TEXT NOT NULL, person TEXT NOT NULL,
  message TEXT NOT NULL, text TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY (chat, message));
-- comments
CREATE TABLE comment_threads (id TEXT PRIMARY KEY, feature TEXT NOT NULL, doc_key TEXT NOT NULL,
  doc_path TEXT NOT NULL, kind TEXT NOT NULL,      -- passage|document|change_request
  quote TEXT, anchor_start INTEGER, anchor_end INTEGER, anchor_version TEXT,
  placement TEXT NOT NULL,        -- anchored|document|passage_removed|document_removed
  summary_id TEXT, summary_quote TEXT, state TEXT NOT NULL,  -- open|resolved
  resolved_by TEXT, resolved_at TEXT, created_by TEXT NOT NULL, created_at TEXT NOT NULL,
  last_activity_at TEXT NOT NULL);
CREATE TABLE comments (id TEXT PRIMARY KEY, thread TEXT NOT NULL, feature TEXT NOT NULL,
  author TEXT NOT NULL, body TEXT NOT NULL, mentions_json TEXT NOT NULL, created_at TEXT NOT NULL,
  edited_at TEXT, deleted INTEGER NOT NULL DEFAULT 0);
CREATE TABLE suggestions (id TEXT PRIMARY KEY, comment TEXT NOT NULL, thread TEXT NOT NULL,
  feature TEXT NOT NULL, against_text TEXT NOT NULL, replacement TEXT NOT NULL,
  state TEXT NOT NULL,            -- pending|accepted|rejected
  answered_by TEXT, answered_at TEXT, version TEXT);
-- reviews
CREATE TABLE review_requests (id TEXT PRIMARY KEY, feature TEXT NOT NULL, doc_key TEXT NOT NULL,
  doc_path TEXT NOT NULL, reviewer TEXT NOT NULL, requested_by TEXT NOT NULL, note TEXT,
  requested_at TEXT NOT NULL, withdrawn_at TEXT, withdrawn_by TEXT,
  withdrawn_reason TEXT);         -- owner|cannot_comment
CREATE TABLE review_answers (id TEXT PRIMARY KEY, feature TEXT NOT NULL, doc_key TEXT NOT NULL,
  doc_path TEXT NOT NULL, reviewer TEXT NOT NULL, request TEXT, verdict TEXT NOT NULL, -- approve|changes
  note TEXT, thread TEXT, version TEXT NOT NULL, answered_at TEXT NOT NULL);
CREATE TABLE settle_snapshots (version TEXT PRIMARY KEY, feature TEXT NOT NULL,
  doc_key TEXT NOT NULL, doc_path TEXT NOT NULL, settled_by TEXT NOT NULL, settled_at TEXT NOT NULL,
  reviewers_json TEXT NOT NULL, open_threads INTEGER NOT NULL);
-- inbox
CREATE TABLE inbox_reads (person TEXT NOT NULL, feature TEXT NOT NULL, item_key TEXT NOT NULL,
  read_at TEXT,                   -- NULL: marked unread again
  PRIMARY KEY (person, item_key));
CREATE TABLE last_seen (person TEXT NOT NULL, feature TEXT NOT NULL, doc_key TEXT NOT NULL,
  doc_path TEXT NOT NULL, version TEXT NOT NULL, at TEXT NOT NULL, PRIMARY KEY (person, doc_key));
```

Indexes: `chat_messages (chat, seq)`, `chat_turns (chat)`, `chat_prompts (asker, answer)`,
`comment_threads (feature, doc_key)`, `comments (thread)`, `review_requests (feature, reviewer)`,
`review_answers (feature, doc_key)`. The groundwork worker may add indexes; it changes no column.

## Shared Rust interfaces (created by `rooms-groundwork`)

```rust
// collab::doc_key
/// The key a thread, review or last-seen row uses for a document. A plan keeps one key across
/// loom's lifecycle prefixes and home moves (`planning::slug` and the summary engine's
/// same-source rule); every other document's key is its repository-relative path.
pub fn doc_key(rel: &Path) -> String;          // "plan:<slug>" or "path:<rel>"

// collab::events
pub enum CollabKind {
    ChatMessage { chat: String, message: String },
    RoomChanged { chat: String },               // joined, left, started, ended, state change
    PromptOpened { chat: String, request: String, asker: PersonId },
    PromptClosed { chat: String, request: String, asker: PersonId },
    Comment { thread: String },                 // new thread, reply, edit, resolve, suggestion answer
    Review { doc_key: String },                 // request, withdrawal, answer, settle
}
pub struct CollabEvent { pub feature: String, pub actor: Option<PersonId>, pub kind: CollabKind }
pub struct CollabEvents;                       // a Slot<CollabEvents> field in Services, set once
impl CollabEvents {
    pub fn of(ctx: &PlanContext) -> Arc<CollabEvents>;
    pub fn subscribe(&self, f: Box<dyn Fn(&PlanContext, &CollabEvent) + Send + Sync>);
    pub fn emit(&self, ctx: &PlanContext, event: CollabEvent); // runs subscribers on this thread,
}                                                              // each inside catch_unwind
```

Subscribers return at once; long work goes to their own thread. Rooms, comments and reviews emit
an event after the records transaction that made the change commits. Only the inbox subscribes in
this plan.

## Wire (pinned; Rust in `loom/src/plan_server/wire/`, zod in `web/src/plan/api/`)

Chat rooms extend `wire/chat.rs` and `web/src/plan/api/schema-chat.ts` (owner: `chat-rooms`):

- `ChatCommand` variants `Send`, `Withdraw`, `Permission`, `AllowSessionFetches`, `Interrupt` and
  `End` gain `#[serde(default)] chat: Option<String>`; solo sends none and keeps today's path.
- `ChatFrame::Snapshot(ChatSnapshot)` and `ChatFrame::Delta(ChatDelta)` stay unchanged and
  solo-only (`ChatSnapshot.session` and `ChatDelta::Session` already serialize a `session` key).
  Hosted mode sends a room's updates as `ChatFrame::Room(RoomFrame::Turn { chat, delta })` and a
  non-room session's (a kickoff, a standalone plan's chat) as the new
  `ChatFrame::Session { session_id: String, delta: ChatDelta }` and
  `ChatFrame::SessionSnapshot { session_id: String, snapshot: Box<ChatSnapshot> }`;
  `chat/scope.rs` scopes each by its own chat row or session record (plan 1's required
  amendment 2; plan D23 and D24).
- New `ChatCommand` variants (hosted only; a solo server refuses them): `Open { chat }`,
  `Close { chat }`, `Typing { chat }`, `Post { chat: Option<String>, feature, plan, offer, client_id, text, attachments, to_claude }` (chat None starts a chat; the inbox stage's T1 adds `threads`),
  `Reclaim { chat, message }` (take a queued message back into the composer),
  `List { feature }`.
- New `ChatFrame::Room(RoomFrame)` with `RoomFrame::{List { feature, chats: Vec<ChatRow> },
  Snapshot(Box<RoomSnapshot>), Message(MessageView), MessageState { chat, id, state },
  Accepted { chat, client_id, id }, NotSent { chat, client_id, reason }, Queue { chat, queue:
  Vec<QueuedView> }, People { chat, people: Vec<PersonView> }, Typing { chat, names: Vec<String>,
  several: bool }, Turn { chat, delta: ChatDelta }, Prompt(PromptView), Stopped { chat, by,
  returned: u32 }, Ended { chat, by: Option<PersonView>, cause }, Returned { chat, texts:
  Vec<ReturnedText> }}`.
- `ChatRow { id, feature, name, offer: Option<String>, state, people: Vec<PersonView>, started_by: PersonView,
  started_at, last_message_at }`; `RoomSnapshot { chat: ChatRow, messages: Vec<MessageView>,
  turns: Vec<TurnView>, queue: Vec<QueuedView>, prompts: Vec<PromptView>, returned:
  Vec<ReturnedText>, to_claude: bool }`; `MessageView { id, chat, seq, author: PersonView, text,
  attachments, to_claude, note: Option<String>, state, turn: Option<String>, at }`;
  `TurnView { id, asker: PersonView, message, outcome, stopped_by: Option<PersonView>, turn: Turn }`
  (`Turn` is today's `plan_session::model::Turn`); `QueuedView { id, author: PersonView,
  first_line, waiting_for_claude: bool }`; `PromptView { chat, request_id, turn, asker:
  PersonView, card: <today's permission item>, answer: Option<PromptAnswer> }`;
  `PersonView` is plan 1's one person shape, `PersonView { id, display_name, email:
  Option<String>, avatar: Option<String> }` in `wire/hosted.rs`; never define a second one.

Comments and reviews add (owner: `comments-reviews`): `wire/comments.rs` with
`PlanMessage::Comments(CommentsMessage::{Thread { feature, thread: ThreadView }, ThreadGone {
feature, id }, Counts { feature, docs: Vec<DocCount> }})` and `wire/reviews.rs` with
`PlanMessage::Reviews(ReviewsMessage::{Panel { feature, doc_path, panel: ReviewPanelView }})`;
zod in `web/src/plan/api/schema-comments.ts` and `schema-reviews.ts`. The inbox adds
`wire/inbox.rs` with `PlanMessage::Inbox(InboxMessage::{Summary { unread, waiting, per_feature:
Vec<FeatureCount> }, Changed})` and `schema-inbox.ts` (owner: `inbox`). Every new `PlanMessage`
variant gets its `scope_of` arm (`Comments`/`Reviews`: `FrameScope::Feature`, every signed-in
connection while the feature exists; `Inbox`: sent only through `push::to_person`, scope
`Direct`).

## Routes (comments, reviews and inbox; rooms use the WebSocket only)

| Route | Access | Owner |
| --- | --- | --- |
| `GET /api/comments?feature=&doc=` | `ReadComments` | comments-reviews |
| `POST /api/comments/thread`, `/reply`, `/edit`, `/delete`, `/resolve`, `/reopen` | per section 02 row; own rows pass `own` | comments-reviews |
| `POST /api/comments/suggestion/accept` (`{ id, confirm }`), `/suggestion/reject` | `DecideSuggestion` | comments-reviews |
| `GET /api/reviews?feature=&doc=`, `GET /api/reviews/snapshot?version=` | `ReadComments` | comments-reviews |
| `POST /api/reviews/request`, `/withdraw`, `/answer` | `RequestReview`, `RequestReview`, `Approve` | comments-reviews |
| `GET /api/reviews/candidates?feature=&q=` (people who have signed in, each with their effective role) | `RequestReview` | comments-reviews |
| `GET /api/reviews/settle-preview?doc=` | `MarkSettled` | comments-reviews |
| `POST /api/feature/commit?feature=` | `CommitChanges` | comments-reviews |
| `GET /api/inbox`, `POST /api/inbox/read`, `POST /api/inbox/read-all` | signed-in person; items of missing features hidden by the read filter | inbox |
| `GET /api/seen?feature=`, `POST /api/seen`, `POST /api/seen/all?feature=` | `SeeFeature` | inbox |

Every route is `RouteAccess::Feature` where a feature is named, else `RouteAccess::Handler` with
the check in the handler, and is registered only through `routes::all_routes()` and
`routes::install_all`.
