# Planner Collaboration — Product Vision

Settled: 7b96facfc807

Teammates on their own machines plan a feature together in one hosted planner: they see each other,
edit the same documents at once, talk to each other and to Claude in shared chats, and review and
approve the specs and plans asynchronously.

Status: draft vision (2026-11-29). Each section listed under
[Specification sections](#specification-sections) becomes its own
a section file in this directory, numbered as in the table.

## Problem

The planner ([feat-planner vision](../feat-planner/index.md)) is built for one person at a time.
Several browsers can watch one `loom plan` server, but the multi-user behaviour it has today is
broken for real team use:

- **Authoring is a sticky lock on one browser.** Whoever first chats, saves or settles holds
  authoring, and every other browser is read-only. There is no way to hand it over, release it or
  ask for it. A holder who keeps a tab open blocks everyone else indefinitely, and a browser that
  never opens a live connection holds it until the server restarts.
- **Identity is a browser cookie plus a self-chosen name.** Anyone with the link can call
  themselves anything. Two people in one browser are one author; one person in two browsers is
  locked out by themselves. Names are lost on restart.
- **The chat belongs to the holder.** Only the author can talk to Claude, answer its prompts or
  stop it; everyone else watches. When the author's machine sleeps for 10 minutes, the chat ends.
- **Teammates on other machines can barely reach it.** The server listens on loopback by default.
  Others join through an SSH tunnel or a plain-HTTP bind to a raw IP address; host names, HTTPS
  and reverse proxies are refused, and everyone shares one never-changing token.
- **There is no asynchronous collaboration.** No comments, no reviews by named people, no
  attributed history. "Send to author" (in memory, at most 20, lost on restart) is the only way a
  viewer can contribute. Mark settled records no person.

A team that wants to plan a feature together falls back to screen sharing, chat apps and pull
request comments outside the planner.

## Vision

The planner runs in two modes, supported equally:

- **Solo**: `loom plan` on your own workstation, exactly as it works today.
- **Hosted**: a planner the system runs on a VM, in Kubernetes or similar, normally behind the
  organisation's sign-in portal, or open with self-chosen nicknames for a quick setup. Teammates open it in their browsers from their own machines.

In hosted mode a person signs in through the portal and the planner knows who they are. The
first person to sign in becomes the planner's superowner and makes others owners; owners create
features and own them. Everyone else sees every feature as a viewer until a feature's owners give
them (or, where the portal reports them, their group) a higher role on it. Inside a feature
they see who else is there, which document each person is on and where their pointer is. They
edit a document together with each other and with Claude, and everyone sees the same text. Each
chat in the feature is a shared room: people talk to each other there, and address Claude when
they want it to act. Several chats can run at once. Between live sessions, people leave comments
on passages, suggest edits, request and give reviews, and read an attributed history of every
document. An inbox tells each person what is waiting on them.

The documents stay what they are today: Markdown files in git. The planner writes specs and
plans; what happens to the repository afterwards (branches, pushes, pull requests, execution) is
the hosting environment's business.

## Principles

- **The files are the documents.** The Markdown files in the repository always hold the current
  text. Claude, git and loom keep working on them as they do today. Live editing is a way of
  changing those files, never a second copy of them.
- **Discussion is kept as records.** Comments, chat, reviews and approvals are kept as ordinary
  records that outlive any editing session, never inside the live-editing state.
- **Identity comes from the deployment.** In hosted mode the planner trusts the identity the
  sign-in portal vouches for and never lets a person choose who they are.
- **Nobody locks anybody out.** No person holds the documents or the chats. Several people edit
  and talk at once; roles decide what each may do.
- **Solo stays as it is.** Solo mode gets nothing more than the planner has today, and loses only
  its Share control: working together is what hosted mode is for.

## Users

- **Superowners** (hosted): the first person to sign in, or the people the operator names, and
  anyone a superowner promotes; they make people owners and act as owners of every feature.
- **Feature owners** (hosted): people a superowner allows to create features, and anyone made an
  owner of a feature; they grant roles on it, write and settle its documents, and request reviews.
  A feature may have several owners, all equal.
- **Editors**: given edit rights on a feature; they edit documents and talk to Claude.
- **Commenters**: read, chat with people and comment, without editing or addressing Claude.
- **Viewers**: everyone signed in, on every feature where they hold no higher role: they read the
  feature, its chats and its comments.
- **Operators**: the people who provision a hosted planner: they choose the sign-in provider,
  the environment's Claude account or API key, and the repository the planner works in.
- **Solo users**: one person on their own workstation, as today.

A person's role is per feature: the same person can own one feature and only view another.

## Goals

1. Teammates on separate machines plan one feature together in real time: presence, live
   pointers, simultaneous editing and shared chats with Claude.
2. Teammates collaborate asynchronously: anchored comments, suggested edits, named reviews and
   approvals, and an attributed version history.
3. A hosted planner identifies every person through a pluggable sign-in provider and enforces
   per-feature roles.
4. Hosted mode and solo mode are both supported equally; solo mode is unchanged apart from
   losing its Share control.

## Non-goals

- Running `loom run`, pressure runs or other execution from a hosted planner. The system runs
  `loom plan`; execution happens elsewhere.
- Branching, pushing or opening pull requests. The hosting environment decides the branching
  strategy.
- Choosing or managing the Claude account. The planner runs `claude` as it does today; the
  provisioned environment supplies the account or API key.
- Collaboration features in solo mode.
- Email or other notifications outside the planner.

## Anti-goals

- A second source of truth for document text next to the files.
- Keeping comments, chat or approvals inside live-editing state, where they would be lost,
  duplicated or out of date.
- A lock or holder that one person's absence or open tab can turn into a block for everyone.

## Quality requirements

- **Live latency**: a pointer movement or an edit reaches other people in the same
  feature within 200 ms at the 95th percentile, for people on the same continent as the planner.
  A chat message reaches everyone in the chat within 400 ms at the 95th percentile, on the same
  terms.
- **Consistency**: within about 1 second of the last keystroke, everyone with a document open sees
  identical text. No accepted edit, from a person or from Claude, is silently lost.
- **Durability**: accepted edits reach the file on disk within about 2 seconds of typing stopping.
  Every saved state is recoverable from history.
- **Scale**: up to 20 people present in one feature, and up to 10 editing one document at
  once, without breaking the latency target.
- **Recovery**: after a hosted planner restarts, people can work again within 1 minute,
  and at most the last 2 seconds of typing are lost.
- **Retention**: chats, comments, reviews and approvals are kept for as long as the
  feature exists, except that a loom upgrade that changes how one kind of record is kept starts
  that kind afresh ([section 09](section_09.md#records-and-retention)).
- **Security**: in hosted mode every request carries an identity the sign-in provider vouches
  for; nobody can act as someone else or do anything their role does not allow through the
  planner's screens or addresses. Every signed-in person reads every feature, and a chat's Claude
  can read and quote every feature in the repository ([section 09](section_09.md#claude-sessions)).

## Success measures

- A team completes a feature's vision, sections and plans in a hosted planner without falling back
  to screen sharing or an outside chat app.
- No lost edits are reported.
- Review requests are answered inside the planner.

## Specification sections

Each becomes a section file in this directory, numbered as in the table. This table is the only part of the
vision the app parses: it reads the first Markdown table under this heading and takes the section
number from the first cell of each row (`01` maps to `section_01.md`).

| Number | Section | Covers |
| --- | --- | --- |
| 01 | Modes, deployment and identity | Solo and hosted modes, pluggable sign-in providers and how identity reaches the planner, and what an operator configures. |
| 02 | Features, membership and roles | The superowner and owner levels, creating features, the viewer, commenter, editor and owner roles on each feature, granting them to people and groups, and what each may do. |
| 03 | Presence and live pointers | Who is in a feature and on which document, live pointers, editor cursors and selections, identity colours, and follow mode. |
| 04 | Co-editing documents | Several people and Claude editing one document at once, merging changes made on disk by Claude or git, and the consistency guarantees. |
| 05 | Feature chats and Claude | Shared chat rooms, several live chats per feature, addressing Claude, queued messages, permission prompts, stopping turns, and how chats end. |
| 06 | Comments, reviews and approvals | Threads anchored to passages, suggested edits, resolving, review requests, approvals and their staleness, and settling. |
| 07 | Version history | The attributed version timeline of each document, comparing versions, and restoring one. |
| 08 | Notifications and activity | The in-app inbox: mentions, replies, review requests, role changes and prompts waiting on a person. |
| 09 | Hosted operation | Running the planner hosted: the repository it works in, the provisioned Claude account, restart and recovery, and what is left to the hosting environment. |

## Decisions

- **Two modes, supported equally (all sections).** Solo mode is `loom plan` on your own workstation
  and stays as the planner is today, except that its header has no Share control. The address
  `loom plan` prints, with its token, still opens the planner in any browser, so a second tab or
  device keeps working. Hosted mode is a planner the system runs and teammates
  reach over the network. Every collaboration behaviour in this feature belongs to hosted mode.
- **Hosted identity comes from a pluggable sign-in provider (01, 02, 03, 05, 06, 07).** The
  provider sits in front of the planner and vouches for each person through the token or cookie it
  adds. Examples are Pomerium, Microsoft Entra application proxy, Authelia, Traefik forward-auth
  and oauth2-proxy. An operator may
  instead run an open hosted planner with no provider, where people pick nicknames, everyone
  owns every feature, and the planner warns at start and on every page
  ([section 01](section_01.md#hosting-without-a-sign-in-provider)).
- **A superowner, owners, and roles per feature (01, 02, 04, 05, 06, 07).** The first person to
  sign in to a newly installed hosted planner with a sign-in provider becomes its superowner,
  unless the operator's configuration names the superowners. Superowners act as owners of every
  feature, make others owners or superowners, and always number at least one: the last cannot step
  down. Owners create features and own those they create. On each feature a person holds one role,
  viewer, commenter, editor or owner. Everyone signed in is a viewer of every feature; a feature's
  owners raise people to commenter, editor or co-owner of that feature, and may grant commenter or
  editor to a group when the sign-in provider reports groups. A person holds the highest of their
  own role and their groups' roles. Teams are expected to start person by person, and nothing
  needs groups. Owners settle documents and grant roles. Editors edit documents and address Claude.
  Commenters read, chat with people and comment. Viewers read. This replaces invitations, hidden
  features, the "Feature creators" and "Default owner" settings and the rescue of features whose
  owners are gone: the first person in can run the planner without operator setup, and
  superowners cover any feature left without owners. Features were never secret anyway, since a
  chat's Claude reads the whole repository ([section 09](section_09.md#claude-sessions)).
- **Several people and Claude edit one document at once (03, 04, 07).** Nobody holds a document.
  Each person's edits show live with their cursor and colour; Claude's edits arrive in the same view
  as another participant's. This replaces the authoring holder for hosted mode.
- **The files on disk are the documents (04, 07, 09).** The live shared state of a document exists
  only while people have it open and is rebuilt from the file when needed. When Claude or git
  changes the file, the change merges into the open document as edits, and people's own edits are
  kept. The planner writes the file shortly after editing stops.
- **Every chat is a shared room (05, 08).** A feature has many chats, as today: each offer starts
  one. In hosted mode every chat is a room the feature's members can join, and several chats can be
  live in one feature at once; the feature's chat list shows each live chat and who is in it.
- **Claude answers only when addressed (05).** People talk freely in a chat. Claude responds to a
  message that mentions `@claude` or is a slash command, a chat's first message included, and it
  reads the room's conversation since its last turn. A message addressed to Claude during a turn queues, and
  everyone sees the queue.
- **Prompts belong to the person who asked (05, 08).** The person whose message started a turn
  answers that turn's permission prompts; everyone sees the prompt and who answered it. If that
  person has left, anyone in the room who may address Claude (an editor or owner) may answer,
  since approving lets Claude act. Anyone in the room can stop a turn, and the room
  shows who stopped it, because stopping is the safe direction.
- **A chat outlives its starter (05).** In hosted mode a chat keeps running when the person who
  started it leaves; it ends when the agent finishes it or an editor or owner ends it. Today's
  10-minute holder grace period does not apply: the room shares the chat, so one person leaving
  does not end it for the others.
- **Comments anchor to passages (06, 08).** A comment thread is anchored to a passage and follows
  the text as it changes; if the passage is deleted, the thread moves to the document level marked
  "passage removed". A comment may carry a suggested edit that an editor or owner accepts or
  rejects. Threads can be resolved and reopened.
- **Reviews are named and versioned (06, 08).** An owner requests review of a document from named
  members. Each reviewer answers Approve or Request changes, recorded with their name and the
  version they reviewed. An approval is marked stale once the document changes after it. Mark
  settled stays an owner's action; it shows the approvals and is not gated by them.
- **History is attributed (07).** Each document has a version timeline: a version after each pause
  in editing, each Claude turn, each settle and each commit, naming who changed what, people and
  Claude alike. Anyone in the feature can compare any two versions; editors and owners can restore
  one, or revert a single changed block from a comparison; either creates a new version. History is kept for the life of the feature.
- **Presence (03).** Avatars show who is in the feature and which document each person is on.
  Reading views show live pointers; the editor shows cursors and selections. A person can stop
  sharing their own pointer but stays shown as present with their location. A person can follow
  another's view, also when the followed person moves to another feature. Every pointer carries
  its owner's name in their colour. This reverses the planner's "no follow mode" for hosted mode.
- **In-app notifications only (08).** An inbox collects mentions, replies, review requests,
  role changes and prompts waiting on the person. Email is out of scope.
- **All planner configuration lives in loom's configuration (01, 08).** Every planner setting is
  stored in loom's configuration file and is reached through `loom config`, the planner's flags
  and the web UI. There is no separate hosted configuration file. In hosted mode the web UI shows
  planner-wide settings read-only: they are the operator's, and superowners manage people, not
  settings ([section 01](section_01.md#planner-settings)). The web fetch pane names the operator's
  choice and the `loom config` commands that change it.
- **Help covers working together (all sections).** The planner's Help has a topic, "Working
  together", for what hosted mode adds, so a person who opens a shared planner finds how to pick a
  nickname, read the colours and pointers, follow, chat with people, attach files, ask for a
  review and use the inbox ([section 01](section_01.md#help)).
- **The planner writes specs and plans, nothing more (09).** In hosted mode nobody runs `loom run`
  or pressure runs from the planner; the system runs `loom plan`. The planner does not branch, push
  or open pull requests: the hosting environment decides how to handle the repository.
- **The environment supplies Claude (05, 09).** The hosted planner runs `claude` as it does today;
  the provisioning of its environment ensures the appropriate account or API key is used.
- **The planner spec is revised to match (all sections).** This feature replaces the
  [feat-planner non-goals](../feat-planner/index.md#non-goals) on multi-user co-authoring and on
  hosting outside the developer's machine. The single-author behaviour in feat-planner sections
  [02](../feat-planner/section_02.md), [05](../feat-planner/section_05.md),
  [07](../feat-planner/section_07.md), [08](../feat-planner/section_08.md),
  [10](../feat-planner/section_10.md) and [12](../feat-planner/section_12.md) is refined so that it
  describes solo mode and points to this feature for hosted mode.

## Deferred to planning

- Not everything can be stored in Yjs blobs. (User constraint.)
- The Yjs presence from the vnkt project may be reused, but vnkt's mechanics of combining Yjs with
  a database need discussing before anything is copied from them. (User constraint.)
- Version history piggybacks on git. (User constraint.)

## Planning notes

- Parts of the aurora-ui and vnkt projects may be copied where useful, including live shared
  pointers and presence. The existing collaboration code in the planner is broken and need not be
  preserved.

## Open questions

None.
