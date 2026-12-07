# Planner Live Collaboration

> Hosted live co-editing, disk merge, writer, versions, presence

## Overview

Hosted mode only (`live/mod.rs::install`); solo editing, Save, drafts, holder and presence are separate and unchanged. A live document is a `yrs` document in memory, built from the file when the first person opens it and dropped when the last leaves; nothing Yjs is stored on the server. The file stays the only copy of the text; SQLite holds version rows and offline receipts, history is git commits on hidden refs.

Server modules under `loom/src/plan_server/live/`: `docs/` (registry, apply, sync, awareness, delivery), `frame.rs`, `merge/` (disk fork), `text/` (diff, merge3, position mapping), `write/` (writer thread), `disk/` (watcher merge, attribution, notices, receipts), `versions/`, `presence/`, `routes.rs` (`POST /api/live/return`), `role_drop.rs`. `Live { docs, events, presence, versions, .. }` is read with `ctx.services().live()`; presence and versions fill their `OnceLock` at install. Web: `web/src/plan/live/` and `web/src/plan/history/`.

## Live documents, frames and channels

- Paths on the wire are doc-relative (`product/f/a.md`). Text is LF-normalised and every offset is into that text; the writer reapplies the file's line-break style at each write.
- Control frames: `PlanMessage::Live` / `ClientMessage::Live` (`wire/live.rs`: `Open`, `Close`; `Opened`, `Ack`, `Refused`, `EditRefused`, `RoleChanged`), plus `LiveWriting*` (`wire/live_writing.rs`) and `LivePresence*` (`wire/live_presence.rs`). Every new `ClientMessage` variant needs an arm in `hosted::access::commands::check_command` and in `wire/tests_schema.rs`.
- Binary frames (`frame.rs`): `[kind u8][channel u16 LE][payload]`; kind 0 y-protocols sync, 1 awareness, 2 pointer, 3 view. Kinds 2 and 3 use channel 0. Channel numbers are per connection, so fan-out is encoded per recipient channel.
- Limits: binary frames up to `2 * MAX_EDIT_BYTES`, text frames 256 KiB; an update that takes the live text past `MAX_EDIT_BYTES` (1 MiB) is reverted and answered `EditRefused`. The socket loop polls every 20 ms (`web_server::ws::PLAN_POLL`); a hosted planner allows 200 WebSockets.
- A refused update (role, lock, size) is never repaired with a sync step 2 into the sender's optimistic document: the tab drops that path's `Y.Doc` and reopens.
- `Ack { channel, state_vector }` is batched by a 1 s worker (`docs/outbound.rs`); the offline base advances only on it.
- Awareness: a channel is bound to the first client id its tab announces; only `user` and `cursor` are kept and the server writes `user`.
- Client yrs bytes are pre-parsed with `docs/sync_update.rs::client_id` before yrs decodes them (yrs debug-asserts 53-bit client ids), updates apply under `catch_unwind`, and non-text content in root `text` is refused.
- Lock order: registry, then one entry. Hub sends, file I/O, git and `LiveEvents` listeners run with no LiveDocs lock held; `with_disk_lock` is a per-path file-I/O lock (not reentrant) shared by writer and disk merge.
- A document over 16 MiB of encoded state with 60 s idle is written, dropped and rebuilt under a new incarnation (`write/mod.rs`; `skip_gc` keeps deleted blocks).
- Threads: `loom-plan-live-write` (200 ms tick), `loom-plan-live-disk`, `loom-plan-live-presence` (100 ms) are `own_worker`; `loom-plan-versions` is `own_last_worker`, stopped after the others are joined so it keeps the shutdown write's version. Shutdown writes run in the `WritePendingText` step.

## Disk merge

`merge/fork.rs::merge_disk` applies a disk change as a concurrent branch from the last synced `Base { text, state, state_vector }`: the fork is built from the full encoded state, **not** a yrs `Snapshot` (yrs 0.28.2 encodes a snapshot that cuts a block with a right origin as a malformed update). Each merge uses a fresh client id. It returns `Err` with the document untouched for a reused client id, a `Base` the document does not contain (rebuilt), non-text content, or updates applied out of causal order, so inbound updates with missing dependencies must be refused. The merge runs on a preview replica and reaches the live document only when the result fits `MAX_EDIT_BYTES`. The next base is the disk branch (the bytes on disk), never the merged live text, or a second outside change deletes unwritten typing. The revision check is byte-exact over LF text; `normalized_hash` would hide whitespace-only edits. A diff that hits its 100 ms deadline (`text/diff.rs`) collapses to one whole-document hunk, which rewrites the whole live text and makes collisions cover all of it.

A removed or renamed file turns its editor read-only with the last text; nothing moves to the new path and the writer never recreates it.

