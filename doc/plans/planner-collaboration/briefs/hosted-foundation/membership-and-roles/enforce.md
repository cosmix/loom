# membership-and-roles / enforce — the role check on every route, command and frame

Read `../common.md` first (hosted-core is merged: check every pinned name against the tree with
`loom map --find-all` and record drift in loom memory). Section 02 "Role permissions" and "Who sees
which features" are your contract. This is the guard every other plan relies on: hiding a control
is never the guard.

## What exists before you start

The stage's FOUNDATION step (the orchestrator) has already added, so the enforce and membership
workers compile against each other from the start:

- `pub mod membership;` in `loom/src/plan_server/hosted/mod.rs` and
  `loom/src/plan_server/hosted/membership/mod.rs` with the types pinned in `common.md`
  "Membership interfaces" (bodies the membership worker fills in);
- the `memberships` `SchemaPart` in `hosted/membership/store.rs` with the SQL pinned in
  `membership.md`, listed in `records::schema::all_parts()`;
- `PlanMessage::MembershipChanged(MembershipChangedView)` and `PlanMessage::MembersChanged {
  feature }` in `wire/message.rs`, `MembershipChangedView` in `wire/hosted.rs`, and their arms in
  `wire/tests_schema.rs`;
- every module line the contract freeze scaffolded (keep them).

Read your role data from `memberships(feature, person_id, role)` directly; the membership worker
owns the rest of that module.

## You own

New files:

- `loom/src/plan_server/hosted/access/enforce.rs`: `AccessCheck`, `AccessDenied`, `Visible`,
  `impl PlanContext { pub fn access(&self) }`, `denied_response`, `denied_text`,
  `NOT_FOUND_MESSAGE`, `gate_require`; tests in `hosted/access/enforce_tests.rs`
- `loom/src/plan_server/hosted/access/frames.rs`: `FrameScope`, `scope_of`, `filter_for`,
  `FrameFilter`; tests in `hosted/access/frames_tests.rs`
- `loom/src/plan_server/hosted/access/commands.rs`: `check_command`; tests in
  `hosted/access/commands_tests.rs`
- `loom/src/plan_server/chat/access.rs`: what a chat session belongs to and who started it
  (below)

Edited files:

- `loom/src/plan_server/hosted/access/mod.rs` (the `mod` and `pub use` lines for the new files)
- `loom/src/plan_server/hosted/push.rs` (`to_members`, `refresh_person`)
- `loom/src/plan_server/context.rs`: at most three lines, in `install_hub_hooks` (install the
  frame filter in hosted mode). The file is at 390 lines; everything else goes in the files
  above or in `context_hosted.rs`.
- `loom/src/plan_server/context_hosted.rs` (`HostedView.may_create` from
  `membership::creation::may_create` in the hosted part of `server_info`)
- `loom/src/plan_server/gate.rs` (the hosted arms of `check_route`, through `gate_require`)
- `loom/src/plan_server/ws/hub.rs` (the filtered sends and `open_frames`)
- `loom/src/plan_server/ws/dispatch.rs` (calls `check_command` first in hosted mode)
- `loom/src/plan_server/chat/dispatch.rs` (349 lines): `launch` records the starter's `PersonId`
  beside its `PublicId`; a `pub(crate) fn refuse(ctx, conn, cmd: &ChatCommand, error: String)`
  answers a refused command with `ChatFrame::Result { ok: false }` through the existing `answer`,
  its `client_id` read by a `client_id(&ChatCommand)` helper that `dispatch` also uses. Keep the
  file under 400 lines.
- `loom/src/plan_server/chat/mod.rs` (357 lines): two `ChatState` fields, `mod access;` and the
  re-exports `pub(crate) use access::{session_access, SessionAccess};` and
  `pub(crate) use drafts::starter_of;`. Every method goes in `chat/access.rs`.
- `loom/src/plan_server/chat/publish.rs` (one call: record the running chat's view on each
  `ChatDelta::Session` before broadcasting it)

