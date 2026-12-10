# Planner Rooms And Reviews

> Hosted chat rooms, turn gate, comments, reviews, settle, inbox, last seen

## Overview

Both planners run several Claude chats at once as rooms: every chat on a feature is a stored room with
its own session, and every other chat (Home, a standalone plan, a kickoff, a pressure step) is a
session that is no room. A hosted planner also keeps comments, reviews, settle snapshots and each
person's inbox as rows in the records store; a solo planner has none of those and has one local
author ([solo rooms](#rooms-on-a-solo-planner)). Product contract:
`doc/product/planner-collaboration/section_05.md`, `section_06.md`, `section_08.md` and
`doc/product/feat-planner/section_07.md`, `section_08.md`. Server code is `loom/src/plan_server/collab/`;
web code is `web/src/plan/chat/` (`room-*`), `comments/`, `reviews/` and `inbox/`.
`plan_server/review/` is the solo questions and "Send to author" feature and is unrelated.

## Module map and records

| Path under `plan_server/` | Owns |
| --- | --- |
| `collab/rooms/` | rooms: posting, addressing, the queue, the room worker, prompts, presence, restart, the room block, the viewed page (`viewed.rs`) |
| `collab/comments/` | threads, anchors, suggestions, summary placement, the anchor follower |
| `collab/reviews/` | requests, answers, staleness, the panel and the settle preview |
| `collab/inbox/` | item derivation, read state, last seen, the inbox worker |
| `collab/commits.rs`, `commits/feature.rs` | commits authored as the signed-in person |
| `collab/events.rs`, `doc_key.rs` | the event bus and the stable document key |
| `chat/scope.rs`, `hosted_publish.rs`, `room_start.rs` | chat frame scopes, the publisher thread, a room's session |
| `trace/settle_hosted.rs` | the hosted settle sequence |

Records parts (`records::schema::all_parts`), one `SchemaPart` per module, each in its `records.rs`:

- **rooms:** `chats`, `chat_messages`, `chat_turns`, `chat_prompts`, `chat_returned`, `chat_mentions`.
- **comments:** `comment_threads`, `thread_anchors`, `comments`, `suggestions`, `comment_mentions`.
- **reviews:** `review_requests`, `review_answers`, `settle_snapshots`.
- **inbox:** `inbox_reads`, `last_seen`, `seen_features`.

`comment_mentions` and `chat_mentions` are filled by SQL triggers, so any insert path feeds the
inbox. A part whose SQL changes is reset on upgrade: `records/schema.rs` hashes each part's
name and SQL, and a changed hash drops and recreates that whole part, so a release that changes
the rooms tables wipes the existing chats (no migrations, by project rule). `doc_key` is `plan:<slug>`
for a plan, across lifecycle prefixes and home moves, and `path:<rel>` otherwise; `doc_path` is the
last known repository-relative path. A rename that moves a plan between homes must change the
row's `feature` and every stored text copied from another document as well as `doc_path`
([the mistake](../mistakes/planner-rooms-and-reviews.md#a-plan-move-kept-the-old-feature-on-its-rows)).

## Rooms and the room block

- **Commands** (`ChatCommand`): `Post`, `Open`, `Close`, `List`, `Typing`, `Reclaim`, plus
  `Interrupt`, `Permission` and `AllowSessionFetches` with a `chat` id. `rooms::handle` answers
  them; hosted `Send` is refused and `Start` serves only kickoffs and standalone plans.
- **Posting.** A message is stored with its sequence number, then pushed and acknowledged with
  `Accepted { client_id, id }`. `UNIQUE (chat, author, client_id)` and, for a post that starts a
  chat, `UNIQUE (feature, started_by, start_client_id)` make Resend safe. `Post.viewed` (`wire/chat.rs`) is the document the sender has open, apart from
  `attachments`: `post/page.rs` keeps it only as a whole source document that fits the delivery
  budget beside the message and follows no slash command, and the row stores it in
  `chat_messages.viewed_json` (`set_message_viewed`). A mention
  (`post/mention.rs`) is the longest display name that follows an `@`, matched without case
  among people with a role on the feature: one bearer is mentioned whether or not the composer
  picked them, several bearers need a pick.
- **Queue.** The room owns it; the bridge gets one addressed message at a time, when the room's
  session is idle. One worker (`loom-plan-rooms`, 1 s tick) does hand-off, turn rows, item writes
  (at most every 2 s) and prompt raising. Stop, Withdraw and Reclaim run on that worker, so they
  cannot race a hand-off; `Bridge::withdraw` runs before the records write.
- **Room block** (`compose.rs`). The delivered text is a fenced `loom-room` block holding a JSON
  array of `{from, to_claude, text}` for the messages since Claude's last turn, then the addressed
  message's attachments and the viewed page when it carries one ([the viewed page](#the-viewed-page)). Authors come from the records and texts are JSON-escaped. Oldest lines
  drop first, replaced by `{"omitted": n}`; the cap is the bridge's 100,000 bytes less the
  attachment block and any offer opening (`opening.rs::OpeningBudget`). A slash command is
  delivered bare. `planning/guidance/text/common_brief.md` tells Claude only `from` names a
  speaker. `@claude` counts as a whole word (`address.rs`), and only editors and owners address Claude
  ([routing](#opening-message-routing)).
- **Prompts** (`prompts.rs::answerer`). The asker answers while their connection has the room
  open; another editor or owner in the room answers only once the asker has left. A prompt
  raised for an absent asker gets `raised_at`, which is what makes it an inbox item.
- **Scopes and lists.** A room frame's scope needs the chat's feature; `rooms::room::Membership` memoizes it (a chat's feature never changes) and evicts it on feature deletion. Bridge and event subscribers run no SQL on the emitting thread: a `RoomChanged` list refresh goes through the room worker, coalesced, and is published before the reply to the request that caused it.
- **Transcript and panel (web).** A room's transcript is `arrange` (`web/src/plan/chat/room-order.ts`): the messages by sequence, each followed by the turn tied to it, and a turn tied to no drawn message placed before the first message said after it started. The hosted panel has four views under one bar (`roomViewAtom` in `chat/room-panel-state.ts`): `chat` (the selected room), `list` (the feature's chats), `new` (a chat that does not exist yet, its guide over the box) and `session` (a session that is no room); with no chat selected the reader's choice stands, else a session shown here, else `new` for a feature with no chat and a person who may start one, else `list`. Layout and the bar: [Room panel and inbox UI](planner-room-panel-and-inbox-ui.md).
- **Presence** is per tab: a dropped person counts as gone after 30 s, typing shows for 5 s.
- **Refusal texts** reach a client only through the allowlist in `refusal.rs`; add a new
  plain-string refusal to `REFUSALS` or raise a typed error, else the sender reads
  "Could not complete the chat request.".
- **Add to chat** from a thread: `Post.threads` names thread ids; `thread_lines.rs` appends
  `"<name>": body` lines (name JSON-quoted, later lines indented) to that attachment's quote, and
  refuses a thread over the quote limit.
- **Attribution.** `TextPins::set_turn_context` is replaced at install, so a turn's versions and
  Claude's presence carry the room's chat id and asker. `chat_turns.turn_key` stores
  `<session>/<turn>`, which turn footers use after the room takes a new session.

## The turn gate

`BridgeConfig.turn_cap` (`plan.claude_turns`, default 4, read in `plan_server/chat/room_install.rs`)
sets the bridge's turn gate at `Bridge::new` (`plan_session/bridge/gate.rs` `TurnGate::new`) in both
modes; zero runs as 1. Any number of chat sessions run, with a cap on turns in progress. A slot is
taken before each paste or opening that starts a turn; the closing message and Pressure sessions take
none. Waiters are served oldest first. A slot is held while a delivery is unconfirmed or its turn is
open and freed otherwise. The cap bounds admissions: a turn Claude starts itself and a late-confirmed
delivery are counted over it (`gate.rs` `settle`). Session-level behaviour:
[Delivery](planning-session-bridge.md#delivery), [Chat model](planning-session-bridge.md#chat-model).

## Restart and stop

`chat/mod.rs::install_rooms` runs `rooms::restart::recover` in one write before the room server
subscribes and before bridge recovery, in both modes: running turns become "interrupted by a restart",
their prompts are withdrawn, messages waiting for a slot go back to queued, and every chat not ended
goes idle with no session. Nothing is delivered at start. The next addressed message launches a new
session whose opening carries the room's record (`compose.rs` `continuation`; no `--resume`, the
records are the source that survives). `recover` returns the bridge session ids it made dormant and
install passes them to `Bridge::skip_closing_write`, so those sessions are torn down. A drain
(`EndCause::Draining`) reaches the same dormant state and emits `PromptClosed`; `install_shutdown`
runs `rooms::flush` after the drain so the worker commits each closing turn; a failed first launch
also leaves the room idle. On a solo planner a holder away past the grace period (`holder_away`) and a
pressure run (`paused`) also make chats dormant, and queued messages stay stored until the chat's next
post (`finish.rs` skips `return_on_stop` for every dormant cause).

## Comment anchors and summary placement

- A thread's passages are `thread_anchors` rows: quote plus byte offsets in LF-normalised text
  against `anchor_version`, or against the live text when that is NULL. Never Yjs positions.
- `loom-plan-comments` (`comments/follow.rs`) consumes `LiveDocs::subscribe_edits` in
  `EditBatch.seq` order and moves open documents' anchors with `map_range_hunks`; a disk merge or
  a closed document's change maps with `map_range`. A removed range reads "passage removed".
  `rematch_quote` is only the fallback for an unreadable stored version, and a quote occurring
  twice is never re-attached by search.
- A summary thread anchors on the cited source passages, keeping the sentence as `summary_quote`.
  Markers are computed on read by intersecting cited ranges with open anchors
  (`comments/summary.rs`); a thread no sentence cites shows under "not in the summary".
- **Accepting a suggestion** claims `pending -> accepting`, edits with
  `LiveDocs::replace_from(path, Author::Suggestion {..}, base, range, expected, replacement)`, then
  records `accepted` and resolves the thread; a start settles rows left `accepting`. `replace_from`
  follows edits made since `base` with `map_range`, which cannot tell identical repeated lines
  apart. The version history credits the suggester for an open document; the thread's
  "accepted by" always comes from the record.

## Reviews and staleness

An answer stores a baseline version per path (`Versions::pin_current` of the document and, for a
plan, of each brief-bundle file). `reviews/state.rs` calls an approval stale when
`Versions::changed_since` is true for any baseline, errors, or when the bundle's path set differs
from the baselines. Texts are never compared, so an undone change stays stale. Request changes
never goes stale (it shows "document changed since"); its comment opens a `change_request` thread
in the same transaction. `changed_since` shares the records lock, so copy review rows out under
`Records::read` and call it after the closure returns. A viewer demotion withdraws the person's
requests (`loom-plan-reviews`).

## Settle and commit

Hosted Mark settled (owners; `trace/settle_hosted.rs`), in order:

1. capture reviewer states and the open-thread count (the settle version would make approvals stale);
2. apply the Settled line through the live document;
3. `write_now(BeforeSettle)` for the document and its brief files, refusing the settle unless
   every file is on disk;
4. `Versions::make(VersionKind::Settle { by, settled })`, which always publishes;
5. store `settle_snapshots` under that version id (`GET /api/reviews/snapshot`);
6. queue the commit ([Settle Commits](planning-trace.md#settle-commits)). `not_committed` keeps
   the version and snapshot.

Settle commits and `POST /api/feature/commit` pass `--author "<display name> <email>"` and leave
committer, hooks and signing to the checkout; a person with no email is `<id>@<public URL host>`
or `<id>@loom.invalid`. No committer identity answers "not committed: the planner's git has no
committer identity". Commit changes is owners only, lists only changed documents under the
feature's own directories, and recomputes that list at execution.

## Inbox and last seen

- Rooms, comments and reviews publish a `CollabEvent` after commit through
  `events::write_then_emit`; role and level changes come from the membership hooks.
- `loom-plan-inbox` (`inbox/subscriber.rs`) derives recipients per event, recomputes only people
  with an open connection and pushes `InboxMessage::Summary` through `push::to_person` when their
  list changed. Prompt events take a priority channel. Subscribers only enqueue: the records store
  is one non-reentrant lock.
- Items are SQL over the tables (`derive/`), grouped by kind and place; read state is one row per
  person and group key. `/api/inbox` returns the newest 200 and a total. Read items expire after
  `plan.inbox_read_days`; unread and waiting items stay. The server summary is the only summary
  rule; the client never computes one.
- Writers whose timestamps feed derivation stamp them inside their `Records::write` closure, and a
  read mark takes `now` before its derive snapshot, so an event committed in between stays unread.
- **Chat mentions.** The summary (frame and `/api/inbox`) carries `chat_mentions`: one entry per
  chat with unread mentions of the person (`inbox/chat_mentions.rs`). `Open` marks that chat's
  group read (`read::mark_chat_read`), and a mention posted while the person has the room open
  with a live connection (`room::reading`, which excludes the 30 s leave grace) is read on
  arrival. The web client feeds `chatMentionsAtom` from it (`inbox/state.ts`); the chat button
  badge, list rows and the notice follow that atom, and `chat/mention-arrival.ts` opens the chat
  for a person whose panel is idle or raises the notice.
- `chats.last_message_at` advances on a person's message and on a finished turn that holds a
  reply (`records/turns.rs::has_reply`); an asker-only turn leaves it. Late items of an ended turn
  (`set_turn_items`, `update_turn` with items) move it too.
- **Chat rows.** A `ChatRow` carries `last_message {author, by_claude, excerpt, attachment, at}`
  and, for an ended chat, `ended_by` and `ended_at`. Claude's latest reply is stored on the chat
  when its turn ends (`replied()` in `records/turns.rs`: the excerpt of the turn's last `text`
  item, replaced by a later turn or by late items of the same turn, never by an earlier turn);
  a person's latest message comes from `last_counted_message`; `views::chat` picks the later of
  the two, Claude's reply winning a tie, with one indexed message read per chat.
- A claimed pending grant's `role_log` row counts only while `role_grants` still holds that role.
- Configured superowners have no `levels` row: ask `levels::level_of_id` or `derive::superowners`.
- **Last seen.** `seen_features` marks a person's first `GET /api/seen` of a feature, which
  baselines every document; later documents count as new. `last_seen` holds a version per
  `(person, doc_key)`. The compare answer carries its `to` version id, and `POST /api/seen` sends
  it back, so an edit made while a diff loads is not marked seen.

## Interfaces and where plan names live

Plan 1 (hosted foundation) and plan 2 (live collaboration) names are tabled in
[Where the foundation's names live](planner-live-collaboration.md#where-the-foundations-names-live)
and [Interfaces for hosted rooms and reviews](planner-live-collaboration.md#interfaces-for-hosted-rooms-and-reviews).
Plan briefs under `doc/plans/planner-collaboration/briefs/` name some of them differently; the
tree has:

- `LiveDocs`, `Versions`, `EditBatch` and `LiveEvent` paths are relative to `<repo>/doc`
  (`product/f/a.md`). Records hold repository-relative paths; convert with `doc_key::live_path`.
- `Versions::changed_since(path, id)` takes a version owned by that path (else `Err`).
- `map_range_hunks` takes `text::diff::Hunk { old, new }`; `EditBatch.hunks` are `docs::HunkText`.
- `BodyKind` is in `plan_server/routes.rs`; `records::people::suggest(records, prefix, limit)`.
- `serve_hosted_with` takes no bridge host: a chat test builds the context and injects `FakeHost`.
- Web: `personColour(feature, personId, theme?)`; schema files import `z` from `@/api/zod`.

## Testing

- The rooms harness's `Tab::open` discards every frame before the snapshot, including the opener's
  own `People` frame (`collab/rooms/tests/harness.rs`): assert membership from the snapshot.
- Hosted UI sits behind lazy chunks (`RoomContent`, `HostedMargin`, `ReviewSummary`,
  `InboxPlace`): await `findBy`, and preload the module in `beforeAll` where a loaded full run
  would exceed the 1 s window.
- Journeys `rooms`, `rooms-prompts`, `comments`, `reviews`, `inbox`, `web/scripts/rooms-restart.mjs`
  and `live-load/room-run.mjs` cannot start in a stage session (read-only
  `/tmp/loom-plan-locks-<uid>`). Unmeasured limits:
  [follow-ups](../concerns/planner-rooms-and-reviews-followups.md#not-yet-run-outside-the-sandbox).

## Opening message routing

`@claude` as a whole word, a slash command and an offer opening always reach Claude (`address.rs::classify`). An untagged message from an editor or owner also reaches Claude when its sender is in conversation with Claude (`Standing::WithClaude`), Claude is available, and the text names no other `@name` (`names_someone`). `in_conversation` holds when the chat does not exist yet, or nobody else has written in it (returned and withdrawn messages ignored), or the latest standing message is the sender's own message to Claude. `post.rs::standing` reads that from the rows; while a chat wraps up it answers `AmongPeople`, so an untagged message goes to people. `authorize` also demotes `WithClaude` to `AmongPeople` while `refuse_claude` refuses (Claude unavailable on the planner), so a person alone in a chat can still post untagged; an explicit `@claude` or slash command is refused with the reason. A commenter's untagged message stays a people message, and a commenter or viewer who tags Claude is told only editors and owners can. The client mirrors the rule (`web/src/plan/chat/room-address.ts`: `inConversation`, `address`) for the composer's wording. There is no "to Claude" toggle and `Post` carries no addressed flag. The message that starts a chat reaches Claude unless it names another `@name`. Contract: `doc/product/planner-collaboration/section_05.md`, Starting a chat and Talking and addressing Claude.

## The viewed page

The document the sender has open travels as `Post.viewed`, apart from the attachments the sender chose. `viewed.rs::Carried` (`carried()` for one message) derives from the rows which message carries the page: a message carries it unless the latest earlier standing message that offered the same path has the same quote and went to the same session, or is still queued ahead of it (returned and withdrawn messages gave Claude nothing). So a session is given a page once, and again when the text changed or the session was replaced. `queue_head.rs::compose_head` appends the carried page to the delivered attachments and `views.rs` draws it as the transcript chip, so the prompt and the chips every member sees agree. Explicit attachments are always sent.

## Rooms on a solo planner

Room code runs unchanged on a solo planner; each difference is one value handed to one function.

- **Store.** `<runtime directory>/solo/records.sqlite` (`records/solo.rs`), same schema and every part
  as hosted. Rooms and chat code read `ctx.chat_records()` (`context_solo.rs`); `Records::of(ctx)`
  stays the hosted store and returns `None` solo, which keeps comments, reviews, inbox and live
  versions off without auditing callers. One shared file with the hosted store would drop hosted
  tables when opened with fewer parts. The store opens in `prepare_context` only when the runtime
  directory exists.
- **Acting person.** `collab/rooms/local.rs::actor(ctx, conn, Acts::{Read,Post,Control})` gives hosted
  `conn.person` or, solo, a synthetic local `Person` after the authoring check; `conn.person` stays
  `None` solo, because code reads a present person as "hosted". Views show the author as `Author`
  (`unrecorded_name`). Session commands outside rooms go through `chat/dispatch/acting.rs`
  (`take_authoring`, `start_outside`).
- **Holder.** Authoring covers the whole planner: the holder's browser posts, withdraws, stops, ends and
  answers prompts in every chat; other browsers read. A solo `post` takes authoring when it is free and
  gives it back if refused or if the launch fails; every other command needs the holder. On each
  non-background `BridgeEvent::Ended`, `chat/release.rs` frees the holder unless another such session is
  live or a lease is held.
- **Audience.** `rooms::address::classify` takes `Audience::{People, ClaudeOnly}`; solo is `ClaudeOnly`,
  so every message goes to Claude and no mention is stored.
- **One session outside a feature.** A `start`, `continue_kickoff` or kickoff start is refused while a
  live `Authoring` session that is no room exists; a feature's chats do not count. Hosted has no such
  limit. A `start` naming a feature or a feature's plan is refused in both modes.
- **Wire.** Every command names a `chat` or a `session`; there is no implicit pick. A `Send` naming a
  room's session is refused (rooms take posts), and a control naming neither is refused (hosted keeps its
  own earlier answers: `No feature here.`, and the operator-policy refusal for fetch hosts). A send or
  control naming an id outside the running sessions gets `NO_CHAT`, so a browser cannot name a
  background session.
- **Pressure run.** `ctx.refuse_claude()` refuses post, delivery, `start`, `send`, kickoff and offer
  starts, except a `Send` naming a live `SessionKind::Pressure` session. `Bridge::pause_authoring`
  (`bridge/pausing.rs`) orders the run against a launch: it returns the live `Authoring` ids and
  refuses new ones until `resume_authoring`; `PressureRuns::claim`/`unclaim` call both. The run ends
  all returned sessions with `EndCause::Paused` against one deadline and denies their prompts. A message
  accepted just before returns to `Queued`.
- **Records on a restart.** `InputReturned` for a room's session returns nothing to a composer (the
  room store holds it); other sessions' texts go back to the holder's tabs.
- **Restore across chats.** [Turns and shared marks](#turns-pins-and-restore).

## Turns, pins and Restore

Several turns run at once, and a turn's changes are a project-wide diff, so `files/texts.rs`
(`texts/shared.rs`) marks a path `shared` when two overlapping turns list it; Restore refuses it in both
modes and the web shows the reason in place of the button. An ending turn copies its changed paths into
each still-open concurrent turn, so eviction past the 64 kept turns drops no mark. Restore is also
refused while a turn runs, read from the bridge's open turn (`Bridge::chat_turn_open`, `turn_ending`),
because `SessionState::Ending` hides a turn still running underneath. Every path that removes a session
(`bridge/concluding.rs` included) ends the pins it opened. Telling the two writers apart needs a
`PostToolUse` event, which the bridge does not receive
([follow-ups](../concerns/planner-rooms-and-reviews-followups.md#solo-multiple-chats-open-items)).

## Wiring notes for room sessions

- `chat/room_start.rs` `prepare` records a room session's ownership before the guidance runs, because the bridge lists it live from reserve and the one-session-outside-a-feature check would count a preparing room session.
- `standing_host_grants` travels on `Step` (`Step::new(chat, rooms, grants)`) to the permission card, since `close_card` has no config in reach.
- `set_rebuilding(None)` names nothing: a rebuild is attributed to its own session.
- The solo publisher addresses queue text by `authoring().holder_browser()`, so a holder that took authoring by a room post still receives it.
