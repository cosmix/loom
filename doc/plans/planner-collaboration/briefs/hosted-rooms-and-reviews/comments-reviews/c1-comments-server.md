# comments-reviews C1: threads, anchors, suggestions and the comment routes

Read `doc/plans/planner-collaboration/briefs/hosted-rooms-and-reviews/common.md` first (Records,
Wire, Routes), then the plan's D10 to D14, then every `interface-drift:`
memory; landed names win. Product contract: `doc/product/planner-collaboration/section_06.md`
(Comments, Suggested edits, Comments on summaries) and section 02's role table rows for comments.
Knowledge: `architecture/summary-store.md` (Store Layout and Ids; Engine and Rename Rewrites) and
plan 2's live-collaboration topic. Load `loom-rust`, `loom-security-audit`.

You own `loom/src/plan_server/collab/comments/**`, `loom/src/plan_server/wire/comments.rs`,
`wire/mod.rs`, `wire/message.rs`, `loom/src/plan_server/hosted/access/frames.rs`,
`loom/src/plan_server/routes.rs` and `loom/src/plan_session/attachments/**`. A1 owns reviews and
`collab/mod.rs`; you register A1's pieces in your shared files (below) without waiting for them.

CONTRIBUTING.md (anyhow context, no `unwrap` in production, `TempDir`, `#[serial]`) and CLAUDE.md
(400-line files, 50-line functions) apply.

## Registrations you make for both workers

- `wire/mod.rs`: `pub mod comments; pub mod reviews;`. `wire/message.rs`:
  `PlanMessage::Comments(CommentsMessage)` and `PlanMessage::Reviews(ReviewsMessage)`.
  `hosted/access/frames.rs`: both `scope_of` arms (`FrameScope::Feature(feature)`: every signed-in
  connection while the feature exists; nobody while it is missing).
- `routes.rs`: `routes.extend(super::collab::comments::routes())`,
  `routes.extend(super::collab::reviews::routes())` and the matching `install_all` lines, in the
  form the other modules use.

## Pinned shapes (W2 mirrors them in `web/src/plan/api/schema-comments.ts` without waiting)

```rust
pub struct ThreadView { pub id: String, pub feature: String, pub doc_key: String, pub doc_path: String,
    pub kind: ThreadKind, pub quote: Option<String>, pub start: Option<u32>, pub end: Option<u32>,
    pub placement: Placement, pub summary_id: Option<String>, pub summary_quote: Option<String>,
    pub state: ThreadState, pub resolved_by: Option<PersonView>, pub resolved_at: Option<String>,
    pub created_by: PersonView, pub created_at: String, pub comments: Vec<CommentView> }
pub struct CommentView { pub id: String, pub author: PersonView, pub body: String,
    pub mentions: Vec<String>, pub created_at: String, pub edited_at: Option<String>,
    pub deleted: bool, pub suggestion: Option<SuggestionView> }
pub struct SuggestionView { pub id: String, pub against_text: String, pub replacement: String,
    pub state: SuggestionState, pub answered_by: Option<PersonView>, pub answered_at: Option<String> }
pub struct DocCount { pub doc_key: String, pub doc_path: String, pub open: u32 }
```

Enums serialize snake_case as the record columns spell them. `start`/`end` in a view and in
request bodies are UTF-16 code unit offsets into the document's current text, converted on the
server; records keep byte offsets. `PersonView` is the rooms one in common.md. Request bodies:
`thread { feature, doc_path, kind, quote?, start?, end?, version?, summary_id?, summary_quote?,
body, suggestion?: { replacement } }`, `reply { thread, body, suggestion? }`, `edit { comment,
body }`, `delete { comment }`, `resolve { thread }`, `reopen { thread }`, `suggestion/accept { id,
confirm }`, `suggestion/reject { id }`. Accept answers `{ outcome: "applied" | "confirm" |
"removed" | "invalid", now?, then?, errors? }`.

## What to build

1. **Threads** (`threads.rs`): start (passage or document), reply, edit and delete own comment
   (delete keeps the row, shows "Comment deleted"), resolve, reopen, mentions parsed from `@name`
   against everyone who has signed in (plan 1's `people` table; a name that matches nobody stays
   plain text, and a viewer may be mentioned). `threads::reply(tx, thread, author, role, body, now) ->
   Result<ThreadState>` never reopens a resolved thread (contract). Each change commits, then
   pushes `CommentsMessage::Thread` and `Counts` through `push::to_members`, then emits
   `CollabKind::Comment`.