Owned with no edit planned (frames from them are filtered by the hub, and suggestions are refused
before they reach them): `review/commands.rs`, `review/setup.rs` (`OpenQuestions` and the
suggestion replay), `trace/settle_queue.rs` (`SettleCommit`). Touch them
only when a test shows the hub filter cannot cover them, and say so in your report.

Never edit `router.rs`, `plan_server/mod.rs`, `shutdown.rs`, `operation/**`, `prereq.rs`,
`web_fetch/**`, `chat/fetch_cmd.rs` or `chat/tests_dispatch/fetches.rs`: stage hosted-operation
owns them in parallel.

## AccessCheck

The signatures are pinned in `common.md` "Membership interfaces"; the rules:

- Solo: every call allows; `visible` is `all`. Open planner: `Owner` of every feature, `all`.
- Hosted with a provider: `role_of_id` reads `memberships`; `role_of(person, f)` is
  `role_of_id(&person.id, f)`. `Target::Standalone` -> `Editor`; `ProjectWide` -> `Viewer`, with
  `ReadOnlyDocument` for any action beyond reading. `NotMember` for a feature the person does not
  belong to, whether or not it exists.
- A feature whose directory is missing from the project (`project.tree.feature_names()`,
  `DocTree::feature_names`, does not list it) has no members as far as every call is concerned:
  `role_of_id` answers `None`, `require` answers `NotMember`, and `visible` leaves it out, even
  though its `memberships` rows are kept (plan Decision 10, section 02 "Deleting a feature"). The
  rows come back into force when the directory returns. This holds in the open planner too.
- `require_for_id(person, owner, action, own)`: `owner` is the feature an id (thread, comment,
  version, chat) belongs to; `None`, an unknown id, answers `NotMember`, so an unknown id and an id
  of a feature the person cannot see give the same answer.
- Cache the person's role map for one request only (membership changes apply at once; 20 people
  need no cache).
- Copy names out of `ctx.project()` and drop the guard before reading `memberships`: the records
  mutex and the project lock are never held together.

Answers, fixed texts:

| Denial | HTTP (`denied_response`) | WebSocket (`denied_text`) |
| --- | --- | --- |
| `NotMember` | 404 `{"error":"not_found","message":NOT_FOUND_MESSAGE}` | `NOT_FOUND_MESSAGE` |
| `RoleTooLow` | 403 `{"error":"forbidden_role","message":"Your role in this feature does not allow this."}` | the same message |
| `ReadOnlyDocument` | 403 `{"error":"read_only_document","message":"Project-wide documents are read-only in the planner."}` | the same message |

`NOT_FOUND_MESSAGE` is "No feature here, or you are not a member. Ask an owner to invite you.",
the body the read-path worker also returns for a missing feature, so the two cannot be told apart.

## Gate

`gate.rs::check_route` reads the person from `Admitted.person` (hosted-core). Its hosted arms:
`RouteAccess::Feature { action, from }` resolves the target with `access::resolve(&from, path,
&query)` (an unresolvable target is 400 `{"error":"bad_target"}`) and calls
`gate_require(ctx, person, &target, action)`; `Handler` and `Open` pass (a `Handler` route's
handler checks itself; every one of them is the read-path or membership worker's); `SoloOnly` is
hosted-core's refusal.

```rust
// hosted/access/enforce.rs
pub(crate) fn gate_require(ctx: &PlanContext, person: &Person, target: &Target, action: Action)
    -> Result<(), ApiResponse>;   // ctx.access().require(person, target, action, false), mapped
                                  // through denied_response; emits OpEvent::Refused on a denial
```

The stage's wiring check looks for the literal `gate_require(` in `gate.rs`, so the call sits
there.

## WebSocket commands (`hosted/access/commands.rs`)

`check_command(ctx, conn, msg)` is one exhaustive match over every `ClientMessage` and every
`ChatCommand` and `ReviewCommand` variant, with no wildcard, so a new command cannot skip the
check. `ws/dispatch.rs` calls it first in hosted mode; a later plan adds its arms here.

The person is `conn.person` (hosted mode always has one). "The running chat" is
`chat::session_access(ctx, None)`; "its target" is `Feature(f)` for a session with a feature,
the plan's target for a session with a plan (`project.tree.plan(slug)`: its feature when it has
one, else `Target::Standalone`), and the starter rule below for neither.

