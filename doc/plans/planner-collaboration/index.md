# Planner Collaboration — Metaplan

Settled: 242def28769f

This metaplan cuts the [planner-collaboration vision](../../product/planner-collaboration/index.md)
into loom plans. The goal is a hosted mode of `loom plan`: teammates on their own machines sign in
through the organisation's sign-in provider and plan a feature together, with presence, live
co-editing, shared chats with Claude, comments, reviews, attributed version history and an inbox.
Solo mode stays as the planner is today, apart from losing its Share control and keeping every
planner setting, including the web fetch policy and the automatic summary rebuild switch, in loom's
configuration (section 01 "Planner settings").

It builds on the planner as it stands (feat-planner): the hand-written thread-per-connection HTTP
server in `loom/src/web_server/` and `loom/src/plan_server/` with one WebSocket per browser tab,
the Claude session bridge in `loom/src/plan_session/` (interactive Claude Code in a private tmux
server, events through hooks), the document model, watcher and runtime directory in
`loom/src/planning/`, and the React, Jotai and CodeMirror 6 front end in `web/src/plan/`. Today the
planner allows one chat session and one summary session at a time, keeps runtime state as plain
JSON files, and has no database and no CRDT library.

## Policies and standards

- `CONTRIBUTING.md` (the gate): `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  rustdoc with `-D warnings`, `cargo audit`, `cargo deny check`, `cargo test --all-targets
  --no-fail-fast`, `scripts/flake-check.sh`, and `bun run check` plus `bun run test:browser` for
  `web/`, with the committed `web/dist` matching a fresh build. Binds every plan as its quality
  gate. New dependencies (SQLite, `yrs`, Yjs packages, JWT verification) must pass `cargo deny`
  licence and advisory checks and are added with `cargo add` / `bun add`.
- `CONTRIBUTING.md` (code guidelines): production files at most 400 lines and functions at most 50,
  enforced by `cargo test --test maintainability` with no new baseline rows; `anyhow` errors with
  context; no `unwrap()` in production code. Binds every plan.
- `CONTRIBUTING.md` (writing tests): `test_<action>_<condition>` names, `TempDir` isolation,
  `#[serial]` for process-global state, no writes to the real `~/.loom` or `~/.claude`, no process
  that can outlive a test, isolated git config in tests that shell out to git, and tests that can
  fail. Binds every plan.
- Project `CLAUDE.md`: no backwards compatibility or migration routines while loom is under active
  development, and fixes must hold for every language and project loom drives, not only loom
  itself. Binds every plan.

## Technical decisions

### Where things are kept

- **Document text lives only in the Markdown files.** The live shared state of an open document
  (a Yjs document on the server) exists only in memory while someone has the document open, and
  is rebuilt from the file whenever it is opened again or the planner restarts. It is never saved
  to a database. This follows the vision's principle that the files are the documents, and avoids
  a second copy of the text that would have to be kept in step with git and Claude. (Decided with
  the user; vnkt's approach of saving Yjs snapshots in its database was considered and rejected
  for this reason.)
- **Records live in one SQLite database.** Superowner and owner levels, roles and their logs, chats and their
  messages, permission prompts and their answers, comment threads, suggested edits, review
  requests and answers, settle snapshots, version attributions, inbox items and each person's
  "last seen" versions are rows in one embedded SQLite database, used through `rusqlite` with its
  bundled SQLite. A database gives transactions and the cross-feature queries the inbox and
  review panel need; plain JSON files, as the planner keeps today, would not. (Decided with the
  user.)
