# membership-and-roles / enforce — the role check on every route, command and frame

Read `../common.md` first (hosted-core is merged: check every pinned name against the tree with
`loom map --find-all` and record drift in loom memory). Section 02 "Role permissions" and "Who sees
which features" are your contract. This is the guard every other plan relies on: hiding a control
is never the guard.

## You own

- `loom/src/plan_server/hosted/access/enforce.rs` (`AccessCheck`, `AccessDenied`, `Visible`),
  `access/frames.rs` (`FrameScope`, `scope_of`, the per-connection filter), their tests
- `loom/src/plan_server/context.rs`: `PlanContext::access()`, and the hosted filtering of `hello`
  and `checklist_of` (a `Hello` lists only visible features, standalone plans and moves; its
  `presence` drops invisible `reading` paths). No other worker edits this file.
- `loom/src/plan_server/gate.rs` (the hosted arms of `check_route`), `loom/src/plan_server/ws/hub.rs`
  (filtered broadcast), `loom/src/plan_server/ws/dispatch.rs`, `loom/src/plan_server/chat/dispatch.rs`,
  `loom/src/plan_server/review/commands.rs` (WebSocket command checks), `loom/src/plan_server/hosted/push.rs`
  (`to_members`)

## AccessCheck

```rust
pub enum AccessDenied { NotMember, RoleTooLow { needed: FeatureRole }, ReadOnlyDocument }
impl PlanContext { pub fn access(&self) -> AccessCheck<'_>; }
impl AccessCheck<'_> {
    pub fn role_of(&self, person: &Person, feature: &str) -> Option<FeatureRole>;
    pub fn require(&self, person: &Person, target: &Target, action: Action, own: bool)
        -> Result<(), AccessDenied>;
    pub fn visible(&self, person: &Person) -> Visible;
}
pub struct Visible { /* all: bool, features: BTreeSet<String> */ }
impl Visible { pub fn feature(&self, f: &str) -> bool; pub fn doc(&self, repo_rel: &Path) -> bool;
               pub fn target(&self, t: &Target) -> bool; }
```

- Solo: every call allows; `visible` is `all`. Open planner: `Owner` of every feature, `all`.
- Hosted with a provider: `role_of` reads `memberships` (the membership worker's table, pinned in
  its brief: `memberships(feature, person_id, role)`). `Target::Standalone` -> `Editor`,
  `ProjectWide` -> `Viewer` with `ReadOnlyDocument` for any action beyond reading.
  `NotMember` for a feature the person does not belong to, whether or not it exists.
- A feature whose directory is missing from the project (`DocTree::feature_names` does not list
  it) has no members as far as every call is concerned: `role_of` answers `None`, `require`
  answers `NotMember`, and `visible` leaves it out, even though its `memberships` rows are kept
  (plan Decision 10, section 02 "Deleting a feature"). The rows come back into force when the
  directory returns. This applies in the open planner too: a missing feature is not visible.
- Cache the person's role map for the duration of one request only (no cross-request cache:
  membership changes must apply at once, and 20 people need no cache).
- Mapping to HTTP: `NotMember` -> 404 `{"error":"not_found","message":"No feature here, or you are not
  a member. Ask an owner to invite you."}` (the same body the read-path worker returns for a
  missing feature, so the two cannot be told apart); `RoleTooLow` -> 403 `forbidden_role`;
  `ReadOnlyDocument` -> 403 `read_only_document`. Each refusal emits `OpEvent::Refused`. Expose
  `pub fn denied_response(denied: &AccessDenied) -> ApiResponse` and `pub const NOT_FOUND_MESSAGE:
  &str` in `enforce.rs`; the read-path and membership workers use them for every refusal.

## Gate

`check_route`'s hosted arms: `RouteAccess::Feature { action, from }` resolves the target with
`access::resolve` (an unresolvable target is 400 `bad_target`) and calls `require` with `own =
false`; `Handler` passes (the handler calls `require` itself); `Open` passes. Every handler declared
`Handler` is the read-path worker's; you write none of them.

## WebSocket commands

In hosted mode `ws::dispatch` checks every `ClientMessage` before acting: `SetName` is refused (the
provider names people); `Reading { path }` is ignored for a path the person cannot see (presence
must not leak it); `Chat(cmd)`: map each `ChatCommand` variant to the session's home feature
(`plan_session::bridge::registry::SessionRecord.feature`; a session with `.plan` set instead is a
standalone plan's, `Target::Standalone`) and an action — `Start` -> `StartChat`, `Send` ->
`AddressClaude`, `Permission` -> `AnswerOwnPrompt`, `Interrupt` -> `StopTurn`, `End` -> `EndChat`,
`Withdraw` -> `AddressClaude`, the fetch commands -> `AnswerOwnPrompt`, kickoff commands -> the
person's own kickoff only (a kickoff has no feature until it is confirmed); `Review(cmd)` ->
`ReadDocuments` for the passage's feature on `Suggest`, `EditDocuments` on `SuggestionAnswer`. A
refusal answers the existing `Refused` frame with the fixed message. Exhaustive matches, no
wildcard, so a new command cannot skip the check.

## Frames

`scope_of(&PlanMessage) -> FrameScope` with `FrameScope::{All, Feature(String), Doc(PathBuf),
Paths(Vec<PathBuf>), Person(PersonId), PerConnection}` — an exhaustive `match` over every
variant. `PerConnection` variants are rewritten per receiver by `filter_for(&Visible, &PlanMessage)
-> Option<PlanMessage>`: `Checklist` keeps the visible features, `TreeChanged` drops invisible
entries, `ConceptChanged` drops invisible pages and sources, `Presence` drops `reading` paths the
receiver cannot see, `Hello` is built filtered in `context.rs` (yours). Chat frames scope to the
session's home feature; kickoff frames to the person who started the kickoff (look it up from the
bridge's owner record); run and pressure frames to `All` (those routes are refused in hosted mode,
so the frames never fire); `SignedOut` to `Person` of the connection; the membership worker's
`MembershipChanged { feature, role }` (written in parallel; pinned as
`PlanMessage::MembershipChanged(MembershipChangedView { feature: String, role:
Option<FeatureRole> })`) to `Feature(feature)`. `PlanHub::broadcast` in hosted mode computes `Visible` once per
person per broadcast and sends each connection its filtered frame; solo broadcasts as today.
`hosted::push::to_members(ctx, feature, msg)` sends to every open connection whose person is a
member of `feature` (or every connection in an open planner).

## Contracts this worker's code must pass

`non-member-reads-nothing`, `role-table-enforced-on-routes`, `broadcast-skips-non-members`,
`chat-commands-checked`, `missing-feature-hidden-then-returns` (see the plan).

## Report

Every `PlanMessage` variant's scope, every `ChatCommand` mapping, and any variant whose scope you
were unsure of.
