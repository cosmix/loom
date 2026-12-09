# Planner Live Collaboration Followups

> Open items of hosted live co-editing, versions and presence

## Live documents server

Reviewer suggestions and probe findings of the hosted live collaboration build that the tree does not address. Paths are under `loom/src/plan_server/live/` unless given.

- `docs/sync.rs`: after a panic a dirty entry is written from a `yrs` doc that may have panicked part-way through an update; consider the last good take, or read-only until text and doc agree.
- `docs/delivery.rs`: a `seq` taken by `record_edit` and then lost to a panic blocks every later delivery on that path; queue the ack outside the closure or deliver a placeholder.
- `docs/registry.rs`: no cap on channels per connection (each open queues a full step 2 and adds a subscriber); a panic that retires the entry between `Opened` and `start_sync` leaves the tab on a dead channel.
- `docs/awareness.rs`: a peer can pre-claim another tab's awareness client id and block its cursor (`user` is server-stamped, so no impersonation); namespace ids per subscriber.
- `docs/seams.rs`: the preview replica roughly doubles per-document memory and the rebuild limit measures only the live doc. `write_paths` without an installed writer runs unbounded sequential writes, so the 2 s pre-turn bound is lost if the writer failed to spawn.
- Live writes (`docs/disk_io.rs`) do not take `fs::locking::lock_plan`, which the save route, findings import and pressure record use for the same files; the hash check before the rename narrows the race without closing it.
- `write/attempt.rs`: an outside change that leaves the file between 1 MiB and 8 MiB while typing is unwritten fails the merge `too_large` for good; the status says so, but the typing is lost at shutdown. Recording it to history would keep it.
- `routes.rs`: `draft_id` has no length limit (up to the 3 MiB body) and is stored as a receipt key.
- `role_drop.rs`: an unnamed `std::thread::spawn` not registered with `own_worker`.
- `write/tests.rs::test_failed_write_reason_names_no_path` relies on a 0o555 directory and does not exercise the denial as root.
- `web_server/ws.rs`: no unit test pins the 20 ms `PLAN_POLL`.
- Duplicates: `merge/fork.rs` repeats `disk_io::normalize` (CR handling needs the merger's three normalisations removed together before a test turns red); `versions/git.rs` `success`/`read` repeat `git::runner::run_git_checked`.

## Merge core and anchor mapping

- `merge/fork.rs`: `Base` keeps a full encoded copy and every merge rebuilds the fork, so cost grows with history under `skip_gc`; up to three diffs per merge each get their own 100 ms deadline; `Base::capture` uses blocking `transact()` where the merge uses `try_transact_mut`; the containment check leans on `StateVector` partial ordering.
- `text/position.rs`: `longest_run` is O(n*m) (a 10 KB quote in 1 MB took 0.64 s in release), so bound the quote for comment anchors; `map_range_hunks` treats an empty range at a deletion's start as `Removed` and at its end as `Kept`; a moved passage split across hunks by word refinement maps to `Removed`; `rematch_quote` ignores its `hint`.

## Versions

- `versions/routes_compare.rs`: `committed_settle` calls the trace route handler and parses its JSON; a settle checkpointed, edited and committed later hides those edits from Changes since settled; no production code makes `Settle` versions.
- `versions/triggers.rs`: a stop between `clear_feature` and the hook deleting the ref lets reindex restore a reused feature name's old history; the shutdown drain can miss `TurnEnded` events emitted in the same step.
- `versions/reindex.rs` stops at the first indexed commit, so a gap left by a failed row insert followed by a later publication needs a records rebuild.
- `versions/restore.rs`: `validate` runs under the document's disk lock; validate before it and re-check only if the text changed.
- `versions/branch_stats.rs`: over `SCAN_LIMIT` commits in one second, paging can omit merged siblings.

## Presence

- `presence/entry.rs`: a person whose tabs are all gone shows as away at once during the 30 s grace; a newly joined visible tab is ordered latest even without input, so an unfocused window can become presenter after a reconnect.
- `presence/colours.rs`: twelve arrivals on a feature are tested to stay `MIN_DISTANCE` apart in OKLab; larger groups may see near colours, and the metric does not model colour blindness. Further presence items: [planner hosted review follow-ups](planner-hosted-review-followups.md#presence).
- `presence/service.rs`: binary relays check only the sender (recipients are denied only for a removed feature); Feature-scoped sends run the hub filter per recipient while `presence_delivery` is held. The recipient recheck gap is traced in the hosted review follow-ups.
- `presence/claude.rs`: Claude's entry persists if a `TurnEnded` is lost (bounded by `MAX_TURNS`, no staleness timeout).

## Web

- `web/src/plan/live/offline-return.ts::returnPlan` has only test callers and repeats the server's `merge3`, so the two can drift; a frozen contract requires it. The server contract for offline return stays green without draft receipts (`merge3` keeps identical edits once); `live::routes` tests cover receipts.
- `web/src/plan/history/document-history.ts` and `live/pointers.tsx` inline a line-break normalisation that `withLineBreak(text, "\n")` (`editor/line-break.ts`) does.
- `live/role-drop.tsx` renders the `DocView` captured at editor open until live text publishes, so older text can flash for a frame.
- `markdown/markdown.tsx` computes source runs and `data-src` spans in solo mode too.
- The restore dialog lists no edits being replaced; product section 07 ("Edits made while confirming") reads as if it did. "Show others' pointers" hides reading views only, which section 03 does not say.

## Quality runs

- Not run on any host during the build: the browser journeys from a stage session, the 20-person/10-editor load and the 10000-version history. The 200 ms p95 pointer target is unmeasured by a browser. The nightly `live-load` job is where load and history run.
- `web/scripts/live-restart.mjs` counts loss only over acknowledged keystrokes, so "SIGTERM loses nothing" holds only up to the last receipt.
- `scripts/live-history-fixture.sh --versions 1` leaves the working file different from the ref tip, so a startup repository-change version would break the `history.mjs` check that the first row is the tip.

## Loom behaviour met during the build

- `loom stage complete` refused `untracked completion input` for a transient linker file under the gitignored `loom/target/`: `handoff/completion/content.rs::reject_untracked` then listed ignored and untracked paths in two `git ls-files` calls and a running build could create a file between them; it now reads one listing ([Recurrences](stage-throughput-followups.md)).
- Native Codex jobs ended `unknown: supervisor exited without a terminal record` right after their background watch was killed; the work was mostly in the tree, so inspect it before re-running.
- The subagent git hook blocks any `git commit`, scratch probe repositories included; point probe refs at a `git hash-object -w` blob with `update-ref`.

## Proposed checks for repeated mistakes

Each recurred in this build although a prose rule exists:

- A `loom plan verify` or completion check that prints a stage's wiring patterns and `after_stage` commands into its signal: patterns missing from job briefs, a literal moved by a size fix, and an `after_stage` grep all failed completion again ([source graph](../mistakes/source-graph-delivery.md), [hosted foundation](../mistakes/hosted-foundation-delivery.md)).
- The relayed-command guard: `loom memory note` redirected in a helper, `loom check --contracts` piped through `tail`, and `loom check` in the background beside a review ([hook proposal](code-quality-and-hook-debt.md)).
- A maintainability run after every Codex wave, enforced by the runner: first-wave jobs left four files over 400 lines and seven functions over 50 with the limits in their briefs.
- Fix briefs that name pinned signatures and existing assertion lines as untouchable by default (a fix job changed a pinned signature and two assertions), and re-run every test directory that imports a changed module.
