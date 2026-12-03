# PLAN: Hosted live collaboration

Implements: section_04, section_04#deferred-to-planning, section_03, section_03#deferred-to-planning, section_07, section_07#deferred-to-planning

Settled: 7cfbb2ee920b stub a615b1a5dca1 upstream 01dd6560ae15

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
merging, version history and presence then follow one after another, and a last stage adds the
journeys, load runs and restart run to plan 1's harness. The three run in sequence because all
three register in the same files (`live/mod.rs`, `wire/mod.rs`, `wire/message.rs`,
`ws/dispatch.rs`, `routes.rs`, `api/schema.ts` and the wire fixtures), two concurrent stages must
not write one file, and version history consumes the writing stage's events. The sequence costs
wall-clock time and no tokens.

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
- **D2. Writes every 2 seconds while typing continues.** Section 04 asks for at least
  every 10 seconds; writing at most 2 seconds after the first unwritten edit is what lets a crash
  lose at most 2 seconds of typing, section 09's restart rule, without any server-side copy of the
  text other than the file.
- **D3. Offline edits come back as text.** A tab that kept its Yjs document and finds
  the same incarnation resumes with y-sync; a reloaded tab, or one returning to a rebuilt
  document, sends the text it last synced and its current text, and the server merges them by
  three-way text merge, as the metaplan decided. The browser keeps both texts in IndexedDB, which
  is plain text in the person's own browser, not Yjs persistence.
- **D4. Authorship is a run-length span list.** The server tracks, for each open
  document, which author last wrote each run of characters; each version stores that list in
  SQLite. A comparison then colours each changed passage by its last writer with one diff,
  whatever the number of versions between the two sides, which meets the 2-second comparison
  target on a long history.
- **D5. One hidden ref per feature, one commit per document version.** Refs
  `refs/loom/versions/features/<feature>` and, for standalone plans and their briefs,
  `refs/loom/versions/plans/<plan-stem>`; each commit's tree holds the feature's documents as the
  previous version left them with one path changed, built in a private index seeded from the
  previous version commit, so blobs are shared with the branch. The timeline is read from SQLite
  rows keyed by commit id, never by walking the ref, which keeps the first page under 1 second.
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
  effort `xhigh`. Every stage except knowledge-distill lists `implementers: ["claude", "codex"]`,
  and each stage description carries the rules as its `LANES` line.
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
    `loom-code-reviewer` on opus, integration-verify is a Claude session, and knowledge-distill
    stays a single Claude agent.

## Deferred points

How the deferred items of the vision and of sections 03, 04 and 07 are applied:

| Item | Where it comes from | Applied as |
| --- | --- | --- |
| Not everything can be stored in Yjs blobs | vision, section 04, section 07 | Nothing Yjs is stored: live documents exist only in memory and are rebuilt from the file; records are SQLite rows; versions are git commits (Decisions, D4, D5) |
| vnkt's Yjs-with-database mechanics need discussing before copying | vision, section 03, section 04 | Discussed in the metaplan and not copied; vnkt's awareness framing, pointer interpolation and follow mode are copied as patterns and re-anchored to text (stage `live-presence`) |
| Version history piggybacks on git | vision, section 07 | Hidden refs under `refs/loom/versions/` plus branch commits read into the timeline (stage `live-versions`, D5) |
| aurora-ui and vnkt parts may be copied | section 03 | aurora-ui's palette helper and avatar menus are used in the presence bar; vnkt's pointer interpolation and follow mode as patterns (stage `live-presence`) |
| Colour by a hash of the stable id with a minimum HSB distance | section 03 | Server-assigned colour per visit: hash of the person's stable id into a palette of at least 12, and the next palette entry far enough from everyone present when the hashed one is too close (stage `live-presence`) |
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
the first stage checks them against the landed code.

For plan 3 (`plan/hosted-rooms-and-reviews`): live documents, the pre-turn write
(`TurnPins::before_turn`), Claude-edit attribution, position mapping
(`live::text::position`), the edit stream (`LiveDocs::subscribe_edits`), planner-on-behalf writes
(`LiveDocs::apply_as`), the pre-settle and pre-commit writes (`LiveDocs::write_now`), the
accepted-suggestion author (`Author::Suggestion`), presence colours (`PresenceRegistry::colour_of`,
`personColour`) and versions (`Versions::make`, `pin_current`, `turn_range`, `text_at`, `latest`,
`changed_since`, the compare route). Plan 2 builds these
for today's single chat; plan 3 makes them hold several concurrent sessions.

## Execution Diagram

```mermaid
graph LR
    live-spike --> live-documents
    live-documents --> live-writing
    live-writing --> live-versions
    live-versions --> live-presence
    live-presence --> live-quality-runs
    live-quality-runs --> integration-verify
    integration-verify --> knowledge-distill
```

No knowledge-bootstrap: the planner's tier-1 and tier-2 knowledge (`architecture/plan-server.md`,
`architecture/planner-web-shell.md`, `architecture/planning-session-bridge.md`) already describes
the code this plan changes, and plan 1's knowledge-distill will have recorded its own interfaces.

## Stages

Every stage runs from the repository root (`working_dir: "."`); Rust goes through
`--manifest-path loom/Cargo.toml` and web commands through `cd web`. Worker briefs live under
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
`open-refuses-paths-outside-doc`, `unknown-channel-frames-are-dropped`); reachability (the
editor binds to the live document: `two-editors-see-each-others-typing`); lifecycle
(`reopen-after-last-close-reads-the-file`); configuration (`hosted-planner-lifts-websocket-cap`);
security (`viewer-updates-are-refused`); behaviour (`undo-reverts-only-own-edits`); latency
(`queued-frame-leaves-within-50ms`).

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
with "This file was removed outside the editor", emitting its unwritten text for history. The
offline path keeps a tab's synced and current text in IndexedDB and merges them back by
three-way merge with the "Others changed this passage while you were offline" notice. Plan
validation runs after each pause and never blocks a write.

