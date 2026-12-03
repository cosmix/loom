# live-writing W2: disk merge, attribution, notices, offline return

Read `doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md`, the plan's D1
and D3, the "live-merge:" decision memory (which approach the spike chose), and
`doc/product/planner-collaboration/section_04.md` ("Claude's edits", "Changes from git and
outside the planner", "Disconnecting and reconnecting") first. You own only the files listed for
W2.

## Grounding

- Watcher batches: `planning::watch::Batch { added, changed, removed, renamed }` reach
  `ctx.on_batch` hooks on the watcher thread (`plan_server/watch.rs`); a hook must return
  quickly and must not panic (wrap your work in `catch_unwind`).
- Own writes: `LiveDocs::own_writes` records the normalized hash of every text the planner wrote
  (live-documents `disk_io`); compare the file's current hash before merging.
- Transcript tool rows: `plan_session/transcript/tools.rs` maps `Edit`, `Write` and `MultiEdit`
  tool uses to a project-relative `file_path`; the bridge publishes chat deltas to
  `Bridge` chat listeners (`plan_session/bridge/mod.rs`, `chat_listeners`). Find the delta type
  that carries a tool row's path and subscribe once at install.

## What to build (`loom/src/plan_server/live/disk/`)

- `attribution.rs`: `TurnFiles` with `begin(turn, chat, asker)`, `named(turn, path)`,
  `end(turn)` and `author_for(path) -> Author`: Claude when a running turn named the path, else
  Repository. Fed by `LiveEvent::TurnStarted`/`TurnEnded` and the chat listener's tool rows.
  When a change arrives during a running turn for a path not yet named, wait up to 1 s for the
  transcript to name it before deciding (the transcript can trail the file write).
- `mod.rs`: `DiskMerger` with `for_tests(docs, turns)` and `on_batch(&Batch)`. For each changed
  path that is open: read the file; skip when its hash is one of the planner's own writes; emit
  `BeforeMerge { path, text, spans }` with the live text before the merge (versions makes the
  pre-merge version from it, so the text from before the merge stays recoverable); run `merge::merge_disk` (or the fallback the spike chose)
  against the entry's `Base`; broadcast the update; recapture `Base`; record authorship for the
  merged hunks under `author_for(path)`; emit `Merged { path, author, text, spans }`; for each
  collision find the persons whose spans overlap it and send each of them alone a
  `WritingMessage::Notice { path, range, kind: ClaudeChanged { turn } | OthersChanged }` with the
  compare target. A Claude merge also sends everyone on the document a `Flash { range, ms: 3000 }`
  for the changed passages. A discovered document nobody has open needs no merge (the file is
  the document), but still emits `Merged { path, author, text, spans }` with one span naming
  `author_for(path)`, so versions records it; brief-bundle files are documents too.
- Renamed files (`Batch.renamed`): emit `Moved { from, to }`; an open entry is re-keyed to `to`
  and its subscribers get `WritingMessage::Moved { channel, to }` (the web provider re-keys the
  handle; W3 mirrors it). A rename whose target is not discovered
  counts as a removal.
- Removed open files: send `Notice { kind: Removed }`
  ("This file was removed outside the editor"), mark the entry read-only (later updates are
  refused), emit `Removed { path, last_text, spans }` with the live text including unwritten
  edits, keep the entry until its subscribers leave; a file that returns is opened fresh on the
  next open.
- `offline.rs`: `POST /api/live/return` (a `routes()` contribution the main agent registers in `routes.rs`; body JSON `{ path, base,
  mine }` up to 3 MiB, `RouteAccess::Feature { action: Action::EditDocuments, from: TargetFrom::DocQuery("path") }`
  is not usable for a JSON body, so declare `RouteAccess::Handler` and call
  `ctx.access().require(&person, &Target::of_doc(rel), Action::EditDocuments, false)`): `text::merge3::merge3(base, mine,
  live)`, applied to the live document through `LiveDocs::apply_as(path, Person(p), merged)`
  after emitting `BeforeMerge` with the live text; overlaps become `OthersChanged` notices to that person; answers
  `{ incarnation, overlaps }`. A document nobody has open merges against the file and writes it.
- `wire/live_writing.rs`: `WritingMessage { Status, Notice, Flash, Moved }`, `WritingCommand
  { WriteNow { channel } }`, and the fixture `wire/fixtures/live_notice.json`.
- Tests in `disk/tests.rs`: rename, a removed file returning, a git checkout rewriting most of
  a file (still hunks), two batches racing a write, attribution waiting for a late tool row,
  offline return with nobody open. Contract tests in `disk/contract_tests.rs` exist; never edit
  them.

## Done when

`cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::disk::` passes. Report the
wire variants and the route you added.
