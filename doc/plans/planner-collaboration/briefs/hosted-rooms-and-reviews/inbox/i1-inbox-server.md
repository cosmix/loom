# inbox I1: deriving the inbox, read state, pushes and last-seen

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first (Records,
Shared Rust interfaces, Routes), then the plan's D18 and D19, then every `interface-drift:` memory
and the memories the `chat-rooms` and `comments-reviews` stages recorded; landed names win.
Product contract: `doc/product/planner-collaboration/section_08.md` whole; its event table and
rules are the acceptance. Load `loom-rust`, `loom-database-design`, `loom-concurrency`.

You own `loom/src/plan_server/collab/inbox/**`, `loom/src/plan_server/wire/inbox.rs`,
`wire/mod.rs`, `wire/message.rs`, `loom/src/plan_server/hosted/access/frames.rs` and
`loom/src/plan_server/routes.rs`. This is the only place inbox items are derived; no other module
gains inbox code. CONTRIBUTING.md and CLAUDE.md (400 and 50 line limits) bind.

## Pinned shapes (I2 mirrors them in `web/src/plan/api/schema-inbox.ts` without waiting)

```rust
pub struct InboxItem { pub key: String, pub feature: Option<String>, pub kind: ItemKind,
    pub actor: Option<PersonId>, pub place: Place, pub count: u32, pub excerpt: String,
    pub at: String, pub unread: bool, pub waiting: Option<WaitState> }
pub enum ItemKind { Mention, Reply, ReviewRequest, ReviewAnswer, UnrequestedAnswer, RoleChange,
    LevelChange, Prompt }
pub enum Place { Thread { doc_path: String, thread: String }, Chat { chat: String, message: String },
    ReviewPanel { doc_path: String }, Room { chat: String, request: String }, Feature, People }
pub enum WaitState { Waiting, Answered, Withdrawn, AnsweredBy(PersonId), TurnStopped(PersonId), TurnEnded }
pub struct InboxItemView { #[serde(flatten)] pub item: InboxItem, pub actor_view: Option<PersonView>,
    pub feature_name: Option<String>, pub place_label: String, pub waiting_name: Option<String> }
pub enum InboxMessage { Summary { unread: u32, waiting: Vec<InboxItemView>,
    per_feature: Vec<FeatureCount> }, Changed }
pub struct FeatureCount { pub feature: String, pub unread: u32 }
```

Serde: enums `#[serde(tag = "kind", rename_all = "snake_case")]` for `Place` and `WaitState`
(`AnsweredBy`/`TurnStopped` carry `{ "person": id }`), snake_case strings for `ItemKind`.
`GET /api/inbox` answers `{ items: Vec<InboxItemView>, unread, read_period_days }`. `feature` is
`None` only for a `LevelChange` item (planner-wide; `Place::People` opens the People dialog); its
`inbox_reads` row stores the empty string as `feature`. (My call: the `feature` column stays
`NOT NULL` and listed in `feature_tables`, and no feature can be named by the empty string.)

## What to build

