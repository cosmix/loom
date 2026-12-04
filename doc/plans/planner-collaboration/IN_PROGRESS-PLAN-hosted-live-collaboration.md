# PLAN: Hosted live collaboration

Implements: section_04, section_04#deferred-to-planning, section_03, section_03#deferred-to-planning, section_07, section_07#deferred-to-planning

Settled: a12e9a51dd8a stub a615b1a5dca1 upstream 01dd6560ae15

## Overview

This plan (`plan/hosted-live-collaboration`) delivers what people see and do together in a
document in a hosted planner, and the history behind it: live co-editing of the Markdown files
with Claude's and git's changes merged in, presence and pointers, and an attributed version
timeline on git. It implements [section 04](../../product/planner-collaboration/section_04.md),
[section 03](../../product/planner-collaboration/section_03.md) and
[section 07](../../product/planner-collaboration/section_07.md) of the
[planner-collaboration vision](../../product/planner-collaboration/index.md), and the live-text part
of [section 09's restart rule](../../product/planner-collaboration/section_09.md#restart-and-recovery)
(at most 2 seconds of typing lost), as the metaplan's
[entry 2](index.md#2-live-collaboration-plan-hosted-live-collaborationmd) cuts them. Entry 2's
`Covers:` line names section 09's restart heading; this plan's `Implements:` line leaves it to
plan 1, which claims it, as plan 3 does for its own part of the rule. It runs after
`plan/hosted-foundation` and before `plan/hosted-rooms-and-reviews`.

A spike stage first proves on `yrs` that a change on disk merges into a document while people
type, and that an offline browser's edits merge back by three-way text merge; it leaves that
merge core in the tree. A live-documents stage then puts one `yrs` document per open document on
the tab's existing WebSocket and binds it to the editor and the rendered views. Writing and
merging, presence, then version history follow one after another, and a last stage adds the
journeys, load runs and restart run to plan 1's harness. The three run in sequence because all
three register in the same files (`live/mod.rs`, `wire/mod.rs`, `wire/message.rs`,
`wire/tests_schema.rs`, `ws/dispatch.rs`, `hosted/access/commands.rs`, `hosted/access/frames.rs`,
`routes.rs`, `api/schema.ts` and the wire fixtures), two concurrent stages must not write one file,
version history consumes the writing stage's events, and version history draws its timeline avatars
and attribution colours from presence's palette (`web/src/plan/live/palette.ts`,
`personColour`), so presence runs before it. The sequence costs wall-clock time and no tokens.

Every stage description below carries an `AMENDMENTS` block written by the pressure test of
2026-12-03. Where an amendment and `common.md` or a worker brief disagree, the amendment wins: the
stage's main agent pastes every amendment that touches a job's brief into that job's prompt, the
same way it passes `interface-drift:` memories. A second round, marked `AMENDMENTS (review
2026-12-04)` in the stages it touches, follows the first; where the two differ, the second wins.

## Goals

- Several editors, owners and Claude edit one document at once; no holder, no Save button in
  hosted mode; the file stays the only copy of the text.
- Accepted edits reach the file within about 2 seconds; no accepted edit is silently lost; a
  restart loses at most the last 2 seconds of typing.
- Presence per person, pointers anchored to text in every reading view, editor cursors, identity
  colours that stay apart, follow mode.
- A version timeline per document on hidden git refs, attributed down to the changed passage,
  with comparisons and restore.
- Non-goal: solo mode changes in any way. Its editor, Save button, drafts, hash check, merge
  view, holder, presence list and "Send to author" stay as they are and are not reused.
- Non-goal: chat rooms, comments, reviews, inbox, concurrent Claude sessions (plan 3).

## Decisions

Settled by the metaplan and recorded here as applied; not reopened.

- The live document is a `yrs` document in memory only, built from the file when the first
  person opens the document and dropped when the last one leaves. Nothing Yjs is ever stored on
  the server: no Yjs blob, no Yjs snapshot, no update log.
- Records (version attributions) are rows in plan 1's SQLite records store; positions that must
  outlive a live document are text offsets, never Yjs positions.
- Versions are commits on hidden refs under `refs/loom/versions/`, written with git plumbing and a
  private temporary index; branch commits are read into the same timeline.
- Live updates share each tab's WebSocket as binary frames multiplexed by document; the server
  stays thread-per-connection.

Technical choices made for this plan, confirmed with the user (each also marked where it is applied):

- **D1. Disk changes merge as a concurrent branch.** A change on disk is applied to a
  fork of the document taken at the last disk sync, using `yrs` snapshots, and the fork's update
  is merged into the live document. The CRDT then keeps a person's typing inside a passage Claude
  rewrote next to Claude's text, which is section 04's rule, without a hand-written merge. The
  spike proves it; if `yrs` snapshots cannot do it, the spike falls back to mapping the disk
  hunks through the edits made since the base with `live::text`, and records which one it chose.
  yrs 0.28 has no fork-at-snapshot call: the fork is a new `Doc` built with
  `Options { client_id: ClientID::new(client), offset_kind: OffsetKind::Utf16, skip_gc: true,
  ..Default::default() }` that applies `encode_state_from_snapshot(&base.snapshot)` (which
  returns `Error::Gc` unless the live document has `skip_gc`), takes the base-to-disk hunks under
  that client, and returns `encode_diff_v1(&base.snapshot.state_map)` for the live document.
  `client` is a fresh random value below 2^53 for every call, never reused (a reused id restarts
  its clock at 0 on the next fork and collides with blocks already merged; `ClientID::new`
  debug-asserts the 53-bit bound). Never `Doc::with_client_id`, which builds byte offsets.
  `skip_gc` keeps every deleted block for the document's open lifetime; when a document's encoded
  state passes 16 MiB and no update arrived for 60 s, the server writes it, drops it and rebuilds it
  from the file under a new incarnation, and tabs rejoin through D3. The load run reports the
  largest encoded state it saw.
- **D2. Writes every 2 seconds while typing continues.** Section 04 asks for at least
  every 10 seconds; writing at most 2 seconds after the first unwritten edit is what lets a crash
  lose at most 2 seconds of typing, section 09's restart rule, without any server-side copy of the
  text other than the file. Write safety, settled here because no contract would catch a slip:
  - Under the entry lock the writer takes the text and a `Base::capture` of the document
    together, releases the lock, and writes. After `write_text` returns Ok it installs that `Base`
    as the entry's base unless a disk merge replaced the base meanwhile (a base generation counter
    on the entry); on failure the old base stays. Without this, the next outside change is diffed
    from the open-time base and re-inserts the person's already-written edits.
  - Before each write the writer hashes the file. When the hash differs from the entry's
    last-synced hash (a Claude or git change the 1 s watcher has not delivered yet), it does not
    write: it runs the disk merge for that path on the writer thread (`DiskMerger::merge_now`, the
    same code as a batch) and then writes the merged text. The window between the hash check and
    the rename is accepted and commented in the code.
  - Only the writer thread writes a live document's file: `write_now`, `write_feature`, the
    shutdown step and last close enqueue on it and wait, so two writes to one path never race.
  - `WriteScheduler::written(path, outcome, taken_at)` clears only edits made at or before
    `taken_at`; an edit made while a write was in flight keeps the path due.
  - A removed or renamed file's entry is cleared from the scheduler (`WriteScheduler::forget`),
    so the writer never recreates a file removed or renamed outside the editor. A rename is a
    removal of the old path (section 04): its editor turns read-only with the last text, and
    nothing live moves to the new path.
  - The last close of a document whose write fails does not drop the entry: it stays in the
    registry with no subscribers, still dirty, still merging disk changes, and the writer retries
    it; it is dropped after a successful write. A reopen joins it (same incarnation).
  - Each write converts to the line-break style the file has on disk at write time, so a change
    that only converts line endings on disk is kept (the watcher's normalised hash never reports
    it).
  - The pre-turn write (`TurnPins::before_turn`) waits at most 2 s. On timeout or failure the
    message is delivered anyway, the write continues on the writer thread and the documents show
    "Saving…" or "Can't write to disk"; a delivery is never refused or postponed. No accepted edit
    is lost when Claude then writes the file: the disk merge applies Claude's change as a
    concurrent branch from the last synced base (D1), so the unwritten edits stay. `write_now` and
    `write_feature` return `WriteOutcome::Failed { reason: "timed out" }` at their 2 s bound. The
    bridge driver thread ticks every session, so this bound is also the longest a delivery can
    stall the other chats; plan 3 revisits it when several sessions run at once.
- **D3. Offline edits come back as text.** A tab that kept its Yjs document and finds
  the same incarnation resumes with y-sync; a reloaded tab, or one returning to a rebuilt
  document, sends the text it last synced and its current text, and the server merges them by
  three-way text merge, as the metaplan decided. The browser keeps both texts in IndexedDB, which
  is plain text in the person's own browser, not Yjs persistence. Each draft is keyed by project,
  person, path and a random per-tab `draft_id`, so two tabs or two people in one browser never
  overwrite or replay each other's draft; the base advances only on the server's `Ack` (D12); a
  draft is deleted only after the return route answers, and the route is idempotent by
  `draft_id`: the server records each applied `draft_id` with its result in a records-store
  table (`live_offline_receipts`, pruned after 7 days), so a retry after a lost response or a
  restart answers the stored result and applies nothing twice. The merge reads the live text,
  runs `merge3` and applies the result in one entry-locked step (`LiveDocs::merge_offline`), so
  a keystroke accepted meanwhile is never turned into a deletion; for a closed document it holds
  the path's registry slot while it reads, merges and writes. The merged text is checked for
  UTF-8 size, discovery, lock and the person's edit right before anything is applied.
- **D4. Authorship is a run-length span list.** The server tracks, for each open
  document, which author last wrote each run of characters; each version stores that list in
  SQLite. A comparison then colours each changed passage by its last writer with one diff,
  whatever the number of versions between the two sides, which meets the 2-second comparison
  target on a long history. A passage carries a range on both sides (`before` in the `from`
  text, `after` in the `to` text, UTF-8 byte offsets into LF text) and a stable `block` index in
  the comparison; a pure deletion has an empty `after` range and `author: None`, shown as
  removed between the two versions with the contributors of the versions in between; a branch
  commit's passages name `Author::Repository` and carry the commit's git author name in
  `git_author`.
- **D5. One hidden ref per feature, one commit per document version.** Refs
  `refs/loom/versions/features/<feature>` and, for standalone plans and their briefs,
  `refs/loom/versions/plans/<plan-slug>`; each commit's tree holds the feature's documents as the
  previous version left them with one path changed, built in a private index seeded from the
  previous version commit, so blobs are shared with the branch. The timeline is read from SQLite
  rows keyed by commit id, never by walking the ref, which keeps the first page under 1 second.
  The key is the plan's slug (`DocKind::Plan`/`DocKind::Brief` carry it), never the file stem,
  which changes with the `IN_PROGRESS-`/`DONE-` prefix and would orphan the ref. The scope of a
  document is `live::versions::scope_of(project, rel) -> Option<Scope { Feature(String) |
  Plan(String) }>`: `DocKind::feature()` for vision, product sections, metaplan, product notes and
  feature plans; a brief through `project.tree.plan(slug)` (its plan's feature, else the plan's
  slug); run reviews, knowledge files, orphan briefs and other files get `None` and no versions.
  Blobs are written with `git hash-object -w --no-filters -- <tempfile>` (the runner has no stdin
  path; `--no-filters` keeps `.gitattributes` from altering bytes) and commits with unsigned
  `commit-tree` plus `update-ref <ref> <new> <old>`, all under `GIT_INDEX_FILE` in a private temp
  directory. A startup pass (`Versions::reindex_refs`, hosted only) inserts rows for hidden-ref
  commits the records file has none for, one span naming the version's author, so a fresh records
  file (a schema-hash change starts one) or a history built with `git fast-import` still shows its
  timeline. Publication order is fixed: blob and commit, then `update-ref`, then the SQLite row;
  a kill between the ref and the row leaves a commit the next startup's reindex rows (with one
  span naming the commit's author), and a row never exists without its published ref. Every
  successful write of a document makes a version (section 07: every saved state is
  recoverable): an interval or Ctrl-S write is an `Edit { cause: Interval }` checkpoint, and the
  timeline groups the checkpoints of one burst under the pause version that ends it, expandable.
  A version id given to any history route must belong to that document's history (its version
  rows, followed through `Moved` re-keys, or a commit on the checked-out branch that touches the
  path); any other id answers 404 and reads no blob.
- **D6. Pointers are compact binary frames, cursors use y-codemirror's awareness.** Reading-view
  pointers and selections travel as a few bytes per update, identity stamped by the server;
  editor cursors use the per-document awareness that `y-codemirror.next` already speaks, with the
  server rewriting identity fields. This is the minimal-payload constraint of section 03.
- **D7. The planning WebSocket polls every 20 ms.** Today's loop reads with a 250 ms
  timeout and only then sends queued frames, so a frame can wait 250 ms, more than the 200 ms
  target alone. 20 ms keeps the thread-per-connection model.
- **D8. Load runs use protocol-level clients.** The 20-person and 10-editor runs drive
  the WebSocket with `yjs` from a script behind plan 1's identity proxy rather than 20 browsers,
  which a CI runner cannot host; journeys use real browsers.
- **D9. Workers run on Codex; Claude orchestrates, reviews and verifies.** The operator chose to
  put as much of the implementation as possible on Codex `gpt-6.2-astra` and `gpt-6.2-sol`, at
  effort `xhigh`. Every implementation stage (live-spike through live-quality-runs) lists
  `implementers: ["claude", "codex"]`, and each of their descriptions carries the rules as its
  `LANES` line. integration-verify never uses Codex: it lists `implementers: ["claude"]`, and its
  fixes run on Claude agents only (its own `LANES` line gives that chain).
  - Units where a wrong design is expensive and tests may not catch it run on `gpt-6.2-astra`: the
    yrs merge core (live-spike W2), the transport and the LiveDocs registry (live-documents W1 and
    W2), the writer and the disk merge (live-writing W1 and W2) and the version store
    (live-versions W1). Every other unit, the fixture script included, runs on `gpt-6.2-sol`.
  - The stage's main agent (Claude) keeps the interface check, `cargo add` / `bun add`, splits
    each unit into Codex jobs, and runs every test, `cargo fmt`, `oxfmt`, the journeys and the
    quality runs, because Codex workers compile only.
  - A job is one concern of about four file changes, taken from the brief in its order, with the
    brief and `common.md` passed by absolute path. A unit's next job starts when its previous one
    returns, and at most six Codex jobs run at once (the measured fan-out limit). A job that times
    out is re-split against the partial tree, never sent again as it was.
  - Before each job the main agent adds every `interface-drift:` memory that touches its brief to
    the job prompt; the landed name wins over the brief's.
  - Fix chain for a failing test or a review finding: a `gpt-6.2-sol` job with the output
    (`gpt-6.2-astra` first for a security, concurrency or data-loss finding); a second failure, or
    a finding still open after one fix, goes to `gpt-6.2-astra` with both attempts; then
    `loom-senior-software-engineer` at effort high; then `loom-advisor`.
  - Claude keeps judgement: the contract session writes the contract tests, every review round is
    `loom-code-reviewer` on opus, integration-verify and every fix it makes stay on Claude, and
    knowledge-distill stays a single Claude agent.
  - This decision overrides the generated signal's Codex section where they differ in the
    implementation stages (it routes architecture to opus and keeps failing-test convergence with
    Claude).
- **D10. A live document is LF-normalised.** CodeMirror counts any line break as one position and
  `Y.Text` counts `\r\n` as two, so a CRLF file bound through `y-codemirror.next` shifts every
  offset after the first break. Opening a document and `merge_disk` convert `\r\n` and lone `\r`
  to `\n` before `new_doc`/`merge_disk`; the break style is detected by the rule
  `web/src/plan/editor/line-break.ts` uses (all CRLF, all CR, else LF) from the file's bytes on
  disk at each write, and `disk_io::write_text` applies it (D2), so a disk change that only
  converts line endings survives the next write; own-write hashes are taken over the bytes
  written, and the entry's base advances only to the text of exactly those bytes. Every offset
  the live document, the editor, pointers and versions exchange is into this LF text.
- **D11. Threads, lock order and event delivery.**
  - Threads, each spawned in `live::install` in hosted mode only and registered with
    `ctx.own_worker(name, handle, Some(stop))` (the pattern at `chat/mod.rs`); `for_tests`
    constructors spawn none:
    `loom-plan-live-write` (200 ms tick; its stop flag is set by `stop_workers`, after plan 1's
    FinishTurns step; its last loop writes every dirty document), `loom-plan-live-disk` (receives
    watcher batches; reads, waits up to 1 s for attribution, merges), `loom-plan-versions` (makes
    versions from queued requests; at stop it drains its queue, so the shutdown write's version is
    kept),
    `loom-plan-live-presence` (100 ms `tick()` and the coalesced presence push).
  - `DiskMerger::on_batch` and every `LiveEvents` subscriber only enqueue to their own thread and
    return; nothing waits or does disk or git work on the watcher thread or an emitting thread.
  - Lock order: LiveDocs registry, then one entry. No other planning-server lock is taken inside
    an entry lock, and no `ctx.project()` read guard is held across git or disk work (the watcher's
    `project_mut` waits on it). Hub sends, file I/O, git, `LiveEvents::emit` and `subscribe_edits`
    callbacks run with every LiveDocs lock released, so a listener may call `LiveDocs` read
    methods.
  - yrs `transact()`/`transact_mut()` block until the document's lock is free: never hold a
    transaction across a call that opens another; server handlers use `try_transact_mut` and treat
    `Err` as busy.
  - Every inbound sync update, state vector and awareness update is decoded and applied inside
    `std::panic::catch_unwind` (yrs debug-asserts client ids below 2^53 on wire data); a panic
    answers `Refused`, and the entry is dropped and rebuilt from the file.
  - Versions copies `(text, spans)` from `LiveDocs` when the event fires (TurnStarted, TurnEnded,
    LastClose; the other events carry their text) and queues `make_from(path, kind, text, spans)`,
    so a version holds the text of its moment, not of when the queue reached it.
- **D12. Wire shapes.**
  - Control frames: `LiveMessage` is `#[serde(tag = "event", rename_all = "snake_case")]` and
    `LiveCommand` is `#[serde(tag = "command", rename_all = "snake_case")]` inside
    `PlanMessage::Live` / `ClientMessage::Live` (the outer enums are tagged `type`), so the
    opened reply is `{"type":"live","event":"opened","path":..,"channel":..,"incarnation":..,
    "editable":..}`; `LiveWriting*` and `LivePresence*` follow the same scheme. The name
    `live_opened` appears nowhere.
  - Paths on the wire are doc-relative (`product/f/a.md`), as every HTTP `path=` query is: the
    server runs `check_relpath_syntax`, refuses a symlinked component, requires
    `files::doc::discovered`, refuses a file over `MAX_EDIT_BYTES` and reads through `read_doc`;
    plan 1's `Target::of_doc` takes the repository-relative `doc/<rel>`.
  - Binary kind 0 payload is a y-protocols sync message, which is yrs `SyncMessage::encode_v1`
    without the outer `Message::Sync` tag; kind 1 payload is `AwarenessUpdate::encode_v1`
    unwrapped (`encodeAwarenessUpdate` on the web). `yrs::sync::Message` is never used for these
    frames. Kinds 2 and 3 travel on channel 0, which the server never assigns to a document.
    Pointer offsets, selection ends and view anchors are UTF-16 code-unit indices into the live
    text, relayed uninterpreted.
  - Channel numbers are per connection, so one document has different channels at different
    tabs. A kind 0 or 1 frame fanned out to several connections is encoded per recipient
    channel: LiveDocs groups the recipients by their channel for that path and queues one frame
    per group through `PlanHub::send_binary_to_conns`; a frame is never encoded once with the
    sender's channel and sent to everyone. Kinds 2 and 3 travel on channel 0 and share one
    encoding. A pointer's `anchor_id` is rewritten by the server from the sender's per-connection
    id to a per-feature id from an intern table of anchor keys; the server pushes
    `LivePresence::Anchors { feature, anchors: [(id, key)] }` to a receiver before the first
    frame that uses a new id, and the whole table when a connection joins the feature.
  - Size: a hosted planner accepts binary frames up to `2 * files::doc::MAX_EDIT_BYTES` (a large
    paste or reconnect delta for a 1 MiB document); text frames keep `MAX_INBOUND_BYTES` (256
    KiB). An update that takes the live text past `MAX_EDIT_BYTES` UTF-8 bytes is reverted in the
    same entry lock by a server-client delete of that transaction's inserted ranges, and the
    sender gets `EditRefused { reason: "too_large" }`.
  - Refusal: a refused update (role, lock, size) is never repaired with a sync step 2 into the
    sender's optimistic document, which Yjs merges and cannot undo. The sender's provider drops
    that path's `Y.Doc`, its pending updates and its undo stack, reopens the document and
    rebinds the editor to the new handle (the incarnation-change path of B11). An inbound sync
    step 2 carries updates and passes the same role, lock and size checks as an update.
  - Receipt: after applying updates from a channel, the server sends that connection
    `LiveMessage::Ack { channel, state_vector }` (coalesced, at most one per second per channel).
    The tab advances its offline base (D3) only to text whose own client clock the acknowledged
    state vector covers; reaching `synced` or sending on the socket is no receipt.
  - Awareness: the server binds each channel to the one awareness client id its tab announces
    first, drops entries (nulls included) for any other id, keeps only the `user` and `cursor`
    keys, checks `cursor` is `{ anchor, head }` relative-position JSON, caps a state at 2 KiB, and
    writes `user` as `{ id, name, colourIndex, color: "var(--live-colour-N)", colorLight:
    "color-mix(in oklch, var(--live-colour-N) 25%, transparent)" }`, the fields
    `y-codemirror.next` paints inline. A disconnected connection's awareness entry stays, marked
    away and drawn dimmed, until the person's presence entry goes (section 04).
  - New fixtures are kebab-case (`live-opened.json`, `live-notice.json`, `live-presence.json`,
    `history.json`) under both `loom/src/plan_server/wire/fixtures/` and
    `web/src/plan/api/fixtures/`, each parsed by a Rust round-trip test in a new
    `wire/tests_<area>.rs` file (never in `wire/message.rs`, at 353 of 400 lines) and by a web
    schema test.
- **D13. Plan 1 obligations this plan takes up.** Every new `ClientMessage` variant gets an arm in
  `hosted::access::commands::check_command` (Live Open: `ReadDocuments` on its document; Close:
  allowed; LiveWriting WriteNow: `EditDocuments` on the channel's document; LivePresence:
  `SeePresence` on its feature; a refusal answers `denied_text`), and every new variant gets its
  arm in `wire/tests_schema.rs` (`assert_exhaustive`, `all_client_messages`). `scope_of(ctx, msg)`
  arms use `FrameScope::Direct` for one-connection frames (delivered with `hub.send_to_conn` per
  subscriber, never broadcast) and `FrameScope::Feature(feature)` for presence lists. Hosted
  `POST /api/save` keeps its hash check and goes through `LiveDocs::save_as(path, author,
  expected_hash, text)`, which checks the hash and applies the text in one entry-locked step when
  the document is open live, and, when it is closed, holds that path's registry slot (a first
  open waits) while it re-reads, checks and writes the file, so a save never passes a stale hash
  against an unwritten keystroke or lands as an unattributed outside change; the turn-restore
  caller in `review/turn_routes.rs` reaches the same path through `save_document`. Every
  new GET route answers a non-error for a viewer called with only `feature=` and `path=` (plan 1's
  `viewer-reads-every-feature` calls each GET route that way): `/api/history/compare` without
  `from` compares the latest version with now, and `/api/history/restore-preview` without
  `version` previews the latest. Plan 1's journeys that click Save (`journey-claude-absent.mjs`,
  `journey-roles.mjs`) wait for the status line's "Saved" instead.

## Deferred points

How the deferred items of the vision and of sections 03, 04 and 07 are applied:

| Item | Where it comes from | Applied as |
| --- | --- | --- |
| Not everything can be stored in Yjs blobs | vision, section 04, section 07 | Nothing Yjs is stored: live documents exist only in memory and are rebuilt from the file; records are SQLite rows; versions are git commits (Decisions, D4, D5) |
| vnkt's Yjs-with-database mechanics need discussing before copying | vision, section 03, section 04 | Discussed in the metaplan and not copied; vnkt's awareness framing, pointer interpolation and follow mode are copied as patterns and re-anchored to text (stage `live-presence`) |
| Version history piggybacks on git | vision, section 07 | Hidden refs under `refs/loom/versions/` plus branch commits read into the timeline (stage `live-versions`, D5) |
| aurora-ui and vnkt parts may be copied | section 03 | Not copied: the repository holds only a partial aurora-ui copy (`web/src/aurora-ui/`: feedback, shared, theme; no palette helper or user menu) and no vnkt code, and a stage worker cannot read outside its worktree. The palette, avatar, interpolation and follow behaviour are specified in stage `live-presence`'s brief and AMENDMENTS instead |
| Colour by a hash of the stable id with a minimum HSB distance | section 03 | Server-assigned colour per visit: hash of the person's stable id into a palette of 24 entries (index 0 Claude's), and the next palette entry far enough from everyone present when the hashed one is too close; past 23 people present, the least-used entry (stage `live-presence`, C9) |
| Pointer, cursor and selection updates carry the minimum payload | section 03 | D6 |
| No Yjs persistence; existing collaboration code is broken and need not be preserved | section 04 | Hosted mode does not use the solo holder (`authoring.rs`), solo presence (`presence.rs`), the hash-checked save or "Send to author"; they stay as they are for solo mode and nothing here builds on them |

## Interfaces with the other plans