- **The database sits in the runtime directory, outside the checkout.** Its default place is the
  planner's existing per-project runtime directory, `~/.loom/plan/<project-key>/`, as
  `records.sqlite`. That directory is already mode 0700, and Claude sessions' sandbox already
  denies reading it apart from its `drafts/`, `claims/` and `attachments/` subdirectories, which
  section 09 requires of the records. The database is never under the project's `.loom/`, a
  `./loom/` folder or anywhere else inside the checkout: there sessions could read or change it,
  an environment committing with `git add -A` would commit private discussion, and `git clean` or
  a fresh clone would delete it. An operator who wants the records beside the project sets the
  runtime directory to a folder on the same persistent volume as the checkout, outside it
  ([section 01](../../product/planner-collaboration/section_01.md#what-an-operator-configures)).
  (Decided with the user.)
- **Positions that must outlive a live document are stored as text, not Yjs positions.** Because
  a live document is rebuilt from the file, Yjs relative positions do not survive a rebuild.
  Comment anchors are stored as the quoted passage plus its offsets in a known version and are
  re-matched against the current text when a document is opened or changes on disk; an offline
  browser's edits are merged as a three-way text merge against the text it last synced, then
  applied to the live document as edits. This is the cost of keeping the file as the only copy of
  the text.

### Versions in git

- **Fine-grained versions are commits on hidden refs.** Each version of section 07 (after a
  pause in editing, a Claude turn, a restore, a merge from disk) is a git commit in the project
  repository on a per-feature ref under `refs/loom/versions/`, never on a branch. The planner
  writes these commits with git's plumbing and a private temporary index, so the checked-out
  branch, the working tree and the user's index are never touched. Blobs are shared with the
  branch's own commits, so the repository grows only by what changed. Who contributed what, down
  to the changed passage, is a record in SQLite keyed by the version's commit id. (Decided with
  the user: this is how "version history piggybacks on git".)
- **The branch still gets real commits.** Mark settled commits the settled document onto the
  checked-out branch as it does today, with the signed-in person as author, and owners'
  **Commit changes** commits the feature's changed documents the same way
  ([section 09](../../product/planner-collaboration/section_09.md#commits)). The hosting
  environment may also commit on its own schedule. The timeline shows those branch commits as
  Commit versions, read from the branch's history; the hidden refs only hold the versions between
  branch commits. (Decided with the user.)
- **A mirror push would publish the hidden refs.** A plain `git push` or clone does not carry refs
  under `refs/loom/`, but `git push --mirror` does. The operator documentation says so;
  documenting it is enough, since the hosting environment owns pushing.

### Live transport and libraries

- **The server side of Yjs is `yrs`**, the Rust port of Yjs, speaking the standard y-sync and
  awareness protocols; the browser uses `yjs`, `y-protocols` and `y-codemirror.next`. vnkt is
  Bun/TypeScript, has no text editor and keeps whole objects in Yjs maps, so its code is a
  pattern to follow, not code to lift: its awareness framing, its pointer interpolation and its
  follow mode are the parts worth copying. aurora-ui holds only a colour palette helper and avatar
  menus.
- **Live updates share each tab's existing WebSocket.** Yjs sync and awareness travel as binary
  frames multiplexed by document over the one WebSocket per tab the planner already opens, rather
  than one socket per document; the cap of 48 live connections rises to fit 20 people with
  several tabs each. The server stays on its thread-per-connection model: `yrs` is synchronous,
  and 20 people per feature do not need an async runtime.
- **No schema migrations; a schema change resets only its part.** Each module's tables are one
  part of the SQLite schema. While loom is under active development there is no migration code,
  as the project's `CLAUDE.md` requires: a part whose schema changes is created afresh and every
  other part keeps its rows, after a copy of the whole database is saved beside it. Levels and
  roles are parts of their own, so an upgrade that changes chats or reviews never clears who runs
  the planner or who may edit a feature. (Decided with the user.)

## Plan map

Three plans, run one after another, and a fourth, added after they finished, that takes hosted
mode to macOS. (Decided with the user: as few plans as possible.) Loom runs
the stages inside a plan in parallel wherever they do not depend on each other, so parallel work
comes from each plan's stage graph, not from the number of plans; each stage is its own session,
so a larger plan does not crowd any one agent's context. The plans are cut where a later plan is
better written after the earlier one has landed:

- the foundation (identity, roles, operation) is security-sensitive and every other part checks
  its actions through it;
- the live layer (co-editing, presence, versions) carries the most technical uncertainty, so the
  plan for chats and reviews, which build on its positions, edits and versions, is written once
  it works rather than against assumptions about it.

| # | Plan | Sections | Needs |
| --- | --- | --- | --- |
| 1 | Hosted foundation | 01, 02, 09 (operation) | — |
| 2 | Live collaboration | 04, 03, 07 | 1 |
| 3 | Chat rooms, reviews and inbox | 05, 06, 08, 09 (Claude sessions, commits) | 1, 2 |
| 4 | Hosted mode on macOS | 01 (platforms) | 1, 2, 3 |

Tests of the quality targets are built with the parts they measure: plan 1 builds a harness that
starts the built binary with `--hosted` behind a small trusted-header identity proxy and drives
several browser contexts as different people; plans 2 and 3 add their journeys, load runs and
restart runs to it. Load runs that measure latency run nightly, with their thresholds, rather than
on every push, because latency on a CI runner says little about a real network.

## 1. Hosted foundation (`PLAN-hosted-foundation.md`)

Delivers hosted mode, identity, per-feature roles and operating the process. Its parts:

- **Mode and configuration.** `loom plan --hosted` with `--public-url`, `--provider`,
  `--trusted-proxy` and `--sign-out-url`; every hosted setting as a `plan.*` key in loom's
  configuration through `loom config`, with section 01's defaults, the "Superowners" setting
  among them; one up-front check of flags and
  file together that stops the planner with one line per problem; `loom config` reads and writes
  either configuration file from its command line as well as its editor; solo mode loses its
  Share control; the web fetch policy and its hosts move into loom's configuration in both modes,
  so no operator-controlled setting lives anywhere else; planner settings show read-only, "Set by
  your operator", in hosted mode, and the web fetch policy and its hosts are operator-only.
- **Identity.** The signed-assertion mode (JWT verification against the operator's key source,
  issued for the request's address) and the trusted-header mode (with `--trusted-proxy` and its
  warning, and a request carrying an identity header twice refused; Entra application proxy
  refuses to start without `--trusted-proxy`), with the field names of the five named provider kinds (Pomerium, Microsoft Entra
  application proxy, Authelia, Traefik forward-auth, oauth2-proxy; Azure's "Easy Auth" is not
  one); forwarded scheme and host,
  or the pinned public URL; the open planner with nicknames, its start warning and its permanent
  banner; the "You are not signed in" screen; closing live connections within 5 minutes of the
  provider's session ending; Sign out through the provider's address (Microsoft's common sign-out
  address for Entra application proxy).
- **Records store.** The SQLite database in the runtime directory and its first records: people
  (stable id, display name, email, avatar, groups, last sign-in), superowner and owner levels,
  roles granted on features, and their logs.
- **Levels and roles.** The first person to sign in to a new planner becomes its superowner
  unless the "Superowners" setting names them; superowners make people owners or superowners in
  the People dialog, nobody lowers another superowner, and the last one cannot step down.
  Superowners and owners create features, and the creator owns a feature; features without
  owners are run by superowners. The Roles control replaces Share: a feature's owners and the
  superowners grant commenter, editor or owner to a person by email or identifier (including
  people not yet signed in; by identifier only with Entra application proxy, whose emails never
  identify anyone) and commenter or editor to a provider group; a person holds the
  highest of their own and their groups' roles; nobody lowers another owner, and anyone may lower
  their own role; the role and level logs; changes reaching open views within 5 seconds. In
  hosted mode the planner's route roles (viewer, holder) give way to a per-feature check of the
  person's role against
  [section 02's permission table](../../product/planner-collaboration/section_02.md#role-permissions)
  on every route, WebSocket command and frame. Every signed-in person sees every feature, at
  least as a viewer, and a missing feature answers like one that never existed. Superowners and
  owners edit standalone plans and everyone else reads them; project-wide documents are
  read-only.
- **Operation.** `/healthz` and `/readyz`; the operator log on standard output with lifecycle
  events only and no document or chat text; the SIGTERM sequence (banner, refuse new turns and
  chats, write pending text, ask running turns to finish, exit within 25 seconds, a second
  SIGTERM ends at once); refusing `loom init`, `loom run`, pressure runs and Abandon run and hiding
  their controls and the dashboard link; the repository rules (a git checkout, not a stage
  worktree, nested repositories read only, solo refused while a hosted planner serves the
  project); the runtime directory created 0700, required writable and never served; the read-only
  banner when `claude` or the sandbox prerequisites are missing; browsers reconnecting by
  themselves after a restart and returning to their place.
- **The hosted test harness** described under the plan map, with journeys for sign-in, the open
  planner, levels, role enforcement and what a person without a grant sees.

Covers: section_01, section_02, section_09#what-a-hosted-planner-does, section_09#the-repository, section_09#operating-the-process, section_09#stopping, section_09#restart-and-recovery, section_09#records-and-retention, section_09#security-in-operation, section_09#left-to-the-hosting-environment

Implements [section 01](../../product/planner-collaboration/section_01.md) and
[section 02](../../product/planner-collaboration/section_02.md) in full, and the operating parts of
[section 09](../../product/planner-collaboration/section_09.md); section 09's Claude sessions and
commits belong to plan 3, and its restart rules for live text and chats are completed by plans 2
and 3. The first stage builds the mode switch, identity, the records store and the harness kit
with its sign-in and open-planner journeys; levels and roles, and operation, then run in parallel, each
adding its own journeys to the kit.

Depends on nothing in this feature. Plans 2 and 3 depend on its identity on every request, its
records store, its role check and its harness. The SIGTERM step that writes pending text has
nothing to write until plan 2's write path exists; plan 2 connects it.

Risks: identity is security-sensitive (signature checks, header trust, origin checks) and gets
security review focus; the hosted path must never fall back to solo's token gate, and solo's gate
must stay as it is; a key source that cannot be reached at start stops the planner rather than
admitting everyone. Every route, WebSocket command and frame must check the person's role, since
hiding a control is never the guard; nobody may lower another owner or superowner, and the first
sign-in raise must fire once and never when the operator names the superowners. Every signed-in
person reads every feature, so read paths are tested with a person who holds no grant. A feature whose folders disappear through git keeps its records,
hidden, until it returns or a new feature in the planner takes its name
([section 02](../../product/planner-collaboration/section_02.md#deleting-a-feature)); nothing is
deleted because a branch was switched.

## 2. Live collaboration (`PLAN-hosted-live-collaboration.md`)

Delivers what people see and do together in a document, and the history behind it. Its parts:

- **Spike first.** Before the rest is built, a stage proves on `yrs` that a change made on disk
  merges into a live document while people type without losing either side, and that an offline
  browser's edits merge back by three-way text merge. The later stages build on what it proves.
  This is the least certain part of the feature.
- **Live documents.** A `yrs` document per open document, built from the file when the first
  person opens it and dropped when the last leaves; y-sync over the tab's WebSocket;
  `y-codemirror.next` in the existing editor for Live preview and Source, with undo of the person's
  own edits only; rendered views (file mode, concept-mode source passages) updating live and
  keeping the reader's place; a role drop turning the editor into the rendered view; plan
  validation that never blocks a write.
- **Writing to disk.** About 2 seconds after typing stops, at least every 10 seconds while typing,
  on Ctrl-S, when the last person closes, before a Claude turn, before a settle and before a commit;
  only the bytes people changed; the status line ("Saved", "Saving…", "Offline — edits kept in this
  browser", "Can't write to disk"); the SIGTERM write step plan 1 left open.
- **Merging changes from disk.** Changes from Claude, git or scripts merged in as edits that touch
  only what changed, attributed to Claude (with the chat) or to a repository change; the "Claude
  changed this passage while you were editing" notice; removed or renamed files turning
  read-only; offline editing kept in the browser with its notice on return; the position-mapping
  function that moves a stored position through an edit, which plan 3's comment anchors use.
- **Presence and pointers.** Per-feature presence over the awareness protocol, per person not per
  tab, with the 30-second grace and the away state; Claude as a participant during a turn; the
  presence bar with up to 8 avatars and "+N", hover details and Go to; small avatars in the
  navigation tree; identity colours picked by a hash of the stable id, with people present
  together kept apart by a minimum hue, saturation and brightness distance; pointers anchored to
  text in every reading view, with edge markers, fading labels, selection tints, at least 8
  updates a second with interpolation, and the "Show others' pointers" and "Share my pointer"
  toggles; editor cursors and selections; follow mode; the accessibility rules; minimal payloads,
  nothing stored.
- **Version history.** Versions on hidden refs at each moment of
  [section 07's table](../../product/planner-collaboration/section_07.md#when-a-version-is-made),
  with the version pause setting; branch commits read into the same timeline; contributors per
  version and per changed passage; the History timeline with filters and paging of 50; the
  feature's history page including removed documents; comparing any two versions in the existing
  diff views, and the named comparisons rebuilt on versions so they survive restarts; restore and
  revert-one-block, arriving as one edit, with the confirmation naming who has the document open;
  recreating a removed document from its history.
- **Tests on the harness.** Co-editing, presence, follow and history journeys with Claude replaced
  by a scripted file change; a load run of 20 people in one feature and 10 editing one document
  against the 200 ms target; a restart run that kills the planner during typing and checks at most
  2 seconds lost and work again within 1 minute.

Covers: section_04, section_04#deferred-to-planning, section_03, section_03#deferred-to-planning, section_07, section_07#deferred-to-planning, section_09#restart-and-recovery

Implements [section 04](../../product/planner-collaboration/section_04.md),
[section 03](../../product/planner-collaboration/section_03.md) and
[section 07](../../product/planner-collaboration/section_07.md) in full, and the live-text part of
[section 09's restart rule](../../product/planner-collaboration/section_09.md#restart-and-recovery)
(at most 2 seconds of typing lost; plans 1 and 3 own the rest). It settles their deferred
points with the decisions above: no Yjs persistence; vnkt's database approach not copied; vnkt's
cursor overlay, interpolation and follow mode copied as patterns and re-anchored to text; the
hash-and-distance colour rule; versions on hidden refs; the solo holder, presence and "Send to
author" code left to solo mode and not reused. After the spike and live documents, writing and
merging, version history and presence run one after another: they register in the same files, and
version history consumes the writing stage's events.

Depends on plan 1 for identity, roles, the records store and the harness. Plan 3 builds on its
live documents, its pre-turn write and Claude-edit attribution, its position mapping and its
versions (turn diffs, approvals, settle snapshots, "since you last looked").

Risks: the "no accepted edit is silently lost" rule, the 2-second durability target and 200 ms for
10 editors are where this plan can fail, which the spike addresses first. Attributing a disk
change to the right Claude turn needs the session bridge to report the files each turn writes,
which today's hook events carry. A pointer in a rendered view must map back to a source position
so it lands on the same word for everyone, which needs a source map from the Markdown renderer. A
version every 45 seconds per document over a feature's life must stay cheap in git and meet the
1-second timeline and 2-second comparison targets on a long history.

## 3. Chat rooms, reviews and inbox (`PLAN-hosted-rooms-and-reviews.md`)

Delivers the shared chats and the asynchronous side. Its parts:

- **Chat rooms.** Several Claude sessions live at once in a feature and across the planner,
  replacing today's one-chat limit in hosted mode; the planner-wide cap on Claude turns in
  progress (chats, drafting sessions, summary rebuilds) with "waiting for Claude to be free";
  chats, messages, prompts and answers kept as records for the life of the feature, so ended
  chats stay readable and survive restarts; the chat list with live state and who is in each room;
  joining and leaving with the 30-second grace; typing indicators; messages to people versus
  messages to Claude (`@claude`, the "to Claude" toggle, slash commands) with the commenter rule;
  Claude reading the room's conversation since its last turn; the queue, one turn per message,
  its asker, withdraw-or-edit by the author only; prompts answered by the asker, or by an editor
  or owner once the asker has left; Stop for everyone with queued messages returned to their
  authors; ending a chat; "interrupted by a restart"; WebFetch's **Allow this session** without
  **Always allow**; the operator log line naming the person for each turn.
- **Comments.** Threads anchored to passages (stored as quote and offsets and moved through edits
  with plan 2's position mapping), document-level threads, replies, editing and deleting,
  mentions; threads in the margin, the comments panels and open counts; threads on summary
  sentences anchored on the source passages they cite, and counts on overviews; "passage removed"
  and "document removed"; suggested edits with Accept and Reject, the changed-passage confirmation
  and "Save with errors" for plans; resolving and reopening; **Add to chat** carrying the thread.
- **Reviews and settling.** Review requests, Approve and Request changes, unrequested answers,
  stale approvals and "document changed since"; Mark settled as an owner action with the review
  dialog, the person named and the review snapshot kept with the settle version; settle commits
  and **Commit changes** with the signed-in person as author and the environment's git identity
  as committer.
- **Inbox.** The Inbox control with its unread count and the tab-title count; the popover with
  filters; the events of
  [section 08's table](../../product/planner-collaboration/section_08.md#what-reaches-the-inbox)
  and their rules; grouping; "Waiting on you"; the "your turn" pill for prompts; read state per
  person across browsers; the read-item period; "3 for you" on Home cards; "What changed since you
  last looked" kept per person against the version they last saw. Inbox items are derived from
  the records the other parts keep (role and level logs, messages, comments, review requests, answers,
  prompts) plus each person's read state, so no other part carries inbox code: one place
  builds items, so an event cannot be wired in one module and missed in another.
- **Tests on the harness.** Chat, comment, review and inbox journeys with several people; a load
  run of 20 people in one room against the 400 ms message target; a restart run with a turn in
  progress.

Covers: section_05, section_09#claude-sessions, section_09#restart-and-recovery, section_06, section_06#deferred-to-planning, section_09#commits, section_08

Implements [section 05](../../product/planner-collaboration/section_05.md),
[section 06](../../product/planner-collaboration/section_06.md) and
[section 08](../../product/planner-collaboration/section_08.md) in full, and the Claude-session,
commit and chat-restart parts of
[section 09](../../product/planner-collaboration/section_09.md). Chat rooms and comments with
reviews run as parallel stages; the inbox follows them.

Depends on plan 1 for identity, roles and records, and on plan 2 for live documents, the pre-turn
write, Claude-edit attribution, position mapping and versions. Nothing in this feature depends on
it.

Risks: the session bridge today assumes one chat, so concurrent sessions touch its reservation,
its tmux handling and its recovery; a restart must keep the chat's record without restarting a
turn; a turn's prompt must pass the room's conversation to Claude without letting one person's
message pose as another's. Re-anchoring a thread after a large rewrite by Claude or git must
follow section 04's matching rule and fall back to "passage removed" rather than attach to the
wrong words. The 200 ms target for a prompt reaching the pill and the 2-second target for inbox
items need a push path, not polling of the records.

## 4. Hosted mode on macOS (`PLAN-hosted-cross-platform.md`)

Makes hosted mode work, and proves it works, on macOS, the platform loom runs on besides Linux.
WSL is treated as Linux: the plan does no WSL-specific audit, fixes, tests or guide text, and a
way WSL deviates from Linux is not supported. (Decided with the user: WSL is Linux; if it deviates
from Linux, loom does not support it.) Windows itself is out of scope, since loom does not
support it. Plans 1 to 3 built and tested hosted mode on Linux only, so nothing yet shows it
starts, serves and stops correctly elsewhere. (Decided with the user: the spec states the target;
hosted mode is not called supported on a platform until it has been tested there.) Its parts:

- **Audit.** Find what hosted mode does that differs by platform: signal handling for the
  graceful stop, the listen address and port fallback, paths of the planner's data and the
  repository, file locking and watching, the Claude session sandbox and its prerequisites, and
  tmux handling for concurrent chat sessions.
- **Fixes.** Make each difference behave as sections 01 and 09 describe on macOS.
- **Tests.** Run the hosted harness of plans 1 to 3 (the identity proxy, several browser contexts
  as different people, the chat, comment, review and restart journeys) on macOS in CI beside
  Linux, as a required check. Load runs stay nightly on Linux only, since their latency
  thresholds are set for that environment.
- **Operator guide.** Add starting a hosted planner on a macOS workstation.

Covers: section_01#starting-a-hosted-planner

Implements the platform paragraph of
[section 01's Starting a hosted planner](../../product/planner-collaboration/section_01.md#starting-a-hosted-planner).

Depends on plans 1, 2 and 3, all done. Nothing depends on it.

Risks: CI runners for macOS may lack what the harness needs (browsers, tmux, the sandbox's
prerequisites); macOS stays unsupported until the harness runs there.

## Spec work outside these plans

The vision's decision that feat-planner's single-author sections 02, 05, 07, 08, 10 and 12 are
revised to describe solo mode and point here for hosted mode has not been done: none of them
mentions this feature yet. That is a refinement of the feat-planner product spec, not a code plan.

## Open questions

- **Plan 4's `Implements:` scope.** Should plan 4 implement only
  `section_01#starting-a-hosted-planner` (its platform paragraph), as the entry's `Covers:` line
  says, or also name section 09's `operating-the-process`, `stopping` and
  `restart-and-recovery` headings, since the macOS runs prove those behaviours there?
  Recommendation: keep only `section_01#starting-a-hosted-planner`, because plans 1 to 3 already
  implement section 09 and plan 4 only shows those behaviours hold on macOS.
- **How often the macOS hosted journeys run in CI.** macOS runner minutes cost more than Linux
  ones. Options: (a) on every push and pull request as a required check, as this entry says;
  (b) required, but only when Rust, web or hosted harness files change, using the `changes` filter
  the Linux `hosted-journeys` job already uses; (c) nightly only, not gating a merge.
  Recommendation: (b), because it keeps macOS a gated, supported platform without paying for
  runs on changes that cannot affect hosted mode.
