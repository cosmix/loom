# Planner Drafts And Uploads Hardening

> Draft landing, committed guard, per-session upload staging

## Overview

How a kickoff draft learns it landed, when "Delete for good" refuses, and how an uploaded file reaches a session without the session seeing anyone else's uploads. The stores themselves: [Planner Uploads and Kickoff Drafts](planner-feature-screens.md#planner-uploads-and-kickoff-drafts).

## Landing and the stored live flag

- `Files::landed` (`plan_server/chat/drafts/store.rs`) is true when the finished session's target exists, a locked plan spelling exists, or the draft is not `live` and its target is committed at HEAD. The cheaper rules run first, so a draft they decide spawns no git process; a git that cannot answer reads as not landed and keeps the draft. Each non-live targeted draft still spawns git on every `stored()` read while the drafts mutex is held (bounded by the 30-day sweep; see [follow-ups](../concerns/planner-hosted-review-followups.md#drafts-and-uploads)).
- The stored `live` flag means nothing after a restart: a crash leaves it true, and `landed` would never count that draft's committed target. `Files::sweep` runs once at server start when no session runs, deletes drafts older than 30 days and then clears every stored `live` flag (`clear_live`, atomic rewrite per file). The frozen contract `landed_contract_tests` pins that a stored `live: true` draft stays listed, so the fix lives in the sweep and `landed` keeps reading the flag.

## Committed guard

- `held_by_head(root, path)` (`chat/drafts/delete.rs`, re-exported from `chat`) is the one HEAD check. No repository at or above `root` answers `false` (a non-repository project works, and tests pin `written()` as `Ok` there). `names_a_repository` decides what counts: an absent `.git` and a `.git` directory with no `HEAD` are ruled out without asking git; a file, a symlink, a directory holding `HEAD` and any stat error other than not-found go to git, so the probe is looser than git's own discovery and a mismatch ends in an `Err` ([the mistake](../mistakes/planner-drafts.md)). `git rev-parse --verify --quiet HEAD:./<path>` exit 0 answers `true`, exit 1 answers `false` (absent entry or unborn HEAD); any other exit, a spawn failure or a repository git cannot open (dubious ownership, broken gitdir, unknown format version) is an `Err`. `rev-parse` resolves the tree entry without the blob, so a pruned object still reads as committed, which `cat-file -e` would not. The helper lives in `drafts/delete.rs` because `hosted/membership/creation.rs` is at 383 lines.
- `refuse_committed` (same file) refuses "Delete for good" when HEAD holds any of the grant's existing paths, the document or its bundle, and refuses when git cannot tell: it never unlinks committed work, nor work git cannot vouch for. `landed` is the opposite caller: an `Err` there keeps the draft.
- `discard_files` (`chat/draft_cmd.rs`) removes the written files, with the committed refusal, before `drop_pending` releases a hosted feature draft's name reservation, so a refused delete keeps the reservation. A target of another size than the draft's names no files of this draft: they are never deleted.

## Uploads reach a session through a per-session directory

- Hosted, every client entry (room post, chat start and send, draft continuation) resolves an upload through `plan_server::uploads::resolve_for`, which resolves a stored file only for its uploader; solo resolves any stored id. The refusal for a foreign, unknown or malformed id is one `UnknownFile` text with the id replaced by a placeholder when compared. `plan_session`'s earlier `resolve_input` no longer exists.
- A session's sandbox reads `<session dir>/attachments` and never the shared store (`plan_session/attachments/staged.rs`). `Bridge::send` and `Bridge::prepare` stage every file chip of a message (hard link, else a no-follow copy) and rewrite the chip's path, after the session dir exists; staging at the bridge covers every delivery path at one owner, where staging in the server would miss starts whose session id is minted inside the bridge. Settings are written at launch, so a directory granted up front is the only workable grant; `read_denies` takes the session dir so the settings layer and the guard grant the same path. The tests that pin it: `tests/plan_session_sandbox_contracts.rs` and `tests/plan_session_confinement.rs` (the macOS twin is the profile in `tests/planning_summary_seatbelt.rs`).
- Sidecar reads share one reader, `stored::read_sidecar_as`/`locate_as` (the media-type allow-list is a parameter); `uploads/store.rs` `resolve_owned` reads the sidecar once. Room-test helpers `upload`, `person` and `uploaded` live in `collab/rooms/test_upload.rs`.