This stage also completes section 09's restart rule for live text
([restart and recovery](../../product/planner-collaboration/section_09.md#restart-and-recovery)):
with writes at most 2 seconds behind and the SIGTERM write step, a restart loses at most the last
2 seconds of typing, and reconnecting tabs merge what they kept back into the rebuilt documents
so people can work again within 1 minute.

Risk walk: lifecycle and concurrency (`continuous-typing-is-written-every-two-seconds`,
`failed-write-keeps-edits-and-retries`, `own-write-is-not-merged-back`,
`pre-turn-write-runs-before-delivery`, `shutdown-step-writes-pending-text`); behaviour
(`claude-change-is-attributed-to-the-turn`, `collision-notice-reaches-only-the-typist`,
`offline-return-keeps-both-sides`); filesystem (`removed-file-turns-read-only-and-keeps-text`).

### 4. live-versions

Implements (stage:live-versions): section_07, section_07#deferred-to-planning

Versions, the timeline, comparisons and restore. Stage necessity: Q4, as for live-presence.

Versions on hidden refs (D5) at each moment of section 07's table, driven by `LiveEvents`: the
version pause (45 seconds, plan 1's `plan.version_pause_secs` setting), last close, turn start, turn
end (Claude turn, with chat and asker), restore, before a merge, repository change; settle
versions through `Versions::make` for plan 3. Commit versions are read from the checked-out
branch's history. Records: version rows, contributors and authorship spans in plan 1's records
store; hidden refs and rows go when plan 1 clears a feature's records (a new feature taking a missing feature's name). Routes, all through plan 1's read filter:
the document timeline (filters by kind and person, pages of 50), the feature history page
including removed documents, comparisons of any two versions or a version and now with
attribution per changed passage, the named comparisons rebuilt on versions (what a turn changed,
changes since settled, changed while open) in hosted mode, restore and revert-one-block as one
edit through `apply_as` with the confirmation naming who has the document open and any running
turn that changed it, the settle line kept, "Save with errors" for plans, locked plans refused,
removed documents recreated at their last path. Web: the History panel beside the reading column,
the feature history page, comparisons in the existing diff views with attribution colours, and
the restore confirmation.

Risk walk: filesystem and git (`version-commit-leaves-branch-index-and-tree-alone`); lifecycle
(`unchanged-text-makes-no-version`); behaviour (`comparison-names-the-last-writer`,
`restore-keeps-the-settled-line`, `removed-document-restores-at-its-last-path`); security
(`commenter-cannot-restore`, `missing-feature-gets-not-found-for-history`).

### 5. live-presence

Implements (stage:live-presence): section_03, section_03#deferred-to-planning

Presence, pointers, cursors, colours and follow mode. Stage necessity: Q4, together with
writing and versions it would pass one session's budget; it shares registration files with
writing and versions, so it runs after them.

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
rules, using aurora-ui's palette helper and avatar menu and vnkt's interpolation and follow
patterns.

Risk walk: security (`pointer-identity-is-stamped-by-the-server`,
`hidden-pointer-is-not-relayed`); lifecycle (`presence-survives-a-reload-within-grace`,
`presence-is-per-person-not-per-tab`); behaviour (`close-colours-are-pushed-apart`,
`follow-leads-to-the-front-of-the-chain`); reachability (`pointer-lands-on-the-same-word`,
`roles-dialog-marks-present-people`).

### 6. live-quality-runs

Implements (stage:live-quality-runs): section_04, section_03, section_07

Adds this plan's journeys, load runs and restart run to plan 1's harness. Stage necessity: Q1,
the journeys drive presence, writing and versions together, which exist only once all three are
merged.

Journeys (real browsers, several people, Claude replaced by a scripted file change): co-editing
with a disk change mid-typing, presence and follow, history and restore. Load runs (D8): 20
people present in one feature moving pointers and 10 editing one document, measuring the 95th
percentile against 200 ms; a history run on a synthetic 10,000-version history measuring the
first timeline page (1 second) and a 1 MB comparison (2 seconds). A restart run kills the planner
during continuous typing and checks at most 2 seconds of typing lost and work again within 1
minute. The load and history runs join a new nightly job with their thresholds; the restart run
and the journeys run in integration-verify and nightly.

Risk walk: behaviour (`latency-report-uses-the-95th-percentile`).

### 7. Integration Verification

Full Rust and web suites, lint, rustdoc, offline `cargo deny`, the web bundle rebuilt and
compared with `web/dist`, the journeys and the restart run on the built binary, code review with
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
      allow_local_binding: false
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
        - command: "rg -qF 'pub fn on_change' loom/src/plan_server/hosted/membership/mod.rs && rg -qF 'pub fn on_level_change' loom/src/plan_server/hosted/membership/levels.rs && rg -qF 'pub fn to_person' loom/src/plan_server/hosted/push.rs && rg -qF 'pub fn to_members' loom/src/plan_server/hosted/push.rs"
          exit_code: 0
          description: "plan 1's role and level hooks and its push are in the tree"
        - command: "rg -qF 'pub fn serve_hosted_with' loom/src/plan_server/tests/support.rs && rg -qF 'pub fn connect_ws_as' loom/src/plan_server/tests/support.rs && rg -qF 'grant' web/scripts/hosted/harness.mjs && rg -qF 'fn membership_hooks_see_committed_change' loom/src/plan_server/hosted/membership/contract_tests.rs"
          exit_code: 0
          description: "plan 1's request and journey helpers and its role hook contract are in the tree"
      after_stage:
        - command: "rg -qF 'pub mod live' loom/src/plan_server/mod.rs"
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
        STEP 2: cargo add --manifest-path loom/Cargo.toml yrs similar; cd web && bun add yjs y-protocols lib0. Record the resolved versions in loom memory.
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
        CONTRACT SURFACE (written before any code from this description and common.md): loom/src/plan_server/live/text/contract_tests.rs and loom/src/plan_server/live/merge/contract_tests.rs, in-crate modules (#[cfg(test)] mod contract_tests;). They call the live::text and live::merge signatures exactly as common.md pins them, with yrs::{Doc, Text, Transact, GetString}. The real-yjs interop check is not a contract (its fixture needs yjs installed, which the implementation session does): W3's interop_tests.rs applies include_bytes!("fixtures/emoji_insert.bin"), a yjs v1 update that inserts "a😀b" into an empty Y.Text named "text" and then "X" at JS index 3, and asserts "a😀Xb"; the acceptance line below runs it.
      files:
        - "loom/src/plan_server/live/**"
        - "loom/src/plan_server/mod.rs"
        - "loom/Cargo.toml"
        - "loom/Cargo.lock"
        - "web/package.json"
        - "web/bun.lock"
        - "web/scripts/yjs-interop-fixtures.mjs"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::text::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::merge::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - "cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources"
        - "test -s loom/src/plan_server/live/merge/fixtures/emoji_insert.bin"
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
        - command: "rg -qF 'live::install' loom/src/plan_server/routes.rs"
          exit_code: 0
          description: "live documents are installed with the routes"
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
        | W1 | transport: binary frames, poll interval, queue, per-server lane capacities, frame codec | codex astra | loom/src/plan_server/ws/hub.rs; loom/src/plan_server/ws/conn.rs; loom/src/plan_server/ws/mod.rs; loom/src/plan_server/ws/tests.rs; loom/src/plan_server/router.rs; loom/src/web_server/ws.rs; loom/src/web_server/limits.rs; loom/src/web_server/serve.rs; loom/src/plan_server/launch.rs; loom/src/commands/status/web/tests/errors.rs; loom/src/plan_server/live/frame.rs; loom/src/plan_server/live/frame_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-documents/w1-transport.md |
        | W2 | LiveDocs registry, y-sync, role and lock checks, authorship spans, apply_as, subscribe_edits, events, disk_io, install and dispatch wiring | codex astra | loom/src/plan_server/live/docs/**; loom/src/plan_server/live/author.rs; loom/src/plan_server/live/mod.rs; loom/src/plan_server/services.rs; loom/src/plan_server/wire/live.rs; loom/src/plan_server/hosted/access/frames.rs; loom/src/plan_server/wire/mod.rs; loom/src/plan_server/wire/message.rs; loom/src/plan_server/wire/fixtures/live_opened.json; loom/src/plan_server/ws/dispatch.rs; loom/src/plan_server/routes.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-documents/w2-docs.md |
        | W3 | web provider, binary routing, schema mirror | codex sol | web/src/plan/live/provider.ts; web/src/plan/live/frames.ts; web/src/plan/live/provider.test.ts; web/src/plan/api/socket.ts; web/src/plan/api/schema.ts; web/src/plan/api/fixtures/live_opened.json | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-documents/w3-provider.md |
        | W4 | editor binding with own-undo, hosted editor without Save, live rendered views keeping place, role drop | codex sol | web/src/plan/live/editor-binding.ts; web/src/plan/live/keep-place.ts; web/src/plan/live/role-drop.tsx; web/src/plan/live/editor-binding.test.ts; web/src/plan/live/keep-place.test.ts; web/src/plan/editor/codemirror.ts; web/src/plan/editor/source-editor.tsx; web/src/plan/editor/edit-mode.tsx; web/src/plan/files/reading-column.tsx; web/src/plan/concept/passage.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-documents/w4-editor.md |
        AFTER THE WORKERS (main agent): cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live:: plan_server::ws:: web_server:: commands::status::web::; cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor src/plan/api. Every failure with its output goes into the FIX CHAIN in LANES. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; cargo test --manifest-path loom/Cargo.toml --test maintainability; one loom check beside the final review round. Do NOT rebuild web/dist; integration-verify does.
        REVIEW FOCUS (paste into the reviewer prompt): frame parsing never panics and never indexes past the payload; a channel belongs to one connection; every sync update passes the role and lock check before it reaches the document; the doc registry lock is never held across a file read, a write or a send; dropping the last subscriber drops the yrs document; solo mode takes none of the new paths; the dashboard keeps its 64/48 capacities and 250 ms poll.
        MUTATION: before the final review round, for each contract apply the implementation its rejects text describes, confirm the contract fails, restore from a saved copy (never git checkout), and record loom memory note "mutation: <contract id> red under <mutation>".
        INTEGRITY: expected edits to existing tests: additions in loom/src/plan_server/ws/tests.rs and loom/src/commands/status/web/tests/errors.rs for the per-server capacities, and the editor tests that assert CodeMirror history in solo mode stay unchanged.
        MEMORY: record mistakes, decisions and surprises via loom memory immediately, subagents too; NEVER loom knowledge (implementation stage); NEVER Claude Code auto-memory.
        CONTRACT SURFACE: Rust contracts in loom/src/plan_server/live/docs/contract_tests.rs call LiveDocs through a test constructor LiveDocs::for_tests(root: &Path, roles: Arc<dyn Fn(&PersonId, &Path) -> Option<FeatureRole> + Send + Sync>) and a Peer { conn: ConnId, person: PersonId } handle: LiveDocs::open(&peer, path) -> Result<Opened { channel: u16, incarnation: String, step2: Vec<u8> }, Refusal>, LiveDocs::frame(&peer, bytes: &[u8]) -> FrameOutcome { Applied | Refused(Refusal) | Dropped }, LiveDocs::close(&peer, channel), LiveDocs::text(path) -> Option<String>; FeatureRole is plan 1's hosted::access::FeatureRole (Viewer, Commenter, Editor, Owner); the closure returns Some(Viewer) for a person with no grant and None only for a path in a missing feature, as plan 1's role_of does. Frames are built with live::frame::encode(kind, channel, payload) and yrs::sync::Message encodings. The transport contracts in loom/src/plan_server/ws/contract_tests.rs drive run_connection over a loopback TcpStream pair with a tungstenite client, as loom/src/plan_server/ws/tests.rs does (read it for the helper shapes; copy, never recall). Web contracts in web/src/plan/live/live.contracts.test.ts use two Y.Doc instances wired through a fake socket pair that relays frames, as web/src/plan/live/provider.test.ts's kit will; the contract session writes its own small relay in the contract file.
      files:
        - "loom/src/plan_server/hosted/access/frames.rs"
        - "loom/src/plan_server/live/**"
        - "loom/src/plan_server/services.rs"
        - "loom/src/plan_server/ws/**"
        - "loom/src/plan_server/wire/**"
        - "loom/src/plan_server/routes.rs"
        - "loom/src/plan_server/launch.rs"
        - "loom/src/plan_server/router.rs"
        - "loom/src/web_server/ws.rs"
        - "loom/src/web_server/limits.rs"
        - "loom/src/web_server/serve.rs"
        - "loom/src/commands/status/web/tests/errors.rs"
        - "web/src/plan/live/**"
        - "web/src/plan/api/socket.ts"
        - "web/src/plan/api/schema.ts"
        - "web/src/plan/api/fixtures/**"
        - "web/src/plan/editor/codemirror.ts"
        - "web/src/plan/editor/source-editor.tsx"
        - "web/src/plan/editor/edit-mode.tsx"
        - "web/src/plan/files/reading-column.tsx"
        - "web/src/plan/concept/passage.tsx"
        - "web/package.json"
        - "web/bun.lock"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::ws::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::"
          timeout_secs: 1200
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
        - command: "cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor src/plan/api src/plan/files src/plan/concept"
          timeout_secs: 1800
      artifacts:
        - "loom/src/plan_server/live/frame.rs"
        - "loom/src/plan_server/live/docs/mod.rs"
        - "web/src/plan/live/provider.ts"
        - "web/src/plan/live/editor-binding.ts"
      reachable:
        - symbol: LiveDocs
          from: install_all
          description: "the live document registry is installed with the planner's routes"
      wiring:
        - source: "web/src/plan/editor/source-editor.tsx"
          pattern: "liveBinding("
          literal: true
          description: "the source editor binds a live document in hosted mode"
        - source: "web/src/plan/api/socket.ts"
          pattern: "arraybuffer"
          literal: true
          description: "the plan socket receives binary frames"
      contracts:
        - id: viewer-updates-are-refused
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::viewer_updates_are_refused
          scenario: "a TempDir with doc/product/f/a.md holding 'hello'; roles answer Viewer for person v and Editor for person e; both open a.md; v sends a sync update frame inserting 'X' at 0: FrameOutcome is Refused and LiveDocs::text stays 'hello'; e sends the same update: Applied and the text is 'Xhello'"
          rejects: "a frame handler that applies every sync update from any opened channel and leaves the role check to the client's missing Edit button"
        - id: open-refuses-paths-outside-doc
          file: loom/src/plan_server/live/docs/contract_tests.rs
          test: plan_server::live::docs::contract_tests::open_refuses_paths_outside_doc
          scenario: "LiveDocs::open for 'doc/../Cargo.toml', '../outside.md', 'doc/product/f/missing.md' and a symlink doc/product/f/link.md pointing at a file outside the TempDir: each returns a Refusal and no channel"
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
          scenario: "run_connection on a loopback pair with an idle client; ten binary frames are queued to the connection 300 ms apart through the hub; for each, the time from queueing to the client receiving it is under 50 ms"
          rejects: "a connection loop that still blocks 250 ms in each read before sending queued frames"
        - id: two-editors-see-each-others-typing
          file: web/src/plan/live/live.contracts.test.ts
          test: "live documents two editors see each other's typing"
          scenario: "two openLiveDoc handles for one path over a relay that forwards frames between two fake sockets and a server-side Y.Doc; typing 'a' in one handle's ytext appears in the other's ytext after the relay flushes"
          rejects: "a provider that never sends local updates, or sends them as text frames the socket parses as JSON"
        - id: undo-reverts-only-own-edits
          file: web/src/plan/live/live.contracts.test.ts
          test: "live documents undo reverts only the person's own edits"
          scenario: "two EditorViews built with the hosted live extensions over the relay; A types 'mine', B types 'theirs'; undo in A removes 'mine' and keeps 'theirs' in both views"
          rejects: "an editor that keeps CodeMirror's history() for live documents, so undo removes the other person's text"

    - id: live-presence
      name: "Presence, pointers, cursors, colours and follow mode"
      summary: "People in a hosted feature see who is present and where, each other's pointers on the same words in every reading view, cursors in the editor, distinct identity colours, and can follow another person's view."
      stage_type: standard
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-accessibility"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["live-versions"]
      before_stage:
        - command: "test -f loom/src/plan_server/live/docs/mod.rs && test -f web/src/plan/live/provider.ts"
          exit_code: 0
          description: "live documents and the web provider are in the tree"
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
        | W1 | presence registry, colours, pointer and view relay, follow chains, cursor awareness rewrite, Claude participant | codex sol | loom/src/plan_server/live/presence/**; loom/src/plan_server/wire/live_presence.rs; loom/src/plan_server/wire/fixtures/live_presence.json | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-presence/w1-server.md |
        | W2 | presence bar, tree avatars, follow banner and stop rules, palette, accessibility | codex sol | web/src/plan/live/presence-bar.tsx; web/src/plan/live/presence-bar.test.tsx; web/src/plan/live/presence-atoms.ts; web/src/plan/live/palette.ts; web/src/plan/live/palette.test.ts; web/src/plan/live/follow.tsx; web/src/plan/live/follow.test.tsx; web/src/plan/live/tree-avatars.tsx; web/src/plan/live/presence.css; web/src/plan/header/header.tsx; web/src/plan/files/tree-entry-extras.tsx; web/src/plan/members/presence.ts | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-presence/w2-bar.md |
        | W3 | pointers anchored to text with the source map, edge markers, interpolation, selection tints, editor cursor flags | codex sol | web/src/plan/live/pointers.tsx; web/src/plan/live/pointers.test.tsx; web/src/plan/live/source-map.ts; web/src/plan/live/source-map.test.ts; web/src/plan/live/pointer-frames.ts; web/src/plan/live/cursors.ts; web/src/plan/markdown/inline.tsx; web/src/plan/diff/rendered-diff.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-presence/w3-pointers.md |
        After W1 returns, the main agent adds the presence registration lines to loom/src/plan_server/live/mod.rs, loom/src/plan_server/wire/mod.rs, loom/src/plan_server/wire/message.rs (ClientMessage::LivePresence, PlanMessage::LivePresence) loom/src/plan_server/ws/dispatch.rs and loom/src/plan_server/hosted/access/frames.rs (the scope_of arm for PlanMessage::LivePresence: the feature's members), and the presence variants to web/src/plan/api/schema.ts (at most 20 lines across them; delegate to one loom-software-developer otherwise).
        AFTER THE WORKERS: cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live::presence:: plan_server::wire::; cd web && node_modules/.bin/vitest run src/plan/live src/plan/markdown src/plan/diff src/plan/header src/plan/files src/plan/members. Failures go into the FIX CHAIN in LANES. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom check beside the final review round. Do NOT rebuild web/dist.
        REVIEW FOCUS: identity is stamped from the connection and never read from a client frame; a hidden pointer never leaves the server; presence entries go after the grace and never grow without bound; colours meet the distance rule for 20 people; screen-reader names, reduced motion and keyboard reach of Follow, Stop and Go to.
        MUTATION, INTEGRITY and MEMORY: as in live-documents. INTEGRITY: header and tree tests change only by additions.
        CONTRACT SURFACE: Rust contracts in loom/src/plan_server/live/presence/contract_tests.rs use PresenceRegistry::new(clock: Arc<dyn Fn() -> Instant + Send + Sync>) with join(conn: ConnId, person: &PersonId, feature: &str, location: Location), leave(conn), touch(conn, location), tick(), list(feature) -> Vec<PresenceEntry { person, colour: Colour, location, away: bool }>, relay_pointer(conn, bytes: &[u8]) -> Option<(Vec<ConnId>, Vec<u8>)> (the frame others receive) and follow(conn, target: &PersonId) -> FollowTarget, plus colours::assign(present: &[(PersonId, Colour)], newcomer: &PersonId) -> Colour and colours::distance(a, b) -> f32 over PALETTE_HSB. Web contracts in web/src/plan/live/presence.contracts.test.tsx render Markdown through web/src/plan/markdown and use source-map.ts offsetAt(node, offset) -> number | null and pointAt(root, sourceOffset) -> {node, offset} | null; the Roles dialog contract renders plan 1's real RolesDialog (web/src/plan/members/roles-dialog.tsx, GET /api/roles answered by a stubbed fetch as plan 1's members.contracts.test.tsx does; read it, never recall) and feeds PresenceList messages through the same handler the socket calls.
      files:
        - "loom/src/plan_server/hosted/access/frames.rs"
        - "loom/src/plan_server/live/presence/**"
        - "loom/src/plan_server/live/mod.rs"
        - "loom/src/plan_server/wire/live_presence.rs"
        - "loom/src/plan_server/wire/mod.rs"
        - "loom/src/plan_server/wire/message.rs"
        - "loom/src/plan_server/ws/dispatch.rs"
        - "loom/src/plan_server/wire/fixtures/**"
        - "web/src/plan/live/**"
        - "web/src/plan/api/schema.ts"
        - "web/src/plan/api/fixtures/**"
        - "web/src/plan/header/header.tsx"
        - "web/src/plan/files/tree-entry-extras.tsx"
        - "web/src/plan/members/presence.ts"
        - "web/src/plan/markdown/inline.tsx"
        - "web/src/plan/diff/rendered-diff.tsx"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::presence::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/live src/plan/markdown src/plan/diff src/plan/header src/plan/files src/plan/members"
          timeout_secs: 1800
      artifacts:
        - "loom/src/plan_server/live/presence/mod.rs"
        - "web/src/plan/live/presence-bar.tsx"
        - "web/src/plan/live/pointers.tsx"
        - "web/src/plan/live/source-map.ts"
      reachable:
        - symbol: PresenceRegistry
          from: install_all
          description: "the presence registry is installed with the live service"
      wiring:
        - source: "web/src/plan/header/header.tsx"
          pattern: "<PresenceBar"
          literal: true
          description: "the feature header renders the presence bar in hosted mode"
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
          scenario: "p (conn 1) and q (conn 2) present on the same page; conn 1 sends a pointer frame whose sender field claims q's slot: the relayed frame carries p's slot and goes to conn 2 only"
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
          test: "pointers a source offset maps to the same word in two renderings"
          scenario: "render the same Markdown ('# T\\n\\nSome **bold** retention text.') into two containers of different widths; offsetAt on the text node holding 'retention' at its start gives the source offset of 'retention'; pointAt on the other container for that offset returns a node whose text at the offset starts with 'retention'"
          rejects: "a pointer carried as screen or container coordinates, which lands on different words at different widths"
        - id: roles-dialog-marks-present-people
          file: web/src/plan/live/presence.contracts.test.tsx
          test: "presence the roles dialog marks the people the presence list holds"
          scenario: "the Roles dialog of feature alpha is open with owner ada and editor bo listed; a PresenceList for alpha holding ada and bo (bo's second tab joined): bo's row shows 'Here now'; bo's last tab closes and the next PresenceList for alpha still holds bo (the server keeps bo through the 30-second grace, contract presence-survives-a-reload-within-grace): the mark stays; a PresenceList for beta without bo changes nothing; the PresenceList for alpha after the grace, without bo: the mark is gone"
          rejects: "a dialog whose presence atom nobody writes, one written per tab or per connection instead of per person, one cleared by another feature's list, or one that drops the mark on the first tab close inside the grace"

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
        | W1 | write scheduler, status, Ctrl-S and last-close writes, pre-turn write, write_now, SIGTERM step, validation after pause | codex astra | loom/src/plan_server/live/write/**; loom/src/plan_session/bridge/flow.rs; loom/src/plan_session/bridge/mod.rs; loom/src/plan_session/bridge/fake_host.rs; loom/src/plan_session/bridge/tests_before_turn.rs; loom/src/plan_server/chat/pins.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-writing/w1-writer.md |
        | W2 | watcher merge, own-write skip, Claude attribution, collision notices, removed and renamed files, offline merge route | codex astra | loom/src/plan_server/live/disk/**; loom/src/plan_server/wire/live_writing.rs; loom/src/plan_server/wire/fixtures/live_notice.json | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-writing/w2-disk.md |
        | W3 | status line, Ctrl-S, offline store and return merge, notices, validation header in hosted mode | codex sol | web/src/plan/live/status.tsx; web/src/plan/live/status.test.tsx; web/src/plan/live/offline-store.ts; web/src/plan/live/offline-store.test.ts; web/src/plan/live/offline-return.ts; web/src/plan/live/offline-return.test.ts; web/src/plan/live/notices.tsx; web/src/plan/live/notices.test.tsx; web/src/plan/editor/edit-toolbar-controls.tsx; web/src/plan/editor/validation-panel.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-writing/w3-web.md |
        After W1 and W2 return, the main agent adds their registration lines to loom/src/plan_server/live/mod.rs, loom/src/plan_server/wire/mod.rs, loom/src/plan_server/wire/message.rs (PlanMessage::LiveWriting, ClientMessage::LiveWriting), loom/src/plan_server/ws/dispatch.rs, loom/src/plan_server/hosted/access/frames.rs (the scope_of arm for PlanMessage::LiveWriting: the connection it is sent to, never broadcast) and loom/src/plan_server/routes.rs (the offline return route), and the variants to web/src/plan/api/schema.ts (at most 20 lines; delegate to one loom-software-developer otherwise).
        AFTER THE WORKERS: cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live::write:: plan_server::live::disk:: plan_session::bridge:: plan_server::chat::; cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor. Failures go into the FIX CHAIN in LANES. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom check beside the final review round. Do NOT rebuild web/dist.
        REVIEW FOCUS: no accepted edit can be lost on any path (failed write, removed file, overlap, restart, a merge racing a write); the planner's own writes are never merged back; the registry lock is never held across a disk write or a git call; the pre-turn write is bounded (2 s) and never blocks the bridge lock; solo mode's save path is untouched.
        MUTATION, INTEGRITY and MEMORY: as in live-documents. INTEGRITY: bridge tests change only by additions.
        CONTRACT SURFACE: Rust contracts in loom/src/plan_server/live/write/contract_tests.rs use WriteScheduler::new(clock: Arc<dyn Fn() -> Instant + Send + Sync>) with edited(path), due(now) -> Vec<(PathBuf, WriteReason)> and written(path, outcome); and LiveDocs::for_tests (live-documents) with a writer whose disk_io can be made to fail through a test hook WriteFault::set(path, io::ErrorKind). The bridge contract in loom/src/plan_session/bridge/before_turn_contract_tests.rs uses the existing fake host harness (loom/src/plan_session/bridge/fake_host.rs; read its Harness and delivered helpers, copy their use from tests_queue.rs) with a TurnPins test double that records before_turn calls into the same ordered log the fake host's deliver writes. Disk contracts in loom/src/plan_server/live/disk/contract_tests.rs use DiskMerger::for_tests(docs: &LiveDocs, turns: &TurnFiles) with on_batch(&Batch) and TurnFiles::begin(turn_key, chat, asker), named(turn_key, path), end(turn_key). Web contracts in web/src/plan/live/writing.contracts.test.ts use offline-store.ts save(path, {base, mine}) / take(path) over fake-indexeddb only if already installed, else over the in-memory Store the module exports for tests, and offline-return.ts returnPlan(base, mine, theirs) -> {text, overlaps}.
      files:
        - "loom/src/plan_server/hosted/access/frames.rs"
        - "loom/src/plan_server/live/write/**"
        - "loom/src/plan_server/live/disk/**"
        - "loom/src/plan_server/live/mod.rs"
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
        - "web/src/plan/editor/validation-panel.tsx"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::write::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::disk::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_session::bridge::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::chat::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/live src/plan/editor"
          timeout_secs: 1800
      artifacts:
        - "loom/src/plan_server/live/write/scheduler.rs"
        - "loom/src/plan_server/live/disk/mod.rs"
        - "web/src/plan/live/status.tsx"
        - "web/src/plan/live/offline-store.ts"
      reachable:
        - symbol: WriteScheduler
          from: install_all
          description: "the write scheduler runs from the live service's install"
        - symbol: DiskMerger
          from: install_all
          description: "watcher batches reach the disk merger through the live service's batch hook"
      wiring:
        - source: "loom/src/plan_session/bridge/flow.rs"
          pattern: "before_turn("
          literal: true
          description: "the bridge calls the pre-turn write before delivering a message"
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
          scenario: "p types 'unsaved' into a.md; the file is deleted and a batch reports it removed: a Removed event carries last_text containing 'unsaved', p's channel receives the removed notice, and a later sync update from p is refused"
          rejects: "a merger that drops the live document when its file goes, losing the unwritten edits, or keeps accepting edits for a file that no longer exists"
        - id: pre-turn-write-runs-before-delivery
          file: loom/src/plan_session/bridge/before_turn_contract_tests.rs
          test: plan_session::bridge::before_turn_contract_tests::pre_turn_write_runs_before_delivery
          scenario: "the fake host harness starts a session and sends a message; the shared ordered log shows before_turn(session id) before the fake host's deliver of that message"
          rejects: "calling the pre-turn write from begin_turn, which fires on UserPromptSubmit after Claude already has the prompt"
        - id: offline-return-keeps-both-sides
          file: web/src/plan/live/writing.contracts.test.ts
          test: "offline return keeps both sides of a passage changed while offline"
          scenario: "returnPlan(base 'a b c', mine 'a B c', theirs 'a 2 c'): the text contains both 'B' and '2' and overlaps has one range; returnPlan with mine changing 'a' and theirs changing 'c' yields both changes and no overlap"
          rejects: "a return that sends the tab's current text as the new document text, overwriting what others wrote meanwhile"
        - id: shutdown-step-writes-pending-text
          file: loom/src/plan_server/live/write/contract_tests.rs
          test: plan_server::live::write::contract_tests::shutdown_step_writes_pending_text
          scenario: "an editor's update changes a.md and no write has run; the live service's registered shutdown write step runs: the file holds the edited text when the step returns"
          rejects: "a shutdown path that relies on the scheduler's next tick, which never comes once the process exits"

    - id: live-versions
      name: "Version history on hidden refs, comparisons and restore"
      summary: "Each document gets an attributed version timeline kept in git, people compare any two versions with every changed passage named by who made it, and editors restore a version or one changed block."
      stage_type: standard
      skills: ["loom-rust", "loom-git-workflow", "loom-typescript", "loom-react"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["live-writing"]
      before_stage:
        - command: "test -f loom/src/plan_server/live/write/mod.rs"
          exit_code: 0
          description: "the writer that emits version triggers is in the tree"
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
        | W1 | git plumbing, records tables, authorship spans, triggers from LiveEvents, feature deletion | codex astra | loom/src/plan_server/live/versions/mod.rs; loom/src/plan_server/live/versions/git.rs; loom/src/plan_server/live/versions/store.rs; loom/src/plan_server/live/versions/spans.rs; loom/src/plan_server/live/versions/triggers.rs; loom/src/plan_server/live/versions/tests.rs; loom/src/plan_server/live/versions/git_tests.rs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-versions/w1-store.md |
        | W2 | routes: timeline, feature history, compare, restore, revert block, restore preview | codex sol | loom/src/plan_server/live/versions/routes.rs; loom/src/plan_server/live/versions/restore.rs; loom/src/plan_server/live/versions/route_tests.rs; loom/src/plan_server/wire/history.rs; loom/src/plan_server/wire/fixtures/history.json | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-versions/w2-routes.md |
        | W3 | History panel, feature history page, compare with attribution colours, restore confirmation, named comparisons in hosted mode | codex sol | web/src/plan/history/**; web/src/plan/diff/diff-view.tsx; web/src/plan/diff/open-diff.ts; web/src/plan/router.tsx | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-versions/w3-web.md |
        W2 starts against the Versions and store signatures pinned in its brief; it does not wait for W1. After W1 and W2 return, the main agent adds the registration lines to loom/src/plan_server/live/mod.rs, loom/src/plan_server/wire/mod.rs and loom/src/plan_server/routes.rs and the history schema to web/src/plan/api/schema.ts (at most 20 lines; delegate otherwise).
        AFTER THE WORKERS: cargo test --manifest-path loom/Cargo.toml --lib -- plan_server::live::versions:: plan_server::wire:: plan_server::routes::; cd web && node_modules/.bin/vitest run src/plan/history src/plan/diff src/plan/router.test.tsx. Failures go into the FIX CHAIN in LANES. Then cargo fmt --manifest-path loom/Cargo.toml --all; cd web && node_modules/.bin/oxfmt; one loom check beside the final review round. Do NOT rebuild web/dist.
        REVIEW FOCUS: git plumbing never touches HEAD, the user's index or the working tree (GIT_INDEX_FILE in a private temp file, commit-tree plus update-ref with the old value); ref names built from feature slugs pass git check-ref-format; every history route applies plan 1's read filter and every restore plan 1's role check; restore preserves the Settled: line; no unbounded git output read into memory (cat-file sizes checked against 1 MiB as files/diff.rs does).
        MUTATION, INTEGRITY and MEMORY: as in live-documents.
        CONTRACT SURFACE: Rust contracts in loom/src/plan_server/live/versions/contract_tests.rs use Versions::for_tests(root: &Path, db: &records::Records) over a TempDir git repository with isolated git config, and the pinned API: Versions::make(&self, path: &Path, kind: VersionKind) -> Result<Option<VersionId>> (spans taken from LiveDocs when the document is open, else one span naming the kind's author), the test-only Versions::make_with_spans(path, kind, spans: &[AuthorSpan]), timeline(&self, path, page: Page { before: Option<VersionId>, kind: Option<KindFilter>, person: Option<PersonId> }) -> Result<Vec<VersionRow>>, compare(&self, path, from: VersionId, to: Side) -> Result<Comparison { before: String, after: String, passages: Vec<Passage { range: Range<usize>, author: Author }> }>, restore(&self, docs: &LiveDocs, by: &PersonId, path, from: VersionId, block: Option<Range<usize>>) -> Result<VersionId>, delete_feature(&self, feature: &str) -> Result<()>. VersionKind and Author as common.md pins them; Side { Version(VersionId), Current }. Route contracts call the routes through plan 1's request test helpers (serve_hosted_with(superowner, grants), get_as, post_as) as a commenter, as a viewer with no grant, and for a feature that is missing.
      files:
        - "loom/src/plan_server/records/schema.rs"
        - "loom/src/plan_server/live/versions/**"
        - "loom/src/plan_server/live/mod.rs"
        - "loom/src/plan_server/wire/history.rs"
        - "loom/src/plan_server/wire/mod.rs"
        - "loom/src/plan_server/wire/fixtures/**"
        - "loom/src/plan_server/routes.rs"
        - "web/src/plan/history/**"
        - "web/src/plan/api/schema.ts"
        - "web/src/plan/api/fixtures/**"
        - "web/src/plan/diff/diff-view.tsx"
        - "web/src/plan/diff/open-diff.ts"
        - "web/src/plan/router.tsx"
      acceptance:
        - command: "cargo build --manifest-path loom/Cargo.toml"
          timeout_secs: 1800
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::live::versions::"
          timeout_secs: 1800
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::wire::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --lib plan_server::routes::"
          timeout_secs: 1200
        - command: "cargo test --manifest-path loom/Cargo.toml --test maintainability"
          timeout_secs: 1200
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run src/plan/history src/plan/diff src/plan/router.test.tsx"
          timeout_secs: 1800
      artifacts:
        - "loom/src/plan_server/live/versions/git.rs"
        - "loom/src/plan_server/live/versions/routes.rs"
        - "web/src/plan/history/timeline.tsx"
      reachable:
        - symbol: Versions
          from: install_all
          description: "the version store is installed with the live service and subscribes to its events"
      wiring:
        - source: "web/src/plan/router.tsx"
          pattern: "HistoryPage"
          literal: true
          description: "the feature history page is routed"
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
          scenario: "v1 of a section with no Settled: line; the current text has 'Settled: abc123' as its third line and other edits; restore(v1) by an editor: the document text equals v1's text with the current Settled: line kept where it is, and a Restore row naming v1 heads the timeline"
          rejects: "a restore that writes the old version's text verbatim, removing or bringing back a Settled: line"
        - id: removed-document-restores-at-its-last-path
          file: loom/src/plan_server/live/versions/contract_tests.rs
          test: plan_server::live::versions::contract_tests::removed_document_restores_at_its_last_path
          scenario: "versions exist for doc/product/f/gone.md; the file is deleted; the feature history lists gone.md; restore of its latest version recreates doc/product/f/gone.md with that text"
          rejects: "a history that drops documents whose file no longer exists, or a restore that needs the file to exist"
        - id: commenter-cannot-restore
          file: loom/src/plan_server/live/versions/route_contract_tests.rs
          test: plan_server::live::versions::route_contract_tests::commenter_cannot_restore
          scenario: "POST /api/history/restore by a person granted commenter on the feature: refused with plan 1's role refusal and the file unchanged; GET /api/history by the same commenter succeeds"
          rejects: "a restore route that checks only that the person is signed in"
        - id: missing-feature-gets-not-found-for-history
          file: loom/src/plan_server/live/versions/route_contract_tests.rs
          test: plan_server::live::versions::route_contract_tests::missing_feature_gets_not_found_for_history
          scenario: "versions are recorded for doc/product/g/a.md, then feature g's folder is removed from the checkout; GET /api/history, /api/history/feature and /api/history/compare for g's document, and the same routes for a feature name never created, each answer 404 with plan 1's NotFound body ('No feature here.') and no version text; GET /api/history for a document of the existing feature f by a signed-in person with no grant (a viewer) answers 200 with its versions"
          rejects: "history routes that answer from the version rows without checking that the feature exists, so a missing feature's history leaks, or routes that refuse a viewer because nothing was granted to them"

    - id: live-quality-runs
      name: "Journeys, load runs and the restart run"
      summary: "Adds co-editing, presence, follow and history journeys to the hosted test harness, load runs for 20 people and 10 editors against the 200 ms target, a long-history run, and a restart run that checks at most 2 seconds of typing are lost."
      stage_type: standard
      skills: ["loom-e2e-testing", "loom-performance-testing", "loom-javascript", "loom-ci-cd"]
      implementers: ["claude", "codex"]
      subagent_timeout_secs: 1800
      working_dir: "."
      dependencies: ["live-presence"]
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
        | W1 | browser journeys: co-editing with a scripted disk change, presence and follow, history and restore | codex sol | web/scripts/hosted/journey-live-*.mjs; web/scripts/hosted/live-kit.mjs | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-quality-runs/w1-journeys.md |
        | W2 | protocol-level load runs, history run, restart run, statistics, nightly job | codex sol | web/scripts/live-load/**; web/scripts/live-restart.mjs; scripts/live-history-fixture.sh; .github/workflows/nightly.yml | common.md | doc/plans/planner-collaboration/briefs/hosted-live-collaboration/live-quality-runs/w2-load.md |
        AFTER THE WORKERS: cargo build --manifest-path loom/Cargo.toml and cd web && bun run build, then run each journey, the restart run and a short load run (2 people, 30 s) from the session shell against loom/target/debug/loom through plan 1's harness; record each result and timing with loom memory note "quality-run: ...". A journey that cannot run in the stage sandbox (browser or socket denied) is recorded as such and runs in integration-verify; it is not dropped. Then cd web && node_modules/.bin/oxfmt; one loom check beside the final review round.
        REVIEW FOCUS: thresholds equal the specification's numbers (200 ms p95, 1 s first page, 2 s comparison, 2 s loss, 1 minute back); every run fails loudly on a missed threshold; no process outlives a run; no write outside the run's scratch directory.
        MUTATION, INTEGRITY and MEMORY: as in live-documents.
        CONTRACT SURFACE: web/scripts/live-load/stats.contracts.test.mjs (vitest, the web package's runner; describe 'live load stats', it 'verdict fails on the 95th percentile, not the mean') imports percentile(samples: number[], p: number) -> number and verdict(report: {samples: number[], threshold_ms: number}) -> {p95: number, pass: boolean} from web/scripts/live-load/stats.mjs.
      files:
        - "web/scripts/hosted/journey-live-*.mjs"
        - "web/scripts/hosted/live-kit.mjs"
        - "web/scripts/live-load/**"
        - "web/scripts/live-restart.mjs"
        - "scripts/live-history-fixture.sh"
        - ".github/workflows/nightly.yml"
      acceptance:
        - "cd web && node_modules/.bin/oxfmt --check"
        - "cd web && node_modules/.bin/vitest run scripts/live-load"
        - "bash -n scripts/live-history-fixture.sh"
        - "rg -qF 'live-load' .github/workflows/nightly.yml"
      artifacts:
        - "web/scripts/hosted/journey-live-coediting.mjs"
        - "web/scripts/live-load/run.mjs"
        - "web/scripts/live-restart.mjs"
      wiring:
        - source: ".github/workflows/nightly.yml"
          pattern: "scripts/live-load/run.mjs"
          literal: true
          description: "the nightly workflow runs the live load run"
      contracts:
        - id: latency-report-uses-the-95th-percentile
          file: web/scripts/live-load/stats.contracts.test.mjs
          test: "live load stats verdict fails on the 95th percentile, not the mean"
          scenario: "samples of 100 values: 90 at 50 ms and 10 at 400 ms (mean 85 ms, p95 400 ms) with threshold 200: verdict pass is false and p95 is 400; 96 at 50 ms and 4 at 400 ms: pass is true"
          rejects: "a verdict computed from the mean or the median, which passes a run where one keystroke in ten arrives late"

    - id: integration-verify
      name: "Integration Verification"
      summary: "Rebuilds the web bundle, runs the full Rust and web suites and the journeys and restart run on the built binary, reviews the plan with a security and concurrency focus, and checks the build against sections 03, 04 and 07."
      stage_type: integration-verify
      skills: ["loom-rust", "loom-typescript", "loom-react", "loom-security-audit", "loom-concurrency"]
      implementers: ["claude", "codex"]
      working_dir: "."
      dependencies: ["live-quality-runs"]
      description: |
        Final verification of doc/plans/planner-collaboration/PLAN-hosted-live-collaboration.md (IN_PROGRESS- prefix during the run). Verify FUNCTIONAL INTEGRATION, not only tests passing. NEVER Claude Code auto-memory.
        Use parallel subagents and skills to maximize performance.
        LANES (plan D9): fixes go through the FIX CHAIN: a codex sol job (gpt-6.2-sol, effort xhigh, brief by absolute path) with the failure or finding; codex astra (gpt-6.2-astra) first for a security, concurrency or data-loss finding and for a second attempt with both attempts; then loom-senior-software-engineer at effort high; then loom-advisor. Codex compiles only; you run every check. Every reviewer is loom-code-reviewer on opus, and each fix is re-reviewed.
        CONTEXT: the plan's Decisions and Deferred points, common.md (doc/plans/planner-collaboration/briefs/hosted-live-collaboration/common.md), loom memory show --all (the "live-merge:", "interface-drift:" and "quality-run:" entries first), doc/loom/knowledge/INDEX.md and only the planner sections it points to.
        FIRST: cd web && bun run build, so web/dist matches the merged sources; then run loom check integration-verify once. Zero tolerance; nothing is pre-existing.
        DEPENDENCY GATE (session shell, network to the advisory database): cargo audit (from loom/) and cargo deny --manifest-path loom/Cargo.toml check advisories; a finding on yrs, similar or a new web dependency is fixed or recorded with its advisory id and reason in loom memory. scripts/flake-check.sh with the live modules (plan_server::live, plan_server::ws) added to its filters for this run; cd web && bun run test:browser.
        FUNCTIONAL (session shell, after the builds, through plan 1's harness): run scripts/hosted-journeys.sh loom/target/debug/loom <scratch dir> (plan 1's journeys and this plan's journey-live-* files) and web/scripts/live-restart.mjs against loom/target/debug/loom and a 60-second load run with 20 people and 10 editors; every journey passes, the restart run loses at most 2 s and is back within 1 minute, the load run's p95 is reported (a CI-runner p95 above 200 ms is recorded as loom memory note "quality-run: ..." for the nightly lane, which owns that threshold). Then confirm solo mode is unchanged: loom plan without --hosted shows the Save button and no presence bar, and a save still goes through POST /api/save.
        CODE REVIEW: spawn parallel loom-code-reviewer subagents (opus): security (frame parsing and channel ownership, identity stamping, role checks on sync updates and restore, path handling in open and restore, git ref names from slugs, the read filter on every history route), concurrency (lock order across LiveDocs, the writer thread, the watcher hook and the bridge; no lock across disk or git I/O), data loss (every path where an accepted edit could vanish), architecture (nothing Yjs stored; solo paths untouched), test coverage. Fix every finding through the FIX CHAIN in LANES; every finding is fixed or disputed, never deferred. Weigh every pending reviewer suggestion; resolve each implemented one with loom memory resolve <id> --outcome implemented --reason <what changed>.
        SPEC CONFORMANCE: read sections 03, 04 and 07 against the build; fix the code for each gap or record spec-conformance: decisions and questions.
        Record discoveries to loom memory for knowledge-distill, including every knowledge file contradicted by the tree: loom memory note "stale-knowledge: <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>".
      acceptance:
        - command: "cargo test --manifest-path loom/Cargo.toml --all-targets --no-fail-fast"
          timeout_secs: 3600
        - command: "cargo clippy --manifest-path loom/Cargo.toml --all-targets -- -D warnings"
          timeout_secs: 1800
        - "cargo fmt --manifest-path loom/Cargo.toml --check"
        - command: "RUSTDOCFLAGS='-D warnings' cargo doc --manifest-path loom/Cargo.toml --workspace --all-features --no-deps"
          timeout_secs: 1800
        - command: "cargo build --manifest-path loom/Cargo.toml && loom/target/debug/loom --version"
          timeout_secs: 1800
        - "cargo deny --manifest-path loom/Cargo.toml --offline check licenses bans sources"
        - command: "cd web && node_modules/.bin/tsc -b --noEmit"
          timeout_secs: 900
        - "cd web && node_modules/.bin/oxlint --deny-warnings"
        - "cd web && node_modules/.bin/oxfmt --check"
        - command: "cd web && node_modules/.bin/vitest run"
          timeout_secs: 2400
        - command: 'cd web && d=$(mktemp -d "${TMPDIR:-/tmp}/planner-dist.XXXXXX") && node_modules/.bin/vite build --outDir "$d" --emptyOutDir --logLevel error && diff -r "$d" dist'
          timeout_secs: 900
      wiring_tests:
        - name: "the hosted planner still starts"
          command: "loom/target/debug/loom plan --help"
          success_criteria:
            exit_code: 0
            stdout_contains: ["--hosted"]
      files:
        - "web/dist/**"
        - "loom/**"
        - "web/src/**"
        - "web/scripts/**"
        - "scripts/**"
        - ".github/workflows/nightly.yml"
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
        Update README (hosted mode: live editing, history, the operator note that git push --mirror publishes refs/loom/versions/) and CONTRIBUTING (the nightly live-load job) where integration-verify left a gap; if nothing user-facing changed elsewhere, record why in memory.
        SUGGESTIONS: record every unimplemented reviewer suggestion in concerns or its topic, then resolve it promoted, merged or discarded.
        RECEIPTS: every memory taken into knowledge gets loom memory resolve <id> --outcome promoted|merged|discarded|deferred right after the write that used it; finish with loom memory pending --strict.
        LAST, if this stage removed structural issues: loom knowledge check --write-baseline doc/loom/knowledge/check-baseline.txt
      acceptance:
        - "loom knowledge check --strict --baseline doc/loom/knowledge/check-baseline.txt"
        - "loom memory pending --strict"
      files: ["doc/loom/knowledge/**", "README.md", "CONTRIBUTING.md"]
```

<!-- END loom METADATA -->