| Command | Check |
| --- | --- |
| `SetName` | `Ok`: hosted mode ignores it (hosted-core); the provider names people |
| `Reading { path }` | a path the person cannot see is an `Err`; dispatch then records `None` for the reading and sends no frame (a refusal would confirm the path exists) |
| `Chat(Start { feature: Some(f), .. })` | `StartChat` on `Feature(f)` |
| `Chat(Start { plan: Some(slug), .. })` | `StartChat` on the plan's target |
| `Chat(Start)` with neither, offer `kickoff` | `membership::creation::may_create(ctx, person)`, else the `RoleTooLow` text |
| `Chat(Start)` with neither, offer `kickoff-small` or no offer | any signed-in person; the session is scoped to its starter |
| `Chat(Start)` with neither and any other offer | the `RoleTooLow` text |
| `Chat(Send)` | `AddressClaude` on the running chat's target; with no running chat, `StartChat` on the chat that ended last (`Bridge::last_chat_owner`), else the starter rule |
| `Chat(ConfirmKickoff { size, .. })` | the person started the running chat; `KickoffSize::Feature` also needs `may_create` (the name rules are the membership worker's, in `kickoff_cmd.rs`) |
| `Chat(SetAsideKickoff { session, .. })`, `Chat(ContinueKickoff { session, .. })` | `chat::starter_of(ctx, session)` is the person |
| `Chat(DiscardKickoff { session, delete_files, .. })` | the same, and with `delete_files` on a draft whose target is a feature document, `EditDocuments` on that feature |
| `Chat(Withdraw)` | `AddressClaude` with `own = true` on the running chat's target |
| `Chat(Permission)`, `AllowSessionFetches`, `AllowFetchHost`, `AskFetchesAgain` | `AnswerOwnPrompt` with `own = true` on the running chat's target (the "Set by your operator." refusal of `AllowFetchHost` stays in `chat/fetch_cmd.rs`) |
| `Chat(Interrupt)` | `StopTurn` on the running chat's target (every role) |
| `Chat(End)` | `EndChat` on the running chat's target |
| `Review(Suggest)`, `Review(SuggestionAnswer)` | `Err("Not available on a hosted planner.")` until plan 3 replaces this arm (plan 3 maps them to `AttachSuggestion` and `DecideSuggestion`) |

A command that needs a running chat when none runs passes the check; the existing handler answers
"no chat is running". After a role check passes, the Claude-bound commands (`Start`, `Send`,
`ConfirmKickoff`, `ContinueKickoff`) call `ctx.refuse_claude()` and answer its text: with Claude
unavailable an editor's `Send` gets "Claude is not available on this planner. Contact your
administrator.". `Interrupt`, `End`, `Permission`, the fetch answers and `Withdraw` stay allowed
(plan Decision 18). A role refusal answers `denied_text`.

Refusal frames: a chat command answers `ChatFrame::Result { client_id, ok: false, error }` through
`chat::refuse` (the web matches it by `client_id`); a review command answers
`ReviewMessage::Refused { reason }` through `send_to_conn`.

## Who started a chat (`chat/access.rs`)

`ChatState` (`chat/mod.rs`) gains two fields: the `PersonId` that started each session (written
by `launch` beside the existing `started`, kept until that session id is replaced) and the
running chat's last `SessionView` id, feature and plan (written by `chat/publish.rs` on each
`ChatDelta::Session`, which the bridge publishes at start and after `Bridge::set_owner`). In
`chat/access.rs`:

```rust
pub(crate) struct SessionAccess { pub feature: Option<String>, pub plan: Option<String>,
                                  pub starter: Option<PersonId> }
/// `None` is the running chat. The starter comes from ChatState, else the stored draft.
pub(crate) fn session_access(ctx: &PlanContext, session: Option<&str>) -> Option<SessionAccess>;
impl ChatState {
    pub(in crate::plan_server::chat) fn started_by(&self, session: &str, person: PersonId);
    pub(in crate::plan_server::chat) fn starter_person(&self, session: &str) -> Option<PersonId>;
}
```