From plan 1 (`plan/hosted-foundation`): the hosted flag, the person on every request and
WebSocket, the per-feature role check (this plan adds its actions), the read filter that hides
missing features (history and comparison routes use it; every signed-in person is at least a
viewer of every existing feature, section 02), the event push (role changes reach open editors), the
records store (version tables), the SIGTERM step that writes pending text (this plan connects
it), the feature clearing hook (hidden refs and version rows go when a new feature takes a missing feature's name) and the hosted
test harness. Their names, agreed with plan 1's author, are listed in
`doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`; the first step of
the first stage checks them against the landed code. Corrections to that table, from plan 1's
stage YAML: `scope_of(ctx: &PlanContext, msg: &PlanMessage)`; `post_as(server, person, path,
content_type, body)`; `ConnCtx` lives in `loom/src/plan_server/ids.rs` (there is no `ws/ids.rs`);
`Hosted.config` is `Arc<HostedConfig>`; `AccessDenied` also has `ReadOnlyDocument` (project-wide
documents refuse `EditDocuments` with it, so their `editable` is false); `TargetFrom` also has
`RepoDocQuery`, and plan 1's routes test refuses any new `Open` route; a write failure goes to the
operator log as `OpEvent::Warning { message: "live write failed: <path>: <reason>" }`; protocol
clients sign in through the harness's `cookieFor`, `origin`, `plannerUrl` and `fetchAs` (plan 1's
proxy strips identity headers a client sends). Plan 1 obligations this plan takes up are D13.

Plan 1 contracts and suites this plan's edits can turn red, run by the stage that touches their
files: `plan_server::hosted::` and `plan_server::tests::hosted_` (frame scopes, stale leases, doc
changes reaching viewers, `viewer-reads-every-feature`, `role-table-enforced-on-routes`), and the
web contracts under `src/plan/members` and `src/plan/hosted`.

For plan 3 (`plan/hosted-rooms-and-reviews`): live documents, the pre-turn write
(`TurnPins::before_turn`), Claude-edit attribution, position mapping
(`live::text::position`), the edit stream (`LiveDocs::subscribe_edits`), planner-on-behalf writes
(`LiveDocs::apply_as`, and `LiveDocs::replace_as` for a range checked against its expected text), the pre-settle and pre-commit writes (`LiveDocs::write_now`), the
accepted-suggestion author (`Author::Suggestion`), presence colours (`PresenceRegistry::colour_of`,
`personColour`) and versions (`Versions::make`, `pin_current`, `turn_range`, `text_at`, `latest`,
`changed_since`, the compare route). Plan 2 builds these
for today's single chat; plan 3 makes them hold several concurrent sessions.

Seams plan 3 needs that this plan builds (each named in the AMENDMENTS of the stage that builds
it):

- `live::Live { pub docs: Arc<LiveDocs>, pub events: Arc<LiveEvents>, pub versions:
  OnceLock<Arc<Versions>>, pub presence: OnceLock<Arc<PresenceRegistry>> }`, read with
  `ctx.services().live()`; live-presence and live-versions set their slot at install.
- `LiveDocs::subscribe_edits(&self, f: Box<dyn Fn(&EditBatch) + Send + Sync>) -> SubId` for every
  path, surviving an entry's drop and rebuild, plus `unsubscribe(SubId)`; `frame` and `apply_as`
  both call it. A disk merge into an open document surfaces only as `BeforeMerge { text }` then
  `Merged { text }` events, never as an `EditBatch`.
- `live::text::position::map_range_hunks(hunks: &[Hunk], range: Range<usize>) -> MappedRange` (a
  delta shift, `Removed` when the range lies inside a deleted hunk); `rematch_quote` returns `None`
  when the quote, or its best word run, occurs more than once.
- `EditBatch { path, seq: u64, author, hunks: Vec<HunkText>, before_len, after_len }` with
  `HunkText { old: Range<usize>, new: Range<usize>, removed: String, inserted: String }`: `seq`
  is per path, assigned under the entry lock, and listeners are called in `seq` order per path;
  each hunk carries the text it replaced and the text it inserted, so a listener maps an anchor
  with `live::text::position::map_range_batch(batch: &EditBatch, range: Range<usize>) ->
  MappedRange`, which shifts across untouched hunks and runs `map_range(removed, inserted, ..)`
  inside a replacement (matching words, the section 04 rule) without reading the live text later.
  Two equal-length replacements with different words map differently.
- `LiveDocs::replace_as(path, author, range, expected: &str, replacement: &str) ->
  Result<Option<EditBatch>>` under the entry lock (`None` when the live text at `range` is no
  longer `expected`; a closed document is read and written as `apply_as` does), for plan 3's
  Accept and settle edit; `LiveDocs::merge_offline` and `LiveDocs::save_as` (D3, D13) are the
  other revision-safe mutations. `write_now(path, WriteReason) -> Result<WriteOutcome>` with
  `WriteReason::{BeforeSettle, BeforeCommit}` and `WriteOutcome::{Written { hash }, Unchanged,
  NotOpen, Failed { reason }}`; `merge_from_disk` never calls `subscribe_edits` listeners.
- A discovered document nobody has open that changes on disk, brief files included, gets a
  version: the disk merger emits `Merged` with one span naming the author (TurnFiles' Claude
  turn, else `Repository`); when that document has no version yet, it first makes an
  `Edit { cause: BeforeMerge }` baseline from the TextStore's text before the change.
- `apply_as` changes the live document when it is open and writes the file only when it is
  closed; a caller that needs the file (plan 3's settle and commit) calls `write_now` after it.
  `Versions::make` versions the live text when the document is open, else the file.
- `LiveEvent::Removed` fires for a discovered file removed whether or not it is open (a closed
  file's `last_text` is `TextStore::current` read before the store drops it).
- `LiveEvent::TurnStarted { turn, chat, asker, feature }`; chat and asker come from
  `TextPins::set_turn_context(Box<dyn Fn(&str) -> (String, Option<PersonId>) + Send + Sync>)`,
  default `(session id, None)`, which plan 3's room server replaces.
- Claude's presence entry is counted per running turn key: present while any turn of the feature
  runs, removed when the last one ends.
- `Versions::pin_current(path, by)` returns `latest(path)` when the current text hashes to the
  last version's hash, else makes an `Edit { cause: Pause }` version from `LiveDocs` spans; `by` is
  never a contributor. `turn_range(turn, path)` reads a durable `version_turns(turn, path,
  start_id, end_id)` row: the start is the turn's `TurnStart` version, else the newest version
  made before the turn started (an unchanged endpoint is reused, never remade), else the
  baseline the disk merger made before the turn's first change to an unopened document; the row
  survives a restart. `latest(path)` and `changed_since(path, id)` see hidden-ref versions and
  branch commits touching the path. `text_at` reads the path stored in the version row.
  For a closed document, a new version's spans carry the previous version's spans through
  `text::diff::hunks(prev, text)`, with only inserted runs taking the new author.
- `PresenceAvatar({ feature, personId, name, avatar, size })` exported from
  `web/src/plan/live/presence-bar.tsx`; `personColour(feature, personId, theme?)` hashes with
  FNV-1a 32-bit over the person id, the same function as Rust's `colours::hash_index`, so an absent
  person gets the server's colour.
- `VersionView { id, kind: "edit" | "claude_turn" | "settle" | "restore" | "repository_change" |
  "commit", made_at, people, chat, added, removed, settled }`, pinned in the live-versions W2
  brief's wire file `wire/history.rs`.
- `web/scripts/live-load/client.mjs` exports `connect({ url, origin, cookie }) -> { sendJson(obj),
  onJson(fn), sendBinary(bytes), onBinary(fn), openDoc(path), close() }`, which plan 3's room
  runs reuse.
- `from=settled` in the compare route resolves through `trace::version_route`'s holding-commit
  logic (the branch commit that introduced the current `Settled:` line); plan 3's Mark settled
  adds `Settle` versions.

Plan 3's five required sibling-plan amendments (its Interfaces section: `replace_as`,
`EditBatch.seq`, `changed_since`/`latest`, `WriteReason`/`WriteOutcome` with merge events, and
versions of unopened documents) are built here: live-documents B16 and B17, live-writing E15,
live-versions F14.

**Required sibling-plan amendment (blocking for plan 3's `comments-reviews`):** plan 3's
`comments/anchor.rs` and `follow.rs` must move an open thread per `EditBatch` with
`map_range_batch(&batch, range)`, never `map_range` over a text read after the batch (a later
edit may already be in it) and never `map_range_hunks` alone (it cannot match words inside a
replacement); `reanchor(&Anchor, old_text, new_text)` stays for version-to-current mapping, whose
texts are immutable. `Passage.range` is replaced by `before` and `after` ranges and `author`
becomes `Option<Author>` (D4); plan 3's readers of a `Comparison` use `after`. Plan 3's
`common.md` rows "Live documents", "Position mapping" and "Versions" change accordingly before its
`comments-reviews` stage runs; until then its STEP 1 files `loom stage block` naming this note.

## Execution Diagram

```mermaid
graph LR
    live-spike --> live-documents
    live-documents --> live-writing
    live-writing --> live-presence
    live-presence --> live-versions
    live-versions --> live-quality-runs
    live-quality-runs --> integration-verify
    integration-verify --> knowledge-distill
```

No knowledge-bootstrap: the planner's tier-1 and tier-2 knowledge (`architecture/plan-server.md`,
`architecture/planner-web-shell.md`, `architecture/planning-session-bridge.md`) already describes
the code this plan changes, and plan 1's knowledge-distill will have recorded its own interfaces.

## Stages

Every stage runs from the repository root (`working_dir: "."`); Rust goes through
`--manifest-path loom/Cargo.toml` and web commands through `cd web`. The acceptance commands that run
`plan_server::` tests and the full suite carry `LOOM_TEST_REQUIRE_SANDBOX_FREE=1`: the server
contracts use plan 1's loopback helpers, which skip where loopback is denied, and
`process::sandbox_probe` panics instead under that variable, so a denied run fails and is
disputed (CLAUDE.md Rule 13) instead of passing without running. Worker briefs live under
`doc/plans/planner-collaboration/briefs/hosted-live-collaboration/<stage-id>/`, and every worker
reads `common.md` there first.

### 1. live-spike

Implements (stage:live-spike): section_04

Proves the merge core before anything is built on it, and keeps it. Stage necessity: Q3, every
later stage builds on the disk merge and the three-way merge, and without this checkpoint a
`yrs` limitation would surface after the live documents, the writer and the versions were all
built on it.

Its first step checks plan 1's landed code against the names in `common.md` (hosted flag,
person, role check, read filter, records store registration, event push, SIGTERM step, deletion
hook, harness) and records each difference as
`loom memory note "interface-drift: <provisional> is <landed> at <file:line>"`; later stages read
those notes from their signal. Then three workers run in parallel: the pure text module
(diff hunks on char boundaries, three-way merge that keeps both sides of an overlap and reports
it, section 04's position-mapping rule), the `yrs` merge core (documents with UTF-16 offsets,
base capture, disk merge as a concurrent branch, D1), and a script that captures real `yjs`
updates as fixtures so the Rust side is tested against what the browser sends. A seeded
randomized test runs simulated typists against disk changes and asserts convergence and that no
inserted text is lost unless a later edit deleted it.

Risk walk: untrusted input (multi-byte text at hunk and offset boundaries:
`hunks-stay-on-char-boundaries`); external data correctness (the browser's UTF-16 indices:
`new-doc-indexes-in-utf16`, plus a non-contract test applying updates captured from real `yjs`); lifecycle and concurrency (typing during a disk merge:
`disk-merge-keeps-typing-inside-rewritten-passage`, `disk-merge-leaves-untouched-text-alone`;
offline overlap: `merge3-keeps-both-sides-of-an-overlap`; position rule:
`map-range-moves-into-matched-words`).

### 2. live-documents

Implements (stage:live-documents): section_04, section_04#deferred-to-planning

Puts live documents on the wire and in the editor. Stage necessity: Q1, presence, writing and
versions all need the frame transport, the registry and the event bus merged before they start.

Server: binary frames on the hub and the connection loop (D7, 256-deep queue), per-server lane
capacities with the hosted planner at 256 connections and 200 WebSockets, the frame codec, the
`LiveDocs` registry (build from the file on first open, drop on last close, incarnation id),
y-sync over the channels, role and lock checks on every update through plan 1's role check, the
authorship span tracker (D4), `apply_as`, `subscribe_edits`, `live::docs::disk_io` (no-follow
write plus `TextStore::refresh_path` plus the own-write hash) and the `LiveEvents` bus that the
later stages emit to and consume. Web: the multiplexed provider and binary frame
routing in `api/socket.ts`, `y-codemirror.next` in the existing editor for Live preview and
Source with undo of the person's own edits only (CodeMirror's `history()` is not loaded for a
live document), no Save button or drafts in hosted mode, rendered views (file mode and concept
source passages) that follow the live text and keep the reader's place, and a role drop that
turns the editor into the rendered view with section 04's notice.

Risk walk: untrusted input (frames naming unknown channels or paths outside `doc/`:
`open-refuses-paths-outside-doc`, `unknown-channel-frames-are-dropped`; an awareness update
naming another tab's client: `awareness-for-another-client-is-dropped`); reachability (the
editor binds to the live document: `two-editors-see-each-others-typing`); lifecycle
(`reopen-after-last-close-reads-the-file`); configuration (`hosted-planner-lifts-websocket-cap`);
security (`viewer-updates-are-refused`, `locked-plan-refuses-updates`); behaviour
(`undo-reverts-only-own-edits`, `authorship-spans-name-the-last-writer`); latency
(`queued-frame-leaves-within-50ms`); channels and refusals (`frames-are-encoded-per-recipient-channel`,
`refused-edit-rebuilds-the-sender`, `oversized-update-is-reverted`); data loss and plan 3's seams
(`hosted-save-checks-the-live-text`, `replace-as-keeps-a-concurrent-keystroke`,
`edit-batches-arrive-in-order-with-replaced-text`).

### 3. live-writing

Implements (stage:live-writing): section_04

Writing to disk, merging changes from disk, offline editing and restart recovery. Stage
necessity: Q4, as for live-presence.

The write scheduler writes about 2 seconds after typing stops and at most 2 seconds after the
first unwritten edit while typing continues (D2), on Ctrl-S, when the last person closes, before
a Claude turn (through `TurnPins::before_turn`, called in `Bridge::deliver_step` before the paste
reaches tmux), and on `write_now` for plan 3's settle and commit; it writes only the bytes people
changed, shows "Saved", "Saving…", "Offline — edits kept in this browser" and "Can't write to
disk" with the reason, keeps accepted edits through write failures, and connects plan 1's SIGTERM
step that writes pending text. The disk side merges watcher batches into open documents with D1,
skipping the planner's own writes by hash, attributes a change to Claude (with the chat) when
the running turn's transcript names the path in an Edit, Write or MultiEdit tool row and to a
repository change otherwise, flashes and notices "Claude changed this passage while you were
editing" for the person whose typing collided, and turns a removed or renamed file read-only
with "This file was removed outside the editor", emitting its unwritten text for history (a
rename is a removal of the old path; nothing live moves to the new one). The
offline path keeps a tab's synced and current text in IndexedDB, one draft per person, tab and
path, and merges them back once (the route is idempotent by draft) by
three-way merge with the "Others changed this passage while you were offline" notice. Plan
validation runs after each pause and never blocks a write.