2. **Anchors (D11)** (`anchor.rs`): `reanchor(&Anchor, old_text, new_text) -> Placement` maps the
   range with plan 2's `live::text::position::map_range` over the diff of the two texts; a range
   whose text is gone is `PassageRemoved`; a range that grew or shrank by edits inside it follows
   the edits. Never search `new_text` for the quote. `follow.rs` subscribes to plan 2's edit stream
   (`subscribe_edits`) and moves every open thread of the edited document per `EditBatch`; on a disk
   change or open, it maps from `Versions::text_at(anchor_version)` to the current text; only when
   that text cannot be read does it call `rematch_quote`, and a quote with two matches is
   `PassageRemoved`. Plan 2's `LiveEvent::Removed { path, .. }` makes every thread of that document
   `document_removed`. A lifecycle rename keeps the `doc_key` and updates `doc_path`
   (`rekey_doc`).
3. **Summaries (D12)** (`summary.rs`): `place(sentences: &[CitedSentence], threads: &[ThreadSpan],
   origin_summary) -> SummaryPlacement` (pinned). A cited source passage is the section its
   `LinkTarget::Source` anchor names (the heading through the next heading of the same or higher
   level; empty anchor: the preamble) located in the current text; a sentence's threads are those
   whose range intersects any of its passages. Threads with `summary_id == origin` and no sentence
   are `not_in_summary`. Overview counts total the counts of the sentences they cite through
   `LinkTarget::Sentence`. A thread started from a sentence stores the cited passage (or the set
   the commenter picks) as its anchor and the sentence text as `summary_quote`.
4. **Suggestions (D14)** (`suggest.rs`): attach to a comment with `against_text` (the selected
   passage) and `replacement`. `decide_accept(current_passage, against_text, confirm)` is pinned.
   Accept: role `DecideSuggestion`; a locked plan (plan 2's lock check) refuses; `Confirm` answers
   with now/then texts for the browser's "This passage changed" dialog; `Apply` runs
   `LiveDocs::apply_as(path, Author::Suggestion { suggester, accepted_by, thread }, text)`
   (reach `LiveDocs` through `ctx.services().live()`), then records `accepted`, `answered_by` and the version. A
   plan whose result fails validation answers with the errors and accepts only with
   `confirm: true` and the browser's "Save with errors". Reject records `rejected`.
5. **Routes** (`routes.rs` in `collab/comments/`): the comment rows of common.md's Routes table,
   each `RouteAccess::Feature` with plan 1's action per common.md's mapping: start a thread
   `StartThread` (or `PostToPeople` per plan 1's row), reply and mention `StartThread`, attach a
   suggestion `AttachSuggestion`, edit and delete `EditOwnComment` with `own`, resolve
   `ResolveThread`, reopen `ResolveThread` with `own` for a commenter's own thread, accept and
   reject `DecideSuggestion`, GET `ReadComments`.
   GET returns `ThreadView`s for the document, filtered by plan 1's read filter. Bodies: JSON with
   `deny_unknown_fields`; body text at most 20,000 bytes.
6. **Thread in "Add to chat" (D13).** `DocumentAttachmentInput` and `Attachment` gain
   `#[serde(default)] thread: Vec<ThreadEntry { author: String, text: String }>`; `format.rs`
   renders the entries after the quote with the quote's own line quoting (so no entry can close the
   block), counted against the same caps. Today's attachment tests pass unedited.

## Tests

The stage's main agent writes `collab/comments/contract_tests.rs`; declare it in your `mod.rs`.
Add tests per file: every route's refusal for each role section 02 refuses; reanchor through
insert-above, edit-inside, delete-around and a whole-document rewrite; follow on an `EditBatch`;
rename keeps threads; the thread entries cannot forge the attachment block. Names
`test_<action>_<condition>`.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::collab::comments::`,
`--lib plan_session::attachments::` and `--lib plan_server::wire::` pass; clippy clean. Report the
`ThreadView`, `DocCount` and route body shapes you settled so W2 can confirm its zod mirrors them.