The read-path worker's `chat::drafts::create` stores `starter_person(session)` in the draft, and
writes `pub(in crate::plan_server) fn starter_of(ctx: &PlanContext, session: &str) ->
Option<PersonId>` in `chat/drafts.rs`; you re-export it from `chat/mod.rs`.

The starter rule: a session with no feature and no plan, or whose feature has a pending creation
by its starter (`membership::creation::pending_of(ctx, feature) == starter`), is
`Person(starter)`; with no known starter its frames reach nobody.

## Frames (`hosted/access/frames.rs`)

`scope_of(ctx, msg) -> FrameScope` is an exhaustive `match`. `PerConnection` frames are rewritten
per receiver by `filter_for(ctx, &Visible, person, msg) -> Option<PlanMessage>` (`None`: nothing
left to send). Paths: read each producer to learn whether its path is repository- or
doc-relative, and compare through `Visible::doc` on the repository path.

| Variant | Scope |
| --- | --- |
| `Hello` | `PerConnection`: visible features' checklists, every standalone plan, moves only for visible paths, presence without invisible `reading` paths |
| `Presence` | `PerConnection`: `reading` paths the receiver cannot see become `None` |
| `Authoring` | `All` (hosted mode has no holder) |
| `Checklist` | `PerConnection`, as `Hello`'s lists |
| `ServerStopping` | `All` |
| `Refused` | `Direct` |
| `TreeChanged` | `PerConnection`: invisible feature entries dropped |
| `DocChanged` | `Doc(path)` |
| `Validation` | `Doc(path)` |
| `ConceptChanged` | `PerConnection`: nothing when `feature` is invisible; else invisible `pages` and `sources` dropped |
| `SummaryPanel` | `PerConnection`: invisible summary ids dropped from `running.ids`, `queue`, `waiting`, `incomplete`, `failed`, `question.ids`, `last.summaries` and `terminal_claims`; `running` dropped when none of its ids is visible |
| `SummaryQuestion` | `PerConnection`: invisible ids dropped; nothing when none is left |
| `SummaryQuestionClosed` | `All` (the question id only) |
| `SummaryTurnCost { session, .. }` | the session's scope |
| `Chat(Snapshot)`, `Chat(Delta)` | the running chat's scope, read at send time; a snapshot with no session is `All`. Exact because `chat/publish.rs::delta` records each `ChatDelta::Session` view before broadcasting, on the one thread that publishes the whole delta stream, so a delta is scoped by the Session delta before it (Decision 12); keep that order and add a comment saying plan 3's concurrent sessions must scope by session id instead |
| `Chat(Result)`, `Chat(QueueReturned)` | `Direct` |
| `Kickoff(view)` | `Person(starter of view.session)` |
| `DraftTeam(view)` | `view.session`'s scope |
| `KickoffDrafts` | `PerConnection`: only the drafts the receiver started (`starter_of`, read once per send) |
| `Review(Suggestion)`, `Review(SuggestionStatus)` | `Doc(passage path)` and `Direct`; never sent in hosted mode, since suggestions are refused |
| `Review(OpenQuestions)` | `PerConnection`: counts of invisible paths dropped |
| `Review(Refused)` | `Direct` |
| `PressureRun`, `PressureOptionsChanged`, `RunState`, `RunOutput`, `RunStrip` | `All` (their routes are refused in hosted mode, so they never fire) |
| `TraceChanged { feature }` | `Feature(feature)` |
| `SettleCommit(view)` | `Doc(view.path)` |
| `Background { session, .. }`, `Commands { session, .. }` | the session's scope |
| `SignedOut` | `Direct` |
| `MembershipChanged` | `Direct` |
| `MembersChanged { feature }` | `Feature(feature)` |

A session's scope: `session_access(ctx, Some(session))` (or `None` for the running chat), then
`Feature(f)`, the plan's document as `Doc`, or the starter rule.

### The hub

`PlanHub` never calls `ctx.access()` while holding its `conns` mutex. The hosted launch path
installs a filter object from `install_hub_hooks` (`context.rs`, guarded by `ctx.is_hosted()`):