This stage also completes section 09's restart rule for live text
([restart and recovery](../../product/planner-collaboration/section_09.md#restart-and-recovery)):
with writes at most 2 seconds behind and the SIGTERM write step, a restart loses at most the last
2 seconds of typing, and reconnecting tabs merge what they kept back into the rebuilt documents
so people can work again within 1 minute.

Risk walk: lifecycle and concurrency (`continuous-typing-is-written-every-two-seconds`,
`failed-write-keeps-edits-and-retries`, `own-write-is-not-merged-back`,
`pre-turn-write-runs-before-delivery`, `shutdown-step-writes-pending-text`); data loss (D2's write
safety: `disk-merge-after-own-write-keeps-text-once`,
`write-never-overwrites-an-unmerged-disk-change`); behaviour
(`claude-change-is-attributed-to-the-turn`, `collision-notice-reaches-only-the-typist`,
`offline-return-keeps-both-sides`, `offline-return-merges-into-the-open-document`); filesystem
(`removed-file-turns-read-only-and-keeps-text`, `renamed-file-keeps-old-editor-read-only`,
`crlf-document-writes-back-crlf`, `line-ending-change-on-disk-survives-the-next-write`); data loss
on close (`failed-last-close-write-keeps-the-document`); unopened documents
(`closed-document-change-emits-merged`); reachability
(`live-service-writes-and-merges-in-a-running-server`, `offline-return-merges-into-the-open-document`,
which also proves a retried draft applies once).

### 4. live-presence

Implements (stage:live-presence): section_03, section_03#deferred-to-planning

Presence, pointers, cursors, colours and follow mode. Stage necessity: Q4, together with
writing and versions it would pass one session's budget; it shares registration files with
writing and versions, so it runs after writing, and versions runs after it because the History
panel and the attributed comparisons use its palette and `personColour`.

Server: a per-feature presence registry per person (most recent tab as location, 30-second
grace, away after 5 minutes or all tabs hidden, Claude as a participant while a turn runs, fed
by the bridge's turn events), colour assignment (hash of the stable id, minimum distance from
everyone present, Claude's orange fixed), pointer and view frames relayed with identity stamped
by the server and dropped for a person with "Share my pointer" off, follow chains resolved to
their front, editor-cursor awareness with identity fields rewritten. Web: the presence bar (8
avatars and "+N", hover and focus details, Go to, Follow), tree avatars, pointers anchored to
text through a source map from the Markdown renderer (mdast positions on rendered text runs)
in concept mode, file mode and diffs, edge markers, fading labels, selection tints, at least 8
updates a second with interpolation, the two toggles, cursor flags in the editor, the follow
banner and its stop rules, "2 following", the "Here now" mark on the Roles dialog (plan 1's
`presentPeopleAtom`, written from the feature's presence list), and section 03's accessibility
rules. The palette (OKLCH, 24 entries with light and dark values in one JSON file both Rust and
the web read, distinct colours for up to 23 people present), avatars, interpolation
and follow behaviour are specified in the W2 and W3 briefs and this stage's AMENDMENTS; nothing is
copied from aurora-ui or vnkt (see Deferred points). Pointer overlays mount in the concept
column, the file-mode reading column and the rendered diff; pointer and view frames are routed
from `live::on_binary` to the registry and a closing connection leaves presence through the hub's
`on_close` hook. Pointer anchors are interned per feature, so a receiver resolves a pointer
whatever order the tabs registered their anchors in.

Risk walk: security (`pointer-identity-is-stamped-by-the-server`,
`hidden-pointer-is-not-relayed`); lifecycle (`presence-survives-a-reload-within-grace`,
`presence-is-per-person-not-per-tab`); behaviour (`close-colours-are-pushed-apart`,
`follow-leads-to-the-front-of-the-chain`); reachability (`pointer-lands-on-the-same-word`,
`roles-dialog-marks-present-people`, `presence-list-reaches-a-second-socket`,
`pointer-anchors-resolve-at-every-receiver`); capacity (`twenty-people-get-distinct-colours`).

### 5. live-versions

Implements (stage:live-versions): section_07, section_07#deferred-to-planning

Versions, the timeline, comparisons and restore. Stage necessity: Q4, as for live-presence.

Versions on hidden refs (D5) at each moment of section 07's table, driven by `LiveEvents`: the
version pause (45 seconds, plan 1's `plan.version_pause_secs` setting), last close, turn start, turn
end (Claude turn, with its chat; the asker is `None` until plan 3 wires the sender, since no queued
message carries a person today), restore, before a merge, repository change (documents nobody has
open included), removal, and a checkpoint for every other successful write, grouped under the
pause version that ends its burst; settle versions through `Versions::make` for plan 3. Commit versions are read from the checked-out
branch's history. Records: version rows, contributors and authorship spans in plan 1's records
store; hidden refs and rows go when plan 1 clears a feature's records (a new feature taking a missing feature's name). Routes, all through plan 1's read filter:
the document timeline (filters by kind and person, pages of 50), the feature history page
including removed documents, comparisons of any two versions or a version and now with
attribution per changed passage, the named comparisons rebuilt on versions (what a turn changed,
changes since settled, changed while open) in hosted mode, restore and revert-one-block as one
edit through `apply_as` with the confirmation naming who has the document open and any running
turn that changed it, the settle line kept, "Save with errors" for plans, locked plans refused,
removed documents recreated at their last path (through a create-capable write, since
`replace_no_follow` never creates a file). Web: the History action on the document heading and
its panel beside the reading column, the feature history page, comparisons in the existing diff
views with attribution colours, and the restore confirmation. A startup pass reindexes hidden-ref
commits that have no rows (D5).

Risk walk: filesystem and git (`version-commit-leaves-branch-index-and-tree-alone`,
`fresh-records-file-reindexes-hidden-refs`); lifecycle (`unchanged-text-makes-no-version`,
`triggers-make-versions-at-section-07-moments`, `pause-version-appears-in-a-running-server`);
behaviour (`comparison-names-the-last-writer`, `restore-keeps-the-settled-line`,
`removed-document-restores-at-its-last-path`); security (`commenter-cannot-restore`,
`locked-plan-cannot-be-restored`, `missing-feature-gets-not-found-for-history`,
`foreign-version-id-is-not-found`); durability (`every-write-is-recoverable`,
`interrupted-publication-is-repaired`, `turn-range-covers-an-unopened-document`,
`changed-since-sees-a-branch-commit`); restore (`revert-block-maps-through-later-typing`).

### 6. live-quality-runs

Implements (stage:live-quality-runs): section_04, section_03, section_07

Adds this plan's journeys, load runs and restart run to plan 1's harness. Stage necessity: Q1,
the journeys drive presence, writing and versions together, which exist only once all three are
merged.

Journeys (real browsers, several people, Claude replaced by a scripted file change): co-editing
with a disk change mid-typing, offline editing and return, presence and follow, history and
restore (four files, `journey-live-{coediting,offline,presence,history}.mjs`). Plan 1's
`journey-claude-absent.mjs` and `journey-roles.mjs`, which click Save, change to wait for the
status line's "Saved". Load runs (D8): 20 people present in one feature moving pointers and 10
editing one document, measuring the 95th percentile against 200 ms; a history run on a synthetic
10,000-version history measuring the first timeline page (1 second) and a 1 MB comparison (2
seconds), its rows filled by D5's startup reindex. A restart run kills the planner during
continuous typing, reads the file while the planner is down and checks at most 2 seconds of
server-accepted typing lost, then measures work again within 1 minute separately (G7). The
journeys run in CI's "Hosted journeys" job (plan 1's runner picks up every
`web/scripts/hosted/journey-*.mjs`) and in integration-verify; the load, history and restart runs
join a new nightly job, `planner-live-load`, with their thresholds.

Risk walk: behaviour (`latency-report-uses-the-95th-percentile`).

### 7. Integration Verification

Full Rust and web suites, lint, rustdoc, offline `cargo deny` and `cargo audit --no-fetch`, the
web bundle rebuilt and compared with `web/dist`, the journeys and the restart run on the built
binary (or, where the stage sandbox denies a browser, CI's "Hosted journeys" job green on the
reviewed commit), code review with
a security focus (frame parsing, identity stamping, role checks on updates, path handling in
open and restore, git plumbing) and a concurrency focus (locks across the registry, the writer
and the watcher), and spec conformance against sections 03, 04 and 07.

### 8. Knowledge Distillation

Records the live-document model, the transport, the merge rule, the writer, presence and the
version store in the planner knowledge, and the interfaces plan 3 builds on.

## Open questions

Plan 1's names were agreed with its author and are listed in `common.md`; the spike's
interface step checks them against the landed code.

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
    - id: live-spike
      name: "Spike: disk merge and offline merge on yrs"
      summary: "Checks plan 1's interfaces against the landed code, then proves and keeps the merge core: a change on disk merges into a document while people type, and an offline browser's edits merge back by three-way text merge."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency", "loom-javascript"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: []
      before_stage:
        - command: "test -f loom/src/plan_server/ws/hub.rs && test -f loom/src/plan_server/files/texts.rs"
          exit_code: 0
          description: "the planning server's hub and text store exist to build on"
        - command: "rg -q 'pub(\\(crate\\))? fn on_change\\b' loom/src/plan_server/hosted/membership/mod.rs && rg -q 'pub(\\(crate\\))? fn to_person\\b' loom/src/plan_server/hosted/push.rs && rg -q 'pub(\\(crate\\))? fn to_members\\b' loom/src/plan_server/hosted/push.rs && rg -q 'fn check_command\\b' loom/src/plan_server/hosted/access/commands.rs && rg -q 'fn scope_of\\b' loom/src/plan_server/hosted/access/frames.rs"
          exit_code: 0
          description: "plan 1's role hook, push, command check and frame scopes are in the tree (either visibility: the tree's helpers are pub(crate))"
        - command: "rg -q 'pub(\\(crate\\))? fn serve_hosted_with\\b' loom/src/plan_server/tests/support.rs && rg -q 'pub(\\(crate\\))? fn connect_ws_as\\b' loom/src/plan_server/tests/support.rs && rg -qF 'grant' web/scripts/hosted/harness.mjs && rg -qF 'fn membership_hooks_see_committed_change' loom/src/plan_server/hosted/membership/contract_tests.rs"
          exit_code: 0
          description: "plan 1's request and journey helpers and its role hook contract are in the tree"
      after_stage:
        - command: "rg -q '^pub mod live;$' loom/src/plan_server/mod.rs"
          exit_code: 0
          description: "the live module is declared in the planning server"
        - command: "rg -qF 'OffsetKind::Utf16' loom/src/plan_server/live/merge/fork.rs"
          exit_code: 0
          description: "new documents index text in UTF-16"
      description: |
        Spike stage of doc/plans/planner-collaboration/PLAN-hosted-live-collaboration.md (IN_PROGRESS- prefix once loom run starts). Read its Decisions (D1, D3) and doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md first.
        Use parallel subagents and skills to maximize performance.
        LANES (plan D9): every worker row runs on Codex with the model its Tier names (codex astra = gpt-6.2-astra, codex sol = gpt-6.2-sol) at effort xhigh, started through loom's Codex lane with its brief and common.md passed by absolute path. Split each unit into jobs of one concern, about four file changes each, in the brief's order; a unit's next job starts when its previous one returns; at most six Codex jobs run at once. Put every interface-drift memory that touches a brief into its job prompt; the landed name wins over the brief's. Codex compiles only: you run every test, cargo fmt and oxfmt after the jobs, and a brief's "passes" lines are your checks. A timed-out job is re-split against the partial tree, never sent again as it was. FIX CHAIN for a failing test or a review finding: a codex sol job with the output (codex astra first for a security, concurrency or data-loss finding); a second failure of the same test, or a finding still open after one fix, a codex astra job with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Every review round stays on loom-code-reviewer (opus).
        PATHS: working_dir is the repository root; Rust through --manifest-path loom/Cargo.toml, web through cd web.
        STEP 1 (main agent, before any worker): check plan 1's landed code against the "Consumed from plan 1" table in common.md. For each row, find the landed name with loom map --find-all and rg (hosted flag, Person, role check and its action enum, read filter, records store registration, event push, SIGTERM write step, feature deletion hook, harness entry point and how a journey signs in and grants roles, version pause setting). Run cargo test --manifest-path loom/Cargo.toml --lib plan_server::hosted::membership::contract_tests::membership_hooks_see_committed_change; a failure is a block for the operator (the role-drop path in live-documents depends on it). Record every difference as loom memory note "interface-drift: <provisional> is <landed> at <file:line>" and every missing interface as loom memory note "interface-missing: <what> (needed by <stage>)". A missing interface this plan cannot work around is a block for the operator, filed with loom stage block.
        STEP 2: cargo add --manifest-path loom/Cargo.toml yrs --features sync (the sync feature makes yrs observers and awareness callbacks require Send + Sync, which a Mutex<Entry> shared across connection threads needs); cargo add --manifest-path loom/Cargo.toml similar; cd web && bun add yjs y-protocols lib0. Then run cargo deny --manifest-path loom/Cargo.toml --offline check advisories: yrs 0.28 pulls smallstr, flagged unmaintained as RUSTSEC-2026-0215 with no safe upgrade, and CI runs the full cargo deny check (.github/workflows/ci.yml job deny). For each advisory the new crates bring, add an entry to [advisories].ignore in loom/deny.toml in the existing entry's shape, e.g. { id = "RUSTSEC-2026-0215", reason = "smallstr is unmaintained with no safe upgrade; a dependency of yrs; revisit when yrs drops it" }. Record the resolved versions and every ignored advisory in loom memory.
        STEP 3: start the workers in ONE message.
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | pure text module: hunks, merge3, position mapping | codex sol | loom/src/plan_server/live/text/mod.rs; loom/src/plan_server/live/text/diff.rs; loom/src/plan_server/live/text/merge3.rs; loom/src/plan_server/live/text/position.rs; loom/src/plan_server/live/text/tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-spike/w1-text.md |
        | W2 | yrs merge core and randomized convergence test | codex astra | loom/src/plan_server/live/mod.rs; loom/src/plan_server/live/merge/mod.rs; loom/src/plan_server/live/merge/fork.rs; loom/src/plan_server/live/merge/tests.rs; loom/src/plan_server/live/merge/fuzz_tests.rs; loom/src/plan_server/mod.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-spike/w2-merge.md |
        | W3 | yjs fixture capture script and the interop test | codex sol | web/scripts/yjs-interop-fixtures.mjs; loom/src/plan_server/live/merge/fixtures/README.md; loom/src/plan_server/live/merge/interop_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-spike/w3-fixtures.md |
        W2 pins the live::text signatures from common.md and does not wait for W1; W3 runs its script once (bun web/scripts/yjs-interop-fixtures.mjs), which writes .bin fixtures captured from real yjs under loom/src/plan_server/live/merge/fixtures/, and adds the test that applies them through live::merge::new_doc.
        AFTER THE WORKERS (main agent): run cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::; send every failure with its output into the FIX CHAIN in LANES. Record the spike's verdict as loom memory decision "live-merge: D1 snapshot fork works|fails because ...; chosen approach ..." with the measured merge time of a 1 MiB document with 10 concurrent typists (from the fuzz test's printed timing). If D1 fails and the fallback also fails a contract, stop and file loom stage block with the evidence: later stages must not build on an unproven merge.
        Then cargo fmt --manifest-path loom/Cargo.toml --all; one loom check beside the final review round (loom-code-reviewer, opus, REVIEW FOCUS: char-boundary safety, no panic on any input, the fork never mutates the live document except through the returned update, skip_gc memory bounded by the document's open lifetime).
        MUTATION: before the final review round, for each contract apply the implementation its rejects text describes, confirm the contract fails, restore from a saved copy (never git checkout), and record loom memory note "mutation: <contract id> red under <mutation>".
        INTEGRITY: no existing test file changes.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
        AMENDMENTS (pressure test 2026-12-03; they override common.md and the briefs; paste each one that touches a job's brief into that job's prompt):
        A1 (W2, D1): the fork is a new Doc with Options { client_id: ClientID::new(client), offset_kind: OffsetKind::Utf16, skip_gc: true, ..Default::default() } that applies the update from encode_state_from_snapshot(&base.snapshot), takes the base-to-disk hunks under that client, and returns encode_diff_v1(&base.snapshot.state_map); yrs has no restore-to-snapshot call. merge_disk's caller passes a fresh random client below 2^53 on every call (document it on the function; a test calls merge_disk twice against one base with two fresh clients and converges). Never Doc::with_client_id (byte offsets). new_doc and merge_disk take LF text (D10); merge_disk converts \r\n and lone \r in the disk text to \n first.
        A2 (W2): never hold a yrs transaction across a call that opens another (transact blocks until the lock is free); scope or drop each one.
        A3 (W1): similar's DiffOp and Change indices count tokens (chars or words), not bytes: accumulate token byte lengths into byte offsets; use diff_words or diff_chars (diff_unicode_words and diff_graphemes need the unicode feature, which STEP 2 does not enable); TextDiff::configure().timeout(Duration::from_millis(100)) bounds a diff.
        A4 (W1): add position::map_range_hunks(hunks: &[Hunk], range: Range<usize>) -> MappedRange (shift by the hunks' length deltas; Removed when the range lies inside a deleted hunk; Kept when untouched), with a table test; plan 3 moves comment anchors with it from an EditBatch. rematch_quote returns None when the quote occurs more than once in text, or when its best word run is not unique; otherwise the single occurrence, else the unique run of at least half its words; a table test covers two occurrences.
        A5 (W1, W2): the worker that owns a module's mod.rs declares #[cfg(test)] mod contract_tests; there (W1 in live/text/mod.rs, W2 in live/merge/mod.rs), so the frozen contract files compile.
        A6 (main agent): the spike's REVIEW FOCUS also covers: the fork's client is fresh per call and below 2^53; merge_disk never panics on any disk text (CRLF, lone CR, invalid boundaries).
        A7 (W3): web/scripts/yjs-interop-fixtures.mjs takes --out <dir> (default loom/src/plan_server/live/merge/fixtures) and builds every fixture with a fixed yjs clientID (new Y.Doc() then doc.clientID = 1), so a rerun gives the same bytes; the acceptance regenerates into a temp dir and compares, proving the committed fixture came from real yjs.
        A8: every worker keeps the contract session's #[cfg(test)] mod declarations as they are (change mod x; to pub mod x; when a sibling needs it, never add a second declaration), and after the freeze the main agent runs loom check <stage-id> --contracts once to confirm the frozen contracts compile and select tests.
        CONTRACT SURFACE (written before any code from this description and common.md): loom/src/plan_server/live/text/contract_tests.rs and loom/src/plan_server/live/merge/contract_tests.rs, in-crate modules (#[cfg(test)] mod contract_tests;). They call the live::text and live::merge signatures exactly as common.md pins them, with yrs::{Doc, Text, Transact, GetString}. The real-yjs interop check is not a contract (its fixture needs yjs installed, which the implementation session does): W3's interop_tests.rs applies include_bytes!("fixtures/emoji_insert.bin"), a yjs v1 update that inserts "a😀b" into an empty Y.Text named "text" and then "X" at JS index 3, and asserts "a😀Xb"; the acceptance line below runs it.
      files:
        - "loom/src/plan_server/live/**"
        - "loom/src/plan_server/mod.rs"
        - "loom/Cargo.toml"
        - "loom/Cargo.lock"
        - "loom/deny.toml"
        - "web/package.json"
        - "web/bun.lock"
        - "web/scripts/yjs-interop-fixtures.mjs"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::text::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::merge::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources"
        - "test -s loom/src/plan_server/live/merge/fixtures/emoji_insert.bin"
        - "d=$(mktemp -d \"${TMPDIR:-/tmp}/yjs-fixtures.XXXXXX\") && node web/scripts/yjs-interop-fixtures.mjs --out \"$d\" && cmp \"$d/emoji_insert.bin\" loom/src/plan_server/live/merge/fixtures/emoji_insert.bin"
      artifacts:
        - "loom/src/plan_server/live/text/merge3.rs"
        - "loom/src/plan_server/live/text/position.rs"
        - "loom/src/plan_server/live/merge/fork.rs"
      consumer_deferred: "the merge core's consumers are the live-writing stage (disk and offline merge) and plan 3 (position mapping for comment anchors)"
      contracts:
        - id: disk-merge-keeps-typing-inside-rewritten-passage
          file: loom/src/plan_server/live/merge/contract_tests.rs
          test: plan_server::live::merge::contract_tests::disk_merge_keeps_typing_inside_rewritten_passage
          scenario: "new_doc with 'Alpha one.\\n\\nBeta two three.\\n'; Base::capture; a second client (client id 7) inserts 'XYZ' after 'Beta two' and its update is applied to the doc; merge_disk with disk text 'Alpha one.\\n\\nBeta rewritten entirely.\\n' and client 9; apply the returned update to the doc: the doc text contains 'XYZ' and contains 'rewritten entirely', 'Alpha one.' is unchanged, and collisions is non-empty"
          rejects: "a merge_disk that replaces the document text with the disk text (losing XYZ), or one that applies the base-to-disk hunks at their base offsets in the current text without accounting for the concurrent insert"
        - id: disk-merge-leaves-untouched-text-alone
          file: loom/src/plan_server/live/merge/contract_tests.rs
          test: plan_server::live::merge::contract_tests::disk_merge_leaves_untouched_text_alone
          scenario: "new_doc with three paragraphs; a sticky index (yrs StickyIndex, Assoc::After) at the start of the word 'third' in paragraph three; Base::capture; merge_disk with disk text changing one word in paragraph one; after applying the update the sticky index resolves to the start of 'third' in the new text and collisions is empty"
          rejects: "a merge_disk that deletes the whole text and inserts the disk text, so every position in untouched paragraphs is lost"
        - id: new-doc-indexes-in-utf16
          file: loom/src/plan_server/live/merge/contract_tests.rs
          test: plan_server::live::merge::contract_tests::new_doc_indexes_in_utf16
          scenario: "new_doc('a😀b'); in a transaction insert 'X' at index 3 of the text named 'text' (the JavaScript string index after the emoji, as y-codemirror.next sends it): the text reads 'a😀Xb'"
          rejects: "a new_doc that keeps yrs's default byte offsets or counts Unicode scalar values, either of which puts X inside the emoji or after b"
        - id: hunks-stay-on-char-boundaries
          file: loom/src/plan_server/live/text/contract_tests.rs
          test: plan_server::live::text::contract_tests::hunks_stay_on_char_boundaries
          scenario: "diff::hunks('naïve café ☕ ok', 'naïve cafè ☕ ok!') returns hunks whose old and new ranges all satisfy str::is_char_boundary on both texts, and applying them to old yields new"
          rejects: "a hunks that refines changed lines byte by byte and returns a range splitting the two-byte é or the three-byte ☕, which panics when sliced"
        - id: merge3-keeps-both-sides-of-an-overlap
          file: loom/src/plan_server/live/text/contract_tests.rs
          test: plan_server::live::text::contract_tests::merge3_keeps_both_sides_of_an_overlap
          scenario: "merge3(base 'one two three\\n', ours 'one TWO three\\n', theirs 'one 2 three\\n'): text contains both 'TWO' and '2', 'one' and 'three' once each, and overlaps holds one range covering both; merge3 of non-overlapping edits (ours changes 'one', theirs changes 'three') yields both and no overlap"
          rejects: "a merge3 that picks theirs (or ours) on an overlap, silently dropping one side's accepted edit"
        - id: map-range-moves-into-matched-words
          file: loom/src/plan_server/live/text/contract_tests.rs
          test: plan_server::live::text::contract_tests::map_range_moves_into_matched_words
          scenario: "old 'Intro.\\n\\nThe retention period is ninety days.\\n\\nEnd.\\n', new 'Intro.\\n\\nRecords are kept; the retention period is ninety days at most.\\n\\nEnd.\\n'; map_range of the range of 'retention period' returns Moved to the range of 'retention period' in new; map_range of 'End' returns Kept at its new offset; map_range of a word removed entirely returns Removed"
          rejects: "a map_range that moves every position inside a changed passage to the start of the replacement, or returns Removed for words that survive the rewrite"

    - id: live-documents
      name: "Live documents on the WebSocket and in the editor"
      summary: "Each open document becomes a shared live document on the tab's existing connection: editors see each other's typing in Live preview and Source, readers see the rendered text change in place, and viewers and commenters cannot edit."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency", "loom-typescript", "loom-react"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["live-spike"]
      before_stage:
        - command: "test -f loom/src/plan_server/live/merge/fork.rs && test -f loom/src/plan_server/live/text/merge3.rs"
          exit_code: 0
          description: "the spike's merge core is in the tree"
      after_stage:
        - command: "rg -U -q 'live::install\\(ctx\\);\\s*\\}' loom/src/plan_server/routes.rs"
          exit_code: 0
          description: "live documents are installed as the last line of install_all, after chat (the Bridge) and files (the TextStore)"
        - command: "rg -qF 'arraybuffer' web/src/plan/api/socket.ts"
          exit_code: 0
          description: "the tab's socket receives binary frames"
      description: |
        Live documents stage of doc/plans/planner-collaboration/PLAN-hosted-live-collaboration.md. Read the plan's Decisions (D6, D7), common.md (doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md) and every "interface-drift:" memory in the signal first.
        Use parallel subagents and skills to maximize performance.
        LANES (plan D9): every worker row runs on Codex with the model its Tier names (codex astra = gpt-6.2-astra, codex sol = gpt-6.2-sol) at effort xhigh, started through loom's Codex lane with its brief and common.md passed by absolute path. Split each unit into jobs of one concern, about four file changes each, in the brief's order; a unit's next job starts when its previous one returns; at most six Codex jobs run at once. Put every interface-drift memory that touches a brief into its job prompt; the landed name wins over the brief's. Codex compiles only: you run every test, cargo fmt and oxfmt after the jobs, and a brief's "passes" lines are your checks. A timed-out job is re-split against the partial tree, never sent again as it was. FIX CHAIN for a failing test or a review finding: a codex sol job with the output (codex astra first for a security, concurrency or data-loss finding); a second failure of the same test, or a finding still open after one fix, a codex astra job with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Every review round stays on loom-code-reviewer (opus).
        PATHS: working_dir is the repository root; Rust through --manifest-path loom/Cargo.toml, web through cd web.
        STEP 1: cd web && bun add y-codemirror.next. Then start the workers in ONE message; every interface they share is pinned in common.md, so none waits for another.
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | transport: binary frames, poll interval, binary queue, per-server lane capacities, frame codec | codex astra | loom/src/plan_server/ws/hub.rs; loom/src/plan_server/ws/conn.rs; loom/src/plan_server/ws/mod.rs; loom/src/plan_server/ws/tests.rs; loom/src/plan_server/router.rs; loom/src/web_server/ws.rs; loom/src/web_server/limits.rs; loom/src/plan_server/launch.rs; loom/src/commands/status/web/tests/errors.rs; loom/src/plan_server/live/frame.rs; loom/src/plan_server/live/frame_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-documents/w1-transport.md |
        | W2 | LiveDocs registry, y-sync, role and lock checks, awareness validation, authorship spans, apply_as, subscribe_edits, events, disk_io, the seams later stages call, hosted save through the live document, install and dispatch wiring | codex astra | loom/src/plan_server/live/docs/**; loom/src/plan_server/live/author.rs; loom/src/plan_server/live/mod.rs; loom/src/plan_server/services.rs; loom/src/plan_server/wire/live.rs; loom/src/plan_server/wire/tests_live.rs; loom/src/plan_server/wire/tests_schema.rs; loom/src/plan_server/hosted/access/frames.rs; loom/src/plan_server/hosted/access/commands.rs; loom/src/plan_server/wire/mod.rs; loom/src/plan_server/wire/message.rs; loom/src/plan_server/wire/fixtures/live-opened.json; loom/src/plan_server/ws/dispatch.rs; loom/src/plan_server/routes.rs; loom/src/plan_server/files/save.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-documents/w2-docs.md |
        | W3 | web provider, binary routing, schema mirror | codex sol | web/src/plan/live/provider.ts; web/src/plan/live/frames.ts; web/src/plan/live/provider.test.ts; web/src/plan/api/socket.ts; web/src/plan/api/schema.ts; web/src/plan/api/schema-live.test.ts; web/src/plan/api/fixtures/live-opened.json | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-documents/w3-provider.md |
        | W4 | editor binding with own-undo, hosted editor without Save, drafts or leave guard, live rendered views keeping place, block source offsets, role drop | codex sol | web/src/plan/live/editor-binding.ts; web/src/plan/live/keep-place.ts; web/src/plan/live/use-live-text.ts; web/src/plan/live/role-drop.tsx; web/src/plan/live/role-drop.test.tsx; web/src/plan/live/editor-binding.test.ts; web/src/plan/live/keep-place.test.ts; web/src/plan/editor/codemirror.ts; web/src/plan/editor/source-editor.tsx; web/src/plan/editor/edit-mode.tsx; web/src/plan/editor/edit-body.tsx; web/src/plan/editor/edit-panels.tsx; web/src/plan/editor/edit-session.ts; web/src/plan/editor/edit-flow.ts; web/src/plan/markdown/render.tsx; web/src/plan/files/reading-column.tsx; web/src/plan/concept/passage.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-documents/w4-editor.md |
        AFTER THE WORKERS (main agent): cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live:: plan_server::ws:: web_server:: commands::status::web::; cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor src/plan/api. Every failure with its output goes into the FIX CHAIN in LANES. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; cargo test --manifest-path loom/Cargo.toml --test maintainability; one loom check beside the final review round. Do NOT rebuild web/dist; integration-verify does.
        REVIEW FOCUS (paste into the reviewer prompt): frame parsing never panics and never indexes past the payload; a channel belongs to one connection; every sync update passes the role and lock check before it reaches the document; the doc registry lock is never held across a file read, a write or a send; dropping the last subscriber drops the yrs document; solo mode takes none of the new paths; the dashboard keeps its 64/48 capacities and 250 ms poll.
        MUTATION: before the final review round, for each contract apply the implementation its rejects text describes, confirm the contract fails, restore from a saved copy (never git checkout), and record loom memory note "mutation: <contract id> red under <mutation>".
        INTEGRITY: expected edits to existing tests: additions in loom/src/plan_server/ws/tests.rs and loom/src/commands/status/web/tests/errors.rs for the per-server capacities, an added arm per new variant in loom/src/plan_server/wire/tests_schema.rs, and the editor tests that assert CodeMirror history, Save and drafts in solo mode stay unchanged.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
        AMENDMENTS (pressure test 2026-12-03; they override common.md and the briefs; paste each one that touches a job's brief into that job's prompt):
        B1 (W1, replaces w1-transport.md items 2 and 4 where they differ): Limits::new(max_inbound_bytes) stays exactly as it is (the dashboard, the solo planner and eleven existing callers, tests and loom/tests/web_server_contracts.rs included, keep calling it). Add Capacities { connections, websockets, held, terminals } with Capacities::DASHBOARD (64/48/48/8) and Capacities::HOSTED_PLANNER (256/200/48/8), Limits::with_capacities(max_inbound_bytes, Capacities), and Lane::capacity(self, &Limits) reading the Limits' own capacities. launch.rs start_owned (shared by solo and plan 1's start_hosted) calls with_capacities(.., HOSTED_PLANNER) when launch.mode is Mode::Hosted(_), else Limits::new. web_server/serve.rs needs no change.
        B2 (W1): PlanHub::register(&ConnCtx) -> Receiver<Arc<String>> and the 64-deep text queue stay unchanged (fourteen callers outside ws/, the frozen chat/returned_contract_tests.rs among them, read it as strings). Binary frames get a second per-connection queue: PlanHub::register_binary(id: ConnId) -> Receiver<Arc<[u8]>>, 256 deep, read only by run_connection, fed by PlanHub::send_binary_to_conns(&[ConnId], Arc<[u8]>); a full binary queue drops that connection as a full text queue does. Each loop turn drains the text queue first, then the binary one, so a JSON reply queued before a binary frame leaves first (LiveDocs always queues its opened reply before the first sync frame). Make QUEUE_DEPTH pub(crate) and name the binary depth BINARY_QUEUE_DEPTH.
        B3 (W1): run_connection(stream, conn, hub, max_inbound, running, on_message, on_binary: &dyn Fn(&ConnCtx, &[u8]), on_bad_frame); router.rs passes live::on_binary. run_connection is 46 of 50 lines today: extract the loop body into a helper first. web_server::ws::accept takes the read timeout as a parameter: 20 ms for the planner, 250 ms for the dashboard.
        B4 (W2, D12): LiveMessage is tagged "event" and LiveCommand "command" (snake_case) inside PlanMessage::Live / ClientMessage::Live; the opened reply is {"type":"live","event":"opened","path","channel","incarnation","editable"}. Open { path } takes a doc-relative path; open runs check_relpath_syntax, refuses a symlinked component, requires files::doc::discovered(ctx, rel) (TextStore::current is not a discovery check), refuses a file over files::doc::MAX_EDIT_BYTES, reads through read_doc, and checks ReadDocuments on Target::of_doc(Path::new("doc").join(rel)). editable is false for a locked document (files::doc::editable false, e.g. an IN_PROGRESS-/DONE- plan) and for a project-wide document plan 1 answers ReadOnlyDocument. A document opened from the file starts as one span of Author::Repository; AuthorSpan.len counts UTF-8 bytes of the live text. Open normalises line breaks to LF and remembers the file's style (D10).
        B5 (W2, D12): kind 0 payloads are y-protocols sync messages (yrs SyncMessage::encode_v1/decode_v1 without the outer Message::Sync tag); kind 1 payloads are AwarenessUpdate::encode_v1 unwrapped. Awareness: bind each channel to the first awareness client id it announces; drop entries (nulls included) for any other client id; keep only the user and cursor keys; require cursor to be { anchor, head } relative-position JSON; cap a state at 2 KiB; write user as { id, name, colourIndex, color: "var(--live-colour-N)", colorLight: "color-mix(in oklch, var(--live-colour-N) 25%, transparent)" }. colourIndex comes from LiveDocs::set_colour_source(Arc<dyn Fn(&str /*feature*/, &PersonId) -> u8 + Send + Sync>), which live-presence calls at install; until then index 1. A closed connection's awareness entry stays, marked away, until live-presence's registry drops the person (LiveDocs::drop_awareness(person) is the call it makes).
        B6 (W2, D11): decode and apply every inbound update, state vector and awareness update inside std::panic::catch_unwind; a panic answers Refused and drops the entry so the next open rebuilds it from the file. Lock order registry then entry; hub sends, file I/O, LiveEvents::emit and subscribe_edits callbacks run with every LiveDocs lock released (a docs/tests.rs case has a listener call LiveDocs::text on the same path); handlers use try_transact_mut and treat Err as busy.
        B7 (W2): build the seams later stages call, so live-writing and live-presence never restructure live/docs (their workers code against these; their main agents may make a glue edit of at most 20 lines in live/docs): LiveDocs::set_writer(Arc<dyn DocWriter>) with trait DocWriter: Send + Sync { fn edited(&self, path: &Path); fn write_now(&self, path: &Path, reason: WriteReason) -> WriteOutcome; fn last_close(&self, path: &Path); } (with no writer installed, write_now and last close write through disk_io directly); take_for_write(path) -> Option<WriteTake { text: Arc<str>, spans: Vec<AuthorSpan>, base: Base, base_gen: u64, line_break: LineBreak, synced_hash: String, taken_at: Instant }>; finish_write(path, &WriteTake, written_hash: Option<String>) (on Some installs the taken Base unless base_gen moved, records the hash as synced and in written_hashes; on None keeps the old base); merge_from_disk(path, disk_text: &str, author: Author) -> Result<Option<Merged { before: Arc<str>, after: Arc<str>, spans: Vec<AuthorSpan>, collisions: Vec<(Range<usize>, Vec<PersonId>)> }>> (None when the path is not open; runs merge::merge_disk with a fresh client under the entry, fans the update out, recaptures Base, bumps base_gen, records the merged hunks under author, names the people whose spans overlap each collision); mark_removed(path) -> Option<(Arc<str>, Vec<AuthorSpan>)> (read-only, dirty cleared, later updates refused); is_written_hash(path, hash) -> bool (name the registry written_hashes; ctx.own_writes() is planning::watch::OwnWrites, a different registry for summaries); rebuild_if_large(path, max_state: usize, idle: Duration) -> bool (D1's 16 MiB / 60 s rule); spans(path) -> Option<Vec<AuthorSpan>>; awareness(path) -> Vec<(u64, PersonId)>. subscribe_edits(&self, f: Box<dyn Fn(&EditBatch) + Send + Sync>) -> SubId covers every path and survives entry drops, plus unsubscribe(SubId); both frame and apply_as call the listeners. apply_as changes the live document when open and writes the file only when closed (D13 hosted save and plan 3's settle call write_now after it).
        B8 (W2, D13): add the ClientMessage::Live arms to hosted::access::commands::check_command (Open: ReadDocuments on its document; Close: allowed; refusals answer denied_text), the variant arms to wire/tests_schema.rs (assert_exhaustive, all_client_messages), and scope_of(ctx, msg) => FrameScope::Direct for PlanMessage::Live, delivered with hub.send_to_conn to the one connection, never broadcast. Wire round-trip tests go in a new wire/tests_live.rs declared in wire/mod.rs, never in wire/message.rs (353 of 400 lines). Hosted POST /api/save (files/save.rs): when LiveDocs has the path open, check the posted hash against the live text and apply the body with apply_as(Author::Person(id)); with nothing open, today's write stays; solo unchanged; plan 1's role-table-enforced-on-routes keeps passing.
        B9 (W2): role drop compares the effective role: for Person and Group events alike, compute ctx.access().role_of_id(&id, &feature) for each affected subscriber and send RoleChanged { feature, role } only when it is below Editor (a person keeping editor through a group is not kicked out).
        B10 (W2): pub struct Live { pub docs: Arc<LiveDocs>, pub events: Arc<LiveEvents> }; live-presence adds pub presence: OnceLock<Arc<PresenceRegistry>> and live-versions adds pub versions: OnceLock<Arc<Versions>> as one-line glue when their types exist; live::install is the LAST line of routes::install_all, after super::trace::install(ctx): it reads the Bridge (set in chat::install) and the TextStore (files::install), and the disk merger's batch hook must run after the file-mode hook.
        B11 (W3): send every ydoc "update" whose origin is not the provider's own remote origin; apply every remote update with that remote origin, never null (Y.UndoManager tracks null by default). On an incarnation change the provider closes the old handle and openLiveDoc returns a NEW handle for the path (a bound yCollab cannot swap its Y.Text); close() also calls awareness.destroy() and ydoc.destroy(). LiveDocHandle gains readonly editable: boolean. Fixture web/src/plan/api/fixtures/live-opened.json, parsed by web/src/plan/api/schema-live.test.ts modelled on schema-files.test.ts. provider.ts, frames.ts and socket.ts never import @codemirror/* or y-codemirror.next (web/scripts/bundle-rules.json keeps CodeMirror out of the entry chunk).
        B12 (W4): new Y.UndoManager(ytext, { trackedOrigins: new Set([ORIGIN_LOCAL]) }) passed to yCollab, which adds its own YSyncConfig origin, so editor typing is tracked and remote updates are not; tests drive undo with yUndoManagerKeymap's run(view) (the package exports no undo function). editor-binding.ts is imported only by editor/codemirror.ts; the live option threads through SourceEditorOptions into createSourceEditor (baseExtensions is module-private), inside a liveCompartment reconfigured with a fresh liveBinding(newHandle) when the provider replaces the handle. Hosted branches in edit-body.tsx, edit-panels.tsx (EditToolbar: no Save, no Save and close), edit-session.ts and edit-flow.ts (no draft writer, no leave guard); solo untouched. In hosted mode the client ignores doc_changed for a document it has open live. Live rendered text goes through live/use-live-text.ts (ytext.observe coalesced to one setState per animation frame) so reading-column.tsx (334 lines) grows under 40 lines. data-src-start and data-src-end (mdast position.start.offset / end.offset, UTF-16 indices into the source) go on the top-level element of each block in markdown/render.tsx (p, h1-h6, ul, ol, li, blockquote, pre, table, hr); keepPlace uses only blocks that have a wrapper element; live-presence adds the run-level data-src in markdown/inline.tsx later and must not rename these. role-drop.tsx is mounted from edit-body.tsx; role-drop.test.tsx asserts the rendered view and the notice "Your role in this feature changed to commenter".
        B13 (main agent): the REVIEW FOCUS also covers B2's ordering, B5's awareness checks, B6's catch_unwind, and that solo mode keeps Save, drafts and the leave guard.
        B15 (W1, W2): live::install calls install_live_docs(ctx) (builds LiveDocs and LiveEvents, sets Live, registers the hub hooks and the role-drop hook), and live::on_binary(ctx, conn, bytes) is a free function in live/mod.rs called from router.rs's serve_websocket; the stage's reachable checks name these two functions (the source graph gives a struct no edges), so confirm both with loom map --impact <fn> before the review. every worker keeps the contract session's #[cfg(test)] mod declarations as they are (change mod x; to pub mod x; when a sibling needs it, never add a second declaration), and after the freeze the main agent runs loom check <stage-id> --contracts once to confirm the frozen contracts compile and select tests.
        B14 (main agent, one codex sol job after W4): plan 1's journeys web/scripts/hosted/journey-claude-absent.mjs ("bo edits a sentence through the page and saves") and web/scripts/hosted/journey-roles.mjs ("bo signs in and edits alpha") click Save, which hosted mode no longer renders: change only those steps to type into the live editor, leave the editor (the last close writes the file) and poll the fixture file for the new text for up to 5 s, then reload and check the text as before; every other step and assertion stays. Read both files first; node --check proves syntax here, and live-quality-runs runs them.
        AMENDMENTS (review 2026-12-04; they override the first round, common.md and the briefs where they differ; paste each one that touches a job's brief into that job's prompt):
        B16 (W2; W2 also owns loom/src/plan_server/live/text/position.rs in this stage): EditBatch is { path, seq: u64, author, hunks: Vec<HunkText { old: Range<usize>, new: Range<usize>, removed: String, inserted: String }>, before_len, after_len } (byte offsets into LF text). seq is per path, assigned under the entry lock; listeners are called in seq order per path through a per-path delivery gate (a Mutex<u64> next-seq plus Condvar, taken after every LiveDocs lock is released; a delivery waits for seq - 1). Add position::map_range_batch(batch: &EditBatch, range: Range<usize>) -> MappedRange: shift across hunks that do not touch the range, and inside a replacement run map_range(&hunk.removed, &hunk.inserted, local range) so words matched inside the replacement keep the anchor; a table test covers two consecutive equal-length replacements with different surviving words. merge_from_disk never calls subscribe_edits listeners (it emits BeforeMerge then Merged).
        B17 (W2): LiveDocs::replace_as(path, author, range, expected: &str, replacement: &str) -> Result<Option<EditBatch>>: under the entry lock, None when the live text at range is no longer expected, else one transaction replacing range and recording the spans under author; for a closed document it holds the path's registry slot (a concurrent first open waits on it) while it reads the file, checks expected and writes with replace_no_follow. apply_as keeps its whole-text diff for callers that hold no range.
        B18 (W2, replaces B8's hosted save paragraph): LiveDocs::save_as(path, author, expected_hash: &str, text: &str) -> Result<SaveAs { Saved { hash } | Conflict { current_text, current_hash } }>. Open: under the entry lock compare expected_hash with normalized_hash of the live text, then apply in the same lock. Closed: hold the path's registry slot while re-reading the file, comparing, and writing with replace_no_follow plus TextStore::refresh_path and the written hash recorded in written_hashes, so the watcher never sees the save as an outside change. files/save.rs's hosted branch calls save_as with Author::Person(id) and keeps validation, Save-with-errors and the size checks before it; review/turn_routes.rs's restore reaches it through save_document unchanged (read it to confirm; no edit there). Solo unchanged.
        B19 (W1, W2; D12): send_binary_to_conns keeps its signature; LiveDocs encodes each fanned-out kind 0 and kind 1 frame per recipient channel (group the recipients of a path by their channel number, one live::frame::encode per group, one Arc per group). Never encode once with the sender's channel.
        B20 (W2, W3, W4; D12 refusal): a refused update (role, lock or size) answers EditRefused { channel, reason } and is never followed by a sync step 2. On EditRefused the provider closes that path's handle (destroying its Y.Doc, its pending updates and its awareness), opens the path again and hands the new handle to its subscribers, the same path B11 uses for an incarnation change, so the editor's liveCompartment rebinds and its UndoManager is new; a role drop (B9) then shows the rendered view. Inbound SyncMessage::SyncStep2 and Update payloads both pass the role, lock and size checks before they reach the document.
        B21 (W1, W2; D12 size): run_connection takes max_inbound_text and max_inbound_binary; the hosted planner passes MAX_INBOUND_BYTES and 2 * files::doc::MAX_EDIT_BYTES (tungstenite's max message size is the larger; the loop drops a text message above the text cap as it does today); the dashboard and solo planner pass MAX_INBOUND_BYTES for both. W2: after applying an update, when the live text exceeds MAX_EDIT_BYTES UTF-8 bytes, delete that transaction's inserted ranges under the server's own client in the same entry lock, fan out both, and answer EditRefused { reason: "too_large" }.
        B22 (W2; D2): DocWriter::last_close returns bool (true when the text is on disk). On the last close the entry is dropped only when the writer reports it written or nothing is dirty; otherwise it stays with no subscribers, dirty, merging disk changes, and is dropped by finish_write(.., Some(hash)) when no subscriber remains. A reopen joins the retained entry (same incarnation, Opened.step2 from it).
        B23 (W2, W3; D12 receipt): after applying updates from a channel, queue LiveMessage::Ack { channel, state_vector } (yrs StateVector::encode_v1, base64) to that connection, coalesced to at most one per second per channel. The provider exposes onAck(fn(stateVector: Uint8Array)) on LiveDocHandle; live-writing's offline store uses it.
        B24 (W2): the role-drop hook (B9) also runs on plan 1's levels::on_level_change: for every subscriber of a document whose access depends on planner level (standalone plans and their briefs), recompute the effective access with plan 1's permits for EditDocuments and send RoleChanged when it no longer permits editing; a person who keeps edit rights through any grant or level is never sent it. The hook only enqueues; recomputing runs outside the hook's thread (D11).
        B25 (W4): editor-binding.test.ts drives two EditorViews built with createSourceEditor over one relay on a text holding an emoji whose file had CRLF breaks (the live text is LF, D10): an edit on line 2 lands at the same character in both views and in the server double's Y.Text.
        B26 (main agent): add the B16-B24 checks to the REVIEW FOCUS: per-recipient channel encoding, no sync step 2 after a refusal, seq-ordered delivery with no LiveDocs lock held, the closed-document paths of save_as and replace_as holding the registry slot.
        CONTRACT SURFACE: Rust contracts in loom/src/plan_server/live/docs/contract_tests.rs call LiveDocs through a test constructor LiveDocs::for_tests(root: &Path, roles: Arc<dyn Fn(&PersonId, &Path) -> Option<FeatureRole> + Send + Sync>) and a Peer { conn: ConnId, person: PersonId } handle: LiveDocs::open(&peer, path: &str /*doc-relative*/) -> Result<Opened { channel: u16, incarnation: String, editable: bool, step2: Vec<u8> }, Refusal>, LiveDocs::frame(&peer, bytes: &[u8]) -> FrameOutcome { Applied | Refused(Refusal) | Dropped }, LiveDocs::close(&peer, channel), LiveDocs::text(path) -> Option<String>, LiveDocs::spans(path) -> Option<Vec<AuthorSpan>>, LiveDocs::awareness(path) -> Vec<(u64, PersonId)>, LiveDocs::apply_as(path, author, new_text), and LiveDocs::tapped_for_tests(root, roles) -> (Arc<LiveDocs>, Arc<Taps>) where Taps::sent(conn: ConnId) -> Vec<Sent> (Sent::Binary(Vec<u8>) | Sent::Json(PlanMessage), everything LiveDocs queued for that connection) and Taps::events() -> Vec<LiveEvent> record what a hub and LiveEvents would carry (for_tests is tapped_for_tests without the taps); FeatureRole is plan 1's hosted::access::FeatureRole (Viewer, Commenter, Editor, Owner); the closure returns Some(Viewer) for a person with no grant and None only for a path in a missing feature, as plan 1's role_of does. Frames are built with live::frame::encode(kind, channel, payload); kind 0 payloads with yrs::sync::SyncMessage::encode_v1 (no outer Message tag) and kind 1 payloads with yrs::sync::AwarenessUpdate::encode_v1. The transport contracts in loom/src/plan_server/ws/contract_tests.rs drive run_connection(stream, conn, hub, max_inbound, running, on_message, on_binary, on_bad_frame) over a loopback TcpStream pair with a tungstenite client, as loom/src/plan_server/ws/tests.rs does (read it for the helper shapes; copy, never recall), queue binary frames with PlanHub::send_binary_to_conns, and build limits with Limits::new(max) and Limits::with_capacities(max, Capacities::HOSTED_PLANNER), taking slots with Slot::acquire(&limits, Lane::WebSocket). Web contracts in web/src/plan/live/live.contracts.test.ts (describe "live documents", run with cwd web) build each client with connectPlanSocket(store, { WebSocketImpl: Fake }) (web/src/plan/api/socket.ts; read its options, never recall) and its own Jotai store (two handles on one path in one store share one Y.Doc); the contract file's Fake relays frames between the two clients through a small in-file server double and delivers a Blob unless binaryType === "arraybuffer". EditorViews are built with createSourceEditor(parent, { doc: "", live: handle }) from web/src/plan/editor/codemirror.ts, never with liveBinding() directly, so a codemirror.ts that keeps history() for live documents fails the undo contract.
      files:
        - "loom/src/plan_server/hosted/access/frames.rs"
        - "loom/src/plan_server/hosted/access/commands.rs"
        - "loom/src/plan_server/live/**"
        - "loom/src/plan_server/services.rs"
        - "loom/src/plan_server/ws/**"
        - "loom/src/plan_server/wire/**"
        - "loom/src/plan_server/routes.rs"
        - "loom/src/plan_server/launch.rs"
        - "loom/src/plan_server/router.rs"
        - "loom/src/plan_server/files/save.rs"
        - "loom/src/web_server/ws.rs"
        - "loom/src/web_server/limits.rs"
        - "loom/src/commands/status/web/tests/errors.rs"
        - "web/src/plan/live/**"
        - "web/src/plan/api/socket.ts"
        - "web/src/plan/api/schema.ts"
        - "web/src/plan/api/schema-live.test.ts"
        - "web/src/plan/api/fixtures/**"
        - "web/src/plan/editor/codemirror.ts"
        - "web/src/plan/editor/source-editor.tsx"
        - "web/src/plan/editor/edit-mode.tsx"
        - "web/src/plan/editor/edit-body.tsx"
        - "web/src/plan/editor/edit-panels.tsx"
        - "web/src/plan/editor/edit-session.ts"
        - "web/src/plan/editor/edit-flow.ts"
        - "web/src/plan/markdown/render.tsx"
        - "web/src/plan/files/reading-column.tsx"
        - "web/src/plan/concept/passage.tsx"
        - "web/scripts/hosted/journey-claude-absent.mjs"
        - "web/scripts/hosted/journey-roles.mjs"
        - "web/package.json"
        - "web/bun.lock"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_cli"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test web_server_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib web_server::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib commands::status::web::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor src/plan/api src/plan/files src/plan/concept src/plan/markdown src/plan/members src/plan/hosted"
          timeout_secs: 1800
        - "node --check web/scripts/hosted/journey-claude-absent.mjs && node --check web/scripts/hosted/journey-roles.mjs"
        - command: "cd web && d=$(mktemp -d \"${TMPDIR:-/tmp}/live-bundle.XXXXXX\") && node_modules/.bin/vite build --outDir \"$d\" --emptyOutDir --logLevel error && LOOM_BUNDLE_CHECK_DIST=\"$d\" node scripts/bundle-check.mjs"
          timeout_secs: 900
      artifacts:
        - "loom/src/plan_server/live/frame.rs"
        - "loom/src/plan_server/live/docs/mod.rs"
        - "web/src/plan/live/provider.ts"
        - "web/src/plan/live/editor-binding.ts"
      reachable:
        - symbol: on_binary
          from: serve_websocket
          description: "binary frames reach live::on_binary from the planner's WebSocket loop (a struct such as LiveDocs gets no graph edges, so reachable names functions)"
        - symbol: install_live_docs
          from: install_all
          description: "live::install builds LiveDocs in install_live_docs, reached from install_all"
      wiring:
        - source: "web/src/plan/editor/codemirror.ts"
          pattern: "liveBinding("
          literal: true
          description: "the source editor's extensions bind a live document in hosted mode (codemirror.ts builds them; source-editor.tsx only passes the handle)"
        - source: "loom/src/plan_server/router.rs"
          pattern: "live::on_binary"
          literal: true
          description: "the planner's WebSocket loop hands binary frames to the live service"
        - source: "web/src/plan/editor/source-editor.tsx"
          pattern: "openLiveDoc("
          literal: true
          description: "the source editor opens the live document in hosted mode and passes the handle to createSourceEditor"
        - source: "web/src/plan/files/reading-column.tsx"
          pattern: "useLiveText("
          literal: true
          description: "the file-mode rendered view follows the live text"
        - source: "web/src/plan/concept/passage.tsx"
          pattern: "useLiveText("
          literal: true
          description: "concept source passages follow the live text"
        - source: "web/src/plan/editor/edit-body.tsx"
          pattern: "live/role-drop"
          literal: true
          description: "the editor mounts the role-drop handling"
        - source: "web/src/plan/api/socket.ts"
          pattern: "arraybuffer"
          literal: true
          description: "the plan socket receives binary frames"
        - source: "loom/src/plan_server/live/mod.rs"
          pattern: "on_level_change"
          literal: true
          description: "a planner level change recomputes edit rights of open standalone documents (B24)"
      contracts:
        - id: viewer-updates-are-refused
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::viewer_updates_are_refused
          scenario: "a TempDir with doc/product/f/a.md holding 'hello'; roles answer Viewer for person v and Editor for person e; both open 'product/f/a.md' (doc-relative): v's Opened.editable is false and e's is true (editable means the person may edit and the document is not locked); v sends a sync update frame inserting 'X' at 0: FrameOutcome is Refused and LiveDocs::text stays 'hello'; e sends the same update: Applied and the text is 'Xhello'"
          rejects: "a frame handler that applies every sync update from any opened channel and leaves the role check to the client's missing Edit button"
        - id: open-refuses-paths-outside-doc
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::open_refuses_paths_outside_doc
          scenario: "LiveDocs::open (doc-relative paths) for '../Cargo.toml', 'product/../../outside.md', 'product/f/missing.md', a symlink doc/product/f/link.md pointing at a file outside the TempDir, and a doc/product/f/big.md larger than files::doc::MAX_EDIT_BYTES: each returns a Refusal and no channel"
          rejects: "an open that joins the client path onto the root and reads whatever file it names, following .. or a symlink out of doc/"
        - id: unknown-channel-frames-are-dropped
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::unknown_channel_frames_are_dropped
          scenario: "peer A opens a.md (channel n); peer B opens b.md; A sends a sync update frame on B's channel number and on channel 999, and a frame of 2 bytes: each returns Dropped, both texts are unchanged and nothing panics"
          rejects: "a frame router that looks channels up in one global table, letting a tab write into a document another tab opened, or that indexes the payload without a length check"
        - id: reopen-after-last-close-reads-the-file
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::reopen_after_last_close_reads_the_file
          scenario: "peer opens a.md ('one'), closes it; the test rewrites the file to 'two' on disk; peer opens a.md again: LiveDocs::text is 'two' and the incarnation differs from the first open's"
          rejects: "a registry that keeps the yrs document cached after the last subscriber leaves and serves stale text on the next open"
        - id: hosted-planner-lifts-websocket-cap
          file: loom/src/plan_server/ws/contract_tests.rs
          test: plan_server::ws::contract_tests::hosted_planner_lifts_websocket_cap
          scenario: "Limits built with the hosted planner's capacities accept 200 WebSocket slots and refuse the 201st; Limits built with the dashboard's capacities refuse the 49th"
          rejects: "raising the shared MAX_WEBSOCKETS constant for every server, or leaving the hosted planner at 48"
        - id: queued-frame-leaves-within-50ms
          file: loom/src/plan_server/ws/contract_tests.rs
          test: plan_server::ws::contract_tests::queued_frame_leaves_within_50ms
          scenario: "run_connection on a loopback pair with an idle client (the contract asserts the loopback bind succeeds and never calls ws/tests.rs's skip(), which returns early where loopback is denied); ten binary frames are queued to the connection 300 ms apart through PlanHub::send_binary_to_conns; the median time from queueing to the client receiving a frame is under 50 ms and every frame arrives within 150 ms"
          rejects: "a connection loop that still blocks 250 ms in each read before sending queued frames (its median is about 125 ms)"
        - id: two-editors-see-each-others-typing
          file: web/src/plan/live/live.contracts.test.ts
          test: "live documents > two editors see each other's typing"
          cwd: web
          scenario: "two openLiveDoc handles for one path over a relay that forwards frames between two fake sockets and a server-side Y.Doc; typing 'a' in one handle's ytext appears in the other's ytext after the relay flushes"
          rejects: "a provider that never sends local updates, or sends them as text frames the socket parses as JSON"
        - id: undo-reverts-only-own-edits
          file: web/src/plan/live/live.contracts.test.ts
          test: "live documents > undo reverts only the person's own edits"
          cwd: web
          scenario: "two EditorViews built with the hosted live extensions over the relay; A types 'mine', B types 'theirs'; undo in A removes 'mine' and keeps 'theirs' in both views"
          rejects: "an editor that keeps CodeMirror's history() for live documents, so undo removes the other person's text"
        - id: authorship-spans-name-the-last-writer
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::authorship_spans_name_the_last_writer
          scenario: "doc/product/f/a.md holds 'base\\n'; editors p and q open it; p's update inserts 'PPPP' at 0, then q's inserts 'QQ' at 2; expanding LiveDocs::spans (zero-length runs skipped) into one author per byte gives p,p,q,q,p,p then Repository for the 5 bytes of 'base\\n'; then apply_as(path, Author::Claude { chat: 's1', turn: 's1/t1', asker: None }, 'PPQQPPBASE\\n'): the bytes of 'BASE' name Claude and every other byte keeps its author"
          rejects: "a tracker that credits a whole document or a whole update to one author, or that re-credits untouched text to the last writer"
        - id: locked-plan-refuses-updates
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::locked_plan_refuses_updates
          scenario: "the TempDir holds doc/plans/IN_PROGRESS-PLAN-x.md (a plan whose file name says it is running, so files::doc::editable is false) holding 'plan'; roles answer Editor for e; e opens it: Opened.editable is false; e sends a sync update inserting 'X' at 0: FrameOutcome is Refused and LiveDocs::text stays 'plan'"
          rejects: "an update path that checks the person's role but not the document's lock"
        - id: awareness-for-another-client-is-dropped
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::awareness_for_another_client_is_dropped
          scenario: "editors a and b open product/f/a.md; a sends an awareness update for client 11 with a cursor, b one for client 22; then a sends an awareness update for client 22 whose state is null, and one for client 11 whose user field names b: LiveDocs::awareness lists (11, a) and (22, b), and client 11's user is still a"
          rejects: "a relay that applies any client id a tab names, letting one tab remove or impersonate another person's cursor"
        - id: frames-are-encoded-per-recipient-channel
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::frames_are_encoded_per_recipient_channel
          scenario: "LiveDocs::tapped_for_tests; editor A opens product/f/a.md then product/f/b.md; editor B opens b.md then a.md, so each path has different channel numbers at A and B; A sends a sync update on its b.md channel inserting 'X': Taps::sent(B) holds a binary frame whose channel bytes are B's channel for b.md and whose payload applied to a fresh Utf16 doc seeded from B's Opened.step2 for b.md gives 'X' + b's text; nothing reaches B on its a.md channel; a third editor C opening b.md afterwards gets step2 containing 'X'"
          rejects: "a fan-out that encodes the frame once with the sender's channel and sends the same bytes to every subscriber, so B applies A's b.md update to its a.md document"
        - id: edit-batches-arrive-in-order-with-replaced-text
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::edit_batches_arrive_in_order_with_replaced_text
          scenario: "a.md holds 'alpha beta gamma delta\\n'; a subscribe_edits listener records every EditBatch; apply_as replaces 'beta' with 'BETA', then apply_as replaces 'gamma' with 'omega' (equal lengths): the listener saw seq n then n+1 for a.md, each batch's hunks carry removed and inserted text ('beta'/'BETA', 'gamma'/'omega'); map_range_batch over the second batch keeps the range of 'delta' Kept at its offset and returns Removed for the range of 'gamma'; map_range_batch over a batch replacing 'retention period is ninety days' with 'retention period is thirty days' keeps the range of 'retention period' Moved inside the replacement"
          rejects: "an EditBatch carrying only ranges and lengths, which cannot tell which words survived a replacement, or listeners called out of seq order"
        - id: replace-as-keeps-a-concurrent-keystroke
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::replace_as_keeps_a_concurrent_keystroke
          scenario: "a.md holds 'one two three\\n' and is open by editor p; the test reads the range of 'two'; p's sync update inserts 'Z' at 0; replace_as(a.md, Author::Suggestion{..}, range of 'two' shifted by 1, 'two', '2') returns Some and the text is 'Zone 2 three\\n'; replace_as with the unshifted range and expected 'two' returns None and changes nothing"
          rejects: "a replace that computes a whole new text from an earlier read and applies it with apply_as, reverting the keystroke made between the read and the call"
        - id: hosted-save-checks-the-live-text
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::hosted_save_checks_the_live_text
          scenario: "a.md holds 'base\\n' and is open by editor p, who types 'P' at 0 (not yet written); save_as(a.md, Author::Person(q), normalized_hash('base\\n'), 'saved\\n') answers Conflict with current_text 'Pbase\\n' and the live text is unchanged; save_as with normalized_hash('Pbase\\n') answers Saved and the live text is 'saved\\n' with spans naming q over the new bytes; for a closed b.md, save_as with the file's hash writes the file, and no Merged event follows the watcher batch for that write"
          rejects: "a hosted save that checks the hash against the file on disk while the live document holds newer unwritten text, or writes the file around the live document so the change returns as an unattributed outside edit"
        - id: oversized-update-is-reverted
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::oversized_update_is_reverted
          scenario: "a.md holds files::doc::MAX_EDIT_BYTES - 10 bytes (lines of 'a'); editor p sends one update inserting 20 bytes: FrameOutcome is Refused with reason too_large and LiveDocs::text has its old length; p then sends an update inserting 5 bytes: Applied"
          rejects: "a size check applied only to whole inbound messages, so many small updates grow the live document past the editable limit"
        - id: refused-edit-rebuilds-the-sender
          file: web/src/plan/live/live.contracts.test.ts
          test: "live documents > a refused edit rebuilds the sender's document from the server"
          cwd: web
          scenario: "two handles over the relay; the server double refuses every update from handle A with EditRefused { reason: 'role' }; A's ytext inserts 'X' at 0: after the refusal the subscribers of A's path hold a new handle whose ytext equals the server text (no 'X'), the old Y.Doc is destroyed, and B never sees 'X'"
          rejects: "a refusal answered with sync step 2 into the sender's optimistic document, which Yjs merges and which leaves the refused insert in the sender's editor"

    - id: live-writing
      name: "Writing to disk, merging disk changes, offline editing"
      summary: "Edits reach the file within about 2 seconds, Claude's and git's changes merge into open documents without losing anyone's typing, offline edits come back, and a restart loses at most 2 seconds of typing."
      stage_type: standard
      skills: ["loom-rust", "loom-concurrency", "loom-typescript", "loom-react"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["live-documents"]
      before_stage:
        - command: "test -f loom/src/plan_server/live/docs/mod.rs"
          exit_code: 0
          description: "the live document registry is in the tree"
      after_stage:
        - command: "rg -qF 'before_turn' loom/src/plan_session/bridge/flow.rs"
          exit_code: 0
          description: "the bridge writes open documents before delivering a turn"
        - command: "test -f loom/src/plan_server/live/disk/mod.rs"
          exit_code: 0
          description: "the disk merger exists"
      description: |
        Writing and merging stage of doc/plans/planner-collaboration/PLAN-hosted-live-collaboration.md. Read the plan's Decisions (D1, D2, D3), common.md (doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md), section 04 (doc/product/planner-collaboration/section_04.md), the live-spike decision memory "live-merge:" and every "interface-drift:" memory first.
        Use parallel subagents and skills to maximize performance.
        LANES (plan D9): every worker row runs on Codex with the model its Tier names (codex astra = gpt-6.2-astra, codex sol = gpt-6.2-sol) at effort xhigh, started through loom's Codex lane with its brief and common.md passed by absolute path. Split each unit into jobs of one concern, about four file changes each, in the brief's order; a unit's next job starts when its previous one returns; at most six Codex jobs run at once. Put every interface-drift memory that touches a brief into its job prompt; the landed name wins over the brief's. Codex compiles only: you run every test, cargo fmt and oxfmt after the jobs, and a brief's "passes" lines are your checks. A timed-out job is re-split against the partial tree, never sent again as it was. FIX CHAIN for a failing test or a review finding: a codex sol job with the output (codex astra first for a security, concurrency or data-loss finding); a second failure of the same test, or a finding still open after one fix, a codex astra job with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Every review round stays on loom-code-reviewer (opus).
        PATHS: working_dir is the repository root; Rust through --manifest-path loom/Cargo.toml, web through cd web.
        Start the workers in ONE message:
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | write scheduler, status, Ctrl-S and last-close writes, pre-turn write, write_now, SIGTERM step, validation after pause | codex astra | loom/src/plan_server/live/write/**; loom/src/plan_session/bridge/flow.rs; loom/src/plan_session/bridge/mod.rs; loom/src/plan_session/bridge/fake_host.rs; loom/src/plan_session/bridge/harness.rs; loom/src/plan_session/bridge/tests_before_turn.rs; loom/src/plan_server/chat/pins.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-writing/w1-writer.md |
        | W2 | watcher merge, own-write skip, Claude attribution, collision notices, removed and renamed files, offline merge route | codex astra | loom/src/plan_server/live/disk/**; loom/src/plan_server/wire/live_writing.rs; loom/src/plan_server/wire/tests_live_writing.rs; loom/src/plan_server/wire/fixtures/live-notice.json | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-writing/w2-disk.md |
        | W3 | status line, Ctrl-S, offline store and return merge, notices, validation header in hosted mode | codex sol | web/src/plan/live/status.tsx; web/src/plan/live/status.test.tsx; web/src/plan/live/offline-store.ts; web/src/plan/live/offline-store.test.ts; web/src/plan/live/offline-return.ts; web/src/plan/live/offline-return.test.ts; web/src/plan/live/notices.tsx; web/src/plan/live/notices.test.tsx; web/src/plan/editor/edit-toolbar-controls.tsx; web/src/plan/editor/edit-panels.tsx; web/src/plan/editor/edit-body.tsx; web/src/plan/editor/validation-panel.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-writing/w3-web.md |
        After W1 and W2 return, their registration goes in as one codex sol job (it passes 20 lines): loom/src/plan_server/live/mod.rs (install sets the writer with LiveDocs::set_writer, spawns loom-plan-live-write and loom-plan-live-disk per D11, registers the disk merger's batch hook and the shutdown step), loom/src/plan_server/wire/mod.rs, loom/src/plan_server/wire/message.rs (PlanMessage::LiveWriting, ClientMessage::LiveWriting, tagged per D12), loom/src/plan_server/wire/tests_schema.rs (their arms), loom/src/plan_server/ws/dispatch.rs, loom/src/plan_server/hosted/access/frames.rs (scope_of(ctx, msg) arm for PlanMessage::LiveWriting: FrameScope::Direct, delivered with hub.send_to_conn, never broadcast), loom/src/plan_server/hosted/access/commands.rs (check_command arm for ClientMessage::LiveWriting: WriteNow needs EditDocuments on its document), loom/src/plan_server/routes.rs (routes.extend(super::live::routes()) in all_routes) and the variants to web/src/plan/api/schema.ts with the fixture copied to web/src/plan/api/fixtures/live-notice.json and parsed in web/src/plan/api/schema-live-writing.test.ts.
        AFTER THE WORKERS: cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live::write:: plan_server::live::disk:: plan_session::bridge:: plan_server::chat::; cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor. Failures go into the FIX CHAIN in LANES. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom check beside the final review round. Do NOT rebuild web/dist.
        REVIEW FOCUS: no accepted edit can be lost on any path (failed write, removed file, overlap, restart, a merge racing a write); the planner's own writes are never merged back; the registry lock is never held across a disk write or a git call; the pre-turn write is bounded (2 s) and never blocks the bridge lock; solo mode's save path is untouched.
        MUTATION, INTEGRITY and MEMORY: as in live-documents. INTEGRITY: bridge tests change only by additions; wire/tests_schema.rs only gains arms.
        AMENDMENTS (pressure test 2026-12-03; they override common.md and the briefs; paste each one that touches a job's brief into that job's prompt):
        E1 (W1, D2 write safety): one write of a document is: take = LiveDocs::take_for_write(path); read the file; when its hash is neither take.synced_hash nor LiveDocs::is_written_hash, the file changed under the planner: call DiskMerger::merge_now(path) (W2's synchronous entry, the same merge a batch runs), then take again; never write over a disk change the live document has not merged. Convert the text to the document's line-break style (D10) and write with fs::safe_replace::replace_no_follow (never restore_no_follow, which creates a missing file and would bring back a removed document), then LiveDocs::finish_write(path, &take, Some(hash)); on an error finish_write(path, &take, None), keep the document dirty, retry on the next due tick, send the cant_write status and emit plan 1's operator-log warning (path and reason only, never text). The scheduler contract's written(path, outcome) gains taken_at: Instant, the time of the take: an edit after taken_at keeps the path due.
        E2 (W1): the writer thread is loom-plan-live-write (D11): it polls WriteScheduler::due on its 200 ms tick and writes outside every LiveDocs lock. write_now(path, reason) runs on the caller's thread and serialises with the writer thread through a per-path in-flight flag (a second caller waits for the first write to finish, up to 2 s). Plan validation needs no call from the writer: the write's own watcher batch reaches ValidationCache revalidation (files/validate.rs); confirm that path in a write/tests.rs case and add a call only if the batch path skips own writes.
        E3 (W1, bridge): flow.rs's private struct Paste gains closing: bool (from delivering.closing) and feature: Option<String> (from the session record), both filled in take_paste. TurnPins gains fn before_turn(&self, session_id: &str, feature: Option<&str>) {} (a default no-op body, so other TurnPins implementations keep compiling); deliver_step calls it after take_paste and before host.deliver when !paste.closing, holding no bridge lock. deliver_step runs on the bridge's single driver thread, so the 2 s bound delays every session's next step at most 2 s; write_feature returns when the bound passes and the remaining writes continue on loom-plan-live-write. TextPins remembers session id to feature from before_turn; LiveEvent::TurnStarted gains chat and asker (common.md pins only turn and feature): begin_turn emits TurnStarted { turn, chat, asker, feature } and end_turn emits TurnEnded { turn, chat, asker, paths }, with chat and asker from TextPins::set_turn_context(Box<dyn Fn(&str /*session id*/) -> (String, Option<PersonId>) + Send + Sync>), default (session id, None), which plan 3's room server replaces (feature None when no before_turn ran for the session; presence ignores it). The fake host harness is bridge/harness.rs (Harness) with the fake host in bridge/fake_host.rs; the before_turn contract's ordered log records the trait call and the fake host's deliver.
        E4 (W1): the hosted /api/save path that live-documents B8 built answers 409 when LiveDocs::mark_removed has run for the path. Ctrl-S in hosted mode reaches write_now through edit-body.tsx's onSave (codemirror.ts saveKeymap calls it): W3 routes it to ClientMessage::LiveWriting(WriteNow { path }) and shows the status in EditToolbar (edit-panels.tsx), which hosted mode renders without Save.
        E5 (W2): the batch hook only queues the Batch onto loom-plan-live-disk (D11) and returns; that thread reads files and calls LiveDocs::merge_from_disk outside every lock. DiskMerger::merge_now(path) runs the same merge on the caller's thread for E1. Changes are attributed with TurnFiles (Claude's turn when the path was named in a running turn, else Author::Repository).
        E6 (W2): Batch.removed for an open document: LiveDocs::mark_removed, the removed notice, LiveEvent::Removed { path, last_text, spans } with the unwritten text; for a discovered document nobody has open: LiveEvent::Removed with the TextStore's last text and one Author::Repository span (versions and plan 3 need both). The scheduler forgets a removed path. Batch.renamed: amendment E11.
        E7 (W2): POST /api/live/return is a RouteSpec in live::routes() (live/routes.rs, which live-versions extends), added to routes::all_routes with routes.extend(super::live::routes()); the table is the same in both modes, so every live handler answers 404 "No feature here." when the context has no Live (solo mode). It takes BodyKind::Bytes { max: 3 * 1024 * 1024, types: &["application/json"] } (BodyKind::Json caps at 8 KiB, web_server::http::MAX_BODY_BYTES, routes.rs:25); the handler parses { path, base_hash, base_text, text } with serde_json, checks EditDocuments on Target::of_doc(Path::new("doc").join(path)) (Target paths are repository-relative), and merges with live::text::merge3 into the open document through merge_from_disk (Author::Person) or into the closed file with replace_no_follow; it answers { overlaps } for the client's notice.
        E8 (W3): offline-store.ts stores per path { base_hash, base_text, text, saved_at } in IndexedDB (database loom-live, store edits); cd web && bun add -d fake-indexeddb, and offline-store.test.ts imports fake-indexeddb/auto (jsdom has no IndexedDB). A removed document shows read-only with the removed notice and a copy-text action.
        E9 (main agent): the REVIEW FOCUS also covers E1's merge-before-write rule and E3's lock-free call.
        E10 (W1, W2): live::install calls spawn_writer(ctx, &live) (spawns loom-plan-live-write) and install_disk_merger(ctx, &live) (registers the batch hook, spawns loom-plan-live-disk); the reachable checks name them, so confirm both with loom map --impact <fn> before the review. The test constructors the contracts use are pinned in the CONTRACT SURFACE; build exactly those. every worker keeps the contract session's #[cfg(test)] mod declarations as they are (change mod x; to pub mod x; when a sibling needs it, never add a second declaration), and after the freeze the main agent runs loom check <stage-id> --contracts once to confirm the frozen contracts compile and select tests.
        AMENDMENTS (review 2026-12-04; they override the first round, common.md and the briefs where they differ; paste each one that touches a job's brief into that job's prompt):
        E11 (W2, replaces E6's Batch.renamed paragraph and w2-disk.md and w3-web.md's rename items; section 04): a rename is a removal of the old path. For an open document: LiveDocs::mark_removed(from) (read-only, last text kept), the removed notice, LiveEvent::Removed { path: from, last_text, spans } carrying the unwritten text, the scheduler forgets from, and the editor stays on the old path read-only (the tab is never navigated; the notice links to the destination when it is a discovered document the person may read, opened as a fresh document from its file). Every rename, open or not, then emits LiveEvent::Moved { from, to } for history and plan 3's threads, unless the watcher paired the removed path with more than one same-hash candidate in that batch, in which case only Removed is emitted. LiveDocs::rekey is not called. A later reappearance of the old path opens from the file (section 04).
        E12 (W2, W3; D3): offline drafts. offline-store.ts keys each draft by [project, personId, path, draftId] (draftId random per tab per path, created when the tab first goes offline with unsynced edits) and stores { draft_id, base_hash, base_text, text, saved_at }; base_text advances only on the handle's onAck (live-documents B23) to the text whose own-client clock the acked state vector covers; the draft is deleted only after POST /api/live/return answers 200, and is retried on the next reconnect otherwise. The route body is { draft_id, path, base_hash, base_text, text }; W2 adds loom/src/plan_server/live/disk/receipts.rs with a SchemaPart for live_offline_receipts(draft_id TEXT PRIMARY KEY, person TEXT NOT NULL, path TEXT NOT NULL, overlaps TEXT NOT NULL, applied_at TEXT NOT NULL), listed in records::schema::all_parts() (loom/src/plan_server/records/schema.rs, in this stage's files) and pruned of rows older than 7 days on install; a draft_id already recorded for the same person answers the stored overlaps and applies nothing.
        E13 (W2; W2 also owns loom/src/plan_server/live/docs/offline.rs): LiveDocs::merge_offline(path, author, base_text, mine) -> Result<Merge3>: open, under the entry lock read the live text as theirs, run live::text::merge3(base_text, mine, theirs) and apply the merged text's hunks against that same text in the same lock; closed, hold the path's registry slot (a first open waits) while reading the file, merging and writing with replace_no_follow. Before applying, the route checks: path discovered (files::doc::discovered), not locked (files::doc::editable), EditDocuments on Target::of_doc, and merged text at most MAX_EDIT_BYTES UTF-8 bytes; any failure answers 409 with the reason and leaves the draft in the browser. E7's "merges with live::text::merge3 into the open document through merge_from_disk" is replaced by merge_offline.
        E14 (W1; D2, D10): one write detects the break style from the file's current bytes (the same read that checks the hash) and writes in that style; finish_write installs the taken Base only for the exact text written (base_gen unchanged); DocWriter::last_close returns whether the text reached disk (live-documents B22), and a failed last-close write leaves the entry retained and due, retried on the next tick until it succeeds; the shutdown step writes retained entries too.
        E15 (W2; plan 3 amendments 4 and 5): a discovered document nobody has open that changes on disk emits LiveEvent::BeforeMerge { path, text: TextStore's text before the change, spans: one Author::Repository span } and then Merged { path, author, text, spans: one span naming author }, author from TurnFiles (the running turn's Claude author when the turn named the path, else Repository). WriteReason::{BeforeSettle, BeforeCommit} and WriteOutcome::{Written { hash }, Unchanged, NotOpen, Failed { reason }} are as common.md pins them; write_now(path, reason) -> Result<WriteOutcome>.
        E16 (main agent): pre_turn delivery stays as D2 decides (never postponed; Claude's file write after a failed pre-turn write merges as a concurrent branch, so unwritten edits survive). Openings reach deliver_step through take_paste like queued messages, so before_turn covers them; the before_turn contract's log includes an opening. Add E11-E15 to the REVIEW FOCUS.
        CONTRACT SURFACE: Rust contracts in loom/src/plan_server/live/write/contract_tests.rs use WriteScheduler::new(clock: Arc<dyn Fn() -> Instant + Send + Sync>) with edited(path), due(now) -> Vec<(PathBuf, WriteReason)> and written(path, outcome); and LiveDocs::for_tests (live-documents) with a writer whose disk_io can be made to fail through a test hook WriteFault::set(path, io::ErrorKind). The bridge contract in loom/src/plan_session/bridge/before_turn_contract_tests.rs uses the existing test harness (Harness in loom/src/plan_session/bridge/harness.rs, Harness::ready; FakeHost::delivered in loom/src/plan_session/bridge/fake_host.rs; copy their use from tests_queue.rs, never recall) and the TurnPins::before_turn(session_id, feature) signature of amendment E3 with a TurnPins test double that records before_turn calls into the same ordered log the fake host's deliver writes. Every write and disk contract builds its LiveDocs with LiveDocs::tapped_for_tests (live-documents) and reads statuses, notices and events through Taps::sent(conn) and Taps::events(); the writer is Writer::for_tests(docs: Arc<LiveDocs>, clock: Arc<dyn Fn() -> Instant + Send + Sync>) with tick() (one scheduler pass, writing what is due, on the calling thread) and write_now(path, reason), installed with LiveDocs::set_writer; the shutdown contract calls write::shutdown_hook(&Arc<LiveDocs>) -> ShutdownHook and runs its drain (plan 1's ShutdownHook { name, drain, abort }). The bridge contract builds Bridge::new(config, host, Some(pins)) itself with its own TurnPins double (Harness::ready hard-wires FakePins at bridge/harness.rs:75) and orders before_turn against FakeHost::timed_calls (bridge/fake_host.rs:58) by Instant. Disk contracts in loom/src/plan_server/live/disk/contract_tests.rs use DiskMerger::for_tests(docs: Arc<LiveDocs>, turns: Arc<TurnFiles>) with on_batch(&Batch) and TurnFiles::begin(turn_key, chat, asker), named(turn_key, path), end(turn_key). Web contracts in web/src/plan/live/writing.contracts.test.ts use offline-store.ts save(path, {base, mine}) / take(path) over fake-indexeddb only if already installed, else over the in-memory Store the module exports for tests, and offline-return.ts returnPlan(base, mine, theirs) -> {text, overlaps}.
      files:
        - "loom/src/plan_server/hosted/access/frames.rs"
        - "loom/src/plan_server/hosted/access/commands.rs"
        - "loom/src/plan_server/live/write/**"
        - "loom/src/plan_server/live/disk/**"
        - "loom/src/plan_server/live/docs/**"
        - "loom/src/plan_server/live/mod.rs"
        - "loom/src/plan_server/live/routes.rs"
        - "loom/src/plan_server/live/server_contract_tests.rs"
        - "loom/src/plan_server/records/schema.rs"
        - "loom/src/plan_server/wire/tests_live_writing.rs"
        - "loom/src/plan_server/wire/tests_schema.rs"
        - "loom/src/plan_server/files/save.rs"
        - "loom/src/plan_session/bridge/harness.rs"
        - "loom/src/plan_server/wire/live_writing.rs"
        - "loom/src/plan_server/routes.rs"
        - "loom/src/plan_server/wire/mod.rs"
        - "loom/src/plan_server/wire/message.rs"
        - "loom/src/plan_server/ws/dispatch.rs"
        - "loom/src/plan_server/wire/fixtures/**"
        - "loom/src/plan_session/bridge/flow.rs"
        - "loom/src/plan_session/bridge/mod.rs"
        - "loom/src/plan_session/bridge/fake_host.rs"
        - "loom/src/plan_session/bridge/tests_before_turn.rs"
        - "loom/src/plan_session/bridge/before_turn_contract_tests.rs"
        - "loom/src/plan_server/chat/pins.rs"
        - "web/src/plan/live/**"
        - "web/src/plan/api/schema.ts"
        - "web/src/plan/api/fixtures/**"
        - "web/src/plan/editor/edit-toolbar-controls.tsx"
        - "web/src/plan/editor/edit-panels.tsx"
        - "web/src/plan/editor/edit-body.tsx"
        - "web/src/plan/editor/validation-panel.tsx"
        - "web/src/plan/api/schema-live-writing.test.ts"
        - "web/package.json"
        - "web/bun.lock"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_core_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_session_bridge_runtime_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::bridge::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor src/plan/api src/plan/files src/plan/hosted"
          timeout_secs: 1800
        - command: "cd web && d=$(mktemp -d \"${TMPDIR:-/tmp}/live-bundle.XXXXXX\") && node_modules/.bin/vite build --outDir \"$d\" --emptyOutDir --logLevel error && LOOM_BUNDLE_CHECK_DIST=\"$d\" node scripts/bundle-check.mjs"
          timeout_secs: 900
      artifacts:
        - "loom/src/plan_server/live/write/scheduler.rs"
        - "loom/src/plan_server/live/disk/mod.rs"
        - "web/src/plan/live/status.tsx"
        - "web/src/plan/live/offline-store.ts"
      reachable:
        - symbol: spawn_writer
          from: install_all
          description: "live::install spawns loom-plan-live-write through spawn_writer"
        - symbol: install_disk_merger
          from: install_all
          description: "live::install registers the disk merger's batch hook through install_disk_merger"
      wiring:
        - source: "loom/src/plan_session/bridge/flow.rs"
          pattern: "before_turn("
          literal: true
          description: "the bridge calls the pre-turn write before delivering a message"
        - source: "loom/src/plan_server/live/mod.rs"
          pattern: "set_writer("
          literal: true
          description: "live::install hands LiveDocs the writer, so edits and last closes reach the scheduler"
        - source: "loom/src/plan_server/routes.rs"
          pattern: "live::routes()"
          literal: true
          description: "all_routes registers the live routes (the offline return route among them)"
        - source: "web/src/plan/live/offline-return.ts"
          pattern: "/api/live/return"
          literal: true
          description: "a returning tab posts its offline edits"
        - source: "web/src/plan/live/offline-store.ts"
          pattern: "onAck"
          literal: true
          description: "the offline base advances only on the server's acknowledgement (E12)"
      contracts:
        - id: continuous-typing-is-written-every-two-seconds
          file: loom/src/plan_server/live/write/contract_tests.rs
          test: plan_server::live::write::contract_tests::continuous_typing_is_written_every_two_seconds
          scenario: "WriteScheduler with an injected clock; edited(a.md) every 300 ms for 9 s: due() yields a.md with WriteReason::Interval at about 2 s, 4 s, 6 s and 8 s (each within 2.1 s of the first unwritten edit after the previous write); after edits stop, due() yields Pause 2 s after the last edit"
          rejects: "a debounce that writes only 2 s after typing stops, so continuous typing stays in memory until the burst ends"
        - id: failed-write-keeps-edits-and-retries
          file: loom/src/plan_server/live/write/contract_tests.rs
          test: plan_server::live::write::contract_tests::failed_write_keeps_edits_and_retries
          scenario: "an editor's update changes a.md; WriteFault makes the write fail with StorageFull: write_now returns Failed with a reason naming the error, every editor's channel receives a cant_write status, the file is unchanged; the fault is cleared and the next due write puts the edited text in the file"
          rejects: "a writer that marks the document clean after a failed write, so the edit is never retried"
        - id: own-write-is-not-merged-back
          file: loom/src/plan_server/live/disk/contract_tests.rs
          test: plan_server::live::disk::contract_tests::own_write_is_not_merged_back
          scenario: "an editor types 'abc' into a.md; the writer writes it; a watcher Batch reporting a.md changed is passed to on_batch: the live text is still exactly the edited text (no duplicate 'abc') and no Merged event is emitted"
          rejects: "a disk merger that treats the planner's own write as a repository change and merges it back, duplicating text or attributing it to the repository"
        - id: claude-change-is-attributed-to-the-turn
          file: loom/src/plan_server/live/disk/contract_tests.rs
          test: plan_server::live::disk::contract_tests::claude_change_is_attributed_to_the_turn
          scenario: "TurnFiles::begin('s1/t1', chat 's1', asker p) and named('s1/t1', a.md); a.md and b.md change on disk and a batch arrives: the Merged event for a.md has Author::Claude { chat: 's1', turn: 's1/t1', asker: Some(p) } and the one for b.md has Author::Repository"
          rejects: "attributing every change during a running turn to Claude, or every change to the repository"
        - id: collision-notice-reaches-only-the-typist
          file: loom/src/plan_server/live/disk/contract_tests.rs
          test: plan_server::live::disk::contract_tests::collision_notice_reaches_only_the_typist
          scenario: "persons p and q have a.md open; p types inside paragraph 2 after the last write; a Claude change rewrites paragraph 2 on disk: p's connection receives a notice 'Claude changed this passage while you were editing' naming the range and the turn; q receives none; both texts keep p's typing"
          rejects: "a notice broadcast to everyone with the document open, or none at all"
        - id: removed-file-turns-read-only-and-keeps-text
          file: loom/src/plan_server/live/disk/contract_tests.rs
          test: plan_server::live::disk::contract_tests::removed_file_turns_read_only_and_keeps_text
          scenario: "p types 'unsaved' into a.md; the file is deleted and a batch reports it removed: a Removed event carries last_text containing 'unsaved', p's channel receives the removed notice, and a later sync update from p is refused; p closes the document (the last close) and 3 s later a.md still does not exist"
          rejects: "a merger that drops the live document when its file goes, losing the unwritten edits, keeps accepting edits for a file that no longer exists, or lets the last-close write recreate the removed file"
        - id: pre-turn-write-runs-before-delivery
          file: loom/src/plan_session/bridge/before_turn_contract_tests.rs
          test: plan_session::bridge::before_turn_contract_tests::pre_turn_write_runs_before_delivery
          scenario: "the fake host harness starts a session and sends a message; the shared ordered log shows before_turn(session id) before the fake host's deliver of that message"
          rejects: "calling the pre-turn write from begin_turn, which fires on UserPromptSubmit after Claude already has the prompt"
        - id: offline-return-keeps-both-sides
          file: web/src/plan/live/writing.contracts.test.ts
          test: "offline return > keeps both sides of a passage changed while offline"
          cwd: web
          scenario: "returnPlan(base 'a b c', mine 'a B c', theirs 'a 2 c'): the text contains both 'B' and '2' and overlaps has one range; returnPlan with mine changing 'a' and theirs changing 'c' yields both changes and no overlap"
          rejects: "a return that sends the tab's current text as the new document text, overwriting what others wrote meanwhile"
        - id: shutdown-step-writes-pending-text
          file: loom/src/plan_server/live/write/contract_tests.rs
          test: plan_server::live::write::contract_tests::shutdown_step_writes_pending_text
          scenario: "an editor's update changes a.md and no write has run; the live service's registered shutdown write step runs: the file holds the edited text when the step returns"
          rejects: "a shutdown path that relies on the scheduler's next tick, which never comes once the process exits"
        - id: disk-merge-after-own-write-keeps-text-once
          file: loom/src/plan_server/live/disk/contract_tests.rs
          test: plan_server::live::disk::contract_tests::disk_merge_after_own_write_keeps_text_once
          scenario: "a.md holds 'one\n'; p types 'two\n' at the end; the writer writes 'one\ntwo\n'; then a repository change rewrites the file to 'zero\none\ntwo\n' and a batch arrives: the live text is exactly 'zero\none\ntwo\n' ('two' appears once) and the Merged event's spans give 'zero\n' to Author::Repository"
          rejects: "a merger whose base stays at the text before the planner's own write, so the next disk merge re-inserts the already-written edit"
        - id: write-never-overwrites-an-unmerged-disk-change
          file: loom/src/plan_server/live/write/contract_tests.rs
          test: plan_server::live::write::contract_tests::write_never_overwrites_an_unmerged_disk_change
          scenario: "a.md holds 'base\n' and is open; p types 'P' at 0; before any batch arrives the test writes 'base\nCLAUDE\n' to the file; write_now(a.md, CtrlS): the file holds both 'Pbase' and 'CLAUDE' and the live text equals the file"
          rejects: "a writer that writes the live text over the file without checking the file's hash, discarding a change the watcher has not reported yet"
        - id: crlf-document-writes-back-crlf
          file: loom/src/plan_server/live/write/contract_tests.rs
          test: plan_server::live::write::contract_tests::crlf_document_writes_back_crlf
          scenario: "a.md holds 'one\r\ntwo\r\n'; p opens it (LiveDocs::text is 'one\ntwo\n') and types 'X' at 0; write_now: the file bytes are 'Xone\r\ntwo\r\n'; a batch for that write leaves the live text 'Xone\ntwo\n'"
          rejects: "a writer that writes LF over a CRLF file, rewriting every line, or a merger that treats the CR bytes as an edit"
        - id: live-service-writes-and-merges-in-a-running-server
          file: loom/src/plan_server/live/server_contract_tests.rs
          test: plan_server::live::server_contract_tests::live_service_writes_and_merges_in_a_running_server
          scenario: "a hosted planner started with plan 1's serve_hosted_with (tests/support.rs; read it, never recall) where ada edits feature alpha; ada's socket (connect_ws_as) sends ClientMessage::Live(Open { path: 'product/alpha/index.md' }), reads the opened reply, and sends a kind 0 frame on its channel holding a SyncMessage::Update inserting 'LIVE ' at 0: within 5 s the file on disk starts with 'LIVE '; the test then appends 'DISK\n' to the file: within 5 s ada's socket receives a kind 0 frame holding an update; a yrs Doc (OffsetKind::Utf16) that applied the sync step 2 frame following the opened reply, the test's own update and that update has text ending with 'DISK\n'"
          rejects: "a writer and disk merger whose unit tests pass but that live::install never starts, so no edit reaches the file and no disk change reaches a tab"
        - id: offline-return-merges-into-the-open-document
          file: loom/src/plan_server/live/server_contract_tests.rs
          test: plan_server::live::server_contract_tests::offline_return_merges_into_the_open_document
          scenario: "serve_hosted_with where ada and bo edit alpha; product/alpha/index.md holds 'one two three\\n'; bo's socket opens it and types 'B' at 0; ada posts /api/live/return (post_as, application/json) with draft_id 'd1', base_text 'one two three\\n', text 'one TWO three\\n': the answer is 200 with no overlaps and within 5 s the file holds 'Bone TWO three\\n'; the same post again answers the same body and the file is unchanged ('TWO' once); a post by carl (viewer) answers 403 and changes nothing; a post whose merged text exceeds MAX_EDIT_BYTES answers 409"
          rejects: "an offline return checked only through the TypeScript merge preview, a route that applies a retried draft twice, or one that skips the edit-right or size check"
        - id: renamed-file-keeps-old-editor-read-only
          file: loom/src/plan_server/live/disk/contract_tests.rs
          test: plan_server::live::disk::contract_tests::renamed_file_keeps_old_editor_read_only
          scenario: "p has product/f/a.md open and types 'unsaved' (not written); a.md is renamed on disk to product/f/b.md and a batch reports the rename: Taps::events holds Removed { path: a.md } whose last_text contains 'unsaved' and then Moved { from: a.md, to: b.md }; p's next sync update on a.md's channel is refused; LiveDocs::text(b.md) is None (nothing live moved); after p closes, neither a.md nor b.md gains 'unsaved' and a.md does not exist"
          rejects: "a rename that re-keys the live entry to the new path, keeps it writable and writes the old path's unwritten text into the destination"
        - id: failed-last-close-write-keeps-the-document
          file: loom/src/plan_server/live/write/contract_tests.rs
          test: plan_server::live::write::contract_tests::failed_last_close_write_keeps_the_document
          scenario: "p types 'kept' into a.md; WriteFault makes writes fail with StorageFull; p closes a.md (the last close): LiveDocs::text(a.md) still holds 'kept'; the fault clears and Writer::tick runs: the file holds 'kept' and LiveDocs::text(a.md) is None afterwards"
          rejects: "a last close that drops the live document even though its final write failed, losing the unwritten text"
        - id: closed-document-change-emits-merged
          file: loom/src/plan_server/live/disk/contract_tests.rs
          test: plan_server::live::disk::contract_tests::closed_document_change_emits_merged
          scenario: "nobody has b.md open; TurnFiles::begin('s1/t1', 's1', None) and named('s1/t1', b.md); b.md changes on disk from 'old\\n' to 'new\\n' and a batch arrives: Taps::events holds BeforeMerge { path: b.md, text: 'old\\n' } then Merged { path: b.md, author: Claude { turn: 's1/t1', .. }, text: 'new\\n' } with one span over the whole text"
          rejects: "a disk merger that handles only open documents, so an unopened document changed by Claude or the repository gets no version"
        - id: line-ending-change-on-disk-survives-the-next-write
          file: loom/src/plan_server/live/write/contract_tests.rs
          test: plan_server::live::write::contract_tests::line_ending_change_on_disk_survives_the_next_write
          scenario: "a.md holds 'one\\r\\ntwo\\r\\n' and is open; the test rewrites the file as 'one\\ntwo\\n' (no batch is reported: the normalised hash is equal); p types 'X' at 0 and write_now runs: the file bytes are 'Xone\\ntwo\\n'"
          rejects: "a writer that re-applies the break style remembered at open, reverting a line-ending conversion made on disk"

    - id: live-presence
      name: "Presence, pointers, cursors, colours and follow mode"
      summary: "People in a hosted feature see who is present and where, each other's pointers on the same words in every reading view, cursors in the editor, distinct identity colours, and can follow another person's view."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-accessibility"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["live-writing"]
      before_stage:
        - command: "test -f loom/src/plan_server/live/docs/mod.rs && test -f web/src/plan/live/provider.ts && test -f loom/src/plan_server/live/write/mod.rs"
          exit_code: 0
          description: "live documents, the web provider and the writer (whose TextPins emit the turn events Claude's presence follows) are in the tree"
      after_stage:
        - command: "test -f loom/src/plan_server/live/presence/registry.rs"
          exit_code: 0
          description: "the presence registry exists"
        - command: "rg -qF 'PresenceBar' web/src/plan/header/header.tsx"
          exit_code: 0
          description: "the header renders the presence bar"
      description: |
        Presence stage of doc/plans/planner-collaboration/PLAN-hosted-live-collaboration.md. Read the plan's Decisions (D6), Deferred points, common.md (doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md), section 03 (doc/product/planner-collaboration/section_03.md) and every "interface-drift:" memory first.
        Use parallel subagents and skills to maximize performance.
        LANES (plan D9): every worker row runs on Codex with the model its Tier names (codex astra = gpt-6.2-astra, codex sol = gpt-6.2-sol) at effort xhigh, started through loom's Codex lane with its brief and common.md passed by absolute path. Split each unit into jobs of one concern, about four file changes each, in the brief's order; a unit's next job starts when its previous one returns; at most six Codex jobs run at once. Put every interface-drift memory that touches a brief into its job prompt; the landed name wins over the brief's. Codex compiles only: you run every test, cargo fmt and oxfmt after the jobs, and a brief's "passes" lines are your checks. A timed-out job is re-split against the partial tree, never sent again as it was. FIX CHAIN for a failing test or a review finding: a codex sol job with the output (codex astra first for a security, concurrency or data-loss finding); a second failure of the same test, or a finding still open after one fix, a codex astra job with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Every review round stays on loom-code-reviewer (opus).
        PATHS: working_dir is the repository root; Rust through --manifest-path loom/Cargo.toml, web through cd web.
        Start the workers in ONE message:
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | presence registry, colours, pointer and view relay, follow chains, cursor awareness rewrite, Claude participant | codex sol | loom/src/plan_server/live/presence/**; loom/src/plan_server/wire/live_presence.rs; loom/src/plan_server/wire/tests_live_presence.rs; loom/src/plan_server/wire/fixtures/live-presence.json | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-presence/w1-server.md |
        | W2 | presence bar, tree avatars, follow banner and stop rules, palette, accessibility | codex sol | web/src/plan/live/presence-bar.tsx; web/src/plan/live/presence-bar.test.tsx; web/src/plan/live/presence-atoms.ts; web/src/plan/live/palette.ts; web/src/plan/live/palette.test.ts; web/src/plan/live/follow.tsx; web/src/plan/live/follow.test.tsx; web/src/plan/live/tree-avatars.tsx; web/src/plan/live/presence.css; web/src/plan/header/header.tsx; web/src/plan/files/tree-entry-extras.tsx; web/src/plan/members/presence.ts | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-presence/w2-bar.md |
        | W3 | pointers anchored to text with the source map, edge markers, interpolation, selection tints, editor cursor flags | codex sol | web/src/plan/live/pointers.tsx; web/src/plan/live/pointers.test.tsx; web/src/plan/live/source-map.ts; web/src/plan/live/source-map.test.ts; web/src/plan/live/pointer-frames.ts; web/src/plan/live/cursors.ts; web/src/plan/markdown/inline.tsx; web/src/plan/diff/rendered-diff.tsx; web/src/plan/files/reading-column.tsx; web/src/plan/concept/reading-column.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-presence/w3-pointers.md |
        After W1 returns, the presence registration goes in as one codex sol job (it passes 20 lines): loom/src/plan_server/live/mod.rs (pub presence: OnceLock<Arc<PresenceRegistry>> on Live; live::on_binary routes kinds 2 and 3, which travel on channel 0, to the registry and sends the relayed frame with hub.send_binary_to_conns; install constructs the registry, sets Live.presence, calls LiveDocs::set_colour_source with the registry's colour lookup, registers a hub on_close hook calling PresenceRegistry::leave, and spawns loom-plan-live-presence per D11), loom/src/plan_server/wire/mod.rs, loom/src/plan_server/wire/message.rs (ClientMessage::LivePresence, PlanMessage::LivePresence, tagged per D12), loom/src/plan_server/wire/tests_schema.rs (their arms in assert_exhaustive and all_client_messages), loom/src/plan_server/ws/dispatch.rs, loom/src/plan_server/hosted/access/frames.rs (scope_of(ctx, msg) arm for PlanMessage::LivePresence: FrameScope::Feature(feature)), loom/src/plan_server/hosted/access/commands.rs (check_command arm for ClientMessage::LivePresence: SeePresence on its feature, refusal through denied_text), the presence variants in web/src/plan/api/schema.ts, the fixture copied to web/src/plan/api/fixtures/live-presence.json and its parse case in web/src/plan/api/schema-live-presence.test.ts.
        AFTER THE WORKERS: cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live::presence:: plan_server::wire::; cd web && node_modules/.bin/vitest run src/plan/live src/plan/markdown src/plan/diff src/plan/header src/plan/files src/plan/members. Failures go into the FIX CHAIN in LANES. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom check beside the final review round. Do NOT rebuild web/dist.
        REVIEW FOCUS: identity is stamped from the connection and never read from a client frame; a hidden pointer never leaves the server; presence entries go after the grace and never grow without bound; colours meet the distance rule for 20 people; screen-reader names, reduced motion and keyboard reach of Follow, Stop and Go to.
        MUTATION, INTEGRITY and MEMORY: as in live-documents. INTEGRITY: header and tree tests change only by additions; wire/tests_schema.rs only gains arms.
        AMENDMENTS (pressure test 2026-12-03; they override common.md and the briefs; paste each one that touches a job's brief into that job's prompt):
        C1 (W1, W2): the hashed palette index is 1 + fnv1a32(person id bytes) % (PALETTE_LEN - 1) (index 0 is Claude's orange), computed by colours::hash_index in Rust and by the same function in web/src/plan/live/palette.ts, replacing the brief's SHA-256 rule; personColour(feature, personId, theme?) is synchronous and gives an absent person the same entry the server would.
        C2 (W1): Claude's entry is counted per running turn key from LiveEvent::TurnStarted { turn, chat, asker, feature } and TurnEnded: present while any turn of the feature runs, located at the latest turn's chat or document, removed when the feature's last running turn ends.
        C3 (W1): pointer (kind 2) and view (kind 3) frames travel on channel 0; their offsets, selection ends and scroll anchors are UTF-16 indices into the live text, relayed uninterpreted. The registry's tick runs on loom-plan-live-presence (100 ms, with the coalesced PresenceList push); when a person's entry goes after the grace, it calls LiveDocs::drop_awareness(person), and until then that person's editor cursors stay, marked away.
        C4 (W2): nothing is copied from aurora-ui or vnkt (they are not in the repository). palette.ts holds the 24 OKLCH entries of C9 with light and dark values, colourOf(index, theme), and presence.css defines --live-colour-0 to --live-colour-N for both themes (the awareness user.color strings of live-documents B5 refer to them). presence-bar.tsx exports PresenceAvatar({ feature, personId, name, avatar, size }) (picture, else initials on personColour, with a ring; plan 3's lists render it) and the bar uses it. Tests cover Claude's avatar and the "Share my pointer" toggle sending its command. tree-avatars.tsx gets tree-avatars.test.tsx.
        C5 (W3): mount <PointerOverlay> with one JSX line each in web/src/plan/files/reading-column.tsx (file mode), web/src/plan/concept/reading-column.tsx (concept column) and web/src/plan/diff/rendered-diff.tsx. Editor cursor flags and selection tints read the awareness user.color and colorLight that live-documents writes; an away cursor is drawn dimmed (section 04). Run-level data-src attributes in markdown/inline.tsx are separate from the block-level data-src-start/end live-documents added in markdown/render.tsx; do not rename either.
        C6 (main agent): the REVIEW FOCUS also covers the on_close leave hook and that kinds 2 and 3 never reach LiveDocs::frame.
        C7 (W1, W2): live::install calls install_presence(ctx, &live) (builds the registry, sets Live.presence and the colour source, registers the on_close hook, spawns loom-plan-live-presence); the reachable check names it, so confirm it with loom map --impact install_presence before the review. The PresenceRegistry methods and the web handler the contracts use are pinned in the CONTRACT SURFACE; build exactly those. every worker keeps the contract session's #[cfg(test)] mod declarations as they are (change mod x; to pub mod x; when a sibling needs it, never add a second declaration), and after the freeze the main agent runs loom check <stage-id> --contracts once to confirm the frozen contracts compile and select tests.
        AMENDMENTS (review 2026-12-04; they override the first round, common.md and the briefs where they differ; paste each one that touches a job's brief into that job's prompt):
        C8 (W1, W3; D12): anchors. PresenceCommand::Anchor { id, key } registers a sender-local id; the registry interns key per feature and gives it a feature-wide u16 id; relay_pointer rewrites the payload's anchor_id from the sender's id to the feature-wide id (a pointer naming an unregistered sender id is dropped) and returns, ahead of the pointer, any LivePresence::Anchors { feature, anchors: [(id, key)] } the receiver has not seen; join sends the feature's whole table. The web pointer layer resolves a received anchor_id through that table only.
        C9 (W1, W2; replaces C4's "at least 12" and w1-server.md's sizing): the palette has exactly 24 entries (index 0 Claude's orange) in web/src/plan/live/palette.json ({ index, light, dark, hsb: [h, s, b] } per entry); palette.ts imports it; Rust's colours::PALETTE_HSB holds the same 24 hsb triples, and a Rust test reads ../web/src/plan/live/palette.json from CARGO_MANIFEST_DIR at test time and asserts equality, so the two never drift. MIN_COLOUR_DISTANCE is chosen so the 23 person entries are pairwise above it; with 23 or fewer people present everyone gets a distinct colour meeting the distance; past 23, assign gives the entry used by the fewest people present (lowest index on a tie). The REVIEW FOCUS "colours meet the distance rule for 20 people" stands. Avatar hover and focus details use the bar's own popover built in presence-bar.tsx; nothing is imported from web/src/aurora-ui beyond its theme tokens and feedback components.
        C10 (main agent): add C8 and C9 to the REVIEW FOCUS.
        CONTRACT SURFACE: Rust contracts in loom/src/plan_server/live/presence/contract_tests.rs use PresenceRegistry::new(clock: Arc<dyn Fn() -> Instant + Send + Sync>) with join(conn: ConnId, person: &PersonId, feature: &str, location: Location), leave(conn), touch(conn, location), tick(), list(feature) -> Vec<PresenceEntry { person, colour: Colour, location, away: bool }>, relay_pointer(conn, payload: &[u8]) -> Option<(Vec<ConnId>, Vec<u8>)> (takes the kind 2 payload without the frame header; returns the payload others receive, which begins with the sender's slot_of(feature, person) as a u16 little-endian whatever the client sent), relay_view(conn, payload: &[u8]) -> Option<(Vec<ConnId>, Vec<u8>)> (to that person's followers only), set_share_pointer(conn, on: bool), slot_of(feature: &str, person: &PersonId) -> u16, follow(conn, target: &PersonId) -> FollowTarget, following(conn) -> Option<PersonId> (a follow ends when the target's entry goes, after the 30 s grace), and Location::page(label), Location::document(path, editing), Location::chat(id, name), plus colours::assign(present: &[(PersonId, Colour)], newcomer: &PersonId) -> Colour and colours::distance(a, b) -> f32 over PALETTE_HSB. Web contracts in web/src/plan/live/presence.contracts.test.tsx render Markdown through web/src/plan/markdown and use source-map.ts offsetAt(node, offset) -> number | null and pointAt(root, sourceOffset) -> {node, offset} | null; the Roles dialog contract renders plan 1's real RolesDialog (web/src/plan/members/roles-dialog.tsx, GET /api/roles answered by a stubbed fetch as plan 1's members.contracts.test.tsx does; read it, never recall) and feeds PresenceList messages through handlePresenceList(store, msg) from web/src/plan/live/presence-atoms.ts, the handler socket.ts subscribes for live_presence frames (wired below).
      files:
        - "loom/src/plan_server/hosted/access/frames.rs"
        - "loom/src/plan_server/hosted/access/commands.rs"
        - "loom/src/plan_server/live/presence/**"
        - "loom/src/plan_server/live/mod.rs"
        - "loom/src/plan_server/live/docs/**"
        - "loom/src/plan_server/wire/live_presence.rs"
        - "loom/src/plan_server/wire/tests_live_presence.rs"
        - "loom/src/plan_server/wire/tests_schema.rs"
        - "loom/src/plan_server/wire/mod.rs"
        - "loom/src/plan_server/wire/message.rs"
        - "loom/src/plan_server/ws/dispatch.rs"
        - "loom/src/plan_server/wire/fixtures/**"
        - "web/src/plan/live/**"
        - "web/src/plan/api/schema.ts"
        - "web/src/plan/api/schema-live-presence.test.ts"
        - "web/src/plan/api/fixtures/**"
        - "web/src/plan/header/header.tsx"
        - "web/src/plan/files/tree-entry-extras.tsx"
        - "web/src/plan/files/reading-column.tsx"
        - "web/src/plan/concept/reading-column.tsx"
        - "web/src/plan/members/presence.ts"
        - "web/src/plan/markdown/inline.tsx"
        - "web/src/plan/diff/rendered-diff.tsx"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/live src/plan/markdown src/plan/diff src/plan/header src/plan/files src/plan/concept src/plan/members src/plan/api src/plan/hosted"
          timeout_secs: 1800
        - command: "cd web && d=$(mktemp -d \"${TMPDIR:-/tmp}/live-bundle.XXXXXX\") && node_modules/.bin/vite build --outDir \"$d\" --emptyOutDir --logLevel error && LOOM_BUNDLE_CHECK_DIST=\"$d\" node scripts/bundle-check.mjs"
          timeout_secs: 900
      artifacts:
        - "loom/src/plan_server/live/presence/mod.rs"
        - "web/src/plan/live/presence-bar.tsx"
        - "web/src/plan/live/pointers.tsx"
        - "web/src/plan/live/source-map.ts"
      reachable:
        - symbol: install_presence
          from: install_all
          description: "live::install builds the presence registry and spawns its thread through install_presence"
      wiring:
        - source: "web/src/plan/header/header.tsx"
          pattern: "<PresenceBar"
          literal: true
          description: "the feature header renders the presence bar in hosted mode"
        - source: "web/src/plan/files/reading-column.tsx"
          pattern: "<PointerOverlay"
          literal: true
          description: "file mode shows pointers"
        - source: "web/src/plan/concept/reading-column.tsx"
          pattern: "<PointerOverlay"
          literal: true
          description: "the concept column shows pointers"
        - source: "web/src/plan/diff/rendered-diff.tsx"
          pattern: "<PointerOverlay"
          literal: true
          description: "rendered diffs show pointers"
        - source: "web/src/plan/api/socket.ts"
          pattern: "handlePresenceList"
          literal: true
          description: "the socket hands presence lists to the presence atoms"
        - source: "web/src/plan/files/tree-entry-extras.tsx"
          pattern: "<TreeAvatars"
          literal: true
          description: "the file tree shows who is in each document"
        - source: "loom/src/plan_server/live/mod.rs"
          pattern: "set_colour_source("
          literal: true
          description: "editor cursors take the presence colours"
        - source: "web/src/plan/markdown/inline.tsx"
          pattern: "data-src"
          literal: true
          description: "rendered text runs carry their source offsets for pointer anchoring"
      contracts:
        - id: presence-is-per-person-not-per-tab
          file: loom/src/plan_server/live/presence/contract_tests.rs
          test: plan_server::live::presence::contract_tests::presence_is_per_person_not_per_tab
          scenario: "person p joins feature f from conn 1 at section_01.md and conn 2 at section_02.md, then touches conn 1 at index.md: list(f) holds one entry for p with location index.md"
          rejects: "a registry keyed by connection that shows one avatar per tab, or one that keeps the first tab's location"
        - id: presence-survives-a-reload-within-grace
          file: loom/src/plan_server/live/presence/contract_tests.rs
          test: plan_server::live::presence::contract_tests::presence_survives_a_reload_within_grace
          scenario: "p joins on conn 1, leaves conn 1, the injected clock advances 20 s and tick runs: p is still listed; p joins on conn 2 and then leaves, the clock advances 31 s and tick runs: p is gone"
          rejects: "a registry that removes a person when their last connection closes, so a reload makes them leave and rejoin"
        - id: close-colours-are-pushed-apart
          file: loom/src/plan_server/live/presence/contract_tests.rs
          test: plan_server::live::presence::contract_tests::close_colours_are_pushed_apart
          scenario: "find two person ids whose hashed palette indices are equal or below the distance threshold (search ids p0..p999 in the test); with the first present, assign for the second returns a colour whose distance from the first is at least MIN_COLOUR_DISTANCE; with nobody present the second gets its hashed colour"
          rejects: "a colour that is only the hash of the stable id, so two people present together can share a colour"
        - id: pointer-identity-is-stamped-by-the-server
          file: loom/src/plan_server/live/presence/contract_tests.rs
          test: plan_server::live::presence::contract_tests::pointer_identity_is_stamped_by_the_server
          scenario: "p (conn 1) and q (conn 2) present on the same page; conn 1's pointer payload begins with the two bytes of slot_of(f, q): the relayed payload begins with slot_of(f, p) as u16 little-endian, followed by conn 1's payload, and goes to conn 2 only"
          rejects: "a relay that forwards the client's pointer bytes unchanged, letting one person's pointer appear under another's name"
        - id: hidden-pointer-is-not-relayed
          file: loom/src/plan_server/live/presence/contract_tests.rs
          test: plan_server::live::presence::contract_tests::hidden_pointer_is_not_relayed
          scenario: "p sets Share my pointer off; p's pointer frame yields no relay, p stays in list(f) with its location, and a follower of p still receives p's view frames"
          rejects: "hiding the pointer only in other people's browsers while the server still sends it"
        - id: follow-leads-to-the-front-of-the-chain
          file: loom/src/plan_server/live/presence/contract_tests.rs
          test: plan_server::live::presence::contract_tests::follow_leads_to_the_front_of_the_chain
          scenario: "c follows b, b follows a; follow(d's conn, b) returns a; when a leaves the feature, b's and d's follows end"
          rejects: "a follow that sends the follower to the person they clicked even when that person is following someone"
        - id: pointer-lands-on-the-same-word
          file: web/src/plan/live/presence.contracts.test.tsx
          test: "pointers > a source offset maps to the same word in two renderings"
          cwd: web
          scenario: "render the same Markdown ('# T\\n\\nSome **bold** retention text.') into two containers of different widths; offsetAt on the text node holding 'retention' at its start gives the source offset of 'retention'; pointAt on the other container for that offset returns a node whose text at the offset starts with 'retention'"
          rejects: "an offsetAt that returns the offset in the rendered text instead of the Markdown source offset (or a pointer carried as container coordinates), which lands on different words in different renderings"
        - id: roles-dialog-marks-present-people
          file: web/src/plan/live/presence.contracts.test.tsx
          test: "presence > the roles dialog marks the people the presence list holds"
          cwd: web
          scenario: "the Roles dialog of feature alpha is open with owner ada and editor bo listed; a PresenceList for alpha holding ada and bo (bo's second tab joined): bo's row shows 'Here now'; bo's last tab closes and the next PresenceList for alpha still holds bo (the server keeps bo through the 30-second grace, contract presence-survives-a-reload-within-grace): the mark stays; a PresenceList for beta without bo changes nothing; the PresenceList for alpha after the grace, without bo: the mark is gone"
          rejects: "a dialog whose presence atom nobody writes, one written per tab or per connection instead of per person, one cleared by another feature's list, or one that drops the mark on the first tab close inside the grace"
        - id: presence-list-reaches-a-second-socket
          file: loom/src/plan_server/live/presence/server_contract_tests.rs
          test: plan_server::live::presence::server_contract_tests::presence_list_reaches_a_second_socket
          scenario: "a hosted planner started with plan 1's serve_hosted_with (tests/support.rs; read it, never recall) where feature alpha has editors ada and bo; bo's socket is open (connect_ws_as); ada's socket sends ClientMessage::LivePresence(PresenceCommand::Here { feature: 'alpha', location: Document { path: 'product/alpha/index.md', editing: false }, hidden: false, input: true }): within 2 s bo's socket receives a live_presence PresenceList for alpha whose entries include ada; a socket of carl, who has no grant in alpha, receives no PresenceList for alpha within that time; a frame of kind 2 (pointer) sent by ada on channel 0 reaches bo's socket as a binary frame and never reaches carl's"
          rejects: "a registry with contract-passing unit tests that nothing installs, whose PresenceList never reaches a socket, or that leaks presence to a person outside the feature"
        - id: pointer-anchors-resolve-at-every-receiver
          file: loom/src/plan_server/live/presence/contract_tests.rs
          test: plan_server::live::presence::contract_tests::pointer_anchors_resolve_at_every_receiver
          scenario: "p (conn 1) registers Anchor { id: 5, key: 'doc:product/f/a.md' } and q (conn 2) registers Anchor { id: 9, key: 'doc:product/f/a.md' }; p's pointer payload names anchor 5: the relay to conn 2 carries the feature-wide id that q's own pointers on that key also carry after rewriting, and conn 2 receives Anchors naming that id with key 'doc:product/f/a.md' before the pointer; a late joiner r (conn 3) receives the whole table on join; a pointer naming an unregistered anchor id is not relayed"
          rejects: "a relay that forwards the sender's per-connection anchor id, which names nothing (or another document) at the receiver"
        - id: twenty-people-get-distinct-colours
          file: loom/src/plan_server/live/presence/contract_tests.rs
          test: plan_server::live::presence::contract_tests::twenty_people_get_distinct_colours
          scenario: "twenty person ids p0..p19 join feature f one after another through colours::assign: the twenty colours are pairwise distinct and every pair has distance at least MIN_COLOUR_DISTANCE; PALETTE_HSB equals the hsb triples of web/src/plan/live/palette.json read at test time"
          rejects: "a twelve-entry palette with a positive minimum distance, which cannot give twenty people distinct colours, or a Rust palette that drifts from the web palette"

    - id: live-versions
      name: "Version history on hidden refs, comparisons and restore"
      summary: "Each document gets an attributed version timeline kept in git, people compare any two versions with every changed passage named by who made it, and editors restore a version or one changed block."
      stage_type: standard
      skills: ["loom-rust", "loom-git-workflow", "loom-typescript", "loom-react"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["live-presence"]
      before_stage:
        - command: "test -f loom/src/plan_server/live/write/mod.rs && test -f web/src/plan/live/palette.ts && test -f loom/src/plan_server/live/presence/mod.rs"
          exit_code: 0
          description: "the writer that emits version triggers and presence's palette (the attribution colours) are in the tree"
      after_stage:
        - command: "rg -qF 'refs/loom/versions/' loom/src/plan_server/live/versions/git.rs"
          exit_code: 0
          description: "versions are kept on hidden refs"
        - command: "test -f web/src/plan/history/timeline.tsx"
          exit_code: 0
          description: "the History panel exists"
      description: |
        Version history stage of doc/plans/planner-collaboration/PLAN-hosted-live-collaboration.md. Read the plan's Decisions (D4, D5), common.md (doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md), section 07 (doc/product/planner-collaboration/section_07.md) and every "interface-drift:" memory first.
        Use parallel subagents and skills to maximize performance.
        LANES (plan D9): every worker row runs on Codex with the model its Tier names (codex astra = gpt-6.2-astra, codex sol = gpt-6.2-sol) at effort xhigh, started through loom's Codex lane with its brief and common.md passed by absolute path. Split each unit into jobs of one concern, about four file changes each, in the brief's order; a unit's next job starts when its previous one returns; at most six Codex jobs run at once. Put every interface-drift memory that touches a brief into its job prompt; the landed name wins over the brief's. Codex compiles only: you run every test, cargo fmt and oxfmt after the jobs, and a brief's "passes" lines are your checks. A timed-out job is re-split against the partial tree, never sent again as it was. FIX CHAIN for a failing test or a review finding: a codex sol job with the output (codex astra first for a security, concurrency or data-loss finding); a second failure of the same test, or a finding still open after one fix, a codex astra job with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Every review round stays on loom-code-reviewer (opus).
        PATHS: working_dir is the repository root; Rust through --manifest-path loom/Cargo.toml, web through cd web.
        Start the workers in ONE message:
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | git plumbing, records tables, authorship spans, triggers from LiveEvents, feature deletion | codex astra | loom/src/plan_server/records/schema.rs; loom/src/plan_server/live/versions/mod.rs; loom/src/plan_server/live/versions/git.rs; loom/src/plan_server/live/versions/scope.rs; loom/src/plan_server/live/versions/reindex.rs; loom/src/plan_server/live/versions/store.rs; loom/src/plan_server/live/versions/spans.rs; loom/src/plan_server/live/versions/triggers.rs; loom/src/plan_server/live/versions/tests.rs; loom/src/plan_server/live/versions/git_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-versions/w1-store.md |
        | W2 | routes: timeline, feature history, compare, restore, revert block, restore preview | codex sol | loom/src/plan_server/live/versions/routes.rs; loom/src/plan_server/live/versions/restore.rs; loom/src/plan_server/live/versions/route_tests.rs; loom/src/plan_server/wire/history.rs; loom/src/plan_server/wire/fixtures/history.json; web/src/plan/api/fixtures/history.json | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-versions/w2-routes.md |
        | W3 | History panel, feature history page, compare with attribution colours, restore confirmation, named comparisons in hosted mode | codex sol | web/src/plan/history/**; web/src/plan/diff/diff-view.tsx; web/src/plan/diff/open-diff.ts; web/src/plan/diff/diff-page.tsx; web/src/plan/trace/settled-changes.tsx; web/src/plan/router.tsx; web/src/plan/files/doc-heading-view.tsx; web/src/plan/files/reading-column.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-versions/w3-web.md |
        W2 starts against the Versions and store signatures pinned in its brief; it does not wait for W1. W1 owns live/versions/mod.rs and declares W2's modules there (mod routes; mod restore; #[cfg(test)] mod route_tests; #[cfg(test)] mod contract_tests; #[cfg(test)] mod route_contract_tests;) in its first job, so W2's files compile. After W1 and W2 return, the registration goes in as one codex sol job: loom/src/plan_server/live/mod.rs (pub versions: OnceLock<Arc<Versions>> on Live, set at install; Versions subscribes to LiveEvents; spawns loom-plan-versions per D11; runs Versions::reindex_refs once on that thread before its first queued request), loom/src/plan_server/live/routes.rs (live::routes() extends with the history routes), loom/src/plan_server/wire/mod.rs, and the history schema in web/src/plan/api/schema.ts with web/src/plan/api/schema-history.test.ts parsing web/src/plan/api/fixtures/history.json.
        AFTER THE WORKERS: cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live::versions:: plan_server::wire:: plan_server::routes::; cd web && node_modules/.bin/vitest run src/plan/history src/plan/diff src/plan/trace src/plan/router.test.tsx. Failures go into the FIX CHAIN in LANES. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom check beside the final review round. Do NOT rebuild web/dist.
        REVIEW FOCUS: git plumbing never touches HEAD, the user's index or the working tree (GIT_INDEX_FILE in a private temp file, commit-tree plus update-ref with the old value); ref names built from feature slugs pass git check-ref-format; every history route applies plan 1's read filter and every restore plan 1's role check; restore preserves the Settled: line; no unbounded git output read into memory (cat-file sizes checked against 1 MiB as files/diff.rs does).
        MUTATION, INTEGRITY and MEMORY: as in live-documents.
        AMENDMENTS (pressure test 2026-12-03; they override common.md and the briefs; paste each one that touches a job's brief into that job's prompt):
        F1 (W1, D5): live/versions/scope.rs holds scope_of(project, rel) -> Option<Scope> exactly as D5 states, and the ref names features/<feature> and plans/<plan-slug>; a document with no scope gets no versions and the History action is hidden for it. Blobs go in with git hash-object -w --no-filters -- <tempfile>, commits with unsigned commit-tree (-c commit.gpgsign=false) and update-ref <ref> <new> <old>, all under GIT_INDEX_FILE in a private TempDir, so HEAD, the index and the tree are never touched. The tables go in records/schema.rs as plan 1's records store registers tables (read plan 1's landed registration; record the name as interface-drift); reindex.rs holds Versions::reindex_refs (D5).
        F2 (W1, D11): Versions subscribes to LiveEvents and copies the text and spans when the event fires (TurnStarted, TurnEnded and LastClose read LiveDocs::text and LiveDocs::spans; the other events carry theirs), then queues make_from(path, kind, text, spans) to loom-plan-versions; make(path, kind) reads LiveDocs when the document is open, else the file. The triggers are section 07's: Pause (on Written { reason: Pause } or { reason: Shutdown }: the writer's pause write is the 2 s-after-the-last-edit moment, so Versions keeps no timers), LastClose, TurnStart (TurnStarted, for each open document of the feature), ClaudeTurn (TurnEnded, for each changed path), BeforeMerge, Merged (RepositoryChange or ClaudeTurn by its author), Removed (the last text, so a removed document keeps a final version), Restore. For a closed document a new version's spans carry the previous version's spans through live::text::diff::hunks(prev, text), with only inserted runs taking the new author.
        F3 (W1): pin_current(path, by) returns latest(path) when the current text hashes to the last version's hash, else makes Edit { cause: Pause } from LiveDocs spans (by is never a contributor); turn_range(turn, path) starts at the turn's TurnStart version, else the newest version made before the turn started, and ends at its ClaudeTurn version; text_at reads the path stored in the version row (renames keep history readable). Moved re-keys rows to the new path.
        F4 (W2): every GET history route answers 200 with defaults when an optional parameter is missing, because plan 1's frozen viewer-reads-every-feature contract (tests/hosted_access_contracts.rs) calls every GET route of all_routes() with only feature= and path=: GET /api/history without before/kind/person lists the newest page; compare without from compares latest(path) with current (no versions: before and after are the current text and passages is empty), without to uses current; restore-preview without version uses latest(path) (none: open_by and running_turn only). from=settled resolves to the newest Settle version; with none, to the newest version whose text holds the current document's Settled: line (planning::trace::settle::settled_line, compared through settle::render); with none, the route answers 404 "No settled version." compare takes from: &VersionId as common.md pins it.
        F5 (W2): POST /api/history/restore refuses a locked document (files::doc::editable false, e.g. an IN_PROGRESS- or DONE- plan) with 409 and its reason; restore of a removed document recreates the file at the path stored in the version row through fs::safe_replace::restore_no_follow(root, rel, bytes, 0o644) (replace_no_follow never creates a file; restore_no_follow creates it, refuses a non-regular target and caps the size at safe_fs::MAX_LOG_BYTES, so check the text against files::doc::MAX_EDIT_BYTES first; create a missing parent directory under doc/ with fs::create_dir_all after check_relpath_syntax), then LiveDocs::apply_as when someone has it open. The VersionView wire shape is common.md's plus the plan's Interfaces list: { id, kind: "edit" | "claude_turn" | "settle" | "restore" | "repository_change" | "commit", made_at, people, chat, added, removed, settled }.
        F6 (W3): the History action goes on the document heading (web/src/plan/files/doc-heading-view.tsx) and opens HistoryPanel beside the reading column (web/src/plan/files/reading-column.tsx, one JSX line); attribution colours come from web/src/plan/live/palette.ts and personColour (live-presence), never a new palette.
        F8 (W1): live::install calls spawn_version_triggers(ctx, &live) (subscribes Versions to LiveEvents, sets Live.versions, spawns loom-plan-versions, queues reindex_refs first); the reachable check names it, so confirm it with loom map --impact spawn_version_triggers before the review. every worker keeps the contract session's #[cfg(test)] mod declarations as they are (change mod x; to pub mod x; when a sibling needs it, never add a second declaration), and after the freeze the main agent runs loom check <stage-id> --contracts once to confirm the frozen contracts compile and select tests.
        F7 (main agent): run plan 1's frozen tests/hosted_access_contracts.rs and the hosted suites (acceptance below) after the registration job; a route plan 1's tests reject is fixed in the route, never in plan 1's test.
        AMENDMENTS (review 2026-12-04; they override the first round, common.md and the briefs where they differ; paste each one that touches a job's brief into that job's prompt):
        F9 (W1, W2; D5, section 07 "every saved state is recoverable"): every LiveEvent::Written makes a version from the text it carries: reason Pause or Shutdown as Edit { cause: Pause }, every other reason as Edit { cause: Interval } (EditCause gains Interval). VersionRow gains group: VersionId, the first version of a burst (a burst ends at a Pause version or when version_pause_secs passes with no write); GET /api/history lists one entry per group with its newest version and checkpoints: n (VersionView gains checkpoints: number), and GET /api/history?group=<id> lists the group's versions; both answer 200 for a viewer with only feature= and path= (F4).
        F10 (W1; D5): publication order is hash-object and commit-tree, then update-ref <ref> <new> <old>, then the SQLite row in one Records::write; never the row first. A kill between update-ref and the row is repaired by reindex_refs at the next start. A test-only VersionFault::stop_after_ref(path) makes make() return after update-ref so the contract can reopen the store.
        F11 (W1, W2; D4): Passage { before: Range<usize>, after: Range<usize>, block: usize, author: Option<Author>, git_author: Option<String> } replaces common.md's Passage; a pure deletion has an empty after range at its position and author None; a branch commit version's passages name Author::Repository with git_author from git log --format=%an for that commit. VersionView and the web diff views show a deletion as removed, with the contributors of the versions between from and to.
        F12 (W2; restore of one block): POST /api/history/restore takes { path, version, block?: { to: "current" | <version id>, before: [start, end], after: [start, end] } }. The server recomputes compare(path, version, to), requires a passage with exactly those before and after ranges (else 400 "No such block."), maps after from to's text to the current text with live::text::position::map_range (Removed answers 409 "This passage changed since the comparison."), and applies text_at(version)[before] over the mapped range with LiveDocs::replace_as(path, Author::Person(by), mapped, expected = current[mapped], replacement) (None answers 409 and the client recompares); edits elsewhere stay. Versions::restore's block argument becomes Option<BlockRef { to: Side, before: Range<usize>, after: Range<usize> }>. A whole-version restore keeps the current Settled: line state: present lines stay where they are, and a Settled: line only the old version holds is not brought back.
        F13 (W1, W2; security): Versions::owns(path, &VersionId) -> Result<bool>: true for an id in this path's version rows (rows re-keyed by Moved count) or a commit on the checked-out branch (git merge-base --is-ancestor <id> HEAD) whose diff-tree touches doc/<rel>. Every history route (timeline group, compare from and to, restore-preview, restore, revert block) checks owns for every id it receives before reading a blob or text, and answers 404 "No such version." otherwise.
        F14 (W1; plan 3 amendment 3): turn endpoints are durable: a version_turns(turn TEXT, path TEXT, start_id TEXT, end_id TEXT, PRIMARY KEY (turn, path)) table in the versions SchemaPart; TurnStarted records the turn's start time and versions each open document of the feature (an unchanged text reuses latest, never remade); a closed document's BeforeMerge (live-writing E15) makes its baseline version when it has none; TurnEnded writes one row per changed path, start = the TurnStart version, else the newest version made before the turn started, else that baseline. turn_range reads the row. latest(path) and changed_since(path, id) consider hidden-ref versions and branch commits touching the path (git log -1 --format=%H%x00%ct -- doc/<rel>, compared by commit time with the version row's made_at). compare keeps from: &VersionId.
        F15 (W3; W3 also owns web/src/plan/trace/settled-changes.tsx and web/src/plan/diff/diff-page.tsx): the HistoryAction goes in the document heading's existing action row (doc-heading-view.tsx, the row reading-column.tsx renders at its heading); in hosted mode settled-changes.tsx fetches /api/history/compare?from=settled&to=current and diff-page.tsx renders history comparisons (attribution colours, deletions per F11) for its named comparisons (what a turn changed through turn_range, changes since settled, changed while open); solo mode keeps today's sources. web/src/plan/history/history-reach.test.tsx renders a hosted document view with stubbed fetches, clicks History (the panel requests /api/history for that path) and Changes since settled (requests from=settled).
        F16 (main agent): add F10-F13 to the REVIEW FOCUS (publication order, two-sided passages, block validation and mapping, version-id ownership before any blob read).
        CONTRACT SURFACE: Rust contracts in loom/src/plan_server/live/versions/contract_tests.rs use Versions::for_tests(root: &Path, db: Arc<records::Records>) (plan 1's records store, not Clone: build it with Arc::new(Records::open(dir, &records::schema::all_parts())?); read the landed names, never recall) over a TempDir git repository with isolated git config, and the pinned API: Versions::make(&self, path: &Path, kind: VersionKind) -> Result<Option<VersionId>> (spans taken from LiveDocs when the document is open, else one span naming the kind's author), the test-only Versions::make_with_spans(path, kind, spans: &[AuthorSpan]), Versions::for_tests_with(root, db, events: &LiveEvents, docs: &LiveDocs) (subscribes like install, spawns no thread) and drain_for_tests() (runs every queued request on the calling thread), timeline(&self, path, page: Page { before: Option<VersionId>, kind: Option<KindFilter>, person: Option<PersonId> }) -> Result<Vec<VersionRow>>, compare(&self, path, from: &VersionId, to: Side) -> Result<Comparison { before: String, after: String, passages: Vec<Passage> }> (Passage as amendment F11), restore(&self, docs: &LiveDocs, by: &PersonId, path, from: VersionId, block: Option<BlockRef>) -> Result<VersionId> (BlockRef as amendment F12), owns(&self, path, id: &VersionId) -> Result<bool> (F13), delete_feature(&self, feature: &str) -> Result<()>. VersionKind and Author as common.md pins them; Side { Version(VersionId), Current }. Route contracts call the routes through plan 1's request test helpers (serve_hosted_with(superowner, grants), get_as, post_as) as a commenter, as a viewer with no grant, and for a feature that is missing; they record versions with Versions::for_tests(server.ctx.root(), Records::of(&server.ctx).unwrap()) so the server reads the same rows, use the fixture features alpha and beta, and create any other file under server.ctx.root().
      files:
        - "loom/src/plan_server/records/schema.rs"
        - "loom/src/plan_server/live/versions/**"
        - "loom/src/plan_server/live/mod.rs"
        - "loom/src/plan_server/wire/history.rs"
        - "loom/src/plan_server/wire/mod.rs"
        - "loom/src/plan_server/wire/fixtures/**"
        - "loom/src/plan_server/routes.rs"
        - "loom/src/plan_server/live/routes.rs"
        - "loom/src/plan_server/live/docs/**"
        - "web/src/plan/history/**"
        - "web/src/plan/files/doc-heading-view.tsx"
        - "web/src/plan/files/reading-column.tsx"
        - "web/src/plan/api/schema-history.test.ts"
        - "web/src/plan/api/schema.ts"
        - "web/src/plan/api/fixtures/**"
        - "web/src/plan/diff/diff-view.tsx"
        - "web/src/plan/diff/open-diff.ts"
        - "web/src/plan/diff/diff-page.tsx"
        - "web/src/plan/trace/settled-changes.tsx"
        - "web/src/plan/router.tsx"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test --manifest-path loom/Cargo.toml --lib plan_server::"
          timeout_secs: 3600
        - command: "cargo test --manifest-path loom/Cargo.toml --test plan_server_contracts"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/history src/plan/diff src/plan/trace src/plan/files src/plan/api src/plan/hosted src/plan/router.test.tsx"
          timeout_secs: 1800
        - command: "cd web && d=$(mktemp -d \"${TMPDIR:-/tmp}/live-bundle.XXXXXX\") && node_modules/.bin/vite build --outDir \"$d\" --emptyOutDir --logLevel error && LOOM_BUNDLE_CHECK_DIST=\"$d\" node scripts/bundle-check.mjs"
          timeout_secs: 900
      artifacts:
        - "loom/src/plan_server/live/versions/git.rs"
        - "loom/src/plan_server/live/versions/routes.rs"
        - "web/src/plan/history/timeline.tsx"
      reachable:
        - symbol: spawn_version_triggers
          from: install_all
          description: "live::install subscribes Versions to LiveEvents and spawns loom-plan-versions through spawn_version_triggers"
      wiring:
        - source: "web/src/plan/router.tsx"
          pattern: "<HistoryPage"
          literal: true
          description: "the feature history page is routed"
        - source: "web/src/plan/files/doc-heading-view.tsx"
          pattern: "HistoryAction"
          literal: true
          description: "the document heading carries the History action"
        - source: "web/src/plan/files/reading-column.tsx"
          pattern: "<HistoryPanel"
          literal: true
          description: "the History panel opens beside the reading column"
        - source: "loom/src/plan_server/live/mod.rs"
          pattern: "reindex_refs("
          literal: true
          description: "install runs the startup reindex of hidden refs"
        - source: "web/src/plan/trace/settled-changes.tsx"
          pattern: "from=settled"
          literal: true
          description: "Changes since settled reads the history comparison in hosted mode"
      contracts:
        - id: version-commit-leaves-branch-index-and-tree-alone
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::version_commit_leaves_branch_index_and_tree_alone
          scenario: "a TempDir repository with one commit on main and doc/product/f/a.md; a.md is edited on disk and git add stages an unrelated file; make(a.md, Edit) returns Some(id): HEAD, the branch ref, git diff --cached --name-only and git status --porcelain are byte-identical before and after, refs/loom/versions/features/f points at id, and git show id:doc/product/f/a.md equals the edited file"
          rejects: "a version writer that runs git commit, git add or git stash, or uses the repository's own index"
        - id: unchanged-text-makes-no-version
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::unchanged_text_makes_no_version
          scenario: "make(a.md, Edit) twice with no change between: the first returns Some, the second None, and the timeline holds one row"
          rejects: "a version on every trigger, which fills the timeline with identical versions"
        - id: comparison-names-the-last-writer
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::comparison_names_the_last_writer
          scenario: "version v1 'one two three'; v2 written by p changes 'two' to 'TWO' (spans name p over 'TWO'); v3 written by q changes 'TWO' to 'deux' and 'three' to '3'; compare(v1, v3): the passage over 'deux' names q, the passage over '3' names q; compare(v1, v2): 'TWO' names p"
          rejects: "a comparison that lists contributors per version, or names the first writer of a passage changed several times"
        - id: restore-keeps-the-settled-line
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::restore_keeps_the_settled_line
          scenario: "v1 of a section with no Settled: line; the current text has 'Settled: abc123' as its third line and other edits; restore(v1) by an editor: the document text equals v1's text with the current Settled: line kept where it is, and a Restore row naming v1 heads the timeline; then v2 holds 'Settled: old999' as its third line, the current text has no Settled: line, and restore(v2) leaves the text with no Settled: line"
          rejects: "a restore that writes the old version's text verbatim, removing or bringing back a Settled: line"
        - id: removed-document-restores-at-its-last-path
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::removed_document_restores_at_its_last_path
          scenario: "versions exist for doc/product/f/gone.md; the file is deleted; the feature history lists gone.md; restore of its latest version recreates doc/product/f/gone.md with that text"
          rejects: "a history that drops documents whose file no longer exists, or a restore that needs the file to exist"
        - id: commenter-cannot-restore
          file: loom/src/plan_server/live/versions/route_contract_tests.rs
          test: plan_server::live::versions::route_contract_tests::commenter_cannot_restore
          scenario: "serve_hosted_with's fixture project (features alpha and beta; read tests/support.rs, never recall); a version exists for product/alpha/index.md; POST /api/history/restore of it by a person granted commenter on alpha: refused with plan 1's role refusal and the file unchanged; GET /api/history?path=product/alpha/index.md by the same commenter answers 200"
          rejects: "a restore route that checks only that the person is signed in"
        - id: missing-feature-gets-not-found-for-history
          file: loom/src/plan_server/live/versions/route_contract_tests.rs
          test: plan_server::live::versions::route_contract_tests::missing_feature_gets_not_found_for_history
          scenario: "serve_hosted_with's fixture project; versions are recorded for doc/product/beta/index.md, then beta's folder doc/product/beta is removed from the checkout; GET /api/history, /api/history/feature and /api/history/compare for beta's document, and the same routes for a feature name never created, each answer 404 with plan 1's NotFound body ('No feature here.') and no version text; GET /api/history for product/alpha/index.md by a signed-in person with no grant (a viewer) answers 200 with its versions"
          rejects: "history routes that answer from the version rows without checking that the feature exists, so a missing feature's history leaks, or routes that refuse a viewer because nothing was granted to them"
        - id: triggers-make-versions-at-section-07-moments
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::triggers_make_versions_at_section_07_moments
          scenario: "Versions::for_tests_with(root, db, &events, &docs) subscribed to a LiveEvents the test emits on, its queue run on the test thread by Versions::drain_for_tests(); for doc/product/f/a.md the test emits, changing the text between each: Written { reason: Pause }, LastClose, TurnStarted for feature f with a.md open, TurnEnded naming a.md, BeforeMerge, Merged with Author::Repository, Removed: the timeline holds, newest first, kinds Edit{Removed}, RepositoryChange, Edit{BeforeMerge}, ClaudeTurn, Edit{TurnStart}, Edit{LastClose}, Edit{Pause}, and each row's text equals the text the event carried or LiveDocs held when it fired, not the text when the queue ran"
          rejects: "a trigger set that versions only on Pause, or a queue that reads the text when it reaches the request so two quick events store the same text"
        - id: fresh-records-file-reindexes-hidden-refs
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::fresh_records_file_reindexes_hidden_refs
          scenario: "make three versions of doc/product/f/a.md; drop the records file and open a fresh one; timeline(a.md) is empty; reindex_refs(): timeline(a.md) holds three rows with the same commit ids, newest first, each with one span naming its author; a second reindex_refs() adds nothing"
          rejects: "a timeline that exists only in the records file, so a schema-hash change or a new records file loses every document's history although the commits are still on the hidden ref"
        - id: locked-plan-cannot-be-restored
          file: loom/src/plan_server/live/versions/route_contract_tests.rs
          test: plan_server::live::versions::route_contract_tests::locked_plan_cannot_be_restored
          scenario: "serve_hosted_with's fixture project plus doc/plans/PLAN-x.md (a standalone plan, scope Plan('x')) holding 'draft'; a version of it is made; the file is renamed to doc/plans/IN_PROGRESS-PLAN-x.md and rewritten to 'running'; ada, the superowner, posts /api/history/restore for that version with path=plans/IN_PROGRESS-PLAN-x.md: the answer is 409 naming the lock, and the file still holds 'running'"
          rejects: "a restore that checks the person's role but writes into a plan loom is running"
        - id: pause-version-appears-in-a-running-server
          file: loom/src/plan_server/live/versions/route_contract_tests.rs
          test: plan_server::live::versions::route_contract_tests::pause_version_appears_in_a_running_server
          scenario: "serve_hosted_with's fixture project where ada edits alpha; ada's socket (connect_ws_as) opens product/alpha/index.md and sends one kind 0 update inserting 'v2 ' at 0, then stays idle; within 8 s GET /api/history?path=product/alpha/index.md as ada lists a version whose kind is edit, and GET /api/history/compare?path=product/alpha/index.md&from=<that version's id>&to=current answers 200 with no passages; the hidden ref refs/loom/versions/features/alpha exists (git show-ref) and HEAD and git status --porcelain are unchanged"
          rejects: "a version store whose contracts pass through for_tests but that live::install never subscribes to the live events, so a running planner records no history"
        - id: foreign-version-id-is-not-found
          file: loom/src/plan_server/live/versions/route_contract_tests.rs
          test: plan_server::live::versions::route_contract_tests::foreign_version_id_is_not_found
          scenario: "serve_hosted_with's fixture project; a version v of product/beta/index.md exists; a commit c on another branch (git branch side; commit there) touches doc/product/alpha/index.md; as ada (superowner), GET /api/history/compare?path=product/alpha/index.md&from=<v> and &from=<c>, GET /api/history/restore-preview?path=product/alpha/index.md&version=<v>, and POST /api/history/restore for alpha's document with version v each answer 404 'No such version.' with no beta or side-branch text in the body, and alpha's file is unchanged; the same compare with the id of the fixture's initial commit (on the checked-out branch, touching alpha's document) answers 200"
          rejects: "routes that read any commit id the client names at the document's path, leaking text from another feature's version or another branch"
        - id: every-write-is-recoverable
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::every_write_is_recoverable
          scenario: "Versions::for_tests_with over a LiveEvents the test emits on; for a.md the test emits Written { reason: Interval } with 'one\\n', Written { reason: Interval } with 'one two\\n', then Written { reason: Pause } with 'one two three\\n' and drains: three versions exist, text_at returns each text, and the three share one group whose newest is the Pause version"
          rejects: "a version store that versions only pause writes, so intermediate saved states written while typing continues cannot be recovered"
        - id: interrupted-publication-is-repaired
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::interrupted_publication_is_repaired
          scenario: "VersionFault::stop_after_ref(a.md); make(a.md, Edit{Pause}) returns after update-ref: refs/loom/versions/features/f points at a new commit and timeline(a.md) lacks it; a new Versions over the same records file runs reindex_refs: timeline(a.md) lists that commit once; no row in the records file names a commit the hidden ref cannot reach"
          rejects: "a store that inserts the SQLite row before publishing the ref, or never repairs a commit whose row was lost"
        - id: revert-block-maps-through-later-typing
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::revert_block_maps_through_later_typing
          scenario: "v1 'alpha beta gamma\\n'; v2 'alpha BETA gamma\\n'; v3 'alpha BETA gamma delta\\n'; the live text (open) is 'NEW alpha BETA gamma delta\\n'; compare(v1, Version(v2)) has a passage before = range of 'beta' in v1, after = range of 'BETA' in v2; restore(v1, block Some(BlockRef { to: Version(v2), before, after })): the live text is 'NEW alpha beta gamma delta\\n' (the later 'NEW ' and ' delta' kept); a BlockRef whose ranges match no passage is refused; compare(v3, Version(v1)) has a deletion passage for ' delta' with an empty after range and author None"
          rejects: "a revert that applies the version's range at its old offsets in the current text, overwrites typing made after the comparison, or accepts any range the client names"
        - id: turn-range-covers-an-unopened-document
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::turn_range_covers_an_unopened_document
          scenario: "a.md is open and b.md has never been opened or versioned; TurnStarted for feature f (turn 's1/t1'); BeforeMerge then Merged for b.md (closed, live-writing E15) and Written for a.md; TurnEnded naming both; drain; a new Versions over the same records file: turn_range('s1/t1', b.md) returns (baseline, ClaudeTurn version) and turn_range('s1/t1', a.md) returns (TurnStart version, ClaudeTurn version); compare over each pair answers the turn's change"
          rejects: "turn ranges kept in memory, or a range that has no start for a document nobody had open when the turn began"
        - id: changed-since-sees-a-branch-commit
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::changed_since_sees_a_branch_commit
          scenario: "version v of a.md; then a branch commit changes a.md (git commit in the TempDir repository): changed_since(a.md, v) is true and latest(a.md) is that commit's id; pin_current(a.md, Author::Repository) returns that id when the live text matches it; compare(v, Version(<commit>)) names Author::Repository with git_author the commit's author name"
          rejects: "a changed_since or latest that reads only hidden-ref rows, missing changes committed on the branch"

    - id: live-quality-runs
      name: "Journeys, load runs and the restart run"
      summary: "Adds co-editing, presence, follow and history journeys to the hosted test harness, load runs for 20 people and 10 editors against the 200 ms target, a long-history run, and a restart run that checks at most 2 seconds of typing are lost."
      stage_type: standard
      skills: ["loom-e2e-testing", "loom-performance-testing", "loom-javascript", "loom-ci-cd"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["live-versions"]
      before_stage:
        - command: "test -f loom/src/plan_server/live/presence/registry.rs && test -f loom/src/plan_server/live/versions/mod.rs"
          exit_code: 0
          description: "every feature stage's code is in the tree"
      after_stage:
        - command: "rg -qF 'live-load' .github/workflows/nightly.yml"
          exit_code: 0
          description: "the nightly workflow runs the load lane"
        - command: "test -f web/scripts/hosted/journey-live-coediting.mjs"
          exit_code: 0
          description: "the live journeys exist"
      description: |
        Quality runs stage of doc/plans/planner-collaboration/PLAN-hosted-live-collaboration.md. Read the plan's D8, common.md and every "interface-drift:" memory (the harness entry point and how a journey signs in come from plan 1) first.
        Use parallel subagents and skills to maximize performance.
        LANES (plan D9): every worker row runs on Codex with the model its Tier names (codex astra = gpt-6.2-astra, codex sol = gpt-6.2-sol) at effort xhigh, started through loom's Codex lane with its brief and common.md passed by absolute path. Split each unit into jobs of one concern, about four file changes each, in the brief's order; a unit's next job starts when its previous one returns; at most six Codex jobs run at once. Put every interface-drift memory that touches a brief into its job prompt; the landed name wins over the brief's. Codex compiles only: you run every test, cargo fmt and oxfmt after the jobs, and a brief's "passes" lines are your checks. A timed-out job is re-split against the partial tree, never sent again as it was. FIX CHAIN for a failing test or a review finding: a codex sol job with the output (codex astra first for a security, concurrency or data-loss finding); a second failure of the same test, or a finding still open after one fix, a codex astra job with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Every review round stays on loom-code-reviewer (opus).
        PATHS: working_dir is the repository root.
        Start the workers in ONE message:
        | Worker | Role | Tier | Files owned | Shared context | Brief path |
        | ------ | ---- | ---- | ----------- | -------------- | ---------- |
        | W1 | browser journeys: co-editing with a scripted disk change, presence and follow, history and restore | codex sol | web/scripts/hosted/journey-live-*.mjs; web/scripts/hosted/live-kit.mjs; web/scripts/hosted/run-journeys.mjs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-quality-runs/w1-journeys.md |
        | W2 | protocol-level load runs, history run, restart run, statistics, nightly job | codex sol | web/scripts/live-load/**; web/scripts/live-restart.mjs; scripts/live-history-fixture.sh; .github/workflows/nightly.yml | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-quality-runs/w2-load.md |
        AFTER THE WORKERS: cd web && bun run build FIRST, then cargo build --manifest-path loom/Cargo.toml (the binary embeds web/dist at build time through loom/build/assets.rs; the other order runs the old web app), then run each journey (plan 1's four included, through scripts/hosted-journeys.sh loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys"), the restart run and a short load run (2 people, 30 s) from the session shell against loom/target/debug/loom through plan 1's harness; record each result and timing with loom memory note "quality-run: ...". A journey that cannot run in the stage sandbox (browser or socket denied) is recorded as such and runs in integration-verify; it is not dropped. Then cd web && node_modules/.bin/oxfmt; one loom check beside the final review round.
        REVIEW FOCUS: thresholds equal the specification's numbers (200 ms p95, 1 s first page, 2 s comparison, 2 s loss, 1 minute back); every run fails loudly on a missed threshold; no process outlives a run; no write outside the run's scratch directory.
        MUTATION, INTEGRITY and MEMORY: as in live-documents.
        AMENDMENTS (pressure test 2026-12-03; they override common.md and the briefs; paste each one that touches a job's brief into that job's prompt):
        G1 (main agent): after the runs, put web/dist back to HEAD with git restore --source=HEAD --worktree -- web/dist (this stage never commits web/dist; integration-verify builds and commits it), then git status --porcelain web/dist is empty.
        G2 (W1): register each journey-live-*.mjs in web/scripts/hosted/run-journeys.mjs the way plan 1 lists its journeys (read it, never recall), so scripts/hosted-journeys.sh and the CI "Hosted journeys" job run them; journeys sign in and grant roles only through plan 1's harness kit (web/scripts/hosted/harness.mjs: cookieFor, origin, plannerUrl, fetchAs, grant). A journey waits for the status line's "Saved" (live-writing) before reading the file, never a fixed sleep.
        G3 (W2): web/scripts/live-load/client.mjs exports connect({ url, origin, cookie }) -> { sendJson(obj), onJson(fn), sendBinary(bytes), onBinary(fn), openDoc(path), close() } (plan 3's room runs reuse it); it signs in with the harness's cookieFor and sends its Origin header, as plan 1's harness does, since the hosted planner refuses a WebSocket upgrade without both. Frames follow D12 (kind 0 payloads are y-protocols sync messages, built with yjs and y-protocols, which the web package already depends on).
        G6 (W2): the run CLIs are fixed: node web/scripts/live-load/run.mjs <loom binary> <scratch dir> [--people N] [--editors N] [--seconds N] (defaults 20, 10, 60), node web/scripts/live-load/history.mjs <loom binary> <scratch dir> [--versions N] (default 10000), node web/scripts/live-restart.mjs <loom binary> <scratch dir>; each starts its own hosted planner through plan 1's harness in the scratch dir, writes report.json there, prints the verdict, exits non-zero on a missed threshold, and kills every process it started on exit (a finally block and a SIGINT/SIGTERM handler).
        G4 (W2): the nightly job live-load follows the file's conventions: needs: changes; if: needs.changes.outputs.run == 'true' && github.event_name != 'pull_request' && (inputs.jobs == '' || inputs.jobs == 'all' || inputs.jobs == 'live-load'); add live-load to workflow_dispatch's jobs options; runs-on: ubuntu-latest (Chrome is preinstalled there); actions pinned by commit with tag comments copied from an existing job (scripts/tests/test_workflows.py test_actions_are_pinned_with_tag_comments); it runs scripts/live-history-fixture.sh, web/scripts/live-load/run.mjs, web/scripts/live-load/history.mjs and web/scripts/live-restart.mjs, and uploads the reports with actions/upload-artifact. The history fixture builds its hidden-ref commits with git fast-import and relies on D5's startup reindex for the rows; never write the records file directly.
        G5 (main agent): a browser or socket the stage sandbox denies is recorded with loom memory note "quality-run: <journey> blocked by <denial>" and runs in integration-verify and in the CI "Hosted journeys" job; that is no reason to skip the other runs.
        AMENDMENTS (review 2026-12-04; they override the first round and the briefs where they differ; paste each one that touches a job's brief into that job's prompt):
        G7 (W2, restart run): live-restart.mjs drives two protocol clients typing continuously, each keystroke an update the script timestamps when it sends it and marks accepted when the server's Ack (live-documents B23) covers it; it kills the planner with SIGKILL, reads the file while the process is down, and computes the loss as the span between the last accepted keystroke and the newest keystroke whose text the file holds; at most 2 s passes. Only then does it restart the planner, reconnect the clients, replay their offline text through /api/live/return, and measure time to the first accepted edit (at most 60 s) as a separate number. report.json carries both.
        G8 (W2, load and history runs): run.mjs and history.mjs grant every simulated editor the editor role on the fixture feature through the harness's grant before connecting, and sign in through cookieFor with the Origin header (G3). history.mjs takes --versions N (default 10000); it builds the hidden-ref history with scripts/live-history-fixture.sh, starts the planner, waits until GET /api/history?path=... lists at least min(N, 50) rows (the startup reindex has run), asserts the reindexed row count equals N through GET /api/history/feature, then times the first timeline page and a 1 MB comparison.
        G9 (W1, journeys): plan 1's fake claude only sleeps and writes no transcript, so no journey can produce a Claude-attributed change: journey-live-coediting.mjs's scripted file change is a repository change; it asserts A's typing survives next to the new text and that A gets no "Claude changed this passage" notice. Claude attribution and its notice stay proven by contracts claude-change-is-attributed-to-the-turn and collision-notice-reaches-only-the-typist.
        CONTRACT SURFACE: web/scripts/live-load/stats.contracts.test.mjs (vitest, the web package's runner; describe 'live load stats', it 'verdict fails on the 95th percentile, not the mean') imports percentile(samples: number[], p: number) -> number and verdict(report: {samples: number[], threshold_ms: number}) -> {p95: number, pass: boolean} from web/scripts/live-load/stats.mjs.
      files:
        - "web/scripts/hosted/journey-live-*.mjs"
        - "web/scripts/hosted/live-kit.mjs"
        - "web/scripts/hosted/run-journeys.mjs"
        - "web/scripts/live-load/**"
        - "web/scripts/live-restart.mjs"
        - "scripts/live-history-fixture.sh"
        - ".github/workflows/nightly.yml"
      acceptance:
        - "cd web && node_modules/.bin/oxfmt --check"
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/vitest run scripts/live-load"
        - "bash -n scripts/live-history-fixture.sh"
        - "for f in web/scripts/hosted/journey-live-*.mjs web/scripts/hosted/live-kit.mjs web/scripts/hosted/run-journeys.mjs web/scripts/live-load/*.mjs web/scripts/live-restart.mjs; do node --check \"$f\" || exit 1; done"
        - "test -f web/scripts/hosted/journey-live-coediting.mjs && test -f web/scripts/hosted/journey-live-presence.mjs && test -f web/scripts/hosted/journey-live-offline.mjs && test -f web/scripts/hosted/journey-live-history.mjs"
        - "rg -qF 'journey-live-' web/scripts/hosted/run-journeys.mjs"
        - "python3 -m unittest discover -s scripts/tests -p test_workflows.py"
        - command: "cargo build --manifest-path loom/Cargo.toml && d=$(mktemp -d \"${TMPDIR:-/tmp}/live-load.XXXXXX\") && node web/scripts/live-load/run.mjs loom/target/debug/loom \"$d\" --people 2 --editors 1 --seconds 20"
          timeout_secs: 1800
        - command: "d=$(mktemp -d \"${TMPDIR:-/tmp}/live-restart.XXXXXX\") && node web/scripts/live-restart.mjs loom/target/debug/loom \"$d\""
          timeout_secs: 600
        - command: "d=$(mktemp -d \"${TMPDIR:-/tmp}/live-history.XXXXXX\") && node web/scripts/live-load/history.mjs loom/target/debug/loom \"$d\" --versions 200"
          timeout_secs: 900
        - "test -z \"$(git status --porcelain web/dist)\""
      artifacts:
        - "web/scripts/hosted/journey-live-coediting.mjs"
        - "web/scripts/hosted/journey-live-presence.mjs"
        - "web/scripts/hosted/journey-live-offline.mjs"
        - "web/scripts/hosted/journey-live-history.mjs"
        - "web/scripts/live-load/run.mjs"
        - "web/scripts/live-load/client.mjs"
        - "web/scripts/live-load/history.mjs"
        - "web/scripts/live-restart.mjs"
      wiring:
        - source: ".github/workflows/nightly.yml"
          pattern: "(?m)^[^#\\n]*scripts/live-load/run\\.mjs"
          literal: false
          description: "the nightly workflow runs the live load run"
        - source: ".github/workflows/nightly.yml"
          pattern: "(?m)^[^#\\n]*scripts/live-load/history\\.mjs"
          literal: false
          description: "the nightly workflow runs the long-history run"
        - source: ".github/workflows/nightly.yml"
          pattern: "(?m)^[^#\\n]*scripts/live-restart\\.mjs"
          literal: false
          description: "the nightly workflow runs the restart run"
        - source: "web/scripts/hosted/run-journeys.mjs"
          pattern: "journey-live-"
          literal: true
          description: "the hosted journey runner runs the live journeys"
      contracts:
        - id: latency-report-uses-the-95th-percentile
          file: web/scripts/live-load/stats.contracts.test.mjs
          test: "live load stats > verdict fails on the 95th percentile, not the mean"
          cwd: web
          scenario: "samples of 100 values: 90 at 50 ms and 10 at 400 ms (mean 85 ms, p95 400 ms) with threshold 200: verdict pass is false and p95 is 400; 96 at 50 ms and 4 at 400 ms: pass is true"
          rejects: "a verdict computed from the mean or the median, which passes a run where one keystroke in ten arrives late"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Rebuilds the web bundle, runs the full Rust and web suites and the journeys and restart run on the built binary, reviews the plan with a security and concurrency focus, and checks the build against sections 03, 04 and 07."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-security-audit", "loom-concurrency"]
      implementers: ["claude"]
      working_dir: "."
      dependencies: ["live-quality-runs"]
      description: |
        Final verification of doc/plans/planner-collaboration/PLAN-hosted-live-collaboration.md (IN_PROGRESS- prefix during the run). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        LANES (plan D9): this stage NEVER uses Codex: no codex job, forwarder or loom subagents start --provider codex, for fixes or anything else. Fixes go through the FIX CHAIN, Claude agents only, spawned by agent type with the failure or finding and file:line evidence: loom-software-engineer (sonnet) first; loom-senior-software-engineer (opus, no effort override) first for a security, concurrency or data-loss finding and for a second attempt with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. You run every check. Every reviewer is loom-code-reviewer on opus, and each fix is re-reviewed.
        CONTEXT: the plan's Decisions and Deferred points, common.md (doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md), loom memory show --all (the "live-merge:", "interface-drift:" and "quality-run:" entries first), doc/loom/knowledge/INDEX.md and only the planner sections it points to.
        FIRST: cd web && bun run build, so web/dist matches the merged sources, then cargo build --manifest-path loom/Cargo.toml (the binary embeds web/dist at build time through loom/build/assets.rs, so it must follow the web build); stage web/dist with the stage's commit. Then run loom check integration-verify once. Zero tolerance; nothing is pre-existing.
        DEPENDENCY GATE (session shell): cd loom && cargo audit --no-fetch, and cargo deny --manifest-path loom/Cargo.toml --offline check advisories, both against the local advisory database (plan 1's integration-verify uses the same form; a sandbox-denied or missing database is disputed per CLAUDE.md Rule 13, never skipped). An advisory on yrs (RUSTSEC-2026-0215 smallstr is already ignored by live-spike), similar or a new web dependency is fixed, or ignored in loom/deny.toml [advisories].ignore with its id and reason, because CI's deny job runs the full cargo deny check; a loom memory note alone leaves CI red. Then ./scripts/flake-check.sh --runs 10 quota:: process:: verdict_apply_tests:: stalled_judge_tests:: plan_server::live:: plan_server::ws:: (filters passed on the command line replace the script's defaults, so the four defaults are repeated; the live merge fuzz test caps its own iterations) and cd web && bun run test:browser.
        FUNCTIONAL (session shell, after the builds, through plan 1's harness): run scripts/hosted-journeys.sh loom/target/debug/loom "$LOOM_SCRATCH_DIR/hosted-journeys" (plan 1's journeys and this plan's journey-live-* files), and confirm the CI "Hosted journeys" job is green on the reviewed SHA (gh run list --workflow ci.yml --commit <sha>) when the sandbox denies a browser, and web/scripts/live-restart.mjs against loom/target/debug/loom, web/scripts/live-load/history.mjs with --versions 2000, and a 60-second load run with 20 people and 10 editors; every journey passes, the restart run loses at most 2 s and is back within 1 minute, the load run's p95 is reported (a CI-runner p95 above 200 ms is recorded as loom memory note "quality-run: ..." for the nightly lane, which owns that threshold). Then confirm solo mode is unchanged: loom plan without --hosted shows the Save button and no presence bar, and a save still goes through POST /api/save.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents (opus): security (frame parsing and channel ownership, identity stamping, role checks on sync updates and restore, path handling in open and restore, git ref names from slugs, the read filter on every history route), concurrency (lock order across LiveDocs, the writer thread, the watcher hook and the bridge; no lock across disk or git I/O), data loss (every path where an accepted edit could vanish), architecture (nothing Yjs stored; solo paths untouched), test coverage. Fix every finding through the FIX CHAIN in LANES; every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason <what changed>.
        SPEC CONFORMANCE: read sections 03, 04 and 07 against the build; fix the code for each gap or record spec-conformance: decisions and questions.
        Record discoveries to loom memory for knowledge-distill, including every knowledge file contradicted by the tree: loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>".
      acceptance:
        - command: "LOOM_TEST_REQUIRE_SANDBOX_FREE=1 cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml && loom/target/debug/loom --version"
          timeout_secs: 1800
        - "cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources"
        - "python3 -m unittest discover -s scripts/tests -p test_workflows.py"
        - "cd web && node scripts/bundle-check.mjs"
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run"
          timeout_secs: 2400
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/planner-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r "$d" dist'
          timeout_secs: 900
      wiring_tests:
        - name: "the hosted journey smoke signs in and receives hello through the proxy"
          command: "d=$(mktemp -d \"${TMPDIR:-/tmp}/hosted-smoke.XXXXXX\") && scripts/hosted-journeys.sh --only http-smoke loom/target/debug/loom \"$d\""
          success_criteria:
            exit_code: 0
            stdout_contains: ["PASS"]
      files:
        - "web/dist/**"
        - "web/package.json"
        - "web/bun.lock"
        - "loom/**"
        - "web/src/**"
        - "web/scripts/**"
        - "scripts/**"
        - ".github/workflows/nightly.yml"
        - ".github/workflows/ci.yml"
        - "doc/product/planner-collaboration/section_03.md"
        - "doc/product/planner-collaboration/section_04.md"
        - "doc/product/planner-collaboration/section_07.md"

    - id: knowledge-distill
      name: "Knowledge Distillation"
      summary: "Records the live document model, the transport, the merge rule, the writer, presence and the version store in the planner knowledge, with the interfaces the next plan builds on."
      stage_type: knowledge-distill
      working_dir: "."
      dependencies: ["integration-verify"]
      description: |
        Curate all stage memories into permanent knowledge; update user docs. NEVER Claude Code auto-memory.
        SINGLE-AGENT: do NOT spawn subagents; memories are compact summaries; lean on them and keep code spot-reads narrow.
        START with loom memory pending --group; read the plan's Decisions and Deferred points (doc/plans/planner-collaboration/, by line range) and the knowledge sections they touch: architecture/plan-server.md (WebSocket, Shutdown, File mode, Presence and authoring: hosted mode does not use the holder), architecture/planner-web-shell.md (File-mode editor, Diff view), architecture/planning-session-bridge.md (the before_turn call in deliver_step).
        CORRECTIONS FIRST: apply every stale-knowledge memory in place with loom knowledge replace-section <file> "<heading>" "<body>", never loom knowledge update; confirm no heading got duplicated.
        Then curate: a new tier-2 topic architecture/planner-live-collaboration (live documents, frames and channels, incarnations, D1 merge, D2 writer, D3 offline return, authorship spans, hidden-ref versions, presence and pointers, and the interfaces plan 3 uses with their file paths) with a 2-4 line summary and link in architecture.md; mistakes as prevention rules; the interface-drift memories as a note in the topic on where plan 1's names live. TIER ROUTING: about 40 lines or fewer inline in the tier-1 file; larger via loom knowledge update <category>/<slug> with a 2-4 line tier-1 summary plus link; new topics get loom knowledge annotate <category>/<slug> --blurb.
        Update README (hosted mode: live editing, history, the operator note that git push --mirror publishes refs/loom/versions/ and that a plain git push does not) and CONTRIBUTING (the nightly live-load job, how to dispatch it with jobs: live-load, and the deny.toml advisory ignores this plan added); both are required, the acceptance checks for them.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
        - "test -f doc/loom/knowledge/architecture/planner-live-collaboration.md"
        - "rg -qF 'planner-live-collaboration' doc/loom/knowledge/architecture.md"
        - "rg -qF 'refs/loom/versions' README.md"
        - "rg -qF 'live-load' CONTRIBUTING.md"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->

## Pressure tests

- 2026-12-03: Claude opus, Codex gpt-6.2-astra; 1 round, review addressed