## Writer

`write/` writes 2 s after the last edit (`Pause`) or after the first unwritten one (`Interval`), which bounds a crash loss to about 2 s of typing. Only the writer thread writes a live document's file. It takes text and `Base` together, and when the file's hash differs from the synced one it merges first. A failed write keeps the entry dirty and retries; a last close whose write fails keeps the entry. The pre-turn write (`TextPins::before_turn`, called from `plan_session/bridge/flow.rs::deliver_step`) waits at most 2 s and never blocks the delivery. Known gap: the window between the hash check and the rename can overwrite an outside write.

Hosted `POST /api/save` keeps its hash check and goes through `LiveDocs::save_as`; no Save button exists in hosted mode.

## Offline return

A tab with the same incarnation resumes by y-sync. After a reload or rebuild it posts base and current text to `POST /api/live/return`, merged with `text::merge3` by `LiveDocs::merge_offline` and answered `{ overlaps, merged_at_ms }`. Drafts live in IndexedDB keyed by project, person, path and a per-tab `draft_id`; the route is idempotent by `draft_id` through the `live_offline_receipts` records part. A missing edit right answers 403, the size limit 409. `returnPlan` (`web/src/plan/live/offline-return.ts`) has no production caller ([follow-up](../concerns/planner-live-collaboration-followups.md#web)).

## Authorship

`docs/authorship.rs` keeps run-length `AuthorSpan { len, author }` (UTF-8 bytes of the LF text) per open document; each version stores its list, so a comparison colours a passage by its last writer with one diff. `Author` is `Person`, `Claude { chat, turn, asker }`, `Suggestion { suggester, accepted_by, thread }` or `Repository`. A review restore or trace save that goes through `save_document` with only a browser id is attributed to `Repository`.

## Versions

- One hidden ref per feature or standalone plan under `refs/loom/versions/features/<feature>` and `refs/loom/versions/plans/<slug>`; `keep/` pins single versions. The plan component is the slug (never the file stem), `=xx`-escaped outside `[a-z0-9_-]` and refused over 250 bytes (`versions/git/refs.rs`). Any ref or path built from a plan slug needs the same care.
- One commit per document version, built in a private index with `hash-object --no-filters`, unsigned `commit-tree` and CAS `update-ref`. Order: blob and commit, ref, then SQLite row; startup `reindex_refs` rows what a kill left unindexed. Per path, the diff predecessor reindex carries is the row with the greatest `made_at` (a tie to the newer), the row live publication diffs against (`store::last`) and the seed of a resumed run (`store::by_path`); the scope chain's parent usually belongs to another path, so reading it by id cannot seed a path. Reindex costs about 0.1 s per version (two `git cat-file` spawns per blob read, a diff, one SQLite transaction), so a large store takes minutes to hours and a harness waits on its progress, never a fixed deadline ([harness notes](../conventions/plan-web.md#fixture-galleries-and-harness-gotchas)). Timelines read rows, never walk the ref; branch commits on the path join them.
- `scope_of` gives `Feature` or `Plan` for feature documents, plans and their briefs; run reviews, knowledge files and others get no versions.
- A 2 s writer `Pause` is an `Edit { cause: Interval }` checkpoint; a burst closes after `plan.version_pause_secs` (45 s) without an edit, at last close or at shutdown. A written state with unchanged text makes no version except the one closing a burst. `Restore`, `ClaudeTurn` and `Settle` are their own groups.
- Routes: `GET /api/history`, `/api/history/feature`, `/compare` (`from` takes an id, `settled` or `before_merge:<ms>`), `/restore-preview`, `POST /api/history/restore` (lock checked before version ownership; accepts the block's expected text). Any id outside the document's history answers 404.
- `from=settled`: the newest `Settle` version, else the branch commit that introduced the `Settled:` line, else the oldest version of the newest run holding it (50-blob cap). No production code makes `Settle` versions yet.
- A version holds the text and spans copied when its event fired.

## Presence and pointers

- `presence/`: server-assigned colour per visit, an OKLCH hue hashed from the display name (FNV-1a over the lowercased, trimmed name, mod 360) plus a lightness and a chroma step, moved in all three to the point farthest from the colours others on the feature hold and from Claude's when it sits too near one; the web has no palette and shares the hash (`web/src/plan/live/hue.ts`). 30 s grace, away after 5 idle minutes. Colours, the pointer wire, replay, following across features and the people UI: [Planner Presence and People](planner-presence-and-people.md).
- `PresenceList` goes only to connections present in that feature (sent `Here` for it).
- Wire `Location` is tagged `kind`: `page { label }`, `document { path, editing, summary, chat? }` (a chat open beside the document), `chat { id, name }`.
- Reading-view pointers and selections are binary frames; `anchor_id` is rewritten to a per-feature id and `Anchors` is pushed before the first use. Editor cursors use `y-codemirror.next` awareness. "Show others' pointers" hides reading-view pointers only.
- `PlanHub::send_binary_to_conns` bypasses the hosted frame filter that JSON frames pass, so a binary relay checks access itself. View and pointer frames have their own per-connection delivery (`ws/binary.rs`).
- Web: `live/source-map.ts` maps rendered DOM positions to source offsets; `live/editor-binding.ts` and `cursor-awareness.ts` bind CodeMirror and own undo (CodeMirror `history()` is off for live documents). `diff/diff-view.tsx` passes no source strings to `RenderedDiff`, so diff-side pointer offsets use reconstructed block spacing.

## Interfaces for hosted rooms and reviews

| Need | Use | File under `loom/src/plan_server/` |
| --- | --- | --- |
| Edit stream | `LiveDocs::subscribe_edits` / `unsubscribe`; `EditBatch { path, seq, author, hunks, before_len, after_len }`, in `seq` order per path. A disk merge emits `BeforeMerge` then `Merged` events, never an `EditBatch` | `live/docs/delivery.rs`, `types.rs` |
| Planner writes | `apply_as`, `replace_as(path, author, range, expected, replacement)` (`None` when the text moved), `save_as`; a caller needing the file then calls `write_now` | `live/docs/apply.rs` |
| Pre-settle, pre-commit writes | `write_now(path, WriteReason::{BeforeSettle, BeforeCommit})` | `live/docs/seams.rs` |
| Anchor mapping | Comment threads map open documents with `map_range_hunks` over `batch.hunks` (never `map_range` over a later read); `map_range_batch` has no production caller; `map_range`, `rematch_quote` (ignores its hint; `None` when ambiguous) | `live/text/position_batch.rs`, `position.rs` |
| Versions | `make`, `pin_current`, `text_at`, `latest` (`versions/mod.rs`); `turn_range`, `changed_since`, `compare` (`versions/compare.rs`) | `live/versions/` |
| Turn context | `TextPins::set_turn_context` supplies chat and asker for `TurnStarted` | `chat/pins.rs` |
| Presence colours | `PresenceRegistry::colour_of`; web `personColour` (`live/presence-atoms.ts`), `PresenceAvatar` (`live/presence-bar.tsx`) | `live/presence/registry.rs` |
| Protocol clients | `connect({ url, origin, cookie })` | `web/scripts/live-load/client.mjs` |

A `Comparison` passage carries `before` and `after` ranges, a `block` index and `author: Option<Author>` (`versions/model.rs`); a pure deletion has an empty `after` and no author.

## Where the foundation's names live

Hosted-series plan briefs name some hosted-foundation interfaces loosely; these are the tree's:

- `ApiRequest.person` (`plan_server/request.rs`) and `ConnCtx.person` (`plan_server/ids.rs`), both `Option<Arc<Person>>`.
- `Hosted { config: Arc<HostedConfig>, records: Arc<Records>, gate, leases }` (`context_hosted.rs`).
- `hosted::access::frames::scope_of(ctx, msg)`; `PlanMessage` is in `wire/message.rs`.
- `TargetFrom` includes `RepoDocQuery` (a repository-relative `doc/` path); `AccessCheck` has `require_id`.
- `records::on_feature_deleted(ctx, name: &'static str, Box<dyn Fn(&PlanContext, &str) + Send + Sync>)`.
- `post_as(server, person, path, content_type, body)` (`tests/support.rs`); `register_step` is in `shutdown/steps.rs`.

## Testing and quality runs

- `web/scripts/live-load/{run,history}.mjs` and `web/scripts/live-restart.mjs` drive a real hosted planner with protocol clients; the nightly job `live-load` runs them. `harness.mjs` needs Bun, so each CLI re-executes itself under `bun`. A protocol client copies `journey-http-smoke.mjs`'s handshake (identity cookie, the planner cookie from `GET /api/me`, `Origin`).
- `run-journeys.mjs` discovers `journey-<name>.mjs` by file name; there is no list. The live journeys are `journey-live-*`.
- Hosted runs cannot start in a stage session (read-only `/tmp/loom-plan-locks-<uid>`); the completion host job can start one.
- In Bun, `server.stop(true)` never settles after the server itself closed a WebSocket client; the identity proxy bounds the wait.
- A fixture kept byte-identical in `wire/fixtures/` and `web/src/plan/api/fixtures/` is formatted with `oxfmt` on the web copy, then copied across. `oxfmt` rewrites `oklch(0.60 ...)` to `oklch(0.6 ...)`, so a JSON palette compared with CSS uses that number form.
- Fixtures that pass through the 30-day draft sweep need dates relative to now.