```rust
// hosted/access/frames.rs
pub struct FrameFilter { /* Weak<PlanContext> */ }
impl FrameFilter {
    pub fn new(ctx: &Arc<PlanContext>) -> FrameFilter;
    pub fn scope_of(&self, msg: &PlanMessage) -> Option<FrameScope>;   // None once ctx is gone
    pub fn for_person(&self, person: &Person, scope: &FrameScope, msg: &PlanMessage)
        -> Option<PlanMessage>;
}
// ws/hub.rs
impl PlanHub { pub fn set_filter(&self, filter: Arc<FrameFilter>); }
```

With no filter set (solo) every send works as today. With one, `deliver` computes the scope once
per send (`filter.scope_of(msg)`, outside the lock), collects the selected connections' ids,
persons and senders under the lock, releases it, computes each person's frame once (one
`visible` per person per send), serializes each distinct result once, sends, then takes the lock
again only to unregister connections whose queue was full. A connection without a person
receives nothing. `send_to_conn` (and so `push::to_person`) delivers a `Direct` frame unfiltered;
`broadcast`, `send_to_browser`, `send_to_others` and `send_to_holder` drop a `Direct` frame and
emit `OpEvent::Note { message: "a direct frame was broadcast" }` once per send. `open_frames(conn)`
filters each hook's frames for `conn.person` the same way, `Direct` frames included as addressed
to that connection. `checklist_of` stays unfiltered (the watcher compares it before and after a
batch); filtering happens only in the hub. The stage's wiring check looks for `scope_of(` in
`ws/hub.rs`: the hub calls `filter.scope_of(msg)` there.

### Push

```rust
// hosted/push.rs
pub fn to_members(ctx: &PlanContext, feature: &str, msg: &PlanMessage);
pub fn refresh_person(ctx: &PlanContext, id: &PersonId);
```

`to_members` sends to every open connection whose person is a member of `feature` (every
connection in an open planner), through `send_to_conn`. `refresh_person` sends that person's
connections a `Checklist` (`ctx.checklist_of(&project)`, project guard dropped before filtering)
and a `TreeChanged` built from `files::current_tree_of(ctx)` (the read-path worker's), both
through `send_to_conn` so the filter rewrites them for that person. The membership worker calls
it for the subject after every committed change, after `Records::write` has returned.

## Contracts this worker's code must pass

From the plan: `non-member-reads-nothing`, `role-table-enforced-on-routes`,
`broadcast-skips-non-members`, `chat-commands-checked`, `missing-feature-hidden-then-returns`, and
the frame and command contracts the plan adds for this stage:

- `chat-commands-checked`: the viewer's refusal text equals the `RoleTooLow` message above; an
  editor's `Start` on the same server fails for a different reason; with a recording host
  (`chat::install_with`) `start_session` is never called for the viewer.
- `claude-absent-keeps-saves`: with Claude unavailable, an editor's `Send` is refused with the
  banner text, and the same editor's `POST /api/save` succeeds.
- `settle-sends-non-member-nothing`: a settle by an owner sends a non-member no frame
  (`SettleCommit` included).
- `chat-snapshot-skips-non-member`: a non-member who connects while a chat exists in alpha
  receives no chat frame, on open or from a later `ItemAdded` delta, while alpha's owner receives
  the snapshot on open and the delta (the authorized receiver is asserted too, so a filter that
  drops every chat frame fails).
- `server-stopping-reaches-everyone`: a non-member's socket receives `server_stopping`.
- Unit tests: a `Direct` frame handed to `broadcast` reaches nobody; `require_for_id` with `None`
  and with another feature's id give the same `denied_response` bytes; `role_of_id` for an
  unknown id is `None`; `OpenQuestions` and a summary rebuild's `SummaryPanel` reach a non-member
  without alpha's paths and ids.

Use `tests::support::serve_hosted_with`, `get_as`, `post_as` (with its content type) and
`connect_ws_as`; never build identity headers by hand.

## Report

Every `PlanMessage` variant's scope, every command mapping, any variant whose scope you were
unsure of, and any file you touched that this brief does not name.