1. **Derivation** (`derive.rs`): `items_for(conn, person, now, read_period, in_rooms) ->
   Result<Vec<InboxItem>>` (pinned), SQL over the records:
   - Mentions: chat messages and comments whose `mentions_json` names the person.
   - Replies: comments in threads the person started or commented in, and decisions on their
     suggestions.
   - Review requests naming them; answers to requests they made (`ReviewAnswer`); answers without
     a request go to every person holding an `owner` row in plan 1's `role_grants` for the feature
     (`UnrequestedAnswer`). A superowner who holds no owner grant on the feature gets none
     (section 08), although `role_of` answers `Owner` for them; never derive this list through
     `role_of`. When the feature has no `owner` row at all, the item goes to every person in plan
     1's `levels` at level superowner instead (section 08). A group is never owner, so group grants add nobody.
   - Role changes (`RoleChange`, `Place::Feature`) from plan 1's `role_log` rows with
     `subject_kind = 'person'` and `subject` equal to the person's id: a grant and a change alike,
     the excerpt the role after it (`viewer` when lowered). `actor_id` `system` gives `actor:
     None`. Rows with `subject_kind = 'group'` reach no one, and `invitee` is never matched
     against the person (the claimed row already carries their id as `subject`).
   - Level changes (`LevelChange`, `feature: None`, `Place::People`) from plan 1's `level_log`
     rows whose `subject` is the person, the excerpt the level after it (`superowner`, `owner`, or
     `no level`). The first sign-in raise (`actor_id` `system`) raises no item. (My call: it
     happens at the person's own first sign-in and nobody else acted, so it is treated as
     their own action.)
   - Prompts: open `chat_prompts` whose asker is the person while `in_rooms(chat, person)` is false.
   - Never the person's own actions (a person lowering their own grant or stepping down gets no
     item). Every item of an existing feature stays readable to its person whatever their role
     now, since nobody loses sight of a feature (section 02); items of a missing feature are
     hidden with the feature through plan 1's read filter and return with it.
   - Group unread items of one kind in one place into one item with a count and the latest
     excerpt; the key is `<kind>:<place>` (one row in `inbox_reads` per key). Read items are kept
     for `read_period` after `read_at`; unread and waiting items stay.
   - Excerpts: plain text, at most 200 characters, cut on a character boundary.
   - Waiting states from request and prompt outcomes (`chat_prompts.answer`, `answered_by`, the
     turn's `stopped_by`).
2. **Read state** (`read.rs`): `mark(tx, person, keys, read, now)` (pinned); routes
   `POST /api/inbox/read { keys, read }` and `POST /api/inbox/read-all`; only the signed-in person's
   rows.
3. **Pushes (D18)** (`subscriber.rs`): `collab::inbox::install(ctx)` (wiring check, from
   `routes.rs`'s `install_all`) subscribes to `CollabEvents`, plan 1's role hook
   (`hosted::membership::on_change`) and level hook (`hosted::membership::levels::on_level_change`).
   The callbacks only send the event to the inbox's own worker thread over a channel; the worker
   recomputes the summary of each signed-in person with an open tab on that feature (a
   `CollabEvent`), of the subject alone (a `MembershipChange` with `RoleSubject::Person`, or a
   `LevelChange`), of nobody (a `RoleSubject::Group` change), and pushes
   `InboxMessage::Summary` through `hosted::push::to_person` to those whose unread count or
   waiting list changed. `PromptOpened` and `PromptClosed` recompute the asker first. Register the
   worker with the context's worker ownership and stop it on shutdown.
4. **Last-seen (D19)** (`seen.rs`): `start_at_first_open(tx, person, feature, docs, now)` and
   `changed(conn, person, feature, current)` (pinned). Nobody joins a feature any more (every
   signed-in person is a member of every feature), so the baseline starts the first time the
   person opens the feature: `GET /api/seen?feature=` from a person with no `last_seen` row for
   the feature first pins each document's current version with `Versions::pin_current` through
   `start_at_first_open`, then answers an empty list. `start_at_first_open` inserts only rows
   that do not exist (`INSERT OR IGNORE`), so a repeated call never moves a baseline; routes
   `GET /api/seen?feature=` (the changed doc keys and their baseline versions for the person),
   `POST /api/seen { feature, doc_path }` (pin current), `POST /api/seen/all?feature=`.
5. **Registration**: `wire/mod.rs` `pub mod inbox;`, `PlanMessage::Inbox(InboxMessage)`, its
   `scope_of` arm (`FrameScope::Direct`: sent only through `push::to_person`, never broadcast).
   In the same file, replace plan 1's `Chat(Snapshot)`/`Chat(Delta)` arm (the running chat read
   at send time) with `crate::plan_server::chat::scope::chat_scope(ctx, frame)`, which
   `chat-rooms` built and proved (contract `a-chat-frame-is-scoped-by-its-own-session`), and
   drop plan 1's comment about it (plan 1's required amendment 2), `routes.extend(super::collab::inbox::routes())`.

## Tests

The stage's main agent writes `collab/inbox/contract_tests.rs`; declare it. Add: a viewer
mentioned gets the item; `@editors` reaches no one; a person lowered to viewer in one feature
keeps that feature's earlier items; a pending grant claimed at first sign-in gives one
`RoleChange` item, with no item matched by `invitee`; a missing feature's items are hidden and
return with it; a second `GET /api/seen` keeps the first baseline; the subscriber pushes only to the changed person; a reopened item after
`mark(.., false)`. Names `test_<action>_<condition>`.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::collab::inbox::` and
`--lib plan_server::wire::` pass; clippy clean.
