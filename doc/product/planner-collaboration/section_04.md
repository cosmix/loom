# 04 — Co-editing documents

Settled: e36cf1adab34 stub 61fca672fab3

Part of the [Planner Collaboration — Product Vision](index.md).

This section defines how several people and Claude edit one document at once in a hosted
planner: who may edit, what everyone sees while text changes, how changes made on disk by Claude
or git merge into an open document, when text reaches the file, and the consistency guarantees.
It replaces the authoring holder and the single-editor save of
[feat-planner section 06](../feat-planner/section_06.md#viewing-and-editing) for hosted mode. It
leans on [section 02](section_02.md) for roles, [section 03](section_03.md) for cursors and
colours, [section 05](section_05.md) for Claude's turns, [section 06](section_06.md) for comment
anchors, [section 07](section_07.md) for versions and restore, and
[section 09](section_09.md) for restart and recovery.

## Solo mode keeps today's editor

In solo mode the editor, the Save button, drafts, the hash check and the merge view stay exactly
as [feat-planner section 06](../feat-planner/section_06.md#the-editor) describes, with the
authoring holder of [feat-planner section 02](../feat-planner/section_02.md#several-people-one-author).
Nothing in the rest of this section applies to solo mode.

## Nobody holds a document

- In hosted mode there is no authoring holder. Any number of editors and owners
  ([section 02](section_02.md)) can open the same document in the editor and type at the same
  time; nobody waits for anybody and nobody can block anybody by leaving a tab open.
- The Edit control shows for members whose role may edit. Commenters and viewers see no Edit
  control and the planner refuses their edits whatever their browser sends.
- Which paths are editable follows
  [feat-planner section 06](../feat-planner/section_06.md#viewing-and-editing): Markdown under
  `doc/product/` or `doc/plans/`; never running, done or retired plans, their briefs, or the
  knowledge base; at most 1 MiB. Locked files show the same notices. In hosted mode the Other
  group, the project-wide documents that belong to no feature, is read-only for everyone
  ([section 02](section_02.md#role-permissions)).
- The editor itself is unchanged: CodeMirror with Live preview and Source, the same toolbar and
  shortcuts. Each person picks their own mode; text edited in one mode shows in the other.
- If a person's role drops below editor while they are editing, their editor turns into the
  rendered view with a notice ("Your role in this feature changed to commenter"); edits they made
  before stay.

## What everyone sees

- Everyone with the document open in the editor sees the same text, with each other's cursors and
  selections in their colours ([section 03](section_03.md#cursors-and-selections-in-the-editor)).
  A keystroke reaches the others within 200 ms at the 95th percentile, for people on the same
  continent as the planner.
- People reading the rendered document, in file mode or as source passages in concept mode, see
  the text change as it is edited. The rendered view keeps the reader's place: the passage they
  are reading stays where it is on screen while text above it grows or shrinks.
- Within about 1 second of the last keystroke anywhere, everyone with the document open sees
  identical text.
- Two people typing at the same place both keep their text; the order of the two insertions is
  the same for everyone.
- **Undo** reverses only the person's own edits, in the order they made them, never someone
  else's or Claude's, because undoing a teammate's sentence from your keyboard would be a
  silent loss for them. Others' and Claude's changes are undone through history
  ([section 07](section_07.md)) or by asking in chat.

## Positions follow edits

Every place marked in a document moves with the text around it, whoever changes it: a person
typing, Claude, a git change, or the planner writing on someone's behalf.

- Cursors, selections and pointers ([section 03](section_03.md)) and comment anchors
  ([section 06](section_06.md)) stay on the same words while text is inserted or removed around
  them.
- A change that replaces a whole passage, such as Claude rewriting a paragraph, keeps positions
  outside it in place; positions inside it move to where the planner matches the old words in the
  new text, and to the start of the replacement when it cannot.
- When the text a position marked is deleted, the position no longer exists in the document;
  [section 06](section_06.md) says what a comment thread does then ("passage removed").

## Who made an edit

Every edit carries who made it:

- a **person**, by their identity from [section 01](section_01.md#identity);
- **Claude**, naming the chat whose turn made it ([section 05](section_05.md));
- a **repository change**, for a change to the file made outside the planner, such as a git pull,
  merge or checkout by the hosting environment ([section 09](section_09.md)). The
  planner cannot tell who made an outside change, so it names the kind instead of guessing.

When the planner writes on a person's behalf, the edit is that person's: Mark settled writing the
`Settled:` line, accepting a suggested edit ([section 06](section_06.md)), or restoring a version
([section 07](section_07.md)). These writes reach open editors like any other edit, so they never
discard what others are typing. [Section 07](section_07.md) owns how history shows who changed
what.

## Claude's edits

Claude edits files on disk through its session, as today. In hosted mode its changes arrive in
open documents as another participant's edits.

- **Before a turn starts**, the planner writes every open document of the feature to disk, so
  Claude reads the text people see at that moment; otherwise Claude could act on text up
  to 2 seconds old.
- **When Claude changes a file** that people have open, the change merges into the live document
  as edits. People's edits made since the file was last written are kept, including edits made
  while the turn was running. The merge applies only what Claude changed; text Claude did not
  touch is not rewritten. (Vision, Decisions, "The files on disk are the documents".)
- The changed passages flash in Claude's colour for 3 seconds, and Claude appears in the presence
  bar on that document while the turn runs ([section 03](section_03.md#who-is-present)).
- **When Claude changes a passage a person is editing at that moment**, both survive: Claude's
  change applies, and the person's own typing inside that passage stays next to Claude's text
  rather than being dropped. That person sees a notice on the passage, "Claude changed this
  passage while you were editing", with a link to compare with the version before the turn
  ([section 07](section_07.md)). No accepted edit is silently lost, so the merge keeps both and
  tells the person, who then fixes the wording by hand. Claude's change is never held back for the
  person to accept, since that would stall the turn and leave the file half-changed, and it never
  simply overwrites the person's typing.
- Claude reading a file during its turn sees what has been written to disk, which is everyone's
  text up to about 2 seconds before.

## Changes from git and outside the planner

- A change to an open document's file made outside the planner (a git pull, merge, checkout,
  stash or a script) merges into the live document the same way as Claude's, attributed as a
  repository change. People's unwritten edits are kept on top of it. (Vision, Decisions.)
- A change that rewrites most of a file, such as checking out an unrelated version, still merges
  as edits; the text from before is recoverable from history ([section 07](section_07.md)).
- When a file open in the editor is deleted or renamed on disk, everyone with it open sees "This
  file was removed outside the editor". The editor turns read-only showing the last text, which
  stays in history; edits not yet written are kept in that history entry rather than lost. If the
  file returns, opening it again starts from the file. File mode never creates, renames
  or deletes files, as [feat-planner section 06](../feat-planner/section_06.md#viewing-and-editing)
  says, so recreating a file stays a session's job.
- Summary rebuilds, the checklist and the tree follow file changes exactly as today
  ([feat-planner section 04](../feat-planner/section_04.md)); co-editing changes how often the
  file changes, never what follows from a change.

## Writing to disk

The Markdown files stay the documents (vision, Principles). The live shared text exists only
while someone has the document open, and opening a document nobody has open starts from the file.

- There is no Save button in hosted mode. Accepted edits reach the file about 2 seconds after
  typing stops, and at least every 10 seconds during continuous typing, so a long burst of typing
  is never only in memory.
- Ctrl-S / Cmd-S writes at once, for people who expect it.
- The planner also writes when the last person closes a document, before a Claude turn starts
  (above), before Mark settled, and before a commit.
- A status in the editor toolbar shows each person whether their edits are safe: "Saved",
  "Saving…", "Offline — edits kept in this browser", or "Can't write to disk".
- A write changes only the bytes people changed; untouched bytes never change, as today.
- If the file cannot be written (for example, the disk is full or the file is no longer
  writable), every editor of that document sees "Can't write to disk" with the reason, editing
  continues, accepted edits are kept by the planner and written as soon as writing works again.
  Recovery after a planner restart, including at most the last 2 seconds of typing
  lost, belongs to [section 09](section_09.md#restart-and-recovery).

## Plan files while co-editing

- A plan file is validated as it is edited, after each pause in typing, and the markers show on
  lines in either mode as today
  ([feat-planner section 06](../feat-planner/section_06.md#plan-validation)).
- Errors do not stop a plan from reaching the file: typing and the automatic writes never ask for
  the "Save with errors" confirmation in hosted mode. The document header shows "This plan has
  validation errors" with the count while any remain. A write held back for errors would leave
  the file, which is the document, out of step with what everyone sees, and drafts are often
  invalid midway; loom refuses to run an invalid plan anyway.
- Two deliberate one-click actions still ask for the "Save with errors" confirmation before they
  apply, because each replaces text in one step: accepting a suggested edit that leaves the plan
  with errors ([section 06](section_06.md)) and restoring a plan version that has errors
  ([section 07](section_07.md)).

## Disconnecting and reconnecting

- If a person's connection drops, their editor stays editable and shows "Offline — edits kept in
  this browser". There is no time limit: they may keep typing for as long as they are offline.
  Their edits are kept in the browser, so a reload keeps them, and are merged when the connection
  returns, keeping everyone else's edits made meanwhile. Losing nothing matters more than a tidy
  merge.
- Before the merge, history keeps the text as it was ([section 07](section_07.md)). Where others
  changed a passage the returning person also changed while offline, that person sees a notice on
  the passage, "Others changed this passage while you were offline", with a link to compare with
  the version before the merge, and fixes the wording by hand.
- Others see the disconnected person's cursor stay where it was, dimmed, until they return or
  leave presence ([section 03](section_03.md#who-is-present)).
- An edit counts as **accepted** once the planner has it; until then it shows as unsaved in that
  person's status.

## Consistency and scale

- Within about 1 second of the last keystroke, everyone with a document open sees identical
  text.
- No accepted edit, from a person, Claude, git or the planner, is silently lost. Where two edits
  collide, both are kept and the person affected is told, as above.
- Every written state of a document is recoverable from history ([section 07](section_07.md)).
- Up to 10 people edit one document at once, within a feature of up to 20 present, without
  missing the 200 ms target.
- Each document is edited independently: activity in one document never slows or blocks another.

## Deferred to planning

- Not everything can be stored in Yjs blobs. (User constraint.)
- The Yjs presence from the vnkt project may be reused, but vnkt's mechanics of combining Yjs with
  a database need discussing before anything is copied from them. (User constraint.)
- The existing collaboration code in the planner is broken and need not be preserved. (User
  planning note.)

## Open questions

None.

## Out of scope for this section

- Roles and who may edit: [section 02](section_02.md).
- Cursors, selections, pointers and identity colours as people see them:
  [section 03](section_03.md).
- Claude's turns, prompts and the chat that starts them: [section 05](section_05.md).
- Comment threads, suggested edits, what a thread does when its passage goes, and Mark settled:
  [section 06](section_06.md).
- Versions, the timeline, comparing and restoring: [section 07](section_07.md).
- Restart, recovery and how the hosting environment handles the repository:
  [section 09](section_09.md).
- Rendering, navigation, diffs and search: unchanged,
  [feat-planner section 06](../feat-planner/section_06.md).
